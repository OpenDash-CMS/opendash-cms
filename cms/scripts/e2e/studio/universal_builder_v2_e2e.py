#!/usr/bin/env python3
"""Isolated Chrome Playwright E2E suite for Universal Builder V2 (Bento, Drawer, Motion & 5 Core Blocks)."""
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
import hashlib
import io
import json
import os
import pathlib
import platform
import re
import struct
import tempfile
import time
import traceback
import zipfile

from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, launch_server, make_png, stop_server

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
BIN_NAME = "opendash.exe" if os.name == "nt" else "opendash"
DEFAULT_BIN = REPO_ROOT / "cms/target/debug" / BIN_NAME
SPS_320X180 = bytes.fromhex("6742c01ef40a0cfce8")


def mcp_http_tool(ctx, base: str, token: str, name: str, args: dict) -> tuple[bool, dict | str]:
    resp = ctx.request.post(
        f"{base}/mcp",
        headers={"Authorization": f"Bearer {token}", "Content-Type": "application/json"},
        data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}),
        timeout=20000,
    )
    assert resp.status == 200, (name, resp.status, resp.text()[:300])
    res = resp.json()["result"]
    txt = res["content"][0]["text"]
    try:
        return bool(res.get("isError")), json.loads(txt)
    except ValueError:
        return bool(res.get("isError")), txt


def _box(kind: bytes, payload: bytes) -> bytes:
    return struct.pack(">I", 8 + len(payload)) + kind + payload


def _full_box(kind: bytes, ver: int, flags: int, payload: bytes) -> bytes:
    return _box(kind, bytes([ver]) + struct.pack(">I", flags)[1:] + payload)


def make_mp4() -> tuple[bytes, str]:
    ftyp = _box(b"ftyp", b"isom" + struct.pack(">I", 0x200) + b"isommp42")
    sample = b"\x00\x00\x00\x04\x65\x88\x84\x21"
    mdat = _box(b"mdat", sample)

    def build_moov(offset: int) -> bytes:
        mvhd_p = bytearray(96)
        mvhd_p[8:16] = struct.pack(">II", 1000, 1500)
        mvhd_p[92:96] = struct.pack(">I", 2)
        tkhd_p = bytearray(84)
        tkhd_p[8:12] = struct.pack(">I", 1)
        tkhd_p[16:20] = struct.pack(">I", 1500)
        tkhd_p[72:80] = struct.pack(">II", 320 << 16, 180 << 16)
        mdhd_p = bytearray(20)
        mdhd_p[8:16] = struct.pack(">II", 1000, 1500)
        hdlr_p = bytearray(20)
        hdlr_p[4:8] = b"vide"
        dinf = _box(b"dinf", _full_box(b"dref", 0, 0, struct.pack(">I", 1) + _full_box(b"url ", 0, 1, b"")))
        pps = b"\x68\xce\x3c\x80"
        avcc = _box(
            b"avcC",
            bytes([1, SPS_320X180[1], SPS_320X180[2], SPS_320X180[3], 0xFF, 0xE1])
            + struct.pack(">H", len(SPS_320X180))
            + SPS_320X180
            + b"\x01"
            + struct.pack(">H", len(pps))
            + pps,
        )
        avc1_p = bytearray(78)
        avc1_p[6:8] = struct.pack(">H", 1)
        avc1_p[24:28] = struct.pack(">HH", 320, 180)
        stsd = _full_box(b"stsd", 0, 0, struct.pack(">I", 1) + _box(b"avc1", bytes(avc1_p) + avcc))
        stts = _full_box(b"stts", 0, 0, struct.pack(">III", 1, 1, 1500))
        stsc = _full_box(b"stsc", 0, 0, struct.pack(">IIII", 1, 1, 1, 1))
        stsz = _full_box(b"stsz", 0, 0, struct.pack(">II", len(sample), 1))
        stco = _full_box(b"stco", 0, 0, struct.pack(">II", 1, offset))
        stbl = _box(b"stbl", stsd + stts + stsc + stsz + stco)
        mdia = _box(b"mdia", _full_box(b"mdhd", 0, 0, bytes(mdhd_p)) + _full_box(b"hdlr", 0, 0, bytes(hdlr_p)) + _box(b"minf", dinf + stbl))
        trak = _box(b"trak", _full_box(b"tkhd", 0, 3, bytes(tkhd_p)) + mdia)
        return _box(b"moov", _full_box(b"mvhd", 0, 0, bytes(mvhd_p)) + trak)

    moov = build_moov(len(ftyp) + len(build_moov(0)) + 8)
    raw = ftyp + moov + mdat
    return raw, hashlib.sha256(raw).hexdigest()


