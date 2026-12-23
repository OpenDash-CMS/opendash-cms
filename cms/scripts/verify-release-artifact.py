#!/usr/bin/env python3
"""Verify Linux release bundle manifest, checksums, secret hygiene, and native ELF static linking."""

import argparse
import hashlib
import json
import pathlib
import platform
import subprocess
import sys
import tempfile

FORBIDDEN_NAME_PARTS = (".key", ".pem", "age-secret", ".odbackup.age", ".sqlite", "secrets")
ALLOWED_LINUX_TARGETS = {"x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"}


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def verify_bundle(bundle_dir: pathlib.Path, check_native_linux: bool = True) -> None:
    manifest_path = bundle_dir / "release-manifest.json"
    checksums_path = bundle_dir / "checksums.txt"
    binary_path = bundle_dir / "opendash"

    if not manifest_path.is_file():
        raise AssertionError("Missing release-manifest.json")
    if not checksums_path.is_file():
        raise AssertionError("Missing checksums.txt")
    if not binary_path.is_file():
        raise AssertionError("Missing opendash executable")

    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    if manifest.get("format_version") != 1:
        raise AssertionError(f"Unexpected format_version: {manifest.get('format_version')}")
    if manifest.get("target") not in ALLOWED_LINUX_TARGETS:
        raise AssertionError(f"Unexpected target: {manifest.get('target')}")
    for req_key in ("source_sha", "rust_version", "node_version", "binary_sha256", "admin_dist_sha256", "migration_checksums"):
        if not manifest.get(req_key):
            raise AssertionError(f"Missing or empty manifest field: {req_key}")

    actual_bin_sha = sha256_file(binary_path)
    if manifest["binary_sha256"] != actual_bin_sha:
        raise AssertionError("binary_sha256 mismatch against opendash binary")

    # Secret and runtime artifact hygiene
    for item in bundle_dir.rglob("*"):
        if item.is_file():
            rel = item.relative_to(bundle_dir).as_posix().lower()
            for bad in FORBIDDEN_NAME_PARTS:
                if bad in rel:
                    raise AssertionError(f"Forbidden secret/runtime file in release bundle: {rel}")

    # Verify checksums.txt
    seen_files = set()
    for line in checksums_path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        digest, rel = line.split("  ", 1)
        if rel in seen_files or pathlib.Path(rel).is_absolute() or ".." in pathlib.Path(rel).parts:
            raise AssertionError("Duplicate or unsafe checksum")
        target_file = bundle_dir / rel
        if not target_file.is_file():
            raise AssertionError(f"Checksum target missing: {rel}")
        if sha256_file(target_file) != digest:
            raise AssertionError(f"Checksum mismatch for {rel}")
        seen_files.add(rel)

    legal = {"LICENSE", "NOTICE", "SOURCE.md", "THIRD_PARTY_NOTICES.txt"}
    if any((bundle_dir / name).exists() for name in legal) and not legal <= seen_files:
        raise AssertionError("Incomplete source and license documentation")
    if "opendash" not in seen_files or "release-manifest.json" not in seen_files:
        raise AssertionError("checksums.txt missing required core entries")
    for req_rel in (
        "QUICKSTART.md",
        "deploy/install-linux.sh",
        "deploy/opendash.service",
        "deploy/opendash@.service",
        "deploy/Caddyfile.example",
        "deploy/nginx.conf.example",
    ):
        if req_rel not in seen_files or not (bundle_dir / req_rel).is_file():
            raise AssertionError(f"Linux release bundle missing required asset: {req_rel}")
    for lf_rel in (
        "deploy/install-linux.sh",
        "deploy/opendash.service",
        "deploy/opendash@.service",
        "deploy/Caddyfile.example",
    ):
        if b"\r\n" in (bundle_dir / lf_rel).read_bytes():
            raise AssertionError(f"Expected LF-only line endings in {lf_rel}")

    if check_native_linux and platform.system() == "Linux":
        file_out = subprocess.check_output(["file", str(binary_path)], text=True)
        if "ELF 64-bit" not in file_out or (
            "statically linked" not in file_out and "static-pie linked" not in file_out
        ):
            raise AssertionError(f"Expected static ELF64 binary, got: {file_out.strip()}")

        ldd_proc = subprocess.run(["ldd", str(binary_path)], capture_output=True, text=True)
        combined = (ldd_proc.stdout + ldd_proc.stderr).lower()
        if "not a dynamic executable" not in combined and "statically linked" not in combined:
            raise AssertionError(f"Unexpected dynamic library dependencies: {combined.strip()}")

        with tempfile.TemporaryDirectory() as tmp:
            env = {"OPENDASH_SITE_ROOT": tmp, "PATH": "/usr/bin:/bin"}
            chk = subprocess.run([str(binary_path), "check", "config"], env=env, capture_output=True, text=True)
            if chk.returncode != 0:
                raise AssertionError(f"check config failed: {chk.stderr}")


