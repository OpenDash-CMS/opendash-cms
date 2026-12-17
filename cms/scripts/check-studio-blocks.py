#!/usr/bin/env python3
"""Verify all 100 OpenDash Core blocks against expanded schemas, UI groups, and code consumers."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
CATALOG_PATH = ROOT / "cms/contracts/core-catalog.json"
CONSUMERS_PATH = ROOT / "cms/scripts/fixtures/studio-block-consumers.json"
GROUPS_TS_PATH = ROOT / "cms/admin/src/studio/blockCatalogGroups.ts"

EXPECTED_CORE_COUNT = 100
MARKER_TYPES = {"tab", "accordion", "heading"}

GROUP_LABELS = {
    "layout": "Layout",
    "basic_content": "Basic Content",
    "media": "Media",
    "navigation": "Navigation",
    "dynamic_content": "Dynamic Content",
    "interactive": "Interactive",
    "marketing": "Marketing",
    "products": "Products",
    "cart_checkout": "Cart & Checkout",
    "customer_account": "Customer Account",
    "template": "Template",
}


def strip_rust_cfg_tests(text: str) -> str:
    """Strip #[cfg(test)] blocks while keeping production code after them intact."""
    out: list[str] = []
    i = 0
    n = len(text)
    pattern = re.compile(r"#\[cfg\(test\)\]\s*(?:mod\s+\w+\s*\{|fn\s+\w+[^{]*\{)")
    while i < n:
        match = pattern.search(text, i)
        if not match:
            out.append(text[i:])
            break
        out.append(text[i : match.start()])
        j = match.end() - 1
        depth = 0
        while j < n:
            if text[j] == "{":
                depth += 1
            elif text[j] == "}":
                depth -= 1
                if depth == 0:
                    j += 1
                    break
            j += 1
        out.append("\n" * text[match.start() : j].count("\n"))
        i = j
    return "".join(out)


def parse_ui_group_map(path: Path) -> tuple[dict[str, str], list[str]]:
    errors: list[str] = []
    src = path.read_text(encoding="utf-8")
    block_m = re.search(r"CORE_GROUP_IDS_BY_SHORT_NAME[^=]*=\s*\{(.*?)\n\};", src, re.S)
    if not block_m:
        return {}, [f"Could not find CORE_GROUP_IDS_BY_SHORT_NAME in {path}"]

    mapping: dict[str, str] = {}
    for match in re.finditer(r"([a-z_]+)\s*:\s*\[(.*?)\]", block_m.group(1), re.S):
        group_id = match.group(1)
        if group_id not in GROUP_LABELS and group_id not in {"theme", "plugin"}:
            errors.append(f"Unknown group id {group_id!r} in {path}")
            continue
        for short_id in re.findall(r"'([a-z0-9-]+)'", match.group(2)):
            full_id = f"core/{short_id}"
            if full_id in mapping:
                errors.append(f"Duplicate UI group mapping for {full_id}: {mapping[full_id]} vs {group_id}")
            mapping[full_id] = GROUP_LABELS.get(group_id, group_id)
    return mapping, errors


def check_field_default(block_id: str, field: dict[str, Any], errors: list[str]) -> None:
    if "default" not in field or field["default"] is None:
        return
    key = field.get("key", "<missing>")
    ftype = field.get("type", "")
    default = field["default"]
    if ftype in {"select", "radio_buttons"} and "options" in field:
        allowed = {opt.get("value") for opt in field.get("options") or []}
        if default not in allowed:
            errors.append(f"{block_id}.{key}: default {default!r} not in options {sorted(map(str, allowed))}")
    elif ftype in {"range", "number"}:
        if not isinstance(default, (int, float)) or isinstance(default, bool):
            errors.append(f"{block_id}.{key}: numeric default {default!r} has wrong type")
            return
        min_v, max_v = field.get("min"), field.get("max")
        if (min_v is not None and default < min_v) or (max_v is not None and default > max_v):
            errors.append(f"{block_id}.{key}: default {default} outside [{min_v}, {max_v}]")
    elif ftype == "boolean" and not isinstance(default, bool):
        errors.append(f"{block_id}.{key}: boolean default {default!r} is not bool")