def build_v2_theme_zip(*, inject_bad_toc_pattern: bool = False) -> bytes:
    manifest: dict = {
        "manifest_version": 1,
        "theme_id": "e2e-v2-theme",
        "name": "E2E V2 Theme",
        "version": "1.0.0",
        "core_tailwind": True,
        "tailwind": "runtime",
        "design_tokens": {
            "colors": {
                "primary": "#38bdf8",
                "primary_text": "#0f172a",
                "surface": "#0b1120",
                "surface_alt": "#162033",
                "text": "#f8fafc",
                "muted": "#cbd5e1",
                "border": "#334155",
                "contrast": "#f8fafc",
                "contrast_text": "#0f172a",
            },
            "fonts": {"mono": '"JetBrains Mono", monospace'},
            "radii": {"card": "1rem", "button": "0.75rem"},
        },
        "menus": {"slots": [{"key": "primary", "label": "Primary Navigation"}]},
        "part_formats": {"header": "blocks", "footer": "blocks"},
        "parts": {"header": "template-part/header.html", "footer": "template-part/footer.html"},
        "templates": [
            {"kind": "index", "file": "index.html"},
            {"kind": "page", "file": "page.html"},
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
        '<!-- od:core/site-brand {"id":"hdr-brand"} /-->'
        '<!-- od:core/menu {"id":"hdr-menu","props":{"slot_key":"primary","mobile_drawer":true,"mobile_style":"drawer_right","mobile_trigger":"icon_only"}} /-->'
        '<!-- /od:core/stack --><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    )
    footer_html = (
        '<!-- od:core/section {"id":"ftr-sec","props":{"tag":"footer","surface":"alt"}} -->'
        '<!-- od:core/row {"id":"ftr-r"} --><!-- od:core/column {"id":"ftr-c","props":{"span":12}} -->'
        '<!-- od:core/text {"id":"ftr-t","props":{"content":"<p>V2 Footer</p>"}} /-->'
        '<!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    )
    page_inner = (
        '<!-- od:core/section {"id":"pg-s","props":{"content_width":"boxed","spacing_y":"md"}} -->'
        '<!-- od:core/row {"id":"pg-r"} -->'
        '<!-- od:core/column {"id":"pg-c1","props":{"span":8}} --><!-- od:core/entry-content {"id":"pg-ec"} /--><!-- /od:core/column -->'
        '<!-- od:core/column {"id":"pg-c2","props":{"span":4}} --><!-- od:core/toc {"id":"pg-toc","props":{"title":"Contents","max_level":"h4","style":"bordered"}} /--><!-- /od:core/column -->'
        '<!-- /od:core/row --><!-- /od:core/section -->'
    )
    index_inner = (
        '<!-- od:core/section {"id":"ix-s"} --><!-- od:core/row {"id":"ix-r"} -->'
        '<!-- od:core/column {"id":"ix-c","props":{"span":12}} --><!-- od:core/heading {"id":"ix-h","props":{"text":"Home"}} /--><!-- /od:core/column -->'
        '<!-- /od:core/row --><!-- /od:core/section -->'
    )

    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as zf:
        if inject_bad_toc_pattern:
            manifest["patterns"] = [{"key": "bad_toc", "title": "Bad TOC", "file": "patterns/bad_toc.json"}]
            zf.writestr("patterns/bad_toc.json", json.dumps({
                "schema_version": 1, "title": "Bad TOC", "category": "content",
                "blocks": [{"id": "bad-t", "block_id": "core/toc", "props": {"title": "Bad"}, "children": []}],
            }))
        zf.writestr("theme.json", json.dumps(manifest))
        zf.writestr("template-part/header.html", header_html)
        zf.writestr("template-part/footer.html", footer_html)
        zf.writestr("index.html", shell(index_inner))
        zf.writestr("page.html", shell(page_inner))
    return buf.getvalue()


def put_builder_expect_status(ctx, base: str, csrf: str, page_id: int, version: int, doc: dict) -> tuple[int, str]:
    resp = ctx.request.fetch(
        f"{base}/api/admin/entries/page/{page_id}/builder",
        method="PUT",
        headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/json", "If-Match": f'"v{version}"'},
        data=json.dumps(doc),
        timeout=20000,
    )
    return resp.status, resp.text()[:300]


def create_published_builder_page(ctx, base: str, csrf: str, title: str, slug: str, doc: dict) -> dict:
    entry = api_json(ctx, "POST", base, "/api/admin/content-types/page/entries", {"title": title, "slug": slug, "values": {}}, csrf, expected=201)
    saved = api_json(ctx, "PUT", base, f"/api/admin/entries/page/{entry['id']}/builder", doc, csrf, {"If-Match": f'"v{entry["version"]}"'})
    pub = api_json(ctx, "POST", base, f"/api/admin/content-types/page/entries/{entry['id']}/publication", {"status": "published"}, csrf, {"If-Match": f'"v{saved["version"]}"'})
    return {"id": entry["id"], "version": pub["version"]}


def shutdown_playwright(cm, browser, *contexts) -> None:
    for c in contexts:
        if c is not None:
            try:
                c.close()
            except Exception:
                pass
    if browser is not None:
        if os.name == "nt":
            try:
                browser.new_browser_cdp_session().send("Browser.close")
            except Exception:
                pass
            time.sleep(0.3)
        else:
            try:
                browser.close()
            except Exception:
                pass
    if os.name == "nt":
        proc = getattr(getattr(getattr(cm, "_connection", None), "_transport", None), "_proc", None)
        if proc is not None and getattr(proc, "returncode", None) is None:
            try:
                proc.terminate()
            except Exception:
                pass
    try:
        cm.__exit__(None, None, None)
    except Exception:
        pass


def run_suite(binary: pathlib.Path, checks: list[str]) -> dict:
    with tempfile.TemporaryDirectory(prefix="universal-builder-v2-e2e-") as tmpdir:
        site_root = pathlib.Path(tmpdir).resolve() / "site"
        site_root.mkdir(mode=0o700)
        cm = sync_playwright()
        pw = cm.__enter__()
        server, base = launch_server(binary, site_root)
        browser = None
        ctx = None
        nojs_ctx = None
        try:
            browser = pw.chromium.launch(channel="chrome", headless=True)
            ctx = browser.new_context(viewport={"width": 1440, "height": 900})
            ctx.set_default_timeout(15000)
            page = ctx.new_page()
            page_errors: list[str] = []
            bad_responses: list[tuple[int, str]] = []
            page.on("pageerror", lambda err: page_errors.append(str(err)))
            page.on("response", lambda r: bad_responses.append((r.status, r.url)) if r.status >= 400 and not r.url.endswith("/favicon.ico") else None)
            page.add_init_script("document.addEventListener('securitypolicyviolation', e => { window.__odCspV = (window.__odCspV || []); window.__odCspV.push(e.violatedDirective + ':' + e.blockedURI); });")

            admin_pw = "Builder-V2-E2E-Pass-123!"
            api_json(ctx, "POST", base, "/auth/setup", {"username": "v2_admin", "password": admin_pw}, expected=201)
            csrf = admin_login(ctx, base, "v2_admin", admin_pw, cms_locale="en")

            # Upload real PNG + valid MP4 video
            png_resp = ctx.request.post(
                f"{base}/api/admin/media",
                headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "image/png", "X-File-Name": "poster.png"},
                data=make_png(seed=19, width=48, height=27),
            )
            assert png_resp.status == 201, (png_resp.status, png_resp.text()[:200])
            poster_id = png_resp.json()["id"]

            mp4_bytes, expected_sha = make_mp4()
            vid_resp = ctx.request.post(
                f"{base}/api/admin/media/video",
                headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "video/mp4", "X-File-Name": "hero.mp4"},
                data=mp4_bytes,
            )
            assert vid_resp.status == 201, (vid_resp.status, vid_resp.text()[:200])
            video_id = vid_resp.json()["id"]
            assert video_id == expected_sha

            # CUJ 3 + CUJ 4 before custom theme activation: CoreFallback embed (no poster) & static page zero-JS
            fb_doc = {"schema_version": 1, "blocks": [{"id": "fb-s", "block_id": "core/section", "children": [
                {"id": "fb-em", "block_id": "core/embed", "props": {"url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ", "title": "Fallback Clip"}}
            ]}]}
            create_published_builder_page(ctx, base, csrf, "Fallback Embed", "fallback-embed", fb_doc)
            fb_http = ctx.request.get(f"{base}/fallback-embed", timeout=10000)
            assert fb_http.status == 200 and 'src="https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ"' in fb_http.text()
            assert 'sandbox="allow-scripts allow-same-origin allow-presentation allow-popups"' in fb_http.text()

            static_doc = {"schema_version": 1, "blocks": [{"id": "st-s", "block_id": "core/section", "children": [
                {"id": "st-h", "block_id": "core/heading", "props": {"text": "Zero JS Page"}}
            ]}]}
            create_published_builder_page(ctx, base, csrf, "Static Clean", "static-clean", static_doc)
            st_http = ctx.request.get(f"{base}/static-clean", timeout=10000)
            assert st_http.status == 200 and "/assets/opendash-blocks.js" not in st_http.text()
            checks.append("core_fallback_embed_and_static_zero_js")

            # Security negative checks
            neg_entry = api_json(ctx, "POST", base, "/api/admin/content-types/page/entries", {"title": "Neg", "slug": "neg-test", "values": {}}, csrf, expected=201)
            for bad_cls in ["bg-[url(https://evil.test/x.png)]", "<script>alert(1)</script>", 'foo"bar', "a;b"]:
                st, body = put_builder_expect_status(ctx, base, csrf, neg_entry["id"], neg_entry["version"], {
                    "schema_version": 1,
                    "blocks": [{"id": "n-1", "block_id": "core/section", "meta": {"class_name": bad_cls}, "children": []}],
                })
                assert st in (400, 422), (bad_cls, st, body)
            for bad_url in [
                "http://www.youtube.com/watch?v=dQw4w9WgXcQ",
                "javascript:alert(1)",
                "https://127.0.0.1/embed",
                "https://intranet/embed",
                "https://example.com:8443/embed",
            ]:
                st, body = put_builder_expect_status(ctx, base, csrf, neg_entry["id"], neg_entry["version"], {
                    "schema_version": 1,
                    "blocks": [{"id": "n-2", "block_id": "core/section", "children": [
                        {"id": "n-e", "block_id": "core/embed", "props": {"url": bad_url}}
                    ]}],
                })
                assert st in (400, 422), (bad_url, st, body)

            # Unfiltered html disabled: core/html must strip data-od-* attributes
            gen_resp = ctx.request.get(f"{base}/api/admin/settings/general")
            assert gen_resp.status == 200, gen_resp.text()[:200]
            gen_json = gen_resp.json()
            prev_html_policy = gen_json.get("unfiltered_html_policy", "admin_and_editor")
            gen_payload = {k: gen_json[k] for k in ("site_title", "tagline", "timezone")}
            gen_payload["unfiltered_html_policy"] = "none"
            saved_pol = api_json(ctx, "PUT", base, "/api/admin/settings/general", gen_payload, csrf, {"If-Match": gen_resp.headers["etag"]})
            assert saved_pol["unfiltered_html_policy"] == "none"
            html_doc = {"schema_version": 1, "blocks": [{"id": "h-s", "block_id": "core/section", "children": [
                {"id": "h-b", "block_id": "core/html", "props": {"html": '<p>Clean</p><button data-od-embed-trigger="1" data-od-embed-src="https://evil.test">Spoof</button>'}}
            ]}]}
            create_published_builder_page(ctx, base, csrf, "Sanitize Html", "sanitize-html", html_doc)
            san_http = ctx.request.get(f"{base}/sanitize-html")
            assert san_http.status == 200 and "<p>Clean</p>" in san_http.text()
            assert "data-od-embed-trigger" not in san_http.text() and "data-od-embed-src" not in san_http.text()
            gen_payload["unfiltered_html_policy"] = prev_html_policy
            gen_resp2 = ctx.request.get(f"{base}/api/admin/settings/general")
            api_json(ctx, "PUT", base, "/api/admin/settings/general", gen_payload, csrf, {"If-Match": gen_resp2.headers["etag"]})
            checks.append("negative_meta_url_embed_and_data_od_sanitizer")

            # Negative theme ZIP: core/toc inside pattern rejected; then upload & activate valid V2 theme
            bad_zip = ctx.request.post(f"{base}/api/admin/themes", headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/zip"}, data=build_v2_theme_zip(inject_bad_toc_pattern=True))
            assert 400 <= bad_zip.status < 500, (bad_zip.status, bad_zip.text()[:200])
            ok_zip = ctx.request.post(f"{base}/api/admin/themes", headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/zip"}, data=build_v2_theme_zip())
            assert ok_zip.status == 201, (ok_zip.status, ok_zip.text()[:200])
            sel_ver = api_json(ctx, "GET", base, "/api/admin/themes")["active"]["selection_version"]
            api_json(ctx, "PUT", base, "/api/admin/themes/active", {"theme_id": "e2e-v2-theme"}, csrf, {"If-Match": f'"theme-selection-{sel_ver}"'})

            # Create & publish Docs page for TOC + submenu target, then wire menu & slot via MCP
            docs_doc = {"schema_version": 1, "blocks": [{"id": "d-s", "block_id": "core/section", "children": [
                {"id": "d-t", "block_id": "core/text", "props": {"content": "<h2>Đánh Giá Kiến Trúc</h2><h3>Chi Tiết Bento</h3><p>Verified Unicode TOC headings.</p>"}}
            ]}]}
            docs_info = create_published_builder_page(ctx, base, csrf, "Docs Demo", "docs-demo", docs_doc)
            token = api_json(ctx, "POST", base, "/api/admin/tokens", {"name": "v2-mcp", "preset": "full_stack_developer", "expires_days": 7}, csrf, expected=201)["token"]
            err, menu_res = mcp_http_tool(ctx, base, token, "manage_menu", {"action": "create", "menu_key": "nav-v2", "title": "Primary Nav"})
            assert not err, menu_res
            menu_id = menu_res["menu"]["id"]
            err, upd_res = mcp_http_tool(ctx, base, token, "manage_menu", {
                "action": "update", "id": menu_id, "version": menu_res["menu"]["version"], "title": "Primary Nav",
                "items": [
                    {"client_key": "p1", "position": 0, "label": "Solutions", "target_kind": "entry", "target_entry_id": docs_info["id"]},
                    {"parent_client_key": "p1", "position": 0, "label": "Architecture", "target_kind": "entry", "target_entry_id": docs_info["id"]},
                    {"position": 1, "label": "Pricing", "target_kind": "external", "external_url": f"{base}/#bento"},
                ],
            })
            assert not err, upd_res
            err, slot_res = mcp_http_tool(ctx, base, token, "manage_menu", {
                "action": "assign_slots", "theme_id": "e2e-v2-theme", "assignments": {"primary": menu_id},
            })
            assert not err, slot_res

            long_token = "SuperWideLatencyEndpoint_Production_EdgeCluster_GlobalMesh_v2"
            home_doc = {
                "schema_version": 1,
                "blocks": [
                    {
                        "id": "hero-sec", "block_id": "core/section",
                        "props": {"full_screen": True, "surface": "glass", "bg_gradient": "contrast_glow", "bg_video": video_id, "text_scheme": "light"},
                        "meta": {"class_name": "hover:scale-[1.01] bg-white/10 !p-8 text-[clamp(1.25rem,2.5vw,2rem)]"},
                        "children": [
                            {"id": "h-mono", "block_id": "core/heading", "props": {"level": "h1", "text": "Bento Dark Mono", "font_family": "mono", "italic": True, "uppercase": True, "tracking": "widest", "line_height": "none"}},
                            {"id": "btn-cta", "block_id": "core/button", "props": {"cta": {"url": "#bento", "label": "Explore Bento"}, "align": {"mobile": "center", "desktop": "left"}}},
                        ],
                    },
                    {
                        "id": "bento-sec", "block_id": "core/section", "meta": {"html_id": "bento"},
                        "props": {"spacing_y": "md"},
                        "children": [{
                            "id": "bento-row", "block_id": "core/row", "props": {"columns": {"desktop": 3, "mobile": 1}, "gap": {"desktop": 20}},
                            "children": [
                                {
                                    "id": "col-tall", "block_id": "core/column",
                                    "props": {"row_span": {"desktop": 2}, "surface": "glass", "sticky": True, "sticky_offset": "header"},
                                    "children": [{"id": "pc-1", "block_id": "core/pricing-card", "props": {"name": "Pro", "badge": "Popular", "price": "$29", "featured": True}}],
                                },
                                {
                                    "id": "col-spec", "block_id": "core/column", "props": {},
                                    "children": [{"id": "sp-1", "block_id": "core/spec-list", "props": {"variant": "table", "heading": "SLA Specs", "items": [{"label": long_token, "meta": "Edge", "detail": "Global latency", "value": "19ms", "highlight": True}]}}],
                                },
                                {
                                    "id": "col-cnt", "block_id": "core/column", "props": {},
                                    "children": [{"id": "cd-1", "block_id": "core/countdown", "props": {"target_datetime": "2099-12-31T23:59:59Z", "variant": "cards"}}],
                                },
                                {
                                    "id": "col-emb", "block_id": "core/column", "props": {},
                                    "children": [{"id": "em-1", "block_id": "core/embed", "props": {"url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ", "poster": poster_id, "title": "V2 Walkthrough"}}],
                                },
                            ],
                        }],
                    },
                    {
                        "id": "reveal-sec", "block_id": "core/section",
                        "props": {"reveal": "fade_up", "spacing_y": "lg"},
                        "children": [
                            {"id": "sl-5", "block_id": "core/slider", "props": {"slides_per_view": {"desktop": 5, "mobile": 2}}, "children": [
                                {"id": f"s-{i}", "block_id": "core/slide", "children": [{"id": f"st-{i}", "block_id": "core/text", "props": {"content": f"<p>Slide {i}</p>"}}]} for i in range(5)
                            ]},
                            {"id": "mq-1", "block_id": "core/logo-strip", "props": {"layout": "marquee", "speed": "fast", "items": [{"name": "Alpha"}, {"name": "Beta"}, {"name": "Gamma"}]}},
                        ],
                    },
                ],
            }
            home_info = create_published_builder_page(ctx, base, csrf, "Home V2", "home-v2", home_doc)
            rd = api_json(ctx, "GET", base, "/api/admin/settings/reading")
            api_json(ctx, "PUT", base, "/api/admin/settings/reading", {"homepage_page_id": home_info["id"], "posts_page_id": None}, csrf, {"If-Match": f'"v{rd["version"]}"'})

            # Stub youtube-nocookie iframe origin cleanly offline
            page.route("https://www.youtube-nocookie.com/**", lambda route: route.fulfill(status=200, content_type="text/html", body="<!doctype html><html><body>YT Stub</body></html>"))

            # Viewport matrix + Bento + Sticky Offset + Countdown + Embed Facade + Reveal + Menu Drawer
            for w, h in [(1440, 900), (1024, 768), (390, 844), (320, 700)]:
                page.set_viewport_size({"width": w, "height": h})
                page.goto(f"{base}/", wait_until="networkidle")
                m = page.evaluate("""() => {
                    const monoEl = document.querySelector('[data-node-id="h-mono"]');
                    const tallCol = document.querySelector('[data-node-id="col-tall"]');
                    const cdDays = document.querySelector('[data-od-cd-unit="d"]');
                    const hero = document.querySelector('[data-node-id="hero-sec"]');
                    const vid = document.querySelector('video.od-section-bg-video');
                    return {
                        overflow: document.documentElement.scrollWidth - window.innerWidth,
                        monoFont: monoEl ? getComputedStyle(monoEl).fontFamily : '',
                        tallPos: tallCol ? getComputedStyle(tallCol).position : '',
                        tallTop: tallCol ? parseFloat(getComputedStyle(tallCol).top || '0') : 0,
                        heroMinH: hero ? hero.getBoundingClientRect().height : 0,
                        heroClass: hero ? hero.className : '',
                        daysTxt: cdDays ? cdDays.textContent.trim() : '',
                        hasVid: Boolean(vid && (vid.getAttribute('src')?.startsWith('/uploads/') || vid.getAttribute('src')?.startsWith('/media/'))),
                        hasMarqueeClone: Boolean(document.querySelector('[data-od-marquee-clone="1"][aria-hidden="true"]')),
                        hasSlider5: Boolean(document.querySelector('[class~="md:od-slider-cols-5"], [class~="lg:od-slider-cols-5"]')),
                    };
                }""")
                assert m["overflow"] <= 0, (w, m)
                assert "JetBrains Mono" in m["monoFont"], m
                assert m["hasVid"] and m["hasMarqueeClone"] and m["hasSlider5"], m
                assert int(m["daysTxt"]) > 0, m
                assert "hover:scale-[1.01]" in m["heroClass"] and "min-h-svh" in m["heroClass"], m
                if w >= 1024:
                    assert m["tallPos"] == "sticky" and m["tallTop"] >= 79.0, m
                if w <= 390:
                    trig = page.locator('[data-od-popup-trigger^="od-menu-"]').first
                    expect(trig).to_be_visible()
                    box = trig.bounding_box()
                    assert box and box["width"] >= 43.0 and box["height"] >= 43.0, box
                    trig.click()
                    dlg = page.locator('dialog[data-od-menu-drawer="1"]')
                    assert dlg.evaluate("el => el.open") is True
                    det = dlg.locator("details.od-menu-sub").first
                    det.locator("summary").dispatch_event("click")
                    assert det.evaluate("el => el.open") is True
                    assert dlg.evaluate("el => el.open") is True
                    page.keyboard.press("Escape")
                    assert det.evaluate("el => !el.open") is True
                    assert dlg.evaluate("el => el.open") is True
                    page.keyboard.press("Escape")
                    expect(dlg).not_to_be_visible(timeout=5000)
                    # Reopen then click same-page #bento link -> closes drawer cleanly
                    trig.click()
                    assert dlg.evaluate("el => el.open") is True
                    dlg.locator('a[href$="#bento"]').first.click()
                    expect(dlg).not_to_be_visible(timeout=5000)
                    # Reopen then resize to desktop 1440x900 -> auto-close via matchMedia
                    trig.click()
                    assert dlg.evaluate("el => el.open") is True
                    page.set_viewport_size({"width": 1440, "height": 900})
                    expect(dlg).not_to_be_visible(timeout=5000)
                    assert dlg.evaluate("el => !el.open") is True
            checks.append("cuj1_2_3_4_viewports_bento_sticky_drawer_and_marquee")

            # Click-to-Load Embed Privacy Facade + Scroll Reveal
            page.set_viewport_size({"width": 1440, "height": 900})
            page.goto(f"{base}/", wait_until="networkidle")
            emb_btn = page.locator('[data-od-embed-trigger]').first
            emb_btn.scroll_into_view_if_needed()
            emb_btn.click()
            iframe = page.locator('.od-embed iframe').first
            expect(iframe).to_be_visible(timeout=5000)
            assert "youtube-nocookie.com/embed/dQw4w9WgXcQ" in (iframe.get_attribute("src") or "")
            rev_sec = page.locator('[data-node-id="reveal-sec"]')
            rev_sec.scroll_into_view_if_needed()
            page.wait_for_timeout(350)
            assert rev_sec.evaluate("el => getComputedStyle(el).opacity === '1' && !el.hasAttribute('data-od-reveal-pending')") is True

            # Vietnamese TOC test on /docs-demo
            page.goto(f"{base}/docs-demo", wait_until="networkidle")
            expect(page.locator('nav[data-od-toc] a[href="#danh-gia-kien-truc"]')).to_be_visible()
            expect(page.locator('nav[data-od-toc] a[href="#chi-tiet-bento"]')).to_be_visible()
            assert page.locator(".od-entry-content h2#danh-gia-kien-truc").count() == 1
            checks.append("embed_facade_reveal_scroll_and_vietnamese_toc")

            # No-JS Reverse-FOUC guard
            nojs_ctx = browser.new_context(java_script_enabled=False, viewport={"width": 1280, "height": 800})
            nojs_page = nojs_ctx.new_page()
            nojs_page.goto(f"{base}/", wait_until="domcontentloaded")
            assert nojs_page.locator('[data-node-id="reveal-sec"]').evaluate("el => getComputedStyle(el).opacity === '1'") is True
            nojs_ctx.close()
            nojs_ctx = None
            checks.append("no_js_reveal_zero_reverse_fouc")

            # Studio canvas bg_video data URL rewrite & reveal visibility (logged in via ctx cookies)
            page.goto(f"{base}/admin/#/studio/entry/page/{home_info['id']}", wait_until="domcontentloaded")
            expect(page.get_by_test_id("studio-builder-core")).to_be_visible(timeout=20000)
            frame = page.frame_locator("#canvas")
            expect(frame.locator('[data-node-id="reveal-sec"]')).to_be_visible(timeout=15000)
            assert frame.locator('[data-node-id="reveal-sec"]').evaluate("el => getComputedStyle(el).opacity === '1'") is True
            expect(frame.locator('video.od-section-bg-video')).to_have_attribute("src", re.compile(r"^data:video/mp4"), timeout=10000)
            checks.append("studio_canvas_bg_video_data_url_and_reveal_visible")

            csp_v = page.evaluate("() => window.__odCspV || []")
            assert not page_errors, page_errors
            assert not csp_v, csp_v
            assert not bad_responses, bad_responses
            checks.append("zero_console_http_and_csp_errors")
            return {"chrome_version": browser.version, "video_sha256": video_id}
        finally:
            shutdown_playwright(cm, browser, nojs_ctx, ctx)
            stop_server(server)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BIN)
    args = parser.parse_args()
    checks: list[str] = []
    result = {"task": "universal_builder_v2_e2e", "platform": platform.platform(), "checks": checks, "status": "FAIL"}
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
