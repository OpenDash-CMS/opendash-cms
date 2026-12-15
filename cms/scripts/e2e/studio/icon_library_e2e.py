"""Verify discovery on an unpublished folder, then run the Studio icon round-trip."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import io
import subprocess
import zipfile
import json
import pathlib
import secrets
import tempfile
from urllib.parse import urlencode

from playwright.sync_api import sync_playwright
from e2e_helpers import admin_login, api_json, stop_server
from remote_website_builder_e2e import launch_e2e_server, mint_preset_token, mcp_call
from block_field_sets_wave2_e2e import SPARK_SVG, run_suite, build_wave2_theme_zip


def check_templates(binary):
    with tempfile.TemporaryDirectory() as directory:
        with zipfile.ZipFile(io.BytesIO(build_wave2_theme_zip())) as theme:
            theme.extractall(directory)
        root = pathlib.Path(directory)
        path = root / "index.html"
        original = path.read_text()
        for include in [False, True]:
            target = path
            if include:
                target = root / "partials/test.html"
                target.parent.mkdir()
                path.write_text(
                    original.replace("Home", '{% include "partials/test.html" %}')
                )
            for args, valid in [
                ('"mail", "w-4"', True),
                ('"mail", class="w-4"', True),
                ('"mail", "a", class="b"', False),
                ('"mail", bad="a"', False),
                ('"mail", class="bad!"', False),
            ]:
                call = "{{ od_icon(" + args + ") }}"
                target.write_text(call if include else original.replace("Home", call))
                r = subprocess.run(
                    [binary, "check", "theme", directory],
                    capture_output=True,
                    text=True,
                )
                assert (r.returncode == 0) == valid, (
                    include,
                    args,
                    r.stdout[:300],
                    r.stderr[:300],
                )
    print("PASS helper class arguments in documents and partials")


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
            csrf = admin_login(admin, base, "admin", password)
            editor = browser.new_context()
            api_json(
                admin,
                "POST",
                base,
                "/api/admin/users",
                dict(username="icon_editor", password=password, role="editor"),
                csrf,
                expected=201,
            )
            api_json(
                editor,
                "POST",
                base,
                "/auth/login",
                dict(username="icon_editor", password=password),
            )
            assert editor.request.get(base + "/api/admin/builder/icons").status == 200
            token = mint_preset_token(binary, site, "icons", "full_stack_developer")
            ctx = browser.new_context()
            slug = "icons-preview"

            def tool(method, **args):
                err, value = mcp_call(ctx, base, token, method, args)
                assert not err, (method, str(value)[:350])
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

            def scoped(scopes):
                result = subprocess.check_output(
                    [
                        binary,
                        "--site",
                        site,
                        "token",
                        "create",
                        "--name",
                        "icon-test-" + secrets.token_hex(3),
                        "--user",
                        "admin",
                        "--preset",
                        "custom",
                        "--scopes",
                        scopes,
                        "--expires-days",
                        "1",
                        "--json",
                    ]
                )
                return json.loads(result)["token"]

            denied = scoped("content:read,mcp:access")
            assert (
                ctx.request.get(
                    path, headers={"Authorization": "Bearer " + denied}
                ).status
                == 403
            )
            assert mcp_call(ctx, base, denied, "list_theme_icons", dict(slug=slug))[0]
            reader = scoped("site:read,mcp:access")
            assert not mcp_call(
                ctx, base, reader, "list_theme_icons", dict(slug=slug, limit=1)
            )[0]
            assert mcp_call(
                ctx,
                base,
                reader,
                "write_theme_files",
                dict(slug=slug, files=[dict(path="icons.json", content="{}")]),
            )[0]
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
    check_templates(binary)
    with tempfile.TemporaryDirectory() as tmp:
        verify(binary, pathlib.Path(tmp).resolve())
    print(run_suite(binary))
