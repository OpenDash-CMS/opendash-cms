#!/usr/bin/env python3
"""Isolated Playwright Chrome E2E for Block Field Sets Wave 2 (Icons, Slide BG, Motion, Responsive Media)."""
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
import re
import shutil
import sys
import tempfile
import time
import zipfile

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import admin_login, api_json, launch_server, make_png, stop_server  # noqa: E402

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
EXE_NAME = "opendash.exe" if platform.system() == "Windows" else "opendash"
SPARK_SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">'
    '<path d="M12 2L15 9H22L16.5 13.5L18 21L12 17L6 21L7.5 13.5L2 9H9Z"/>'
    "</svg>"
)


def resolve_default_binary() -> pathlib.Path:
    cands: list[pathlib.Path] = []
    if cargo_target := os.environ.get("CARGO_TARGET_DIR"):
        cands.append(pathlib.Path(cargo_target) / "debug" / EXE_NAME)
    cands.append(REPO_ROOT / "cms" / "target" / "debug" / EXE_NAME)
    for parent in (REPO_ROOT.parent, REPO_ROOT.parent.parent):
        cands.extend(p / "debug" / EXE_NAME for p in sorted(parent.glob(".cargo-target-*")))
    existing = [c for c in cands if c.is_file()]
    return max(existing, key=lambda c: c.stat().st_mtime) if existing else cands[0]


def full_template(main_inner: str, with_entry_region: bool) -> str:
    region = (
        '<!-- od:layout {"key":"main"} -->'
        '<!-- od:core/section {"id":"fix-sec"} --><!-- od:core/row {"id":"fix-row"} -->'
        '<!-- od:core/column {"id":"fix-col"} -->'
        '<!-- od:core/entry-content {"id":"fix-content","props":{"prose_style":"none"}} /-->'
        '<!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
        '<!-- /od:layout -->'
        if with_entry_region
        else '<!-- od:layout {"key":"main"} --><!-- /od:layout -->'
    )
    return (
        '<!doctype html><html><head><meta charset="utf-8">'
        '<meta name="viewport" content="width=device-width,initial-scale=1">'
        "{{ od_head() }}</head><body>"
        f'{{{{ od_part("header") }}}}<main>{main_inner}{region}</main>'
        '{{ od_part("footer") }}{{ od_footer() }}</body></html>'
    )


def build_wave2_theme_zip() -> bytes:
    manifest = {
        "manifest_version": 1,
        "theme_id": "wave2-e2e-theme",
        "name": "Wave 2 E2E Theme",
        "version": "1.0.0",
        "default_locale": "en",
        "text_domain": "wave2-e2e-theme",
        "core_tailwind": True,
        "parts": {"header": "template-part/header.html", "footer": "template-part/footer.html"},
        "templates": [
            {"kind": "index", "file": "index.html"},
            {"kind": "page", "file": "page.html"},
            {"kind": "single", "file": "single.html"},
        ],
    }
    tile_schema = {
        "schema_version": 1,
        "id": "wave2-e2e-theme/brand-tile",
        "title": "Brand Tile",
        "category": "content",
        "render": "render.html",
        "fields": [
            {
                "use_field_set": "core/box_surface",
                "flatten": True,
                "field_css_vars": {"bg_color": "--od-tile-bg"},
            },
            {"type": "icon", "key": "badge_icon", "label": "Badge Icon"},
        ],
    }
    tile_html = (
        '<div class="wave2-tile" style="background: var(--od-tile-bg, transparent)">'
        "{% if badge_icon and badge_icon.name %}{{ od_icon(badge_icon.name, 'w-5 h-5') }}{% endif %}"
        "</div>"
    )
    files = {
        "theme.json": json.dumps(manifest),
        "template-part/header.html": "<header>Wave2Hdr</header>",
        "template-part/footer.html": "<footer>Wave2Ftr</footer>",
        "index.html": full_template("<p>Home</p>", False),
        "page.html": full_template("", True),
        "single.html": full_template("<h1>{{ entry.title }}</h1>", True),
        "icons/brand-spark.svg": SPARK_SVG,
        "icons/mail.svg": SPARK_SVG,
        "icons.json": json.dumps({"brand-spark":{"keywords":["đóng gói"],"category":"commerce"}}),
        "blocks/brand-tile/block.json": json.dumps(tile_schema),
        "blocks/brand-tile/render.html": tile_html,
    }
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for path, body in files.items():
            zf.writestr(path, body.encode("utf-8"))
    return buf.getvalue()


