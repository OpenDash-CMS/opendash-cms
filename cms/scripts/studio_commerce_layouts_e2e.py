"""R11. Only called inside commerce_theme_baseline's temporary site."""
import json

from playwright.sync_api import expect
from commerce_transactions_e2e import ROUTES, document
from e2e_helpers import api_json, set_cms_locale


def verify(browser, admin, base, csrf, password):
    page = admin.new_page()
    page.set_default_timeout(12000)
    puts = []
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("request", lambda req: puts.append(req.url) if req.method == "PUT" and "/files/" in req.url else None)
    page.goto(base + "/admin/#/studio/templates", wait_until="networkidle")
    button = page.get_by_test_id
    button("studio-commerce-layouts").click()
    dialog = button("commerce-layouts")
    expect(button("layout-open-cart")).to_be_enabled()
    theme, locale = dialog.locator("p.font-mono").inner_text().split(" · ")
    endpoint = "/api/admin/themes/" + theme + "/files/templates/commerce/"
    shared = endpoint + "checkout.json"
    original = api_json(admin, "GET", base, shared)
    localized = endpoint + locale.strip().lower() + "/checkout.json"

    def save():
        button("layout-save").click()
        button("confirm-dialog-confirm").click()

    def back(discard=False):
        button("layout-back").click()
        if discard:
            button("confirm-dialog-confirm").click()
        expect(button("layout-open-cart")).to_be_enabled()

    # A second editor introduces a locale file. The original ETag still matches.
    button("layout-open-checkout").click()
    button("layout-down").click()
    api_json(admin, "PUT", base, localized, {"content": original["content"]}, csrf,
             {"If-None-Match": "*"}, expected=201)
    save()
    expect(dialog.get_by_role("alert").first).to_be_visible()
    assert not puts
    back(True)
    bad = document("checkout", False)
    bad["blocks"][0]["children"].pop()
    api_json(admin, "PUT", base, shared, {"content": json.dumps(bad)}, csrf,
             {"If-Match": original["etag"]}, expected=422)

    for route, parts in ROUTES.items():
        path = localized if route == "checkout" else endpoint + route + ".json"
        button("layout-open-" + route).click()
        expect(button("layout-save")).to_be_disabled()
        assert "0901234567" not in dialog.inner_text()
        assert not dialog.locator("form").count()
        if len(parts.split()) > 1:
            button("layout-down").click()
            button("layout-up").click()
            button("layout-down").click()
        else:
            expect(button("layout-down")).to_be_disabled()
        button("layout-wrap").click()
        button("layout-type").select_option("core/column")
        button("layout-undo").click()
        expect(button("layout-type")).to_have_value("core/stack")
        button("layout-redo").click()
        before = len(puts)
        save()
        expect(button("layout-status")).to_contain_text("Saved")
        assert len(puts) == before + 1
        assert 'core/column' in api_json(admin, "GET", base, path)["content"]
        back()
        button("layout-open-" + route).click()
        expect(button("layout-node-group-1")).to_be_visible()
        expect(button("layout-save")).to_be_disabled()
        back()
        print("PASS Studio round trip", route)
    assert api_json(admin, "GET", base, shared)["content"] == original["content"]

    button("layout-open-cart").click()
    button("layout-wrap").click()
    snapshot = api_json(admin, "GET", base, endpoint + "cart.json")
    other = snapshot["content"] + " "
    api_json(admin, "PUT", base, endpoint + "cart.json", {"content": other}, csrf,
             {"If-Match": snapshot["etag"]})
    save()
    expect(dialog).to_contain_text("changed elsewhere")
    expect(dialog.locator("details")).to_have_count(1)
    assert api_json(admin, "GET", base, endpoint + "cart.json")["content"] == other
    back(True)
    for status in [200, 503]:
        button("layout-open-account").click()
        button("layout-wrap").click()
        before = len(puts)
        page.route("**/api/admin/commerce/settings", lambda r: r.fulfill(status=status, json={"enabled": False}), times=1)
        save()
        expect(dialog.get_by_role("alert").first).to_be_visible()
        assert len(puts) == before
        back(True)
    # Quarantine on session expiry, reauthenticate and reread the same resource.
    button("layout-open-cart").click()
    button("layout-wrap").click()
    page.route("**/api/admin/commerce/settings", lambda r: r.fulfill(status=401, json={}), times=1)
    save()
    page.locator("#auth-username").fill("admin")
    page.locator("#auth-password").fill(password)
    page.locator("#auth-password").press("Enter")
    button("studio-commerce-layouts").click()
    button("layout-open-cart").click()
    expect(dialog).to_contain_text("Recovered your unsaved layout")
    back(True)
    assert not errors, errors
    page.close()
    print("PASS locale conflict, invalid PUT, stale ETag, disabled and unknown status, session recovery")
    public_checkout(browser, admin, base)
    new_session = browser.new_context()
    from e2e_helpers import admin_login
    token = admin_login(new_session, base, "admin", password)
    set_cms_locale(new_session, base, token, "vi")
    vi = new_session.new_page()
    vi.goto(base + "/admin/#/studio/templates")
    expect(vi.get_by_test_id("studio-commerce-layouts")).to_have_text("Bố cục cửa hàng")
    vi.get_by_test_id("studio-commerce-layouts").click()
    expect(vi.get_by_test_id("styles-open")).to_have_text("Giao diện cửa hàng")
    new_session.close()
    print("PASS Vietnamese Studio")


def public_checkout(browser, admin, base, composed=True, probe=None, shipping=0):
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
        page.goto(base + "/products/sample-" + str(product))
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
    print("PASS updated layouts, physical and digital totals, guest account and order tracking")
    return results
