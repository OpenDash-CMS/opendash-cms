#!/usr/bin/env python3
"""Deterministic builder and validator for Official OpenDash Updates (`UpdatesV1`) static feeds."""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import re
import stat
import sys
import tempfile
import zipfile
from urllib.parse import urlsplit
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Any

SCHEMA_VERSION = 1
MAX_THEME_ZIP_BYTES = 64 * 1024 * 1024
MAX_PLUGIN_ZIP_BYTES = 5 * 1024 * 1024
MAX_FEED_LIFETIME_HOURS = 30 * 24
FIXED_ZIP_TIME = (2026, 1, 1, 0, 0, 0)

PACKAGE_ID_RE = re.compile(r"^[a-z0-9][a-z0-9-]{1,62}[a-z0-9]$")
SLUG_RE = re.compile(r"^[a-z0-9_-]{1,64}$")
SHA256_RE = re.compile(r"^[0-9a-f]{64}$")
SEMVER_RE = re.compile(
    r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)"
    r"(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$"
)

IGNORED_DEV_DIRS = {
    "node_modules",
    "src",
    "dist",
    "target",
    ".git",
    ".vscode",
    ".idea",
    ".next",
    ".nuxt",
    ".cache",
}
PROTECTED_THEME_PREFIXES = (
    "assets/",
    "blocks/",
    "template-part/",
    "page-layouts/",
    "patterns/",
    "languages/",
    "icons/",
    "templates/",
)
IGNORED_ROOT_BUILD_FILES = {
    "package.json",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lockb",
    "bun.lock",
    "tsconfig.json",
    "jsconfig.json",
    ".ds_store",
    "thumbs.db",
}
IGNORED_ROOT_BUILD_PREFIXES = (
    "tailwind.config.",
    "postcss.config.",
    "vite.config.",
    "webpack.config.",
    "eslint.config.",
    "prettier.config.",
    "build",
)
IGNORED_ROOT_EXTENSIONS = {
    "mjs",
    "ts",
    "mts",
    "cts",
    "cjs",
    "sh",
    "py",
    "rb",
    "php",
    "yml",
    "yaml",
    "toml",
    "lock",
    "log",
    "map",
    "swp",
    "swo",
    "bak",
}
OS_JUNK_NAMES = {".ds_store", "thumbs.db", "desktop.ini"}


def validate_package_id(value: str) -> None:
    if not isinstance(value, str) or value in {"core", "legacy"} or not PACKAGE_ID_RE.match(value):
        raise ValueError(f"Invalid package_id: {value!r}")


def validate_slug(value: str) -> None:
    if not isinstance(value, str) or value in {"revisions", "archives"} or not SLUG_RE.match(value):
        raise ValueError(f"Invalid slug: {value!r}")


def validate_semver(value: str) -> None:
    if not isinstance(value, str) or len(value) > 64 or not SEMVER_RE.match(value):
        raise ValueError(f"Invalid SemVer 2.0.0 version: {value!r}")


def is_ignored_theme_entry(rel_path: str, is_dir: bool) -> bool:
    norm = rel_path.strip("/")
    if not norm:
        return False
    name = norm.rsplit("/", 1)[-1]
    name_lower = name.lower()
    if not is_dir and name_lower in OS_JUNK_NAMES:
        return True
    top = norm.split("/", 1)[0]
    if any(norm.startswith(prefix) for prefix in PROTECTED_THEME_PREFIXES):
        return False
    if top.startswith(".") or name.startswith("."):
        return True
    if is_dir and top in IGNORED_DEV_DIRS:
        return True
    if top in IGNORED_DEV_DIRS and "/" in norm:
        return True
    if is_dir or "/" in norm:
        return False
    if name_lower in {"readme.md", "changelog.md", "license", "license.md", "license.txt"} or name_lower.endswith(
        (".md", ".txt")
    ):
        return True
    if name_lower in IGNORED_ROOT_BUILD_FILES:
        return True
    if (
        name_lower != "functions.js"
        and any(name_lower.startswith(prefix) for prefix in IGNORED_ROOT_BUILD_PREFIXES)
        and name_lower.endswith((".js", ".mjs", ".cjs", ".ts"))
    ):
        return True
    if "." in name_lower and name_lower.rsplit(".", 1)[-1] in IGNORED_ROOT_EXTENSIONS:
        return True
    return False


