#!/usr/bin/env python3
"""Isolated Playwright Chrome E2E for Block Field Sets Wave 1 (Studio vi + Storefront)."""
from __future__ import annotations

import argparse
import io
import json
import os
import pathlib
import platform
import shutil
import subprocess
import sys
import tempfile
import zipfile

from playwright.sync_api import expect, sync_playwright

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from e2e_helpers import admin_login, api_json, launch_server, make_png, set_cms_locale, stop_server  # noqa: E402

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
THEME_DIR = REPO_ROOT / "cms" / "examples" / "themes" / "opendash-storefront-theme"
EXE_NAME = "opendash.exe" if platform.system() == "Windows" else "opendash"


def resolve_default_binary() -> pathlib.Path:
    cands: list[pathlib.Path] = []
    if cargo_target := os.environ.get("CARGO_TARGET_DIR"):
        cands.append(pathlib.Path(cargo_target) / "debug" / EXE_NAME)
    cands.append(REPO_ROOT / "cms" / "target" / "debug" / EXE_NAME)
    for parent in (REPO_ROOT.parent, REPO_ROOT.parent.parent):
        cands.extend(p / "debug" / EXE_NAME for p in sorted(parent.glob(".cargo-target-*")))
    existing = [c for c in cands if c.is_file()]
    return max(existing, key=lambda c: c.stat().st_mtime) if existing else cands[0]


def zip_dir_bytes(src_dir: pathlib.Path) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for path in sorted(src_dir.rglob("*")):
            if path.is_file() and ".DS_Store" not in path.parts:
                zf.write(path, path.relative_to(src_dir).as_posix())
    return buf.getvalue()


def upload_and_activate_theme(ctx, base: str, csrf: str, zip_bytes: bytes) -> None:
    up = ctx.request.post(
        base + "/api/admin/themes",
        headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/zip"},
        data=zip_bytes,
        timeout=30000,
    )
    assert up.status == 201, (up.status, up.text()[:260])
    listing = api_json(ctx, "GET", base, "/api/admin/themes")
    ver = listing["active"]["selection_version"]
    api_json(
        ctx,
        "PUT",
        base,
        "/api/admin/themes/active",
        {"theme_id": "opendash-storefront"},
        csrf,
        {"If-Match": f'"theme-selection-{ver}"'},
    )


