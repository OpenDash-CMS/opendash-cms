"""Exercise the Admin with an isolated site. Never touch a supplied site."""

import argparse
import io
import zipfile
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
    assert "commerce_create" not in ctx.request.get(files, headers=headers).json()
    page.goto(base + "/admin/#/studio/templates", wait_until="networkidle")
    expect(btn("studio-commerce-layouts")).to_have_count(0)
    for route in ROUTES:
        response = ctx.request.put(
            files + "/templates/commerce/" + route + ".json",
            headers={**headers, "If-None-Match": "*"},
            data={"content": json.dumps(document(route, False))},
        )
        assert response.status == 422 and "commerce_layout_read_only" in response.text()


def localized(ctx, base):
    csrf, headers = setup(ctx, base, "vi")
    slug = "test-vietnamese"
    selection = install(ctx, base, csrf, slug)
    activate(ctx, base, csrf, selection)
    files = base + "/api/admin/themes/" + slug + "/files"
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

    path = files + "/templates/commerce/cart.html"
    original = "<section>Custom cart</section>"
    result = ctx.request.put(
        path, data={"content": original}, headers={**headers, "If-None-Match": "*"}
    )
    assert result.ok, (result.status, result.text()[:180])
    for suffix in ("", "vi/"):
        url = files + "/templates/commerce/" + suffix + "cart.json"
        for obsolete in (False, True):
            h = {**headers, "If-None-Match": "*"}
            if obsolete:
                h["X-OpenDash-Commerce-Create"] = "old"
            result = ctx.request.put(url, data={"content": json.dumps(document("cart", False))}, headers=h)
            assert result.status == (400 if obsolete else 422)
    assert ctx.request.get(path, headers=headers).json()["content"] == original
    assert original in ctx.request.get(base + "/cart").text()
    print("PASS Vietnamese HTML override and legacy write protection")
    # Use ZIP import to represent a pre-upgrade theme. Never bypass the editor via write tools.
    for theme, legacy in (("legacy-priority", True), ("html-fallback", False)):
        archive = io.BytesIO(fixture_theme(theme))
        with zipfile.ZipFile(archive, "a", zipfile.ZIP_DEFLATED) as package:
            package.writestr("commerce/cart.html", "<section>Old HTML</section>")
            if legacy:
                package.writestr("templates/commerce/cart.html", original)
                for prefix, reverse in (("", False), ("en/", True)):
                    package.writestr("templates/commerce/" + prefix + "cart.json",
                                     json.dumps(document("cart", reverse)))
        result = ctx.request.post(base + "/api/admin/themes", data=archive.getvalue(),
                                  headers={**headers, "Content-Type": "application/zip"})
        assert result.status == 201, result.text()[:200]
        activate(ctx, base, csrf, {"theme_id": theme, "revision_id": result.json().get("revision_id")})
        for prefix in ["", "/en"]:
            response = ctx.request.get(base + prefix + "/cart")
            assert response.status == 200
            markup = response.text()
            if legacy:
                assert "Old HTML" not in markup and original not in markup
                first = markup.index('data-od-component="cart-items"')
                last = markup.index('data-od-component="cart-summary"')
                assert (first > last) == bool(prefix)
            else:
                assert "Old HTML" in markup and "data-od-component" not in markup
    print("PASS two locales, ZIP compatibility, HTML fallback and precedence")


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
