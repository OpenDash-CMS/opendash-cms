#!/usr/bin/env python3
"""Playwright Chrome E2E acceptance suite for Spec B theme/builder ergonomics and seed."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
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


def build_bike_theme_zip() -> bytes:
    manifest = {
        "manifest_version": 1,
        "theme_id": "e2e-bike-theme",
        "name": "E2E Bike Theme",
        "version": "1.0.0",
        "core_tailwind": True,
        "parts": {
            "header": "template-part/header.html",
            "footer": "template-part/footer.html",
        },
        "templates": [
            {"kind": "index", "file": "index.html"},
            {"kind": "page", "file": "page.html"},
        ],
        "page_layouts": [
            {"key": "default", "label": "Default", "file": "page-layouts/default.html"},
            {"key": "full_width", "label": "Full Width", "file": "page-layouts/full-width.html"},
        ],
        "options": [
            {"key": "cta_url", "label": "CTA URL", "type": "url", "public": True},
            {"key": "club_name", "label": "Club Name", "type": "text", "default": "HMRC", "public": True},
        ],
    }
    card_schema = {
        "schema_version": 1,
        "id": "e2e-bike-theme/bike-card",
        "title": "Bike Card",
        "category": "content",
        "allowed_contexts": ["loop_item"],
        "render": "render.html",
        "fields": [
            {"type": "text", "key": "badge", "label": "Badge", "default": "Club"}
        ],
    }
    card_html = (
        '<article class="e2e-bike-card flex flex-col border border-slate-200 rounded-xl overflow-hidden bg-white">'
        "{% if entry.cover_media %}"
        '<div class="bike-hero-box h-48 w-full relative overflow-hidden">'
        '{{ od_image(entry.cover_media, "100vw", "w-full h-full object-cover") }}'
        "</div>"
        "{% endif %}"
        '<div class="p-4 flex flex-col gap-2">'
        '<h3 class="text-lg font-bold">{{ entry.title }}</h3>'
        '<span class="club-meta">{{ options.club_name }} - {{ entry.fields.price }}</span>'
        "{% if entry.all_terms %}"
        '<span class="term-badge">{{ (entry.all_terms | first).name }}</span>'
        "{% endif %}"
        '<a class="cta-link" href="{{ options.cta_url | default(\'/contact\', true) }}">Contact</a>'
        "</div></article>"
    )
    def make_page_shell(entry: bool) -> str:
        inner = (
            '<!-- od:core/section {"id":"tpl-s","props":{"content_width":"full"}} -->'
            '<!-- od:core/row {"id":"tpl-r"} -->'
            '<!-- od:core/column {"id":"tpl-c","props":{"span":12}} -->'
            '<!-- od:core/entry-content {"id":"tpl-ec","props":{"prose_style":"none"}} /-->'
            '<!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
            if entry
            else ""
        )
        return (
            "<!doctype html><html><head><meta charset=\"utf-8\">"
            "<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">"
            "{{ od_head() }}</head>"
            "<body class=\"bg-white text-slate-900\">"
            "{{ od_part('header') }}"
            "<main><!-- od:layout {\"key\":\"main\"} -->"
            + inner
            + "<!-- /od:layout --></main>"
            "{{ od_part('footer') }}{{ od_footer() }}"
            "</body></html>"
        )

    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as zf:
        zf.writestr("theme.json", json.dumps(manifest))
        zf.writestr("template-part/header.html", "<header class=\"p-4 border-b\">Header</header>")
        zf.writestr("template-part/footer.html", "<footer class=\"p-4 border-t\">Footer</footer>")
        zf.writestr("index.html", make_page_shell(False))
        zf.writestr("page.html", make_page_shell(True))
        zf.writestr("page-layouts/default.html", make_page_shell(True))
        zf.writestr("page-layouts/full-width.html", make_page_shell(True))
        zf.writestr("blocks/bike-card/block.json", json.dumps(card_schema))
        zf.writestr("blocks/bike-card/render.html", card_html)
    return buf.getvalue()


def run_seed(binary: pathlib.Path, site_root: pathlib.Path, seed_dir: pathlib.Path) -> None:
    assets_dir = seed_dir / "assets"
    assets_dir.mkdir(parents=True, exist_ok=True)
    (assets_dir / "hero.png").write_bytes(make_png(seed=11, width=32, height=16))

    blueprint = {
        "blueprint_version": 1,
        "media": [{"key": "hero", "file": "assets/hero.png", "title": "Hero", "alt": "Hero Alt"}],
        "contact_forms": [
            {
                "slug": "club-lead",
                "title": "Club Lead",
                "status": "active",
                "schema": {
                    "version": 1,
                    "fields": [
                        {
                            "key": "full_name",
                            "label": "Full Name",
                            "kind": "text",
                            "required": True,
                            "placeholder": "Nguyen Van A",
                            "col_span": 6,
                        },
                        {
                            "key": "topic",
                            "label": "Topic",
                            "kind": "select",
                            "required": True,
                            "options": ["Touring", "Track"],
                            "placeholder": "Select topic",
                            "col_span": 6,
                        },
                    ],
                },
            }
        ],
        "content_types": [
            {"key": "bike", "label": "Bikes", "singular_label": "Bike", "public": True, "has_archive": True}
        ],
        "taxonomies": [{"key": "category", "label": "Categories", "hierarchical": True, "public": True}],
        "terms": [{"taxonomy": "category", "slug": "sport-e2e", "name": "Sport E2E"}],
        "field_groups": [
            {
                "key": "bike_specs",
                "title": "Bike Specs",
                "location_rules": [[{"param": "content_type", "op": "eq", "value": "bike"}]],
                "fields": [
                    {"key": "price", "label": "Price", "type": "number"},
                    {
                        "key": "secret_note",
                        "label": "Secret",
                        "type": "text",
                        "acl": {"min_view_role": "admin", "min_edit_role": "admin", "public_exposure": "private"},
                    },
                ],
            }
        ],
        "entries": [
            {
                "content_type": "bike",
                "slug": "zeta-cruiser",
                "title": "Zeta Cruiser",
                "status": "published",
                "terms": [{"taxonomy": "category", "slug": "sport-e2e"}],
                "fields": {
                    "featured_image": "$media:hero",
                    "price": 2500,
                    "secret_note": "PRIVATE_LEAK",
                    "body": "<p>BODY_LEAK</p>",
                },
            },
            {
                "content_type": "bike",
                "slug": "alpha-road",
                "title": "Alpha Road",
                "status": "published",
                "terms": [{"taxonomy": "category", "slug": "sport-e2e"}],
                "fields": {
                    "featured_image": "$media:hero",
                    "price": 1800,
                    "secret_note": "PRIVATE_LEAK",
                    "body": "<p>BODY_LEAK</p>",
                },
            },
            {
                "content_type": "page",
                "slug": "home",
                "title": "Home Seed",
                "excerpt": "Seeded club home",
                "page_layout_key": "full_width",
                "status": "published",
                "builder_blocks": [
                    {
                        "id": "home-bleed",
                        "block_id": "core/section",
                        "props": {"bleed": True, "padding": {"top": 24, "bottom": 24}},
                        "children": [
                            {
                                "id": "home-row",
                                "block_id": "core/row",
                                "props": {"stack_below": "md"},
                                "children": [
                                    {
                                        "id": "col-left",
                                        "block_id": "core/column",
                                        "props": {"span": 7},
                                        "children": [
                                            {"id": "left-h", "block_id": "core/heading", "props": {"level": "h2", "text": "Explore Bikes"}},
                                            {
                                                "id": "home-list",
                                                "block_id": "core/list",
                                                "props": {
                                                    "type_key": "bike",
                                                    "sort": "title_asc",
                                                    "pagination_mode": "none",
                                                    "gap": {"desktop": 20},
                                                    "columns": {"desktop": 2, "tablet": 2},
                                                },
                                                "children": [
                                                    {
                                                        "id": "home-li",
                                                        "block_id": "core/loop-item",
                                                        "props": {"surface": "none"},
                                                        "children": [
                                                            {"id": "li-title", "block_id": "core/entry-title", "props": {"tag": "h3"}}
                                                        ],
                                                    }
                                                ],
                                            },
                                        ],
                                    },
                                    {
                                        "id": "col-right",
                                        "block_id": "core/column",
                                        "props": {"span": 5},
                                        "children": [
                                            {"id": "home-cf", "block_id": "core/contact-form", "props": {"form_id": "$form:club-lead"}}
                                        ],
                                    },
                                ],
                            }
                        ],
                    }
                ],
            },
        ],
        "reading": {"home_page_slug": "home"},
    }
    (seed_dir / "blueprint.json").write_text(json.dumps(blueprint, indent=2), encoding="utf-8")
    env = {**os.environ, "OPENDASH_SITE_ROOT": str(site_root)}
    for run_idx in (1, 2):
        res = subprocess.run([str(binary), "seed", str(seed_dir)], env=env, capture_output=True, text=True)
        assert res.returncode == 0, f"seed #{run_idx} failed: {res.stderr}\n{res.stdout}"


def run_suite(binary: pathlib.Path, checks: list[str]) -> dict:
    with tempfile.TemporaryDirectory(prefix="builder-ergonomics-e2e-") as tmpdir:
        tmp = pathlib.Path(tmpdir).resolve()
        site_root = tmp / "site"
        seed_dir = tmp / "seed"
        site_root.mkdir(mode=0o700)
        run_seed(binary, site_root, seed_dir)
        checks.append("cli_seed_idempotent")

        server, base = launch_server(binary, site_root)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel="chrome", headless=True)
                try:
                    ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                    page = ctx.new_page()
                    page_errors: list[str] = []
                    bad_responses: list[tuple[int, str]] = []
                    csp_violations: list[str] = []
                    page.on("pageerror", lambda err: page_errors.append(str(err)))
                    page.on(
                        "response",
                        lambda r: bad_responses.append((r.status, r.url))
                        if r.status >= 400 and not r.url.endswith("/favicon.ico")
                        else None,
                    )
                    page.add_init_script(
                        "document.addEventListener('securitypolicyviolation', e => {"
                        " window.__odCspV = (window.__odCspV || []);"
                        " window.__odCspV.push(e.violatedDirective + ':' + e.blockedURI); });"
                    )

                    # 1. Verify seeded home on opendash-starter (header styles + starter 3-col non-regression)
                    admin_pw = "SpecB-E2E-Pass-12345!"
                    api_json(ctx, "POST", base, "/auth/setup", {"username": "specb_admin", "password": admin_pw}, expected=201)
                    csrf = admin_login(ctx, base, "specb_admin", admin_pw)

                    starter_doc = {
                        "schema_version": 1,
                        "blocks": [{
                            "id": "st-sec",
                            "block_id": "core/section",
                            "props": {"bg_color": "#f8fafc"},
                            "children": [{
                                "id": "st-row",
                                "block_id": "core/row",
                                "props": {"columns": 3},
                                "children": [
                                    {"id": "st-c1", "block_id": "core/column", "props": {"span": 12}, "children": [{"id": "st-t1", "block_id": "core/heading", "props": {"level": "h3", "text": "Starter Col 1"}}]},
                                    {"id": "st-c2", "block_id": "core/column", "props": {"span": 12}, "children": [{"id": "st-t2", "block_id": "core/heading", "props": {"level": "h3", "text": "Starter Col 2"}}]},
                                    {"id": "st-c3", "block_id": "core/column", "props": {"span": 12}, "children": [{"id": "st-t3", "block_id": "core/heading", "props": {"level": "h3", "text": "Starter Col 3"}}]},
                                ],
                            }],
                        }],
                    }
                    st_page = api_json(
                        ctx, "POST", base, "/api/admin/content-types/page/entries",
                        {"title": "Starter Grid", "slug": "starter-grid", "values": {}}, csrf, expected=201,
                    )
                    api_json(ctx, "PUT", base, f"/api/admin/entries/page/{st_page['id']}/builder", starter_doc, csrf, {"If-Match": '"v1"'}, expected=200)
                    api_json(ctx, "POST", base, f"/api/admin/content-types/page/entries/{st_page['id']}/publication", {"status": "published"}, csrf, {"If-Match": '"v2"'}, expected=200)

                    page.goto(f"{base}/starter-grid", wait_until="domcontentloaded")
                    starter_geom = page.evaluate("""() => {
                        const sec = document.querySelector('[data-node-id="st-sec"]');
                        const c1 = document.querySelector('[data-node-id="st-c1"]')?.getBoundingClientRect();
                        const c2 = document.querySelector('[data-node-id="st-c2"]')?.getBoundingClientRect();
                        const c3 = document.querySelector('[data-node-id="st-c3"]')?.getBoundingClientRect();
                        const hdr = document.querySelector('header');
                        return {
                            bg: sec ? getComputedStyle(sec).backgroundColor : '',
                            hdrBg: hdr ? getComputedStyle(hdr).backgroundColor : '',
                            cols: [c1, c2, c3].map(r => r ? {left: r.left, top: r.top, width: r.width} : null),
                            overflow: document.documentElement.scrollWidth - window.innerWidth,
                        };
                    }""")
                    assert starter_geom["overflow"] <= 0, starter_geom
                    cols = starter_geom["cols"]
                    assert all(c is not None for c in cols), starter_geom
                    assert cols[1]["left"] > cols[0]["left"] and cols[2]["left"] > cols[1]["left"], starter_geom
                    assert "248" in starter_geom["bg"], starter_geom
                    checks.append("starter_theme_header_and_3col_non_regression")

                    # 2. Switch to custom theme with blocks/bike-card + <picture> h-full and update home page loop
                    theme_resp = ctx.request.post(
                        f"{base}/api/admin/themes",
                        headers={"X-CSRF-Token": csrf, "Origin": base, "Content-Type": "application/zip"},
                        data=build_bike_theme_zip(),
                    )
                    assert theme_resp.status == 201, (theme_resp.status, theme_resp.text())
                    themes_summary = api_json(ctx, "GET", base, "/api/admin/themes")
                    sel_ver = themes_summary["active"]["selection_version"]
                    api_json(
                        ctx, "PUT", base, "/api/admin/themes/active",
                        {"theme_id": "e2e-bike-theme"}, csrf, {"If-Match": f'"theme-selection-{sel_ver}"'}, expected=200,
                    )

                    home_pages = api_json(ctx, "GET", base, "/api/admin/content-types/page/entries?limit=50", csrf=csrf)
                    home_items = home_pages["items"] if isinstance(home_pages, dict) else home_pages
                    home_id = next(item["id"] for item in home_items if item["slug"] == "home")
                    home_detail = api_json(ctx, "GET", base, f"/api/admin/content-types/page/entries/{home_id}", csrf=csrf)
                    bdoc = api_json(ctx, "GET", base, f"/api/admin/entries/page/{home_id}/builder", csrf=csrf)
                    doc = bdoc["document"]
                    doc["blocks"][0]["children"][0]["children"][0]["children"][1]["children"][0]["children"] = [
                        {"id": "card-blk", "block_id": "e2e-bike-theme/bike-card", "props": {"badge": "SpecB"}}
                    ]
                    ver = bdoc.get("version", home_detail["version"])
                    api_json(ctx, "PUT", base, f"/api/admin/entries/page/{home_id}/builder", doc, csrf, {"If-Match": f'"v{ver}"'}, expected=200)

                    # Desktop 1440x900 checks on /
                    page.set_viewport_size({"width": 1440, "height": 900})
                    page.goto(f"{base}/", wait_until="networkidle")
                    desk = page.evaluate("""() => {
                        const sec = document.querySelector('.od-section-bleed')?.getBoundingClientRect();
                        const row = document.querySelector('[data-node-id="home-row"]');
                        const rowCols = row ? Array.from(row.children).map(el => el.getBoundingClientRect()) : [];
                        const box = document.querySelector('.bike-hero-box')?.getBoundingClientRect();
                        const pic = document.querySelector('.bike-hero-box picture');
                        const img = document.querySelector('.bike-hero-box img')?.getBoundingClientRect();
                        const grid = document.querySelector('.builder-contact-grid');
                        const cfFields = grid ? Array.from(grid.querySelectorAll('.builder-contact-field')).map(el => el.getBoundingClientRect()) : [];
                        const submitBtn = document.querySelector('.builder-contact-form button[type="submit"]');
                        const titles = Array.from(document.querySelectorAll('.e2e-bike-card h3')).map(el => el.textContent.trim());
                        const bodyText = document.body.innerText;
                        return {
                            overflow: document.documentElement.scrollWidth - window.innerWidth,
                            secWidth: sec ? sec.width : 0,
                            rowCols: rowCols.map(r => ({left: r.left, top: r.top, bottom: r.bottom, width: r.width})),
                            boxHeight: box ? box.height : 0,
                            picClass: pic ? pic.className : '',
                            imgHeight: img ? img.height : 0,
                            cfFields: cfFields.map(r => ({left: r.left, top: r.top, bottom: r.bottom})),
                            submitText: submitBtn ? submitBtn.textContent.trim() : '',
                            titles,
                            hasPrice: bodyText.includes('1800') && bodyText.includes('2500'),
                            hasTerm: bodyText.includes('Sport E2E'),
                            leaked: bodyText.includes('PRIVATE_LEAK') || bodyText.includes('BODY_LEAK'),
                        };
                    }""")
                    assert desk["overflow"] <= 0, desk
                    assert desk["secWidth"] >= 1400, desk
                    assert len(desk["rowCols"]) == 2 and desk["rowCols"][1]["left"] > desk["rowCols"][0]["left"], desk
                    assert desk["rowCols"][0]["width"] > desk["rowCols"][1]["width"], desk
                    assert "contents" in desk["picClass"] and abs(desk["imgHeight"] - desk["boxHeight"]) <= 2.0, desk
                    assert len(desk["cfFields"]) == 2 and desk["cfFields"][1]["left"] > desk["cfFields"][0]["left"], desk
                    assert abs(desk["cfFields"][1]["top"] - desk["cfFields"][0]["top"]) <= 2.0, desk
                    assert desk["submitText"] in ("Gửi tin nhắn", "Send Message"), desk
                    assert desk["titles"] == ["Alpha Road", "Zeta Cruiser"], desk
                    assert desk["hasPrice"] and desk["hasTerm"] and not desk["leaked"], desk
                    checks.append("desktop_1440_bleed_grid12_picture_contact_and_cpt_loop")

                    # Mobile 390x844 checks on /
                    page.set_viewport_size({"width": 390, "height": 844})
                    page.wait_for_timeout(150)
                    mob = page.evaluate("""() => {
                        const row = document.querySelector('[data-node-id="home-row"]');
                        const rowCols = row ? Array.from(row.children).map(el => el.getBoundingClientRect()) : [];
                        const cfFields = Array.from(document.querySelectorAll('.builder-contact-grid .builder-contact-field')).map(el => el.getBoundingClientRect());
                        return {
                            overflow: document.documentElement.scrollWidth - window.innerWidth,
                            rowCols: rowCols.map(r => ({top: r.top, bottom: r.bottom})),
                            cfFields: cfFields.map(r => ({top: r.top, bottom: r.bottom})),
                        };
                    }""")
                    assert mob["overflow"] <= 0, mob
                    assert len(mob["rowCols"]) == 2 and mob["rowCols"][1]["top"] >= mob["rowCols"][0]["bottom"] - 2, mob
                    assert len(mob["cfFields"]) == 2 and mob["cfFields"][1]["top"] >= mob["cfFields"][0]["bottom"] - 2, mob
                    checks.append("mobile_390_zero_overflow_and_stacked_grid")

                    csp_violations.extend(page.evaluate("() => window.__odCspV || []"))
                    assert not page_errors, page_errors
                    assert not csp_violations, csp_violations
                    assert not bad_responses, bad_responses
                    checks.append("zero_console_http_and_csp_errors")
                    return {"chrome_version": browser.version}
                finally:
                    browser.close()
        finally:
            stop_server(server)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BIN)
    args = parser.parse_args()
    checks: list[str] = []
    result = {"task": "builder_ergonomics_e2e", "platform": platform.platform(), "checks": checks, "status": "FAIL"}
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
