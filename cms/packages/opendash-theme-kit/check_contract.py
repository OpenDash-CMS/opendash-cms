"""Single maintainer entry point for the generated catalog and portable kit."""
import argparse
import base64
import json
from pathlib import Path
import re
import subprocess
import sys

KIT = Path(__file__).resolve().parent
ROOT = KIT.parents[2]
SKILLS = ROOT / ".agents/skills"
AUTHOR = SKILLS / "opendash-theme-authoring"
CATALOG = AUTHOR / "references/core-catalog.json"
# One entry per JSON fence in document order. Partial examples have a shape contract.
EXAMPLES = {
    "blueprint-and-seed": ["blueprint_version"],
    "theme-layout": ["columns gap"],
    "remote-operations": ["name arguments", "name arguments", "content"],
    "commerce-remote": ["name arguments"] * 4 + ["duplicate", "children", "blocks"],
    "templates-and-helpers": ["my-shop-gift"],
    "remote-site-assembly": ["attributes axes variant_attributes"],
    "continuity": ["version intent phase resources"],
    "verification-matrix": ["id status evidence reason"],
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def strict_json(text):
    def unique(items):
        require(len(dict(items)) == len(items), "duplicate JSON key")
        return dict(items)

    def invalid(value):
        raise ValueError("non-finite JSON number " + value)
    return json.loads(text, object_pairs_hook=unique, parse_constant=invalid)


def check_values(value, catalog, path="$"):
    if isinstance(value, list):
        for i, element in enumerate(value):
            check_values(element, catalog, f"{path}[{i}]")
    if not isinstance(value, dict):
        return
    blocks = catalog["blocks"]
    for key in value.get("block_ids", []):
        require(key in blocks, f"{path}.block_ids: unknown {key}")
    if "use_field_set" in value:
        require(value["use_field_set"] in catalog["field_sets"], f"{path}: unknown field set")
    if "block_id" in value:
        key = value["block_id"]
        require(key in blocks, f"{path}.block_id: unknown {key}")
        fields = {f["key"]: f for f in blocks[key]["schema"]["fields"]}
        for prop, literal in value.get("props", {}).items():
            where = f"{path}.props.{prop}"
            require(prop in fields, f"{where}: unknown field on {key}")
            options = fields[prop].get("options")
            if options:
                allowed = [o["value"] for o in options]
                require(literal in allowed, f"{where}: unknown option")
    for name, item in value.items():
        if (name == "builder_blocks" or (name == "blocks" and "schema_version" in value)
                or (name == "children" and ("block_id" in value or path == "$"))):
            require(isinstance(item, list) and all(isinstance(n, dict) and "block_id" in n for n in item),
                    f"{path}.{name}: invalid block collection")
        check_values(item, catalog, f"{path}.{name}")


def check_example(value, rule, catalog):
    if rule == "children":
        value = {"children": value}
    elif rule in ("duplicate", "blocks"):
        require(value["schema_version"] == 1 and value["blocks"], "missing Builder document")
        def ids(nodes):
            for node in nodes:
                yield node["id"]
                yield from ids(node.get("children", []))
        names = list(ids(value["blocks"]))
        require((len(names) != len(set(names))) == (rule == "duplicate"), "unexpected duplicate-ID status")
    else:
        require(isinstance(value, dict) and set(rule.split()) <= value.keys(), f"expected keys {rule}")
    check_values(value, catalog)


def check_recipe(case, obj, catalog):
    starter = {"service": "opendash-starter", "shop": "opendash-storefront"}[case]
    require(obj["source_slug"] == starter and obj["new_slug"] == "demo-" + case, "recipe slug mismatch")
    require(isinstance(obj["heading"], str) and obj["heading"].strip(), "heading missing")
    bp = obj["blueprint"]
    require(bp["blueprint_version"] == 1 and bp["entries"] and bp["media"][0]["data_base64"],
            "incomplete blueprint")
    require(bp["menus"][0]["items"][1]["url"].startswith("/"), "missing detail URL")
    require(any(row["slug"] == "inquiry" for row in bp["contact_forms"]), "missing inquiry form")
    require(bp["commerce"]["products"] if case == "shop" else bp["content_types"], "missing case data")
    require("heading" in {f["key"] for f in catalog["field_sets"]["core/section_header"]["fields"]},
            "missing section_header.heading")
    require("repeater" in catalog["field_types"], "missing repeater field type")
    for asset in bp["media"]:
        require(base64.b64decode(asset["data_base64"], validate=True), "invalid inline media")
    for kind, collection, key in (("media", "media", "key"), ("form", "contact_forms", "slug")):
        known = {item[key] for item in bp[collection]}
        for ref in re.findall(r'"\$' + kind + r':([^"]+)"', json.dumps(bp)):
            require(ref in known, f"unknown {kind} reference {ref}")
    require(any(e["content_type"] == "page" and e["slug"] == "inquiry" and e["builder_blocks"]
                for e in bp["entries"]), "missing inquiry page")
    detail = bp["menus"][0]["items"][1]
    records = bp["commerce"]["products"] if case == "shop" else bp["entries"]
    require(any(detail["url"].endswith("/" + e["slug"]) and e["title"] == detail["label"]
                for e in records), "menu detail does not match a record")
    check_values(obj, catalog)


def examples():
    catalog = strict_json(CATALOG.read_text(encoding="utf-8"))
    seen = set()
    for path in SKILLS.glob("opendash-*/**/*.md"):
        text = path.read_text(encoding="utf-8")
        fences = re.findall(r"^```json[ \t]*\n(.*?)^\s*```", text, re.M | re.S)
        if not fences and not re.search(r"^```json\b", text, re.M):
            continue
        rules = EXAMPLES.get(path.stem, [])
        require(path.stem not in seen and len(fences) == len(rules) and rules
                and len(re.findall(r"^```json\b", text, re.M)) == len(rules),
                f"{path}: classify JSON fences in EXAMPLES")
        seen.add(path.stem)
        for i, (body, rule) in enumerate(zip(fences, rules), 1):
            try:
                check_example(strict_json(body), rule, catalog)
            except (LookupError, ValueError, TypeError, AttributeError) as exc:
                raise ValueError(f"{path} JSON #{i}: {exc}") from exc
    require(seen == EXAMPLES.keys(), f"missing examples {EXAMPLES.keys() - seen}")
    recipes = sorted((AUTHOR / "examples").glob("*/recipe.json"))
    require([p.parent.name for p in recipes] == ["service", "shop"], "classify recipe folders")
    for path in recipes:
        try:
            check_recipe(path.parent.name, strict_json(path.read_text(encoding="utf-8")), catalog)
        except (LookupError, ValueError, TypeError, AttributeError) as exc:
            raise ValueError(f"{path}: {exc}") from exc


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--write", action="store_true")
    args = parser.parse_args()
    cargo = ["cargo", "run", "--quiet", "--locked", "--manifest-path", "cms/Cargo.toml",
             "-p", "opendash-core", "--example", "theme_catalog", "--"]
    def run(*cmd):
        subprocess.run(cmd, cwd=ROOT, check=True)
    try:
        if args.write:
            run(*cargo, "--write")
        run(*cargo, "--check")
        examples()
        run(sys.executable, "cms/scripts/generate-icons.py", "--check")
        run(sys.executable, AUTHOR / "scripts/sync_contract_check.py")
        for flag in ("--verify", "--self-test"):
            run(sys.executable, KIT / "pack-plugin.py", flag)
        run(sys.executable, KIT / "test_contract.py")
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        print(f"Theme kit check failed: {exc}", file=sys.stderr)
        return 1
    print("PASS theme kit contracts")
    return 0


if __name__ == "__main__":
    sys.exit(main())
