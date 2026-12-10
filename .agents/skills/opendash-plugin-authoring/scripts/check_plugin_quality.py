#!/usr/bin/env python3
"""Static quality & contract validator for OpenDash Plugin V1-V4 folders and .zip archives (Python 3.11+ stdlib).

Catches common AI plugin-authoring mistakes before `opendash check plugin`:
- Unknown or missing `manifest.json` keys (23 top-level keys, `api_version: 1`, `validate_package_id`)
- Unknown `permissions` keys (25 allowlisted fields), `network` scopes, `content_*_private` grants
- Strict `manifest_schema` 1..=4 and `min_host_version` upgrade gates (`0.1.1` for lifecycle)
- Schema 4 `public_assets` 14-extension allowlist (<= 5 segments, no .svg, 2 MiB text / 8 MiB binary)
- Route (`<= 32`, `mount: root|scoped`, `accepts_multipart`, 26 caps) & Action (29 caps, purge/restore isolation) rules
- Cross-validation for `admin_extensions` (`columns`, `dashboard_widgets`, `admin_pages`) & `editor_panels` (`action`, `metabox`)
- Package limits (`5 MiB` ZIP, `104` files, `10 MiB` decoded, depth `4`, zero hidden `.` files, `\x00asm` on WASM, `100x` ratio)
- Unpackaged WASM build-workspace detection (`target/`, `node_modules/`, `Cargo.toml`, etc.) & strict ABI file allowlist
- Plugin custom blocks (`<= 32` blocks, `manifest.id <= 32` & slug `<= 32`, no `<helper>.html` partials, trusted template safety guard)
- `plugin.js` Boa script checks (no ES `export`/`import`, top-level Host Op detection, `await od.*` warning)

Usage:
  python3 check_plugin_quality.py <plugin_dir_or_zip> [--opendash-bin <path>] [--json]
  python3 check_plugin_quality.py --self-test
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
from urllib.parse import urlsplit
import zipfile

MAX_PLUGIN_ZIP_BYTES = 5 * 1024 * 1024
MAX_ZIP_EXPANSION_RATIO = 100
MAX_PLUGIN_FILES = 104
MAX_UNCOMPRESSED_TOTAL_BYTES = 10 * 1024 * 1024
MAX_MANIFEST_BYTES = 64 * 1024
MAX_ENTRYPOINT_BYTES = 2 * 1024 * 1024
MAX_TEXT_BYTES = 256 * 1024
MAX_PUBLIC_ASSET_TEXT_BYTES = 2 * 1024 * 1024
MAX_PUBLIC_ASSET_BINARY_BYTES = 8 * 1024 * 1024
MAX_PLUGIN_DIR_DEPTH = 4
MAX_PLUGIN_BLOCKS = 32
MAX_ROUTES = 32
MAX_CRON_JOBS = 8

MANIFEST_KEYS = {
    "id",
    "version",
    "api_version",
    "manifest_schema",
    "min_host_version",
    "text_domain",
    "name",
    "description",
    "entrypoint",
    "permissions",
    "hooks",
    "filters",
    "hook_priority",
    "actions",
    "routes",
    "render_cache",
    "declarations",
    "editor_panels",
    "settings_schema",
    "cron",
    "public_assets",
    "admin_extensions",
    "field_groups",
}

PERMISSION_KEYS = {
    "sqlite",
    "http",
    "network",
    "content_read",
    "content_read_all_public",
    "content_write",
    "content_read_private",
    "content_write_private",
    "taxonomy_read",
    "taxonomy_write",
    "media_read",
    "media_write",
    "site_options_read",
    "plugin_settings_read",
    "plugin_secrets_read",
    "content_delete",
    "content_trash_read",
    "content_restore",
    "content_purge",
    "mail_send",
    "customer_read",
    "customer_write",
    "commerce_read",
    "commerce_write",
    "jobs_enqueue",
    "custom_hooks_emit",
    "render_trusted_html",
}

SQLITE_PERMS = {"kv_read", "kv_write", "db_read", "db_write", "db_migrate", "db"}
NETWORK_METHODS = {"GET", "POST", "PUT", "PATCH", "DELETE", "HEAD"}
ROUTE_METHODS = {"GET", "POST", "PUT", "PATCH", "DELETE"}
ROUTE_ACCESS = {"public", "session", "admin", "webhook"}

CORE_HOOKS = {
    "page/after_save",
    "content/before_save",
    "content/after_save",
    "content/after_delete",
    "content/after_publish",
    "content/after_unpublish",
    "contact/after_submit",
    "plugin/manual_run",
    "plugin/after_enable",
    "plugin/after_disable",
    "settings/after_save",
    "theme/after_activate",
}
CORE_V1_V2_HOOKS = {"page/after_save", "content/before_save", "content/after_save"}
CORE_FILTERS = {
    "filter:content/prepare_save",
    "filter:contact/before_submit",
    "filter:seo/head",
    "filter:entry/view",
    "filter:render/head",
    "filter:render/footer",
    "filter:render/slot",
}

ROUTE_CAPABILITIES = {
    "kv_read",
    "kv_list",
    "kv_write",
    "kv_delete",
    "db_read",
    "db_write",
    "db_migrate",
    "http",
    "mail_send",
    "taxonomy_read",
    "taxonomy_write",
    "media_read",
    "media_write",
    "site_options_read",
    "plugin_settings_read",
    "plugin_secrets_read",
    "customer_read",
    "customer_write",
    "commerce_read",
    "commerce_write",
    "custom_hooks",
    "jobs",
    "log",
    "content_read",
    "content_read_private",
    "content_write",
    "content_write_private",
    "content_delete",
}
ACTION_CAPABILITIES = ROUTE_CAPABILITIES | {"content_trash_read", "content_restore", "content_purge"}
P4_SCOPED_CAPS = {"custom_hooks", "media_write", "taxonomy_write", "jobs", "commerce_read", "commerce_write"}

PUBLIC_ASSET_TEXT_EXTS = {"css", "js", "mjs"}
PUBLIC_ASSET_BINARY_EXTS = {"png", "jpg", "jpeg", "webp", "gif", "avif", "ico", "woff2", "woff", "ttf", "otf"}
PUBLIC_ASSET_EXTS = PUBLIC_ASSET_TEXT_EXTS | PUBLIC_ASSET_BINARY_EXTS
PLUGIN_ASSET_POLYGLOT_PREFIXES = (
    b"<svg",
    b"<?xml",
    b"<html",
    b"<!doctype",
    b"<script",
    b"<iframe",
    b"<body",
    b"<?php",
)

ALLOWED_PLUGIN_ROOT_FILES = {
    "manifest.json",
    "plugin.js",
    "plugin.wasm",
    "README.md",
    "blocks.json",
    "admin-extensions.json",
}
BUILD_WORKSPACE_ITEMS = {
    "target",
    "node_modules",
    "Cargo.toml",
    "Cargo.lock",
    "package.json",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "asconfig.json",
    "tsconfig.json",
    "src",
    "assembly",
}

RESERVED_SYSTEM_ROOTS = {
    "admin",
    "api",
    "auth",
    "oauth",
    "mcp",
    "assets",
    "themes",
    "plugins",
    "uploads",
    "feed",
    "sitemap.xml",
    "robots.txt",
    "llms.txt",
    "health",
    "search",
}
RESERVED_ADMIN_EXT_KEYS = {
    "core",
    "layout",
    "title",
    "slug",
    "status",
    "version",
    "id",
    "author",
    "comments",
    "trash",
    "quick_edit",
    "post",
    "page",
    "category",
    "tag",
}
VALID_PARENT_MENUS = {"top_level", "content", "appearance", "site-tools", "system", "settings"}

BLOCK_SCHEMA_KEYS = {
    "schema_version",
    "id",
    "title",
    "category",
    "icon",
    "render",
    "supports_children",
    "allowed_parents",
    "allowed_children",
    "allowed_contexts",
    "default_children",
    "presets",
    "fields",
}
BLOCK_CATEGORIES = {"layout", "media", "interactive", "content", "marketing", "template", "plugin"}
RESERVED_BLOCK_FIELD_KEYS = {"children_html", "children_meta", "parent_ctx", "site_options"}
DISALLOWED_LOOP_FIELD_TYPES = {"repeater", "richtext", "gallery", "entry_ref", "term_ref"}

FIELD_SET_DIRECTIVE_KEYS = {
    "use_field_set",
    "flatten",
    "key",
    "label",
    "open_by_default",
    "pick",
    "omit",
    "defaults",
    "conditions",
    "field_conditions",
    "field_css_vars",
}

CORE_FIELD_SETS_META: dict[str, tuple[set[str], set[str], set[str]]] = {
    "core/entry_query": (
        {"query_mode", "include_ids", "type_key", "taxonomy_key", "term_ids", "include_descendants", "exclude_ids", "exclude_current", "sort", "limit", "offset"},
        {"include_ids", "type_key", "taxonomy_key", "term_ids", "exclude_ids"},
        set(),
    ),
    "core/product_query": (
        {"query_mode", "include_ids", "category_ids", "tag_ids", "exclude_ids", "on_sale_only", "in_stock_only", "sort", "limit", "offset"},
        {"include_ids", "category_ids", "tag_ids", "exclude_ids"},
        set(),
    ),
    "core/term_query": (
        {"query_mode", "taxonomy_key", "include_ids", "parent_only", "hide_empty", "limit"},
        {"taxonomy_key", "include_ids"},
        set(),
    ),
    "core/product_target": ({"source_mode", "product_id"}, {"product_id"}, set()),
    "core/grid_layout": ({"columns", "gap"}, set(), {"columns", "gap"}),
    "core/carousel_controls": (
        {"slides_per_view", "gap", "show_arrows", "show_dots", "loop", "autoplay_seconds"},
        set(),
        {"slides_per_view", "gap"},
    ),
    "core/flex_alignment": ({"direction", "wrap", "justify", "align", "gap"}, set(), {"direction", "gap"}),
    "core/box_spacing": ({"padding", "margin"}, set(), {"padding", "margin"}),
    "core/box_surface": ({"surface", "tone", "bg_color", "radius", "hover_effect"}, set(), {"bg_color"}),
    "core/background_media": (
        {"bg_color", "bg_gradient", "bg_image", "bg_video", "bg_overlay", "bg_focal_x", "bg_focal_y", "text_scheme"},
        set(),
        set(),
    ),
    "core/motion_reveal": ({"reveal", "reveal_delay"}, set(), set()),
    "core/section_header": ({"eyebrow", "heading", "heading_tag", "description", "align", "cta"}, set(), set()),
    "core/typography_style": ({"size", "weight", "font_family", "align", "color", "max_lines"}, set(), {"size", "align"}),
    "core/cta_button": ({"link", "variant", "size", "radius", "icon", "icon_pos"}, set(), set()),
    "core/media_frame": ({"aspect_ratio", "object_fit", "radius"}, set(), set()),
    "core/product_card_display": (
        {"aspect_ratio", "show_category", "show_rating", "show_badges", "show_quick_add", "card_surface"},
        set(),
        set(),
    ),
    "core/entry_card_display": (
        {"show_image", "aspect_ratio", "show_taxonomy", "show_date", "show_author", "show_reading_time", "show_excerpt", "excerpt_lines", "readmore_label"},
        set(),
        set(),
    ),
    "core/taxonomy_filter_bar": (
        {"show_taxonomy_filter", "filter_taxonomy", "filter_all_label", "filter_all_url", "filter_hide_empty"},
        {"filter_taxonomy"},
        set(),
    ),
    "core/pagination_controls": ({"pagination_mode", "prev_label", "next_label", "align", "appearance"}, set(), {"align"}),
    "core/empty_fallback": ({"hide_if_empty", "empty_message"}, set(), set()),
}


def _walk_plugin_block_fields(
    rel_bj: str,
    fields: list[object],
    is_loop_target: bool,
    errors: list[str],
    in_repeater: bool = False,
) -> None:
    for item in fields:
        if not isinstance(item, dict):
            continue
        use_set = item.get("use_field_set")
        if use_set is not None:
            if not isinstance(use_set, str) or "/" not in use_set:
                errors.append(f"{rel_bj}: 'use_field_set' must use 'core/<set_key>' format")
                continue
            unknown_dir = sorted(set(item.keys()) - FIELD_SET_DIRECTIVE_KEYS)
            if unknown_dir:
                errors.append(f"{rel_bj}: unknown use_field_set directive keys {unknown_dir} on '{use_set}'")
            owner, set_key = use_set.split("/", 1)
            if owner != "core" or not SNAKE_KEY_RE.fullmatch(set_key):
                errors.append(f"{rel_bj}: plugin blocks may only reference 'core/*' field sets, got '{use_set}'")
                continue
            meta = CORE_FIELD_SETS_META.get(use_set)
            if meta is None:
                errors.append(f"{rel_bj}: unknown core field set '{use_set}'")
                continue
            all_keys, loop_disallowed, scoped_disallowed = meta
            flatten = bool(item.get("flatten", False))
            skey = item.get("key")
            if flatten:
                if skey is not None:
                    errors.append(f"{rel_bj}: flattened use_field_set '{use_set}' forbids 'key'")
                if in_repeater and item.get("label") is not None:
                    errors.append(f"{rel_bj}: flattened use_field_set '{use_set}' with 'label' is forbidden inside repeater")
            else:
                if not isinstance(skey, str) or not SNAKE_KEY_RE.fullmatch(skey):
                    errors.append(f"{rel_bj}: scoped use_field_set '{use_set}' requires a valid snake_case 'key'")
                elif skey in RESERVED_BLOCK_FIELD_KEYS or skey.startswith("od_fs_"):
                    errors.append(f"{rel_bj}: scoped use_field_set key '{skey}' is reserved")
                for forbidden in ("field_css_vars", "field_conditions", "open_by_default"):
                    if item.get(forbidden) is not None:
                        errors.append(f"{rel_bj}: scoped use_field_set '{use_set}' forbids '{forbidden}' when flatten=false")
            pick = item.get("pick")
            omit = item.get("omit")
            if pick is not None and omit is not None:
                errors.append(f"{rel_bj}: 'pick' and 'omit' on '{use_set}' are mutually exclusive")
                retained = set(all_keys)
            elif pick is not None:
                if not isinstance(pick, list) or not pick or not all(isinstance(k, str) for k in pick):
                    errors.append(f"{rel_bj}: 'pick' on '{use_set}' must be a non-empty list of keys")
                    retained = set(all_keys)
                else:
                    bad_k = sorted(set(pick) - all_keys)
                    if bad_k:
                        errors.append(f"{rel_bj}: unknown pick keys {bad_k} on '{use_set}'")
                    retained = all_keys & set(pick)
            elif omit is not None:
                if not isinstance(omit, list) or not all(isinstance(k, str) for k in omit):
                    errors.append(f"{rel_bj}: 'omit' on '{use_set}' must be a list of keys")
                    retained = set(all_keys)
                else:
                    bad_k = sorted(set(omit) - all_keys)
                    if bad_k:
                        errors.append(f"{rel_bj}: unknown omit keys {bad_k} on '{use_set}'")
                    retained = all_keys - set(omit)
            else:
                retained = set(all_keys)
            if not flatten and (retained & scoped_disallowed):
                bad_scoped = sorted(retained & scoped_disallowed)
                errors.append(
                    f"{rel_bj}: scoped use_field_set '{use_set}' retains responsive/css_var fields {bad_scoped} which require flatten=true"
                )
            if is_loop_target and (retained & loop_disallowed):
                errors.append(f"{rel_bj}: loop_item-compatible block cannot use field set '{use_set}'")
            continue

        key = item.get("key")
        ftype = item.get("type")
        if isinstance(key, str) and (key in RESERVED_BLOCK_FIELD_KEYS or key.startswith("od_fs_")):
            errors.append(f"{rel_bj}: reserved template system field key {key!r}")
        if is_loop_target:
            if ftype in DISALLOWED_LOOP_FIELD_TYPES or item.get("options_source") is not None:
                errors.append(
                    f"{rel_bj}: loop_item-compatible block cannot use field '{key}' of type '{ftype}' or options_source"
                )
        sub = item.get("fields")
        if isinstance(sub, list):
            _walk_plugin_block_fields(rel_bj, sub, is_loop_target, errors, in_repeater or ftype == "repeater")

PACKAGE_ID_RE = re.compile(r"^[a-z0-9][a-z0-9-]{1,62}[a-z0-9]$")
KEBAB_32_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,31}$")
KEBAB_64_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,63}$")
SNAKE_KEY_RE = re.compile(r"^[a-z][a-z0-9_]{0,63}$")
SEMVER_RE = re.compile(r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$")
HOOK_SEG_RE = re.compile(r"^[a-z][a-z0-9_]{1,47}$")
RESERVED_HOOK_NS = {"core", "action", "route", "cron", "job"}
PARAM_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_-]{0,31}$")
REL_SAFE_SEG_RE = re.compile(r"^[A-Za-z0-9_-]+$")
REL_SAFE_FILE_RE = re.compile(r"^[A-Za-z0-9_.-]+$")
JS_STRING_OR_COMMENT_RE = re.compile(
    r"""//[^\n]*|/\*[\s\S]*?\*/|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`"""
)
JS_MODULE_SYNTAX_RE = re.compile(r"(?m)^\s*(?:export\b|import\s+[\w*{])")
AWAIT_OD_RE = re.compile(
    r"\bawait\s+od\.(?:kv|db|content|taxonomy|media|customer|crypto|mail|http|site|settings|secret|jobs|emit|applyFilters|renderTemplate)\b"
)
TOP_LEVEL_REG_NAMES = {"on", "addFilter", "addAction", "addRoute", "onCron", "onJob", "escapeHtml", "escapeAttr"}
OD_CALL_RE = re.compile(r"\bod\.([A-Za-z_][A-Za-z0-9_]*)\b")
CRON_EVERY_RE = re.compile(r"^@every\s+(\d+)m$")


