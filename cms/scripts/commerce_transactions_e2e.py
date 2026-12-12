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


def install(ctx, base, binary, site):
    token = mint_preset_token(binary, site, "layouts", "full_stack_developer")

    def tool(name, **params):
        err, result = mcp_call(ctx, base, token, name, params)
        assert not err, (name, str(result)[:300])
        return result

    catalog = ctx.request.get(
        base + "/api/v1/blocks", headers={"Authorization": "Bearer " + token}
    ).json()["items"]
    expected = {"core/" + k for names in ROUTES.values() for k in names.split()}
    expected.update(["core/product-field", "core/commerce-condition", "core/checkout-form"])
    assert not expected - {b["block_id"] for b in catalog}
    for reverse, slug in enumerate(["shop-alpha", "shop-beta"]):
        tool("fork_theme", source_slug="opendash-storefront", new_slug=slug, name=slug)
        files = [
            dict(path=f"templates/commerce/{r}.json", content=json.dumps(document(r, reverse)))
            for r in ROUTES
        ]
        tool("write_theme_files", slug=slug, files=files)
        for entry in files:
            data = tool("read_theme_file", slug=slug, path=entry["path"])
            assert json.loads(data["content"]) == json.loads(entry["content"])
        tool("validate_theme", slug=slug)
        bad = document("checkout", reverse)
        bad["blocks"][0]["children"].pop()
        err, _ = mcp_call(ctx, base, token, "write_theme_files", dict(
            slug=slug,files=[dict(path=files[1]["path"],content=json.dumps(bad))]
        ))
        assert err, "incomplete checkout published"
        assert json.loads(tool("read_theme_file",slug=slug,path=files[1]["path"])["content"]) == document("checkout",reverse)
        tool("blueprint_apply",blueprint=dict(blueprint_version=1,theme={"activate":"folder:"+slug}),dry_run=False,mode="create_only")
        page=ctx.new_page()
        for route in ROUTES:
            for width,height in [(1440,900),(768,1024),(390,844),(320,640)]:
                page.set_viewport_size(dict(width=width,height=height))
                response=page.goto(base+"/"+PATHS.get(route,route))
                assert response.status==200,(slug,route,response.status)
                assert "no-store" in response.headers.get("cache-control",""),route
                assert page.evaluate("document.documentElement.scrollWidth<=innerWidth+1"),(route,width)
                if route not in ("checkout","account"):
                    assert page.locator("[data-od-component]").count(), (slug,route)
        page.close()
        print("PASS",slug,"remote layouts, readback, invalid checkout, 28 browser cells")
    tool("blueprint_apply",blueprint=dict(blueprint_version=1,theme={"activate":"folder:shop-alpha"}),dry_run=False,mode="create_only")
