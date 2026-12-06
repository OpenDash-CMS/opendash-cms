#!/usr/bin/env python3
"""Synchronize OpenDash workspace crate versions across Cargo.toml and Cargo.lock offline."""

from __future__ import annotations

import argparse
import re
import shutil
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SEMVER_RE = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$")
WORKSPACE_CRATES = (
    "opendash-core",
    "opendash-embedded-assets",
    "opendash-migrations",
    "opendash-template-sec",
    "opendash-engine",
    "opendash-plugin-sdk",
    "opendash-server",
)


def cargo_toml_paths(root: Path) -> list[tuple[str, Path]]:
    return [(name, root / "cms" / "crates" / name / "Cargo.toml") for name in WORKSPACE_CRATES]


def read_cargo_package_version(path: Path) -> str:
    in_pkg = False
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if line.startswith("["):
            in_pkg = line == "[package]"
            continue
        if in_pkg:
            m = re.match(r'^version\s*=\s*"([^"]+)"\s*$', line)
            if m:
                return m.group(1)
    raise ValueError(f"Missing [package] version in {path}")


def replace_cargo_package_version(path: Path, new_ver: str) -> None:
    text = path.read_text(encoding="utf-8")
    eol = "\r\n" if "\r\n" in text else "\n"
    lines = text.splitlines()
    in_pkg = False
    replaced = False
    out = []
    for line in lines:
        stripped = line.strip()
        if stripped.startswith("["):
            in_pkg = stripped == "[package]"
        elif in_pkg and not replaced and re.match(r'^version\s*=\s*"[^"]+"\s*$', stripped):
            out.append(re.sub(r'"[^"]+"', f'"{new_ver}"', line, count=1))
            replaced = True
            continue
        out.append(line)
    if not replaced:
        raise ValueError(f"Failed to replace [package] version in {path}")
    path.write_text(eol.join(out) + eol, encoding="utf-8")


def read_cargo_lock_versions(lock_path: Path) -> dict[str, str]:
    found: dict[str, str] = {}
    in_pkg = False
    curr_name: str | None = None
    for raw in lock_path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if line == "[[package]]":
            in_pkg = True
            curr_name = None
            continue
        if line.startswith("["):
            in_pkg = False
            curr_name = None
            continue
        if in_pkg:
            m_name = re.match(r'^name\s*=\s*"([^"]+)"\s*$', line)
            if m_name:
                curr_name = m_name.group(1)
            elif curr_name in WORKSPACE_CRATES:
                m_ver = re.match(r'^version\s*=\s*"([^"]+)"\s*$', line)
                if m_ver:
                    found[curr_name] = m_ver.group(1)
    return found


def replace_cargo_lock_versions(lock_path: Path, new_ver: str) -> None:
    text = lock_path.read_text(encoding="utf-8")
    eol = "\r\n" if "\r\n" in text else "\n"
    lines = text.splitlines()
    in_pkg = False
    curr_name: str | None = None
    replaced: set[str] = set()
    out = []
    for line in lines:
        stripped = line.strip()
        if stripped == "[[package]]":
            in_pkg = True
            curr_name = None
        elif stripped.startswith("["):
            in_pkg = False
            curr_name = None
        elif in_pkg:
            m_name = re.match(r'^name\s*=\s*"([^"]+)"\s*$', stripped)
            if m_name:
                curr_name = m_name.group(1)
            elif curr_name in WORKSPACE_CRATES and re.match(r'^version\s*=\s*"[^"]+"\s*$', stripped):
                out.append(re.sub(r'"[^"]+"', f'"{new_ver}"', line, count=1))
                replaced.add(curr_name)
                curr_name = None
                continue
        out.append(line)
    missing = set(WORKSPACE_CRATES) - replaced
    if missing:
        raise ValueError(f"Missing Cargo.lock [[package]] entries: {sorted(missing)}")
    lock_path.write_text(eol.join(out) + eol, encoding="utf-8")


def check_versions(root: Path) -> str:
    versions: dict[str, str] = {}
    for name, path in cargo_toml_paths(root):
        versions[f"{name}/Cargo.toml"] = read_cargo_package_version(path)
    lock_vers = read_cargo_lock_versions(root / "cms" / "Cargo.lock")
    for name in WORKSPACE_CRATES:
        if name not in lock_vers:
            raise ValueError(f"Missing {name} in cms/Cargo.lock")
        versions[f"Cargo.lock:{name}"] = lock_vers[name]
    unique = set(versions.values())
    if len(unique) != 1:
        details = ", ".join(f"{k}={v}" for k, v in sorted(versions.items()))
        raise ValueError(f"Version mismatch detected: {details}")
    return next(iter(unique))


def apply_bump(root: Path, version: str) -> None:
    if not SEMVER_RE.fullmatch(version):
        raise ValueError(f"Invalid semantic version '{version}': expected X.Y.Z")
    for _, path in cargo_toml_paths(root):
        replace_cargo_package_version(path, version)
    replace_cargo_lock_versions(root / "cms" / "Cargo.lock", version)
    check_versions(root)


def run_self_test() -> None:
    assert check_versions(ROOT), "Live workspace version check failed"
    with tempfile.TemporaryDirectory() as td:
        sim = Path(td)
        (sim / "cms").mkdir()
        shutil.copy2(ROOT / "cms" / "Cargo.lock", sim / "cms" / "Cargo.lock")
        for name, src in cargo_toml_paths(ROOT):
            dst = sim / "cms" / "crates" / name / "Cargo.toml"
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)

        assert check_versions(sim) == read_cargo_package_version(cargo_toml_paths(sim)[0][1])
        apply_bump(sim, "9.8.7")
        assert check_versions(sim) == "9.8.7"

        replace_cargo_package_version(sim / "cms" / "crates" / "opendash-core" / "Cargo.toml", "9.8.6")
        try:
            check_versions(sim)
            raise AssertionError("Expected version mismatch error")
        except ValueError:
            pass
    print("PASS: bump-version --self-test")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", nargs="?", help="New semantic version X.Y.Z")
    parser.add_argument("--check", action="store_true", help="Verify crate & Cargo.lock versions match")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()

    if args.self_test:
        run_self_test()
        return 0
    if args.check:
        ver = check_versions(ROOT)
        print(f"OK version {ver} synchronized across crates and Cargo.lock")
        return 0
    if args.version:
        apply_bump(ROOT, args.version)
        print(f"Bumped workspace crates and Cargo.lock to {args.version}")
        print("Next commands (run manually when ready to cut a release):")
        print(
            "  git add cms/crates/opendash-core/Cargo.toml "
            "cms/crates/opendash-embedded-assets/Cargo.toml "
            "cms/crates/opendash-migrations/Cargo.toml "
            "cms/crates/opendash-template-sec/Cargo.toml "
            "cms/crates/opendash-engine/Cargo.toml "
            "cms/crates/opendash-plugin-sdk/Cargo.toml "
            "cms/crates/opendash-server/Cargo.toml cms/Cargo.lock"
        )
        print(f"  git commit -m \"chore(release): prepare v{args.version}\"")
        print(f"  git tag -a v{args.version} -m \"Release v{args.version}\"")
        print(f"  git push origin v{args.version}")
        return 0
    parser.print_help()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
