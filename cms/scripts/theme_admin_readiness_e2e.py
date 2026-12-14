"""Exercise the Admin with an isolated site. Never touch a supplied site."""

import argparse
import json
import os
import subprocess
from pathlib import Path
import secrets
import tempfile
from playwright.sync_api import sync_playwright, expect
from studio_template_regions_e2e import (
    fixture_theme,
    launch_studio_server,
    activate,
    install,
)
from e2e_helpers import api_json, admin_login, stop_server
from commerce_transactions_e2e import ROUTES, document
from theme_portability_e2e import blueprint, post


def setup(ctx, base, locale):
    ctx.set_default_timeout(60000)
    expect.set_options(timeout=60000)
    password = secrets.token_hex(18) + "Aa3!"
    api_json(
        ctx,
        "POST",
        base,
        "/auth/setup",
        dict(username="admin", password=password),
        expected=201,
    )
    csrf = admin_login(ctx, base, "admin", password, cms_locale=locale)
    headers = {"Origin": base, "X-CSRF-Token": csrf}
    api_json(ctx, "POST", base, "/api/admin/commerce/toggle", {"enabled": True}, csrf)
    return csrf, headers


def exercise(ctx, base, root, binary):
    csrf, headers = setup(ctx, base, "en")
    slug = "readiness-test"
    package = root / "synthetic.zip"
    package.write_bytes(fixture_theme(slug))
    page = ctx.new_page()
    btn = page.get_by_test_id
    page.goto(base + "/admin/#/appearance/themes/install", wait_until="networkidle")
    btn("themes-upload").set_input_files(str(package))
    btn("themes-upload-submit").click()
    btn("quality-" + slug).click()
    expect(btn("audit-counts")).to_be_visible()
    page.keyboard.press("Escape")
    page.get_by_role("button", name="Activate installed theme").click()
    btn("starter-" + slug).click()
    data = blueprint(entries=[post("intro-sample", status="draft")])
    source = root / "starter.json"
    source.write_text(json.dumps(data))
    btn("starter-file").set_input_files(str(source))
    btn("starter-submit").click()
    expect(btn("starter-preview")).to_be_visible()
    btn("starter-submit").click()
    expect(btn("starter-dialog")).to_contain_text("Sample content added")
    page.keyboard.press("Escape")
    print("PASS ZIP, inactive check, activation, starter preview and apply", flush=True)

    def audit(payload):
        return ctx.request.post(
            base + "/api/v1/themes/" + slug + "/audit", headers=headers, data=payload
        )

    path = base + "/api/v1/themes/" + slug + "/starter"
    assert (
        ctx.request.post(path, headers=headers, data=dict(blueprint=data)).status == 409
    )
    legacy = audit({}).json()
    assert legacy["editability"]["version"] == 1
    assert audit({"inventory_page": {"cursor": "bad"}}).status == 400
    selection = ctx.request.get(base + "/api/v1/themes", headers=headers).json()[
        "selection"
    ]
    expected = dict(
        revision_id=selection["revision_id"],
        version=selection["version"],
        digest=legacy["theme"]["digest"],
    )
    sample = blueprint(entries=[post("fresh-entry")])
    for field, value in (
        ("version", -1),
        ("revision_id", "changed"),
        ("digest", "0" * 64),
    ):
        stale = dict(expected, **{field: value})
        res = ctx.request.post(
            path, headers=headers, data=dict(blueprint=sample, expected_selection=stale)
        )
        assert res.status == 409 and "starter_preview_stale" in res.text(), res.status
    preview = ctx.request.post(
        path, headers=headers, data=dict(blueprint=sample, expected_selection=expected)
    )
    assert preview.ok, preview.status
    apply = dict(
        blueprint=sample, apply=True, preview_token=preview.json()["preview_token"]
    )
    assert ctx.request.post(path, headers=headers, data=apply).status == 409
    print("PASS stale selection and removed selection binding", flush=True)
    blocks = [
        dict(id=f"demo-{n}", block_id="core/heading", props=dict(text="Demo"))
        for n in range(100)
    ]
    entries = [post(f"demo-{n}", builder_blocks=blocks) for n in range(6)]
    api_json(
        ctx,
        "POST",
        base,
        "/api/admin/blueprint/apply?dry_run=false",
        blueprint(entries=entries),
        csrf,
    )
    first = audit({"inventory_page": {}}).json()["editability"]
    assert first["version"] == 2 and first["scanned"]["blocks"] >= 600
    cursor = first["next_cursor"]
    second = audit({"inventory_page": {"cursor": cursor}}).json()["editability"]
    assert second["snapshot"] == first["snapshot"] and second["start"] == len(
        first["rows"]
    )
    token = ctx.request.post(
        base + "/api/admin/tokens",
        headers=headers,
        data={"name": "readiness", "preset": "full_stack_developer"},
    ).json()["token"]
    auth = {"Authorization": "Bearer " + token}
    for params in ({}, {"cursor": cursor}):
        report = audit({"inventory_page": params}).json()
        call = {
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "theme_audit",
                "arguments": {"slug": slug, "inventory_page": params},
            },
        }
        http = ctx.request.post(base + "/mcp", headers=auth, data=call).json()
        env = dict(
            os.environ,
            OPENDASH_URL=base,
            OPENDASH_TOKEN=token,
            OPENDASH_SITE_ROOT=str(root),
        )
        stdio = subprocess.run(
            [binary, "mcp"],
            input=json.dumps(call) + "\n",
            env=env,
            capture_output=True,
            check=True,
            text=True,
            timeout=90,
        )
        for channel in (http, json.loads(stdio.stdout)):
            assert not channel["result"]["isError"]
            assert json.loads(channel["result"]["content"][0]["text"]) == report
        assert (
            len(json.dumps(report, ensure_ascii=False, separators=(",", ":")).encode())
            <= 512 * 1024
        )
    print("PASS paged REST and MCP HTTP/stdio parity", flush=True)
    api_json(
        ctx,
        "POST",
        base,
        "/api/admin/blueprint/apply?dry_run=false",
        blueprint(
            entries=[post("tail-change", status="draft", builder_blocks=blocks[:1])]
        ),
        csrf,
    )
    assert audit({"inventory_page": {"cursor": cursor}}).status == 409
    cursor = audit({"inventory_page": {}}).json()["editability"]["next_cursor"]
    page.set_viewport_size({"width": 390, "height": 844})
    page.goto(base + "/admin/#/appearance/themes", wait_until="networkidle")
    btn("quality-" + slug).click()
    n = first["scanned"]["blocks"] + 1
    expect(btn("audit-counts")).to_contain_text(f"{n}/{n}")
    btn("audit-detail").click()
    btn("audit-previous").click()
    expect(btn("audit-detail")).to_contain_text("1/2")
    btn("audit-next").click()
    expect(btn("audit-detail")).to_contain_text("2/2")
    page.keyboard.press("Escape")
    print("PASS V1, V2 pagination and mobile Admin", flush=True)

    files = base + "/api/admin/themes/" + slug + "/files"
    context = ctx.request.get(files, headers=headers).json()["commerce_create"]
    locale = context["locales"][0]

    def try_create(snapshot, route):
        condition = f"{snapshot}.{locale}.0"
        request = {
            **headers,
            "If-None-Match": "*",
            "X-OpenDash-Commerce-Create": condition,
        }
        return ctx.request.put(
            files + "/templates/commerce/" + route + ".json",
            headers=request,
            data={"content": json.dumps(document(route, False))},
        )

    assert try_create("0" * 64, "cart").status == 409
    page.set_viewport_size({"width": 1440, "height": 900})
    page.goto(base + "/admin/#/studio/templates", wait_until="networkidle")
    btn("studio-commerce-layouts").click()
    btn("layout-create-cart").click()
    btn("layout-back").click()
    btn("confirm-dialog-confirm").click()
    expect(btn("layout-create-cart")).to_be_enabled()
    for route in ROUTES:
        btn("layout-create-" + route).click()
        expect(btn("layout-save")).to_be_enabled()
        btn("layout-save").click()
        btn("confirm-dialog-confirm").click()
        expect(btn("layout-status")).to_contain_text("Saved ")
        btn("layout-back").click()
        btn("layout-open-" + route).click()
        expect(btn("layout-diagram")).to_be_visible()
        btn("layout-back").click()
        if route == "cart":
            assert try_create(context["snapshot"], "checkout").status == 409
            assert try_create(context["snapshot"], "cart").status in (409, 412)
        print("PASS default", route, flush=True)
    assert audit({"inventory_page": {"cursor": cursor}}).status == 409