def check_conditions(
    block_id: str,
    field: dict[str, Any],
    scope_keys: set[str],
    parent_keys: set[str],
    errors: list[str],
) -> None:
    valid_refs = scope_keys | parent_keys
    key = field.get("key", "<missing>")
    for group in field.get("conditions") or []:
        if not isinstance(group, list):
            errors.append(f"{block_id}.{key}: malformed condition group {group!r}")
            continue
        for cond in group:
            ref = cond.get("field")
            if ref and ref not in valid_refs:
                errors.append(f"{block_id}.{key}: orphan condition field {ref!r}")
    show_when = field.get("show_when")
    if isinstance(show_when, dict):
        ref = show_when.get("field")
        if ref and ref not in valid_refs:
            errors.append(f"{block_id}.{key}: orphan show_when field {ref!r}")


def verify_symbol_exists(file_cache: dict[str, str], rel_path: str, symbol: str) -> str | None:
    full_path = ROOT / rel_path
    if not full_path.is_file():
        return f"Missing file {rel_path}"
    if rel_path not in file_cache:
        raw = full_path.read_text(encoding="utf-8")
        file_cache[rel_path] = strip_rust_cfg_tests(raw) if rel_path.endswith(".rs") else raw
    content = file_cache[rel_path]
    if rel_path.endswith("render.html"):
        if symbol != "template:render.html":
            return f"Expected symbol 'template:render.html' for {rel_path}, got {symbol!r}"
        return None
    if not re.search(rf"\b{re.escape(symbol)}\b", content):
        return f"Symbol {symbol!r} not found in production code of {rel_path}"
    return None


def run_check() -> tuple[list[str], dict[str, Any]]:
    errors: list[str] = []
    catalog_bytes = CATALOG_PATH.read_bytes()
    catalog_sha = hashlib.sha256(catalog_bytes).hexdigest()
    catalog = json.loads(catalog_bytes)
    blocks: dict[str, Any] = catalog.get("blocks", {})

    if len(blocks) != EXPECTED_CORE_COUNT:
        errors.append(
            f"Core block count changed: expected {EXPECTED_CORE_COUNT}, got {len(blocks)}"
        )

    consumers_doc = json.loads(CONSUMERS_PATH.read_text(encoding="utf-8"))
    if consumers_doc.get("catalog_sha256") != catalog_sha:
        errors.append(
            f"catalog_sha256 mismatch: fixture has {consumers_doc.get('catalog_sha256')}, "
            f"core-catalog.json is {catalog_sha}"
        )

    ui_groups, group_errors = parse_ui_group_map(GROUPS_TS_PATH)
    errors.extend(group_errors)

    catalog_ids = set(blocks.keys())
    consumer_blocks: dict[str, Any] = consumers_doc.get("blocks", {})
    consumer_ids = set(consumer_blocks.keys())
    ui_ids = set(ui_groups.keys())

    if catalog_ids - ui_ids:
        errors.append(f"Blocks missing UI group mapping: {sorted(catalog_ids - ui_ids)}")
    if ui_ids - catalog_ids:
        errors.append(f"Extra UI group mappings outside catalog: {sorted(ui_ids - catalog_ids)}")
    if catalog_ids - consumer_ids:
        errors.append(f"Blocks missing from consumer fixture: {sorted(catalog_ids - consumer_ids)}")
    if consumer_ids - catalog_ids:
        errors.append(f"Extra blocks in consumer fixture: {sorted(consumer_ids - catalog_ids)}")

    file_cache: dict[str, str] = {}
    for block_id in sorted(catalog_ids):
        schema = blocks[block_id].get("schema", {})
        fields = schema.get("fields", [])
        top_keys: set[str] = set()
        input_fields: list[dict[str, Any]] = []
        nested_items: list[tuple[str, dict[str, Any]]] = []

        for field in fields:
            ftype = field.get("type", "")
            key = field.get("key", "")
            if ftype in MARKER_TYPES:
                continue
            if not key:
                errors.append(f"{block_id}: non-marker field missing key ({ftype})")
                continue
            if key in top_keys:
                errors.append(f"{block_id}: duplicate field key {key!r}")
            top_keys.add(key)
            input_fields.append(field)

        for field in input_fields:
            check_field_default(block_id, field, errors)
            check_conditions(block_id, field, top_keys, set(), errors)
            subs = field.get("fields") or field.get("subfields") or []
            sub_keys: set[str] = set()
            for sub in subs:
                stype = sub.get("type", "")
                skey = sub.get("key", "")
                if stype in MARKER_TYPES:
                    continue
                if skey in sub_keys:
                    errors.append(f"{block_id}.{field['key']}: duplicate nested key {skey!r}")
                sub_keys.add(skey)
                nested_items.append((field["key"], sub))
            for _, sub in [it for it in nested_items if it[0] == field["key"]]:
                check_field_default(block_id, sub, errors)
                check_conditions(block_id, sub, sub_keys, top_keys, errors)

        entry = consumer_blocks.get(block_id, {})
        if block_id in ui_groups and entry.get("group") != ui_groups[block_id]:
            errors.append(f"{block_id}: group mismatch {entry.get('group')!r} vs UI {ui_groups[block_id]!r}")

        block_consumers = entry.get("consumers") or []
        if not block_consumers:
            errors.append(f"{block_id}: empty block consumers list")
        for c in block_consumers:
            err = verify_symbol_exists(file_cache, c["file"], c["symbol"])
            if err:
                errors.append(f"{block_id}: {err}")

        f_map = entry.get("field_consumers") or {}
        expected_field_paths = [f["key"] for f in input_fields] + [
            f"{pk}.{sub['key']}" for pk, sub in nested_items
        ]
        for fpath in expected_field_paths:
            fc = f_map.get(fpath)
            if not fc:
                errors.append(f"{block_id}: missing field consumer for {fpath!r}")
                continue
            err = verify_symbol_exists(file_cache, fc["file"], fc["symbol"])
            if err:
                errors.append(f"{block_id}.{fpath}: {err}")

    return errors, {
        "catalog_sha256": catalog_sha,
        "core_count": len(blocks),
        "field_consumer_count": sum(len(v.get("field_consumers", {})) for v in consumer_blocks.values()),
    }