def seed_catalog_and_posts(ctx, base: str, csrf: str) -> dict[str, int]:
    jackets = api_json(
        ctx, "POST", base, "/api/admin/taxonomy/terms",
        {"kind": "product_cat", "name": "Jackets", "slug": "jackets", "parent_id": None},
        csrf, expected=201,
    )["id"]
    caps = api_json(
        ctx, "POST", base, "/api/admin/taxonomy/terms",
        {"kind": "product_cat", "name": "Caps", "slug": "caps", "parent_id": None},
        csrf, expected=201,
    )["id"]

    img_resp = ctx.request.post(
        base + "/api/admin/media",
        headers={"X-CSRF-Token": csrf, "Origin": base, "Content-Type": "image/png", "X-File-Name": "gear.png"},
        data=make_png(24, 96, 172),
        timeout=20000,
    )
    assert img_resp.status == 201, img_resp.text()
    media_id = img_resp.json()["id"]

    tok = api_json(ctx, "GET", base, "/api/admin/content-types/product/effective-editor-config")["schema_token"]
    for title, slug, sku, price, cmp_at, cat in [
        ("Alpine Shell", "alpine-shell", "ALP-1", 450000, 590000, jackets),
        ("Field Cap", "field-cap", "CAP-1", 120000, None, caps),
        ("Trail Flask", "trail-flask", "FLK-1", 180000, 220000, caps),
    ]:
        var = {
            "sku": sku,
            "title": "Default",
            "price_minor": price,
            "track_inventory": True,
            "stock_qty": 9,
            "weight_grams": 250,
            "is_default": True,
        }
        if cmp_at is not None:
            var["compare_at_minor"] = cmp_at
        api_json(
            ctx,
            "POST",
            base,
            "/api/admin/content-types/product/entries/composite",
            {
                "expected_schema_token": tok,
                "title": title,
                "slug": slug,
                "publication_status": "published",
                "term_ids": [cat],
                "values": {},
                "commerce": {
                    "product_kind": "simple",
                    "gallery_media_ids": [media_id],
                    "taxable": True,
                    "requires_shipping": True,
                    "weight_grams": 250,
                    "options": [],
                    "variants": [var],
                },
            },
            csrf,
            expected=201,
        )

    for title, slug in [("First Dispatch", "first-dispatch"), ("Second Dispatch", "second-dispatch")]:
        post = api_json(
            ctx, "POST", base, "/api/admin/content-types/post/entries",
            {"title": title, "slug": slug, "values": {}}, csrf, expected=201,
        )
        api_json(
            ctx, "POST", base, f"/api/admin/content-types/post/entries/{post['id']}/publication",
            {"status": "published"}, csrf, {"If-Match": f'"v{post["version"]}"'},
        )

    page = api_json(
        ctx, "POST", base, "/api/admin/content-types/page/entries",
        {"title": "Field Sets Wave 1 E2E", "slug": "wave1-fieldsets-e2e", "values": {}},
        csrf, expected=201,
    )
    doc = {
        "schema_version": 1,
        "blocks": [{
            "id": "w1-sec",
            "block_id": "core/section",
            "children": [
                {
                    "id": "w1-list",
                    "block_id": "core/list",
                    "props": {"type_key": "post", "sort": "title_asc", "pagination_mode": "none", "limit": 4},
                },
                {
                    "id": "w1-pl",
                    "block_id": "core/product-list",
                    "props": {
                        "layout": "grid",
                        "columns": {"desktop": 2, "tablet": 2, "mobile": 1},
                        "limit": 6,
                        "taxonomy_filter": {
                            "show_taxonomy_filter": True,
                            "filter_taxonomy": "product_cat",
                            "filter_all_label": "All Gear",
                        },
                    },
                },
                {
                    "id": "w1-drop",
                    "block_id": "opendash-storefront/featured-drop",
                    "props": {
                        "eyebrow": "Wave 1 Drop",
                        "heading": "Featured Drop E2E",
                        "query": {"query_mode": "dynamic", "on_sale_only": True, "limit": 4},
                        "cta_label": "Shop Now",
                        "cta_url": "/shop",
                    },
                },
            ],
        }],
    }
    api_json(
        ctx, "PUT", base, f"/api/admin/entries/page/{page['id']}/builder",
        doc, csrf, {"If-Match": f'"v{page["version"]}"'},
    )
    return {"page_id": page["id"], "jackets_id": jackets}


