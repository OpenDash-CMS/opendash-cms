"""Phase 2 Chrome Playwright E2E checks (Overview SVG, Partial Refund, Print CSP, Digital Upload/Download, Account & Mobile Reflow)."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import json
import pathlib
import re

from playwright.sync_api import BrowserContext, Page, expect


def _assert_no_horizontal_overflow(target: Page, label: str) -> None:
    overflow = target.evaluate("document.documentElement.scrollWidth - window.innerWidth")
    assert overflow <= 0, f"Horizontal overflow {overflow}px detected on {label} at 390x844"


def run_phase2_checks(
    page: Page,
    guest: Page,
    admin_ctx: BrowserContext,
    base: str,
    csrf: str,
    order_id: int,
    order_number: str,
    checks: dict[str, str],
) -> None:
    # A. Admin Order Partial Refund modal + Print Invoice CSP check.
    page.get_by_test_id("order-open-refund-btn").click()
    expect(page.get_by_test_id("order-refund-modal")).to_be_visible()
    page.get_by_test_id("refund-amount-input").fill("10000")
    with page.expect_response(lambda r: r.url.endswith("/payment") and r.request.method == "POST") as ref_res:
        page.get_by_test_id("confirm-refund-btn").click()
    assert ref_res.value.status == 200, ref_res.value.text()
    expect(page.get_by_test_id("commerce-order-detail")).to_contain_text("Payment: partially_refunded")

    print_resp = admin_ctx.request.get(f"{base}/api/admin/commerce/orders/{order_id}/print?kind=invoice")
    assert print_resp.status == 200
    csp = print_resp.headers.get("content-security-policy", "")
    assert "script-src 'none'" in csp, csp
    assert order_number in print_resp.text()
    checks["phase2_partial_refund_and_print_csp"] = "PASS"

    # B. Overview SVG Revenue Chart + Inventory Ledger + Products List.
    page.goto(f"{base}/admin#/commerce/overview", wait_until="domcontentloaded")
    expect(page.get_by_test_id("commerce-overview-page")).to_be_visible()
    expect(page.get_by_test_id("overview-net-revenue")).to_be_visible()
    expect(page.get_by_test_id("overview-revenue-chart")).to_be_visible()
    page.goto(f"{base}/admin#/commerce/inventory", wait_until="domcontentloaded")
    expect(page.get_by_test_id("commerce-inventory-page")).to_be_visible()
    page.goto(f"{base}/admin#/commerce/products", wait_until="domcontentloaded")
    expect(page.get_by_test_id("commerce-products-page")).to_contain_text("Áo Thun OpenDash")
    checks["phase2_overview_svg_and_inventory"] = "PASS"

    # C. Digital product creation + binary BLOB upload in Admin Editor.
    digital_bytes = b"OpenDash Phase 2 Digital Ebook Payload\n"
    page.goto(f"{base}/admin#/cpt/product/new", wait_until="domcontentloaded")
    expect(page.locator("#entry-title-input")).to_be_visible()
    page.locator("#entry-title-input").fill("Ebook OpenDash")
    page.get_by_test_id("commerce-simple-price").fill("50000")
    page.get_by_test_id("product-data-tabs-inventory").click()
    page.get_by_test_id("commerce-simple-sku").fill("DIGI-E2E")
    page.get_by_test_id("commerce-simple-stock").fill("10")
    page.get_by_test_id("product-data-tabs-fulfillment").click()
    page.get_by_label("Requires shipping").uncheck()
    with page.expect_response(
        lambda r: r.url.endswith("/api/admin/content-types/product/entries/composite") and r.request.method == "POST"
    ) as d_res:
        page.get_by_test_id("publish-box-primary-action").click()
    assert d_res.value.status == 201, d_res.value.text()
    digi_entry_id = d_res.value.json()["entry"]["id"]

    page.goto(f"{base}/admin#/cpt/product/{digi_entry_id}/edit", wait_until="domcontentloaded")
    page.get_by_test_id("product-data-tabs-fulfillment").click()
    expect(page.get_by_test_id("digital-file-upload-input")).to_be_visible()
    with page.expect_response(
        lambda r: "/digital-files/upload" in r.url and r.request.method == "POST"
    ) as up_res:
        page.get_by_test_id("digital-file-upload-input").set_input_files(
            {"name": "ebook-guide.txt", "mimeType": "text/plain", "buffer": digital_bytes}
        )
    assert up_res.value.status == 201, up_res.value.text()
    expect(page.get_by_test_id("product-digital-downloads")).to_contain_text("ebook-guide.txt")
    checks["phase2_digital_upload"] = "PASS"

    for limit in (1, 3, None):
        path = f"/api/admin/commerce/products/{digi_entry_id}/digital-files/upload?title=Count{limit}"
        if limit:
            path += f"&max_downloads={limit}"
        upload = admin_ctx.request.post(
            base + path,
            headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "text/plain",
                     "X-File-Name": f"Document{limit}.txt"},
            data=digital_bytes,
        )
        assert upload.status == 201 and upload.json().get("max_downloads") == limit

    # D. Guest Account registration + Saved Address -> /shop filter -> /checkout prefill -> Paid Digital Download.
    guest.goto(f"{base}/account", wait_until="domcontentloaded")
    reg = guest.locator("[data-od-customer-register]")
    reg.locator('input[name="display_name"]').fill("Buyer E2E")
    reg.locator('input[name="email"]').fill("buyer.e2e@example.com")
    reg.locator('input[name="password"]').fill("Buyer-E2E-2026!")
    guest.get_by_test_id("account-register-submit").click()
    expect(guest.get_by_test_id("account-email")).to_have_text("buyer.e2e@example.com")

    af = guest.locator("[data-od-address-form]")
    af.locator('input[name="label"]').fill("Office")
    af.locator('input[name="phone"]').fill("0907778888")
    af.locator('input[name="address_line1"]').fill("100 Ham Nghi Saved")
    af.locator('input[name="city_or_province"]').fill("Ho Chi Minh")
    guest.get_by_test_id("save-address-btn").click()
    expect(guest.get_by_test_id("saved-addresses-list")).to_contain_text("100 Ham Nghi Saved")
    expect(guest.locator("[data-od-addr-msg]")).not_to_be_empty()
    for key, value in (("label", "Second"), ("phone", "0907778889"), ("address_line1", "Second address"),
                       ("city_or_province", "Ho Chi Minh")):
        af.locator(f'[name="{key}"]').fill(value)
    af.locator('[name="is_default"]').uncheck()
    guest.get_by_test_id("save-address-btn").click()
    second_address = guest.locator("[data-od-address-item]").filter(has_text="Second address")
    expect(second_address).to_have_count(1)
    second_address.locator("[data-od-addr-default]").click()
    expect(second_address.locator("[data-od-addr-default]")).to_have_count(0)
    first_address = guest.locator("[data-od-address-item]").filter(has_text="100 Ham Nghi Saved")
    first_address.locator("[data-od-addr-default]").click()
    expect(first_address.locator("[data-od-addr-default]")).to_have_count(0)
    second_address.locator("[data-od-addr-delete]").click()
    expect(second_address).to_have_count(0)
    expect(guest.get_by_test_id("saved-addresses-list")).to_contain_text("100 Ham Nghi Saved")

    guest.goto(f"{base}/shop?sort=price_asc&in_stock=1", wait_until="domcontentloaded")
    expect(guest.locator("body")).to_contain_text("Ebook OpenDash")
    guest.goto(f"{base}/shop?min_price=40000&max_price=60000", wait_until="domcontentloaded")
    expect(guest.locator("body")).to_contain_text("Ebook OpenDash")
    expect(guest.locator("body")).not_to_contain_text("Áo Thun OpenDash")
    guest.get_by_role("link", name="Ebook OpenDash").first.click()
    guest.wait_for_url(re.compile(r"/product/.*"))
    with guest.expect_response(lambda r: r.url.endswith("/api/public/commerce/cart/items") and r.request.method == "POST") as add_res:
        guest.locator("[data-od-add-to-cart]").click()
    assert add_res.value.status == 200, add_res.value.text()

    guest.goto(f"{base}/checkout", wait_until="domcontentloaded")
    chk_form = guest.locator("[data-od-checkout-form]")
    expect(chk_form.locator('input[name="address_line1"]')).to_have_value("100 Ham Nghi Saved")
    chk_form.locator('input[name="payment_method"][value="cod"]').check()
    chk_form.locator('button[type="submit"]').click()
    guest.wait_for_url(re.compile(r"/order-received"))
    ord_match = re.search(r"OD-\d{4}-\d{6}", guest.locator(".od-commerce-order-received").inner_text())
    assert ord_match, "Expected OD-YYYY-NNNNNN order number on /order-received"
    digi_order_num = ord_match.group(0)
    assert digi_order_num != order_number, digi_order_num
    ord_lookup = admin_ctx.request.get(f"{base}/api/admin/commerce/orders?q={digi_order_num}")
    assert ord_lookup.status == 200, ord_lookup.text()
    digi_order_id = ord_lookup.json()["items"][0]["id"]

    mark_res = admin_ctx.request.post(
        f"{base}/api/admin/commerce/orders/{digi_order_id}/payment",
        headers={
            "Origin": base,
            "X-CSRF-Token": csrf,
            "If-Match": '"v1"',
            "Content-Type": "application/json",
        },
        data=json.dumps({"action": "mark_paid"}),
    )
    assert mark_res.status == 200, mark_res.text()
    grants = mark_res.json()["digital_grants"]
    grant_id = grants[0]["id"]
    assert len(grants) == 4
    unlimited = verify_download_limits(guest, admin_ctx, base, digi_order_id, grants[1:], digital_bytes)

    guest.reload(wait_until="domcontentloaded")
    expect(guest.get_by_test_id("receipt-digital-downloads")).to_be_visible()
    with guest.expect_download() as dl_info:
        guest.locator(f'[data-od-download-grant="{grant_id}"]').click()
    downloaded = pathlib.Path(dl_info.value.path()).read_bytes()
    assert downloaded == digital_bytes, downloaded

    guest.goto(f"{base}/downloads/claim?grant={grant_id}", wait_until="domcontentloaded")
    claim = guest.get_by_test_id("claim-download-submit")
    expect(claim).to_be_visible()
    endpoint = f"{base}/api/public/commerce/downloads/{grant_id}"
    posts = []
    guest.on("request", lambda r: posts.append(r.method) if r.url == endpoint else None)
    with guest.expect_download() as dl:
        claim.evaluate("b => { b.click(); b.form.requestSubmit(); }")
    assert pathlib.Path(dl.value.path()).read_bytes() == digital_bytes
    assert posts == ["POST"]
    # A deliberate denial emits an HTTP console error. Keep the ordinary buyer's
    # zero-error assertion strict, and check every response on this negative path.
    denied_page = guest.context.new_page()
    failures = []
    denied_page.on("pageerror", lambda error: failures.append(str(error)))
    denied_page.on("response", lambda r: failures.append((r.url, r.status)) if r.status >= 400 else None)
    denied_page.goto(f"{base}/downloads/claim?grant={grant_id}&token=invalid-test-token")
    with denied_page.expect_response(endpoint) as denied:
        denied_page.get_by_test_id("claim-download-submit").click()
    assert denied.value.status == 404 and denied.value.request.method == "POST"
    expect(denied_page.locator("[data-od-download-msg]")).not_to_be_empty()
    assert failures == [(endpoint, 404)]
    denied_page.close()
    assert posts == ["POST"]
    guest.goto(f"{base}/account/orders?order={digi_order_num}", wait_until="domcontentloaded")
    expect(guest.get_by_test_id("account-order-detail")).to_contain_text(digi_order_num)

    # A second authenticated customer must not inherit the first customer's grants.
    other = guest.context.browser.new_context()
    try:
        second = other.new_page()
        second.goto(base + "/account")
        registration = second.locator("[data-od-customer-register]")
        registration.locator('[name="display_name"]').fill("Other Buyer")
        registration.locator('[name="email"]').fill("other.buyer@example.com")
        registration.locator('[name="password"]').fill("Other-Buyer-2026!")
        second.get_by_test_id("account-register-submit").click()
        expect(second.get_by_test_id("account-email")).to_have_text("other.buyer@example.com")
        expect(second.get_by_test_id("saved-addresses-list")).not_to_contain_text("100 Ham Nghi Saved")
        second.goto(f"{base}/account/orders?order={digi_order_num}")
        expect(second.locator("body")).not_to_contain_text(digi_order_num)
        expect(second.locator("[data-od-download-grant]")).to_have_count(0)
        me = other.request.get(base + "/api/customer/me").json()
        denied = other.request.post(
            f"{base}/api/public/commerce/downloads/{grant_id}",
            headers={"x-customer-csrf": me["csrf_token"], "Origin": base}, data={},
        )
        assert denied.status in (403, 404), denied.status
        checks["cross_customer_isolation"] = "PASS"
    finally:
        other.close()

    page.goto(f"{base}/admin#/commerce/customers", wait_until="domcontentloaded")
    expect(page.get_by_test_id("commerce-customers-page")).to_contain_text("buyer.e2e@example.com")

    # D2. Verify state-machine fulfillment dropdown & digital order shipping edit without street/city.
    page.goto(f"{base}/admin#/commerce/orders/{digi_order_id}", wait_until="domcontentloaded")
    expect(page.get_by_test_id("commerce-order-detail")).to_contain_text(digi_order_num)
    ful_options = page.get_by_test_id("order-fulfillment-select").locator("option").all_inner_texts()
    assert ful_options == ["Returned"], f"Unexpected allowed transitions for delivered order: {ful_options}"
    page.get_by_test_id("order-edit-shipping-btn").click()
    ship_modal = page.get_by_test_id("order-shipping-modal")
    expect(ship_modal).to_be_visible()
    ship_inputs = ship_modal.locator("input")
    ship_inputs.nth(4).fill("")
    ship_inputs.nth(5).fill("")
    with page.expect_response(lambda r: r.url.endswith("/shipping") and r.request.method == "PATCH") as dship_res:
        ship_modal.get_by_role("button", name="Save Changes").click()
    assert dship_res.value.status == 200, dship_res.value.text()
    expect(ship_modal).to_be_hidden()
    checks["phase2_account_prefill_and_digital_download"] = "PASS"

    # E. Mobile 390x844 zero horizontal overflow audit across Admin & Storefront.
    page.set_viewport_size({"width": 390, "height": 844})
    for admin_route in ["overview", "products", "inventory", "orders", "customers"]:
        page.goto(f"{base}/admin#/commerce/{admin_route}", wait_until="domcontentloaded")
        page.wait_for_timeout(200)
        _assert_no_horizontal_overflow(page, f"admin#/commerce/{admin_route}")
    page.set_viewport_size({"width": 1440, "height": 960})

    guest.set_viewport_size({"width": 390, "height": 844})
    for pub_route in ["/shop", "/cart", "/account", "/account/orders"]:
        guest.goto(f"{base}{pub_route}", wait_until="domcontentloaded")
        _assert_no_horizontal_overflow(guest, pub_route)
    guest.set_viewport_size({"width": 1280, "height": 900})
    checks["phase2_mobile_zero_overflow"] = "PASS"

    verify_profile_retry(guest, base)
    verify_refund_revocation(page, guest, admin_ctx, base, digi_order_id, unlimited)
    checks["profile_retry_and_download_limits"] = "PASS"


def download_count(admin_ctx, base, order_id, grant_id):
    detail = admin_ctx.request.get(f"{base}/api/admin/commerce/orders/{order_id}").json()
    return next(g["download_count"] for g in detail["digital_grants"] if g["id"] == grant_id)


def verify_download_limits(guest, admin_ctx, base, order_id, grants, payload):
    by_limit = {g.get("max_downloads"): g["id"] for g in grants}
    assert set(by_limit) == {1, 3, None}
    for limit, grant_id in by_limit.items():
        probe = guest.context.new_page()
        endpoint = f"{base}/api/public/commerce/downloads/{grant_id}"
        probe.goto(f"{base}/downloads/claim?grant={grant_id}")
        assert download_count(admin_ctx, base, order_id, grant_id) == 0
        claim = probe.get_by_test_id("claim-download-submit")
        for i in range(limit or 5):
            with probe.expect_download() as dl:
                claim.click()
            assert pathlib.Path(dl.value.path()).read_bytes() == payload
            assert download_count(admin_ctx, base, order_id, grant_id) == i + 1
        if limit:
            with probe.expect_response(endpoint) as denial:
                claim.click()
            assert denial.value.status == 403
            assert download_count(admin_ctx, base, order_id, grant_id) == limit
        probe.close()
    return by_limit[None]


def verify_profile_retry(guest, base):
    probe = guest.context.new_page()
    probe.goto(base + "/account")
    profile = probe.locator("[data-od-profile-form]")
    display = profile.locator("input[name=display_name]")
    display.fill("Profile Test")

    def fail_patch(route):
        if route.request.method == "PATCH":
            route.abort()
        else:
            route.continue_()

    probe.route("**/api/customer/me", fail_patch)
    profile.locator("button").click()
    expect(profile.locator("[data-od-profile-msg]")).not_to_be_empty()
    expect(display).to_have_value("Profile Test")
    probe.unroute("**/api/customer/me", fail_patch)
    with probe.expect_response(lambda r: r.request.method == "PATCH") as ok:
        profile.locator("button").click()
    assert ok.value.ok
    expect(profile.locator("[data-od-profile-msg]")).to_have_text(profile.get_attribute("data-saved-text"))
    probe.reload()
    expect(display).to_have_value("Profile Test")
    probe.close()


def verify_refund_revocation(page, guest, admin_ctx, base, order_id, grant_id):
    page.goto(f"{base}/admin#/commerce/orders/{order_id}", wait_until="networkidle")
    page.get_by_test_id("order-open-refund-btn").click()
    page.get_by_test_id("refund-amount-input").fill("50000")
    with page.expect_response(lambda r: r.url.endswith("/payment") and r.request.method == "POST") as refund:
        page.get_by_test_id("confirm-refund-btn").click()
    assert refund.value.status == 200
    grants = refund.value.json()["digital_grants"]
    assert grants and all(g["revoked"] for g in grants)
    probe = guest.context.new_page()
    old = download_count(admin_ctx, base, order_id, grant_id)
    probe.goto(f"{base}/downloads/claim?grant={grant_id}")
    with probe.expect_response(f"{base}/api/public/commerce/downloads/{grant_id}") as blocked:
        probe.get_by_test_id("claim-download-submit").click()
    assert blocked.value.status == 403
    assert download_count(admin_ctx, base, order_id, grant_id) == old
    probe.close()
