"""R12. Run only from commerce_theme_baseline on disposable site roots."""
import io
import json
import pathlib
import secrets
import tempfile
import zipfile

from playwright.sync_api import expect
from commerce_phase3_e2e_steps import _admin_post
from commerce_transactions_e2e import ROUTES, document, legacy_fixture
from e2e_helpers import admin_login, api_json, launch_server, stop_server
from remote_website_builder_e2e import mcp_call, mint_preset_token
from commerce_compatibility_e2e import public_checkout
from studio_template_regions_e2e import activate

KEYS = ("primary", "primary-text", "surface", "text", "button", "card")
PALETTES = {
    "style-ocean": ("#16324F", "#FFFFFF", "#F4F7FA", "#182635", "0px", "4px"),
    "style-clay": ("#7C2D12", "#FFF7ED", "#FFF1DC", "#431407", "18px", "24px"),
}


def manifest(theme):
    return "/api/admin/themes/" + theme + "/files/theme.json"


def studio(page, base):
    page.goto(base + "/admin/#/appearance/themes?tab=options", wait_until="networkidle")
    button = page.get_by_test_id
    expect(button("styles-save")).to_be_disabled()
    return button


def edit(admin, base, theme, palette):
    page = admin.new_page()
    page.set_viewport_size({"width": 390, "height": 844})
    page.set_default_timeout(12000)
    puts = []
    page.on("request", lambda r: puts.append(r.url) if r.method == "PUT" and "/files/" in r.url else None)
    button = studio(page, base)
    for key, value in zip(KEYS, palette):
        button("store-style-" + key).fill(value.removesuffix("px"))
    button("style-reset-button").click()
    expect(button("store-style-primary")).to_have_value(palette[0])
    button("store-style-button").fill(palette[4][:-2])
    expect(button("style-sample")).to_have_css("border-radius", palette[5])
    assert button("store-styles").evaluate("el=>el.scrollWidth<=el.clientWidth+1")
    assert not puts
    button("styles-save").click()
    button("confirm-dialog-confirm").click()
    expect(button("styles-status")).to_contain_text("Saved store styles")
    assert puts == [base + manifest(theme)], puts
    page.close()
    print("PASS Studio save", theme)


def readback(admin, base, theme, palette):
    raw = api_json(admin, "GET", base, manifest(theme))
    data = json.loads(raw["content"])
    tokens = data["design_tokens"]
    assert data["theme_id"] == theme
    assert tuple(tokens["colors" if k in KEYS[:4] else "radii"][k] for k in KEYS) == palette
    return raw


def card_page(admin, base, csrf):
    product = api_json(admin, "GET", base, "/api/public/commerce/products?q=Sample%204")["items"][0]
    entry = api_json(admin, "POST", base, "/api/admin/content-types/page/entries",
                     dict(title="Store sample", slug="store-sample", values={}), csrf, expected=201)
    eid = entry.get("entry", entry)["id"]
    card = dict(id="sample", block_id="core/product-card",
                props=dict(source_mode="specific", product_id=product.get("entry_id", product.get("id"))),
                children=[dict(id=k, block_id="core/product-" + k) for k in ("price", "add-to-cart")])
    api_json(admin, "PUT", base, f"/api/admin/entries/page/{eid}/builder",
             dict(schema_version=1, blocks=[card]), csrf, {"If-Match": '"v1"'})
    api_json(admin, "POST", base, f"/api/admin/content-types/page/entries/{eid}/publication",
             {"status": "published"}, csrf, {"If-Match": '"v2"'})


def measure(page, palette, card=False):
    panel, action = ("[data-od-product-context]", "[data-od-product-context] button[type=submit]") if card else (
        "[data-od-commerce-panel]", "[data-od-commerce-action]")
    for width in (390, 1280):
        page.set_viewport_size(dict(width=width, height=850))
        for selector, indexes in [(panel, (2, 3, 5)), (action, (0, 1, 4))]:
            node = page.locator(selector)
            expect(node).to_have_count(1)
            for prop, index in zip(("background-color", "color", "border-radius"), indexes):
                value = palette[index]
                if value.startswith("#"):
                    value = "rgb" + str(tuple(bytes.fromhex(value[1:])))
                expect(node).to_have_css(prop, value)


