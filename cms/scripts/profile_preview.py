"""Preview approved GitHub About edits locally. No network or writes."""
import argparse
import json
from pathlib import Path

PROFILE = Path(__file__).resolve().parents[2]/"docs/operations/licensing/github-profile.md"


def preview(before, current):
    changes = {}
    for line in PROFILE.read_text(encoding="utf8").splitlines():
        if not line.startswith(("| OpenDash-CMS |", "| opendash-")):
            continue
        key, previous, proposed, url = (s.strip() for s in line.strip("|").split("|"))
        org = key == "OpenDash-CMS"
        link = "blog" if org else "homepage"
        row = before[key]
        fields = ["description", link] + ([] if org else ["topics"])
        if any(row[k] != current[key][k] for k in fields):
            raise ValueError(f"metadata drift for {key}")
        if (row["description"] or "") != previous or row[link]:
            raise ValueError(f"refresh reviewed baseline for {key}")
        patch = {"description": proposed, link: url}
        if key == "opendash-cms":
            patch["topics"] = sorted(set(row["topics"]) | {"cms","rust","sqlite","self-hosted"})
        changes[key] = patch
    if len(changes) != 6:
        raise ValueError("incomplete metadata handoff")
    return changes


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("before", type=Path)
    parser.add_argument("current", type=Path)
    args = parser.parse_args()
    print(json.dumps(preview(json.loads(args.before.read_bytes()), json.loads(args.current.read_bytes())),
                     ensure_ascii=False, indent=2, sort_keys=True))