def valid_package_id(value: str) -> bool:
    return 3 <= len(value) <= 64 and value not in {"core", "legacy"} and bool(PACKAGE_ID_RE.fullmatch(value))


def valid_snake_key(value: str) -> bool:
    return bool(value) and len(value) <= 64 and bool(SNAKE_KEY_RE.fullmatch(value))


def valid_public_asset_path(rel_posix: str) -> bool:
    if not rel_posix.startswith("assets/") or ".." in rel_posix or not rel_posix.isascii():
        return False
    parts = rel_posix.split("/")
    if len(parts) > 5 or len(rel_posix[len("assets/") :]) > 240:
        return False
    for seg in parts[:-1]:
        if not seg or not REL_SAFE_SEG_RE.fullmatch(seg):
            return False
    leaf = parts[-1]
    if not leaf or leaf.startswith(".") or "." not in leaf or not REL_SAFE_FILE_RE.fullmatch(leaf):
        return False
    stem, ext = leaf.rsplit(".", 1)
    return bool(stem) and ext.lower() in PUBLIC_ASSET_EXTS


def _contains_polyglot_markup(raw_bytes: bytes) -> bool:
    if raw_bytes.startswith(b"\x00asm"):
        return True
    trimmed = raw_bytes.lstrip()[:32].lower()
    if any(trimmed.startswith(prefix) for prefix in PLUGIN_ASSET_POLYGLOT_PREFIXES):
        return True
    head = raw_bytes[:256].lower()
    return b"<svg" in head or b"<script" in head


def _has_valid_asset_magic_bytes(ext: str, raw_bytes: bytes) -> bool:
    if ext == "png":
        return raw_bytes.startswith(b"\x89PNG\r\n\x1a\n")
    if ext in {"jpg", "jpeg"}:
        return raw_bytes.startswith(b"\xff\xd8\xff")
    if ext == "webp":
        return len(raw_bytes) >= 12 and raw_bytes[:4] == b"RIFF" and raw_bytes[8:12] == b"WEBP"
    if ext == "gif":
        return raw_bytes.startswith(b"GIF87a") or raw_bytes.startswith(b"GIF89a")
    if ext == "avif":
        return (
            len(raw_bytes) >= 12
            and raw_bytes[4:8] == b"ftyp"
            and raw_bytes[8:12] in {b"avif", b"avis", b"mif1"}
        )
    if ext == "ico":
        return raw_bytes.startswith(b"\x00\x00\x01\x00") or raw_bytes.startswith(b"\x00\x00\x02\x00")
    if ext == "woff2":
        return raw_bytes.startswith(b"wOF2")
    if ext == "woff":
        return raw_bytes.startswith(b"wOFF")
    if ext == "ttf":
        return raw_bytes.startswith(b"\x00\x01\x00\x00") or raw_bytes.startswith(b"true")
    if ext == "otf":
        return raw_bytes.startswith(b"OTTO")
    return False


