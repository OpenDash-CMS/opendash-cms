"""Offline contract tests. Run with jsonschema==4.23.0 and an OpenDash binary."""
import json
from pathlib import Path
import subprocess
import sys
from jsonschema import Draft202012Validator

root = Path(__file__).resolve().parents[1]
binary = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else root / "target/debug/opendash"
validators = {}
for kind in ("theme", "block", "builder", "field", "field-set", "plugin", "blueprint"):
    schema = json.loads(subprocess.check_output([binary, "schema", kind]))
    Draft202012Validator.check_schema(schema)
    validator = Draft202012Validator(schema)
    validators[kind] = validator

    def walk(node):
        if isinstance(node, list):
            for child in node:
                walk(child)
        if isinstance(node, dict):
            if "$ref" in node:
                assert node["$ref"].startswith("#/")
                target = schema
                for key in node["$ref"][2:].split("/"):
                    target = target[key]
            for child in node.values():
                walk(child)

    walk(schema)
for fixture in json.loads((root / "scripts/fixtures/theme-schemas/expectations.json").read_text()):
    assert validators[fixture["kind"]].is_valid(fixture["data"]) == fixture["schema"], fixture
for theme in (root / "crates/opendash-server/src/builtin_themes").glob("*/theme.json"):
    validators["theme"].validate(json.loads(theme.read_text()))
    for block in theme.parent.glob("blocks/*/block.json"):
        validators["block"].validate(json.loads(block.read_text()))
print("PASS Draft 2020-12 schemas, local references, fixtures and built-ins")
