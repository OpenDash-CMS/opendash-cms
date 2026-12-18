#!/usr/bin/env python3
"""Chrome Playwright E2E for OpenDash Commerce Storefront UX, Navigation Parity & Product Media Unification."""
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
import re
import shutil
import sys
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


def upload_png(ctx, base: str, csrf: str, name: str, seed: int) -> tuple[str, str]:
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
    data = resp.json()
    rel = data.get("original_relative_path") or ""
    assert rel, f"Expected original_relative_path for {name}, got {data}"
    return data["id"], rel


def assert_zero_overflow(page, label: str, width: int) -> None:
    overflow = page.evaluate("document.documentElement.scrollWidth > window.innerWidth + 1")
    assert not overflow, f"Horizontal overflow on {label} at width={width}"


def verify_viewports_and_a11y(browser, base: str, order_number: str, theme: str, feat_url: str, var_m_url: str, simple_url: str, checks: dict[str, str]) -> None:
    page_errors: list[str] = []
    console_errors: list[str] = []
    failed_http: list[str] = []

    guest_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
    page = guest_ctx.new_page()
    page.set_default_timeout(20000)
    page.on("pageerror", lambda err: page_errors.append(str(err)))

    def on_console(msg) -> None:
        if msg.type != "error":
            return
        url = (msg.location or {}).get("url", "")
        if url.endswith("/favicon.ico") or url.endswith("/api/public/commerce/orders/lookup"):
            return
        console_errors.append(f"{msg.text} ({url})")

    def on_response(resp) -> None:
        if resp.status < 400:
            return
        if resp.url.endswith("/favicon.ico") or (
            resp.status == 404 and resp.url.endswith("/api/public/commerce/orders/lookup")
        ):
            return
        failed_http.append(f"{resp.status} {resp.request.method} {resp.url}")

    page.on("console", on_console)
    page.on("response", on_response)

    # 1. Media unification on /shop & /product/ao-thun-ux
    page.goto(f"{base}/shop", wait_until="domcontentloaded")
    assert_zero_overflow(page, f"{theme}/shop", 1440)
    first_src = page.locator("article.od-product-card img").first.get_attribute("src") or ""
    assert feat_url in first_src or simple_url in first_src, first_src

    page.goto(f"{base}/product/ao-thun-ux", wait_until="domcontentloaded")
    main_img = page.locator("[data-od-gallery-main]").first
    expect(main_img).to_be_visible()
    init_src = main_img.get_attribute("src") or ""
    assert feat_url in init_src, f"Expected featured image {feat_url} on initial load, got {init_src}"

    # Clicking variant M swaps to var_m; lightbox prepends active variant image.
    page.locator('[data-od-opt-idx="0"][data-od-opt-val="M"]').click()
    after_src = main_img.get_attribute("src") or ""
    assert var_m_url in after_src, f"Expected variant image {var_m_url} after click, got {after_src}"
    page.locator("[data-od-gallery-zoom]").first.click()
    lb = page.locator("dialog[data-od-gallery-lightbox]")
    expect(lb).to_be_visible()
    lb_src = lb.locator("[data-od-lb-img]").get_attribute("src") or ""
    assert var_m_url in lb_src, f"Expected lightbox to show active variant image {var_m_url}, got {lb_src}"
    lb.locator("[data-od-lb-close]").click()
    expect(lb).to_be_hidden()

    # Add two distinct items for /cart tests.
    with page.expect_response(lambda r: r.url.endswith("/api/public/commerce/cart/items")) as a1:
        page.locator("[data-od-add-to-cart]").first.click()
    assert a1.value.status == 200
    drawer = page.locator("dialog.od-cart-drawer")
    if drawer.is_visible():
        drawer.locator("[data-od-drawer-close]").click()

    page.goto(f"{base}/product/non-cotton", wait_until="domcontentloaded")
    with page.expect_response(lambda r: r.url.endswith("/api/public/commerce/cart/items")) as a2:
        page.locator("[data-od-add-to-cart]").first.click()
    assert a2.value.status == 200

    # 2. Taxonomy parity: blank form submit + search + clear-filters anchored on category
    page.goto(f"{base}/product-category/apparel", wait_until="domcontentloaded")
    expect(page.locator("[data-od-facets]")).to_be_visible()
    with page.expect_navigation():
        page.locator('[data-od-facets] button[type="submit"]').click()
    assert "/product-category/apparel" in page.url

    page.locator('[data-od-facets] input[name="q"]').fill("Ao Thun")
    with page.expect_navigation():
        page.locator('[data-od-facets] button[type="submit"]').click()
    expect(page.locator("body")).to_contain_text("Ao Thun UX")
    clear_href = page.locator('[data-od-facets] a[href]').first.get_attribute("href") or ""
    assert "/product-category/apparel" in clear_href, clear_href

    # Simulate BFCache pageshow badge refresh
    page.evaluate('window.dispatchEvent(new PageTransitionEvent("pageshow", { persisted: true }))')
    expect(page.locator("[data-od-cart-badge-count]").first).to_contain_text("2")

    # 3. /cart UX, 44px touch targets, canonical links, focus recovery & empty state
    page.goto(f"{base}/cart", wait_until="domcontentloaded")
    cart_root = page.locator("[data-od-cart-page]")
    expect(cart_root).to_have_attribute("data-cart-empty", "0")
    expect(cart_root.locator('label[for="od-cart-coupon-input"]')).to_be_attached()
    row_links = cart_root.locator("[data-od-cart-row] a[href*='/product/']")
    assert row_links.count() >= 2, "Expected canonical product links on cart rows"

    step_btns = cart_root.locator(".od-cart-step-btn, .od-cart-remove-btn")
    for idx in range(step_btns.count()):
        btn = step_btns.nth(idx)
        box = btn.bounding_box()
        assert box and box["width"] >= 43.5 and box["height"] >= 43.5, (idx, box)
        aria = btn.get_attribute("aria-label") or ""
        assert aria.strip(), f"Cart control #{idx} missing aria-label"

    # Focus recovery: removing 1st of 2 rows moves focus to surviving row control
    first_rem = cart_root.locator('[data-od-cart-row] .od-cart-remove-btn').first
    with page.expect_response(lambda r: "/api/public/commerce/cart/items/" in r.url and r.request.method == "DELETE") as rem1:
        first_rem.click()
    assert rem1.value.status == 200
    focused_in_row = page.evaluate("Boolean(document.activeElement && document.activeElement.closest('[data-od-cart-row]'))")
    assert focused_in_row, "Expected focus to recover into surviving cart row"

    # 4. /checkout localized shipping & country display names
    page.goto(f"{base}/checkout", wait_until="domcontentloaded")
    expect(page.locator("[data-od-shipping-rates]")).to_contain_text("Giao hàng tiêu chuẩn")
    vn_opt = page.locator('select[name="country_code"] option[value="VN"]').first
    assert (vn_opt.inner_text() or "").strip() == "Việt Nam"

    # Empty last item on /cart and check focus recovery + empty header shop-link suppression
    page.goto(f"{base}/cart", wait_until="domcontentloaded")
    last_rem = page.locator('[data-od-cart-row] .od-cart-remove-btn').first
    with page.expect_response(lambda r: "/api/public/commerce/cart/items/" in r.url and r.request.method == "DELETE") as rem2:
        last_rem.click()
    assert rem2.value.status == 200
    expect(cart_root).to_have_attribute("data-cart-empty", "1")
    empty_focused = page.evaluate("Boolean(document.activeElement && document.activeElement.hasAttribute('data-od-cart-empty-focus'))")
    assert empty_focused, "Expected focus on [data-od-cart-empty-focus] when cart becomes empty"
    if theme == "opendash-starter":
        expect(cart_root.locator('[data-od-commerce-subnav] [data-od-nav-item="shop"]')).to_be_hidden()

    # Custom-font & theme CSS-stress check on /product/ao-thun-ux -> re-add item & inspect /cart
    page.goto(f"{base}/shop", wait_until="domcontentloaded")
    with page.expect_response(lambda r: "/api/public/commerce/cart/items" in r.url):
        page.locator("[data-od-quick-add]").first.click()
    page.goto(f"{base}/cart", wait_until="domcontentloaded")
    natural_title_font = page.locator(".od-cart-item-title").first.evaluate("el => parseFloat(getComputedStyle(el).fontSize)")
    assert natural_title_font <= 24.0, f".od-cart-item-title bloated by theme h2: {natural_title_font}px"
    page.add_style_tag(content=":root { --od-token-font-body: Georgia, serif; } .ods-main h2, main h2, h2 { font-size: 48px; }")
    title_font = page.locator(".od-cart-item-title").first.evaluate("el => parseFloat(getComputedStyle(el).fontSize)")
    assert title_font <= 24.0, f".od-cart-item-title bloated under oversized theme h2: {title_font}px"

    # 5. /orders/lookup validation & zero-request empty guard
    lookup_requests = []
    page.on("request", lambda req: lookup_requests.append(req.url) if "/api/public/commerce/orders/lookup" in req.url else None)
    page.goto(f"{base}/orders/lookup", wait_until="domcontentloaded")
    page.locator('[data-od-lookup-form] button[type="submit"]').click()
    assert len(lookup_requests) == 0, "Empty /orders/lookup submit must not hit API"
    expect(page.locator("#od-lookup-order")).to_have_attribute("aria-invalid", "true")
    expect(page.locator("#od-lookup-order-error")).to_be_visible()

    page.locator("#od-lookup-order").fill(order_number)
    page.locator('[data-od-lookup-form] button[type="submit"]').click()
    assert len(lookup_requests) == 0, "Missing phone/token submit must not hit API"
    expect(page.locator("#od-lookup-group-error")).to_be_visible()

    page.locator("#od-lookup-phone").fill("0999999999")
    with page.expect_response(lambda r: "/api/public/commerce/orders/lookup" in r.url):
        page.locator('[data-od-lookup-form] button[type="submit"]').click()
    err_txt = page.locator("[data-od-lookup-server-error]").inner_text()
    assert err_txt.strip() and "order_not_found:" not in err_txt, err_txt

    page.locator("#od-lookup-phone").fill("0901234567")
    with page.expect_response(lambda r: "/api/public/commerce/orders/lookup" in r.url):
        page.locator('[data-od-lookup-form] button[type="submit"]').click()
    expect(page.locator("[data-od-lookup-result]")).to_contain_text(order_number)

    # 6. /account & /account/orders desktop & mobile views across 1440x900, 390x844, 320x640
    page.goto(f"{base}/account", wait_until="domcontentloaded")
    expect(page.locator('.od-account-nav [aria-current="page"]')).to_be_visible()
    assert page.locator('.od-account-nav a[href$="/account"]').count() == 0
    expect(page.locator("[data-od-customer-login]")).to_be_visible()
    expect(page.locator("[data-od-customer-register]")).to_be_visible()

    page.set_viewport_size({"width": 390, "height": 844})
    expect(page.locator('[data-od-auth-tab="login"]')).to_be_visible()
    expect(page.locator("[data-od-customer-login]")).to_be_visible()
    expect(page.locator("[data-od-customer-register]")).to_be_hidden()
    page.locator('[data-od-auth-tab="login"]').press("ArrowRight")
    expect(page.locator('[data-od-auth-tab="register"]')).to_be_focused()
    expect(page.locator('[data-od-auth-tab="register"]')).to_have_attribute("aria-selected", "true")
    expect(page.locator("[data-od-customer-register]")).to_be_visible()

    # Check step progress single row on /cart at 390x844 and zero overflow at 390x844 & 320x640
    for width, height in [(390, 844), (320, 640)]:
        page.set_viewport_size({"width": width, "height": height})
        for r in ("/shop", "/product-category/apparel", "/cart", "/checkout", "/orders/lookup", "/account", "/account/orders"):
            page.goto(f"{base}{r}", wait_until="domcontentloaded")
            assert_zero_overflow(page, f"{theme}{r}", width)
            if r == "/cart" and width == 390:
                tops = page.locator(".od-commerce-step").evaluate_all("els => els.map(e => Math.round(e.getBoundingClientRect().top))")
                assert len(tops) == 3 and (max(tops) - min(tops)) <= 4, f"Steps wrapped at 390px: {tops}"

    assert not page_errors and not console_errors and not failed_http, (
        theme,
        page_errors,
        console_errors,
        failed_http,
    )
    guest_ctx.close()
    checks[f"{theme}_ux_and_a11y"] = "PASS"