def _validate_plugin_asset_file(rel: str, fpath: Path, errors: list[str]) -> None:
    if not valid_public_asset_path(rel):
        errors.append(
            f"{rel}: disallowed plugin asset path or extension under assets/ "
            "(only 14 public_asset_mime extensions css|js|mjs|png|jpg|jpeg|webp|gif|avif|ico|woff2|woff|ttf|otf allowed; no .svg/.html/.sql/.txt)"
        )
        return
    ext = fpath.suffix.lstrip(".").lower()
    raw_bytes = fpath.read_bytes()
    if ext in PUBLIC_ASSET_TEXT_EXTS:
        if len(raw_bytes) > MAX_PUBLIC_ASSET_TEXT_BYTES:
            errors.append(f"{rel}: public asset exceeds {MAX_PUBLIC_ASSET_TEXT_BYTES} byte limit")
        try:
            raw_bytes.decode("utf-8")
        except UnicodeDecodeError:
            errors.append(f"{rel}: text plugin asset must be valid UTF-8")
        return
    if not raw_bytes:
        errors.append(f"{rel}: binary plugin asset cannot be empty")
        return
    if len(raw_bytes) > MAX_PUBLIC_ASSET_BINARY_BYTES:
        errors.append(f"{rel}: public asset exceeds {MAX_PUBLIC_ASSET_BINARY_BYTES} byte limit")
    if _contains_polyglot_markup(raw_bytes):
        errors.append(f"{rel}: binary plugin asset contains disallowed active markup or Wasm prefix (polyglot rejected)")
    elif not _has_valid_asset_magic_bytes(ext, raw_bytes):
        errors.append(f"{rel}: binary plugin asset magic bytes do not match .{ext}")


def _parse_semver_tuple(raw: str) -> tuple[int, int, int] | None:
    if not SEMVER_RE.fullmatch(raw):
        return None
    core = raw.split("+", 1)[0].split("-", 1)[0]
    major, minor, patch = (int(x) for x in core.split("."))
    return (major, minor, patch)


def _valid_custom_hook_or_filter(name: str, allow_wildcard: bool = False) -> bool:
    if name in CORE_HOOKS or name in CORE_FILTERS or name == "plugin/manual_run":
        return False
    body = name[len("filter:") :] if name.startswith("filter:") else name
    if "/" not in body:
        return False
    ns, ev = body.split("/", 1)
    if "/" in ev or ns in RESERVED_HOOK_NS or not HOOK_SEG_RE.fullmatch(ns):
        return False
    if allow_wildcard and ev == "*":
        return True
    return bool(HOOK_SEG_RE.fullmatch(ev))


def _valid_cron_expr(expr: str) -> bool:
    t = expr.strip()
    if t in {"@hourly", "@daily"}:
        return True
    m = CRON_EVERY_RE.fullmatch(t)
    if m:
        return 1 <= int(m.group(1)) <= 1440
    parts = t.split()
    return len(parts) == 5


def _analyze_js_top_level_host_calls(js_src: str) -> tuple[list[int], list[int]]:
    """Return (top_level_host_call_lines, await_od_lines) cleanly without AST deps."""
    masked = JS_STRING_OR_COMMENT_RE.sub(
        lambda m: "".join("\n" if ch == "\n" else " " for ch in m.group(0)),
        js_src,
    )
    top_lines: list[int] = []
    await_lines: list[int] = [masked[: m.start()].count("\n") + 1 for m in AWAIT_OD_RE.finditer(masked)]

    scope_stack: list[str] = []  # "block" | "fn_block" | "paren" | "fn_paren"
    i = 0
    n = len(masked)
    line = 1
    prev_non_ws = ""
    while i < n:
        ch = masked[i]
        if ch == "\n":
            line += 1
            i += 1
            continue
        if ch.isspace():
            i += 1
            continue
        if ch == "{":
            # Detect function/method/arrow block (`) {` or `=> {`)
            lookback = masked[max(0, i - 32) : i].rstrip()
            kind = "fn_block" if lookback.endswith("=>") or lookback.endswith(")") else "block"
            scope_stack.append(kind)
            prev_non_ws = "{"
            i += 1
            continue
        if ch == "}":
            while scope_stack:
                popped = scope_stack.pop()
                if popped in {"block", "fn_block"}:
                    break
            prev_non_ws = "}"
            i += 1
            continue
        if ch == "(":
            scope_stack.append("paren")
            prev_non_ws = "("
            i += 1
            continue
        if ch == ")":
            while scope_stack:
                popped = scope_stack.pop()
                if popped == "paren":
                    break
            prev_non_ws = ")"
            i += 1
            continue
        if ch == "=" and i + 1 < n and masked[i + 1] == ">":
            rest = masked[i + 2 :].lstrip()
            if not rest.startswith("{"):
                # Single-expression arrow function `=> expr` active until `,`, `;`, `)` or EOF
                scope_stack.append("fn_arrow")
            prev_non_ws = "=>"
            i += 2
            continue
        if ch in {",", ";"} and scope_stack and scope_stack[-1] == "fn_arrow":
            scope_stack.pop()
            prev_non_ws = ch
            i += 1
            continue

        m = OD_CALL_RE.match(masked, i)
        if m and (i == 0 or not (masked[i - 1].isalnum() or masked[i - 1] in {"_", "$"})):
            ns = m.group(1)
            in_deferred = any(s in {"fn_block", "fn_arrow"} for s in scope_stack)
            if not in_deferred and ns not in TOP_LEVEL_REG_NAMES:
                top_lines.append(line)
            prev_non_ws = m.group(0)
            i = m.end()
            continue

        prev_non_ws = ch
        i += 1

    return top_lines, await_lines


def _validate_admin_extensions(
    ext: object,
    actions_by_id: dict[str, str],
    routes_by_id: dict[str, dict[str, object]],
    manifest_schema: int,
    errors: list[str],
) -> None:
    if not isinstance(ext, dict):
        errors.append("manifest.json: 'admin_extensions' must be an object")
        return
    if manifest_schema < 2:
        errors.append("manifest.json: 'admin_extensions' requires manifest_schema >= 2")
    if ext.get("schema_version") != 1:
        errors.append("admin_extensions: 'schema_version' must equal 1")

    cols = ext.get("columns") or []
    if len(cols) > 16:
        errors.append(f"admin_extensions.columns: {len(cols)} exceeds limit of 16")
    seen_cols: set[str] = set()
    for c in cols:
        if not isinstance(c, dict):
            continue
        lk = c.get("local_key", "")
        if (
            not isinstance(lk, str)
            or not valid_snake_key(lk)
            or lk in RESERVED_ADMIN_EXT_KEYS
            or lk.startswith(("core_", "layout_"))
            or lk in seen_cols
        ):
            errors.append(f"admin_extensions.columns: invalid or duplicate local_key {lk!r}")
        else:
            seen_cols.add(lk)
        aid = c.get("action_id")
        if aid is not None and aid not in actions_by_id:
            errors.append(f"admin_extensions.columns[{lk}]: unknown action_id {aid!r}")

    widgets = ext.get("dashboard_widgets") or []
    if len(widgets) > 8:
        errors.append(f"admin_extensions.dashboard_widgets: {len(widgets)} exceeds limit of 8")
    for w in widgets:
        if not isinstance(w, dict):
            continue
        aid = w.get("action_id")
        if aid is not None and aid not in actions_by_id:
            errors.append(f"admin_extensions.dashboard_widgets[{w.get('local_key')}]: unknown action_id {aid!r}")

    pages = ext.get("admin_pages") or []
    if pages and manifest_schema < 3:
        errors.append("admin_extensions.admin_pages requires manifest_schema >= 3")
    if len(pages) > 16:
        errors.append(f"admin_extensions.admin_pages: {len(pages)} exceeds limit of 16")
    seen_pages: set[str] = set()
    parent_map: dict[str, str | None] = {}
    for p in pages:
        if not isinstance(p, dict):
            continue
        lk = p.get("local_key", "")
        if (
            not isinstance(lk, str)
            or not valid_snake_key(lk)
            or lk in RESERVED_ADMIN_EXT_KEYS
            or lk.startswith(("core_", "layout_"))
            or lk in seen_pages
        ):
            errors.append(f"admin_extensions.admin_pages: invalid or duplicate local_key {lk!r}")
        else:
            seen_pages.add(lk)
        pm = p.get("parent_menu")
        parent_map[lk] = pm if isinstance(pm, str) else None
        if pm is not None and pm not in VALID_PARENT_MENUS and not (isinstance(pm, str) and pm.startswith("plugin:")):
            errors.append(f"admin_pages[{lk}]: invalid parent_menu {pm!r}")
        req_role = p.get("required_role", "admin")
        if req_role not in {"admin", "editor"}:
            errors.append(f"admin_pages[{lk}]: required_role must be 'admin' or 'editor'")
        rmode = p.get("render_mode")
        if rmode not in {"declarative", "iframe"}:
            errors.append(f"admin_pages[{lk}]: render_mode must be 'declarative' or 'iframe'")
        rid = p.get("route_id")
        if rmode == "iframe" and not (isinstance(rid, str) and rid.strip()):
            errors.append(f"admin_pages[{lk}]: render_mode='iframe' requires 'route_id'")
        if isinstance(rid, str) and rid.strip():
            r = routes_by_id.get(rid)
            if r is None:
                errors.append(f"admin_pages[{lk}]: route_id {rid!r} does not exist in routes")
            else:
                if (
                    r.get("mount", "scoped") != "scoped"
                    or str(r.get("method", "")).upper() != "GET"
                    or r.get("access", "public") not in {"admin", "session"}
                    or ":" in str(r.get("path", ""))
                ):
                    errors.append(f"admin_pages[{lk}]: route_id {rid!r} must be parameterless Scoped GET (admin|session)")
                if req_role == "editor" and r.get("access") == "admin":
                    errors.append(f"admin_pages[{lk}]: required_role='editor' cannot reference an access='admin' route")

    for lk, pm in parent_map.items():
        if isinstance(pm, str) and pm.startswith("plugin:"):
            pkey = pm[len("plugin:") :]
            if pkey == lk or pkey not in parent_map:
                errors.append(f"admin_pages[{lk}]: parent_menu {pm!r} must reference another sibling admin_page")
            elif isinstance(parent_map.get(pkey), str) and str(parent_map[pkey]).startswith("plugin:"):
                errors.append(f"admin_pages[{lk}]: admin_pages nesting exceeds 1 level")


