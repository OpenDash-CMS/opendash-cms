#!/usr/bin/env python3
"""Chrome Playwright E2E for OpenDash Commerce Blocks Polish (S01-S04)."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import json
import pathlib
import shutil
import tempfile

from playwright.sync_api import expect

from e2e_helpers import (  # noqa: E402
    admin_login,
    api_json,
    launch_chrome_or_chromium,
    launch_server,
    make_png,
    managed_playwright,
    stop_server,
)

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]


def default_binary() -> pathlib.Path:
    for candidate in (
        REPO_ROOT.parent.parent / "worktrees" / ".cargo-target-orion" / "debug" / "opendash",
        REPO_ROOT / "cms" / "target" / "debug" / "opendash",
        REPO_ROOT / "cms" / "target" / "release" / "opendash",
    ):
        if candidate.exists():
            return candidate
    return REPO_ROOT / "cms" / "target" / "debug" / "opendash"


def upload_png(ctx, base: str, csrf: str, name: str, seed: int) -> str:
    resp = ctx.request.post(
        f"{base}/api/admin/media",
        headers={
            "X-CSRF-Token": csrf,
            "Origin": base,
            "Content-Type": "image/png",
            "X-File-Name": name,
        },
        data=make_png(seed, 8, 8),
        timeout=20000,
    )
    assert resp.status == 201, (name, resp.status, resp.text()[:200])
    return resp.json()["id"]


def assert_zero_overflow(page, label: str, width: int) -> None:
    overflow = page.evaluate("document.documentElement.scrollWidth > window.innerWidth + 1")
    assert not overflow, f"Horizontal overflow on {label} at width={width}"


def verify_storefront(browser, base: str) -> dict[str, str]:
    page_errors: list[str] = []
    console_errors: list[str] = []
    failed_http: list[str] = []

    ctx = browser.new_context(viewport={"width": 1440, "height": 900})
    page = ctx.new_page()
    page.set_default_timeout(20000)
    page.on("pageerror", lambda err: page_errors.append(str(err)))
    page.on(
        "console",
        lambda msg: (
            console_errors.append(f"{msg.text} ({(msg.location or {}).get('url', '')})")
            if msg.type == "error" and not ((msg.location or {}).get("url", "").endswith("/favicon.ico"))
            else None
        ),
    )
    page.on(
        "response",
        lambda resp: (
            failed_http.append(f"{resp.status} {resp.request.method} {resp.url}")
            if resp.status >= 400 and not resp.url.endswith("/favicon.ico")
            else None
        ),
    )

    # 1. Shop filters, swatches, star pills, active-filter dedup & auto-sort.
    page.goto(f"{base}/shop?sort=price_asc", wait_until="domcontentloaded")
    assert_zero_overflow(page, "/shop", 1440)
    assert page.locator("[data-od-active-filters]").count() == 0, "Empty sort must hide active filters"
    expect(page.locator("[data-od-free-shipping]")).to_contain_text("500.000")

    expect(page.locator(".od-swatch-dot").first).to_be_visible()
    expect(page.locator(".od-swatch-img").first).to_be_visible()
    page.locator('label.od-swatch-chip:has([name="attr.color"][value="red"])').first.click()
    page.locator('label.od-star-pill:has([name="stars"][value="4"])').first.click()
    with page.expect_navigation():
        page.locator('[data-od-facets] button[type="submit"]').first.click()
    assert "attr.color=red" in page.url and "stars=4" in page.url
    assert page.locator(".od-active-filter-chip").count() == 2, (
        f"Expected exactly 2 humanized SSR chips (no JS duplicate), got {page.locator('.od-active-filter-chip').count()}"
    )

    # Auto-sort select triggers immediate navigation preserving active filters.
    with page.expect_navigation():
        page.locator('[data-od-auto-submit="1"] select[name="sort"]').select_option("price_desc")
    assert "sort=price_desc" in page.url and "attr.color=red" in page.url

    # 2. Mobile filter drawer at 390x844
    page.set_viewport_size({"width": 390, "height": 844})
    page.goto(f"{base}/shop", wait_until="domcontentloaded")
    assert_zero_overflow(page, "/shop-mobile", 390)
    open_btn = page.locator("[data-od-filter-drawer-open]").first
    expect(open_btn).to_be_visible()
    open_btn.click()
    dlg = page.locator("dialog[data-od-filter-drawer-dialog]").first
    expect(dlg).to_be_visible()
    page.keyboard.press("Escape")
    expect(dlg).to_be_hidden()

    # 3. Record PDP visits -> verify composable card, related slider, brand showcase, recently viewed, free shipping & flash sale.
    page.set_viewport_size({"width": 1440, "height": 900})
    page.goto(f"{base}/product/polish-cap", wait_until="domcontentloaded")
    page.goto(f"{base}/product/polish-tee", wait_until="domcontentloaded")

    page.goto(f"{base}/polish-showcase", wait_until="domcontentloaded")
    assert_zero_overflow(page, "/polish-showcase", 1440)
    expect(page.locator("[data-od-recently-viewed]")).to_be_visible()
    expect(page.locator("[data-od-recently-viewed]")).to_contain_text("Polish Cap")
    expect(page.locator("[data-od-flash-sale-block]")).to_contain_text("0/25")
    expect(page.locator("[data-od-flash-sale-block] time[data-od-countdown-end]").first).to_be_visible()
    expect(page.locator('a[href*="/product-brand/nike"]').first).to_be_visible()

    # Switch pill to Blue + increment qty + add to cart and check Free Shipping live progress!
    card = page.locator("[data-od-product-context]").first
    card.locator('[data-od-card-opt-idx="0"][data-od-card-opt-val="Blue"]').click()
    expect(card.locator("[data-od-card-price]")).to_contain_text("220.000")
    expect(card.locator("[data-od-card-compare]")).to_contain_text("250.000")
    card.locator('[data-od-qty-step="1"]').click()
    with page.expect_response(lambda r: r.url.endswith("/api/public/commerce/cart/items")) as add_res:
        card.locator('button[type="submit"]').click()
    assert add_res.value.status == 200
    expect(page.locator("[data-od-free-shipping] [data-od-fs-message]")).to_contain_text("60.000")

    page.set_viewport_size({"width": 390, "height": 844})
    assert_zero_overflow(page, "/polish-showcase-mobile", 390)

    assert not page_errors and not console_errors and not failed_http, (
        page_errors,
        console_errors,
        failed_http,
    )
    ctx.close()
    return {
        "desktop_and_mobile_polish_e2e": "PASS",
        "page_errors": "0",
        "console_errors": "0",
        "http_errors": "0",
    }


def run_suite(binary: pathlib.Path) -> dict:
    assert binary.exists(), f"Missing binary at {binary}"
    tmpdir = pathlib.Path(tempfile.mkdtemp(prefix="od-polish-e2e-")).resolve()
    proc = None
    try:
        site_root = tmpdir / "site"
        site_root.mkdir(parents=True, exist_ok=True)
        proc, base = launch_server(binary, site_root)
        with managed_playwright() as pw:
            browser = launch_chrome_or_chromium(pw)
            admin_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
            api_json(admin_ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Polish-E2E-2026!"}, expected=201)
            csrf = admin_login(admin_ctx, base, "admin", "Polish-E2E-2026!", cms_locale="en")
            api_json(admin_ctx, "POST", base, "/api/admin/commerce/toggle", {"enabled": True}, csrf)

            cfg = api_json(admin_ctx, "GET", base, "/api/admin/commerce/settings")
            settings = cfg["settings"]
            settings["currency"] = {
                "code": "VND", "symbol": "₫", "symbol_position": "after",
                "decimal_digits": 0, "thousand_sep": ".", "decimal_sep": ",",
            }
            api_json(admin_ctx, "PUT", base, "/api/admin/commerce/settings", settings, csrf, extra={"If-Match": f'"v{cfg["version"]}"'})
            api_json(admin_ctx, "PUT", base, "/api/admin/commerce/shipping-zones", {
                "zones": [{
                    "name": "VN", "countries": ["VN", "*"], "active": True,
                    "rates": [
                        {"label": "Std", "kind": "flat", "amount_minor": 30000, "min_subtotal_minor": 0, "min_weight_grams": 0, "max_weight_grams": None, "active": True},
                        {"label": "Free500k", "kind": "free_over_subtotal", "amount_minor": 0, "min_subtotal_minor": 500000, "min_weight_grams": 0, "max_weight_grams": None, "active": True},
                    ],
                }]
            }, csrf)

            sw_img = upload_png(admin_ctx, base, csrf, "red.png", 17)
            api_json(admin_ctx, "PUT", base, "/api/admin/commerce/attributes", {
                "code": "color", "kind": "variant", "filterable": True, "expected_version": 0,
                "labels": {"en": "Color", "vi": "Màu sắc"},
                "values": [
                    {"code": "red", "labels": {"en": "Red", "vi": "Đỏ"}, "color": "#FF0000", "image_id": sw_img},
                    {"code": "blue", "labels": {"en": "Blue", "vi": "Xanh"}, "color": "#0000FF", "image_id": None},
                ],
            }, csrf)

            cat_id = api_json(admin_ctx, "POST", base, "/api/admin/taxonomy/terms", {"kind": "product_cat", "name": "Tees", "slug": "tees"}, csrf, expected=201)["id"]
            brand_id = api_json(admin_ctx, "POST", base, "/api/admin/taxonomy/terms", {"kind": "product_brand", "name": "Nike", "slug": "nike"}, csrf, expected=201)["id"]
            tok = api_json(admin_ctx, "GET", base, "/api/admin/content-types/product/effective-editor-config")["schema_token"]

            tee = api_json(admin_ctx, "POST", base, "/api/admin/content-types/product/entries/composite", {
                "expected_schema_token": tok, "title": "Polish Tee", "slug": "polish-tee", "publication_status": "published",
                "term_ids": [cat_id, brand_id], "values": {},
                "commerce": {
                    "product_kind": "variable", "gallery_media_ids": [], "taxable": False, "requires_shipping": True, "weight_grams": 200,
                    "options": [{"name": "Color", "values": ["Red", "Blue"]}], "axes": {"1": "color"},
                    "variant_attributes": {"POL-R": {"color": "red"}, "POL-B": {"color": "blue"}},
                    "variants": [
                        {"sku": "POL-R", "title": "Red", "option1": "Red", "price_minor": 200000, "compare_at_minor": 300000, "track_inventory": True, "stock_qty": 20, "weight_grams": 200, "is_default": True},
                        {"sku": "POL-B", "title": "Blue", "option1": "Blue", "price_minor": 250000, "compare_at_minor": None, "track_inventory": True, "stock_qty": 20, "weight_grams": 200, "is_default": False},
                    ],
                },
            }, csrf, expected=201)
            tee_eid = tee["entry"]["id"]
            var_r = tee["commerce"]["variants"][0]["id"]
            var_b = tee["commerce"]["variants"][1]["id"]

            api_json(admin_ctx, "POST", base, "/api/admin/content-types/product/entries/composite", {
                "expected_schema_token": tok, "title": "Polish Cap", "slug": "polish-cap", "publication_status": "published",
                "term_ids": [cat_id], "values": {},
                "commerce": {
                    "product_kind": "simple", "gallery_media_ids": [], "taxable": False, "requires_shipping": True, "weight_grams": 150,
                    "options": [],
                    "variants": [{"sku": "CAP-1", "title": "Default", "price_minor": 120000, "track_inventory": True, "stock_qty": 10, "weight_grams": 150, "is_default": True}],
                },
            }, csrf, expected=201)

            # Rate review? No needed; star radio submits & filters cleanly on /shop.
            api_json(admin_ctx, "POST", base, "/api/admin/commerce/flash-sales", {
                "name": "Polish Flash", "slug": "polish-flash", "starts_at": "2025-01-01T00:00:00Z", "ends_at": "2030-12-31T23:59:59Z",
                "status": "active", "priority": 5,
                "items": [
                    {"variant_id": var_r, "sale_price_minor": 180000, "quota_total": 10, "position": 1},
                    {"variant_id": var_b, "sale_price_minor": 220000, "quota_total": 15, "position": 2},
                ],
            }, csrf, expected=201)

            shop_target = {"kind": "archive", "content_type": "product"}
            doc_snap = api_json(admin_ctx, "GET", base, "/api/admin/studio/template-document?target=archive:type:product")
            shop_doc = {
                "schema_version": 1,
                "blocks": [{
                    "id": "sh-sec", "block_id": "core/section", "props": {"tag": "section", "content_width": "boxed"},
                    "children": [
                        {"id": "sh-fs", "block_id": "core/free-shipping-progress", "props": {"threshold_mode": "auto"}},
                        {"id": "sh-filters", "block_id": "core/product-filters", "props": {"label": "Filters", "mobile_drawer": True}},
                        {"id": "sh-active", "block_id": "core/product-active-filters", "props": {"label": "Active"}},
                        {"id": "sh-sort", "block_id": "core/product-sort", "props": {"auto_submit": True}},
                        {"id": "sh-grid", "block_id": "core/product-list", "props": {"query_mode": "main_catalog", "limit": 12}},
                    ],
                }],
            }
            cand = api_json(admin_ctx, "POST", base, "/api/admin/studio/preview", {"target": shop_target, "document": shop_doc}, csrf)
            api_json(admin_ctx, "PUT", base, "/api/admin/template-overrides", {
                "target": shop_target, "region_key": "main",
                "source_token": doc_snap["source_token"], "candidate_token": cand["candidate_token"], "document": shop_doc,
            }, csrf, expected=201)

            pg = api_json(admin_ctx, "POST", base, "/api/admin/content-types/page/entries", {"title": "Polish Showcase", "slug": "polish-showcase", "values": {}}, csrf, expected=201)
            pid = pg.get("entry", {}).get("id") or pg["id"]
            showcase_doc = {
                "schema_version": 1,
                "blocks": [{
                    "id": "sc-sec", "block_id": "core/section", "props": {"tag": "section", "content_width": "boxed"},
                    "children": [
                        {"id": "sc-fs-ship", "block_id": "core/free-shipping-progress", "props": {"threshold_mode": "auto"}},
                        {
                            "id": "sc-list", "block_id": "core/product-list", "props": {"query_mode": "manual", "include_ids": [tee_eid]},
                            "children": [{
                                "id": "sc-card", "block_id": "core/product-card",
                                "children": [
                                    {"id": "card-hd", "block_id": "core/heading", "props": {"level": "h3", "text": "Tee"}},
                                    {"id": "card-var", "block_id": "core/product-variants", "props": {"display_style": "pills", "show_swatches": True}},
                                    {"id": "card-qty", "block_id": "core/product-quantity"},
                                    {"id": "card-prc", "block_id": "core/product-price"},
                                    {"id": "card-cta", "block_id": "core/product-add-to-cart", "props": {"show_buy_now": True}},
                                ],
                            }],
                        },
                        {"id": "sc-rel", "block_id": "core/related-products", "props": {"source_mode": "specific", "product_id": tee_eid, "layout": "slider", "limit": 4}},
                        {"id": "sc-brands", "block_id": "core/product-categories", "props": {"taxonomy": "product_brand", "query_mode": "dynamic", "limit": 6}},
                        {"id": "sc-rv", "block_id": "core/recently-viewed-products", "props": {"title": "Recently Viewed", "layout": "grid", "limit": 6}},
                        {"id": "sc-fs", "block_id": "core/flash-sale", "props": {"campaign_slug": "polish-flash", "limit": 6, "show_countdown": True, "show_quota_bar": True}},
                    ],
                }],
            }
            api_json(admin_ctx, "PUT", base, f"/api/admin/entries/page/{pid}/builder", showcase_doc, csrf, extra={"If-Match": '"v1"'})
            api_json(admin_ctx, "POST", base, f"/api/admin/content-types/page/entries/{pid}/publication", {"status": "published"}, csrf, extra={"If-Match": '"v2"'})

            res = verify_storefront(browser, base)
            admin_ctx.close()
            browser.close()
            return res
    finally:
        if proc is not None:
            stop_server(proc)
        shutil.rmtree(tmpdir, ignore_errors=True)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, default=default_binary())
    args = parser.parse_args()
    print(json.dumps(run_suite(args.binary), indent=2))


if __name__ == "__main__":
    main()