def check_card(browser, base, palette):
    page = browser.new_page()
    page.goto(base + "/store-sample")
    measure(page, palette, True)
    page.close()


def independent_forms(admin, base, theme):
    """Add one ordinary option to the synthetic theme without changing the package."""
    page = admin.new_page()
    page.set_default_timeout(12000)
    revision = {"theme_id": theme, "version": 1, "values": {"tagline": "Initial"},
                "fields": [{"key": "tagline", "type": "text", "label": "Test tagline"}]}

    def options(route):
        if route.request.method == "PUT":
            revision.update(version=2, values=route.request.post_data_json["values"])
        route.fulfill(json=revision)

    page.route(f"**/api/themes/{theme}/options*", options)
    button = studio(page, base)
    options_form = button("theme-options-form")
    tagline = options_form.locator("input").first
    tagline.fill("Unsaved text")
    primary = button("store-style-primary")
    primary.fill("#123458")
    button("styles-save").click()
    button("confirm-dialog-confirm").click()
    expect(button("styles-status")).to_contain_text("Saved store styles")
    expect(tagline).to_have_value("Unsaved text")
    assert revision["version"] == 1
    primary.fill("#ABC123")
    with page.expect_response(lambda r: r.request.method == "PUT" and "/options" in r.url):
        options_form.get_by_role("button", name="Save settings").click()
    expect(primary).to_have_value("#ABC123")
    expect(button("styles-save")).to_be_enabled()
    assert revision["values"]["tagline"] == "Unsaved text"
    page.locator("#themes-workspace-tab-installed").click()
    button("unsaved-leave-dialog-confirm").click()
    page.locator("#themes-workspace-tab-options").click()
    expect(primary).to_have_value("#123458")
    page.close()
    print("PASS independent theme options and styles, explicit discard")


def recover(browser, base, password, theme):
    admin = browser.new_context()
    csrf = admin_login(admin, base, "admin", password, cms_locale="en")
    page = admin.new_page()
    page.set_default_timeout(12000)
    button = studio(page, base)
    target = base + manifest(theme)
    settings = "**/api/admin/commerce/settings"
    writes = []
    page.on("request", lambda r: writes.append(r.url) if r.method == "PUT" and r.url == target else None)

    def save():
        button("styles-save").click()
        button("confirm-dialog-confirm").click()

    def reload():
        button("styles-reload").click()
        button("confirm-dialog-confirm").click()
        expect(button("styles-save")).to_be_disabled()
        expect(button("store-styles").locator("details")).to_have_count(0)

    button("store-style-primary").fill("#234567")
    page.locator("#themes-workspace-tab-installed").click()
    button("unsaved-leave-dialog-cancel").click()
    expect(button("store-style-primary")).to_have_value("#234567")
    snap = api_json(admin, "GET", base, manifest(theme))
    other = snap["content"] + " "
    api_json(admin, "PUT", base, manifest(theme), {"content": other}, csrf, {"If-Match": snap["etag"]})
    save()
    expect(button("store-style-panel")).to_contain_text("changed elsewhere")
    assert not writes and api_json(admin, "GET", base, manifest(theme))["content"] == other
    reload()
    button("store-style-primary").fill("#123456")
    page.route(settings, lambda r: r.fulfill(status=401, json={}), times=1)
    save()
    page.locator("#auth-username").fill("admin")
    page.locator("#auth-password").fill(password)
    page.locator("#auth-password").press("Enter")
    expect(button("styles-status")).to_contain_text("Recovered")
    expect(button("store-style-primary")).to_have_value("#123456")
    page.route(settings, lambda r: r.fulfill(json={"enabled": False}), times=1)
    save()
    expect(button("store-style-panel")).to_contain_text("no longer editable")
    assert not writes
    reload()
    for status in (409, 412, 423):
        button("store-style-primary").fill("#234567")
        page.route(target, lambda r: r.fulfill(status=status, json={"message": "Rejected"}), times=1)
        save()
        expect(button("store-style-panel").get_by_role("alert").first).to_be_visible()
        expect(button("store-style-primary")).to_have_value("#234567")
        expect(button("styles-save")).to_be_disabled()
        reload()
    assert len(writes) == 3
    writes.clear()
    button("store-style-primary").fill("#234567")
    page.route(target, lambda r: r.fulfill(status=422, json={"message": "Invalid"}), times=1)
    save()
    expect(button("store-style-panel").get_by_role("alert").first).to_be_visible()
    expect(button("styles-save")).to_be_enabled()
    page.route(target, lambda r: r.continue_() if r.request.method == "PUT" else r.abort(), times=2)
    save()
    expect(button("styles-check")).to_be_enabled()
    expect(button("styles-save")).to_be_disabled()
    button("styles-check").click()
    expect(button("styles-status")).to_contain_text("Saved store styles")
    assert len(writes) == 2
    button("store-style-primary").fill("#112244")
    page.route(settings, lambda r: r.fulfill(json={"enabled": False}))
    page.route(settings, lambda r: r.continue_(), times=1)
    save()
    expect(button("styles-status")).to_contain_text("inactive")
    assert len(writes) == 3
    admin.close()
    print("PASS styles conflict, 401, 409, 412, 422, 423, disabled before/after, lost readback, no duplicate save")


