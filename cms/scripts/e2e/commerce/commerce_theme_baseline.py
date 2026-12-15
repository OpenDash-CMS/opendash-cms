"""S01 local-only Commerce theme regression fixture. Never connects to a supplied site."""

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
import secrets
import statistics
import subprocess
import tempfile

from commerce_core_e2e import (
    admin_login,
    api_json,
    launch_server,
    stop_server,
    sync_playwright,
)
from commerce_phase3_e2e_steps import _admin_post
from remote_website_builder_e2e import mcp_call

REQUIRED = {
    "core/" + name
    for name in "cart-badge mini-cart product-buy-box product-categories product-gallery product-list product-reviews product-search related-products".split()
}


def product(i):
    v = dict(
        sku=f"S01-{i}", price_minor=50000, stock_qty=0 if i == 2 else 7, is_default=True
    )
    c = dict(product_kind="simple", requires_shipping=i != 1, variants=[v])
    if i == 3:
        v["compare_at_minor"] = 70000
    if not i:
        v.update(option1="Red", option2="S")
        c.update(
            product_kind="variable",
            options=[
                dict(name="Color", values=["Red", "Blue"]),
                dict(name="Size", values=["S", "XL"]),
            ],
            variants=[
                v,
                dict(v, sku="S01-B", option1="Blue", option2="XL", is_default=False),
            ],
        )
    return dict(
        categories=["sample-group"],
        slug=f"sample-{i}",
        title=f"Sample {i}",
        status="published",
        commerce=c,
    )


