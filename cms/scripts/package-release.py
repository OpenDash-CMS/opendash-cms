#!/usr/bin/env python3
"""Package multi-platform OpenDash release archives and verify SHA256SUMS.txt."""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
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
DEFAULT_REPO = "OpenDash-CMS/opendash-cms"
ASSET_ALLOWLIST = (
    "install.sh",
    "install.ps1",
    "compose.yml",
    "compose.local.yml",
    "Caddyfile",
    "env.example",
    "release-index.json",
)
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
    from release_licenses import revision
    source_sha = "self-test-sha" if allow_untracked and not (root/".git").exists() and not (root/"SOURCE-REVISION.json").exists() else revision(root)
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
            quickstart = root / "cms" / "deploy" / "QUICKSTART.md"
            if not quickstart.is_file():
                raise FileNotFoundError(f"Missing release QUICKSTART guide: {quickstart}")
            shutil.copy2(quickstart, stage_dir / "QUICKSTART.md")
            manifest = _build_manifest(root, staged_bin, target, allow_untracked=skip_version_check)
            (stage_dir / "release-manifest.json").write_text(
                json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8"
            )
        if root == ROOT and os.getenv("OPENDASH_SOURCE_ARCHIVE"):
            from release_licenses import stage_env
            if tag != os.environ["OPENDASH_SOURCE_TAG"]:
                raise ValueError("archive tag mismatch")
            stage_env(stage_dir)
        checksum_lines = [
            f"{sha256_file(p)}  {p.relative_to(stage_dir).as_posix()}"
            for p in sorted(x for x in stage_dir.rglob("*") if x.is_file() and x.name != "checksums.txt")
        ]
        (stage_dir / "checksums.txt").write_text("\n".join(checksum_lines) + "\n", encoding="utf-8")
        assert_clean_tree(stage_dir)
        if root == ROOT and os.getenv("OPENDASH_SOURCE_ARCHIVE"):
            from release_licenses import revision, verify_checksums
            verify_checksums(stage_dir, revision())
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


def generate_release_index(
    *,
    tag: str,
    assets_dir: Path,
    repo: str = DEFAULT_REPO,
    root: Path = ROOT,
    skip_version_check: bool = False,
) -> Path:
    validate_tag(tag, root=root, check_cargo=not skip_version_check)
    if not assets_dir.is_dir():
        raise FileNotFoundError(f"Missing assets directory: {assets_dir}")
    assert_clean_tree(assets_dir)

    targets: dict[str, dict[str, object]] = {}
    for target in sorted(ALLOWED_TARGETS):
        ext = "zip" if "windows" in target else "tar.gz"
        arc = assets_dir / f"opendash-{tag}-{target}.{ext}"
        if arc.is_file():
            if arc.stat().st_size == 0:
                raise ValueError(f"Zero-byte release archive: {arc.name}")
            targets[target] = {
                "archive": arc.name,
                "sha256": sha256_file(arc),
                "size_bytes": arc.stat().st_size,
            }
    if not targets:
        raise ValueError(f"No release archives matching tag {tag} found in {assets_dir}")

    assets: dict[str, dict[str, object]] = {}
    source = assets_dir / f"opendash-source-{tag}.tar.gz"
    if source.is_file():
        assets[source.name] = {"sha256": sha256_file(source), "size_bytes": source.stat().st_size}
    for asset_name in ASSET_ALLOWLIST:
        if asset_name == "release-index.json":
            continue
        p = assets_dir / asset_name
        if p.is_file():
            if p.stat().st_size == 0:
                raise ValueError(f"Zero-byte release asset: {asset_name}")
            assets[asset_name] = {
                "sha256": sha256_file(p),
                "size_bytes": p.stat().st_size,
            }

    version = tag[1:]
    index = {
        "schema_version": 1,
        "tag": tag,
        "version": version,
        "prerelease": "-" in version,
        "published_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "repo": repo,
        "targets": targets,
        "assets": assets,
    }
    out_file = assets_dir / "release-index.json"
    out_file.write_text(json.dumps(index, indent=2) + "\n", encoding="utf-8", newline="\n")
    return out_file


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
    extras = sorted(
        (assets_dir / name for name in ASSET_ALLOWLIST if (assets_dir / name).is_file()),
        key=lambda p: p.name,
    )
    lines = []
    for item in [*archives, *extras]:
        if item.stat().st_size == 0:
            raise ValueError(f"Zero-byte release file: {item.name}")
        lines.append(f"{sha256_file(item)}  {item.name}")
    out_file = assets_dir / "SHA256SUMS.txt"
    out_file.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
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
        for sub in ("cms/crates/opendash-server", "cms/admin/dist", "cms/migrations", "cms/deploy"):
            (repo / sub).mkdir(parents=True, exist_ok=True)
        (repo / "cms/deploy/QUICKSTART.md").write_text("# OpenDash Quickstart\n", encoding="utf-8")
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
            assert "opendash-v0.1.1-aarch64-apple-darwin/QUICKSTART.md" in names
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
            assert "opendash-v0.1.1-x86_64-pc-windows-msvc/QUICKSTART.md" in names
            assert "opendash-v0.1.1-x86_64-pc-windows-msvc/checksums.txt" in names

        for helper in ("install.sh", "install.ps1", "compose.yml", "compose.local.yml", "Caddyfile", "env.example"):
            (out_dir / helper).write_text(f"# {helper}\n", encoding="utf-8")
        idx_path = generate_release_index(
            tag="v0.1.1", assets_dir=out_dir, repo=DEFAULT_REPO, root=repo, skip_version_check=True
        )
        idx_data = json.loads(idx_path.read_text(encoding="utf-8"))
        assert idx_data["schema_version"] == 1
        assert idx_data["tag"] == "v0.1.1"
        assert idx_data["prerelease"] is False
        assert len(idx_data["targets"]) == 2
        assert len(idx_data["assets"]) == 6

        sums = write_checksums(out_dir)
        lines = sums.read_text(encoding="utf-8").splitlines()
        assert len(lines) == 9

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

    p_idx = sub.add_parser("index")
    p_idx.add_argument("--tag", required=True)
    p_idx.add_argument("--assets-dir", type=Path, required=True)
    p_idx.add_argument("--repo", default=DEFAULT_REPO)
    p_idx.add_argument("--skip-version-check", action="store_true")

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
    if args.command == "index":
        print(generate_release_index(
            tag=args.tag,
            assets_dir=args.assets_dir,
            repo=args.repo,
            skip_version_check=args.skip_version_check,
        ))
        return 0
    if args.command == "checksums":
        print(write_checksums(args.assets_dir))
        return 0
    parser.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main())