def run_suite(binary: pathlib.Path) -> dict:
    assert binary.is_file(), f"Missing opendash binary at {binary}"
    assert THEME_DIR.is_dir(), f"Missing storefront theme at {THEME_DIR}"
    tmpdir = pathlib.Path(tempfile.mkdtemp(prefix="wave1-fieldsets-e2e-")).resolve()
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
                bad_urls: list[str] = []
                page.on("pageerror", lambda err: page_errors.append(str(err)))
                page.on(
                    "console",
                    lambda msg: console_errors.append(msg.text)
                    if msg.type == "error" and not (msg.location or {}).get("url", "").endswith("/favicon.ico")
                    else None,
                )
                page.on(
                    "response",
                    lambda res: bad_urls.append(f"{res.status} {res.url}")
                    if res.status >= 400 and not res.url.endswith("/favicon.ico")
                    else None,
                )
                page.add_init_script(
                    "document.addEventListener('securitypolicyviolation', e => {"
                    " window.__odCspV = (window.__odCspV || []);"
                    " window.__odCspV.push(e.violatedDirective); });"
                )

                pw_admin = "Wave1-FieldSets-2026!"
                api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": pw_admin}, expected=201)
                csrf = admin_login(ctx, base, "admin", pw_admin, cms_locale="en")
                api_json(ctx, "POST", base, "/api/admin/commerce/toggle", {"enabled": True}, csrf)
                upload_and_activate_theme(ctx, base, csrf, zip_dir_bytes(THEME_DIR))
                seeded = seed_catalog_and_posts(ctx, base, csrf)
                set_cms_locale(ctx, base, csrf, "vi")

                # 1. Studio Inspector in Vietnamese: Field Set accordions, core/list loop-item prune, slider, custom block fallback.
                page.goto(f"{base}/admin/#/studio/entry/page/{seeded['page_id']}", wait_until="networkidle")
                sec_btn = page.locator('button[role="treeitem"][data-node-id="w1-sec"]')
                expect(sec_btn).to_be_visible()
                expand_sec = sec_btn.locator("..").locator('button[aria-expanded="false"]').first
                if expand_sec.count() > 0:
                    expand_sec.click()
                expect(page.locator('button[role="treeitem"][data-node-id="w1-list"]')).to_be_visible()

                page.locator('button[role="treeitem"][data-node-id="w1-list"]').dblclick()
                expect(page.get_by_text("Sắp xếp theo", exact=True)).to_be_visible()
                expect(page.get_by_text("Thanh lọc phân loại", exact=True)).to_be_visible()
                page.get_by_role("tab").nth(1).click()
                expect(page.get_by_text("Hiển thị thẻ bài viết", exact=True)).to_be_visible()
                expect(page.get_by_text("Khoảng cách", exact=True)).to_be_visible()

                page.get_by_test_id("studio-list-loop-toggle").click()
                expect(page.get_by_role("button", name="Danh sách /", exact=True)).to_be_visible()
                page.get_by_role("button", name="Danh sách /", exact=True).click()
                page.get_by_role("tab").nth(1).click()
                expect(page.get_by_text("Hiển thị thẻ bài viết", exact=True)).to_have_count(0)
                expect(page.get_by_text("Khoảng cách", exact=True)).to_be_visible()
                checks["studio_list_entry_card_display_pruned_vi"] = "PASS"

                page.get_by_test_id("studio-inline-back-btn").click()
                page.locator('button[role="treeitem"][data-node-id="w1-pl"]').dblclick()
                expect(page.get_by_text("Chỉ hàng đang giảm giá", exact=True)).to_be_visible()
                expect(page.get_by_text("Thanh lọc phân loại", exact=True)).to_be_visible()
                page.get_by_role("tab").nth(1).click()
                expect(page.get_by_text("Điều khiển trình trượt", exact=True)).to_have_count(0)
                page.locator('select:has(option[value="slider"])').select_option("slider")
                expect(page.get_by_text("Điều khiển trình trượt", exact=True)).to_be_visible()
                with page.expect_response(lambda r: r.request.method == "PUT" and "/builder" in r.url and r.status == 200):
                    page.get_by_role("button", name="Lưu bản nháp", exact=True).click()
                checks["studio_product_list_slider_vi"] = "PASS"

                page.get_by_test_id("studio-inline-back-btn").click()
                page.locator('button[role="treeitem"][data-node-id="w1-drop"]').dblclick()
                expect(page.get_by_text("Chỉ hàng đang giảm giá", exact=True)).to_be_visible()
                expect(page.get_by_text("Sắp xếp theo", exact=True)).to_be_visible()
                checks["studio_custom_block_core_l10n_fallback_vi"] = "PASS"

                cur_page = api_json(ctx, "GET", base, f"/api/admin/content-types/page/entries/{seeded['page_id']}")
                api_json(
                    ctx,
                    "POST",
                    base,
                    f"/api/admin/content-types/page/entries/{seeded['page_id']}/publication",
                    {"status": "published"},
                    csrf,
                    {"If-Match": f'"v{cur_page["version"]}"'},
                )

                # 2. Public storefront render: slider dots, taxonomy filters, featured-drop od_products(), and zero overflow on desktop + 320px.
                for vp in ({"width": 1440, "height": 900}, {"width": 320, "height": 700}):
                    page.set_viewport_size(vp)
                    page.goto(f"{base}/wave1-fieldsets-e2e", wait_until="networkidle")
                    expect(page.locator("[data-od-product-slider]")).to_be_visible()
                    expect(page.locator(".od-slider-dot").first).to_be_visible()
                    expect(page.locator("nav.od-archive-filters")).to_contain_text("All Gear")
                    expect(page.get_by_role("heading", name="Featured Drop E2E")).to_be_visible()
                    expect(page.locator("body")).to_contain_text("Alpine Shell")
                    expect(page.locator("body")).to_contain_text("First Dispatch")
                    overflow = page.evaluate("() => document.documentElement.scrollWidth - window.innerWidth")
                    assert overflow <= 1, (vp, overflow)

                page.locator(".od-slider-dot").nth(1).click() if page.locator(".od-slider-dot").count() > 1 else page.locator("[data-od-slider-next]").click()
                checks["public_slider_and_responsive_320px"] = "PASS"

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