def budget(admin, base, theme, token):
    url = base + "/api/v1/design-tokens"
    headers = {"Authorization": "Bearer " + token}

    def put(values):
        version = admin.request.get(url, headers=headers).json()["version"]
        res = admin.request.put(url, data={"tokens": values},
                                headers={**headers, "If-Match": f'"v{version}"'})
        assert res.ok, res.text()

    path = manifest(theme)
    old = api_json(admin, "GET", base, path)
    put({"colors": {"primary": "#111111", "unique": "#012345"}})
    return old, put


def check_budget(browser, admin, base, csrf, theme, token):
    old, put = budget(admin, base, theme, token)
    path = manifest(theme)
    data = json.loads(old["content"])
    tokens = data["design_tokens"]
    page = browser.new_page()
    page.goto(base + "/store-sample")
    expect(page.locator("[data-od-product-context] button[type=submit]")).to_have_css("background-color", "rgb(17, 17, 17)")
    page.close()
    for i in range(999 - sum(map(len, tokens.values()))):
        tokens["colors"]["extra-" + str(i)] = "#123456"
    saved = api_json(admin, "PUT", base, path, {"content": json.dumps(data)}, csrf, {"If-Match": old["etag"]})
    tokens["colors"]["one-more"] = "#123456"
    res = api_json(admin, "PUT", base, path, {"content": json.dumps(data)}, csrf,
                   {"If-Match": saved["etag"]}, expected=422)
    assert "merged_token_limit" in str(res)
    assert api_json(admin, "GET", base, path)["etag"] == saved["etag"]
    api_json(admin, "PUT", base, path, {"content": old["content"]}, csrf, {"If-Match": saved["etag"]})
    put({})
    check_card(browser, base, PALETTES[theme])
    print("PASS override, combined budget 1000/1001, conditional restore and reset")


def clean_install(browser, binary, site, theme, bp):
    package = io.BytesIO()
    folder = site / "themes" / theme
    assert (folder / "theme.json").is_file(), folder
    with zipfile.ZipFile(package, "w", zipfile.ZIP_DEFLATED) as archive:
        for f in folder.rglob("*"):
            if f.is_file() and not f.is_symlink() and not f.name.startswith("."):
                archive.write(f, f.relative_to(folder))
    with tempfile.TemporaryDirectory() as tmp:
        proc, base = launch_server(binary, pathlib.Path(tmp))
        admin = browser.new_context()
        try:
            password = secrets.token_hex(16) + "Aa3!"
            api_json(admin, "POST", base, "/auth/setup", dict(username="admin", password=password), expected=201)
            csrf = admin_login(admin, base, "admin", password)
            api_json(admin, "POST", base, "/api/admin/commerce/toggle", {"enabled": True}, csrf)
            _admin_post(admin, base, csrf, "/api/admin/blueprint/apply", bp)
            res = admin.request.post(base + "/api/admin/themes", data=package.getvalue(), headers={
                "Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/zip"})
            assert res.status == 201, res.text()[:250]
            activate(admin, base, csrf, {"theme_id": theme, "revision_id": res.json().get("revision_id")})
            readback(admin, base, theme, PALETTES[theme])
            card_page(admin, base, csrf)
            check_card(browser, base, PALETTES[theme])
            print("PASS independent ZIP installation on clean site")
        finally:
            admin.close()
            stop_server(proc)