def localized(ctx, base):
    csrf, headers = setup(ctx, base, "vi")
    slug = "test-vietnamese"
    selection = install(ctx, base, csrf, slug)
    activate(ctx, base, csrf, selection)
    files = base + "/api/admin/themes/" + slug + "/files"
    context = ctx.request.get(files, headers=headers).json()["commerce_create"]
    locales = api_json(ctx, "GET", base, "/api/admin/locales")
    if not locales["multilingual_enabled"]:
        locales = api_json(
            ctx,
            "PUT",
            base,
            "/api/admin/locales/multilingual",
            {"enabled": True},
            csrf,
            {"If-Match": f'"v{locales["version"]}"'},
        )
    if not any(x["code"] == "en" for x in locales["items"]):
        api_json(
            ctx,
            "POST",
            base,
            "/api/admin/locales",
            {"code": "en", "label": "English", "direction": "ltr"},
            csrf,
            {"If-Match": f'"v{locales["version"]}"'},
            expected=201,
        )

    def put(context, ack):
        return ctx.request.put(
            files + "/templates/commerce/cart.json",
            data={"content": json.dumps(document("cart", False))},
            headers={
                **headers,
                "If-None-Match": "*",
                "X-OpenDash-Commerce-Create": context["snapshot"] + ".vi." + ack,
            },
        )

    assert put(context, "0").status == 409
    print("PASS locale changed")
    context = ctx.request.get(files, headers=headers).json()["commerce_create"]
    api_json(ctx, "POST", base, "/api/admin/commerce/toggle", dict(enabled=False), csrf)
    assert put(context, "0").status == 409
    api_json(ctx, "POST", base, "/api/admin/commerce/toggle", dict(enabled=True), csrf)
    print("PASS disabled Commerce rejects a stale creation")
    path = files + "/templates/commerce/cart.html"
    original = "<section>Custom cart</section>"
    result = ctx.request.put(
        path, data={"content": original}, headers={**headers, "If-None-Match": "*"}
    )
    assert result.ok, (result.status, result.text()[:180])
    context = ctx.request.get(files, headers=headers).json()["commerce_create"]
    assert put(context, "0").status == 409
    print("PASS HTML acknowledgement required")
    page = ctx.new_page()
    page.goto(base + "/admin/#/appearance/themes", wait_until="networkidle")
    btn = page.get_by_test_id
    expect(btn("quality-" + slug)).to_have_text("Kiểm tra giao diện")
    btn("quality-" + slug).click()
    expect(btn("audit-counts")).to_be_visible()
    page.keyboard.press("Escape")
    print("PASS VI audit")
    page.goto(base + "/admin/#/studio/templates", wait_until="networkidle")
    btn("studio-commerce-layouts").click()
    for select in ("layout-create-cart", "layout-local-cart"):
        btn(select).click()
        expect(btn("layout-diagram")).to_be_visible()
        assert btn("commerce-layouts").evaluate("d=>d.scrollWidth<=d.clientWidth+1")
        btn("layout-save").click()
        btn("confirm-dialog-confirm").click()
        btn("confirm-dialog-confirm").click()
        expect(btn("layout-save")).to_be_disabled()
        btn("layout-back").click()
        expect(btn("layout-open-cart")).to_be_enabled()
        assert ctx.request.get(path, headers=headers).json()["content"] == original
        suffix = "vi/" if select == "layout-local-cart" else ""
        assert ctx.request.get(
            files + "/templates/commerce/" + suffix + "cart.json", headers=headers
        ).ok
        print("PASS VI mobile HTML preserved", select)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument(
        "--localized",
        action="store_true",
        help="Run the Vietnamese mobile and HTML precedence scenario",
    )
    args = parser.parse_args()
    with (
        tempfile.TemporaryDirectory(prefix="theme-ready-") as tmp,
        sync_playwright() as pw,
    ):
        root = Path(tmp).resolve()
        proc, base = launch_studio_server(
            args.binary.resolve(), root, root / "server.log"
        )
        try:
            browser = pw.chromium.launch()
            if args.localized:
                localized(
                    browser.new_context(viewport={"width": 390, "height": 844}), base
                )
            else:
                exercise(
                    browser.new_context(viewport={"width": 1440, "height": 900}),
                    base,
                    root,
                    args.binary.resolve(),
                )
            browser.close()
        finally:
            stop_server(proc)
