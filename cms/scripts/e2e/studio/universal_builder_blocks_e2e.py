#!/usr/bin/env python3
"""Isolated Chrome Playwright & MCP E2E suite for Universal Builder Blocks & AI UX."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import base64
import io
import json
import os
import pathlib
import platform
import subprocess
import tempfile
import traceback
import zipfile

from playwright.sync_api import sync_playwright
from e2e_helpers import admin_login, api_json, launch_server, make_png, stop_server

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
DEFAULT_BIN = REPO_ROOT / "cms/target/debug/opendash"
EXPECTED_404_SUFFIX = "/nonexistent-404-e2e"


def build_e2e_theme_zip(*, inject_bad_pattern: bool = False) -> bytes:
    manifest: dict = {
        "manifest_version": 1,
        "theme_id": "e2e-universal-theme",
        "name": "E2E Universal Theme",
        "version": "1.0.0",
        "core_tailwind": True,
        "tailwind": "runtime",
        "design_tokens": {
            "colors": {
                "primary": "#38bdf8",
                "primary_text": "#0f172a",
                "surface": "#111827",
                "surface_alt": "#1f2937",
                "text": "#f9fafb",
                "muted": "#cbd5e1",
                "border": "#334155",
                "contrast": "#f8fafc",
                "contrast_text": "#0f172a",
            },
            "radii": {"card": "1rem", "button": "0.75rem"},
        },
        "options": [
            {"key": "cta_book", "label": "Booking URL", "type": "url", "default": "/contact", "public": True},
            {"key": "secret_url", "label": "Secret URL", "type": "url", "default": "https://secret.internal.example/admin", "public": False},
        ],
        "menus": {"slots": [{"key": "primary", "label": "Primary Navigation"}]},
        "part_formats": {"header": "blocks", "footer": "blocks"},
        "parts": {"header": "template-part/header.html", "footer": "template-part/footer.html"},
        "templates": [
            {"kind": "index", "file": "index.html"},
            {"kind": "page", "file": "page.html"},
            {"kind": "archive", "file": "archive.html"},
            {"kind": "not_found", "file": "404.html"},
        ],
        "page_layouts": [
            {"key": "default", "label": "Default", "file": "page-layouts/default.html"},
            {"key": "landing", "label": "Landing", "file": "page-layouts/landing.html"},
        ],
    }

    def shell(inner: str) -> str:
        return (
            '<!doctype html><html><head><meta charset="utf-8">'
            '<meta name="viewport" content="width=device-width,initial-scale=1">'
            "{{ od_head() }}</head>"
            "<body>{{ od_part('header') }}"
            f'<main><!-- od:layout {{"key":"main"}} -->{inner}<!-- /od:layout --></main>'
            "{{ od_part('footer') }}{{ od_footer() }}</body></html>"
        )

    header_html = (
        '<!-- od:core/section {"id":"hdr-sec","props":{"tag":"header","sticky":true,"surface":"contrast","padding":{"top":12,"bottom":12}}} -->'
        '<!-- od:core/row {"id":"hdr-row"} --><!-- od:core/column {"id":"hdr-col","props":{"span":12}} -->'
        '<!-- od:core/stack {"id":"hdr-bar","props":{"direction":{"desktop":"row"},"justify":"between","align":"center","gap":{"desktop":16}}} -->'
        '<!-- od:core/site-brand {"id":"hdr-brand","props":{"use_inverse_logo":false,"badge_text":"v2.0"}} /-->'
        '<!-- od:core/menu {"id":"hdr-menu","props":{"slot_key":"primary","mobile_trigger":"icon_only","item_style":"pills"}} /-->'
        '<!-- od:core/button {"id":"hdr-btn","props":{"link_source":"option","option_key":"cta_book","option_label":"Book Demo","variant":"primary","size":"sm"}} /-->'
        '<!-- /od:core/stack --><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    )
    footer_html = (
        '<!-- od:core/section {"id":"ftr-sec","props":{"tag":"footer","surface":"alt","padding":{"top":16,"bottom":16}}} -->'
        '<!-- od:core/row {"id":"ftr-row"} --><!-- od:core/column {"id":"ftr-col","props":{"span":12}} -->'
        '<!-- od:core/text {"id":"ftr-txt","props":{"content":"<p>Footer Token Ready</p>","tone":"muted"}} /-->'
        '<!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    )
    entry_inner = (
        '<!-- od:core/section {"id":"tpl-s","props":{"content_width":"full"}} -->'
        '<!-- od:core/row {"id":"tpl-r"} --><!-- od:core/column {"id":"tpl-c","props":{"span":12}} -->'
        '<!-- od:core/entry-content {"id":"tpl-ec","props":{"prose_style":"none"}} /-->'
        '<!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    )
    archive_inner = (
        '<!-- od:core/section {"id":"arc-s","props":{"surface":"default","spacing_y":"md"}} -->'
        '<!-- od:core/row {"id":"arc-r"} --><!-- od:core/column {"id":"arc-c","props":{"span":12}} -->'
        '<!-- od:core/archive-title {"id":"arc-t","props":{"tag":"h1"}} /-->'
        '<!-- od:core/archive-loop {"id":"arc-loop","props":{"columns":{"desktop":3,"tablet":2,"mobile":1}}} -->'
        '<!-- od:core/loop-item {"id":"arc-li","props":{"surface":"bordered"}} -->'
        '<!-- od:core/entry-title {"id":"arc-et","props":{"tag":"h2"}} /-->'
        '<!-- /od:core/loop-item --><!-- /od:core/archive-loop -->'
        '<!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    )
    not_found_inner = (
        '<!-- od:core/section {"id":"nf-s","props":{"surface":"default","spacing_y":"lg"}} -->'
        '<!-- od:core/row {"id":"nf-r"} --><!-- od:core/column {"id":"nf-c","props":{"span":12}} -->'
        '<!-- od:core/heading {"id":"nf-h","props":{"level":"h1","text":"Page Not Found"}} /-->'
        '<!-- od:core/card {"id":"nf-card","props":{"tone":"default"}} -->'
        '<!-- od:core/text {"id":"nf-txt","props":{"content":"<p>Try heading back home.</p>"}} /-->'
        '<!-- /od:core/card --><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    )

    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as zf:
        if inject_bad_pattern:
            manifest["patterns"] = [{"key": "bad_list_pat", "title": "Bad Pattern", "file": "patterns/bad_list_pat.json"}]
            bad_pat = {
                "schema_version": 1,
                "title": "Bad List Pattern",
                "category": "content",
                "blocks": [{"id": "bad-l", "block_id": "core/list", "props": {"type_key": "post"}, "children": []}],
            }
            zf.writestr("patterns/bad_list_pat.json", json.dumps(bad_pat))
        zf.writestr("theme.json", json.dumps(manifest))
        zf.writestr("template-part/header.html", header_html)
        zf.writestr("template-part/footer.html", footer_html)
        zf.writestr("index.html", shell(archive_inner))
        zf.writestr("page.html", shell(entry_inner))
        zf.writestr("archive.html", shell(archive_inner))
        zf.writestr("404.html", shell(not_found_inner))
        zf.writestr("page-layouts/default.html", shell(entry_inner))
        zf.writestr("page-layouts/landing.html", shell(entry_inner))
    return buf.getvalue()


def mcp_http(ctx, base: str, token: str, method: str, params: dict) -> dict:
    resp = ctx.request.post(
        f"{base}/mcp",
        headers={"Authorization": f"Bearer {token}", "Content-Type": "application/json"},
        data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}),
        timeout=20000,
    )
    assert resp.status == 200, (method, resp.status, resp.text()[:300])
    body = resp.json()
    assert "result" in body, body
    return body["result"]


def mcp_http_tool(ctx, base: str, token: str, name: str, args: dict) -> tuple[bool, dict | str]:
    res = mcp_http(ctx, base, token, "tools/call", {"name": name, "arguments": args})
    is_err = bool(res.get("isError"))
    text = res["content"][0]["text"]
    try:
        return is_err, json.loads(text)
    except ValueError:
        return is_err, text


def mint_cli_token(binary: pathlib.Path, site_root: pathlib.Path, name: str) -> str:
    env = {
        **os.environ,
        "OPENDASH_SITE_ROOT": str(site_root),
        "OPENDASH_DB_PATH": str(site_root / "database/opendash.sqlite"),
    }
    res = subprocess.run(
        [str(binary), "token", "create", "--name", name, "--preset", "full_stack_developer", "--json"],
        env=env, capture_output=True, text=True, check=True,
    )
    return json.loads(res.stdout)["token"]


def verify_stdio_mcp(binary: pathlib.Path, base: str, token: str) -> None:
    env = {**os.environ, "OPENDASH_URL": base, "OPENDASH_TOKEN": token}
    reqs = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}},
        {"jsonrpc": "2.0", "id": 2, "method": "resources/read", "params": {"uri": "opendash://blocks/digest"}},
        {"jsonrpc": "2.0", "id": 3, "method": "resources/read", "params": {"uri": "opendash://schemas/builder"}},
        {"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "schema_get", "arguments": {"kind": "builder"}}},
        {"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "list_blocks", "arguments": {"category": "marketing"}}},
        {"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {"name": "get_block_schema", "arguments": {"block_ids": ["core/badge", "core/list"]}}},
    ]
    payload = "\n".join(json.dumps(r) for r in reqs) + "\n"
    proc = subprocess.run([str(binary), "mcp"], input=payload, env=env, capture_output=True, text=True, check=True)
    by_id = {json.loads(line)["id"]: json.loads(line) for line in proc.stdout.strip().splitlines() if line.strip()}
    digest_txt = by_id[2]["result"]["contents"][0]["text"]
    assert json.loads(digest_txt)["count"] >= 54, digest_txt[:200]
    bschema = json.loads(by_id[3]["result"]["contents"][0]["text"])
    assert bschema["required"] == ["schema_version", "blocks"], bschema
    t_bschema = json.loads(by_id[4]["result"]["content"][0]["text"])
    assert t_bschema["required"] == ["schema_version", "blocks"], t_bschema
    mkt = json.loads(by_id[5]["result"]["content"][0]["text"])
    mkt_ids = {i["id"] for i in mkt["items"]}
    assert {"core/stats", "core/testimonial", "core/logo-strip", "core/feature-list"}.issubset(mkt_ids), mkt_ids
    assert "core/badge" in {i["id"] for i in json.loads(digest_txt)["items"]}, digest_txt[:200]
    schemas = json.loads(by_id[6]["result"]["content"][0]["text"])
    assert {i["block_id"] for i in schemas["items"]} == {"core/badge", "core/list"}, schemas


def run_suite(binary: pathlib.Path, checks: list[str]) -> dict:
    with tempfile.TemporaryDirectory(prefix="universal-builder-e2e-") as tmpdir:
        site_root = pathlib.Path(tmpdir).resolve() / "site"
        site_root.mkdir(mode=0o700)
        server, base = launch_server(binary, site_root)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel="chrome", headless=True)
                try:
                    ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                    page = ctx.new_page()
                    page_errors: list[str] = []
                    bad_responses: list[tuple[int, str]] = []
                    page.on("pageerror", lambda err: page_errors.append(str(err)))
                    page.on(
                        "response",
                        lambda r: bad_responses.append((r.status, r.url))
                        if r.status >= 400 and not r.url.endswith("/favicon.ico") and not r.url.endswith(EXPECTED_404_SUFFIX)
                        else None,
                    )
                    page.add_init_script(
                        "document.addEventListener('securitypolicyviolation', e => {"
                        " window.__odCspV = (window.__odCspV || []);"
                        " window.__odCspV.push(e.violatedDirective + ':' + e.blockedURI); });"
                    )

                    admin_pw = "Universal-Builder-Pass-123!"
                    api_json(ctx, "POST", base, "/auth/setup", {"username": "ub_admin", "password": admin_pw}, expected=201)
                    csrf = admin_login(ctx, base, "ub_admin", admin_pw)
                    token = mint_cli_token(binary, site_root, "e2e-mcp")

                    # Negative test: pattern containing core/list rejected by theme ZIP validation
                    bad_theme = ctx.request.post(
                        f"{base}/api/admin/themes",
                        headers={"X-CSRF-Token": csrf, "Origin": base, "Content-Type": "application/zip"},
                        data=build_e2e_theme_zip(inject_bad_pattern=True),
                    )
                    assert 400 <= bad_theme.status < 500, (bad_theme.status, bad_theme.text()[:200])
                    checks.append("negative_pattern_disallows_core_list")

                    # Install & activate valid Universal Dark/Warm theme
                    ok_theme = ctx.request.post(
                        f"{base}/api/admin/themes",
                        headers={"X-CSRF-Token": csrf, "Origin": base, "Content-Type": "application/zip"},
                        data=build_e2e_theme_zip(),
                    )
                    assert ok_theme.status == 201, (ok_theme.status, ok_theme.text()[:200])
                    themes_summary = api_json(ctx, "GET", base, "/api/admin/themes")
                    sel_ver = themes_summary["active"]["selection_version"]
                    api_json(
                        ctx, "PUT", base, "/api/admin/themes/active",
                        {"theme_id": "e2e-universal-theme"}, csrf, {"If-Match": f'"theme-selection-{sel_ver}"'},
                    )

                    # Upload real PNG media via MCP for logo_inverse, avatar, logo-strip
                    png_b64 = base64.b64encode(make_png(seed=7, width=32, height=16)).decode("ascii")
                    err, uploaded = mcp_http_tool(ctx, base, token, "upload_media", {
                        "filename": "brand.png", "content_type": "image/png", "data_base64": png_b64,
                    })
                    assert not err, uploaded
                    media_id = uploaded["id"]

                    # Create primary menu, populate items, assign slot + header override with logo_inverse
                    err, menu_res = mcp_http_tool(ctx, base, token, "manage_menu", {
                        "action": "create", "menu_key": "main-nav", "title": "Main Nav",
                    })
                    assert not err, menu_res
                    menu_id = menu_res["menu"]["id"]
                    err, menu_upd = mcp_http_tool(ctx, base, token, "manage_menu", {
                        "action": "update", "id": menu_id, "version": menu_res["menu"]["version"], "title": "Main Nav",
                        "items": [
                            {"position": 0, "label": "Features", "target_kind": "external", "external_url": "https://example.com/features"},
                            {"position": 1, "label": "Pricing", "target_kind": "external", "external_url": "https://example.com/product"},
                        ],
                    })
                    assert not err, menu_upd
                    err, assign_res = mcp_http_tool(ctx, base, token, "manage_menu", {
                        "action": "assign_slots", "theme_id": "e2e-universal-theme",
                        "assignments": {"primary": menu_id},
                    })
                    assert not err, assign_res

                    err, hdr_tpl = mcp_http_tool(ctx, base, token, "get_template_document", {"target": {"kind": "part", "part_key": "header"}})
                    assert not err, hdr_tpl
                    hdr_doc = hdr_tpl["document"]
                    hdr_doc["blocks"][0]["children"][0]["children"][0]["children"][0]["children"][0]["props"].update({
                        "logo_inverse": media_id, "use_inverse_logo": True, "badge_text": "v2.0",
                    })
                    err, hdr_saved = mcp_http_tool(ctx, base, token, "update_template_override", {
                        "target": {"kind": "part", "part_key": "header"},
                        "document": hdr_doc,
                        "source_token": hdr_tpl["source_token"],
                    })
                    assert not err, hdr_saved

                    # Configure multilingual locales (vi seeded default, en active, fr enabled then disabled after fr post)
                    loc_resp = ctx.request.get(f"{base}/api/admin/locales")
                    assert loc_resp.status == 200
                    loc_ver = loc_resp.headers["etag"].strip('"').lstrip("v")
                    ml_resp = api_json(ctx, "PUT", base, "/api/admin/locales/multilingual", {"enabled": True}, csrf, {"If-Match": f'"v{loc_ver}"'})
                    loc_ver = ml_resp["version"]
                    existing_codes = {it["code"] for it in ml_resp["items"]}
                    if "en" not in existing_codes:
                        r = api_json(ctx, "POST", base, "/api/admin/locales", {"code": "en", "label": "English"}, csrf, {"If-Match": f'"v{loc_ver}"'}, expected=201)
                        loc_ver = r["version"]
                    if "fr" not in existing_codes:
                        fr_r = api_json(ctx, "POST", base, "/api/admin/locales", {"code": "fr", "label": "Français"}, csrf, {"If-Match": f'"v{loc_ver}"'}, expected=201)
                        loc_ver = fr_r["version"]

                    # Apply CPT 'product', private CPT 'internal_doc', entries + translations for CUJ 3
                    bp = {
                        "blueprint_version": 1,
                        "content_types": [
                            {"key": "product", "label": "Products", "singular_label": "Product", "public": True, "has_archive": True},
                            {"key": "internal_doc", "label": "Internal", "singular_label": "Internal", "public": False, "has_archive": False},
                        ],
                        "field_groups": [{
                            "key": "product_specs", "title": "Product Specs",
                            "location_rules": [[{"param": "content_type", "op": "eq", "value": "product"}]],
                            "fields": [
                                {"key": "price", "label": "Price", "type": "number"},
                                {"key": "cost_secret", "label": "Cost Secret", "type": "text", "acl": {"min_view_role": "admin", "min_edit_role": "admin", "public_exposure": "private"}},
                            ],
                        }],
                        "entries": [
                            {"content_type": "post", "slug": "vi-post", "title": "VI Post", "status": "published", "fields": {"body": "<p>VI Body</p>"}},
                            {"content_type": "product", "slug": "prod-vi", "title": "VI Product", "status": "published", "fields": {"price": 99, "cost_secret": "DO_NOT_LEAK"}},
                            {"content_type": "post", "slug": "draft-post", "title": "DRAFT_LEAK_POST", "status": "draft", "fields": {}},
                            {"content_type": "post", "slug": "trash-post", "title": "TRASH_LEAK_POST", "status": "published", "fields": {}},
                            {"content_type": "internal_doc", "slug": "priv-1", "title": "PRIVATE_CPT_LEAK", "status": "published", "fields": {}},
                        ],
                    }
                    err, bp_res = mcp_http_tool(ctx, base, token, "blueprint_apply", {"blueprint": bp, "mode": "upsert"})
                    assert not err, bp_res

                    def find_entry(ct: str, slug: str) -> dict:
                        res = api_json(ctx, "GET", base, f"/api/admin/content-types/{ct}/entries?limit=50")
                        items = res["items"] if isinstance(res, dict) else res
                        return next(i for i in items if i["slug"] == slug)

                    post_vi = find_entry("post", "vi-post")
                    prod_vi = find_entry("product", "prod-vi")
                    draft_e = find_entry("post", "draft-post")
                    trash_e = find_entry("post", "trash-post")
                    priv_e = find_entry("internal_doc", "priv-1")

                    fr_post = api_json(ctx, "POST", base, "/api/admin/content-types/post/entries", {"title": "FR_DISABLED_LEAK", "slug": "fr-dis", "locale": "fr", "values": {}}, csrf, expected=201)
                    api_json(ctx, "POST", base, f"/api/admin/content-types/post/entries/{fr_post['id']}/publication", {"status": "published"}, csrf, {"If-Match": f'"v{fr_post["version"]}"'})
                    # Now disable fr locale so fr_post must be filtered by enabled-locale fences
                    loc_now = ctx.request.get(f"{base}/api/admin/locales")
                    loc_ver = loc_now.headers["etag"].strip('"').lstrip("v")
                    api_json(ctx, "PUT", base, "/api/admin/locales/fr", {"label": "Français", "direction": "ltr", "enabled": False, "position": 99}, csrf, {"If-Match": f'"v{loc_ver}"'})

                    prod_en = api_json(
                        ctx, "POST", base, f"/api/admin/content-types/product/entries/{prod_vi['id']}/translations",
                        {"target_locale": "en", "title": "EN Product", "slug": "prod-en"}, csrf, {"If-Match": f'"v{prod_vi["version"]}"'}, expected=201,
                    )
                    prod_en_up = api_json(ctx, "PUT", base, f"/api/admin/content-types/product/entries/{prod_en['id']}", {"title": "EN Product", "slug": "prod-en", "values": {"price": 99, "cost_secret": "DO_NOT_LEAK"}}, csrf, {"If-Match": f'"v{prod_en["version"]}"'})
                    api_json(ctx, "POST", base, f"/api/admin/content-types/product/entries/{prod_en['id']}/publication", {"status": "published"}, csrf, {"If-Match": f'"v{prod_en_up["version"]}"'})

                    # Create VI Landing Page combining CUJ 1, CUJ 2, CUJ 3 + CUJ 3 EN page
                    landing_blocks = {
                        "schema_version": 1,
                        "blocks": [
                            {
                                "id": "hero-sec",
                                "block_id": "core/section",
                                "props": {"surface": "alt", "spacing_y": "lg", "border": "both", "content_width": "narrow"},
                                "children": [{
                                    "id": "hero-stack",
                                    "block_id": "core/stack",
                                    "props": {"surface": "subtle", "radius": "theme", "max_width": "lg", "center_box": True, "gap": {"desktop": 16}},
                                    "children": [
                                        {"id": "hero-badge", "block_id": "core/badge", "props": {"text": "New Release", "variant": "eyebrow", "tone": "primary", "size": "sm"}},
                                        {"id": "hero-h1", "block_id": "core/heading", "props": {"level": "h1", "text": "Universal SaaS Platform", "size": {"desktop": "display"}, "weight": "semibold", "max_width": "wide"}},
                                        {"id": "hero-lead", "block_id": "core/text", "props": {"content": "<p>Adaptive dark surfaces powered by design tokens.</p>", "tone": "lead"}},
                                        {"id": "hero-div", "block_id": "core/divider", "props": {}},
                                        {"id": "hero-card", "block_id": "core/card", "props": {"tone": "contrast", "featured": True, "hover_effect": "lift", "radius": "theme"}, "children": [{"id": "hc-h", "block_id": "core/heading", "props": {"level": "h3", "text": "Token Card"}}]},
                                        {"id": "hero-banner", "block_id": "core/banner", "props": {"tone": "surface_alt", "text_scheme": "auto", "content_layout": "split", "min_height": {"desktop": 280}}, "children": [{"id": "hb-h", "block_id": "core/heading", "props": {"level": "h2", "text": "Split Banner Heading"}}]},
                                    ],
                                }],
                            },
                            {
                                "id": "mkt-sec",
                                "block_id": "core/section",
                                "props": {"surface": "default", "spacing_y": "md"},
                                "children": [
                                    {"id": "mkt-stats", "block_id": "core/stats", "props": {"items": [{"value": "99.9%", "label": "Uptime", "caption": "SLA"}, {"value": "54", "label": "Core Blocks"}], "variant": "divided", "columns": {"desktop": 2}}},
                                    {"id": "mkt-feats", "block_id": "core/feature-list", "props": {"columns": {"desktop": 2}, "variant": "cards", "items": [{"title": "Zero N+1", "description": "Batched queries", "icon": "check-circle"}, {"title": "Token First", "description": "Theme adaptive", "icon": "sparkles"}]}},
                                    {"id": "mkt-logos", "block_id": "core/logo-strip", "props": {"eyebrow": "Trusted By", "grayscale": True, "items": [{"name": "Acme Corp", "image": media_id, "url": "https://acme.example.com"}]}},
                                    {"id": "mkt-testi", "block_id": "core/testimonial", "props": {"quote": "Fastest CMS workflow", "author_name": "Ada Lovelace", "author_role": "CTO", "company": "Analytical", "avatar": media_id, "rating": 5, "variant": "contrast"}},
                                ],
                            },
                            {
                                "id": "curated-sec",
                                "block_id": "core/section",
                                "props": {"surface": "default", "spacing_y": "md"},
                                "children": [{
                                    "id": "curated-list",
                                    "block_id": "core/list",
                                    "props": {
                                        "query_mode": "manual",
                                        "include_ids": [post_vi["id"], prod_vi["id"], prod_en["id"], draft_e["id"], trash_e["id"], priv_e["id"], fr_post["id"]],
                                        "columns": {"desktop": 3, "tablet": 2, "mobile": 1},
                                    },
                                    "children": [{
                                        "id": "curated-li",
                                        "block_id": "core/loop-item",
                                        "props": {"surface": "bordered", "card_link_to_entry": True},
                                        "children": [
                                            {"id": "cli-badge", "block_id": "core/badge", "props": {"text": "Curated", "variant": "subtle", "tone": "primary", "size": "sm"}},
                                            {"id": "cli-title", "block_id": "core/entry-title", "props": {"tag": "h3", "size": {"desktop": "lg"}}},
                                            {"id": "cli-price", "block_id": "core/entry-field", "props": {"field_key": "price"}},
                                        ],
                                    }],
                                }],
                            },
                        ],
                    }

                    home_vi = api_json(ctx, "POST", base, "/api/admin/content-types/page/entries", {"title": "Home", "slug": "home", "values": {}}, csrf, expected=201)
                    b_saved = api_json(ctx, "PUT", base, f"/api/admin/entries/page/{home_vi['id']}/builder", landing_blocks, csrf, {"If-Match": f'"v{home_vi["version"]}"'})
                    home_pub = api_json(ctx, "POST", base, f"/api/admin/content-types/page/entries/{home_vi['id']}/publication", {"status": "published"}, csrf, {"If-Match": f'"v{b_saved["version"]}"'})

                    # Negative checks: core/button rejects _design_tokens_override on save and never leaks private secret_url
                    bad_override = {"schema_version": 1, "blocks": [{"id": "bad-btn", "block_id": "core/button", "props": {"link_source": "option", "option_key": "_design_tokens_override", "option_label": "Evil"}, "children": []}]}
                    bad_pg1 = api_json(ctx, "POST", base, "/api/admin/content-types/page/entries", {"title": "Bad Override", "slug": "bad-override", "values": {}}, csrf, expected=201)
                    ov_res = ctx.request.fetch(
                        f"{base}/api/admin/entries/page/{bad_pg1['id']}/builder",
                        method="PUT",
                        headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/json", "If-Match": f'"v{bad_pg1["version"]}"'},
                        data=json.dumps(bad_override),
                    )
                    assert ov_res.status == 400, (ov_res.status, ov_res.text()[:200])

                    priv_btn = {"schema_version": 1, "blocks": [{"id": "priv-btn", "block_id": "core/button", "props": {"link_source": "option", "option_key": "secret_url", "option_label": "Secret"}, "children": []}]}
                    bad_pg2 = api_json(ctx, "POST", base, "/api/admin/content-types/page/entries", {"title": "Bad Private", "slug": "bad-secret-url", "values": {}}, csrf, expected=201)
                    priv_res = ctx.request.fetch(
                        f"{base}/api/admin/entries/page/{bad_pg2['id']}/builder",
                        method="PUT",
                        headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/json", "If-Match": f'"v{bad_pg2["version"]}"'},
                        data=json.dumps(priv_btn),
                    )
                    assert priv_res.status in (200, 400, 422), priv_res.status
                    if priv_res.status == 200:
                        priv_prev = api_json(ctx, "POST", base, f"/api/admin/entries/page/{bad_pg2['id']}/builder/preview", priv_btn, csrf)
                        assert "secret.internal.example" not in priv_prev.get("html", ""), priv_prev
                    checks.append("negative_button_private_or_override_option_rejected")

                    # Negative check: get_block_schema rejects > 20 IDs
                    is_err, too_many = mcp_http_tool(ctx, base, token, "get_block_schema", {"block_ids": [f"core/x{i}" for i in range(21)]})
                    assert is_err, too_many
                    checks.append("negative_get_block_schema_limit_20")

                    # Set Reading Settings homepage + create EN translation for homepage
                    rd = api_json(ctx, "GET", base, "/api/admin/settings/reading")
                    rd_ver = rd["version"]
                    api_json(ctx, "PUT", base, "/api/admin/settings/reading", {"homepage_page_id": home_vi["id"], "posts_page_id": None}, csrf, {"If-Match": f'"v{rd_ver}"'})

                    home_en = api_json(
                        ctx, "POST", base, f"/api/admin/content-types/page/entries/{home_vi['id']}/translations",
                        {"target_locale": "en", "title": "Home EN", "slug": "home-en"}, csrf, {"If-Match": f'"v{home_pub["version"]}"'}, expected=201,
                    )
                    home_en_b = api_json(ctx, "PUT", base, f"/api/admin/entries/page/{home_en['id']}/builder", landing_blocks, csrf, {"If-Match": f'"v{home_en["version"]}"'})
                    api_json(ctx, "POST", base, f"/api/admin/content-types/page/entries/{home_en['id']}/publication", {"status": "published"}, csrf, {"If-Match": f'"v{home_en_b["version"]}"'})

                    # Trash pinned post after saving home_vi/home_en to verify runtime trash exclusion without breaking picker save validation
                    api_json(ctx, "POST", base, f"/api/admin/content-types/post/entries/{trash_e['id']}/trash", {}, csrf, {"If-Match": f'"v{trash_e["version"]}"'})

                    # CUJ 1 & 2 across 4 viewports on /
                    for w, h in [(1440, 900), (1024, 768), (390, 844), (320, 700)]:
                        page.set_viewport_size({"width": w, "height": h})
                        page.goto(f"{base}/", wait_until="networkidle")
                        metrics = page.evaluate("""() => {
                            const rt = document.querySelector('style[data-od-tailwind-runtime="1"]');
                            const tt = document.querySelector('style#od-theme-tokens');
                            const card = document.querySelector('[data-node-id="hero-card"]');
                            const hdr = document.querySelector('header');
                            const rtOrderOk = Boolean(rt && tt && (rt.compareDocumentPosition(tt) & Node.DOCUMENT_POSITION_FOLLOWING));
                            const listTitles = Array.from(document.querySelectorAll('[data-node-id="curated-list"] h3')).map(e => e.textContent.trim());
                            const txt = document.body.innerText;
                            return {
                                overflow: document.documentElement.scrollWidth - window.innerWidth,
                                bodyBg: getComputedStyle(document.body).backgroundColor,
                                h2Color: getComputedStyle(document.querySelector('[data-node-id="hero-banner"] h2')).color,
                                cardBg: card ? getComputedStyle(card).backgroundColor : '',
                                rtOrderOk,
                                hdrSticky: hdr ? getComputedStyle(hdr).position : '',
                                hasBadge: txt.includes('v2.0') && txt.toLowerCase().includes('new release'),
                                hasStats: txt.includes('99.9%') && txt.includes('54'),
                                hasFeats: txt.includes('Zero N+1') && txt.includes('Token First'),
                                hasLogo: Boolean(document.querySelector('[data-node-id="mkt-logos"] img')),
                                hasAvatar: Boolean(document.querySelector('[data-node-id="mkt-testi"] img')),
                                btnHref: document.querySelector('[data-node-id="hdr-btn"]')?.getAttribute('href') || '',
                                btnText: document.querySelector('[data-node-id="hdr-btn"]')?.textContent?.trim() || '',
                                listTitles,
                                hasPrice: txt.includes('99'),
                                hasPagination: Boolean(document.querySelector('[data-node-id="curated-list"] .builder-list-nav')),
                                leaked: ['DRAFT_LEAK_POST', 'TRASH_LEAK_POST', 'PRIVATE_CPT_LEAK', 'FR_DISABLED_LEAK', 'DO_NOT_LEAK'].some(k => txt.includes(k)),
                            };
                        }""")
                        assert metrics["overflow"] <= 0, (w, metrics)
                        assert metrics["bodyBg"] == "rgb(17, 24, 39)", metrics
                        assert metrics["cardBg"] != "rgb(255, 255, 255)", metrics
                        assert metrics["rtOrderOk"], metrics
                        assert metrics["hdrSticky"] == "sticky", metrics
                        assert metrics["hasBadge"] and metrics["hasStats"] and metrics["hasFeats"], metrics
                        assert metrics["hasLogo"] and metrics["hasAvatar"], metrics
                        assert metrics["btnHref"] == "/contact" and metrics["btnText"] == "Book Demo", metrics
                        assert metrics["listTitles"] == ["VI Post", "VI Product"], metrics
                        assert metrics["hasPrice"] and not metrics["hasPagination"] and not metrics["leaked"], metrics
                    checks.append("cuj1_dark_tokens_and_cuj2_saas_4viewports_zero_overflow")

                    # Check /en locale deduplicated manual list
                    page.goto(f"{base}/en/home-en", wait_until="networkidle")
                    en_titles = page.evaluate("""() => Array.from(document.querySelectorAll('[data-node-id="curated-list"] h3')).map(e => e.textContent.trim())""")
                    assert en_titles == ["VI Post", "EN Product"], en_titles
                    checks.append("cuj3_manual_list_en_translation_and_dedupe")

                    # CUJ 1 continued: _design_tokens_override across Public, Archive, 404, Studio Preview
                    err, tok_res = mcp_http_tool(ctx, base, token, "update_design_tokens", {
                        "tokens": {"colors": {"surface": "#1c1917"}}
                    })
                    assert not err, tok_res
                    for route in [f"{base}/", f"{base}/product", f"{base}{EXPECTED_404_SUFFIX}"]:
                        page.goto(route, wait_until="domcontentloaded")
                        bg = page.evaluate("() => getComputedStyle(document.body).backgroundColor")
                        assert bg == "rgb(28, 25, 23)", (route, bg)

                    st_prev = api_json(ctx, "POST", base, "/api/admin/studio/preview", {"target": {"kind": "index"}}, csrf)
                    assert "#1c1917" in st_prev.get("html", ""), "Missing _design_tokens_override in Studio Preview"
                    ep_prev = api_json(ctx, "POST", base, f"/api/admin/entries/page/{home_vi['id']}/builder/preview", landing_blocks, csrf)
                    assert "#1c1917" in ep_prev.get("html", ""), "Missing _design_tokens_override in Entry Preview"
                    checks.append("cuj1_design_tokens_override_public_archive_404_and_previews")

                    # CUJ 4: MCP HTTP Digest >=70% smaller + schema_get + get_page_outline + patch + Stdio parity
                    is_err, dig = mcp_http_tool(ctx, base, token, "list_blocks", {})
                    is_err2, full = mcp_http_tool(ctx, base, token, "list_blocks", {"full": True})
                    assert not is_err and not is_err2
                    dig_bytes = len(json.dumps(dig).encode("utf-8"))
                    full_bytes = len(json.dumps(full).encode("utf-8"))
                    assert dig["count"] >= 54 and dig_bytes * 100 <= full_bytes * 30, (dig_bytes, full_bytes)

                    is_err, outline = mcp_http_tool(ctx, base, token, "get_page_outline", {"content_type": "page", "id": home_vi["id"]})
                    assert not is_err
                    outline_txt = json.dumps(outline)
                    assert "manual (7 entries)" in outline_txt and "New Release" in outline_txt, outline_txt[:400]

                    verify_stdio_mcp(binary, base, token)
                    checks.append("cuj4_mcp_http_and_stdio_digest_outline_and_schemas")

                    csp_violations = page.evaluate("() => window.__odCspV || []")
                    assert not page_errors, page_errors
                    assert not csp_violations, csp_violations
                    assert not bad_responses, bad_responses
                    checks.append("zero_console_http_and_csp_errors")
                    return {"chrome_version": browser.version, "digest_bytes": dig_bytes, "full_bytes": full_bytes}
                finally:
                    browser.close()
        finally:
            stop_server(server)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BIN)
    args = parser.parse_args()
    checks: list[str] = []
    result = {"task": "universal_builder_blocks_e2e", "platform": platform.platform(), "checks": checks, "status": "FAIL"}
    try:
        binary = args.binary.resolve(strict=True)
        result.update(run_suite(binary, checks))
        result["status"] = "PASS"
        print(json.dumps(result, indent=2, ensure_ascii=False))
        return 0
    except Exception as error:
        result["error"] = str(error)
        result["traceback"] = traceback.format_exc(limit=8)
        print(json.dumps(result, indent=2, ensure_ascii=False))
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