def _validate_editor_panels(
    panels: object,
    field_group_keys: set[str],
    actions_by_id: dict[str, str],
    routes_by_id: dict[str, dict[str, object]],
    manifest_schema: int,
    errors: list[str],
) -> None:
    if not isinstance(panels, list):
        errors.append("manifest.json: 'editor_panels' must be an array")
        return
    if panels and manifest_schema < 2:
        errors.append("manifest.json: 'editor_panels' requires manifest_schema >= 2")
    if len(panels) > 16:
        errors.append(f"editor_panels: {len(panels)} exceeds limit of 16")
    seen_keys = set(field_group_keys)
    role_rank = {"editor": 0, "admin": 1}
    for ep in panels:
        if not isinstance(ep, dict):
            continue
        lk = ep.get("local_key", "")
        if not isinstance(lk, str) or lk.startswith(("core:", "layout:")) or not valid_snake_key(lk):
            errors.append(f"editor_panels: invalid local_key {lk!r}")
        elif lk in seen_keys:
            errors.append(f"editor_panels: local_key {lk!r} duplicates another panel or field_group")
        else:
            seen_keys.add(lk)

        mode = ep.get("mode", "action")
        min_view = ep.get("min_view_role") or "editor"
        min_edit = ep.get("min_edit_role") or "editor"
        if mode == "action":
            aid = ep.get("action_id", "")
            if aid not in actions_by_id:
                errors.append(f"editor_panels[{lk}]: action_id {aid!r} does not exist in actions")
            elif role_rank.get(min_edit, 0) < role_rank.get(actions_by_id[aid], 1):
                errors.append(f"editor_panels[{lk}]: min_edit_role '{min_edit}' is lower than action required_role")
        elif mode == "metabox":
            if manifest_schema < 3:
                errors.append(f"editor_panels[{lk}]: mode='metabox' requires manifest_schema >= 3")
            fields = ep.get("fields") or []
            rid = ep.get("render_route_id")
            if not fields and not (isinstance(rid, str) and rid.strip()):
                errors.append(f"editor_panels[{lk}]: metabox must specify fields and/or render_route_id")
            if len(fields) > 32:
                errors.append(f"editor_panels[{lk}]: metabox exceeds max 32 fields")
            if isinstance(rid, str) and rid.strip():
                r = routes_by_id.get(rid)
                if r is None:
                    errors.append(f"editor_panels[{lk}]: render_route_id {rid!r} does not exist in routes")
                else:
                    if (
                        r.get("mount", "scoped") != "scoped"
                        or str(r.get("method", "")).upper() != "GET"
                        or r.get("access", "public") not in {"admin", "session"}
                        or ":" in str(r.get("path", ""))
                    ):
                        errors.append(f"editor_panels[{lk}]: render_route_id {rid!r} must be parameterless Scoped GET (admin|session)")
                    if min_view == "editor" and r.get("access") == "admin":
                        errors.append(f"editor_panels[{lk}]: min_view_role='editor' cannot reference access='admin' route")
            said = ep.get("save_action_id")
            if isinstance(said, str) and said.strip():
                if said not in actions_by_id:
                    errors.append(f"editor_panels[{lk}]: save_action_id {said!r} does not exist in actions")
                elif role_rank.get(min_edit, 0) < role_rank.get(actions_by_id[said], 1):
                    errors.append(f"editor_panels[{lk}]: min_edit_role '{min_edit}' is lower than save_action_id required_role")
        else:
            errors.append(f"editor_panels[{lk}]: unsupported mode {mode!r}")


def _is_allowed_plugin_abi_file(rel: str) -> bool:
    if rel in ALLOWED_PLUGIN_ROOT_FILES:
        return True
    if rel.startswith("blocks/") or rel.startswith("templates/"):
        return True  # Detailed blocks/* and templates/*.html checks validate inner shapes
    if rel.startswith("languages/") and rel.endswith((".pot", ".po", ".mo")):
        return True
    if rel.startswith("assets/"):
        return valid_public_asset_path(rel)
    return False


def _extract_bounded_plugin_zip(zip_path: Path, dest_dir: Path) -> list[str]:
    """Safely extract a bounded plugin .zip archive into dest_dir, matching Rust ZIP guards."""
    errors: list[str] = []
    if zip_path.stat().st_size > MAX_PLUGIN_ZIP_BYTES:
        return [f"Plugin ZIP exceeds {MAX_PLUGIN_ZIP_BYTES} byte (5 MiB) limit"]
    try:
        zf_ctx = zipfile.ZipFile(zip_path, "r")
    except (zipfile.BadZipFile, OSError) as exc:
        return [f"Invalid ZIP archive: {exc}"]

    with zf_ctx as zf:
        infos = zf.infolist()
        raw_names = [i.filename for i in infos]
        if len(raw_names) != len(set(raw_names)):
            return ["ZIP contains duplicate entry names"]
        seen_lower: dict[str, str] = {}
        regular_files = 0
        total_decoded = 0
        for info in infos:
            mode = (info.external_attr >> 16) & 0o170000
            if mode == 0o120000:
                errors.append(f"{info.filename}: ZIP symlink entry is forbidden")
                continue
            raw = info.filename
            is_dir = info.is_dir()
            norm = raw.rstrip("/") if is_dir else raw
            if not norm or norm.startswith("/") or "\\" in norm or "\x00" in norm:
                errors.append(f"{info.filename!r}: unsafe path in ZIP")
                continue
            if any(seg in {"", ".", ".."} for seg in norm.split("/")):
                errors.append(f"{info.filename!r}: unsafe path segment in ZIP")
                continue
            if is_dir:
                if info.file_size != 0:
                    errors.append(f"{norm}: ZIP directory entry must be empty")
                continue
            if mode not in (0, 0o100000):
                errors.append(f"{norm}: ZIP entry must be a regular file")
                continue
            regular_files += 1
            if regular_files > MAX_PLUGIN_FILES:
                return errors + [f"Plugin ZIP contains more than {MAX_PLUGIN_FILES} files"]
            low = norm.lower()
            if low in seen_lower:
                errors.append(f"{norm}: path collides with '{seen_lower[low]}' under case-folding")
                continue
            seen_lower[low] = norm

            remaining = MAX_UNCOMPRESSED_TOTAL_BYTES - total_decoded
            with zf.open(info, "r") as src:
                data = src.read(remaining + 1)
            csize = info.compress_size
            if (csize == 0 and len(data) > 0) or (csize > 0 and len(data) > csize * MAX_ZIP_EXPANSION_RATIO):
                return errors + [f"{norm}: ZIP entry exceeds max {MAX_ZIP_EXPANSION_RATIO}x expansion ratio"]
            total_decoded += len(data)
            if total_decoded > MAX_UNCOMPRESSED_TOTAL_BYTES:
                return errors + [f"Plugin decoded size ({total_decoded} bytes) exceeds 10 MiB limit"]

            out_path = dest_dir / norm
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_bytes(data)
    return errors


