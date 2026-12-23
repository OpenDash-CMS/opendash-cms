"""Compare Hub bytes to an independently reviewed release manifest and monitor both feeds."""
import argparse
import hashlib
import json
import sys
import tempfile
from datetime import datetime, timedelta, timezone
from pathlib import Path
from urllib.request import HTTPRedirectHandler, Request, build_opener

from updates_readiness import BASE, builder, health, signed_index

V2 = "https://opendashcms.com/updates/v2/"
MANIFEST = Path(__file__).resolve().parents[2] / "docs/operations/updates/approved-v2.json"


def unique(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("Duplicate field")
    return result


def snapshot(index):
    packages = []
    for p in index["packages"]:
        kind, name, version = p["kind"], p["package_id"], p["version"]
        builder["validate_package_id"](name)
        builder["validate_semver"](version)
        path = f"packages/{kind}s/{name}-{version}.zip"
        url = p["download_url"]
        if index["schema_version"] == 1:
            url = url.removeprefix(BASE)
        if kind not in ("theme", "plugin") or url != path:
            raise ValueError("Unexpected ZIP path")
        packages.append(dict(p, download_url=path))
    packages.sort(key=lambda p: (p["kind"], p["package_id"]))
    if len(packages) > 500 or len({(p["kind"], p["package_id"]) for p in packages}) != len(packages):
        raise ValueError("Invalid package count or duplicate")
    return dict(core=index["core"], packages=packages)


def envelope(index):
    if (set(index) != {"schema_version", "sequence", "generated_at", "core", "packages"}
            or index["schema_version"] != 2 or type(index["sequence"]) is not int
            or not 0 < index["sequence"] < 2**64 or not index["generated_at"].endswith("Z")
            or datetime.fromisoformat(index["generated_at"].replace("Z", "+00:00"))
            > datetime.now(timezone.utc) + timedelta(seconds=300)):
        raise ValueError("Invalid V2 envelope")
    return snapshot(index)


def validate(root, index):
    envelope(index)
    return builder["check_packages"](root, index)


def prepare_request(source, expected, approved):
    """Construct the Hub input only. The Hub owns V2 serialization."""
    schema = 2 if expected else 1
    raw = (source / "index.json").read_bytes()
    index = signed_index(source, schema)
    if json.loads(raw, object_pairs_hook=unique) != index:
        raise ValueError("Source changed")
    digest = hashlib.sha256(raw).hexdigest()
    if schema == 1:
        from updates_readiness import lifetime
        if lifetime(index, datetime.now(timezone.utc)) <= timedelta(0):
            raise ValueError("Renew V1 before bootstrapping")
        current = snapshot(index)
        if current != approved:
            raise ValueError("Bootstrap requires the exact approved V1 snapshot")
    else:
        current = envelope(index)
        if index["sequence"] != expected:
            raise ValueError("Unexpected V2 sequence")
    if snapshot(dict(approved, schema_version=2)) != approved:
        raise ValueError("Manifest is not normalized")
    old = {(p["kind"], p["package_id"]): p for p in current["packages"]}
    changes = []
    for p in approved["packages"]:
        if old.pop((p["kind"], p["package_id"]), None) != p:
            changes.append(p)
    if old:
        raise ValueError("Missing previously published packages")
    delta = {"packages": changes}
    if current["core"] != approved["core"]:
        delta["core"] = approved["core"]
    return dict(expected_sequence=expected, expected_sha256=digest if expected else None,
                bootstrap_v1_sha256=None if expected else digest, delta=delta)


def candidate(response, approved, output, expected):
    raw = response["raw_index_json"].encode()
    index = json.loads(raw, object_pairs_hook=unique)
    if (len(raw) > 2097152 or hashlib.sha256(raw).hexdigest() != response["raw_sha256"]
            or envelope(index) != approved or response["sequence"] != index["sequence"]
            or type(response["unchanged"]) is not bool
            or index["sequence"] != expected + int(not response["unchanged"])):
        raise ValueError("Hub candidate differs from approved release or sequence")
    if not response["unchanged"]:
        with output.open("xb") as f:
            f.write(raw)
    return {"unchanged": response["unchanged"], "sha256": response["raw_sha256"]}


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def fetch(url, path, limit):
    request = Request(url, headers={"User-Agent": "OpenDash-Updates-Readiness/2"})
    with build_opener(NoRedirect).open(request, timeout=30) as response:
        data = response.read(limit + 1)
        if response.status != 200 or len(data) > limit:
            raise ValueError("Invalid response")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def monitor(roots, approved, release, live=False):
    status, report = 0, {}
    for schema, root in enumerate(roots, 1):
        base = BASE if schema == 1 else V2
        try:
            if live:
                for name, limit in [("index.json", 2097152), ("index.json.sig", 4096)]:
                    fetch(base + name, root / name, limit)
            index = signed_index(root, schema)
            raw = (root / "index.json").read_bytes()
            if json.loads(raw, object_pairs_hook=unique) != index:
                raise ValueError("Inconsistent metadata")
            if (snapshot(index) if schema == 1 else envelope(index)) != approved:
                raise ValueError("Release manifest mismatch")
            if live:
                for p in approved["packages"]:
                    path = p["download_url"]
                    fetch(base + path, root / path, (64 if p["kind"] == "theme" else 5) * 1024**2)
            builder["check_packages"](root, index, base)
            if schema == 1:
                status, report[schema] = health(index, release, datetime.now(timezone.utc))
            else:
                from updates_readiness import published
                if (index["core"]["latest_version"] != published(release)
                        or index["core"]["release_url"] != release["html_url"]):
                    raise ValueError("Core mismatch")
                report[schema] = dict(sequence=index["sequence"])
            report[schema].update(sha256=hashlib.sha256(raw).hexdigest(), packages=len(index["packages"]))
        except Exception as exc:
            report[schema] = {"error": str(exc)}
            status = 1
    return status, report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", type=Path, default=MANIFEST)
    parser.add_argument("--release", type=Path)
    parser.add_argument("--live", action="store_true")
    parser.add_argument("--roots", nargs=2, type=Path)
    parser.add_argument("--source", type=Path)
    parser.add_argument("--prepare-response", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--expected", type=int)
    args = parser.parse_args()
    approved = json.loads(args.manifest.read_bytes(), object_pairs_hook=unique)
    if args.source and args.expected is not None and args.output:
        request = prepare_request(args.source, args.expected, approved)
        with args.output.open("x") as f:
            json.dump(request, f, ensure_ascii=False)
        return 0
    if args.prepare_response and args.output and args.expected is not None:
        result = candidate(json.loads(args.prepare_response.read_bytes(), object_pairs_hook=unique),
                           approved, args.output, args.expected)
        print(json.dumps(result))
        return 0
    if not args.release or bool(args.live) == bool(args.roots):
        parser.error("Supply --release with exactly one of --roots V1 V2 or --live")
    with tempfile.TemporaryDirectory() as tmp:
        roots = args.roots or [Path(tmp) / "v1", Path(tmp) / "v2"]
        status, report = monitor(roots, approved, json.loads(args.release.read_bytes()), args.live)
        print(json.dumps(report))
        return status


if __name__ == "__main__":
    sys.exit(main())