def strip_schema_metadata(schema: dict[str, Any]) -> dict[str, Any]:
    def norm_field(field: dict[str, Any]) -> dict[str, Any]:
        kept: dict[str, Any] = {
            "key": field.get("key"),
            "type": field.get("type"),
        }
        for attr in ("default", "responsive", "min", "max", "step", "property", "css_var", "unit"):
            if attr in field:
                kept[attr] = field[attr]
        if "options" in field:
            kept["options"] = [opt.get("value") for opt in field.get("options") or []]
        if "conditions" in field:
            kept["conditions"] = field["conditions"]
        if "show_when" in field:
            kept["show_when"] = field["show_when"]
        subs = field.get("fields") or field.get("subfields")
        if subs:
            kept["fields"] = [norm_field(s) for s in subs]
        return kept

    return {
        "id": schema.get("id"),
        "category": schema.get("category"),
        "supports_children": bool(schema.get("supports_children", False)),
        "allowed_contexts": schema.get("allowed_contexts", ["*"]),
        "allowed_parents": schema.get("allowed_parents"),
        "allowed_children": schema.get("allowed_children"),
        "fields": [norm_field(f) for f in schema.get("fields", [])],
    }


def check_live_url(base_url: str, cookie: str | None) -> list[str]:
    errors: list[str] = []
    catalog = json.loads(CATALOG_PATH.read_text(encoding="utf-8"))["blocks"]
    url = f"{base_url.rstrip('/')}/api/admin/builder/blocks"
    req = urllib.request.Request(url, headers={"Accept": "application/json"})
    if cookie:
        req.add_header("Cookie", cookie)
    try:
        with urllib.request.urlopen(req, timeout=15) as resp:
            payload = json.loads(resp.read().decode("utf-8"))
    except urllib.error.URLError as exc:
        return [f"Live API request failed ({url}): {exc}"]

    items = payload.get("items") or payload.get("blocks") or []
    live_core: dict[str, Any] = {}
    non_core: list[str] = []
    for item in items:
        bid = item.get("block_id") or item.get("id")
        owner = item.get("owner_kind")
        if bid and (owner == "core" or str(bid).startswith("core/")):
            live_core[bid] = item.get("schema") or item
        elif bid:
            non_core.append(bid)

    missing = sorted(set(catalog.keys()) - set(live_core.keys()))
    extra = sorted(set(live_core.keys()) - set(catalog.keys()))
    if missing:
        errors.append(f"Live API missing Core blocks: {missing}")
    if extra:
        errors.append(f"Live API extra Core blocks: {extra}")

    for bid in sorted(set(catalog.keys()) & set(live_core.keys())):
        expected_norm = strip_schema_metadata(catalog[bid]["schema"])
        actual_norm = strip_schema_metadata(live_core[bid])
        if expected_norm != actual_norm:
            errors.append(
                f"Live schema drift on {bid}: expected={json.dumps(expected_norm, sort_keys=True)} vs actual={json.dumps(actual_norm, sort_keys=True)}"
            )
    print(f"Live catalog check: core={len(live_core)}, non_core={len(non_core)}, drift={len(errors)}")
    return errors


