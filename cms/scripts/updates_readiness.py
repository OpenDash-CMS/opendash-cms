"""Offline preparation of unsigned Official Updates candidates. No publishing."""
from __future__ import annotations

import argparse
import base64
import json
import re
import runpy
import shutil
import subprocess
import sys
import tempfile
from datetime import datetime, timedelta, timezone
from pathlib import Path

builder = runpy.run_path(str(Path(__file__).with_name("build-updates-feed.py")))
BASE = "https://opendashcms.com/updates/v1/"
RELEASES = "https://github.com/OpenDash-CMS/opendash-cms/releases/tag/"
# Match engine/src/updates/crypto.rs. Never read the trust anchor from the feed.
PRIMARY = "5e96f36042c1fabde54fc651723c69db0e8a9aa1732c2fcd4cf832b8b90c444d"
VERIFY = """
const {verify, createPublicKey} = require('node:crypto');
const key = createPublicKey({key:{kty:'OKP',crv:'Ed25519',x:process.argv[1]},format:'jwk'});
const data = require('node:fs').readFileSync(0);
process.exit(verify(null, data, key, Buffer.from(process.argv[2], 'base64')) ? 0 : 1);
"""


def signed_index(root, schema=1):
    if schema not in (1, 2):
        raise ValueError("Unexpected protocol")
    for name, limit in [("index.json", 2 * 1024**2), ("index.json.sig", 4096)]:
        path = root / name
        if path.is_symlink() or not path.is_file() or path.stat().st_size > limit:
            raise ValueError(f"Invalid metadata file: {name}")
    raw = (root / "index.json").read_bytes()
    signature = (root / "index.json.sig").read_bytes()
    if len(raw) > 2 * 1024**2 or len(signature) > 4096:
        raise ValueError("Oversized index or signature")
    sig = json.loads(signature)
    if (sig["schema_version"], sig["algorithm"], sig["key_id"]) != (schema, "ed25519", "opendash-2026-primary"):
        raise ValueError("Unknown signature format or key")
    key = base64.urlsafe_b64encode(bytes.fromhex(PRIMARY)).decode().rstrip("=")
    value = sig["signature_base64"]
    if len(base64.b64decode(value, validate=True)) != 64 or subprocess.run(
        ["node", "-e", VERIFY, "--", key, value], input=f"opendash-updates-v{schema}\0".encode() + raw
    ).returncode:
        raise ValueError("Official feed signature verification failed")
    index = json.loads(raw)
    if index["schema_version"] != schema or type(index["sequence"]) is not int or index["sequence"] < 1:
        raise ValueError("Invalid index or sequence")
    return index


def stable(version):
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", version):
        raise ValueError(f"Expected a stable release: {version}")
    return tuple(map(int, version.split(".")))


def published(release):
    tag = release["tag_name"]
    if (not tag.startswith("v") or release["draft"] is not False or release["prerelease"] is not False
            or not release["published_at"] or release["html_url"] != RELEASES + tag):
        raise ValueError("Expected an official published stable GitHub release")
    stable(tag[1:])
    required = {"SHA256SUMS.txt", "release-index.json"}
    for target in ("x86_64-apple-darwin", "aarch64-apple-darwin", "x86_64-unknown-linux-musl",
                   "aarch64-unknown-linux-musl", "x86_64-pc-windows-msvc"):
        required.add(f"opendash-{tag}-{target}" + (".zip" if "windows" in target else ".tar.gz"))
    assets = {a["name"] for a in release["assets"] if a["state"] == "uploaded" and a["size"] > 0}
    if required - assets:
        raise ValueError(f"Missing release assets: {sorted(required - assets)}")
    return tag[1:]


def remember(package, history):
    for version, digest in package.get("known_version_digests", {}).items():
        builder["validate_semver"](version)
        if not builder["SHA256_RE"].fullmatch(digest) or history.setdefault(version, digest) != digest:
            raise ValueError("Conflicting digest history")
    digest = package["content_digest"]
    if history.setdefault(package["version"], digest) != digest or len(history) > 32:
        raise ValueError("Conflicting or oversized digest history")


def stage_packages(index, source, catalog, dest):
    entries = {}
    for root in [source] + ([catalog] if catalog else []):
        builder["check_built_feed"](root, BASE)
        packages = json.loads((root / "index.json").read_bytes())["packages"]
        if root == source and packages != index["packages"]:
            raise ValueError("Source changed after signature check")
        for pkg in packages:
            key = (pkg["kind"], pkg["package_id"])
            if root == catalog:
                stable(pkg["version"])
            history = {}
            if key in entries:
                old = entries[key][0]
                if stable(pkg["version"]) <= stable(old["version"]) or pkg["slug"] != old["slug"]:
                    raise ValueError(f"Replacement requires a higher version and unchanged slug: {key}")
                remember(old, history)
            remember(pkg, history)
            pkg["known_version_digests"] = history
            entries[key] = (pkg, root)
    if len(entries) > 500:
        raise ValueError("Too many packages")
    for pkg, root in entries.values():
        archive = builder["archive_path"](root, pkg["kind"], pkg["download_url"], BASE)
        target = dest / pkg["download_url"].removeprefix(BASE)
        target.parent.mkdir(parents=True, exist_ok=True)
        with target.open("xb") as out, archive.open("rb") as src:
            shutil.copyfileobj(src, out)
    index["packages"] = [pkg for pkg, _ in entries.values()]