def run_suite(binary: pathlib.Path) -> dict:
    assert binary.exists(), f"Missing binary at {binary}"
    tmpdir = pathlib.Path(tempfile.mkdtemp(prefix="od-storefront-ux-")).resolve()
    proc = None
    checks: dict[str, str] = {}
    try:
        site_root = tmpdir / "site"
        site_root.mkdir(parents=True, exist_ok=True)
        proc, base = launch_server(binary, site_root)

        with managed_playwright() as pw:
            browser = launch_chrome_or_chromium(pw)
            admin_ctx = browser.new_context(viewport={"width": 1440, "height": 900})

            api_json(admin_ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Ux-Admin-2026!"}, expected=201)
            csrf = admin_login(admin_ctx, base, "admin", "Ux-Admin-2026!", cms_locale="en")
            api_json(admin_ctx, "POST", base, "/api/admin/commerce/toggle", {"enabled": True}, csrf)

            feat, feat_rel = upload_png(admin_ctx, base, csrf, "feat.png", 11)
            gal, _ = upload_png(admin_ctx, base, csrf, "gal.png", 22)
            var_m, var_m_rel = upload_png(admin_ctx, base, csrf, "var-m.png", 33)
            simple_img, simple_rel = upload_png(admin_ctx, base, csrf, "simple.png", 44)

            cat = api_json(admin_ctx, "POST", base, "/api/admin/taxonomy/terms", {"kind": "product_cat", "name": "Apparel", "slug": "apparel"}, csrf, expected=201)
            cat_id = cat["id"]
            tok = api_json(admin_ctx, "GET", base, "/api/admin/content-types/product/effective-editor-config")["schema_token"]

            api_json(admin_ctx, "POST", base, "/api/admin/content-types/product/entries/composite", {
                "expected_schema_token": tok,
                "title": "Ao Thun UX",
                "slug": "ao-thun-ux",
                "publication_status": "published",
                "term_ids": [cat_id],
                "values": {"featured_image": feat},
                "commerce": {
                    "product_kind": "variable",
                    "gallery_media_ids": [gal],
                    "taxable": False,
                    "requires_shipping": True,
                    "weight_grams": 200,
                    "options": [{"name": "Size", "values": ["S", "M"]}],
                    "variants": [
                        {"sku": "UX-S", "title": "S", "option1": "S", "price_minor": 150000, "track_inventory": True, "stock_qty": 10, "weight_grams": 200, "is_default": True},
                        {"sku": "UX-M", "title": "M", "option1": "M", "price_minor": 180000, "track_inventory": True, "stock_qty": 10, "weight_grams": 200, "image_media_id": var_m, "is_default": False},
                    ],
                },
            }, csrf, expected=201)

            s_prod = api_json(admin_ctx, "POST", base, "/api/admin/content-types/product/entries/composite", {
                "expected_schema_token": tok,
                "title": "Non Cotton",
                "slug": "non-cotton",
                "publication_status": "published",
                "term_ids": [cat_id],
                "values": {"featured_image": simple_img},
                "commerce": {
                    "product_kind": "simple",
                    "gallery_media_ids": [],
                    "taxable": False,
                    "requires_shipping": True,
                    "weight_grams": 120,
                    "options": [],
                    "variants": [{"sku": "UX-HAT", "title": "Default", "price_minor": 90000, "track_inventory": True, "stock_qty": 10, "weight_grams": 120, "is_default": True}],
                },
            }, csrf, expected=201)
            simple_vid = s_prod["commerce"]["variants"][0]["id"]

            # Seed one real order for /orders/lookup checks.
            buyer_ctx = browser.new_context()
            api_json(buyer_ctx, "POST", base, "/api/public/commerce/cart/items", {"variant_id": simple_vid, "qty": 1})
            ord_res = api_json(buyer_ctx, "POST", base, "/api/public/commerce/checkout", {
                "idempotency_key": "ux-e2e-seed-001",
                "customer_name": "Tran Van An",
                "customer_phone": "0901234567",
                "shipping_address": {"address_line1": "10 Nguyen Hue", "city_or_province": "HCMC", "country_code": "VN"},
                "payment_method": "cod",
                "locale": "vi",
            }, expected=201)
            order_number = ord_res["order_number"]
            buyer_ctx.close()

            verify_viewports_and_a11y(browser, base, order_number, "opendash-starter", f"/uploads/{feat_rel}", f"/uploads/{var_m_rel}", f"/uploads/{simple_rel}", checks)

            api_json(admin_ctx, "POST", base, "/api/admin/blueprint/apply", {
                "blueprint_version": 1,
                "theme": {"activate": "folder:opendash-storefront"},
            }, csrf)
            verify_viewports_and_a11y(browser, base, order_number, "opendash-storefront", f"/uploads/{feat_rel}", f"/uploads/{var_m_rel}", f"/uploads/{simple_rel}", checks)

            admin_ctx.close()
            browser.close()
    finally:
        if proc is not None:
            stop_server(proc)
        shutil.rmtree(tmpdir, ignore_errors=True)
    return checks


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, default=default_binary())
    args = parser.parse_args()
    print(json.dumps(run_suite(args.binary), indent=2))


if __name__ == "__main__":
    main()