def verify_styles(browser, binary, site, base, password, bp):
    admin = browser.new_context()
    csrf = admin_login(admin, base, "admin", password, cms_locale="en")
    token = mint_preset_token(binary, site, "style-check", "full_stack_developer")

    def tool(name, /, **params):
        err, result = mcp_call(admin, base, token, name, params)
        assert not err, (name, str(result)[:200])
        return result

    card_page(admin, base, csrf)
    api_json(admin, "PUT", base, "/api/admin/commerce/shipping-zones", {
        "zones": [dict(name="Domestic", countries=["VN", "*"], active=True,
                       rates=[dict(label="Standard", kind="flat", amount_minor=30000,
                                   min_subtotal_minor=0, min_weight_grams=0,
                                   max_weight_grams=None, active=True)])]
    }, csrf)
    files = [dict(path=f"templates/commerce/{r}.json", content=json.dumps(document(r, False))) for r in ROUTES]
    results = []
    for composed in (False, True):
        for theme, palette in PALETTES.items():
            if not composed:
                tool("fork_theme", source_slug="opendash-storefront", new_slug=theme, name=theme)
            else:
                legacy_fixture(site, theme, files)
                tool("reload_theme", slug=theme)
            activate(admin, base, csrf, {"theme_id": theme})
            if not composed:
                if theme == "style-ocean":
                    independent_forms(admin, base, theme)
                    recover(browser, base, password, theme)
                edit(admin, base, theme, palette)
            readback(admin, base, theme, palette)
            check_card(browser, base, palette)
            def probe(page):
                assert bool(page.locator("[data-od-component]").count()) == composed
                measure(page, palette)
            results.append(public_checkout(browser, admin, base, composed, probe, shipping=30000))
            print("PASS", theme, "composed" if composed else "default", results[-1])
    assert all(r == results[0] for r in results)
    theme = "style-ocean"
    activate(admin, base, csrf, {"theme_id": theme})
    check_budget(browser, admin, base, csrf, theme, token)
    clean_install(browser, binary, site, theme, bp)
    independent_keys(browser, admin, base, csrf, theme)
    admin.close()


def independent_keys(browser, admin, base, csrf, theme):
    """Exercise the generated declarations independently of existing utilities."""
    path = manifest(theme)
    old = api_json(admin, "GET", base, path)
    data = json.loads(old["content"])
    tag = old["etag"]

    def update(tokens, mode):
        nonlocal tag
        data.update(design_tokens=tokens, tailwind=mode)
        response = api_json(admin, "PUT", base, path, {"content": json.dumps(data)}, csrf, {"If-Match": tag})
        tag = response["etag"]

    page = browser.new_page()
    page.set_default_timeout(12000)
    card = "[data-od-product-context]"
    action = card + " button[type=submit]"
    for mode in ("core", "runtime", "none"):
        update({}, mode)
        page.goto(base + "/store-sample", wait_until="networkidle")
        assert not page.locator("#od-theme-tokens").count()
        props = "(el) => [getComputedStyle(el).backgroundColor, getComputedStyle(el).color, getComputedStyle(el).borderRadius]"
        before = [page.locator(s).evaluate(props) for s in (card, action)]
        for index, key in enumerate(KEYS):
            radius = index >= 4
            update({"radii" if radius else "colors": {key: "23px" if radius else "#123456"}}, mode)
            page.reload()
            node = page.locator(action if index in (0, 1, 4) else card)
            prop = "border-radius" if radius else "background-color" if index % 2 == 0 else "color"
            expect(node).to_have_css(prop, "23px" if radius else "rgb(18, 52, 86)")
        update({}, mode)
        page.reload(wait_until="networkidle")
        assert [page.locator(s).evaluate(props) for s in (card, action)] == before
        print("PASS six individual keys and no-token reset", mode, before)
    page.close()
    # Another writer after a rollback preflight must prevent full-file restore.
    saved = api_json(admin, "PUT", base, path, {"content": old["content"] + " "}, csrf, {"If-Match": tag})
    stale = admin.request.put(base + path, data={"content": old["content"]},
                              headers={"Origin": base, "X-CSRF-Token": csrf, "If-Match": tag})
    assert stale.status == 412, stale.status
    current = api_json(admin, "GET", base, path)
    assert current["content"] == old["content"] + " " and current["etag"] == saved["etag"]
    print("PASS stale rollback refused and concurrent edit retained")
