"""Verify discovery on an unpublished folder, then run the Studio icon round-trip."""

import argparse
import json
import pathlib
import secrets
import tempfile
from urllib.parse import urlencode

from playwright.sync_api import sync_playwright
from e2e_helpers import admin_login, api_json, stop_server
from remote_website_builder_e2e import launch_e2e_server, mint_preset_token, mcp_call
from block_field_sets_wave2_e2e import SPARK_SVG, run_suite


def verify(binary, site):
    proc, base = launch_e2e_server(binary, site)
    try:
        with sync_playwright() as pw:
            browser = pw.chromium.launch()
            admin = browser.new_context()
            password = secrets.token_hex(16) + "Aa1!"
            api_json(
                admin,
                "POST",
                base,
                "/auth/setup",
                dict(username="admin", password=password),
                expected=201,
            )
            admin_login(admin, base, "admin", password)
            token = mint_preset_token(binary, site, "icons", "full_stack_developer")
            ctx = browser.new_context()
            slug = "icons-preview"

            def tool(name, **args):
                err, value = mcp_call(ctx, base, token, name, args)
                assert not err, (name, str(value)[:350])
                return value

            tool(
                "fork_theme",
                source_slug="opendash-starter",
                new_slug=slug,
                name="Icons preview",
            )
            path = f"{base}/api/v1/themes/{slug}/icons"
            assert ctx.request.get(path).status == 401

            def read(status=200, **args):
                response = ctx.request.get(
                    path + "?" + urlencode(args),
                    headers={"Authorization": "Bearer " + token},
                )
                assert response.status == status, (
                    response.status,
                    response.text()[:300],
                )
                return response.json()

            first = read(limit=3)
            assert len(first["items"]) == 3 and first["next_cursor"] == 3
            assert not any("svg" in x for x in first["items"])
            old = first["revision"]
            assert read(cursor=3, revision=old, limit=3)["items"] != first["items"]
            read(403, revision="other:abc")
            read(404, name="absent-icon")
            read(400, limit=51)
            meta = {
                "parcel-demo": {
                    "label": {"vi": "Kiện hàng", "en": "Parcel"},
                    "category": "delivery",
                    "keywords": ["đóng gói"],
                }
            }

            def write(entries):
                return mcp_call(
                    ctx,
                    base,
                    token,
                    "write_theme_files",
                    dict(
                        slug=slug,
                        files=[dict(path=k, content=v) for k, v in entries.items()],
                    ),
                )

            err, result = write(
                {
                    "icons/mail.svg": SPARK_SVG,
                    "icons/parcel-demo.svg": SPARK_SVG,
                    "icons.json": json.dumps(meta),
                }
            )
            assert not err, str(result)[:350]
            read(409, revision=old)
            for name in ("mail", "parcel-demo", "shopping-cart"):
                item = read(name=name)
                assert item == tool("list_theme_icons", slug=slug, name=name)
                icon = item["items"][0]
                assert icon["override"] == (name == "mail")
                assert icon["source"] == (
                    "core" if name == "shopping-cart" else "theme"
                )
                assert "<svg" in icon["svg"]
                if name == "parcel-demo":
                    assert icon["keywords"] == ["đóng gói"]
            for bad in [
                '{"unknown":{}}',
                '{"mail":{"svg":"<svg/>"}}',
                '{"mail":{},"mail":{}}',
            ]:
                assert write({"icons.json": bad})[0]
            assert read(name="parcel-demo")["items"][0]["category"] == "delivery"
            active = api_json(admin, "GET", base, "/api/admin/builder/icons")
            assert all(x["name"] != "parcel-demo" for x in active["icons"])
            print(
                "PASS draft isolation, authorization, metadata, pagination, stale revisions, override, REST and MCP parity"
            )
            browser.close()
    finally:
        stop_server(proc)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, required=True)
    binary = parser.parse_args().binary.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        verify(binary, pathlib.Path(tmp).resolve())
    print(run_suite(binary))
