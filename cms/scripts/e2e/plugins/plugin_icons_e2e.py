"""Synthetic schema 4 packages and a temporary site only."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import secrets
import subprocess
import tempfile
from urllib.parse import urlencode
import zipfile

from playwright.sync_api import expect, sync_playwright
from block_field_sets_wave2_e2e import activate_theme, build_wave2_theme_zip, SPARK_SVG
from e2e_helpers import admin_login, api_json, stop_server
from remote_website_builder_e2e import launch_e2e_server, mint_preset_token, mcp_call

FIRST, SECOND = "parcel-one", "parcel-two"


def key(owner):
    return "p-" + hashlib.sha256(owner.encode()).hexdigest()[:24] + "-parcel"


def package(owner, version="1.0.0", duplicate=None):
    svg = SPARK_SVG.replace("M12 2", "M11 2" if version == "1.0.0" else "M10 2")
    data = json.dumps(
        dict(
            id=owner,
            version=version,
            api_version=1,
            manifest_schema=4,
            min_host_version="0.1.1",
            name="Icon demo",
            description="Icons",
            entrypoint="plugin.js",
            permissions={},
            ui_icons=[dict(name="parcel", svg=svg, metadata=dict(label={"en": "Box"}))],
        )
    )
    if duplicate:
        import re

        # Both values must be valid, so a collapsing map would falsely pass.
        if duplicate == '"ui_icons": ':
            data = data.replace(duplicate, duplicate + "[], " + duplicate)
        elif duplicate == '"label": ':
            data = data.replace(duplicate, duplicate + "{}, " + duplicate)
        else:
            data = re.sub("(" + duplicate + '"[a-zA-Z]+")', r"\1, \1", data)
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as archive:
        archive.writestr("manifest.json", data)
        archive.writestr("plugin.js", "// Static artwork only.\n")
    return buf.getvalue()


def check_packages(binary, tmp):
    for index, duplicate in enumerate(
        (None, '"ui_icons": ', '"name": ', '"en": ', '"label": ')
    ):
        path = tmp / f"provider-{index}.zip"
        path.write_bytes(package(FIRST, duplicate=duplicate))
        folder = path.with_suffix("")
        with zipfile.ZipFile(path) as archive:
            archive.extractall(folder)
        for source in (path, folder):
            result = subprocess.run(
                [binary, "check", "plugin", source], capture_output=True, timeout=60
            )
            assert (result.returncode == 0) == (duplicate is None), (
                source.name,
                result.stderr[:200],
            )


def theme():
    out = io.BytesIO()
    helper = '{{ od_icon("' + key(FIRST) + '") }}'
    with (
        zipfile.ZipFile(io.BytesIO(build_wave2_theme_zip())) as original,
        zipfile.ZipFile(out, "w") as target,
    ):
        for item in original.namelist():
            text = original.read(item).decode()
            if item == "template-part/header.html":
                text = text.replace("Wave2Hdr", "Wave2Hdr" + helper)
            if item == "page.html":
                text = text.replace("<main>", "<main><aside>" + helper + "</aside>")
            target.writestr(item, text)
    return out.getvalue()


def exercise(binary, root, base, browser):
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
    csrf = admin_login(admin, base, "admin", password, cms_locale="en")
    token = mint_preset_token(binary, root, "icons", "full_stack_developer")
    ctx = browser.new_context()
    slug = "icons-preview"

    def upload(path, data, gen=None):
        headers = {
            "Origin": base,
            "X-CSRF-Token": csrf,
            "Content-Type": "application/zip",
        }
        if gen:
            headers["If-Match"] = f'"pkg-{gen}"'
        r = admin.request.fetch(
            base + "/api/admin/" + path,
            method="PUT" if gen else "POST",
            data=data,
            headers=headers,
        )
        assert r.status == (200 if gen else 201), (r.status, r.text()[:200])

    def toggle(owner, enable=True):
        api_json(
            admin,
            "POST",
            base,
            f"/api/admin/plugins/{owner}/" + ("enable" if enable else "disable"),
            None,
            csrf,
        )

    def picker():
        return api_json(admin, "GET", base, "/api/admin/builder/icons")

    def read(status=200, **query):
        r = ctx.request.get(
            base + f"/api/v1/themes/{slug}/icons?" + urlencode(query),
            headers={"Authorization": "Bearer " + token},
        )
        assert r.status == status, (r.status, r.text()[:180])
        args = dict(slug=slug, **query)
        err, value = mcp_call(ctx, base, token, "list_theme_icons", args)
        assert err == (status != 200)
        if err:
            assert value["status"] == status
            if status == 409:
                assert value["code"] == "stale_revision"
        else:
            assert value == r.json()
        call = dict(
            jsonrpc="2.0",
            id=1,
            method="tools/call",
            params=dict(name="list_theme_icons", arguments=args),
        )
        proc = subprocess.run(
            [binary, "mcp"],
            env=dict(
                os.environ,
                OPENDASH_SITE_ROOT=str(root),
                OPENDASH_TOKEN=token,
                OPENDASH_URL=base,
            ),
            input=json.dumps(call) + "\n",
            text=True,
            capture_output=True,
            timeout=60,
            check=True,
        )
        result = json.loads(proc.stdout)["result"]
        assert (
            bool(result.get("isError")) == err
            and json.loads(result["content"][0]["text"]) == value
        )
        return value

    assert not mcp_call(
        ctx,
        base,
        token,
        "fork_theme",
        dict(source_slug="opendash-starter", new_slug=slug, name="Icons preview"),
    )[0]
    upload("themes", theme())
    activate_theme(admin, base, csrf, "wave2-e2e-theme")
    old = read(limit=1)["revision"]
    for owner in (FIRST, SECOND):
        upload("plugins", package(owner))
        toggle(owner)
    read(409, revision=old, cursor=1)
    read(403, revision="other:bad")
    read(404, name="absent")
    k = key(FIRST)
    catalog = picker()
    assert catalog["plugin_icons_version"] == 1 and not catalog["plugin_icons_partial"]
    rows = [x for x in catalog["icons"] if x["source"] == "plugin"]
    assert {x["owner_id"] for x in rows} == {FIRST, SECOND}, rows
    assert all(x["name"] != k for x in catalog["theme_icons"])
    first = read(name=k)
    assert (
        first["items"][0]["owner_id"] == FIRST and "M11 2" in first["items"][0]["svg"]
    )
    assert not mcp_call(
        ctx,
        base,
        token,
        "write_theme_files",
        dict(
            slug=slug, files=[dict(path=f"icons/{key(SECOND)}.svg", content=SPARK_SVG)]
        ),
    )[0]
    shadow = read(name=key(SECOND))["items"][0]
    assert shadow["source"] == "theme" and "owner_id" not in shadow

    entries = "/api/admin/content-types/page/entries"
    entry = api_json(
        admin,
        "POST",
        base,
        entries,
        dict(title="Icon demo", slug="icon-demo", values={}),
        csrf,
        expected=201,
    )
    eid = entry["id"]
    doc = {
        "schema_version": 1,
        "blocks": [
            dict(
                id="icon-demo",
                block_id="core/icon",
                props=dict(
                    icon="star",
                    link={
                        "url": "/parcel",
                        "label": "Parcel",
                        "new_tab": False,
                        "nofollow": False,
                    },
                ),
            )
        ],
    }
    api_json(
        admin,
        "PUT",
        base,
        f"/api/admin/entries/page/{eid}/builder",
        doc,
        csrf,
        {"If-Match": f'"v{entry["version"]}"'},
    )
    page = admin.new_page()
    page.goto(f"{base}/admin/#/studio/entry/page/{eid}", wait_until="networkidle")
    page.locator('[role="treeitem"][data-node-id="icon-demo"]').first.dblclick()
    ctrl = page.get_by_test_id("field-icon-icon")
    ctrl.get_by_role("button", name="Choose icon").click()
    ctrl.locator("select").first.select_option("plugin")
    search = ctrl.locator('input[type="search"]')
    search.fill("parcel")
    expect(ctrl.locator("button[aria-pressed]")).to_have_count(2)
    search.fill(FIRST)
    page.evaluate(
        "() => {window.dispatchEvent(new Event('focus'));window.dispatchEvent(new Event('focus'))}"
    )
    expect(ctrl.locator("button[aria-pressed]")).to_have_count(1)
    ctrl.locator("button[aria-pressed]").click()
    with page.expect_response(
        lambda r: r.request.method == "PUT" and "/builder" in r.url and r.status == 200
    ):
        page.get_by_test_id("studio-save-draft-btn").click()
    current = api_json(admin, "GET", base, f"{entries}/{eid}")
    api_json(
        admin,
        "POST",
        base,
        f"{entries}/{eid}/publication",
        dict(status="published"),
        csrf,
        {"If-Match": f'"v{current["version"]}"'},
    )

    def public(present):
        for _ in range(2):
            r = ctx.request.get(base + "/icon-demo")
            assert r.status == 200
            text = r.text()
            assert "Wave2Hdr" in text and ("<aside><svg" in text) == present
            assert ('href="/parcel"' in text) == present
            assert ("Wave2Hdr<svg" in text) == present

    public(True)
    toggle(FIRST, False)
    public(False)
    read(404, name=k)
    page.reload(wait_until="networkidle")
    expect(page.frame_locator("#canvas").get_by_text(f"[? {k}]").first).to_be_visible(
        timeout=15000
    )
    plugin = next(
        p
        for p in api_json(admin, "GET", base, "/api/admin/plugins")
        if p["id"] == FIRST
    )
    upload(
        f"plugins/{FIRST}/package",
        package(FIRST, "1.1.0"),
        plugin["install_generation"],
    )
    toggle(FIRST)
    updated = read(name=k)
    assert "M10 2" in updated["items"][0]["svg"]
    public(True)
    toggle(FIRST, False)
    plugin = next(
        p
        for p in api_json(admin, "GET", base, "/api/admin/plugins")
        if p["id"] == FIRST
    )
    api_json(
        admin,
        "DELETE",
        base,
        f"/api/admin/plugins/{FIRST}",
        None,
        csrf,
        {"If-Match": f'"{plugin["cas_version"]}"'},
    )
    public(False)
    upload("plugins", package(FIRST))
    toggle(FIRST)
    public(True)
    print(
        "PASS plugin packages, REST, HTTP/stdio MCP, picker, template, part, preview and lifecycle"
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    binary = parser.parse_args().binary.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        check_packages(binary, Path(tmp))
        root = Path(tmp) / "site"
        root.mkdir()
        proc, base = launch_e2e_server(binary, root)
        try:
            with sync_playwright() as pw:
                exercise(binary, root, base, pw.chromium.launch())
        finally:
            stop_server(proc)
