"""Generate or evaluate a QA checklist against independent release inputs."""
import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

COMMON = "validation navigation design editing accessibility seo performance".split()
PROFILES = {"content": [], "service": ["forms"],
            "shop": "catalog product cart checkout account order".split()}
DELIVERY = {"theme": "install rights contents dependencies".split(),
            "site": "backup recovery preview impact".split()}
WIDTHS = (1440, 1024, 390, 320)
STATES = {"PASS", "FAIL", "BLOCKED", "NOT RUN", "NOT APPLICABLE"}


def unique(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError
    return result


def require(condition):
    if not condition:
        raise ValueError


def label(value):
    return isinstance(value, str) and re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]{0,127}", value)


def required(meta):
    require(type(meta["version"]) is int and meta["version"] == 1)
    require(label(meta["target"]) and label(meta["revision"]))
    require(type(meta["forms"]) is bool)
    require(meta["profile"] != "service" or meta["forms"])
    routes = meta["routes"]
    require(isinstance(routes, list) and routes and all(map(label, routes)))
    require(len(routes) == len(set(routes)))
    if meta["delivery"] == "theme":
        require(re.fullmatch("[0-9a-f]{64}", meta["sha256"]))
    else:
        require(meta["sha256"] is None)
    ids = COMMON + PROFILES[meta["profile"]] + DELIVERY[meta["delivery"]]
    if meta["forms"] and "forms" not in ids:
        ids.append("forms")
    return ids + [f"render:{route}:{width}" for route in sorted(routes) for width in WIDTHS]


def template(meta):
    rows = [{"id": key, "status": "NOT RUN", "evidence": "", "reason": ""}
            for key in required(meta)]
    return dict(meta, checks=rows)


def evaluate(report, expected):
    needed = set(required(expected))
    require(isinstance(report, dict) and set(report) == set(expected) | {"checks"})
    declared = set(required(report))
    require(isinstance(report["checks"], list))
    hold = []
    for key, value in expected.items():
        actual = report[key]
        if (set(actual) != set(value) if key == "routes" else actual != value):
            hold.append("mismatch:" + key)
    seen = set()
    for row in report["checks"]:
        require(isinstance(row, dict) and set(row) == {"id", "status", "evidence", "reason"})
        key, state = row["id"], row["status"]
        require(isinstance(key, str) and key not in seen and state in STATES)
        require(key in declared or (key.startswith("optional:") and label(key[9:])))
        seen.add(key)
        evidence, reason = row["evidence"], row["reason"]
        require(evidence == "" or label(evidence))
        require(isinstance(reason, str) and len(reason) <= 240)
        if state == "PASS" and evidence:
            continue
        if state == "NOT APPLICABLE" and key.startswith("optional:") and reason.strip():
            continue
        hold.append(key)
    hold.extend(needed - seen)
    return sorted(set(hold))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["template", "evaluate"])
    for name in ("target", "revision"):
        parser.add_argument("--" + name, required=True)
    parser.add_argument("--profile", choices=PROFILES, required=True)
    parser.add_argument("--delivery", choices=DELIVERY, required=True)
    parser.add_argument("--route", action="append", required=True)
    parser.add_argument("--forms", action="store_true")
    parser.add_argument("--zip", type=Path)
    args = parser.parse_args()
    try:
        require(bool(args.zip) == (args.delivery == "theme"))
        digest = None
        if args.zip:
            sha = hashlib.sha256()
            with args.zip.open("rb") as f:
                for chunk in iter(lambda: f.read(1048576), b""):
                    sha.update(chunk)
            digest = sha.hexdigest()
        meta = dict(version=1, target=args.target, revision=args.revision, profile=args.profile,
                    delivery=args.delivery, forms=args.forms or args.profile == "service", routes=args.route, sha256=digest)
        if args.command == "template":
            print(json.dumps(template(meta), indent=2))
            return 0
        hold = evaluate(json.load(sys.stdin, object_pairs_hook=unique), meta)
        print(json.dumps({"qa": "HOLD" if hold else "PASS", "issues": hold}))
        return int(bool(hold))
    except (OSError, ValueError, TypeError, KeyError, RecursionError):
        print("Invalid QA input or inaccessible artifact", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