def activate_theme(ctx, base: str, csrf: str, theme_id: str) -> None:
    ver = api_json(ctx, "GET", base, "/api/admin/themes")["active"]["selection_version"]
    api_json(
        ctx,
        "PUT",
        base,
        "/api/admin/themes/active",
        {"theme_id": theme_id},
        csrf,
        {"If-Match": f'"theme-selection-{ver}"'},
    )


def upload_png(ctx, base: str, csrf: str, name: str, seed: int) -> str:
    resp = ctx.request.post(
        base + "/api/admin/media",
        headers={"X-CSRF-Token": csrf, "Origin": base, "Content-Type": "image/png", "X-File-Name": name},
        data=make_png(seed, 16, 16),
        timeout=20000,
    )
    assert resp.status == 201, resp.text()
    return resp.json()["id"]


def run_suite(binary: pathlib.Path) -> dict:
    assert binary.is_file(), f"Missing opendash binary at {binary}"
    tmpdir = pathlib.Path(tempfile.mkdtemp(prefix="wave2-fieldsets-e2e-")).resolve()
    proc = None
    checks: dict[str, str] = {}
    try:
        site = tmpdir / "site"
        site.mkdir(mode=0o700, parents=True, exist_ok=True)
        proc, base = launch_server(binary, site)
        with sync_playwright() as pw:
            browser = pw.chromium.launch(headless=True)
            try:
                ctx = browser.new_context(viewport={"width": 1440, "height": 960})
                page = ctx.new_page()
                page.set_default_timeout(20000)
                page_errors: list[str] = []
                console_errors: list[str] = []
                bad_urls: list[tuple[int, str]] = []
                page.on("pageerror", lambda err: page_errors.append(str(err)))
                page.on("console", lambda m: console_errors.append(m.text) if m.type == "error" else None)
                page.on("response", lambda r: bad_urls.append((r.status, r.url)) if r.status >= 400 else None)

                pw_admin = "Wave2-FieldSets-2026!"
                api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": pw_admin}, expected=201)
                csrf = admin_login(ctx, base, "admin", pw_admin, cms_locale="en")
                initial_theme_id = api_json(ctx, "GET", base, "/api/admin/themes")["active"]["theme_id"]

                up = ctx.request.post(
                    base + "/api/admin/themes",
                    headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/zip"},
                    data=build_wave2_theme_zip(),
                    timeout=30000,
                )
                assert up.status == 201, (up.status, up.text()[:260])
                activate_theme(ctx, base, csrf, "wave2-e2e-theme")

                img1 = upload_png(ctx, base, csrf, "slide-bg.png", 42)
                img2 = upload_png(ctx, base, csrf, "gal-two.png", 99)
                created = api_json(
                    ctx, "POST", base, "/api/admin/content-types/page/entries",
                    {"title": "Wave 2 E2E", "slug": "wave2-e2e", "values": {}}, csrf, expected=201,
                )
                page_id = created["id"]
                doc = {
                    "schema_version": 1,
                    "blocks": [{
                        "id": "w2-sec",
                        "block_id": "core/section",
                        "props": {"reveal": "zoom_in", "reveal_delay": "200"},
                        "children": [
                            {
                                "id": "w2-icon-custom",
                                "block_id": "core/icon",
                                "props": {
                                    "icon": "star",
                                    "style": "soft",
                                    "color": "#2563eb",
                                    "bg_color": "#eff6ff",
                                    "link": {"url": "/brand-target", "label": "Brand Target", "new_tab": False, "nofollow": False},
                                },
                            },
                            {
                                "id": "w2-tile",
                                "block_id": "wave2-e2e-theme/brand-tile",
                                "props": {"bg_color": "#fef3c7", "badge_icon": "brand-spark"},
                            },
                            {
                                "id": "w2-slider",
                                "block_id": "core/slider",
                                "props": {"slides_per_view": {"desktop": 2, "tablet": 2, "mobile": 1}, "gap": 20, "autoplay_seconds": 12},
                                "children": [
                                    {
                                        "id": "w2-sl1",
                                        "block_id": "core/slide",
                                        "props": {
                                            "min_height": 320,
                                            "bg_color": "#0f172a",
                                            "bg_image": img1,
                                            "bg_overlay": "#0f172a80",
                                            "bg_focal_x": 25,
                                            "bg_focal_y": 75,
                                        },
                                        "children": [{"id": "w2-sl1-h", "block_id": "core/heading", "props": {"level": "h2", "text": "Slide One"}}],
                                    },
                                    {
                                        "id": "w2-sl2",
                                        "block_id": "core/slide",
                                        "props": {"bg_color": "#1e293b"},
                                        "children": [{"id": "w2-sl2-h", "block_id": "core/heading", "props": {"level": "h2", "text": "Slide Two"}}],
                                    },
                                ],
                            },
                            {
                                "id": "w2-gal",
                                "block_id": "core/gallery",
                                "props": {
                                    "images": [img1, img2],
                                    "columns": {"desktop": 2, "tablet": 2, "mobile": 1},
                                    "gap": 20,
                                    "aspect_ratio": "3_2",
                                    "radius": "2xl",
                                },
                            },
                            {
                                "id": "w2-card",
                                "block_id": "core/card",
                                "props": {
                                    "image": img1,
                                    "aspect_ratio": "21_9",
                                    "surface": "subtle",
                                    "hover_effect": "glow",
                                    "icon": "brand-spark",
                                    "reveal": "zoom_in",
                                    "reveal_delay": "100",
                                },
                            },
                        ],
                    }],
                }
                api_json(
                    ctx, "PUT", base, f"/api/admin/entries/page/{page_id}/builder",
                    doc, csrf, {"If-Match": f'"v{created["version"]}"'},
                )

                # 1. Studio IconPickerControl selects custom theme icon + saves draft
                page.goto(f"{base}/admin/#/studio/entry/page/{page_id}", wait_until="networkidle")
                sec_btn = page.locator('button[role="treeitem"][data-node-id="w2-sec"]')
                expect(sec_btn).to_be_visible()
                expand_sec = sec_btn.locator("..").locator('button[aria-expanded="false"]').first
                if expand_sec.count() > 0:
                    expand_sec.click()
                icon_item = page.locator('button[role="treeitem"][data-node-id="w2-icon-custom"]')
                expect(icon_item).to_be_visible()
                icon_item.dblclick()

                icon_ctrl = page.get_by_test_id("field-icon-icon")
                trigger = icon_ctrl.get_by_role("button", name="Choose icon")
                for phase in ("first", "repeat"):
                    start = time.perf_counter()
                    trigger.click()
                    expect(icon_ctrl.locator('button[aria-pressed]').first).to_be_visible()
                    checks[f"picker_{phase}_ms"] = str(round(1000 * (time.perf_counter() - start), 1))
                    icon_ctrl.locator("input[type=search]").press("Escape")
                    expect(trigger).to_be_focused()
                trigger.click()
                search_inp = icon_ctrl.locator('input[placeholder="Search core, theme and plugin icons…"]')
                expect(search_inp).to_be_visible()
                search_inp.fill("gio hang")
                expect(icon_ctrl.locator('button[aria-label*="shopping-cart"]')).to_be_visible()
                search_inp.fill("mail")
                expect(icon_ctrl.locator('button[aria-label^="mail ·"]')).to_have_count(1)
                icon_ctrl.locator('select').first.select_option("theme")
                icon_ctrl.locator('select').last.select_option("commerce")
                search_inp.fill("dong goi")
                spark_btn = icon_ctrl.locator('button[aria-label*="brand-spark"]')
                expect(spark_btn).to_be_visible()
                search_inp.fill("đóng gói")
                expect(spark_btn).to_be_visible()
                spark_btn.press("Enter")
                expect(trigger).to_be_focused()
                with page.expect_response(lambda r: r.request.method == "PUT" and "/builder" in r.url and r.status == 200):
                    page.get_by_test_id("studio-save-draft-btn").click()
                checks["studio_custom_theme_icon_picker_and_save"] = "PASS"

                # 2. Publish and verify public HTML across desktop (1440px) & narrow mobile (320px)
                cur = api_json(ctx, "GET", base, f"/api/admin/content-types/page/entries/{page_id}")
                api_json(
                    ctx, "POST", base, f"/api/admin/content-types/page/entries/{page_id}/publication",
                    {"status": "published"}, csrf, {"If-Match": f'"v{cur["version"]}"'},
                )
                for vp in ({"width": 1440, "height": 900}, {"width": 320, "height": 700}):
                    page.set_viewport_size(vp)
                    resp = page.goto(f"{base}/wave2-e2e", wait_until="networkidle")
                    assert resp and resp.status == 200
                    body_html = page.content()
                    expect(page.locator('[data-od-reveal="zoom_in"][data-od-reveal-delay="200"]').first).to_be_attached()
                    assert re.search(r"--od-tile-bg:\s*#fef3c7", body_html, re.IGNORECASE), "--od-tile-bg missing"
                    assert re.search(r"--od-slide-min-h:\s*320px", body_html), "--od-slide-min-h missing"
                    assert "--od-grid-gap,20px" in body_html or re.search(r"--od-grid-gap:\s*20px", body_html), "--od-grid-gap missing"
                    expect(page.locator('a[href="/brand-target"] svg').first).to_be_visible()
                    overflow = page.evaluate("() => document.documentElement.scrollWidth - window.innerWidth")
                    assert overflow <= 1, (vp, overflow)
                checks["public_wave2_render_and_responsive_320px"] = "PASS"

                # 3. Switch theme back -> public suppresses empty missing-icon link; Studio shows [? brand-spark]
                activate_theme(ctx, base, csrf, initial_theme_id)
                switched = ctx.request.get(f"{base}/wave2-e2e")
                assert switched.status == 200
                switched_text = switched.text()
                assert "/brand-target" not in switched_text, "empty wrapper link leaked after theme switch"
                checks["theme_switch_public_missing_icon_suppressed"] = "PASS"

                page.set_viewport_size({"width": 1440, "height": 960})
                page.goto(f"{base}/admin/#/studio/entry/page/{page_id}", wait_until="networkidle")
                expect(page.get_by_test_id("studio-builder-core")).to_be_visible(timeout=20000)
                frame = page.frame_locator("#canvas")
                expect(frame.get_by_text("[? brand-spark]").first).to_be_visible(timeout=15000)
                checks["theme_switch_studio_preview_placeholder"] = "PASS"

                activate_theme(ctx, base, csrf, "wave2-e2e-theme")
                restored = ctx.request.get(f"{base}/wave2-e2e")
                assert restored.status == 200 and "/brand-target" in restored.text()
                checks["theme_switch_back_restores_saved_icon"] = "PASS"

                csp_v = page.evaluate("() => window.__odCspV || []")
                assert not page_errors and not console_errors and not bad_urls and not csp_v, (
                    page_errors, console_errors, bad_urls, csp_v
                )
                checks["zero_browser_errors"] = "PASS"
            finally:
                browser.close()
        return {"ok": True, "checks": checks}
    finally:
        if proc is not None:
            stop_server(proc)
        shutil.rmtree(tmpdir, ignore_errors=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=resolve_default_binary())
    print(json.dumps(run_suite(parser.parse_args().binary), indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
