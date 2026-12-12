#!/usr/bin/env python3
"""Verify deterministic parity between OpenDash Rust theme/block/plugin contracts and skill references.

Compares live Rust structs/manifests (`ThemeManifest`, `BlockSchema`, `builtin_blocks`,
`PluginManifest`, `PluginPermissions`, and top-level extracted keys) against marked tables in
`opendash-theme-authoring/references/` and `opendash-plugin-authoring/references/`, plus
advisory drift checks against `cms/crates/opendash-core/src/schemas.rs`.

Usage:
  python3 sync_contract_check.py [--repo-root <dir>] [--report-core-drift] [--json]
  python3 sync_contract_check.py --self-test
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import sys
import tempfile
import unittest

STRUCT_PUB_FIELD_RE = re.compile(r"(?m)^\s*pub\s+([a-z_][a-z0-9_]*)\s*:")
TABLE_FIRST_COL_CODE_RE = re.compile(r"(?m)^\|\s*`([a-z_][a-z0-9_]*)`\s*\|")
CORE_BLOCK_TOKEN_RE = re.compile(r"`(core/[a-z0-9-]+)`")
CORE_FIELD_SET_TOKEN_RE = re.compile(r"`(core/[a-z0-9_]+)`")
CORE_FIELD_SET_RUST_RE = re.compile(r'"(core/[a-z0-9_]+)"')


def _scan_balanced(text: str, open_pos: int, open_ch: str = "{", close_ch: str = "}") -> int:
    """Return index just after matching closing brace/paren, skipping Rust string literals."""
    depth = 1
    pos = open_pos + 1
    n = len(text)
    in_str = False
    while pos < n and depth > 0:
        ch = text[pos]
        if in_str:
            if ch == "\\":
                pos += 2
                continue
            if ch == '"':
                in_str = False
            pos += 1
            continue
        if ch == '"':
            in_str = True
        elif ch == open_ch:
            depth += 1
        elif ch == close_ch:
            depth -= 1
        pos += 1
    return pos


def extract_rust_struct_fields(rs_text: str, struct_name: str) -> set[str]:
    marker = re.search(rf"\bpub\s+struct\s+{re.escape(struct_name)}\s*\{{", rs_text)
    if not marker:
        raise ValueError(f"Could not find `pub struct {struct_name}`")
    end = _scan_balanced(rs_text, marker.end() - 1)
    body = rs_text[marker.end() : end - 1]
    return set(STRUCT_PUB_FIELD_RE.findall(body))


def extract_plugin_extra_manifest_keys(public_assets_rs: str, routes_actions_rs: str) -> set[str]:
    extras: set[str] = set()
    if not re.search(r'fields\.remove\(\s*"public_assets"\s*\)', public_assets_rs):
        raise ValueError("Missing expected 'public_assets' key extraction in public_assets.rs")
    extras.add("public_assets")
    for key in ("admin_extensions", "field_groups"):
        if not re.search(rf'\b\w+\.remove\(\s*"{re.escape(key)}"\s*\)', routes_actions_rs):
            raise ValueError(f"Missing expected '{key}' key extraction in routes_actions.rs")
        extras.add(key)
    return extras


def extract_marked_section(md_text: str, section_id: str) -> str:
    start_tag = f"<!-- contract:{section_id}:start -->"
    end_tag = f"<!-- contract:{section_id}:end -->"
    s_idx = md_text.find(start_tag)
    e_idx = md_text.find(end_tag)
    if s_idx < 0 or e_idx < 0 or e_idx <= s_idx:
        raise ValueError(f"Missing contract markers {start_tag} .. {end_tag}")
    return md_text[s_idx + len(start_tag) : e_idx]


def extract_core_schemas_rs_keys(schemas_rs: str, kind: str) -> set[str]:
    arm = re.search(rf'"{re.escape(kind)}"\s*=>\s*', schemas_rs)
    if not arm:
        return set()
    pos = arm.end()
    while pos < len(schemas_rs) and schemas_rs[pos].isspace():
        pos += 1
    if pos >= len(schemas_rs):
        return set()

    if schemas_rs[pos] == "{":
        arm_end = _scan_balanced(schemas_rs, pos, "{", "}")
        arm_slice = schemas_rs[pos:arm_end]
    else:
        end_paren = _scan_balanced(schemas_rs, schemas_rs.index("(", pos), "(", ")")
        arm_slice = schemas_rs[pos:] if end_paren < 0 else schemas_rs[pos : end_paren + 2]

    matches = list(re.finditer(r"Some\s*\(\s*json!\s*\(\s*\{", arm_slice))
    if not matches:
        return set()
    obj_open = matches[-1].end() - 1
    obj_end = _scan_balanced(arm_slice, obj_open, "{", "}")
    blob = arm_slice[obj_open:obj_end]

    # Walk top-level (depth == 1) keys inside `blob` to find the root `"properties": { ... }` object.
    depth = 0
    i = 0
    n = len(blob)
    props_open: int | None = None
    while i < n:
        ch = blob[i]
        if ch == '"':
            if depth == 1:
                pm = re.match(r'"properties"\s*:\s*\{', blob[i:])
                if pm:
                    props_open = i + pm.end() - 1
                    break
            i += 1
            while i < n:
                if blob[i] == "\\":
                    i += 2
                    continue
                if blob[i] == '"':
                    i += 1
                    break
                i += 1
            continue
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        i += 1
    if props_open is None:
        return set()

    props_end = _scan_balanced(blob, props_open, "{", "}")
    props_blob = blob[props_open + 1 : props_end - 1]
    depth = 0
    i = 0
    top_keys: set[str] = set()
    while i < len(props_blob):
        ch = props_blob[i]
        if ch == '"':
            if depth == 0:
                km = re.match(r'"([a-zA-Z0-9_-]+)"\s*:', props_blob[i:])
                if km:
                    top_keys.add(km.group(1))
            i += 1
            while i < len(props_blob):
                if props_blob[i] == "\\":
                    i += 2
                    continue
                if props_blob[i] == '"':
                    i += 1
                    break
                i += 1
            continue
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        i += 1
    return top_keys


def stale_counts(text: str, expected: int) -> list[str]:
    pattern = r"(\d+)[*` ]+(?:(?:built-in|native)\s+)?[`*]*core(?:/\*)?[`* ]+blocks?\b(?!\s+disallowed)"
    return [n for n in re.findall(pattern, text, re.I) if int(n) != expected]


def run_sync_check(repo_root: Path, report_core_drift: bool = False) -> dict[str, object]:
    declarations_rs = (
        repo_root / "cms" / "crates" / "opendash-core" / "src" / "theme" / "declarations.rs"
    ).read_text(encoding="utf-8")
    block_schema_rs = (
        repo_root / "cms" / "crates" / "opendash-core" / "src" / "block_schema" / "mod.rs"
    ).read_text(encoding="utf-8")
    field_sets_dir = repo_root / "cms" / "crates" / "opendash-core" / "src" / "block_schema" / "field_sets"
    builtin_dir = repo_root / "cms" / "crates" / "opendash-server" / "src" / "builtin_blocks"

    plugin_dir = repo_root / "cms" / "crates" / "opendash-core" / "src" / "plugin"
    plugin_perms_rs = (plugin_dir / "permissions.rs").read_text(encoding="utf-8")
    plugin_pub_assets_rs = (plugin_dir / "public_assets.rs").read_text(encoding="utf-8")
    plugin_routes_actions_rs = (plugin_dir / "routes_actions.rs").read_text(encoding="utf-8")

    rust_manifest_fields = extract_rust_struct_fields(declarations_rs, "ThemeManifest")
    rust_block_fields = extract_rust_struct_fields(block_schema_rs, "BlockSchema")
    rust_core_blocks: set[str] = set()
    for bjson in sorted(builtin_dir.glob("*/block.json")):
        data = json.loads(bjson.read_text(encoding="utf-8"))
        rust_core_blocks.add(data["id"])
    rust_core_field_sets: set[str] = set()
    if field_sets_dir.is_dir():
        for core_rs in sorted(field_sets_dir.glob("core_*.rs")):
            rust_core_field_sets.update(CORE_FIELD_SET_RUST_RE.findall(core_rs.read_text(encoding="utf-8")))

    rust_plugin_manifest_fields = extract_rust_struct_fields(
        plugin_perms_rs, "PluginManifest"
    ) | extract_plugin_extra_manifest_keys(plugin_pub_assets_rs, plugin_routes_actions_rs)
    rust_plugin_perm_fields = extract_rust_struct_fields(plugin_perms_rs, "PluginPermissions")

    refs_dir = repo_root / ".agents" / "skills" / "opendash-theme-authoring" / "references"
    theme_contract_md = (refs_dir / "theme-contract.md").read_text(encoding="utf-8")
    blocks_catalog_md = (refs_dir / "studio-blocks-catalog.md").read_text(encoding="utf-8")
    plugin_refs_md = (
        repo_root
        / ".agents"
        / "skills"
        / "opendash-plugin-authoring"
        / "references"
        / "plugin-manifest-and-packaging.md"
    ).read_text(encoding="utf-8")

    doc_manifest_fields = set(
        TABLE_FIRST_COL_CODE_RE.findall(
            extract_marked_section(theme_contract_md, "theme-manifest-fields")
        )
    )
    doc_block_fields = set(
        TABLE_FIRST_COL_CODE_RE.findall(
            extract_marked_section(blocks_catalog_md, "block-schema-fields")
        )
    )
    doc_core_blocks = set(
        CORE_BLOCK_TOKEN_RE.findall(extract_marked_section(blocks_catalog_md, "core-blocks"))
    )
    doc_core_field_sets = set(
        CORE_FIELD_SET_TOKEN_RE.findall(extract_marked_section(blocks_catalog_md, "core-field-sets"))
    )
    doc_plugin_manifest_fields = set(
        TABLE_FIRST_COL_CODE_RE.findall(
            extract_marked_section(plugin_refs_md, "plugin-manifest-fields")
        )
    )
    doc_plugin_perm_fields = set(
        TABLE_FIRST_COL_CODE_RE.findall(
            extract_marked_section(plugin_refs_md, "plugin-permissions-fields")
        )
    )

    diffs = {
        "theme_manifest_missing_in_skill": sorted(rust_manifest_fields - doc_manifest_fields),
        "theme_manifest_extra_in_skill": sorted(doc_manifest_fields - rust_manifest_fields),
        "block_schema_missing_in_skill": sorted(rust_block_fields - doc_block_fields),
        "block_schema_extra_in_skill": sorted(doc_block_fields - rust_block_fields),
        "core_blocks_missing_in_skill": sorted(rust_core_blocks - doc_core_blocks),
        "core_blocks_extra_in_skill": sorted(doc_core_blocks - rust_core_blocks),
        "core_field_sets_missing_in_skill": sorted(rust_core_field_sets - doc_core_field_sets),
        "core_field_sets_extra_in_skill": sorted(doc_core_field_sets - rust_core_field_sets),
        "plugin_manifest_missing_in_skill": sorted(
            rust_plugin_manifest_fields - doc_plugin_manifest_fields
        ),
        "plugin_manifest_extra_in_skill": sorted(
            doc_plugin_manifest_fields - rust_plugin_manifest_fields
        ),
        "plugin_permissions_missing_in_skill": sorted(
            rust_plugin_perm_fields - doc_plugin_perm_fields
        ),
        "plugin_permissions_extra_in_skill": sorted(
            doc_plugin_perm_fields - rust_plugin_perm_fields
        ),
    }
    diffs["stale_block_counts"] = [
        f"{md.name}: {count}" for md in refs_dir.parent.rglob("*.md")
        for count in stale_counts(md.read_text(encoding="utf-8"), len(rust_core_blocks))
    ]
    ok = all(len(v) == 0 for v in diffs.values())

    result: dict[str, object] = {
        "ok": ok,
        "counts": {
            "theme_manifest_fields": len(rust_manifest_fields),
            "block_schema_fields": len(rust_block_fields),
            "builtin_core_blocks": len(rust_core_blocks),
            "core_field_sets": len(rust_core_field_sets),
            "plugin_manifest_fields": len(rust_plugin_manifest_fields),
            "plugin_permissions_fields": len(rust_plugin_perm_fields),
        },
        "skill_reference_diffs": diffs,
    }

    if report_core_drift:
        schemas_path = repo_root / "cms" / "crates" / "opendash-core" / "src" / "schemas.rs"
        if schemas_path.is_file():
            schemas_rs = schemas_path.read_text(encoding="utf-8")
            s_theme = extract_core_schemas_rs_keys(schemas_rs, "theme")
            s_block = extract_core_schemas_rs_keys(schemas_rs, "block")
            s_plugin = extract_core_schemas_rs_keys(schemas_rs, "plugin")
            result["core_schemas_rs_advisory"] = {
                "theme_missing_in_schemas_rs": sorted(rust_manifest_fields - s_theme),
                "theme_obsolete_in_schemas_rs": sorted(s_theme - rust_manifest_fields),
                "block_missing_in_schemas_rs": sorted(rust_block_fields - s_block),
                "block_obsolete_in_schemas_rs": sorted(s_block - rust_block_fields),
                "plugin_missing_in_schemas_rs": sorted(rust_plugin_manifest_fields - s_plugin),
                "plugin_obsolete_in_schemas_rs": sorted(s_plugin - rust_plugin_manifest_fields),
            }

    return result


class _SelfTests(unittest.TestCase):
    def test_count_outside_contract(self) -> None:
        self.assertEqual(stale_counts("across the `54` built-in `core/*` blocks.", 69), ["54"])
        self.assertFalse(stale_counts("69 core blocks", 69))

    def test_detects_matched_and_drifted_contracts(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            decl_dir = root / "cms" / "crates" / "opendash-core" / "src" / "theme"
            bs_dir = root / "cms" / "crates" / "opendash-core" / "src" / "block_schema"
            pl_dir = root / "cms" / "crates" / "opendash-core" / "src" / "plugin"
            bb_dir = root / "cms" / "crates" / "opendash-server" / "src" / "builtin_blocks" / "heading"
            refs_dir = root / ".agents" / "skills" / "opendash-theme-authoring" / "references"
            p_refs_dir = root / ".agents" / "skills" / "opendash-plugin-authoring" / "references"
            for d in (decl_dir, bs_dir, pl_dir, bb_dir, refs_dir, p_refs_dir):
                d.mkdir(parents=True)

            (decl_dir / "declarations.rs").write_text(
                "pub struct ThemeManifest {\n    pub manifest_version: u8,\n    pub theme_id: String,\n}\n",
                encoding="utf-8",
            )
            (bs_dir / "mod.rs").write_text(
                "pub struct BlockSchema {\n    pub schema_version: u8,\n    pub id: String,\n}\n",
                encoding="utf-8",
            )
            fs_dir = bs_dir / "field_sets"
            fs_dir.mkdir(parents=True, exist_ok=True)
            (fs_dir / "core_layout_sets.rs").write_text(
                'fn reg() { insert_core_set(&mut m, "core/box_spacing", "Box", vec![]); }\n',
                encoding="utf-8",
            )
            (pl_dir / "permissions.rs").write_text(
                "pub struct PluginPermissions {\n    pub sqlite: Vec<String>,\n}\n"
                "pub struct PluginManifest {\n    pub id: String,\n    pub api_version: u32,\n}\n",
                encoding="utf-8",
            )
            (pl_dir / "public_assets.rs").write_text(
                'fn take_public_assets() { fields.remove("public_assets"); }\n',
                encoding="utf-8",
            )
            (pl_dir / "routes_actions.rs").write_text(
                'fn parse() { obj.remove("admin_extensions"); obj.remove("field_groups"); }\n',
                encoding="utf-8",
            )
            (root / "cms" / "crates" / "opendash-core" / "src" / "schemas.rs").write_text(
                'pub fn schema_json_for_kind(kind: &str) -> Option<Value> {\n'
                '    match kind {\n'
                '        "theme" => Some(json!({ "properties": { "manifest_version": {}, "theme_id": {} } })),\n'
                '        "block" => Some(json!({ "properties": { "schema_version": {}, "id": {} } })),\n'
                '        "plugin" => {\n'
                '            let nested = json!({ "properties": { "ignored": {} } });\n'
                '            Some(json!({ "properties": { "id": { "pattern": "^[a-z]{1,8}$" }, "api_version": {} } }))\n'
                '        }\n'
                '        _ => None,\n'
                '    }\n'
                '}\n',
                encoding="utf-8",
            )
            (bb_dir / "block.json").write_text('{"id":"core/heading"}', encoding="utf-8")

            (refs_dir / "theme-contract.md").write_text(
                "<!-- contract:theme-manifest-fields:start -->\n| `manifest_version` | Yes |\n| `theme_id` | Yes |\n<!-- contract:theme-manifest-fields:end -->\n",
                encoding="utf-8",
            )
            (refs_dir / "studio-blocks-catalog.md").write_text(
                "<!-- contract:core-blocks:start -->\n| Content | `core/heading` | ok |\n<!-- contract:core-blocks:end -->\n"
                "<!-- contract:core-field-sets:start -->\n- `core/box_spacing`\n<!-- contract:core-field-sets:end -->\n"
                "<!-- contract:block-schema-fields:start -->\n| `schema_version` | Yes |\n| `id` | Yes |\n<!-- contract:block-schema-fields:end -->\n",
                encoding="utf-8",
            )
            (p_refs_dir / "plugin-manifest-and-packaging.md").write_text(
                "<!-- contract:plugin-manifest-fields:start -->\n| `id` | Yes |\n| `api_version` | Yes |\n| `public_assets` | No |\n| `admin_extensions` | No |\n| `field_groups` | No |\n<!-- contract:plugin-manifest-fields:end -->\n"
                "<!-- contract:plugin-permissions-fields:start -->\n| `sqlite` | Array |\n<!-- contract:plugin-permissions-fields:end -->\n",
                encoding="utf-8",
            )

            ok_res = run_sync_check(root, report_core_drift=True)
            self.assertTrue(ok_res["ok"], ok_res)
            self.assertEqual(ok_res["counts"]["plugin_manifest_fields"], 5)  # type: ignore[index]
            self.assertEqual(ok_res["counts"]["core_field_sets"], 1)  # type: ignore[index]
            self.assertEqual(
                ok_res["core_schemas_rs_advisory"]["plugin_missing_in_schemas_rs"],  # type: ignore[index]
                ["admin_extensions", "field_groups", "public_assets"],
            )

            # Simulate adding new Theme + Plugin fields
            (decl_dir / "declarations.rs").write_text(
                "pub struct ThemeManifest {\n    pub manifest_version: u8,\n    pub theme_id: String,\n    pub open_runtime: bool,\n}\n",
                encoding="utf-8",
            )
            (pl_dir / "permissions.rs").write_text(
                "pub struct PluginPermissions {\n    pub sqlite: Vec<String>,\n    pub telemetry_opt_in: bool,\n}\n"
                "pub struct PluginManifest {\n    pub id: String,\n    pub api_version: u32,\n}\n",
                encoding="utf-8",
            )
            (fs_dir / "core_layout_sets.rs").write_text(
                'fn reg() { insert_core_set(&mut m, "core/box_spacing", "Box", vec![]); insert_core_set(&mut m, "core/motion_reveal", "Motion", vec![]); }\n',
                encoding="utf-8",
            )
            drift_res = run_sync_check(root)
            self.assertFalse(drift_res["ok"])
            self.assertEqual(
                drift_res["skill_reference_diffs"]["core_field_sets_missing_in_skill"],  # type: ignore[index]
                ["core/motion_reveal"],
            )
            self.assertEqual(
                drift_res["skill_reference_diffs"]["theme_manifest_missing_in_skill"],  # type: ignore[index]
                ["open_runtime"],
            )
            self.assertEqual(
                drift_res["skill_reference_diffs"]["plugin_permissions_missing_in_skill"],  # type: ignore[index]
                ["telemetry_opt_in"],
            )


def main(argv: list[str] | None = None) -> int:
    for _stream in (sys.stdout, sys.stderr):
        if hasattr(_stream, "reconfigure"):
            _stream.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="Check skill contract references against Rust source.")
    parser.add_argument("--repo-root", help="Path to OpenDash repository root.")
    parser.add_argument(
        "--report-core-drift",
        action="store_true",
        help="Include advisory diff between Rust structs and cms/crates/opendash-core/src/schemas.rs.",
    )
    parser.add_argument("--json", action="store_true", help="Print JSON output.")
    parser.add_argument("--self-test", action="store_true", help="Run built-in unit tests.")
    args = parser.parse_args(argv)

    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(_SelfTests)
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if result.wasSuccessful() else 1

    repo_root = (
        Path(args.repo_root).resolve()
        if args.repo_root
        else Path(__file__).resolve().parents[4]
    )
    report = run_sync_check(repo_root, report_core_drift=args.report_core_drift)
    print(json.dumps(report, indent=2, ensure_ascii=False))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