def run(pw, site, binary, base, context=False, attributes=False, transactions=False):
    browser = pw.chromium.launch()
    a = browser.new_context()
    password = secrets.token_hex(16) + "Aa3!"
    api_json(
        a,
        "POST",
        base,
        "/auth/setup",
        dict(username="admin", password=password),
        expected=201,
    )
    csrf = admin_login(a, base, "admin", password, cms_locale="en")
    api_json(a, "POST", base, "/api/admin/commerce/toggle", {"enabled": True}, csrf)
    bp = dict(
        blueprint_version=1,
        theme={"activate": "folder:opendash-storefront"},
        terms=[
            dict(taxonomy="product_cat", slug="sample-group", name="Sample group"),
            dict(taxonomy="product_cat", slug="empty", name="Empty"),
        ],
        commerce=dict(products=[product(i) for i in range(26)]),
    )
    if transactions:
        for i in (1, 4):
            bp["commerce"]["products"][i]["commerce"]["variants"][0]["stock_qty"] = 30
    if attributes:
        from commerce_attributes_e2e import prepare

        prepare(browser.new_context(), binary, site, base, bp)
        bp["commerce"]["products"][0]["commerce"]["variants"][1]["compare_at_minor"] = 80000
    _admin_post(a, base, csrf, "/api/admin/blueprint/apply", bp)
    ctx = browser.new_context()
    token = json.loads(
        subprocess.check_output(
            [
                binary,
                "--site",
                site,
                "token",
                "create",
                "--name",
                "probe",
                "--user",
                "admin",
                "--preset",
                "custom",
                "--scopes",
                "site:read,mcp:access",
                "--expires-days",
                "1",
                "--json",
            ]
        )
    )["token"]
    rs = ctx.request.get(
        base + "/api/v1/blocks", headers={"Authorization": "Bearer " + token}
    )
    required = REQUIRED.copy()
    if context:
        required.update(
            "core/product-" + k
            for k in "card price stock variants quantity add-to-cart attributes rating".split()
        )
    if attributes:
        required.update(
            "core/product-" + k for k in "filters sort active-filters".split()
        )
    ids = {
        x["block_id"]: x["schema"]
        for x in rs.json()["items"]
        if x["block_id"] in required
    }
    assert ids.keys() == required, required - ids.keys()
    for start in range(0, len(ids), 8):
        batch = list(ids)[start : start + 8]
        err, data = mcp_call(
            ctx, base, token, "get_block_schema", dict(block_ids=batch)
        )
        assert not err, batch
        assert {x["block_id"]: x["schema"] for x in data["items"]} == {
            key: ids[key] for key in batch
        }
    for key, schema in ids.items():
        print(key, [f.get("key", f.get("use_field_set")) for f in schema["fields"]])
    if attributes:
        from commerce_attributes_e2e import verify

        verify(ctx, base, token)
    if transactions:
        from commerce_transactions_e2e import verify_defaults
        verify_defaults(browser, base)
        from commerce_transactions_e2e import install
        install(ctx, base, binary, site, browser=browser)
    page = ctx.new_page()
    for url in ["/", "/shop", "/product/sample-0"]:
        times = []
        for i in range(6):
            resp = page.goto(base + url)
            assert resp.status == 200, (url, resp.status)
            times.append(
                page.evaluate(
                    "performance.getEntriesByType('navigation')[0].responseStart"
                )
            )
        print(
            url,
            round(statistics.median(times[1:]), 2),
            page.evaluate(
                "performance.getEntriesByType('resource').filter(r=>r.initiatorType==='script').reduce((n,r)=>n+r.encodedBodySize,0)"
            ),
        )

    def products(query):
        return ctx.request.get(base + "/api/public/commerce/products?" + query).json()

    assert products("category=empty")["total"] == 0
    assert len(products("limit=10")["items"]) == 10
    first = ctx.request.get(base + "/shop?page=1").text()
    second = ctx.request.get(base + "/shop?page=2").text()

    def links(markup):
        from html import unescape

        html = unescape(markup)
        return set(re.findall(r"/product/sample-\d+", html))

    assert links(first) and links(second) and links(first).isdisjoint(links(second))
    assert products("in_stock=true")["total"] == 25
    item = products("q=Sample%200")["items"][0]

    pid = item.get("entry_id", item.get("id"))
    assert pid
    entry = api_json(
        a,
        "POST",
        base,
        "/api/admin/content-types/page/entries",
        dict(title="Block probe", slug="block-probe", values={}),
        csrf,
        expected=201,
    )
    eid = entry.get("entry", entry)["id"]
    blocks = []
    for k in ids:
        if k not in REQUIRED and k not in {
            "core/product-filters",
            "core/product-active-filters",
            "core/product-sort",
        }:
            continue  # Product components are exercised in their card below.
        props = (
            {"source_mode": "specific", "product_id": pid}
            if k.split("/")[1]
            in (
                "product-gallery",
                "product-buy-box",
                "related-products",
                "product-reviews",
            )
            else {}
        )
        if k == "core/related-products":
            blocks.append(
                dict(
                    id="probe-related-h",
                    block_id="core/heading",
                    props={"level": "h2", "text": "Related probe"},
                )
            )
        blocks.append(dict(id="probe-" + str(len(blocks)), block_id=k, props=props))
    if context:
        from commerce_context_e2e import component_tree

        from theme_layout_e2e import add_layout_cases, verify_saved_fields
        cases = component_tree(pid)
        add_layout_cases(cases)
        blocks.extend(cases)
    doc = dict(schema_version=1, blocks=blocks)
    path = f"/api/admin/entries/page/{eid}/builder"
    html = api_json(a, "POST", base, path + "/preview", doc, csrf)["html"]
    api_json(a, "PUT", base, path, doc, csrf, {"If-Match": '"v1"'})
    if context:
        verify_saved_fields(api_json(a, "GET", base, path)["document"])
    api_json(
        a,
        "POST",
        base,
        f"/api/admin/content-types/page/entries/{eid}/publication",
        {"status": "published"},
        csrf,
        {"If-Match": '"v2"'},
    )
    res = ctx.request.get(base + "/block-probe")
    assert res.status == 200

    for h in (html, res.text()):
        markers = [
            "od-cart-badge",
            "od-mini-cart",
            "od-buy-box",
            "od-product-categories",
            "od-product-gallery",
            "od-product-list",
            "od-product-reviews",
            "od-product-search",
            "Related probe",
        ]
        assert all(key in h for key in markers), [
            key for key in markers if key not in h
        ]
    print(
        "PASS schema parity, preview, public markup, stock, pagination, empty category"
    )
    page.goto(base + "/product/sample-1")
    with page.expect_response(lambda r: r.url.endswith("/cart/items")) as add:
        page.locator("[data-od-add-to-cart]").first.click()
    assert add.value.status == 200
    page.goto(base + "/checkout")
    form = page.locator("[data-od-checkout-form]")
    for k, v in dict(
        customer_name="Sample",
        customer_phone="0901234567",
        address_line1="Sample 1",
        city_or_province="Sample",
    ).items():
        field = form.locator('input[name="' + k + '"]')
        if field.is_visible():
            field.fill(v)
    form.locator('[value="cod"]').check()
    form.locator("button[type=submit]").click()
    page.wait_for_url(re.compile("/order-received"), timeout=6000)
    order = a.request.get(base + "/api/admin/commerce/orders").json()["items"][0]
    print("COD", order.get("payment_method"), order["total_minor"])
    assert (
        order["payment_method"] == "cod"
        and order["total_minor"] == 50000
        and order["order_number"] in page.locator("body").inner_text()
    )
    if transactions:
        from playwright.sync_api import expect
        from commerce_transactions_e2e import public_checkout
        p = a.new_page()
        p.goto(base + "/admin/#/studio/templates", wait_until="networkidle")
        expect(p.get_by_test_id("studio-commerce-layouts")).to_have_count(0)
        p.close()
        public_checkout(browser, a, base, composed=False)
        from studio_commerce_styles_e2e import verify_installed_tokens
        verify_installed_tokens(browser, binary, site, base, password, bp)
    if context:
        from commerce_context_e2e import verify_context
        from theme_layout_e2e import verify_layout
        verify_context(browser, base, attributes)
        verify_layout(ctx, base, binary, site, token, html, res.text(), a, csrf)
    if attributes:
        from commerce_attributes_e2e import check_import

        check_import(a, base, csrf, pid)
    browser.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, required=True)
    parser.add_argument("--context", action="store_true")
    parser.add_argument("--attributes", action="store_true")
    parser.add_argument("--transactions", action="store_true")
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    print(subprocess.check_output([binary, "--version"], text=True).strip())
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        site = pathlib.Path(tmp) / "site"
        site.mkdir()
        proc, base = launch_server(binary, site)
        try:
            run(pw, site, binary, base, args.context, args.attributes, args.transactions)
        finally:
            stop_server(proc)