def compute_canonical_file_map_digest(files: dict[str, bytes]) -> str:
    hasher = hashlib.sha256()
    for rel_path in sorted(files.keys(), key=lambda key: key.encode("utf-8")):
        content = files[rel_path]
        file_hex = hashlib.sha256(content).hexdigest()
        hasher.update(rel_path.encode("utf-8"))
        hasher.update(b"\0")
        hasher.update(file_hex.encode("ascii"))
        hasher.update(b"\0")
        hasher.update(len(content).to_bytes(8, "little"))
        hasher.update(b"\n")
    return hasher.hexdigest()


def collect_files_from_dir(root: Path, kind: str) -> dict[str, bytes]:
    if root.is_symlink() or not root.is_dir():
        raise ValueError(f"Package source directory invalid or symlink: {root}")
    out: dict[str, bytes] = {}

    def walk(cur: Path, prefix: str) -> None:
        for entry in sorted(cur.iterdir(), key=lambda p: p.name):
            if entry.is_symlink():
                raise ValueError(f"Symlink forbidden in {kind} directory: {entry}")
            rel = f"{prefix}/{entry.name}" if prefix else entry.name
            is_dir = entry.is_dir()
            if kind == "theme":
                if is_ignored_theme_entry(rel, is_dir):
                    continue
                if entry.name.startswith("."):
                    raise ValueError(f"Hidden entry forbidden in theme: {rel}")
            else:
                if not is_dir and entry.name.lower() in OS_JUNK_NAMES:
                    continue
                if entry.name.startswith("."):
                    raise ValueError(f"Hidden entry forbidden in plugin: {rel}")
            if is_dir:
                walk(entry, rel)
            elif entry.is_file():
                out[rel] = entry.read_bytes()
            else:
                raise ValueError(f"Unsupported non-regular file: {entry}")

    walk(root, "")
    return out


def collect_files_from_zip(zip_path: Path, kind: str) -> dict[str, bytes]:
    if zip_path.is_symlink() or not zip_path.is_file():
        raise ValueError(f"Package ZIP invalid or symlink: {zip_path}")
    raw = zip_path.read_bytes()
    max_bytes = MAX_THEME_ZIP_BYTES if kind == "theme" else MAX_PLUGIN_ZIP_BYTES
    if not raw or len(raw) > max_bytes:
        raise ValueError(f"ZIP {zip_path} exceeds size limit ({max_bytes} bytes)")
    out: dict[str, bytes] = {}
    with zipfile.ZipFile(io.BytesIO(raw), "r") as zf:
        for info in zf.infolist():
            mode = (info.external_attr >> 16) & 0o170000
            if mode == stat.S_IFLNK:
                raise ValueError(f"Symlink forbidden inside ZIP: {info.filename}")
            rel = info.filename.replace("\\", "/")
            if not rel or rel.startswith("/") or ".." in rel.split("/"):
                raise ValueError(f"Unsafe ZIP member path: {info.filename}")
            if info.is_dir():
                continue
            leaf = rel.rsplit("/", 1)[-1].lower()
            if kind == "theme":
                if is_ignored_theme_entry(rel, False):
                    continue
            elif leaf in OS_JUNK_NAMES:
                continue
            if rel in out:
                raise ValueError(f"Duplicate ZIP member: {rel}")
            out[rel] = zf.read(info)
    return out


def write_deterministic_zip(dest_path: Path, files: dict[str, bytes], max_bytes: int) -> tuple[str, int]:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        for rel_path in sorted(files.keys(), key=lambda key: key.encode("utf-8")):
            zinfo = zipfile.ZipInfo(filename=rel_path, date_time=FIXED_ZIP_TIME)
            zinfo.compress_type = zipfile.ZIP_DEFLATED
            zinfo.external_attr = 0o644 << 16
            zf.writestr(zinfo, files[rel_path])
    zip_bytes = buf.getvalue()
    if not zip_bytes or len(zip_bytes) > max_bytes:
        raise ValueError(f"Packed ZIP {dest_path.name} is empty or exceeds {max_bytes} bytes")
    dest_path.parent.mkdir(parents=True, exist_ok=True)
    dest_path.write_bytes(zip_bytes)
    return hashlib.sha256(zip_bytes).hexdigest(), len(zip_bytes)


