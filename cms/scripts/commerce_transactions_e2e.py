"""Transaction layout probes on the disposable commerce_theme_baseline site."""

import json
from remote_website_builder_e2e import mcp_call, mint_preset_token

ROUTES = {
    "cart": "cart-items cart-coupon cart-summary",
    "checkout": "checkout-contact checkout-address shipping-methods payment-methods checkout-summary checkout-submit",
    "order-received": "order-confirmation",
    "order-lookup": "order-tracking",
    "account": "customer-account customer-addresses",
    "account-orders": "customer-orders customer-downloads",
    "download-claim": "customer-downloads",
}
PATHS = {
    "account-orders": "account/orders",
    "order-lookup": "orders/lookup",
    "download-claim": "downloads/claim",
}


def document(route, reverse):
    nodes = [dict(id=k, block_id="core/" + k) for k in ROUTES[route].split()]
    if reverse:
        nodes.reverse()
    if route == "checkout":
        nodes = [dict(id="form", block_id="core/checkout-form", children=nodes)]
    return dict(schema_version=1, blocks=nodes)


def legacy_fixture(site, slug, files):
    for entry in files:
        target = site / "themes" / slug / entry["path"]
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(entry["content"], encoding="utf-8")


def install(ctx, base, binary, site, matrix=True, browser=None):
    token = mint_preset_token(binary, site, "layouts", "full_stack_developer")

    def tool(name, /, **params):
        err, result = mcp_call(ctx, base, token, name, params)
        assert not err, (name, str(result)[:300])
        return result

    catalog = ctx.request.get(
        base + "/api/v1/blocks", headers={"Authorization": "Bearer " + token}
    ).json()["items"]
    expected = {"core/" + k for names in ROUTES.values() for k in names.split()}
    expected.update(
        ["core/product-field", "core/commerce-condition", "core/checkout-form"]
    )
    assert not expected - {b["block_id"] for b in catalog}
    for reverse, slug in enumerate(["shop-alpha", "shop-beta"]):
        tool("fork_theme", source_slug="opendash-storefront", new_slug=slug, name=slug)
        files = [
            dict(
                path=f"templates/commerce/{r}.json",
                content=json.dumps(document(r, reverse)),
            )
            for r in ROUTES
        ]
        # Rehearse an upgrade from pre-existing disk files on the disposable site.
        if matrix:
            legacy_fixture(site, slug, files)
            tool("reload_theme", slug=slug)
        for name, args in [
            ("write_theme_file", files[0]),
            ("delete_theme_file", {"path": files[0]["path"]}),
            ("write_theme_files", {"files": [{"path":"templates/commerce/cart.html","content":"partial"}, files[0]]}),
        ]:
            err, detail = mcp_call(ctx, base, token, name, dict(slug=slug, **args))
            assert err and "commerce_layout_read_only" in str(detail), (name, str(detail)[:200])
        assert not (site / "themes" / slug / "templates/commerce/cart.html").exists()
        if matrix:
            for entry in files:
                data = tool("read_theme_file", slug=slug, path=entry["path"])
                assert not data["editable"] and data["content"] == entry["content"]
        tool("validate_theme", slug=slug)
        tool(
            "blueprint_apply",
            blueprint=dict(blueprint_version=1, theme={"activate": "folder:" + slug}),
            dry_run=False,
            mode="create_only",
        )
        if not matrix:
            return
        page = ctx.new_page()
        for route in ROUTES:
            for width, height in [(1440, 900), (768, 1024), (390, 844), (320, 640)]:
                page.set_viewport_size(dict(width=width, height=height))
                response = page.goto(base + "/" + PATHS.get(route, route))
                assert response.status == 200, (slug, route, response.status)
                assert "no-store" in response.headers.get("cache-control", ""), route
                assert page.evaluate(
                    "document.documentElement.scrollWidth<=innerWidth+1"
                ), (route, width)
                if route not in ("checkout", "account"):
                    assert page.locator("[data-od-component]").count(), (slug, route)
        page.close()
        if reverse:
            reverse_checkout(browser, base)
        print(
            "PASS", slug, "legacy readback, MCP write denial, 28 browser cells"
        )
    tool(
        "blueprint_apply",
        blueprint=dict(blueprint_version=1, theme={"activate": "folder:shop-alpha"}),
        dry_run=False,
        mode="create_only",
    )


def reverse_checkout(browser, base):
    """An independent mobile guest on the second layout, with rejected coupon."""
    session = browser.new_context(
        viewport={"width": 390, "height": 844}, has_touch=True
    )
    page = session.new_page()
    page.set_default_timeout(10000)
    page.goto(base + "/products/sample-1")
    with page.expect_response(lambda r: r.url.endswith("/cart/items")) as added:
        page.locator("[data-od-add-to-cart]").first.tap()
    assert added.value.ok
    page.goto(base + "/cart")
    page.locator('[data-od-coupon-form] input[name="code"]').fill("INVALID-SAMPLE")
    with page.expect_response(lambda r: r.url.endswith("/cart/coupon")) as rejected:
        page.locator("[data-od-coupon-form] button").tap()
    assert 400 <= rejected.value.status < 500
    page.goto(base + "/checkout")
    assert page.locator("[data-od-checkout-form]").count() == 1
    parts = page.locator("[data-od-component]").evaluate_all(
        "els=>els.map(e=>e.dataset.odComponent)"
    )
    assert parts[1:] == list(reversed(ROUTES["checkout"].split())), parts
    form = page.locator("[data-od-checkout-form]")
    for name, value in {
        "customer_name": "Sample",
        "customer_phone": "0901234567",
        "address_line1": "Sample",
        "city_or_province": "Sample",
    }.items():
        field = form.locator(f'input[name="{name}"]')
        if field.is_visible():
            field.fill(value)
    form.locator('[value="cod"]').check()
    form.locator("button[type=submit]").tap()
    page.wait_for_url("**/order-received**")
    assert "OD-" in page.locator(".od-commerce-order-received").inner_text()
    session.close()
    print("PASS mobile guest reverse layout checkout and invalid coupon")
