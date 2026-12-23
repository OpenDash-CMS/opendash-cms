"""Compare pinned inputs with reviewed evidence. No inference of rights from authorship."""
import argparse
import base64
import csv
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


def scopes(root):
    base = root/"docs/verification/open-source-foundation-v1"
    archives = read(base/"archive-inventory.json")
    records = {}
    for kind, filename in (("cargo", "rust.tsv"), ("npm", "npm.tsv")):
        with (base/filename).open(encoding="utf8", newline="") as f:
            rows = csv.reader(f, delimiter="\t")
            header = next(rows)
            for name, version, declared, *flags in rows:
                key = f"{kind}:{name}@{version}"
                if kind == "cargo" and name.startswith("opendash-") and key not in archives:
                    continue
                if key in records or len(flags) != len(header)-3 or set(flags)-{"1", "0"}:
                    raise ValueError("malformed inventory "+key)
                if kind == "cargo":
                    targets = [t for t, bit in zip(header[3:], flags) if bit == "1"]
                else:
                    targets = ["admin-dev" if flags == ["1"] else "admin"]
                records[key] = dict(declared=declared, targets=targets, sha256=archives[key]["digest"],
                                    notice_index=sha(json.dumps(archives[key]["notices"],sort_keys=True).encode()))
    if set(archives) != set(records):
        raise ValueError("unexpected archive")
    return records


def review_inputs(rights, observed):
    issues = []
    pending = 0
    records = rights["records"]
    for key in sorted(set(records) | set(observed) | set(rights["inputs"])):
        row = records.get(key, {})
        if key not in observed or key not in rights["inputs"] or any(
                row.get(field) != value for field, value in observed[key].items()):
            issues.append("scope drift: "+key)
        status = row.get("status")
        if not (status in ("cleared", "excluded") and row.get("reviewer_role") and row.get("evidence")
                and row.get("preferred_source") and row.get("role") in ("bundled", "build", "test", "system", "data", "generated")
                and row.get("reason" if status == "excluded" else "selected")):
            pending += 1
    if pending:
        issues.append(f"pending input decisions: {pending}")
    return issues


def check(policy, rights, observed):
    issues = []
    if policy.get("sdk") != "MIT OR Apache-2.0" or policy.get("schema") != 1 or policy.get("core") != "GPL-2.0-or-later" or policy.get("combined") != "GPL-3.0-only":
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
        rights = read(args.policy.with_name("rights.json"))
        issues = check(read(args.policy), rights, observed) + review_inputs(rights, scopes(ROOT))
        from license_evidence import check_assets, validate_decisions
        if not issues:
            try:
                validate_decisions(rights)
                check_assets()
            except ValueError as error:
                issues.append(str(error))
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
