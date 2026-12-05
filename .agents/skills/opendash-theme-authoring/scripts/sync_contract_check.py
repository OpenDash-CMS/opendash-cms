#!/usr/bin/env python3
"""Verify deterministic parity between OpenDash Rust theme/block contracts and skill references.

Designed so that after major Open Theme & Plugin changes land in `cms/`, running this
script immediately pinpoints any added/removed/renamed `ThemeManifest` fields,
`BlockSchema` fields, or `builtin_blocks` compared to `opendash-theme-authoring/references/`.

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


def extract_rust_struct_fields(rs_text: str, struct_name: str) -> set[str]:
    marker = re.search(rf"\bpub\s+struct\s+{re.escape(struct_name)}\s*\{{", rs_text)
    if not marker:
        raise ValueError(f"Could not find `pub struct {struct_name}`")
    start = marker.end()
    depth = 1
    pos = start
    while pos < len(rs_text) and depth > 0:
        ch = rs_text[pos]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        pos += 1
    body = rs_text[start : pos - 1]
    return set(STRUCT_PUB_FIELD_RE.findall(body))


def extract_marked_section(md_text: str, section_id: str) -> str:
    start_tag = f"<!-- contract:{section_id}:start -->"
    end_tag = f"<!-- contract:{section_id}:end -->"
    s_idx = md_text.find(start_tag)
    e_idx = md_text.find(end_tag)
    if s_idx < 0 or e_idx < 0 or e_idx <= s_idx:
        raise ValueError(f"Missing contract markers {start_tag} .. {end_tag}")
    return md_text[s_idx + len(start_tag) : e_idx]


def extract_core_schemas_rs_keys(schemas_rs: str, kind: str) -> set[str]:
    m = re.search(rf'"{re.escape(kind)}"\s*=>\s*Some\(json!\((\{{[\s\S]*?\}})\)\)', schemas_rs)
    if not m:
        return set()
    blob = m.group(1)
    props_match = re.search(r'"properties"\s*:\s*\{', blob)
    if not props_match:
        return set()
    start = props_match.end()
    depth = 1
    pos = start
    top_keys: set[str] = set()
    while pos < len(blob) and depth > 0:
        if depth == 1:
            km = re.match(r'\s*"([a-zA-Z0-9_-]+)"\s*:', blob[pos:])
            if km:
                top_keys.add(km.group(1))
                pos += km.end()
                continue
        ch = blob[pos]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        pos += 1
    return top_keys


def run_sync_check(repo_root: Path, report_core_drift: bool = False) -> dict[str, object]:
    declarations_rs = (
        repo_root / "cms" / "crates" / "opendash-core" / "src" / "theme" / "declarations.rs"
    ).read_text(encoding="utf-8")
    block_schema_rs = (
        repo_root / "cms" / "crates" / "opendash-core" / "src" / "block_schema" / "mod.rs"
    ).read_text(encoding="utf-8")
    builtin_dir = repo_root / "cms" / "crates" / "opendash-server" / "src" / "builtin_blocks"

    rust_manifest_fields = extract_rust_struct_fields(declarations_rs, "ThemeManifest")
    rust_block_fields = extract_rust_struct_fields(block_schema_rs, "BlockSchema")
    rust_core_blocks: set[str] = set()
    for bjson in sorted(builtin_dir.glob("*/block.json")):
        data = json.loads(bjson.read_text(encoding="utf-8"))
        rust_core_blocks.add(data["id"])

    refs_dir = repo_root / ".agents" / "skills" / "opendash-theme-authoring" / "references"
    theme_contract_md = (refs_dir / "theme-contract.md").read_text(encoding="utf-8")
    blocks_catalog_md = (refs_dir / "studio-blocks-catalog.md").read_text(encoding="utf-8")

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

    diffs = {
        "theme_manifest_missing_in_skill": sorted(rust_manifest_fields - doc_manifest_fields),
        "theme_manifest_extra_in_skill": sorted(doc_manifest_fields - rust_manifest_fields),
        "block_schema_missing_in_skill": sorted(rust_block_fields - doc_block_fields),
        "block_schema_extra_in_skill": sorted(doc_block_fields - rust_block_fields),
        "core_blocks_missing_in_skill": sorted(rust_core_blocks - doc_core_blocks),
        "core_blocks_extra_in_skill": sorted(doc_core_blocks - rust_core_blocks),
    }
    ok = all(len(v) == 0 for v in diffs.values())

    result: dict[str, object] = {
        "ok": ok,
        "counts": {
            "theme_manifest_fields": len(rust_manifest_fields),
            "block_schema_fields": len(rust_block_fields),
            "builtin_core_blocks": len(rust_core_blocks),
        },
        "skill_reference_diffs": diffs,
    }

    if report_core_drift:
        schemas_path = repo_root / "cms" / "crates" / "opendash-core" / "src" / "schemas.rs"
        if schemas_path.is_file():
            schemas_rs = schemas_path.read_text(encoding="utf-8")
            s_theme = extract_core_schemas_rs_keys(schemas_rs, "theme")
            s_block = extract_core_schemas_rs_keys(schemas_rs, "block")
            result["core_schemas_rs_advisory"] = {
                "theme_missing_in_schemas_rs": sorted(rust_manifest_fields - s_theme),
                "theme_obsolete_in_schemas_rs": sorted(s_theme - rust_manifest_fields),
                "block_missing_in_schemas_rs": sorted(rust_block_fields - s_block),
                "block_obsolete_in_schemas_rs": sorted(s_block - rust_block_fields),
            }

    return result


class _SelfTests(unittest.TestCase):
    def test_detects_matched_and_drifted_contracts(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            decl_dir = root / "cms" / "crates" / "opendash-core" / "src" / "theme"
            bs_dir = root / "cms" / "crates" / "opendash-core" / "src" / "block_schema"
            bb_dir = root / "cms" / "crates" / "opendash-server" / "src" / "builtin_blocks" / "heading"
            refs_dir = root / ".agents" / "skills" / "opendash-theme-authoring" / "references"
            for d in (decl_dir, bs_dir, bb_dir, refs_dir):
                d.mkdir(parents=True)

            (decl_dir / "declarations.rs").write_text(
                "pub struct ThemeManifest {\n    pub manifest_version: u8,\n    pub theme_id: String,\n}\n",
                encoding="utf-8",
            )
            (bs_dir / "mod.rs").write_text(
                "pub struct BlockSchema {\n    pub schema_version: u8,\n    pub id: String,\n}\n",
                encoding="utf-8",
            )
            (bb_dir / "block.json").write_text('{"id":"core/heading"}', encoding="utf-8")

            (refs_dir / "theme-contract.md").write_text(
                "<!-- contract:theme-manifest-fields:start -->\n| `manifest_version` | Yes |\n| `theme_id` | Yes |\n<!-- contract:theme-manifest-fields:end -->\n",
                encoding="utf-8",
            )
            (refs_dir / "studio-blocks-catalog.md").write_text(
                "<!-- contract:core-blocks:start -->\n| Content | `core/heading` | ok |\n<!-- contract:core-blocks:end -->\n"
                "<!-- contract:block-schema-fields:start -->\n| `schema_version` | Yes |\n| `id` | Yes |\n<!-- contract:block-schema-fields:end -->\n",
                encoding="utf-8",
            )

            ok_res = run_sync_check(root)
            self.assertTrue(ok_res["ok"], ok_res)

            # Simulate Orion adding a new `open_runtime` field on ThemeManifest
            (decl_dir / "declarations.rs").write_text(
                "pub struct ThemeManifest {\n    pub manifest_version: u8,\n    pub theme_id: String,\n    pub open_runtime: bool,\n}\n",
                encoding="utf-8",
            )
            drift_res = run_sync_check(root)
            self.assertFalse(drift_res["ok"])
            self.assertEqual(
                drift_res["skill_reference_diffs"]["theme_manifest_missing_in_skill"],  # type: ignore[index]
                ["open_runtime"],
            )


def main(argv: list[str] | None = None) -> int:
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
