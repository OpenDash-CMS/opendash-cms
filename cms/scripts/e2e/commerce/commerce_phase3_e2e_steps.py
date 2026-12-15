"""Phase 3 Chrome Playwright E2E checks (VietQR Add-on IPN, Storefront Theme, Product Reviews, JSON-LD & Mobile Reflow)."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import hashlib
import hmac
import json
import pathlib
import re
import shutil

from playwright.sync_api import BrowserContext, Page, expect

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]


def _assert_no_horizontal_overflow(target: Page, label: str, width: int = 390) -> None:
    overflow = target.evaluate("document.documentElement.scrollWidth - window.innerWidth")
    assert overflow <= 0, f"Horizontal overflow {overflow}px detected on {label} at width={width}"


def _admin_post(admin_ctx: BrowserContext, base: str, csrf: str, path: str, body: dict | None = None) -> dict:
    headers = {"Origin": base, "X-CSRF-Token": csrf}
    if body is not None:
        headers["Content-Type"] = "application/json"
    res = admin_ctx.request.post(
        f"{base}{path}",
        headers=headers,
        data=json.dumps(body) if body is not None else None,
        timeout=20000,
    )
    assert 200 <= res.status < 300, (path, res.status, res.text()[:300])
    return res.json() if res.text() else {}


def run_phase3_checks(
    page: Page,
    guest: Page,
    admin_ctx: BrowserContext,
    site_root: pathlib.Path,
    base: str,
    csrf: str,
    checks: dict[str, str],
) -> None:
    # A. Install & enable official vietqr-webhook-plugin add-on + configure secret.
    plugin_dir = REPO_ROOT / "cms" / "examples" / "plugins" / "vietqr-webhook-plugin"
    _admin_post(admin_ctx, base, csrf, "/api/admin/plugins/create", {
        "slug": "vietqr-webhook-plugin",
        "name": "VietQR Auto Reconciliation Webhook",
    })
    files = []
    for rel in [
        "manifest.json",
        "plugin.js",
        "README.md",
        "languages/vietqr-webhook-plugin.pot",
        "languages/vietqr-webhook-plugin-vi.po",
    ]:
        files.append({"path": rel, "content": (plugin_dir / rel).read_text(encoding="utf-8")})
    _admin_post(admin_ctx, base, csrf, "/api/admin/plugins/vietqr-webhook-plugin/files/batch", {"files": files})
    _admin_post(admin_ctx, base, csrf, "/api/admin/plugins/vietqr-webhook-plugin/enable")

    secret = "e2e-vietqr-secret-2026"
    put_sec = admin_ctx.request.put(
        f"{base}/api/admin/plugins/vietqr-webhook-plugin/settings",
        headers={
            "Origin": base,
            "X-CSRF-Token": csrf,
            "If-Match": '"v1"',
            "Content-Type": "application/json",
        },
        data=json.dumps({"values": {"webhook_secret": secret}}),
        timeout=20000,
    )
    assert put_sec.status == 200, put_sec.text()

    # B. Signed-in buyer places bank_vietqr order -> signed IPN reconciles -> Admin shows paid & digital download unlocks.
    guest.goto(f"{base}/shop", wait_until="domcontentloaded")
    guest.get_by_role("link", name="Ebook OpenDash").first.click()
    guest.wait_for_url(re.compile(r"/product/.*"))
    with guest.expect_response(lambda r: r.url.endswith("/api/public/commerce/cart/items") and r.request.method == "POST") as add_res:
        guest.locator("[data-od-add-to-cart]").click()
    assert add_res.value.status == 200, add_res.value.text()

    guest.goto(f"{base}/checkout", wait_until="domcontentloaded")
    chk_form = guest.locator("[data-od-checkout-form]")
    chk_form.locator('input[name="payment_method"][value="bank_vietqr"]').check()
    chk_form.locator('button[type="submit"]').click()
    guest.wait_for_url(re.compile(r"/order-received"))
    ord_match = re.search(r"OD-\d{4}-\d{6}", guest.locator(".od-commerce-order-received").inner_text())
    assert ord_match, "Expected OD-YYYY-NNNNNN on /order-received"
    vqr_order_num = ord_match.group(0)

    ord_lookup = admin_ctx.request.get(f"{base}/api/admin/commerce/orders?q={vqr_order_num}")
    assert ord_lookup.status == 200, ord_lookup.text()
    vqr_ord = ord_lookup.json()["items"][0]
    vqr_order_id = vqr_ord["id"]
    total_minor = vqr_ord["total_minor"]

    raw_ipn = json.dumps({
        "transactionRef": "FT-E2E-3001",
        "amount": total_minor,
        "content": f"Thanh toan {vqr_order_num}",
    })
    sig = hmac.new(secret.encode("utf-8"), raw_ipn.encode("utf-8"), hashlib.sha256).hexdigest()
    ipn_res = admin_ctx.request.post(
        f"{base}/api/public/p/vietqr-webhook-plugin/ipn",
        headers={"Content-Type": "application/json", "x-webhook-signature": sig},
        data=raw_ipn,
        timeout=20000,
    )
    assert ipn_res.status == 200, (ipn_res.status, ipn_res.text())
    ipn_json = ipn_res.json()
    assert ipn_json["idempotent"] is False and ipn_json["payment_status"] == "paid", ipn_json

    page.goto(f"{base}/admin#/commerce/orders/{vqr_order_id}", wait_until="domcontentloaded")
    expect(page.get_by_test_id("commerce-order-detail")).to_contain_text("Payment: paid")

    guest.reload(wait_until="domcontentloaded")
    expect(guest.get_by_test_id("receipt-digital-downloads")).to_be_visible()
    expect(guest.locator("[data-od-download-grant]").first).to_be_enabled()
    checks["phase3_vietqr_webhook_ipn_and_unlock"] = "PASS"

    # C. Activate pre-installed built-in opendash-storefront via blueprint.
    _admin_post(admin_ctx, base, csrf, "/api/admin/blueprint/apply", {
        "blueprint_version": 1,
        "theme": {"activate": "folder:opendash-storefront"},
    })

    # D. Signed-in buyer tests Header Live Search, Quick Add Drawer, Star Picker, Review & Buy Now.
    guest.goto(f"{base}/shop", wait_until="domcontentloaded")
    search_input = guest.locator("[data-od-product-search-input]").first
    expect(search_input).to_be_visible()
    with guest.expect_response(lambda r: "/api/public/commerce/products" in r.url and r.request.method == "GET") as sr_res:
        search_input.fill("Ebook")
    assert sr_res.value.status == 200, sr_res.value.text()
    expect(guest.locator("[data-od-product-search-results]").first).to_contain_text("Ebook OpenDash")

    with guest.expect_response(lambda r: r.url.endswith("/api/public/commerce/cart/items") and r.request.method == "POST") as qa_res:
        guest.locator("[data-od-quick-add]").first.click()
    assert qa_res.value.status == 200, qa_res.value.text()
    qa_drawer = guest.locator("dialog.od-cart-drawer")
    expect(qa_drawer).to_be_visible()
    qa_drawer.locator("[data-od-drawer-close]").click()
    expect(qa_drawer).to_be_hidden()

    guest.get_by_role("link", name="Ebook OpenDash").first.click()
    guest.wait_for_url(re.compile(r"/product/.*"))
    product_url = guest.url
    rform = guest.locator("[data-od-review-form]")
    expect(rform).to_be_visible()
    rform.locator('[data-od-star-picker] [data-rating-val="4"]').click()
    expect(rform.locator('select[name="rating"]')).to_have_value("4")
    rform.locator('[data-od-star-picker] [data-rating-val="5"]').click()
    expect(rform.locator('select[name="rating"]')).to_have_value("5")
    rform.locator('input[name="author_name"]').fill("Buyer E2E")
    rform.locator('input[name="title"]').fill("Great guide")
    rform.locator('textarea[name="body"]').fill("Instant VietQR unlock worked smoothly.")
    with guest.expect_response(lambda r: "/reviews" in r.url and r.request.method == "POST") as rev_post:
        rform.locator('button[type="submit"]').click()
    assert rev_post.value.status == 201, rev_post.value.text()
    rev_id = rev_post.value.json()["review"]["id"]
    expect(guest.locator("[data-od-review-msg]")).not_to_be_empty()

    page.goto(f"{base}/admin#/commerce/reviews", wait_until="domcontentloaded")
    expect(page.get_by_test_id("commerce-reviews-page")).to_contain_text("Great guide")
    with page.expect_response(lambda r: r.url.endswith(f"/reviews/{rev_id}") and r.request.method == "PATCH") as app_res:
        page.get_by_test_id(f"review-approve-{rev_id}").click()
    assert app_res.value.status == 200, app_res.value.text()
    expect(page.get_by_test_id(f"review-approve-{rev_id}")).to_be_hidden()

    page.get_by_test_id(f"review-reply-open-{rev_id}").click()
    expect(page.get_by_test_id("commerce-review-reply-modal")).to_be_visible()
    page.get_by_test_id("review-reply-textarea").fill("Thank you for shopping with OpenDash!")
    with page.expect_response(lambda r: r.url.endswith(f"/reviews/{rev_id}") and r.request.method == "PATCH") as rep_res:
        page.get_by_test_id("review-reply-save").click()
    assert rep_res.value.status == 200, rep_res.value.text()
    expect(page.get_by_test_id("commerce-review-reply-modal")).to_be_hidden()

    guest.goto(product_url, wait_until="domcontentloaded")
    reviews_list = guest.locator("[data-od-reviews-list]")
    expect(reviews_list).to_contain_text("Great guide")
    expect(reviews_list).to_contain_text("Thank you for shopping with OpenDash!")
    expect(reviews_list).to_contain_text(re.compile(r"(Verified buyer|Đã mua hàng)"))
    ld_text = "\n".join(guest.locator('script[type="application/ld+json"]').all_inner_texts())
    assert "AggregateRating" in ld_text, ld_text
    assert "buyer.e2e@example.com" not in guest.content(), "PII email leaked on product page"
    with guest.expect_response(lambda r: r.url.endswith("/api/public/commerce/cart/items") and r.request.method == "POST") as bn_res:
        guest.locator("[data-od-buy-now]").click()
    assert bn_res.value.status == 200, bn_res.value.text()
    guest.wait_for_url(re.compile(r"/checkout"))
    checks["phase3_reviews_jsonld_and_storefront_theme"] = "PASS"

    # E. Multi-viewport zero horizontal overflow audit (1440x900, 390x844, 320x568) across Core Commerce & Storefront Theme.
    page.set_viewport_size({"width": 390, "height": 844})
    page.goto(f"{base}/admin#/commerce/reviews", wait_until="domcontentloaded")
    page.wait_for_timeout(200)
    _assert_no_horizontal_overflow(page, "admin#/commerce/reviews", 390)
    page.set_viewport_size({"width": 1440, "height": 960})

    for vw, vh in [(1440, 900), (390, 844), (320, 568)]:
        guest.set_viewport_size({"width": vw, "height": vh})
        for pub_url, lbl in [
            (f"{base}/", "storefront /"),
            (f"{base}/shop", "storefront /shop"),
            (product_url, "storefront product"),
            (f"{base}/cart", "storefront /cart"),
            (f"{base}/checkout", "storefront /checkout"),
            (f"{base}/orders/lookup", "storefront /orders/lookup"),
            (f"{base}/account", "storefront /account"),
        ]:
            guest.goto(pub_url, wait_until="domcontentloaded")
            _assert_no_horizontal_overflow(guest, f"{lbl}@{vw}x{vh}", vw)
    guest.set_viewport_size({"width": 1280, "height": 900})
    checks["phase3_mobile_zero_overflow"] = "PASS"
