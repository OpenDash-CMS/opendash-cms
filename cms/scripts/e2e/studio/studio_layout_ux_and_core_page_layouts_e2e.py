#!/usr/bin/env python3
"""Chrome E2E verifying Studio IA, Core Page Layouts, Shared component popover & Editing policy UX."""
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
import re
import secrets
import tempfile
import urllib.parse
import zipfile
from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, launch_server, stop_server, confirm_dialog


def build_studio_ux_theme_zip() -> bytes:
    manifest = {
        "manifest_version": 1,
        "theme_id": "studio-ux-core-layouts",
        "name": "Studio UX Core Layouts",
        "version": "1.0.0",
        "templates": [
            {"kind": "index", "file": "index.html"},
            {"kind": "page", "file": "page.html"},
            {"kind": "search", "file": "search.html"},
            {"kind": "not_found", "file": "404.html"},
            {"kind": "single", "file": "single.html"},
        ],
        "page_layouts": [
            {"key": "full_width", "label": "Theme Wide", "file": "page-layouts/full-width.html"},
        ],
        "parts": {
            "header": "template-part/header.html",
            "footer": "template-part/footer.html",
            "shop-picks": "template-part/shop-picks.html",
            "debug-json": "template-part/debug-json.html",
        },
        "part_formats": {
            "header": "blocks",
            "footer": "blocks",
            "shop-picks": "blocks",
            "debug-json": "html",
        },
        "part_editor": {
            "shop-picks": {"label": "Shop picks", "group": "primary", "data_context": "site"},
            "debug-json": {"label": "Debug JSON", "group": "advanced", "data_context": "site"},
        },
    }
    full_shell = (
        '<!doctype html><html lang="{{ locale.language_tag }}" dir="{{ locale.direction }}">'
        '<head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">'
        '{{ od_head() }}</head><body>{{ od_part("header") }}<main id="main-content">'
        '<!-- od:layout {"key":"main"} -->'
        '<!-- od:core/section {"id":"t-sec","props":{"tag":"section","content_width":"boxed"}} -->'
        '<!-- od:core/row {"id":"t-row","props":{"columns":1,"layout_mode":"equal","gap":0}} -->'
        '<!-- od:core/column {"id":"t-col","props":{"span":12}} -->'
        '<!-- od:core/entry-content {"id":"t-ec","props":{"prose_style":"none"}} /-->'
        '<!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section --><!-- /od:layout -->'
        '</main>{{ od_part("footer") }}{{ od_footer() }}</body></html>'
    )
    list_shell = (
        '<!doctype html><html lang="{{ locale.language_tag }}" dir="{{ locale.direction }}">'
        '<head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">'
        '{{ od_head() }}</head><body>{{ od_part("header") }}<main id="main-content">'
        '<!-- od:layout {"key":"main"} -->'
        '<!-- od:core/section {"id":"l-sec","props":{"tag":"section","content_width":"boxed"}} -->'
        '<!-- od:core/row {"id":"l-row","props":{"columns":1,"layout_mode":"equal","gap":0}} -->'
        '<!-- od:core/column {"id":"l-col","props":{"span":12}} -->'
        '<!-- od:core/heading {"id":"l-h","props":{"level":"h1","text":"System Template"}} /-->'
        '<!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section --><!-- /od:layout -->'
        '</main>{{ od_part("footer") }}{{ od_footer() }}</body></html>'
    )
    header_part = (
        '<!-- od:core/section {"id":"hdr-sec","props":{"tag":"section","content_width":"boxed"}} -->'
        '<!-- od:core/row {"id":"hdr-row","props":{"columns":1,"layout_mode":"equal","gap":0}} -->'
        '<!-- od:core/column {"id":"hdr-col","props":{"span":12}} -->'
        '<!-- od:core/heading {"id":"hdr-title","props":{"level":"h2","text":"Site Header"}} /-->'
        '<!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    )
    footer_part = (
        '<!-- od:core/section {"id":"ftr-sec","props":{"tag":"section","content_width":"boxed"}} -->'
        '<!-- od:core/row {"id":"ftr-row","props":{"columns":1,"layout_mode":"equal","gap":0}} -->'
        '<!-- od:core/column {"id":"ftr-col","props":{"span":12}} -->'
        '<!-- od:core/text {"id":"ftr-text","props":{"content":"Site Footer"}} /-->'
        '<!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    )
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as pkg:
        pkg.writestr("theme.json", json.dumps(manifest))
        pkg.writestr("index.html", list_shell)
        pkg.writestr("search.html", list_shell)
        pkg.writestr("404.html", list_shell)
        pkg.writestr("page.html", full_shell)
        pkg.writestr("single.html", full_shell)
        pkg.writestr("page-layouts/full-width.html", full_shell)
        pkg.writestr("template-part/header.html", header_part)
        pkg.writestr("template-part/footer.html", footer_part)
        pkg.writestr("template-part/shop-picks.html", footer_part)
        pkg.writestr("template-part/debug-json.html", "<div>HTML part</div>")
    return out.getvalue()


def exercise(ctx, base: str) -> None:
    password = secrets.token_urlsafe(20) + "Aa1!"
    api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": password}, expected=201)
    csrf = admin_login(ctx, base, "admin", password, cms_locale="en")

    uploaded = ctx.request.post(
        base + "/api/admin/themes",
        headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/zip"},
        data=build_studio_ux_theme_zip(),
    )
    assert uploaded.status == 201, (uploaded.status, uploaded.text()[:300])
    selection = api_json(ctx, "GET", base, "/api/admin/themes")["selection"]
    api_json(
        ctx,
        "PUT",
        base,
        "/api/admin/themes/active",
        {"theme_id": "studio-ux-core-layouts"},
        csrf,
        {"If-Match": f'"v{selection["version"]}"'},
    )

    page = ctx.new_page()
    page.goto(base + "/admin/#/studio", wait_until="networkidle")
    root_menu = page.get_by_test_id("studio-root-menu")
    expect(root_menu).to_be_visible(timeout=20000)

    # 1. Header & footer vs Shared parts
    hf_nav = page.get_by_test_id("studio-nav-group-header-footer")
    parts_nav = page.get_by_test_id("studio-nav-group-parts")
    expect(hf_nav).to_be_visible()
    expect(parts_nav).to_be_visible()
    expect(hf_nav).to_contain_text("2")
    expect(parts_nav).to_contain_text("2")
    assert hf_nav.evaluate(
        "el => el.nextElementSibling?.getAttribute('data-testid') === 'studio-nav-group-parts'"
    )

    hf_nav.click()
    hf_panel = page.get_by_test_id("studio-panel-group-header-footer")
    expect(hf_panel).to_be_visible()
    expect(hf_panel.get_by_test_id("studio-target-part:header")).to_be_visible()
    expect(hf_panel.get_by_test_id("studio-target-part:footer")).to_be_visible()
    assert hf_panel.get_by_test_id("studio-target-part:shop-picks").count() == 0
    assert hf_panel.get_by_test_id("studio-target-part:debug-json").count() == 0
    print("PASS 1a: Header & footer shows strictly header and footer", flush=True)

    page.get_by_test_id("studio-back-btn").click()
    parts_nav.click()
    parts_panel = page.get_by_test_id("studio-panel-group-parts")
    expect(parts_panel).to_be_visible()
    expect(parts_panel.get_by_test_id("studio-target-part:shop-picks")).to_be_visible()
    expect(parts_panel.get_by_text("Advanced parts", exact=True)).to_be_visible()
    expect(parts_panel.get_by_test_id("studio-target-part:debug-json")).to_be_visible()
    print("PASS 1b: Shared parts separates primary parts and Advanced parts", flush=True)

    # 2. Complete Pages group (theme + Core Page Layouts + System pages) & Core canvas save/reset
    page.get_by_test_id("studio-back-btn").click()
    page.get_by_test_id("studio-nav-group-pages").click()
    pages_panel = page.get_by_test_id("studio-panel-group-pages")
    expect(pages_panel).to_be_visible()
    expect(pages_panel.get_by_text("Page templates & layouts", exact=True)).to_be_visible()
    expect(pages_panel.get_by_text("System pages", exact=True)).to_be_visible()
    for tid in [
        "studio-target-page",
        "studio-target-page_layout:full_width",
        "studio-target-page_layout:default",
        "studio-target-page_layout:canvas",
        "studio-target-index",
        "studio-target-search",
        "studio-target-not_found",
    ]:
        expect(pages_panel.get_by_test_id(tid)).to_be_visible()

    pages_panel.get_by_test_id("studio-target-page_layout:canvas").click()
    header_bar = page.get_by_test_id("studio-sidebar-header")
    expect(header_bar).to_contain_text("Core default", timeout=15000)
    expect(page.get_by_test_id("studio-template-save-status")).to_have_text("Using core default")
    page.locator('button[role="treeitem"][data-node-id="core-layout-canvas-section"]').dblclick()
    page.get_by_text("Block attributes & visibility", exact=True).click()
    page.get_by_role("textbox", name="HTML anchor ID", exact=True).fill("canvas-anchor")
    expect(page.get_by_test_id("studio-save-btn")).to_be_enabled()
    page.get_by_test_id("studio-save-btn").click()
    expect(page.get_by_test_id("studio-template-save-status")).to_have_text("All changes saved", timeout=15000)
    expect(header_bar).to_contain_text("Customized")
    page.get_by_test_id("studio-more-menu-btn").click()
    reset_btn = page.get_by_test_id("studio-reset-btn")
    expect(reset_btn).to_have_text("Restore core default")
    reset_btn.click()
    confirm_dialog(page)
    expect(page.get_by_test_id("studio-template-save-status")).to_have_text("Using core default", timeout=15000)
    expect(header_bar).to_contain_text("Core default")
    print("PASS 2: Pages group completeness and Core Page Layout edit/save/reset", flush=True)

    # 3. Compact Shared component bar + popover & hide in Inspector
    page.goto(base + "/admin/#/studio/templates/" + urllib.parse.quote("part:header", safe=""), wait_until="networkidle")
    trigger = page.get_by_test_id("studio-shared-usage-trigger")
    expect(trigger).to_be_visible(timeout=20000)
    expect(trigger).to_have_text(re.compile(r"Shared component · \d+ layouts"))
    assert trigger.bounding_box()["height"] <= 44
    assert page.get_by_test_id("studio-shared-usage-popover").count() == 0

    trigger.click()
    popover = page.get_by_test_id("studio-shared-usage-popover")
    expect(popover).to_be_visible()
    expect(popover).to_have_attribute("role", "dialog")
    expect(popover.get_by_role("button").first).to_be_visible()
    page.keyboard.press("Escape")
    expect(popover).to_have_count(0)
    assert page.evaluate(
        "document.activeElement?.getAttribute('data-testid') === 'studio-shared-usage-trigger'"
    )
    trigger.click()
    expect(popover).to_be_visible()
    page.get_by_test_id("studio-sidebar-header").click()
    expect(popover).to_have_count(0)

    # 4. Hiding SharedUsage & Editing policy placement in Inspector
    hdr_sec = page.locator('button[role="treeitem"][data-node-id="hdr-sec"]')
    hdr_sec.dblclick()
    expect(page.get_by_test_id("studio-shared-usage-trigger")).to_have_count(0)
    expect(page.get_by_label("Editing policy")).to_be_hidden()
    page.get_by_text("Block attributes & visibility", exact=True).click()
    policy_select = page.get_by_label("Editing policy")
    expect(policy_select).to_be_visible()

    # Locking block keeps status + policy selector at top of Inspector so Admin can unlock
    with page.expect_response(lambda r: r.request.method == "PUT" and "/api/admin/template-overrides" in r.url) as save_lock:
        policy_select.select_option("locked")
    assert save_lock.value.ok, save_lock.value.text()[:240]
    expect(page.get_by_text(re.compile(r"^Locked by "))).to_be_visible()
    expect(page.get_by_label("Editing policy")).to_be_visible()

    with page.expect_response(lambda r: r.request.method == "PUT" and "/api/admin/template-overrides" in r.url) as save_unlock:
        page.get_by_label("Editing policy").select_option("")
    assert save_unlock.value.ok, save_unlock.value.text()[:240]
    expect(page.get_by_label("Editing policy")).to_be_hidden()
    print("PASS 3 & 4: Shared component popover + Inspector policy placement", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="opendash-studio-ux-layouts-") as folder:
        root = pathlib.Path(folder).resolve()
        server, base = launch_server(args.binary.resolve(), root)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel="chrome", headless=True)
                exercise(browser.new_context(viewport={"width": 1440, "height": 960}), base)
                browser.close()
        finally:
            stop_server(server)