def lifetime(index, now):
    def parse(field):
        value = datetime.fromisoformat(index[field].replace("Z", "+00:00"))
        if value.tzinfo is None:
            raise ValueError("Missing timestamp offset")
        return value

    generated, expires = parse("generated_at"), parse("expires_at")
    if generated > now or not timedelta(0) < expires - generated <= timedelta(days=30):
        raise ValueError("Invalid feed lifetime")
    return expires - now


def health(index, release, now):
    remaining = lifetime(index, now)
    expected = published(release)
    core = index["core"]
    problems = []
    if remaining <= timedelta(0):
        problems.append("expired")
    elif remaining <= timedelta(hours=72):
        problems.append("renew_within_72h")
    if core["latest_version"] != expected or core["release_url"] != release["html_url"]:
        problems.append("core_mismatch")
    status = 0 if not problems else 2 if problems == ["renew_within_72h"] else 1
    return status, dict(sequence=index["sequence"], expires_at=index["expires_at"],
                        remaining_seconds=int(remaining.total_seconds()), issues=problems,
                        core=core["latest_version"], published=expected)


def prepare(source, output, sequence, release, catalog=None, hours=168):
    source = builder["resolve_v1_dir"](source).resolve()
    catalog = builder["resolve_v1_dir"](catalog).resolve() if catalog else None
    if output.is_symlink():
        raise ValueError("Staging directory cannot be a symlink")
    output = output.resolve()
    if output.exists() or any(output.is_relative_to(p) for p in (source, catalog) if p):
        raise ValueError("Choose a new staging directory outside input feeds")
    index = signed_index(source)
    if index["sequence"] != sequence or sequence >= 2**64 - 1 or not 1 <= hours <= 720:
        raise ValueError("Unexpected source sequence or invalid lifetime")
    version = published(release)
    if stable(version) < stable(index["core"]["latest_version"]):
        raise ValueError("Refusing Core downgrade")
    if version != index["core"]["latest_version"]:
        index["core"] = dict(latest_version=version, released_at=release["published_at"],
                             release_url=release["html_url"], security_advisory=False,
                             changelog_highlights=[])
    else:
        index["core"]["release_url"] = release["html_url"]
    now = datetime.now(timezone.utc).replace(microsecond=0)
    lifetime(index, now)
    index.update(sequence=sequence + 1, generated_at=now.strftime("%Y-%m-%dT%H:%M:%SZ"),
                 expires_at=(now + timedelta(hours=hours)).strftime("%Y-%m-%dT%H:%M:%SZ"))
    with tempfile.TemporaryDirectory(dir=output.parent) as temp:
        root = Path(temp) / "updates-v1"
        root.mkdir()
        stage_packages(index, source, catalog, root)
        raw = json.dumps(index, indent=2, ensure_ascii=False).encode() + b"\n"
        if len(raw) > 2 * 1024**2:
            raise ValueError("Oversized index")
        (root / "index.json").write_bytes(raw)
        builder["check_built_feed"](root, BASE)
        output.mkdir()
        root.rename(output / "updates-v1")
    return dict(unsigned=True, core=version, sequence=index["sequence"], packages=len(index["packages"]),
                expires_at=index["expires_at"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    stage = commands.add_parser("prepare")
    stage.add_argument("--source", type=Path, required=True)
    stage.add_argument("--release", type=Path, required=True)
    stage.add_argument("--expected-sequence", type=int, required=True)
    stage.add_argument("--output", type=Path, required=True)
    stage.add_argument("--catalog", type=Path, help="Reviewed delta feed with new or upgraded packages")
    stage.add_argument("--hours", type=int, default=168)
    check = commands.add_parser("health")
    check.add_argument("--source", type=Path, required=True)
    check.add_argument("--release", type=Path, required=True)
    args = parser.parse_args()
    release = json.loads(args.release.read_bytes())
    if args.command == "health":
        index = signed_index(builder["resolve_v1_dir"](args.source))
        status, report = health(index, release, datetime.now(timezone.utc))
        print(json.dumps(report))
        return status
    result = prepare(args.source, args.output, args.expected_sequence, release, args.catalog, args.hours)
    print(json.dumps(result))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(f"Readiness check failed: {error}", file=sys.stderr)
        sys.exit(1)
