"""Compare pinned inputs with reviewed evidence. No inference of rights from authorship."""
import argparse
import base64
import hashlib
import json
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
POLICY = ROOT / "docs/operations/licensing/policy.json"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def inventory(root):
    cargo = tomllib.loads((root / "cms/Cargo.lock").read_text())
    npm = read(root / "cms/admin/package-lock.json")["packages"]
    rows = {}
    for item in cargo["package"]:
        if "source" in item:
            if not item["source"].startswith("registry+") or not item.get("checksum"):
                raise ValueError("unmapped Cargo source")
            key = f"cargo:{item['name']}@{item['version']}"
            if key in rows:
                raise ValueError("ambiguous crate")
            rows[key] = [item["source"], item["checksum"]]
    for key, item in npm.items():
        if key:
            sri = item["integrity"]
            if not sri.startswith("sha512-") or len(base64.b64decode(sri[7:], validate=True)) != 64:
                raise ValueError("invalid npm digest")
            rows[f"npm:{key}@{item['version']}"] = [item["resolved"], sri, item.get("license")]
    return rows


def check(policy, rights, observed):
    issues = []
    if policy.get("schema") != 1 or policy.get("core") != "GPL-2.0-or-later" or policy.get("combined") != "GPL-3.0-only":
        issues.append("unexpected policy")
    expected = rights["inputs"]
    for name in sorted(set(expected) | set(observed)):
        if expected.get(name) != observed.get(name):
            issues.append(f"input drift: {name}")
    for key in ("contributors", "assets", "vendor", "generated", "data", "native", "image", "source"):
        row = rights["reviews"].get(key, {})
        if row.get("status") != "cleared" or not row.get("evidence") or not row.get("reviewer_role"):
            issues.append(f"pending: {key}")
    return issues


def verify_tree(root, receipt):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=root, text=True).strip()
    if git("status", "--porcelain") or git("rev-parse", "HEAD^{tree}") != receipt["tree"]:
        raise ValueError("tree drift")
    if receipt["commit"] != git("rev-parse", "HEAD") or not receipt.get("owner_review"):
        raise ValueError("missing approval for commit")
    if sha((root / "docs/operations/licensing/policy.json").read_bytes()) != receipt["policy"]:
        raise ValueError("policy drift")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--policy", type=Path, default=POLICY)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--receipt", type=Path)
    args = ap.parse_args()
    try:
        observed = inventory(ROOT)
        issues = check(read(args.policy), read(args.policy.with_name("rights.json")), observed)
        if args.receipt:
            verify_tree(ROOT, read(args.receipt))
        elif args.check:
            issues.append("missing external approval receipt")
        print(json.dumps({"inputs": len(observed), "issues": issues}, sort_keys=True))
        return int(bool(issues))
    except (OSError, ValueError, KeyError, TypeError, subprocess.CalledProcessError) as e:
        print(json.dumps({"error": str(e)}))
        return 2


if __name__ == "__main__":
    sys.exit(main())
