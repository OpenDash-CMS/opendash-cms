"""Transaction HTML & embedded route probes on the disposable commerce_theme_baseline site."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import json
from playwright.sync_api import expect
from e2e_helpers import api_json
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


def verify_defaults(browser, base):
    context = browser.new_context()
    page = context.new_page()
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    for slug in ROUTES:
        for width in [1440, 1024, 390, 320]:
            page.set_viewport_size(dict(width=width, height=844))
            assert page.goto(base + "/" + PATHS.get(slug, slug)).status == 200
            expect(page.locator(f'[data-od-transaction="{slug}"]')).to_have_count(1)
            expect(page.locator("[data-od-component]")).to_have_count(0)
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth + 1"), (slug, width)
    assert not errors, errors
    page.goto(base + "/product/sample-4")
    with page.expect_response(lambda r: r.url.endswith("/cart/items")):
        page.locator("[data-od-add-to-cart]").first.click()
    page.route("**/opendash-commerce.js*", lambda r: r.abort())
    for url in ["/checkout", "/account", "/orders/lookup"]:
        page.goto(base + url)
        forms = page.locator("form[data-od-managed-form]")
        assert forms.count() and forms.evaluate_all("""forms => forms.every(f =>
            f.method === 'post' && !f.querySelector('input:enabled,button[type=submit]:enabled'))""")
        expect(page.locator("[data-od-js-required]").first).to_be_visible()
        page.keyboard.press("Enter")
        assert page.url == base + url
    context.close()
    print("PASS Core defaults at four widths, blocked JS forms")


def verify_quotes(page):
    # Control only shipping and submission responses, preserving the real form and handlers.
    page.evaluate("""() => {
      const original = window.fetch.bind(window);
      window.probes = {quotes: [], keys: [], reserves: 0};
      window.fetch = (url, options) => {
        if (url.endsWith('/shipping-quote')) return new Promise(resolve => {
          probes.quotes.push(rates => resolve(Response.json({rates})));
        });
        if (url.endsWith('/checkout/reserve')) {
          probes.reserves++;
          return Promise.resolve(Response.json({checkout_token: 'fake'}));
        }
        if (url.endsWith('/commerce/checkout')) {
          probes.keys.push(JSON.parse(options.body).idempotency_key);
          return Promise.resolve(Response.json({error: 'retry'}, {status: 409}));
        }
        return original(url, options);
      };
      const select = document.querySelector('[name=country_code]');
      select.dispatchEvent(new Event('change'));
      select.dispatchEvent(new Event('change'));
    }""")
    form = page.locator("[data-od-checkout-form]")
    submit = form.locator('button[type=submit]')
    expect(submit).to_be_disabled()
    form.evaluate("f=>f.dispatchEvent(new Event('submit',{cancelable:true}))")
    assert page.evaluate("probes.reserves") == 0
    page.evaluate("probes.quotes[1]([])")
    page.locator("[data-od-quote-retry]").click()
    page.evaluate("probes.quotes[2]([{rate_id:42,amount_minor:9,label:'Fresh'}])")
    expect(submit).to_be_enabled()
    page.evaluate("probes.quotes[0]([{rate_id:15,amount_minor:1,label:'Stale'}])")
    expect(form.locator("[data-od-shipping-rates]")).to_contain_text("Fresh")
    for attempt in (1, 2):
        form.evaluate("""f => { f.requestSubmit(); f.requestSubmit(); }""")
        expect(submit).to_be_enabled()
        keys = page.evaluate("probes.keys")
        assert page.evaluate("probes.reserves") == len(keys) == attempt and len(set(keys)) == 1
    page.reload()
    print("PASS stale quotes, empty quote, retry and duplicate submit")


def public_checkout(browser, admin, base, composed=False, probe=None, shipping=0):
    results = []
    def orders():
        return api_json(admin, "GET", base, "/api/admin/commerce/orders")["items"]

    for product in (1, 4):
        session = browser.new_context()
        page = session.new_page()
        page.set_default_timeout(12000)
        posted = []
        page.on("request", lambda req: posted.append(req.url)
                if req.method == "POST" and req.url.endswith("/api/public/commerce/checkout") else None)
        before = {o["order_number"] for o in orders()}
        page.goto(base + "/product/sample-" + str(product))
        with page.expect_response(lambda r: r.url.endswith("/cart/items")):
            page.locator("[data-od-add-to-cart]").first.click()
        page.goto(base + "/cart")
        for part in ROUTES["cart"].split() if composed else []:
            expect(page.locator('[data-od-component="' + part + '"]')).to_have_count(1)
        if probe:
            probe(page)
        with page.expect_response(lambda r: r.request.method == "PATCH"):
            page.locator('[data-od-cart-action="inc"]').first.click()
        page.goto(base + "/checkout")
        form = page.locator("[data-od-checkout-form]")
        expect(form).to_have_count(1)
        for part in ROUTES["checkout"].split() if composed else []:
            expect(form.locator('[data-od-component="' + part + '"]')).to_have_count(1)
        if probe:
            probe(page)
            assert not form.evaluate("el => el.checkValidity()")
            form.locator("button[type=submit]").click()
            assert not posted and before == {o["order_number"] for o in orders()}
        for k, v in dict(customer_name="Test", customer_phone="0901234567",
                         address_line1="Sample", city_or_province="Sample").items():
            field = form.locator('input[name="' + k + '"]')
            if field.is_visible():
                field.fill(v)
        form.locator('[value="cod"]').check()
        if product == 4 and not composed and probe:
            verify_quotes(page)
            for k, v in dict(customer_name="Test", customer_phone="0901234567",
                             address_line1="Sample", city_or_province="Sample").items():
                form.locator('input[name="' + k + '"]').fill(v)
            form.locator('[value="cod"]').check()
        form.evaluate("""el => {
            const input=document.createElement('input');
            input.name='total_minor'; input.value='1'; el.append(input);
            el.querySelectorAll('[data-od-rate-amount]').forEach(n=>n.dataset.odRateAmount='1');
        }""")
        form.locator("button[type=submit]").click()
        page.wait_for_url("**/order-received**")
        new = [o for o in orders() if o["order_number"] not in before]
        assert len(posted) == len(new) == 1
        order = new[0]
        results.append(tuple(order[k] for k in ("total_minor", "currency_code", "shipping_minor", "payment_method")))
        expected_shipping = 0 if product == 1 else shipping
        assert order["shipping_minor"] == expected_shipping, order["shipping_minor"]
        assert order["total_minor"] == 100000 + expected_shipping, order["total_minor"]
        expect(page.locator(".od-commerce-order-received")).to_contain_text(order["order_number"])
        page.goto(base + "/orders/lookup")
        lookup = page.locator("[data-od-lookup-form]")
        lookup.locator('[name="order_number"]').fill(order["order_number"])
        lookup.locator('[name="customer_phone"]').fill("0901234567")
        lookup.locator('button[type="submit"]').click()
        expect(page.locator("[data-od-lookup-result]")).to_contain_text(order["order_number"])
        expect(page.locator("[data-od-lookup-result]")).to_contain_text("***")
        page.goto(base + "/account")
        expect(page.locator("[data-od-auth-shell]")).to_be_visible()
        assert order["order_number"] not in page.locator("body").inner_text()
        session.close()
    print("PASS physical and digital totals, guest account and order tracking")
    return results


def install(ctx, base, binary, site, matrix=True, browser=None):
    token = mint_preset_token(binary, site, "layouts", "full_stack_developer")

    def tool(name, /, **params):
        err, result = mcp_call(ctx, base, token, name, params)
        assert not err, (name, str(result)[:300])
        return result

    bad_json = json.dumps({"schema_version": 1, "blocks": []})
    for idx, slug in enumerate(["shop-alpha", "shop-beta"]):
        tool("fork_theme", source_slug="opendash-storefront", new_slug=slug, name=slug)
        for name, args in [
            ("write_theme_file", {"path": "templates/commerce/cart.json", "content": bad_json}),
            ("write_theme_files", {"files": [{"path": "templates/commerce/cart.html", "content": "partial"}, {"path": "templates/commerce/cart.json", "content": bad_json}]}),
        ]:
            err, detail = mcp_call(ctx, base, token, name, dict(slug=slug, **args))
            assert err, (name, str(detail)[:200])
        assert not (site / "themes" / slug / "templates/commerce/cart.html").exists()
        if matrix and idx == 1:
            tool("write_theme_file", slug=slug, path="templates/commerce/cart.html", content='<section data-od-html-override="cart"><h1>Custom Cart</h1></section>')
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
                assert page.evaluate("document.documentElement.scrollWidth<=innerWidth+1"), (route, width)
                if idx == 1 and route == "cart":
                    assert page.locator('[data-od-html-override="cart"]').count() == 1
        page.close()
        if idx == 0:
            mobile_checkout(browser, base)
        print("PASS", slug, "JSON rejection, HTML override, 28 browser cells")
    tool(
        "blueprint_apply",
        blueprint=dict(blueprint_version=1, theme={"activate": "folder:shop-alpha"}),
        dry_run=False,
        mode="create_only",
    )


def mobile_checkout(browser, base):
    """An independent mobile guest checkout with rejected coupon."""
    session = browser.new_context(
        viewport={"width": 390, "height": 844}, has_touch=True
    )
    page = session.new_page()
    page.set_default_timeout(10000)
    page.goto(base + "/product/sample-1")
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
    print("PASS mobile guest checkout and invalid coupon")