def generate_markdown_table() -> str:
    catalog = json.loads(CATALOG_PATH.read_text(encoding="utf-8"))["blocks"]
    consumers = json.loads(CONSUMERS_PATH.read_text(encoding="utf-8"))["blocks"]
    lines = [
        "| ID | Nhóm | Context | Trường chính / phụ | Điều kiện | Responsive | Spacing | Nơi tiêu thụ khi render | Vấn đề | Hành động | Mức kiểm chứng |",
        "|---|---|---|---|---|---|---|---|---|---|---|",
    ]
    for bid in sorted(catalog.keys()):
        schema = catalog[bid]["schema"]
        entry = consumers[bid]
        fields = [f for f in schema.get("fields", []) if f.get("type") not in MARKER_TYPES]
        keys = [f["key"] for f in fields]
        field_summary = ", ".join(keys[:6]) + (f" (+{len(keys) - 6})" if len(keys) > 6 else "")
        if not field_summary:
            field_summary = "—"
        conds = [f["key"] for f in fields if f.get("conditions") or f.get("show_when")]
        resp = [f["key"] for f in fields if f.get("responsive")]
        spacing = [f["key"] for f in fields if f.get("type") == "spacing"]
        contexts = ", ".join(schema.get("allowed_contexts") or ["*"])
        if len(contexts) > 28:
            contexts = f"{len(schema.get('allowed_contexts', []))} contexts"
        def fmt_consumer(c: dict[str, Any]) -> str:
            if c["file"].endswith("render.html"):
                return f"`{Path(c['file']).parent.name}/render.html`"
            return f"`{os.path.basename(c['file'])}:{c['symbol']}`"

        cons_str = ", ".join(fmt_consumer(c) for c in entry["consumers"][:2])
        audit = entry["audit"]
        lines.append(
            f"| `{bid}` | {entry['group']} | `{contexts}` | `{field_summary}` | "
            f"{', '.join(conds[:4]) or '—'} | {', '.join(resp[:4]) or '—'} | "
            f"{', '.join(spacing) or '—'} | {cons_str} | {audit['issues']} | "
            f"{audit['action']} | {audit['verification']} |"
        )
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Verify all 100 Core blocks and consumer mappings")
    parser.add_argument("--generate-table", action="store_true", help="Print Markdown 100-row audit table")
    parser.add_argument("--live-url", help="Optional live server base URL to compare /api/admin/builder/blocks")
    parser.add_argument("--cookie", help="Optional Cookie header for --live-url")
    args = parser.parse_args()

    if not (args.check or args.generate_table or args.live_url):
        args.check = True

    if args.check:
        errors, stats = run_check()
        print(json.dumps({"status": "fail" if errors else "ok", **stats, "errors": len(errors)}))
        for err in errors:
            print(f"ERROR: {err}", file=sys.stderr)
        if errors:
            return 1

    if args.live_url:
        live_errors = check_live_url(args.live_url, args.cookie)
        for err in live_errors:
            print(f"LIVE ERROR: {err}", file=sys.stderr)
        if live_errors:
            return 1

    if args.generate_table:
        print(generate_markdown_table())

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