def build_package_entry(
    spec: dict[str, Any],
    kind: str,
    config_dir: Path,
    v1_dir: Path,
) -> dict[str, Any]:
    src_raw = spec.get("source")
    if not isinstance(src_raw, str) or not src_raw.strip():
        raise ValueError(f"{kind} entry missing 'source'")
    src_path = Path(src_raw)
    if not src_path.is_absolute():
        src_path = (config_dir / src_path).resolve()

    if src_path.is_dir():
        files = collect_files_from_dir(src_path, kind)
    elif src_path.suffix == ".zip":
        files = collect_files_from_zip(src_path, kind)
    else:
        raise ValueError(f"Unsupported package source (expected dir or .zip): {src_path}")

    if kind == "theme":
        raw_manifest = files.get("theme.json")
        if raw_manifest is None:
            raise ValueError(f"Theme {src_path} is missing theme.json")
        manifest = json.loads(raw_manifest.decode("utf-8"))
        package_id = manifest.get("theme_id")
        if not isinstance(package_id, str):
            raise ValueError(f"Theme {src_path} missing string theme_id")
        max_bytes = MAX_THEME_ZIP_BYTES
        rel_zip_dir = "packages/themes"
    else:
        raw_manifest = files.get("manifest.json")
        if raw_manifest is None:
            raise ValueError(f"Plugin {src_path} is missing manifest.json")
        manifest = json.loads(raw_manifest.decode("utf-8"))
        if manifest.get("manifest_schema") != 4:
            raise ValueError(
                f"Official feed plugin {src_path} MUST use manifest_schema == 4 (got {manifest.get('manifest_schema')!r})"
            )
        package_id = manifest.get("id")
        if not isinstance(package_id, str):
            raise ValueError(f"Plugin {src_path} missing string id")
        max_bytes = MAX_PLUGIN_ZIP_BYTES
        rel_zip_dir = "packages/plugins"

    validate_package_id(package_id)
    slug = spec.get("slug") or package_id
    validate_slug(slug)
    version = manifest.get("version")
    if not isinstance(version, str):
        raise ValueError(f"Package {package_id} missing version string")
    validate_semver(version)
    name = spec.get("name") or manifest.get("name") or package_id
    if not isinstance(name, str) or not name.strip():
        raise ValueError(f"Package {package_id} missing name")

    min_cms = spec.get("min_cms_version")
    if min_cms is not None:
        validate_semver(min_cms)

    known_digests = spec.get("known_version_digests") or {}
    if not isinstance(known_digests, dict) or len(known_digests) > 32:
        raise ValueError(f"Package {package_id} has invalid known_version_digests")
    for kver, kdig in known_digests.items():
        validate_semver(kver)
        if not isinstance(kdig, str) or not SHA256_RE.match(kdig):
            raise ValueError(f"Package {package_id} has invalid known_version_digests[{kver!r}]")

    content_digest = compute_canonical_file_map_digest(files)
    zip_rel = f"{rel_zip_dir}/{slug}-{version}.zip"
    zip_sha256, zip_size_bytes = write_deterministic_zip(v1_dir / zip_rel, files, max_bytes)

    entry: dict[str, Any] = {
        "kind": kind,
        "package_id": package_id,
        "slug": slug,
        "name": name,
        "version": version,
        "security_advisory": bool(spec.get("security_advisory", False)),
        "download_url": zip_rel,
        "zip_sha256": zip_sha256,
        "zip_size_bytes": zip_size_bytes,
        "content_digest": content_digest,
        "known_version_digests": known_digests,
    }
    if min_cms is not None:
        entry["min_cms_version"] = min_cms
    if spec.get("released_at"):
        entry["released_at"] = spec["released_at"]
    if spec.get("changelog_summary"):
        entry["changelog_summary"] = spec["changelog_summary"]
    if spec.get("release_url"):
        entry["release_url"] = spec["release_url"]
    return entry


def resolve_v1_dir(output_dir: Path) -> Path:
    if output_dir.name == "updates-v1" or (
        output_dir.name == "v1" and output_dir.parent.name == "updates"
    ):
        return output_dir
    return output_dir / "updates" / "v1"