def _append_plugin_cli_check(report: dict[str, object], target_path: Path, opendash_bin: Path | None) -> None:
    if opendash_bin is None:
        return
    proc = subprocess.run(
        [str(opendash_bin), "check", "plugin", str(target_path)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    cli_result = {"exit_code": proc.returncode, "output": (proc.stdout or proc.stderr).strip()}
    report["cli_check"] = cli_result
    if proc.returncode != 0:
        errs = report.get("errors")
        if isinstance(errs, list):
            errs.append(f"opendash check plugin failed: {cli_result['output']}")
        report["ok"] = False


def check_plugin_dir(plugin_dir: Path, opendash_bin: Path | None = None) -> dict[str, object]:
    if plugin_dir.is_file():
        if plugin_dir.suffix.lower() != ".zip":
            report: dict[str, object] = {
                "ok": False,
                "plugin_id": "",
                "plugin_dir": str(plugin_dir),
                "manifest_schema": 0,
                "errors": [f"{plugin_dir.name}: expected a plugin directory or .zip archive"],
                "warnings": [],
                "cli_check": None,
            }
            _append_plugin_cli_check(report, plugin_dir, opendash_bin)
            return report
        with tempfile.TemporaryDirectory() as tmp:
            staged = Path(tmp) / "plugin"
            staged.mkdir()
            zip_errors = _extract_bounded_plugin_zip(plugin_dir, staged)
            if zip_errors:
                report = {
                    "ok": False,
                    "plugin_id": "",
                    "plugin_dir": str(plugin_dir),
                    "manifest_schema": 0,
                    "errors": zip_errors,
                    "warnings": [],
                    "cli_check": None,
                }
                _append_plugin_cli_check(report, plugin_dir, opendash_bin)
                return report
            report = _check_plugin_dir_contents(staged)
        report["plugin_dir"] = str(plugin_dir)
        _append_plugin_cli_check(report, plugin_dir, opendash_bin)
        return report

    report = _check_plugin_dir_contents(plugin_dir)
    _append_plugin_cli_check(report, plugin_dir, opendash_bin)
    return report


def _check_plugin_dir_contents(plugin_dir: Path) -> dict[str, object]:
    errors: list[str] = []
    warnings: list[str] = []

    manifest_path = plugin_dir / "manifest.json"
    if not manifest_path.is_file():
        return {
            "ok": False,
            "plugin_id": "",
            "plugin_dir": str(plugin_dir),
            "manifest_schema": 0,
            "errors": ["Missing manifest.json"],
            "warnings": [],
            "cli_check": None,
        }

    # Detect unpackaged WASM/Rust/AS build workspaces before walking thousands of generated files
    top_entries = sorted(p.name for p in plugin_dir.iterdir())
    workspace_hits = [name for name in top_entries if name in BUILD_WORKSPACE_ITEMS]
    if workspace_hits:
        errors.append(
            "Unpackaged source/build workspace items present ("
            + ", ".join(workspace_hits)
            + "); stage only runtime ABI files (manifest.json, plugin.js XOR plugin.wasm, optional README.md, blocks/, templates/, languages/, assets/) into a clean folder or .zip archive (e.g. via 'opendash pack plugin')"
        )

    # Package file walk (caps, depth <= 4, no symlinks/hidden entries, strict ABI whitelist, no collisions)
    counted_files: list[str] = []
    seen_lower: dict[str, str] = {}
    total_bytes = 0
    for root_str, dirnames, filenames in os.walk(plugin_dir, topdown=True, followlinks=False):
        cur_dir = Path(root_str)
        rel_dir = "" if cur_dir == plugin_dir else cur_dir.relative_to(plugin_dir).as_posix()
        depth = 0 if not rel_dir else len(rel_dir.split("/"))

        kept_dirs: list[str] = []
        for dname in sorted(dirnames):
            rel = dname if not rel_dir else f"{rel_dir}/{dname}"
            if depth == 0 and dname in BUILD_WORKSPACE_ITEMS:
                continue
            dpath = cur_dir / dname
            if dpath.is_symlink():
                errors.append(f"{rel}: symlinks are forbidden in plugin packages")
                continue
            if dname.startswith("."):
                errors.append(f"{rel}: hidden '.' files/directories are forbidden in plugin packages")
                continue
            if depth + 1 > MAX_PLUGIN_DIR_DEPTH:
                errors.append(f"{rel}: plugin directory exceeds max depth {MAX_PLUGIN_DIR_DEPTH}")
                continue
            low = rel.lower()
            if low in seen_lower:
                errors.append(f"{rel}: path collides with '{seen_lower[low]}' under case-folding")
            else:
                seen_lower[low] = rel
            kept_dirs.append(dname)
        dirnames[:] = kept_dirs

        for fname in sorted(filenames):
            rel = fname if not rel_dir else f"{rel_dir}/{fname}"
            if depth == 0 and fname in BUILD_WORKSPACE_ITEMS:
                continue
            fpath = cur_dir / fname
            if fpath.is_symlink():
                errors.append(f"{rel}: symlinks are forbidden in plugin packages")
                continue
            if fname.startswith("."):
                errors.append(f"{rel}: hidden '.' files/directories are forbidden in plugin packages")
                continue
            if depth > MAX_PLUGIN_DIR_DEPTH:
                errors.append(f"{rel}: file exceeds max directory depth {MAX_PLUGIN_DIR_DEPTH}")
            low = rel.lower()
            if low in seen_lower:
                errors.append(f"{rel}: path collides with '{seen_lower[low]}' under case-folding")
            else:
                seen_lower[low] = rel
            counted_files.append(rel)
            total_bytes += fpath.stat().st_size
            if not _is_allowed_plugin_abi_file(rel):
                errors.append(f"{rel}: unsupported file in plugin ABI package")

    if len(counted_files) > MAX_PLUGIN_FILES:
        errors.append(f"Plugin package has {len(counted_files)} files, exceeding max {MAX_PLUGIN_FILES}")
    if total_bytes > MAX_UNCOMPRESSED_TOTAL_BYTES:
        errors.append(f"Plugin decoded size ({total_bytes} bytes) exceeds 10 MiB limit")

    if manifest_path.stat().st_size > MAX_MANIFEST_BYTES:
        errors.append(f"manifest.json exceeds {MAX_MANIFEST_BYTES} byte (64 KiB) limit")

    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except Exception as exc:
        return {
            "ok": False,
            "plugin_id": "",
            "plugin_dir": str(plugin_dir),
            "manifest_schema": 0,
            "errors": errors + [f"manifest.json parse error: {exc}"],
            "warnings": warnings,
            "cli_check": None,
        }
    if not isinstance(manifest, dict):
        return {
            "ok": False,
            "plugin_id": "",
            "plugin_dir": str(plugin_dir),
            "manifest_schema": 0,
            "errors": errors + ["manifest.json must be a JSON object"],
            "warnings": warnings,
            "cli_check": None,
        }

    unknown_m = sorted(set(manifest.keys()) - MANIFEST_KEYS)
    if unknown_m:
        errors.append(f"manifest.json: unknown fields rejected by PluginManifest: {unknown_m}")

    plugin_id = manifest.get("id", "")
    if not isinstance(plugin_id, str) or not valid_package_id(plugin_id):
        errors.append(f"manifest.json: invalid 'id' ({plugin_id!r}); must be 3..=64 [a-z0-9-] without '_'")
        plugin_id = plugin_id if isinstance(plugin_id, str) else ""

    if manifest.get("api_version") != 1:
        errors.append("manifest.json: 'api_version' must equal 1")

    manifest_schema = manifest.get("manifest_schema", 1)
    if not isinstance(manifest_schema, int) or isinstance(manifest_schema, bool) or not (1 <= manifest_schema <= 4):
        errors.append(f"manifest.json: 'manifest_schema' must be 1..=4, got {manifest_schema!r}")
        manifest_schema = 1

    min_host_ver = manifest.get("min_host_version")
    min_host_tuple = _parse_semver_tuple(min_host_ver) if isinstance(min_host_ver, str) else None
    if min_host_ver is not None and min_host_tuple is None:
        errors.append(f"manifest.json: invalid 'min_host_version' ({min_host_ver!r})")

    version = manifest.get("version")
    if not isinstance(version, str) or _parse_semver_tuple(version) is None:
        errors.append(f"manifest.json: invalid SemVer 2.0.0 'version' ({version!r})")

    name = manifest.get("name")
    if not isinstance(name, str) or not (1 <= len(name.strip()) <= 100):
        errors.append("manifest.json: 'name' must be 1..=100 chars")
    desc = manifest.get("description")
    if desc is not None and (not isinstance(desc, str) or len(desc) > 500):
        errors.append("manifest.json: 'description' must be <= 500 chars")

    entrypoint = manifest.get("entrypoint", "plugin.wasm")
    if entrypoint not in {"plugin.js", "plugin.wasm"}:
        errors.append(f"manifest.json: 'entrypoint' must be 'plugin.js' or 'plugin.wasm', got {entrypoint!r}")
    has_js = (plugin_dir / "plugin.js").is_file()
    has_wasm = (plugin_dir / "plugin.wasm").is_file()
    if has_js and has_wasm:
        errors.append("Plugin package must not contain both plugin.js and plugin.wasm")
    if isinstance(entrypoint, str) and entrypoint in {"plugin.js", "plugin.wasm"}:
        ep_path = plugin_dir / entrypoint
        if not ep_path.is_file():
            errors.append(f"Missing entrypoint file '{entrypoint}'")
        elif ep_path.stat().st_size > MAX_ENTRYPOINT_BYTES:
            errors.append(f"{entrypoint} exceeds 2 MiB limit")
        elif entrypoint == "plugin.wasm" and ep_path.read_bytes()[:4] != b"\x00asm":
            errors.append("plugin.wasm does not begin with valid WebAssembly magic header '\\x00asm'")

    # Declarations & field_groups conflict check
    decl = manifest.get("declarations") or {}
    if decl is not None and not isinstance(decl, dict):
        errors.append("manifest.json: 'declarations' must be an object")
        decl = {}
    top_fg = manifest.get("field_groups")
    if top_fg is not None and isinstance(decl, dict) and "field_groups" in decl:
        errors.append("manifest.json: cannot declare both top-level 'field_groups' and 'declarations.field_groups'")
    if top_fg is not None and manifest_schema < 2:
        errors.append("manifest.json: top-level 'field_groups' requires manifest_schema >= 2")
    fg_list = top_fg if top_fg is not None else (decl.get("field_groups") or [])
    fg_keys = {fg.get("local_key") for fg in fg_list if isinstance(fg, dict) and isinstance(fg.get("local_key"), str)} if isinstance(fg_list, list) else set()
    if isinstance(decl, dict) and (decl.get("options_pages") or []) and manifest_schema < 3:
        errors.append("manifest.json: 'declarations.options_pages' requires manifest_schema >= 3")

    # Permissions checks
    perms = manifest.get("permissions") or {}
    if not isinstance(perms, dict):
        errors.append("manifest.json: 'permissions' must be an object")
        perms = {}
    unknown_perms = sorted(set(perms.keys()) - PERMISSION_KEYS)
    if unknown_perms:
        errors.append(f"permissions: unknown fields: {unknown_perms}")
    for sp in perms.get("sqlite") or []:
        if sp not in SQLITE_PERMS:
            errors.append(f"permissions.sqlite: invalid token {sp!r}")
    for u in perms.get("http") or []:
        if not isinstance(u, str) or (u.strip() not in {"*", "https://*"} and urlsplit(u.strip()).scheme not in {"http", "https"}):
            errors.append(f"permissions.http: invalid entry {u!r}")
    for ng in perms.get("network") or []:
        if isinstance(ng, dict) and ng.get("scheme", "https") not in {"http", "https"}:
            errors.append(f"permissions.network: invalid scheme {ng.get('scheme')!r}")
        if isinstance(ng, dict) and any(m.upper() not in NETWORK_METHODS for m in (ng.get("methods") or ["GET"])):
            errors.append("permissions.network: unsupported HTTP method")
    settings_schema = manifest.get("settings_schema") or []
    secret_keys = {
        s.get("key")
        for s in settings_schema
        if isinstance(s, dict) and s.get("type") == "secret" and isinstance(s.get("key"), str)
    }
    for sk in perms.get("plugin_secrets_read") or []:
        if sk == "*" or not valid_snake_key(str(sk)) or sk not in secret_keys:
            errors.append(f"permissions.plugin_secrets_read: key {sk!r} must match a 'secret' field in settings_schema (no '*')")
    for label, gkey, base_key, all_pub in (
        ("read", "content_read_private", "content_read", bool(perms.get("content_read_all_public"))),
        ("write", "content_write_private", "content_write", False),
    ):
        base_list = perms.get(base_key) or []
        for g in perms.get(gkey) or []:
            if not isinstance(g, dict):
                continue
            ct = g.get("content_type", "")
            fkeys = g.get("field_keys") or []
            if ct == "*" or not valid_snake_key(str(ct)):
                errors.append(f"permissions.{gkey}: '*' forbidden, content_type {ct!r} must be snake_case")
            elif not all_pub and ct not in base_list and "*" not in base_list:
                errors.append(f"permissions.{gkey}: content_type {ct!r} requires base permissions.{base_key}")
            if not (1 <= len(fkeys) <= 64) or any(fk == "*" or not valid_snake_key(str(fk)) for fk in fkeys):
                errors.append(f"permissions.{gkey}: field_keys must have 1..=64 valid snake_case keys (no '*')")

    emit_patterns = perms.get("custom_hooks_emit") or []
    if len(emit_patterns) > 64:
        errors.append("permissions.custom_hooks_emit exceeds max 64 patterns")
    for pat in emit_patterns:
        if not isinstance(pat, str) or not _valid_custom_hook_or_filter(pat, allow_wildcard=True):
            errors.append(f"permissions.custom_hooks_emit: invalid pattern {pat!r}")

    # Hooks & filters checks
    hooks = manifest.get("hooks") or []
    filters = manifest.get("filters") or []
    uses_p4_hooks = False
    has_non_v2_core_hook = False
    for h in hooks:
        ev = h.get("event") if isinstance(h, dict) else h
        if isinstance(h, dict) or (isinstance(ev, str) and ev not in CORE_HOOKS):
            uses_p4_hooks = True
        if isinstance(ev, str) and ev not in CORE_V1_V2_HOOKS:
            has_non_v2_core_hook = True
        if not isinstance(ev, str) or (ev not in CORE_HOOKS and not _valid_custom_hook_or_filter(ev)):
            errors.append(f"hooks: invalid event {ev!r}")
    uses_commerce_filter = False
    for f in filters:
        ev = f.get("event") if isinstance(f, dict) else f
        if isinstance(f, dict) or (isinstance(ev, str) and ev not in CORE_FILTERS):
            uses_p4_hooks = True
        if isinstance(ev, str) and ev == "filter:commerce/checkout_redirect":
            uses_commerce_filter = True
        if not isinstance(ev, str) or (ev not in CORE_FILTERS and (not ev.startswith("filter:") or not _valid_custom_hook_or_filter(ev))):
            errors.append(f"filters: invalid filter {ev!r}")

    # Routes checks
    routes = manifest.get("routes") or []
    if len(routes) > MAX_ROUTES:
        errors.append(f"routes: {len(routes)} exceeds max {MAX_ROUTES}")
    routes_by_id: dict[str, dict[str, object]] = {}
    seen_tuples: set[tuple[str, str, str]] = set()
    uses_p4_route = False
    for r in routes:
        if not isinstance(r, dict):
            continue
        rid = r.get("id", "")
        if not isinstance(rid, str) or not KEBAB_64_RE.fullmatch(rid):
            errors.append(f"routes: invalid kebab-case id {rid!r}")
        elif rid in routes_by_id:
            errors.append(f"routes: duplicate route id {rid!r}")
        else:
            routes_by_id[rid] = r
        method = str(r.get("method", "")).upper()
        access = r.get("access", "public")
        mount = r.get("mount", "scoped")
        path = str(r.get("path", ""))
        if method not in ROUTE_METHODS:
            errors.append(f"routes[{rid}]: unsupported method {method!r}")
        if access not in ROUTE_ACCESS or (method == "GET" and access == "webhook"):
            errors.append(f"routes[{rid}]: invalid access={access!r} for method={method}")
        if mount not in {"scoped", "root"}:
            errors.append(f"routes[{rid}]: invalid mount {mount!r}")
        if r.get("accepts_multipart"):
            uses_p4_route = True
            if method not in {"POST", "PUT", "PATCH"} or access == "webhook":
                errors.append(f"routes[{rid}]: accepts_multipart requires POST|PUT|PATCH and access != 'webhook'")
        if not path.startswith("/") or len(path) > 128 or ".." in path or (len(path) > 1 and path.endswith("/")):
            errors.append(f"routes[{rid}]: invalid path {path!r}")
        elif path != "/":
            segs = path[1:].split("/")
            if len(segs) > 8:
                errors.append(f"routes[{rid}]: path exceeds 8 segments")
            seen_params: set[str] = set()
            for seg in segs:
                if not seg:
                    errors.append(f"routes[{rid}]: empty segment in path {path!r}")
                elif seg.startswith(":"):
                    pname = seg[1:]
                    if not PARAM_RE.fullmatch(pname) or pname in seen_params:
                        errors.append(f"routes[{rid}]: invalid/duplicate param segment {seg!r}")
                    seen_params.add(pname)
                elif ":" in seg:
                    errors.append(f"routes[{rid}]: ':' allowed only at parameter start ({seg!r})")
        if mount == "root":
            if path == "/" or path.lstrip("/").split("/", 1)[0].lower() in RESERVED_SYSTEM_ROOTS:
                errors.append(f"routes[{rid}]: root mount path {path!r} collides with '/' or reserved system prefix")
        rtuple = (mount, method, path)
        if rtuple in seen_tuples:
            errors.append(f"routes[{rid}]: duplicate (mount, method, path) tuple {rtuple}")
        seen_tuples.add(rtuple)
        rcaps = r.get("capabilities") or []
        if not rcaps:
            warnings.append(f"routes[{rid}]: empty capabilities[] denies P4 ops; specify explicit capabilities for least privilege")
        for cap in rcaps:
            if cap not in ROUTE_CAPABILITIES:
                errors.append(f"routes[{rid}]: capability {cap!r} not in 28 route capability allowlist")
            if cap in P4_SCOPED_CAPS:
                uses_p4_route = True
        if "commerce_read" in rcaps and not perms.get("commerce_read") and not perms.get("commerce_write"):
            errors.append(f"routes[{rid}]: capability 'commerce_read' requires permissions.commerce_read or permissions.commerce_write")
        if "commerce_write" in rcaps and not perms.get("commerce_write"):
            errors.append(f"routes[{rid}]: capability 'commerce_write' requires permissions.commerce_write")

    # Actions checks
    actions = manifest.get("actions") or []
    actions_by_id: dict[str, str] = {}
    uses_p4_action = False
    uses_lifecycle_v011 = False
    for a in actions:
        if not isinstance(a, dict):
            continue
        aid = a.get("id", "")
        role = a.get("required_role", "admin")
        if not isinstance(aid, str) or not (valid_package_id(aid) or valid_snake_key(aid)):
            errors.append(f"actions: invalid action id {aid!r}")
        elif aid in actions_by_id:
            errors.append(f"actions: duplicate action id {aid!r}")
        else:
            actions_by_id[aid] = role if isinstance(role, str) else "admin"
        if role not in {"admin", "editor"}:
            errors.append(f"actions[{aid}]: required_role must be 'admin' or 'editor'")
        acaps = set(a.get("capabilities") or [])
        for cap in acaps:
            if cap not in ACTION_CAPABILITIES:
                errors.append(f"actions[{aid}]: capability {cap!r} not in 31 action capability allowlist")
            if cap in P4_SCOPED_CAPS:
                uses_p4_action = True
            if cap in {"content_trash_read", "content_restore", "content_purge"}:
                uses_lifecycle_v011 = True
        if "commerce_read" in acaps and not perms.get("commerce_read") and not perms.get("commerce_write"):
            errors.append(f"actions[{aid}]: capability 'commerce_read' requires permissions.commerce_read or permissions.commerce_write")
        if "commerce_write" in acaps and not perms.get("commerce_write"):
            errors.append(f"actions[{aid}]: capability 'commerce_write' requires permissions.commerce_write")
        if ("content_restore" in acaps and "content_purge" in acaps) or (
            acaps & {"content_restore", "content_purge"}
            and acaps & {"kv_write", "kv_delete", "db_write", "db_migrate", "content_write", "content_delete", "commerce_write", "http", "mail_send"}
        ):
            errors.append(f"actions[{aid}]: content_restore/content_purge cannot combine with destructive/write/http/mail caps")

    # Cron checks
    crons = manifest.get("cron") or []
    if len(crons) > MAX_CRON_JOBS:
        errors.append(f"cron: {len(crons)} jobs exceed max {MAX_CRON_JOBS}")
    for c in crons:
        if isinstance(c, dict) and not _valid_cron_expr(str(c.get("schedule", ""))):
            errors.append(f"cron[{c.get('id')}]: invalid cron schedule {c.get('schedule')!r}")

    # Schema version & min_host_version gate checks
    if any(perms.get(k) for k in ("content_trash_read", "content_restore", "content_purge")):
        uses_lifecycle_v011 = True
    if any(perms.get(k) for k in ("content_read_private", "content_write_private")):
        if manifest_schema < 2 or min_host_ver is None:
            errors.append("content_read_private/content_write_private require manifest_schema >= 2 and min_host_version")

    render_cache = manifest.get("render_cache", "by_route")
    uses_v3 = (
        uses_lifecycle_v011
        or entrypoint == "plugin.js"
        or render_cache != "by_route"
        or bool(routes)
        or bool(filters)
        or bool(settings_schema)
        or bool(crons)
        or bool(perms.get("content_read_all_public"))
        or bool(perms.get("taxonomy_read"))
        or bool(perms.get("media_read"))
        or bool(perms.get("site_options_read"))
        or bool(perms.get("plugin_settings_read"))
        or bool(perms.get("customer_read"))
        or bool(perms.get("customer_write"))
        or bool(perms.get("plugin_secrets_read"))
        or bool(perms.get("content_delete"))
        or bool(decl.get("options_pages") if isinstance(decl, dict) else False)
        or any(isinstance(ep, dict) and ep.get("mode") == "metabox" for ep in (manifest.get("editor_panels") or []))
        or has_non_v2_core_hook
    )
    if uses_v3 and (manifest_schema < 3 or min_host_ver is None):
        errors.append("v3 plugin features (plugin.js, filters, routes, settings_schema, cron, metabox, v3 perms/hooks) require manifest_schema >= 3 and min_host_version")

    uses_commerce_v020 = (
        bool(perms.get("commerce_read"))
        or bool(perms.get("commerce_write"))
        or uses_commerce_filter
    )
    uses_v4 = (
        bool(emit_patterns)
        or bool(perms.get("media_write"))
        or bool(perms.get("taxonomy_write"))
        or bool(perms.get("jobs_enqueue"))
        or bool(perms.get("commerce_read"))
        or bool(perms.get("commerce_write"))
        or any(isinstance(u, str) and u.strip().lower() in {"*", "https://*"} for u in (perms.get("http") or []))
        or uses_p4_hooks
        or uses_p4_route
        or uses_p4_action
    )
    if manifest_schema == 4 and min_host_ver is None:
        errors.append("manifest_schema 4 requires min_host_version")
    if uses_v4 and (manifest_schema < 4 or min_host_ver is None):
        errors.append("v4 extensibility features (custom hooks/filters, priority, multipart/media_write, taxonomy_write, jobs, wildcard http, commerce_read/commerce_write) require manifest_schema == 4 and min_host_version")
    if uses_lifecycle_v011 and (min_host_tuple is None or min_host_tuple < (0, 1, 1)):
        errors.append("Lifecycle permissions (content_trash_read, content_restore, content_purge) require min_host_version >= 0.1.1")
    if uses_commerce_v020 and (min_host_tuple is None or min_host_tuple < (0, 2, 0)):
        errors.append("Commerce host ABI (commerce_read/commerce_write, filter:commerce/checkout_redirect) requires min_host_version >= 0.2.0")

    # public_assets & schema-4 forbidden legacy files
    pub_assets = manifest.get("public_assets")
    assets_on_disk = [r for r in counted_files if r.startswith("assets/")]
    if pub_assets is not None:
        if manifest_schema != 4:
            errors.append("manifest.json: 'public_assets' requires manifest_schema == 4")
        elif not isinstance(pub_assets, list):
            errors.append("manifest.json: 'public_assets' must be an array")
        else:
            seen_pa: set[str] = set()
            for pa in pub_assets:
                if not isinstance(pa, str) or not valid_public_asset_path(pa) or pa.lower() in seen_pa:
                    errors.append(f"public_assets: invalid or duplicate path {pa!r}")
                else:
                    seen_pa.add(pa.lower())
                    fpa = plugin_dir / pa
                    if not fpa.is_file():
                        errors.append(f"public_assets: missing packaged file '{pa}'")
    for asset_rel in assets_on_disk:
        _validate_plugin_asset_file(asset_rel, plugin_dir / asset_rel, errors)
    if assets_on_disk and manifest_schema != 4:
        errors.append("assets/ directory in plugins requires manifest_schema == 4")
    if manifest_schema == 4:
        for legacy_f in ("blocks.json", "admin-extensions.json"):
            if (plugin_dir / legacy_f).is_file():
                errors.append(f"Schema 4 plugin package forbids legacy root file '{legacy_f}'")

    if manifest.get("admin_extensions") is not None:
        _validate_admin_extensions(manifest["admin_extensions"], actions_by_id, routes_by_id, manifest_schema, errors)
    if manifest.get("editor_panels") is not None:
        _validate_editor_panels(manifest["editor_panels"], fg_keys, actions_by_id, routes_by_id, manifest_schema, errors)

    # plugin.js checks
    if has_js:
        js_src = (plugin_dir / "plugin.js").read_text(encoding="utf-8", errors="replace")
        masked = JS_STRING_OR_COMMENT_RE.sub(lambda m: "\n" * m.group(0).count("\n"), js_src)
        if JS_MODULE_SYNTAX_RE.search(masked):
            errors.append("plugin.js: Boa script mode forbids ES module 'export'/'import' syntax; use global `od.*`")
        top_lines, await_lines = _analyze_js_top_level_host_calls(js_src)
        if top_lines:
            errors.append(
                f"plugin.js: Host Ops called at top level on line(s) {top_lines} (triggers top_level_host_call_forbidden; wrap inside od.on/addFilter/addAction/addRoute/onCron/onJob)"
            )
        if await_lines:
            warnings.append(
                f"plugin.js: unnecessary 'await od.*' on synchronous Host Op at line(s) {await_lines}"
            )

    # templates/**/*.html checks
    tpl_dir = plugin_dir / "templates"
    if tpl_dir.is_dir():
        for tf in sorted(p for p in tpl_dir.rglob("*") if p.is_file()):
            rel = tf.relative_to(plugin_dir).as_posix()
            if not rel.endswith(".html"):
                errors.append(f"{rel}: only .html templates are allowed under templates/")
            elif tf.stat().st_size > MAX_TEXT_BYTES:
                errors.append(f"{rel}: template exceeds {MAX_TEXT_BYTES} byte (256 KiB) limit")

    # Plugin blocks/ checks (max 32, manifest.id & slug <= 32, trusted template checks, no helper partials)
    blocks_dir = plugin_dir / "blocks"
    if blocks_dir.is_dir():
        for entry in sorted(blocks_dir.iterdir()):
            if entry.is_file():
                errors.append(f"blocks/{entry.name}: stray file in blocks/")
        bdirs = sorted(p for p in blocks_dir.iterdir() if p.is_dir())
        if len(bdirs) > MAX_PLUGIN_BLOCKS:
            errors.append(f"blocks/: plugin declares {len(bdirs)} blocks, exceeding max {MAX_PLUGIN_BLOCKS}")
        if bdirs and plugin_id and not KEBAB_32_RE.fullmatch(plugin_id):
            errors.append(f"manifest.json: when blocks/ is non-empty, plugin id '{plugin_id}' must be <= 32 lowercase kebab-case chars")
        for bdir in bdirs:
            if not KEBAB_32_RE.fullmatch(bdir.name):
                errors.append(f"blocks/{bdir.name}: block slug must be <= 32 lowercase kebab-case chars")
            for bf in sorted(bdir.rglob("*")):
                rel_bf = bf.relative_to(plugin_dir).as_posix()
                if bf.is_dir() or bf.name not in {"block.json", "render.html"}:
                    errors.append(f"{rel_bf}: plugin blocks allow only block.json and render.html (no helper partials or subdirs)")
                elif bf.stat().st_size > MAX_TEXT_BYTES:
                    errors.append(f"{rel_bf}: exceeds {MAX_TEXT_BYTES} byte (256 KiB) limit")
            bjson = bdir / "block.json"
            rel_bj = bjson.relative_to(plugin_dir).as_posix()
            if not bjson.is_file():
                errors.append(f"blocks/{bdir.name}: missing block.json")
                continue
            try:
                bs = json.loads(bjson.read_text(encoding="utf-8"))
            except Exception as exc:
                errors.append(f"{rel_bj}: invalid JSON ({exc})")
                continue
            if not isinstance(bs, dict):
                errors.append(f"{rel_bj}: block.json must be an object")
                continue
            unknown_b = sorted(set(bs.keys()) - BLOCK_SCHEMA_KEYS)
            if unknown_b:
                errors.append(f"{rel_bj}: unknown BlockSchema fields: {unknown_b}")
            if bs.get("schema_version") != 1 or bs.get("id") != f"{plugin_id}/{bdir.name}" or bs.get("category") not in BLOCK_CATEGORIES:
                errors.append(f"{rel_bj}: invalid schema_version/id/category")
            if bs.get("render") != "render.html" or not (bdir / "render.html").is_file():
                errors.append(f"{rel_bj}: missing render.html")
            else:
                rhtml = (bdir / "render.html").read_text(encoding="utf-8", errors="replace")
                for marker in (
                    "OD_CONTENT_",
                    "OD_RICHTEXT_",
                    "__OD_CHILDREN_NONCE_",
                    "OD_ICON_",
                    "OD_IMAGE_",
                    "OD_HOOK_",
                    "OD_PREVIEW_PART_",
                ):
                    if marker in rhtml:
                        errors.append(f"blocks/{bdir.name}/render.html: contains forbidden internal marker {marker!r}")
            ctxs = bs.get("allowed_contexts")
            is_loop = isinstance(ctxs, list) and "loop_item" in ctxs and "!loop_item" not in ctxs
            if is_loop and bs.get("supports_children") is True and bs.get("render") == "native":
                errors.append(f"{rel_bj}: loop_item-compatible native block cannot enable supports_children")
            raw_fields = bs.get("fields")
            if isinstance(raw_fields, list):
                _walk_plugin_block_fields(rel_bj, raw_fields, is_loop, errors)

    return {
        "ok": len(errors) == 0,
        "plugin_id": plugin_id,
        "plugin_dir": str(plugin_dir),
        "manifest_schema": manifest_schema,
        "errors": errors,
        "warnings": warnings,
        "cli_check": None,
    }


class _SelfTests(unittest.TestCase):
    def test_valid_schema4_plugin_passes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = {
                "id": "acme-commerce-helper",
                "version": "1.2.0",
                "api_version": 1,
                "manifest_schema": 4,
                "min_host_version": "0.1.1",
                "name": "Acme Commerce Helper",
                "description": "Valid v4 plugin.",
                "entrypoint": "plugin.js",
                "permissions": {
                    "sqlite": ["db_read", "db_write", "db_migrate"],
                    "http": ["https://*"],
                    "customer_read": True,
                    "media_write": True,
                    "taxonomy_write": True,
                    "jobs_enqueue": True,
                    "custom_hooks_emit": ["acme_shop/*"],
                    "mail_send": True,
                },
                "hooks": [{"event": "commerce/order_paid", "priority": 5}],
                "filters": [{"event": "filter:acme_shop/badge", "priority": 10}],
                "actions": [{"id": "sync_orders", "title": "Sync Orders", "required_role": "editor", "capabilities": ["db_write", "jobs", "custom_hooks"]}],
                "routes": [
                    {"id": "cart-view", "method": "GET", "path": "/cart", "mount": "root", "access": "public", "capabilities": ["customer_read"]},
                    {"id": "upload-receipt", "method": "POST", "path": "/receipt", "access": "public", "accepts_multipart": True, "capabilities": ["media_write"]},
                    {"id": "admin-panel", "method": "GET", "path": "/panel", "access": "session", "mount": "scoped", "capabilities": ["db_read"]},
                ],
                "admin_extensions": {
                    "schema_version": 1,
                    "admin_pages": [{"local_key": "shop_orders", "title": "Orders", "render_mode": "iframe", "route_id": "admin-panel", "required_role": "editor"}],
                },
                "editor_panels": [
                    {
                        "local_key": "product_meta",
                        "title": "Product Data",
                        "mode": "metabox",
                        "applies_to": ["product"],
                        "save_action_id": "sync_orders",
                        "min_edit_role": "editor",
                        "fields": [{"key": "sku", "label": "SKU", "type": "text"}],
                    }
                ],
                "public_assets": ["assets/widget.css"],
                "cron": [{"id": "prune", "schedule": "@hourly"}],
            }
            (root / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
            (root / "plugin.js").write_text(
                'od.on("commerce/order_paid", (env) => od.kv.set("last", env.payload.id));\n'
                'od.addFilter("filter:acme_shop/badge", (value, ctx, env) => value || "NEW");\n'
                'od.addRoute("cart-view", (env) => { return { template: "cart.html", data: {} }; });\n'
                'od.onJob("mail_invoice", (payload, env) => od.log.info("ok"));\n',
                encoding="utf-8",
            )
            (root / "assets").mkdir()
            (root / "assets" / "widget.css").write_text(".acme{color:red}", encoding="utf-8")
            (root / "templates").mkdir()
            (root / "templates" / "cart.html").write_text("<div>Cart</div>", encoding="utf-8")
            bdir = root / "blocks" / "promo-badge"
            bdir.mkdir(parents=True)
            (bdir / "block.json").write_text(
                json.dumps({"schema_version": 1, "id": "acme-commerce-helper/promo-badge", "title": "Badge", "category": "plugin", "render": "render.html"}),
                encoding="utf-8",
            )
            (bdir / "render.html").write_text("<span>{{ badge }}</span>", encoding="utf-8")

            res = check_plugin_dir(root)
            self.assertTrue(res["ok"], res)
            self.assertEqual(res["warnings"], [])

    def test_catches_common_plugin_authoring_errors(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = {
                "id": "too_long_or_underscore_plugin_id_over_32",
                "version": "bad",
                "api_version": 1,
                "manifest_schema": 2,
                "name": "Broken",
                "entrypoint": "plugin.js",
                "permissions": {
                    "media_write": True,
                    "content_restore": ["post"],
                    "bogus_perm": True,
                },
                "routes": [
                    {"id": "adm", "method": "GET", "path": "/api/hack", "mount": "root", "access": "admin", "accepts_multipart": True, "capabilities": ["content_purge"]},
                ],
                "admin_extensions": {
                    "schema_version": 1,
                    "admin_pages": [{"local_key": "p1", "title": "P1", "render_mode": "iframe", "route_id": "adm", "required_role": "editor"}],
                },
                "public_assets": ["assets/bad.svg"],
            }
            (root / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
            (root / "plugin.js").write_text(
                'export const x = 1;\nconst v = od.kv.get("bad");\n',
                encoding="utf-8",
            )
            (root / "assets").mkdir()
            (root / "assets" / "bad.svg").write_text("<svg/>", encoding="utf-8")
            bdir = root / "blocks" / "card"
            bdir.mkdir(parents=True)
            (bdir / "_helper.html").write_text("<div/>", encoding="utf-8")

            res = check_plugin_dir(root)
            self.assertFalse(res["ok"])
            joined = "\n".join(res["errors"])  # type: ignore[arg-type]
            self.assertIn("without '_'", joined)
            self.assertIn("unknown fields: ['bogus_perm']", joined)
            self.assertIn("require manifest_schema >= 3", joined)
            self.assertIn("require manifest_schema == 4", joined)
            self.assertIn("require min_host_version >= 0.1.1", joined)
            self.assertIn("reserved system prefix", joined)
            self.assertIn("accepts_multipart requires POST|PUT|PATCH", joined)
            self.assertIn("28 route capability allowlist", joined)
            self.assertIn("required_role='editor' cannot reference an access='admin' route", joined)
            self.assertIn("public_assets", joined)
            self.assertIn("forbids ES module", joined)
            self.assertIn("top_level_host_call_forbidden", joined)
            self.assertIn("no helper partials", joined)

    def test_validates_commerce_gateway_permissions_and_v020_gate(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "manifest.json").write_text(
                json.dumps(
                    {
                        "id": "demo-gateway",
                        "version": "1.0.0",
                        "api_version": 1,
                        "manifest_schema": 4,
                        "min_host_version": "0.1.9",
                        "name": "Bad Commerce Gate",
                        "entrypoint": "plugin.js",
                        "permissions": {"commerce_read": True},
                        "routes": [
                            {"id": "ipn", "method": "POST", "path": "/ipn", "access": "webhook", "capabilities": ["commerce_write"]}
                        ],
                    }
                ),
                encoding="utf-8",
            )
            (root / "plugin.js").write_text('od.addRoute("ipn", () => ({ status: 200 }));\n', encoding="utf-8")
            bad = check_plugin_dir(root)
            self.assertFalse(bad["ok"])
            joined = "\n".join(bad["errors"])  # type: ignore[arg-type]
            self.assertIn("permissions.commerce_write", joined)
            self.assertIn("min_host_version >= 0.2.0", joined)
        repo_vietqr = Path(__file__).resolve().parents[4] / "cms" / "examples" / "plugins" / "vietqr-webhook-plugin"
        if repo_vietqr.is_dir():
            ok_v = check_plugin_dir(repo_vietqr)
            self.assertTrue(ok_v["ok"], ok_v)

    def test_rejects_over_32_char_plugin_id_when_shipping_blocks(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "manifest.json").write_text(
                json.dumps(
                    {
                        "id": "valid-kebab-plugin-id-exceeding-32-chars",
                        "version": "1.0.0",
                        "api_version": 1,
                        "manifest_schema": 3,
                        "min_host_version": "0.1.0",
                        "name": "Long ID Plugin",
                        "entrypoint": "plugin.js",
                    }
                ),
                encoding="utf-8",
            )
            (root / "plugin.js").write_text('od.log; od.on("page/after_save", () => {});\n', encoding="utf-8")
            bdir = root / "blocks" / "card"
            bdir.mkdir(parents=True)
            (bdir / "block.json").write_text(
                json.dumps({"schema_version": 1, "id": "valid-kebab-plugin-id-exceeding-32-chars/card", "title": "Card", "category": "plugin", "render": "render.html"}),
                encoding="utf-8",
            )
            (bdir / "render.html").write_text("<div/>", encoding="utf-8")

            res = check_plugin_dir(root)
            self.assertFalse(res["ok"])
            joined = "\n".join(res["errors"])  # type: ignore[arg-type]
            self.assertIn("must be <= 32 lowercase kebab-case chars", joined)
            self.assertIn("top_level_host_call_forbidden", joined)

    def test_zip_archive_wasm_workspace_and_windows_cp1252_utf8(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "src"
            root.mkdir()
            (root / "manifest.json").write_text(
                json.dumps(
                    {
                        "id": "vi-zip-plugin",
                        "version": "1.0.0",
                        "api_version": 1,
                        "manifest_schema": 3,
                        "min_host_version": "0.1.0",
                        "name": "Tiện ích Tiếng Việt — Demo",
                        "description": "Kiểm thử mã hóa UTF-8 trên Windows cp1252",
                        "entrypoint": "plugin.js",
                    }
                ),
                encoding="utf-8",
            )
            (root / "plugin.js").write_text('od.on("page/after_save", () => {});\n', encoding="utf-8")

            ok_zip = Path(tmp) / "vi-zip-plugin.zip"
            with zipfile.ZipFile(ok_zip, "w", compression=zipfile.ZIP_DEFLATED) as zf:
                for p in sorted(root.rglob("*")):
                    if p.is_file():
                        zf.write(p, p.relative_to(root).as_posix())
            zip_res = check_plugin_dir(ok_zip)
            self.assertTrue(zip_res["ok"], zip_res)
            self.assertEqual(zip_res["plugin_dir"], str(ok_zip))

            env = {**os.environ, "PYTHONUTF8": "0", "PYTHONIOENCODING": "cp1252"}
            proc = subprocess.run(
                [sys.executable, str(Path(__file__).resolve()), str(ok_zip)],
                env=env,
                capture_output=True,
                check=False,
            )
            self.assertEqual(proc.returncode, 0, proc.stderr.decode("utf-8", errors="replace"))
            self.assertIn("vi-zip-plugin", proc.stdout.decode("utf-8", errors="replace"))

            # Repo sample-plugin.zip (when running inside the OpenDash repo)
            repo_sample_zip = Path(__file__).resolve().parents[4] / "cms" / "examples" / "plugins" / "sample-plugin" / "sample-plugin.zip"
            if repo_sample_zip.is_file():
                sample_res = check_plugin_dir(repo_sample_zip)
                self.assertTrue(sample_res["ok"], sample_res)
                self.assertEqual(sample_res["errors"], [])

            # Unpackaged WASM workspace stays concise without flooding node_modules/target entries
            ws = Path(tmp) / "wasm-ws"
            ws.mkdir()
            (ws / "manifest.json").write_text(
                json.dumps({"id": "wasm-demo", "version": "1.0.0", "api_version": 1, "name": "Wasm", "entrypoint": "plugin.wasm"}),
                encoding="utf-8",
            )
            (ws / "Cargo.toml").write_text('[package]\nname="wasm-demo"\n', encoding="utf-8")
            (ws / "target").mkdir()
            (ws / "target" / ".rustc_info.json").write_text("{}", encoding="utf-8")
            (ws / "node_modules" / ".bin").mkdir(parents=True)
            (ws / "node_modules" / ".bin" / "asc").write_text("bin", encoding="utf-8")
            ws_res = check_plugin_dir(ws)
            self.assertFalse(ws_res["ok"])
            ws_joined = "\n".join(ws_res["errors"])  # type: ignore[arg-type]
            self.assertIn("Unpackaged source/build workspace items present", ws_joined)
            self.assertNotIn(".rustc_info.json", ws_joined)
            self.assertNotIn("node_modules/.bin", ws_joined)

    def test_schema4_assets_enforce_strict_extensions_magic_and_polyglot(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = {
                "id": "asset-sec-demo",
                "version": "1.0.0",
                "api_version": 1,
                "manifest_schema": 4,
                "min_host_version": "0.1.0",
                "name": "Asset Security Demo",
                "entrypoint": "plugin.js",
                "public_assets": ["assets/badge.png"],
            }
            (root / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
            (root / "plugin.js").write_text('od.on("page/after_save", () => {});\n', encoding="utf-8")
            (root / "assets").mkdir()
            (root / "assets" / "badge.png").write_bytes(b"\x89PNG\r\n\x1a\n" + b"\x00" * 16)
            ok_res = check_plugin_dir(root)
            self.assertTrue(ok_res["ok"], ok_res)

            # Undeclared .html and polyglot fake PNG must be rejected
            (root / "assets" / "sneaky.html").write_text("<html><script>alert(1)</script></html>", encoding="utf-8")
            (root / "assets" / "fake.png").write_bytes(b"<!doctype html><script>x</script>")
            bad_res = check_plugin_dir(root)
            self.assertFalse(bad_res["ok"])
            joined = "\n".join(bad_res["errors"])  # type: ignore[arg-type]
            self.assertIn("assets/sneaky.html: disallowed plugin asset path or extension", joined)
            self.assertIn("polyglot rejected", joined)

            # Declared file with wrong magic bytes must also be rejected
            (root / "assets" / "fake.png").unlink()
            (root / "assets" / "sneaky.html").unlink()
            (root / "assets" / "badge.png").write_bytes(b"NOT_A_PNG_HEADER")
            bad_magic = check_plugin_dir(root)
            self.assertFalse(bad_magic["ok"])
            self.assertIn("magic bytes do not match .png", "\n".join(bad_magic["errors"]))  # type: ignore[arg-type]

    def test_plugin_block_field_sets_and_loop_rules(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = {
                "id": "plugin-blocks-demo",
                "version": "1.0.0",
                "api_version": 1,
                "manifest_schema": 3,
                "min_host_version": "0.1.0",
                "name": "Plugin Blocks Demo",
                "entrypoint": "plugin.js",
            }
            (root / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
            (root / "plugin.js").write_text('od.on("page/after_save", () => {});\n', encoding="utf-8")

            ok_blk = root / "blocks" / "cta-tile"
            ok_blk.mkdir(parents=True)
            (ok_blk / "block.json").write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "id": "plugin-blocks-demo/cta-tile",
                        "title": "CTA Tile",
                        "category": "plugin",
                        "render": "render.html",
                        "allowed_contexts": ["loop_item"],
                        "fields": [{"use_field_set": "core/cta_button", "flatten": True}],
                    }
                ),
                encoding="utf-8",
            )
            (ok_blk / "render.html").write_text("<div/>", encoding="utf-8")
            ok_res = check_plugin_dir(root)
            self.assertTrue(ok_res["ok"], ok_res)

            bad_blk = root / "blocks" / "bad-tile"
            bad_blk.mkdir(parents=True)
            (bad_blk / "block.json").write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "id": "plugin-blocks-demo/bad-tile",
                        "title": "Bad Tile",
                        "category": "plugin",
                        "render": "render.html",
                        "allowed_contexts": ["loop_item"],
                        "fields": [
                            {"use_field_set": "plugin-blocks-demo/custom_set", "flatten": True},
                            {"use_field_set": "core/box_spacing", "key": "spacing"},
                            {"use_field_set": "core/product_query", "flatten": True},
                        ],
                    }
                ),
                encoding="utf-8",
            )
            (bad_blk / "render.html").write_text("<div/>", encoding="utf-8")
            bad_res = check_plugin_dir(root)
            self.assertFalse(bad_res["ok"])
            joined = "\n".join(bad_res["errors"])  # type: ignore[arg-type]
            self.assertIn("may only reference 'core/*' field sets", joined)
            self.assertIn("require flatten=true", joined)
            self.assertIn("loop_item-compatible block cannot use field set 'core/product_query'", joined)


def main(argv: list[str] | None = None) -> int:
    for _stream in (sys.stdout, sys.stderr):
        if hasattr(_stream, "reconfigure"):
            _stream.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="Validate an OpenDash Plugin V1-V4 folder or .zip archive.")
    parser.add_argument("plugin_dir", nargs="?", help="Path to plugin directory or .zip archive.")
    parser.add_argument("--opendash-bin", help="Optional path to `opendash` binary to run `check plugin`.")
    parser.add_argument("--json", action="store_true", help="Print JSON output.")
    parser.add_argument("--self-test", action="store_true", help="Run built-in unit tests.")
    args = parser.parse_args(argv)

    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(_SelfTests)
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if result.wasSuccessful() else 1

    if not args.plugin_dir:
        parser.error("<plugin_dir> or --self-test is required.")

    obin = Path(args.opendash_bin) if args.opendash_bin else None
    report = check_plugin_dir(Path(args.plugin_dir), obin)
    print(json.dumps(report, indent=2, ensure_ascii=False))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
