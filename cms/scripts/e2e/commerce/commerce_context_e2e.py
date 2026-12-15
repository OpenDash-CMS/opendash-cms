"""S02 assertions, run through the S01 disposable shop."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

from playwright.sync_api import expect


def component_tree(pid):
    def node(key, suffix, **props):
        return {
            "block_id": "core/" + key,
            "id": "ctx-" + suffix + "-" + key,
            "props": props,
        }

    def card(suffix):
        return dict(
            node("product-card", suffix, source_mode="specific", product_id=pid),
            children=[
                node("product-" + kind, suffix)
                for kind in (
                    "gallery",
                    "price",
                    "rating",
                    "attributes",
                    "stock",
                    "quantity",
                    "variants",
                    "add-to-cart",
                )
            ]
            + [
                node(
                    "product-field",
                    suffix,
                    source="attribute",
                    attribute="missing",
                    fallback="Fallback <safe>",
                ),
                node(
                    "product-field",
                    suffix + "-color",
                    source="attribute",
                    attribute="color",
                ),
                node(
                    "product-field",
                    suffix + "-material",
                    source="attribute",
                    attribute="material",
                ),
                dict(
                    node("commerce-condition", suffix + "-sale", predicate="on_sale"),
                    children=[node("badge", suffix + "-sale", text="Offer")],
                ),
                dict(
                    node("commerce-condition", suffix, predicate="in_stock"),
                    children=[node("product-field", suffix + "-text", source="title")],
                ),
            ],
        )

    return [
        card("a"),
        card("b"),
        dict(node("product-list", "list", limit=4), children=[card("c")]),
        dict(
            node("commerce-condition", "customer", predicate="logged_in"),
            children=[node("badge", "customer", text="Customer branch")],
        ),
        dict(
            node("commerce-condition", "anonymous", predicate="logged_in", negate=True),
            children=[node("badge", "anonymous", text="Guest branch")],
        ),
    ]


def verify_context(browser, base, attributes=False):
    viewer = browser.new_context()
    anonymous = browser.new_context()
    login = viewer.new_page()
    login.goto(base + "/account")
    registration = login.locator("[data-od-customer-register]")
    registration.locator('[name="display_name"]').fill("Viewer")
    registration.locator('[name="email"]').fill("viewer@example.com")
    registration.locator('[name="password"]').fill("Only-Temporary-2026!")
    login.get_by_test_id("account-register-submit").click()
    expect(login.get_by_test_id("account-email")).to_have_text("viewer@example.com")
    for client, visible, hidden in [
        (viewer, "Customer branch", "Guest branch"),
        (anonymous, "Guest branch", "Customer branch"),
        (viewer, "Customer branch", "Guest branch"),
    ]:
        result = client.request.get(base + "/block-probe")
        assert visible in result.text() and hidden not in result.text(), visible
        assert "no-store" in result.headers.get("cache-control", "")
        assert "etag" not in result.headers
    viewer.close()
    anonymous.close()
    for js in (True, False):
        session = browser.new_context(java_script_enabled=js)
        page = session.new_page()
        page.set_default_timeout(7000)
        resp = page.goto(base + "/block-probe")
        assert "no-store" in resp.headers.get("cache-control", ""), resp.headers.get(
            "cache-control"
        )
        cards = page.locator("[data-od-product-context]")
        expect(cards).to_have_count(6)
        for width in (1440, 768, 390, 320):
            page.set_viewport_size({"width": width, "height": 844})
            assert cards.first.bounding_box()["width"] <= width
        first = cards.first
        expect(first.locator("[data-od-field-values]").first).to_have_text(
            "Fallback <safe>"
        )
        expect(first.locator("[data-od-condition=in_stock]")).to_be_visible()
        if attributes:
            expect(first.locator("[data-od-field-values]").nth(1)).to_have_text("red")
            expect(first.locator("[data-od-field-values]").nth(2)).to_have_text(
                "cotton"
            )
        expect(first.locator("[data-od-condition=on_sale]")).to_be_hidden()
        first.locator("select").select_option(index=1)
        if js and attributes:
            expect(first.locator("[data-od-field-values]").nth(1)).to_have_text("blue")
            expect(first.locator("[data-od-condition=on_sale]")).to_be_visible()
            expect(cards.nth(1).locator("[data-od-condition=on_sale]")).to_be_hidden()
        if js:
            expect(first.locator("[data-od-card-sku]")).to_have_text("S01-B")
            expect(cards.nth(1).locator("[data-od-card-sku]")).to_have_text("S01-0")
        with page.expect_response(
            lambda r: r.url.endswith("/cart/items") and r.request.method == "POST"
        ) as res:
            first.locator("button[type=submit]").click()
        assert res.value.status == (200 if js else 303), res.value.status
        if not js:
            page.wait_for_url(base + "/cart")
        cart = session.request.get(base + "/api/public/commerce/cart").json()
        assert len(cart["items"]) == 1 and cart["items"][0]["qty"] == 1
        session.close()
    print("PASS separate cards, list, responsive width, JS and native cart submission")
