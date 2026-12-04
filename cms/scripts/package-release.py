#!/usr/bin/env python3
"""Package multi-platform OpenDash release archives and verify SHA256SUMS.txt."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[2]
FORBIDDEN_NAME_PARTS = (".key", ".pem", "age-secret", ".odbackup.age", ".sqlite", "secrets")
ALLOWED_TARGETS = {
    "x86_64-unknown-linux-musl",
    "aarch64-unknown-linux-musl",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
}
TAG_RE = re.compile(r"^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?$")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def dir_sha256(directory: Path) -> str:
    h = hashlib.sha256()
    for p in sorted(x for x in directory.rglob("*") if x.is_file()):
        rel = p.relative_to(directory).as_posix()
        h.update(f"{rel}:{sha256_file(p)}\n".encode("utf-8"))
    return h.hexdigest()


def read_server_version(root: Path = ROOT) -> str:
    cargo_toml = root / "cms" / "crates" / "opendash-server" / "Cargo.toml"
    data = tomllib.loads(cargo_toml.read_text(encoding="utf-8"))
    version = data.get("package", {}).get("version")
    if not isinstance(version, str) or not version.strip():
        raise ValueError(f"Missing package.version in {cargo_toml}")
    return version.strip()


def validate_tag(tag: str, root: Path = ROOT, check_cargo: bool = True) -> str:
    m = TAG_RE.fullmatch(tag)
    if not m:
        raise ValueError(f"Invalid release tag '{tag}': expected vX.Y.Z[-prerelease]")
    if check_cargo:
        base_ver = f"{m.group(1)}.{m.group(2)}.{m.group(3)}"
        crate_ver = read_server_version(root)
        if base_ver != crate_ver:
            raise ValueError(
                f"Tag '{tag}' resolves to {base_ver}, which does not match Cargo.toml version {crate_ver}"
            )
    return tag


def assert_clean_tree(directory: Path) -> None:
    for item in directory.rglob("*"):
        if item.is_file():
            rel = item.relative_to(directory).as_posix().lower()
            for bad in FORBIDDEN_NAME_PARTS:
                if bad in rel:
                    raise ValueError(f"Forbidden secret/runtime file in release staging: {rel}")


def _tool_version(cmd: list[str], fallback: str) -> str:
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    return proc.stdout.strip() if proc.returncode == 0 and proc.stdout.strip() else fallback


def _build_manifest(root: Path, binary_path: Path, target: str, allow_untracked: bool) -> dict:
    git_proc = subprocess.run(["git", "-C", str(root), "rev-parse", "HEAD"], capture_output=True, text=True, check=False)
    if git_proc.returncode == 0 and git_proc.stdout.strip():
        source_sha = git_proc.stdout.strip()
    elif allow_untracked:
        source_sha = "self-test-sha"
    else:
        raise RuntimeError(f"Failed to read git HEAD in {root}: {git_proc.stderr.strip()}")
    admin_dist = root / "cms" / "admin" / "dist"
    if not admin_dist.is_dir():
        raise FileNotFoundError(f"Missing built admin assets at {admin_dist}")
    migrations = {m.name: sha256_file(m) for m in sorted((root / "cms" / "migrations").glob("*.sql"))}
    return {
        "format_version": 1,
        "target": target,
        "source_sha": source_sha,
        "rust_version": _tool_version(["rustc", "--version"], "rustc-unknown"),
        "node_version": _tool_version(["node", "--version"], "node-unknown"),
        "cargo_lock_sha256": sha256_file(root / "cms" / "Cargo.lock"),
        "admin_dist_sha256": dir_sha256(admin_dist),
        "binary_sha256": sha256_file(binary_path),
        "migration_checksums": migrations,
    }


def package_bundle(
    *,
    tag: str,
    target: str,
    out_dir: Path,
    binary: Path | None = None,
    existing_bundle_dir: Path | None = None,
    root: Path = ROOT,
    skip_version_check: bool = False,
) -> Path:
    if target not in ALLOWED_TARGETS:
        raise ValueError(f"Unsupported target: {target}")
    validate_tag(tag, root=root, check_cargo=not skip_version_check)
    if (binary is None) == (existing_bundle_dir is None):
        raise ValueError("Provide exactly one of --binary or --existing-bundle-dir")

    out_dir.mkdir(parents=True, exist_ok=True)
    stem = f"opendash-{tag}-{target}"
    is_windows = "windows" in target
    bin_name = "opendash.exe" if is_windows else "opendash"

    with tempfile.TemporaryDirectory() as tmp:
        stage_dir = Path(tmp) / stem
        if existing_bundle_dir is not None:
            if not existing_bundle_dir.is_dir():
                raise FileNotFoundError(f"Missing bundle directory: {existing_bundle_dir}")
            shutil.copytree(existing_bundle_dir, stage_dir)
            if not (stage_dir / bin_name).is_file():
                raise FileNotFoundError(f"Missing {bin_name} in {existing_bundle_dir}")
        else:
            assert binary is not None
            if not binary.is_file():
                raise FileNotFoundError(f"Missing binary: {binary}")
            stage_dir.mkdir(parents=True, exist_ok=True)
            staged_bin = stage_dir / bin_name
            shutil.copy2(binary, staged_bin)
            if not is_windows:
                os.chmod(staged_bin, 0o755)
            shutil.copy2(root / "README.md", stage_dir / "README.md")
            manifest = _build_manifest(root, staged_bin, target, allow_untracked=skip_version_check)
            (stage_dir / "release-manifest.json").write_text(
                json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8"
            )
            checksum_lines = [
                f"{sha256_file(p)}  {p.relative_to(stage_dir).as_posix()}"
                for p in sorted(x for x in stage_dir.rglob("*") if x.is_file() and x.name != "checksums.txt")
            ]
            (stage_dir / "checksums.txt").write_text("\n".join(checksum_lines) + "\n", encoding="utf-8")

        assert_clean_tree(stage_dir)
        if is_windows:
            archive_path = out_dir / f"{stem}.zip"
            with zipfile.ZipFile(archive_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
                for p in sorted(x for x in stage_dir.rglob("*") if x.is_file()):
                    zf.write(p, arcname=f"{stem}/{p.relative_to(stage_dir).as_posix()}")
        else:
            archive_path = out_dir / f"{stem}.tar.gz"
            with tarfile.open(archive_path, "w:gz") as tf:
                tf.add(stage_dir, arcname=stem)
    return archive_path


def write_checksums(assets_dir: Path) -> Path:
    if not assets_dir.is_dir():
        raise FileNotFoundError(f"Missing assets directory: {assets_dir}")
    assert_clean_tree(assets_dir)
    archives = sorted(
        p for p in assets_dir.iterdir()
        if p.is_file() and p.name != "SHA256SUMS.txt" and (p.name.endswith(".tar.gz") or p.name.endswith(".zip"))
    )
    if not archives:
        raise ValueError(f"No release archives (.tar.gz/.zip) found in {assets_dir}")
    lines = []
    for arc in archives:
        if arc.stat().st_size == 0:
            raise ValueError(f"Zero-byte release archive: {arc.name}")
        lines.append(f"{sha256_file(arc)}  {arc.name}")
    out_file = assets_dir / "SHA256SUMS.txt"
    out_file.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return out_file


def run_self_test() -> None:
    crate_ver = read_server_version(ROOT)
    validate_tag(f"v{crate_ver}", root=ROOT, check_cargo=True)
    validate_tag(f"v{crate_ver}-rc.1", root=ROOT, check_cargo=True)
    for bad in ("0.1.1", "v0.1", "v999.0.0"):
        try:
            validate_tag(bad, root=ROOT, check_cargo=True)
            raise AssertionError(f"Expected validate_tag failure for {bad}")
        except ValueError:
            pass

    with tempfile.TemporaryDirectory() as tmp:
        t = Path(tmp)
        repo = t / "repo"
        for sub in ("cms/crates/opendash-server", "cms/admin/dist", "cms/migrations"):
            (repo / sub).mkdir(parents=True, exist_ok=True)
        (repo / "README.md").write_text("# OpenDash\n", encoding="utf-8")
        (repo / "cms/Cargo.lock").write_text("# lock\n", encoding="utf-8")
        (repo / "cms/crates/opendash-server/Cargo.toml").write_text('[package]\nversion = "0.1.1"\n', encoding="utf-8")
        (repo / "cms/admin/dist/index.html").write_text("<html></html>\n", encoding="utf-8")
        (repo / "cms/migrations/0001_init.sql").write_text("SELECT 1;\n", encoding="utf-8")

        out_dir = t / "dist"
        mac_bin = t / "opendash-mac"
        mac_bin.write_bytes(b"macho-test-bin")
        mac_arc = package_bundle(
            tag="v0.1.1", target="aarch64-apple-darwin", out_dir=out_dir,
            binary=mac_bin, root=repo, skip_version_check=True,
        )
        with tarfile.open(mac_arc, "r:gz") as tf:
            names = tf.getnames()
            assert "opendash-v0.1.1-aarch64-apple-darwin/opendash" in names
            assert "opendash-v0.1.1-aarch64-apple-darwin/release-manifest.json" in names

        win_bin = t / "opendash.exe"
        win_bin.write_bytes(b"pe-test-bin")
        win_arc = package_bundle(
            tag="v0.1.1", target="x86_64-pc-windows-msvc", out_dir=out_dir,
            binary=win_bin, root=repo, skip_version_check=True,
        )
        with zipfile.ZipFile(win_arc, "r") as zf:
            names = zf.namelist()
            assert "opendash-v0.1.1-x86_64-pc-windows-msvc/opendash.exe" in names
            assert "opendash-v0.1.1-x86_64-pc-windows-msvc/checksums.txt" in names

        sums = write_checksums(out_dir)
        lines = sums.read_text(encoding="utf-8").splitlines()
        assert len(lines) == 2

        bad_bundle = t / "bad-bundle"
        bad_bundle.mkdir()
        (bad_bundle / "opendash").write_bytes(b"elf")
        (bad_bundle / "leak.key").write_text("secret", encoding="utf-8")
        try:
            package_bundle(
                tag="v0.1.1", target="x86_64-unknown-linux-musl", out_dir=out_dir,
                existing_bundle_dir=bad_bundle, root=repo, skip_version_check=True,
            )
            raise AssertionError("Expected secret hygiene rejection")
        except ValueError:
            pass
    print("PASS package-release --self-test")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    sub = parser.add_subparsers(dest="command")

    p_check = sub.add_parser("check-tag")
    p_check.add_argument("tag")
    p_check.add_argument("--skip-version-check", action="store_true")

    p_bundle = sub.add_parser("bundle")
    p_bundle.add_argument("--tag", required=True)
    p_bundle.add_argument("--target", required=True)
    p_bundle.add_argument("--out-dir", type=Path, required=True)
    p_bundle.add_argument("--binary", type=Path)
    p_bundle.add_argument("--existing-bundle-dir", type=Path)
    p_bundle.add_argument("--skip-version-check", action="store_true")

    p_sums = sub.add_parser("checksums")
    p_sums.add_argument("assets_dir", type=Path)

    args = parser.parse_args()
    if args.self_test:
        run_self_test()
        return 0
    if args.command == "check-tag":
        tag = validate_tag(args.tag, check_cargo=not args.skip_version_check)
        if args.skip_version_check:
            print(f"OK tag {tag} format valid")
        else:
            print(f"OK tag {tag} matches Cargo.toml {read_server_version()}")
        return 0
    if args.command == "bundle":
        arc = package_bundle(
            tag=args.tag, target=args.target, out_dir=args.out_dir,
            binary=args.binary, existing_bundle_dir=args.existing_bundle_dir,
            skip_version_check=args.skip_version_check,
        )
        print(arc)
        return 0
    if args.command == "checksums":
        print(write_checksums(args.assets_dir))
        return 0
    parser.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main())
