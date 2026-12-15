#!/usr/bin/env python3
"""Chrome Playwright E2E for OpenDash Commerce Core (Settings -> Product -> Cart -> VietQR Checkout -> Orders -> Toggle)."""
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

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import admin_login, api_json, launch_server, make_png, stop_server  # noqa: E402
from commerce_phase2_e2e_steps import run_phase2_checks  # noqa: E402
from commerce_phase3_e2e_steps import run_phase3_checks  # noqa: E402

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]


def default_binary() -> pathlib.Path:
    debug_bin = REPO_ROOT / "cms" / "target" / "debug" / "opendash"
    release_bin = REPO_ROOT / "cms" / "target" / "release" / "opendash"
    return debug_bin if debug_bin.exists() else release_bin


def upload_test_media(ctx, base: str, csrf: str, png_bytes: bytes) -> str:
    resp = ctx.request.post(
        base + "/api/admin/media",
        headers={
            "X-CSRF-Token": csrf,
            "Origin": base,
            "Content-Type": "image/png",
            "X-File-Name": "tee.png",
        },
        data=png_bytes,
        timeout=20000,
    )
    assert resp.status == 201, (resp.status, resp.text()[:200])
    return resp.json()["id"]


def run_suite(binary: pathlib.Path, transactions=False) -> dict:
    assert binary.exists(), f"Missing opendash binary at {binary}"
    tmpdir = pathlib.Path(tempfile.mkdtemp(prefix="od-commerce-e2e-")).resolve()
    proc = None
    checks: dict[str, str] = {}
    try:
        site_root = tmpdir / "site"
        site_root.mkdir(parents=True, exist_ok=True)
        proc, base = launch_server(binary, site_root)
        assert not base.endswith(":18964"), "Refusing reserved port"

        with sync_playwright() as pw:
            browser = pw.chromium.launch(headless=True)
            admin_ctx = browser.new_context(viewport={"width": 1440, "height": 960})
            page = admin_ctx.new_page()
            page.set_default_timeout(20000)
            page_errors: list[str] = []
            console_errors: list[str] = []
            page.on("pageerror", lambda err: page_errors.append(str(err)))
            page.on("console", lambda msg: console_errors.append(msg.text) if msg.type == "error" else None)

            api_json(admin_ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Commerce-Admin-2026!"}, expected=201)
            csrf = admin_login(admin_ctx, base, "admin", "Commerce-Admin-2026!", cms_locale="en")
            _media_id = upload_test_media(admin_ctx, base, csrf, make_png(88, 8, 8))

            # 1. Admin Settings UI: enable Commerce, then configure VND + VietQR + Vietnam shipping zone in Store settings.
            page.goto(f"{base}/admin#/settings/commerce", wait_until="domcontentloaded")
            expect(page.get_by_test_id("commerce-module-settings-page")).to_be_visible()
            expect(page.get_by_test_id("commerce-status-badge")).to_have_text("Disabled")
            with page.expect_response(lambda r: r.url.endswith("/api/admin/commerce/toggle") and r.request.method == "POST") as tog:
                page.get_by_test_id("commerce-toggle-btn").click()
            assert tog.value.status == 200, tog.value.text()
            expect(page.get_by_test_id("commerce-status-badge")).to_have_text("Enabled")

            page.get_by_test_id("open-store-settings-btn").click()
            expect(page.get_by_test_id("commerce-settings-page")).to_be_visible()
            page.get_by_role("button", name="Preset: VND", exact=True).click()
            page.get_by_test_id("commerce-settings-tabs-payments").click()
            bank_cb = page.get_by_label("Enable Bank Transfer (VietQR)", exact=True)
            if not bank_cb.is_checked():
                bank_cb.check()
            page.get_by_test_id("settings-bank-bin").fill("970436")
            page.get_by_test_id("settings-bank-name").fill("Vietcombank")
            page.get_by_test_id("settings-account-number").fill("0123456789")
            page.get_by_test_id("settings-account-name").fill("CONG TY OPENDASH")
            page.get_by_test_id("commerce-settings-tabs-shipping").click()
            page.get_by_role("button", name="+ Add zone", exact=True).click()
            with page.expect_response(lambda r: r.url.endswith("/api/admin/commerce/shipping-zones") and r.request.method == "PUT") as z_res:
                page.get_by_test_id("commerce-settings-save").click()
            assert z_res.value.status == 200, z_res.value.text()
            checks["admin_enable_and_settings"] = "PASS"

            if transactions:
                from commerce_transactions_e2e import install
                remote = browser.new_context()
                install(remote, base, binary, site_root, matrix=False)
                remote.close()
                checks["remote_transaction_write_protection"] = "PASS"

            # 2. Admin Discounts UI: create WELCOME10 (10%).
            page.goto(f"{base}/admin#/commerce/discounts", wait_until="domcontentloaded")
            expect(page.get_by_test_id("commerce-discounts-page")).to_be_visible()
            page.get_by_test_id("discount-code-input").fill("WELCOME10")
            page.get_by_test_id("discount-kind-select").select_option("percentage")
            page.get_by_test_id("discount-value-input").fill("10")
            with page.expect_response(lambda r: r.url.endswith("/api/admin/commerce/discounts") and r.request.method == "POST") as d_res:
                page.get_by_test_id("discount-save-btn").click()
            assert d_res.value.status == 201, d_res.value.text()
            expect(page.get_by_test_id("commerce-discounts-page")).to_contain_text("WELCOME10")
            checks["admin_discount_welcome10"] = "PASS"

            # 3. Admin Product Editor UI: create variable product "Áo Thun OpenDash" (S / M), pick gallery, Publish.
            page.goto(f"{base}/admin#/cpt/product/new", wait_until="domcontentloaded")
            expect(page.locator("#entry-title-input")).to_be_visible()
            page.locator("#entry-title-input").fill("Áo Thun OpenDash")
            page.get_by_test_id("commerce-product-kind").select_option("variable")
            page.get_by_test_id("commerce-option-values-0").fill("S, M")
            page.get_by_test_id("commerce-option-values-0").blur()
            page.get_by_test_id("commerce-generate-variants").click()
            page.get_by_test_id("commerce-variant-sku-0").fill("OD-TEE-S")
            page.get_by_test_id("commerce-variant-price-0").fill("199000")
            page.get_by_test_id("commerce-variant-stock-0").fill("5")
            page.get_by_test_id("commerce-variant-sku-1").fill("OD-TEE-M")
            page.get_by_test_id("commerce-variant-price-1").fill("219000")
            page.get_by_test_id("commerce-variant-stock-1").fill("5")
            page.get_by_test_id("product-gallery-select-btn").click()
            dlg = page.get_by_role("dialog")
            expect(dlg).to_be_visible()
            dlg.get_by_role("listitem").first.locator("button").click()
            dlg.get_by_role("button", name=re.compile(r"Use \d+ selected file")).click()
            with page.expect_response(lambda r: r.url.endswith("/api/admin/content-types/product/entries/composite") and r.request.method == "POST") as p_res:
                page.get_by_test_id("publish-box-primary-action").click()
            assert p_res.value.status == 201, p_res.value.text()
            checks["admin_variable_product_publish"] = "PASS"

            # 4. Guest Storefront Context: /shop -> /product/... -> pick M -> Add to cart -> /cart coupon -> /checkout VietQR -> /order-received -> /orders/lookup.
            guest_ctx = browser.new_context(viewport={"width": 1280, "height": 900})
            guest = guest_ctx.new_page()
            guest.set_default_timeout(20000)
            guest.on("pageerror", lambda err: page_errors.append(str(err)))
            guest.on("console", lambda msg: console_errors.append(msg.text) if msg.type == "error" else None)

            guest.goto(f"{base}/shop", wait_until="domcontentloaded")
            expect(guest.locator("body")).to_contain_text("Áo Thun OpenDash")
            guest.get_by_role("link", name="Áo Thun OpenDash").first.click()
            guest.wait_for_url(re.compile(r"/product/.*"))
            guest.locator("[data-od-gallery-zoom]").click()
            lb = guest.locator("dialog[data-od-gallery-lightbox]")
            expect(lb).to_be_visible()
            lb.locator("[data-od-lb-close]").click()
            expect(lb).to_be_hidden()
            guest.locator('[data-od-opt-idx="0"][data-od-opt-val="M"]').click()
            with guest.expect_response(lambda r: r.url.endswith("/api/public/commerce/cart/items") and r.request.method == "POST") as c_res:
                guest.locator("[data-od-add-to-cart]").click()
            assert c_res.value.status == 200, c_res.value.text()
            trigger = guest.locator('[data-od-cart-trigger="drawer"]:visible' if transactions else '[data-od-floating-cart]').first
            expect(trigger).to_be_visible()
            trigger.click()
            drawer = guest.locator("dialog.od-cart-drawer")
            expect(drawer).to_be_visible()
            expect(drawer).to_contain_text("Áo Thun OpenDash")
            drawer.locator("[data-od-drawer-close]").click()
            expect(drawer).to_be_hidden()

            guest.goto(f"{base}/cart", wait_until="domcontentloaded")
            expect(guest.locator("[data-od-cart-page]")).to_contain_text("219.000")
            guest.evaluate("window.__odNoReloadSentinel = 1")
            with guest.expect_response(lambda r: "/api/public/commerce/cart/items/" in r.url and r.request.method == "PATCH") as inc_res:
                guest.locator('[data-od-cart-page] [data-od-cart-action="inc"]').first.click()
            assert inc_res.value.status == 200, inc_res.value.text()
            expect(guest.locator("[data-od-cart-page]")).to_contain_text("438.000")
            with guest.expect_response(lambda r: "/api/public/commerce/cart/items/" in r.url and r.request.method == "PATCH") as dec_res:
                guest.locator('[data-od-cart-page] [data-od-cart-action="dec"]').first.click()
            assert dec_res.value.status == 200, dec_res.value.text()
            expect(guest.locator("[data-od-cart-page]")).to_contain_text("219.000")
            guest.locator('[data-od-coupon-form] input[name="code"]').fill("WELCOME10")
            with guest.expect_response(lambda r: r.url.endswith("/api/public/commerce/cart/coupon") and r.request.method == "POST") as cp_res:
                guest.locator('[data-od-coupon-form] button[type="submit"]').click()
            assert cp_res.value.status == 200, cp_res.value.text()
            expect(guest.locator("[data-od-cart-page]")).to_contain_text("WELCOME10")
            assert guest.evaluate("window.__odNoReloadSentinel === 1"), "Cart AJAX action caused unexpected reload"

            guest.goto(f"{base}/checkout", wait_until="domcontentloaded")
            form = guest.locator("[data-od-checkout-form]")
            assert form.get_attribute("method") == "post"
            assert form.locator("[data-od-await-js]").count() == 0
            form.locator('input[name="customer_name"]').fill("Nguyen Van An")
            form.locator('input[name="customer_phone"]').fill("0901234567")
            form.locator('input[name="address_line1"]').fill("45 Hai Ba Trung")
            form.locator('input[name="city_or_province"]').fill("Ho Chi Minh")
            form.locator('input[name="payment_method"][value="bank_vietqr"]').check()
            form.locator('button[type="submit"]').click()
            guest.wait_for_url(re.compile(r"/order-received"))
            expect(guest.get_by_test_id("commerce-vietqr").locator("svg")).to_be_visible()
            ord_match = re.search(r"OD-\d{4}-\d{6}", guest.locator("body").inner_text())
            assert ord_match, "Expected OD-YYYY-NNNNNN order number on /order-received"
            order_number = ord_match.group(0)

            rec_cookies = {c["name"]: c for c in guest_ctx.cookies()}
            assert "od_receipt" in rec_cookies and rec_cookies["od_receipt"]["httpOnly"] is True, rec_cookies

            guest.goto(f"{base}/orders/lookup", wait_until="domcontentloaded")
            lform = guest.locator("[data-od-lookup-form]")
            lform.locator('input[name="order_number"]').fill(order_number)
            lform.locator('input[name="customer_phone"]').fill("0901234567")
            lform.locator('button[type="submit"]').click()
            expect(guest.locator("[data-od-lookup-result]")).to_contain_text(order_number)
            expect(guest.locator("[data-od-lookup-result]")).to_contain_text("***")
            assert "45 Hai Ba Trung" not in guest.locator("[data-od-lookup-result]").inner_text()
            checks["guest_storefront_checkout_vietqr_lookup"] = f"PASS ({order_number})"

            # 5. Admin Orders UI: Mark Paid -> Processing -> Shipped; Disable/Enable toggle preserves orders & hides /shop.
            page.goto(f"{base}/admin#/commerce/orders", wait_until="domcontentloaded")
            expect(page.get_by_test_id("commerce-orders-page")).to_contain_text(order_number)
            page.get_by_role("link", name=order_number, exact=True).click()
            expect(page.get_by_test_id("commerce-order-detail")).to_be_visible()
            with page.expect_response(lambda r: r.url.endswith("/payment") and r.request.method == "POST") as pay_res:
                page.get_by_test_id("order-mark-paid").click()
            assert pay_res.value.status == 200, pay_res.value.text()
            order_id = pay_res.value.json()["order"]["id"]

            page.get_by_test_id("order-fulfillment-select").select_option("processing")
            with page.expect_response(lambda r: r.url.endswith("/fulfillment") and r.request.method == "POST") as f1_res:
                page.get_by_test_id("order-fulfillment-submit").click()
            assert f1_res.value.status == 200, f1_res.value.text()

            page.get_by_test_id("order-fulfillment-select").select_option("shipped")
            page.get_by_test_id("order-tracking-number").fill("VN123456")
            with page.expect_response(lambda r: r.url.endswith("/fulfillment") and r.request.method == "POST") as f2_res:
                page.get_by_test_id("order-fulfillment-submit").click()
            assert f2_res.value.status == 200, f2_res.value.text()
            expect(page.get_by_test_id("commerce-order-detail")).to_contain_text("Payment: paid · Fulfillment: shipped")
            checks["admin_order_paid_and_shipped"] = "PASS"

            run_phase2_checks(page, guest, admin_ctx, base, csrf, order_id, order_number, checks)
            run_phase3_checks(page, guest, admin_ctx, site_root, base, csrf, checks)

            page.goto(f"{base}/admin#/settings/commerce", wait_until="domcontentloaded")
            page.get_by_test_id("commerce-toggle-btn").click()
            expect(page.get_by_test_id("commerce-status-badge")).to_have_text("Disabled")
            assert guest_ctx.request.get(f"{base}/shop").status == 404

            page.get_by_test_id("commerce-toggle-btn").click()
            expect(page.get_by_test_id("commerce-status-badge")).to_have_text("Enabled")
            assert guest_ctx.request.get(f"{base}/shop").status == 200
            page.goto(f"{base}/admin#/commerce/orders", wait_until="domcontentloaded")
            expect(page.get_by_test_id("commerce-orders-page")).to_contain_text(order_number)
            checks["toggle_off_404_and_on_preserve"] = "PASS"

            assert not page_errors and not console_errors, (page_errors, console_errors)
            checks["zero_browser_errors"] = "PASS"
            guest_ctx.close()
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
    parser.add_argument("--transactions", action="store_true")
    args = parser.parse_args()
    print(json.dumps(run_suite(args.binary, args.transactions), indent=2))


if __name__ == "__main__":
    main()
