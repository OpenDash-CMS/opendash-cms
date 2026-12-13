"""Export a synthetic theme via MCP, then reinstall it on a clean disposable CMS."""

import argparse
import re
from playwright.sync_api import expect
import json
import pathlib
import secrets
import tempfile

from commerce_core_e2e import (
    admin_login,
    api_json,
    launch_server,
    stop_server,
    sync_playwright,
)
from commerce_transactions_e2e import install
from remote_website_builder_e2e import mcp_call, mint_preset_token


def check_editor(ctx, base):
    page = ctx.new_page()
    page.set_default_timeout(15000)
    page.goto(base + "/admin/#/appearance/themes/editor/opendash-storefront")
    page.get_by_test_id("theme-editor-new-file-btn").click()
    page.get_by_test_id("theme-editor-preset").select_option("commerce")
    page.get_by_test_id("theme-editor-new-file-dialog").locator("select").nth(
        1
    ).select_option("checkout")
    page.get_by_test_id("theme-editor-new-file-dialog-confirm").click()
    textarea = page.get_by_test_id("theme-editor-textarea")
    expect(textarea).to_have_value(re.compile("checkout-contact"))
    page.get_by_role("button", name="Move down").first.click()
    page.get_by_test_id("theme-editor-save-btn").click()
    expect(page.get_by_test_id("theme-editor-save-btn")).to_be_disabled()
    page.wait_for_load_state("networkidle")
    page.reload()
    page.get_by_test_id("theme-file-templates/commerce/checkout.json").click()
    expect(textarea).to_have_value(
        re.compile("checkout-address[\\s\\S]+checkout-contact")
    )
    print("PASS Admin checkout create, move, save and reopen")


def run(binary):
    slug = "shop-alpha"
    package = []
    with tempfile.TemporaryDirectory() as temp, sync_playwright() as pw:
        browser = pw.chromium.launch()
        for phase in ("source", "destination"):
            site = pathlib.Path(temp) / phase
            site.mkdir()
            proc, base = launch_server(binary, site)
            try:
                admin = browser.new_context()
                password = secrets.token_hex(16) + "Aa3!"
                api_json(
                    admin,
                    "POST",
                    base,
                    "/auth/setup",
                    dict(username="admin", password=password),
                    expected=201,
                )
                csrf = admin_login(admin, base, "admin", password, cms_locale="en")
                api_json(
                    admin,
                    "POST",
                    base,
                    "/api/admin/commerce/toggle",
                    {"enabled": True},
                    csrf,
                )
                if phase == "destination":
                    check_editor(admin, base)
                admin.close()
                remote = browser.new_context()
                token = mint_preset_token(
                    binary, site, "reinstall", "full_stack_developer"
                )

                def call(method, **params):
                    err, data = mcp_call(remote, base, token, method, params)
                    assert not err, (method, str(data)[:250])
                    return data

                if phase == "source":
                    install(remote, base, binary, site, matrix=False)
                    for item in call("list_theme_files", slug=slug)["files"]:
                        path = item["path"]
                        if path.endswith(".mo"):
                            continue
                        binary_file = path.endswith(".png")
                        opts = {"encoding": "base64"} if binary_file else {}
                        data = call("read_theme_file", slug=slug, path=path, **opts)
                        key = "content_base64" if binary_file else "content"
                        package.append({"path": path, key: data[key]})
                    print("Exported", len(package), "files")
                else:
                    call("create_theme", slug=slug, name=slug)
                    call("write_theme_files", slug=slug, files=package)
                    assert call("validate_theme", slug=slug)["valid"]
                    for entry in package:
                        if entry["path"].startswith("templates/commerce/"):
                            result = call(
                                "read_theme_file", slug=slug, path=entry["path"]
                            )
                            assert json.loads(result["content"]) == json.loads(
                                entry["content"]
                            )
                    preview = call(
                        "preview_theme_route",
                        slug=slug,
                        route="/downloads/claim?grant=1&token=preview-canary",
                    )
                    assert (
                        preview["status"] == 200
                        and "preview-canary" not in preview["html"]
                    )
                    call(
                        "blueprint_apply",
                        blueprint=dict(
                            blueprint_version=1, theme={"activate": "folder:" + slug}
                        ),
                        mode="create_only",
                        dry_run=False,
                    )
                    cart = remote.request.get(base + "/cart")
                    assert cart.status == 200 and "data-od-component" in cart.text()
                    print("PASS clean install, readback, anonymous preview, activation")
                remote.close()
            finally:
                stop_server(proc)
        browser.close()


if __name__ == "__main__":
    args = argparse.ArgumentParser()
    args.add_argument("--binary", type=pathlib.Path, required=True)
    run(args.parse_args().binary.resolve(strict=True))