def _write_test_bundle(b: pathlib.Path, target: str) -> tuple[str, dict]:
    (b / "deploy").mkdir(parents=True, exist_ok=True)
    (b / "opendash").write_bytes(b"fake-static-binary")
    (b / "QUICKSTART.md").write_bytes(b"# OpenDash Quickstart\n")
    (b / "deploy/install-linux.sh").write_bytes(b"#!/usr/bin/env bash\n")
    (b / "deploy/opendash.service").write_bytes(b"[Unit]\n")
    (b / "deploy/opendash@.service").write_bytes(b"[Unit]\n")
    (b / "deploy/Caddyfile.example").write_bytes(b"cms.example.com {}\n")
    (b / "deploy/nginx.conf.example").write_bytes(b"server {}\n")
    bin_sha = sha256_file(b / "opendash")
    manifest = {
        "format_version": 1,
        "target": target,
        "source_sha": "deadbeef",
        "rust_version": "rustc 1.99.1",
        "node_version": "v22.16.0",
        "binary_sha256": bin_sha,
        "admin_dist_sha256": "abcd",
        "migration_checksums": {"0001.sql": "1234"},
    }
    (b / "release-manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
    lines = [
        f"{sha256_file(p)}  {p.relative_to(b).as_posix()}"
        for p in sorted(x for x in b.rglob("*") if x.is_file() and x.name != "checksums.txt")
    ]
    (b / "checksums.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    return bin_sha, manifest


def run_self_test() -> None:
    for target in ("x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"):
        with tempfile.TemporaryDirectory() as tmp:
            b = pathlib.Path(tmp)
            _write_test_bundle(b, target)
            verify_bundle(b, check_native_linux=False)

    with tempfile.TemporaryDirectory() as tmp:
        b = pathlib.Path(tmp)
        bin_sha, manifest = _write_test_bundle(b, "x86_64-unknown-linux-musl")

        # Negative test: forbidden secret file
        secret = b / "test.key"
        secret.write_text("secret", encoding="utf-8")
        try:
            verify_bundle(b, check_native_linux=False)
            raise RuntimeError("Expected failure on forbidden secret file")
        except AssertionError:
            pass

        # Negative test: unsupported target triple
        secret.unlink()
        manifest["target"] = "mips-unknown-linux-gnu"
        (b / "release-manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
        lines = [
            f"{sha256_file(p)}  {p.relative_to(b).as_posix()}"
            for p in sorted(x for x in b.rglob("*") if x.is_file() and x.name != "checksums.txt")
        ]
        (b / "checksums.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
        try:
            verify_bundle(b, check_native_linux=False)
            raise RuntimeError("Expected failure on unsupported target")
        except AssertionError:
            pass
    print("PASS verify-release-artifact --self-test")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle_dir", nargs="?")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()

    if args.self_test:
        run_self_test()
        return 0
    if not args.bundle_dir:
        parser.error("bundle_dir is required unless --self-test is passed")
    verify_bundle(pathlib.Path(args.bundle_dir))
    print(f"PASS verify-release-artifact: {args.bundle_dir}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