def build_feed(
    config_path: Path,
    output_dir: Path,
    sequence_override: int | None = None,
    expires_hours: int = 168,
) -> dict[str, Any]:
    if not (1 <= expires_hours <= MAX_FEED_LIFETIME_HOURS):
        raise ValueError(f"--expires-hours must be between 1 and {MAX_FEED_LIFETIME_HOURS}")
    cfg = json.loads(config_path.read_text(encoding="utf-8"))
    core = cfg.get("core")
    if not isinstance(core, dict):
        raise ValueError("Feed config missing 'core' object")
    validate_semver(core.get("latest_version", ""))
    if not isinstance(core.get("release_url"), str) or not core["release_url"].startswith(
        ("https://", "http://127.0.0.1", "http://localhost")
    ):
        raise ValueError("Feed config core.release_url must be HTTPS (or loopback HTTP for tests)")

    sequence = sequence_override if sequence_override is not None else int(cfg.get("sequence", 1))
    if sequence < 1:
        raise ValueError("Feed sequence must be >= 1")

    now = datetime.now(timezone.utc).replace(microsecond=0)
    generated_at = cfg.get("generated_at") or now.isoformat().replace("+00:00", "Z")
    expires_at = cfg.get("expires_at") or (now + timedelta(hours=expires_hours)).isoformat().replace(
        "+00:00", "Z"
    )

    v1_dir = resolve_v1_dir(output_dir)
    v1_dir.mkdir(parents=True, exist_ok=True)
    config_dir = config_path.parent
    packages: list[dict[str, Any]] = []
    seen_keys: set[tuple[str, str]] = set()
    for kind, key in (("theme", "themes"), ("plugin", "plugins")):
        items = cfg.get(key) or []
        if not isinstance(items, list):
            raise ValueError(f"Feed config '{key}' must be a list")
        for spec in items:
            if not isinstance(spec, dict):
                raise ValueError(f"Feed config '{key}' entry must be an object")
            entry = build_package_entry(spec, kind, config_dir, v1_dir)
            pair = (entry["kind"], entry["package_id"])
            if pair in seen_keys:
                raise ValueError(f"Duplicate package in config: {pair[0]}:{pair[1]}")
            seen_keys.add(pair)
            packages.append(entry)

    index = {
        "schema_version": SCHEMA_VERSION,
        "sequence": sequence,
        "generated_at": generated_at,
        "expires_at": expires_at,
        "core": {
            "latest_version": core["latest_version"],
            "released_at": core.get("released_at") or generated_at,
            "security_advisory": bool(core.get("security_advisory", False)),
            "release_url": core["release_url"],
            "changelog_highlights": list(core.get("changelog_highlights") or []),
        },
        "packages": packages,
    }
    index_path = v1_dir / "index.json"
    index_path.write_text(json.dumps(index, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return {"v1_dir": str(v1_dir), "index_path": str(index_path), "sequence": sequence, "packages": len(packages)}


def archive_path(root: Path, kind: str, download: str, base_url: str | None = None) -> Path:
    """Resolve a package locally. Never fetch an index-supplied URL."""
    if kind not in ("theme", "plugin"):
        raise ValueError("Unknown package kind")
    relative = download
    if base_url:
        base = urlsplit(base_url)
        if (base.scheme != "https" or not base.hostname or base.username is not None
                or not re.fullmatch(r"https://[A-Za-z0-9.-]+(?::[0-9]+)?/(?:[A-Za-z0-9_-]+/)*", base_url)
                or base.port == 0):
            raise ValueError("Expected trusted HTTPS --base-url ending with /")
        relative = download.removeprefix(base_url)
    if not re.fullmatch(rf"packages/{kind}s/[A-Za-z0-9_-][A-Za-z0-9_.+-]*[.]zip", relative):
        raise ValueError(f"Unsafe download_url or missing trusted --base-url: {download}")
    target = (root / relative).resolve()
    if target.parent != root.resolve() / "packages" / f"{kind}s" or not target.is_file():
        raise ValueError(f"Missing or out-of-scope package archive: {target}")
    return target


def check_built_feed(output_dir: Path, base_url: str | None = None) -> dict[str, Any]:
    v1_dir = resolve_v1_dir(output_dir)
    index_path = v1_dir / "index.json"
    if not index_path.is_file():
        raise ValueError(f"Missing index.json at {index_path}")
    index = json.loads(index_path.read_text(encoding="utf-8"))
    if index.get("schema_version") != SCHEMA_VERSION or int(index.get("sequence", 0)) < 1:
        raise ValueError("Invalid index schema_version or sequence")
    return check_packages(v1_dir, index, base_url)


def check_packages(v1_dir, index, base_url=None):
    validate_semver(index["core"]["latest_version"])
    packages = index.get("packages") or []
    seen = set()
    for pkg in packages:
        identity = (pkg["kind"], pkg["package_id"])
        if identity in seen:
            raise ValueError(f"Duplicate package: {identity}")
        seen.add(identity)
        kind = pkg["kind"]
        validate_package_id(pkg["package_id"])
        validate_slug(pkg["slug"])
        validate_semver(pkg["version"])
        dl = pkg["download_url"]
        zip_path = archive_path(v1_dir, kind, dl, base_url)
        limit = MAX_THEME_ZIP_BYTES if kind == "theme" else MAX_PLUGIN_ZIP_BYTES
        if zip_path.stat().st_size > limit:
            raise ValueError(f"Oversized package: {dl}")
        raw_zip = zip_path.read_bytes()
        if len(raw_zip) != pkg["zip_size_bytes"]:
            raise ValueError(f"Size mismatch for {dl}")
        if hashlib.sha256(raw_zip).hexdigest() != pkg["zip_sha256"]:
            raise ValueError(f"zip_sha256 mismatch for {dl}")
        files = collect_files_from_zip(zip_path, kind)
        if kind == "plugin":
            manifest = json.loads(files["manifest.json"].decode("utf-8"))
            if manifest.get("manifest_schema") != 4:
                raise ValueError(f"Plugin {pkg['package_id']} is not manifest_schema 4")
        else:
            manifest = json.loads(files["theme.json"])
        identity_key = "id" if kind == "plugin" else "theme_id"
        if manifest.get(identity_key) != pkg["package_id"] or manifest.get("version") != pkg["version"]:
            raise ValueError(f"Manifest mismatch for {dl}")
        actual_digest = compute_canonical_file_map_digest(files)
        if actual_digest != pkg["content_digest"]:
            raise ValueError(f"content_digest mismatch for {pkg['package_id']}")
    return {"ok": True, "v1_dir": str(v1_dir), "packages_checked": len(packages)}


def run_self_test() -> None:
    with tempfile.TemporaryDirectory(prefix="opendash-updates-feed-") as tmp_str:
        root = Path(tmp_str)
        theme_dir = root / "src" / "editorial-folio"
        theme_dir.mkdir(parents=True)
        (theme_dir / "theme.json").write_text(
            json.dumps({"theme_id": "editorial-folio", "name": "Editorial Folio", "version": "1.2.0"}),
            encoding="utf-8",
        )
        (theme_dir / "index.html").write_text("<h1>Hello</h1>\n", encoding="utf-8")
        (theme_dir / ".DS_Store").write_bytes(b"ignored-finder")
        (theme_dir / "README.md").write_text("# ignored docs\n", encoding="utf-8")

        plugin_dir = root / "src" / "opendash-seo"
        plugin_dir.mkdir(parents=True)
        (plugin_dir / "manifest.json").write_text(
            json.dumps(
                {
                    "manifest_schema": 4,
                    "id": "opendash-seo",
                    "name": "OpenDash SEO",
                    "version": "1.0.1",
                    "description": "Official SEO helper",
                    "entrypoint": "plugin.js",
                    "permissions": {},
                }
            ),
            encoding="utf-8",
        )
        (plugin_dir / "plugin.js").write_text("export default function(){}\n", encoding="utf-8")
        (plugin_dir / "Thumbs.db").write_bytes(b"ignored-windows")

        cfg_path = root / "feed-config.json"
        cfg_path.write_text(
            json.dumps(
                {
                    "sequence": 7,
                    "core": {
                        "latest_version": "0.2.0",
                        "security_advisory": True,
                        "release_url": "https://github.com/OpenDash-CMS/opendash-cms/releases/tag/v0.2.0",
                        "changelog_highlights": ["Official Update Center"],
                    },
                    "themes": [{"source": "src/editorial-folio", "min_cms_version": "0.1.1"}],
                    "plugins": [{"source": "src/opendash-seo", "min_cms_version": "0.1.1"}],
                }
            ),
            encoding="utf-8",
        )

        out_dir = root / "dist"
        built = build_feed(cfg_path, out_dir, sequence_override=None, expires_hours=168)
        assert built["packages"] == 2
        assert built["sequence"] == 7

        checked = check_built_feed(out_dir)
        assert checked["ok"] and checked["packages_checked"] == 2

        idx = json.loads((out_dir / "updates" / "v1" / "index.json").read_text(encoding="utf-8"))
        # Verify canonical digest manually against raw non-ignored bytes
        assert len(idx["packages"]) == 2
        theme_pkg = next(p for p in idx["packages"] if p["kind"] == "theme")
        expected_theme_digest = compute_canonical_file_map_digest(
            {
                "theme.json": (theme_dir / "theme.json").read_bytes(),
                "index.html": (theme_dir / "index.html").read_bytes(),
            }
        )
        assert theme_pkg["content_digest"] == expected_theme_digest

        direct_v1 = root / "updates-v1"
        assert resolve_v1_dir(direct_v1) == direct_v1
        built_direct = build_feed(cfg_path, direct_v1, sequence_override=None, expires_hours=168)
        assert Path(built_direct["v1_dir"]) == direct_v1
        checked_direct = check_built_feed(direct_v1)
        assert checked_direct["ok"] and checked_direct["packages_checked"] == 2

        base = "https://example.org/updates/v1/"
        for pkg in idx["packages"]:
            pkg["download_url"] = base + pkg["download_url"]
        (direct_v1 / "index.json").write_text(json.dumps(idx), encoding="utf-8")
        assert check_built_feed(direct_v1, base)["packages_checked"] == 2
        path = theme_pkg["download_url"]
        for bad, trusted in [(path, None), (path, "https://other.org/updates/v1/"),
                             (path, "https://example.org/updates/"), (path + "?", base),
                             (path + "#", base), (path.replace("themes/", "themes/../"), base),
                             (path.replace("themes/", "themes/%2e%2e/"), base),
                             (path.replace("https://", "https://user@"), base)]:
            try:
                archive_path(direct_v1, "theme", bad, trusted)
            except ValueError:
                continue
            raise AssertionError(bad)

        theme_pkg["version"] = "1.2.2"
        (direct_v1 / "index.json").write_text(json.dumps(idx), encoding="utf-8")
        try:
            check_built_feed(direct_v1, base)
        except ValueError as err:
            assert "Manifest mismatch" in str(err)
        else:
            raise AssertionError("Expected manifest rejection")
        if sys.platform != "win32":
            link = direct_v1 / "packages/themes/link.zip"
            link.symlink_to(cfg_path)
            try:
                archive_path(direct_v1, "theme", "packages/themes/link.zip")
            except ValueError:
                pass
            else:
                raise AssertionError("Expected symlink rejection")

        # Reject schema-3 plugins from official feed
        (plugin_dir / "manifest.json").write_text(
            json.dumps(
                {
                    "manifest_schema": 3,
                    "id": "opendash-seo",
                    "name": "OpenDash SEO",
                    "version": "1.0.1",
                    "description": "Legacy",
                    "entrypoint": "plugin.js",
                    "permissions": {},
                }
            ),
            encoding="utf-8",
        )
        try:
            build_feed(cfg_path, out_dir)
        except ValueError as exc:
            assert "manifest_schema == 4" in str(exc)
        else:
            raise AssertionError("Expected manifest_schema 3 plugin to fail build_feed")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--config", type=Path, help="Path to feed-config.json")
    parser.add_argument("--output-dir", type=Path, help="Output site/feed directory")
    parser.add_argument("--sequence", type=int, help="Override monotonic sequence number")
    parser.add_argument("--expires-hours", type=int, default=168, help="Feed validity hours (<= 720)")
    parser.add_argument("--base-url", help="Trusted HTTPS feed directory for absolute Hub URLs (offline)")
    parser.add_argument("--check", action="store_true", help="Validate built feed archives and digests")
    parser.add_argument("--self-test", action="store_true", help="Run built-in unit self-test")
    parser.add_argument("--json", action="store_true", help="Emit JSON output")
    args = parser.parse_args()

    try:
        if args.self_test:
            run_self_test()
            payload = {"ok": True, "self_test": "passed"}
            print(json.dumps(payload) if args.json else "PASS build-updates-feed self-test")
            return 0
        if args.check:
            if not args.output_dir:
                raise ValueError("--check requires --output-dir (unless --self-test)")
            res = check_built_feed(args.output_dir, args.base_url)
            print(json.dumps(res) if args.json else f"PASS check {res['v1_dir']} ({res['packages_checked']} packages)")
            return 0
        if not args.config or not args.output_dir:
            parser.error("Provide --config and --output-dir, or --check, or --self-test")
        res = build_feed(args.config, args.output_dir, args.sequence, args.expires_hours)
        print(
            json.dumps(res)
            if args.json
            else f"Built feed {res['v1_dir']} (sequence={res['sequence']}, packages={res['packages']})"
        )
        return 0
    except Exception as exc:
        if args.json:
            print(json.dumps({"ok": False, "error": str(exc)}))
        else:
            print(f"Error: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
