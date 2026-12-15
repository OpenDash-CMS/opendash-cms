#!/usr/bin/env python3
"""Format-2 direct package & calendar media E2E Chrome checks on an isolated site."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import io
import json
from pathlib import Path
import sqlite3
import tempfile
import zipfile

from e2e_helpers import admin_login, api_json, launch_server, make_png, stop_server


def package_zip(kind: str, version: str = "1.0.0", changed: bool = False) -> bytes:
    directory = Path(__file__).resolve().parents[3] / "examples" / (
        "themes/theme-js-starter" if kind == "theme" else "plugins/plugin-js-example"
    )
    out = io.BytesIO()
    manifest = "theme.json" if kind == "theme" else "manifest.json"
    with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_STORED) as archive:
        for path in sorted(directory.rglob("*")):
            if not path.is_file() or path.name.startswith(".") or (kind == "theme" and path.name == "README.md"):
                continue
            name = path.relative_to(directory).as_posix()
            data = path.read_bytes()
            if name == manifest:
                value = json.loads(data)
                value["version"] = version
                data = json.dumps(value).encode()
            if changed and name == "assets/style.css":
                data += b"\n/* updated storage fixture */\n"
            archive.writestr(name, data)
    return out.getvalue()


def package_lifecycle_checks(ctx, base: str, csrf: str, root: Path) -> None:
    def request(method: str, path: str, expected: int = 200, data=None, match=None, binary: bool = False, extra_headers=None):
        headers = {"Origin": base, "X-CSRF-Token": csrf}
        headers.update(extra_headers or {})
        if match is not None:
            headers["If-Match"] = match
        if data is not None:
            headers["Content-Type"] = "application/zip" if binary else "application/json"
        response = ctx.request.fetch(base + path, method=method, headers=headers, data=data)
        assert response.status == expected, (method, path, response.status, response.text())
        return response

    def themes():
        return request("GET", "/api/admin/themes").json()

    def theme(theme_id: str):
        return next(p for p in themes()["items"] if p["package_id"] == theme_id)

    def activate(theme_id: str):
        version = themes()["active"]["selection_version"]
        request("PUT", "/api/admin/themes/active", data=json.dumps({"theme_id": theme_id}), match=f'"theme-selection-{version}"')

    request("POST", "/api/admin/themes", expected=201, data=package_zip("theme"), binary=True)
    activate("theme-js-starter")
    assert request("GET", "/p/theme-js-starter/hello").status == 200
    original = theme("theme-js-starter")
    old_url = "/theme/package/" + original["id_key"] + "/assets/style.css?v=" + original["content_digest"]
    request("GET", old_url)
    target = "/api/admin/themes/package/" + original["id_key"]
    request("PUT", target, data=package_zip("theme", "1.1.0", True), match=f'"pkg-{original["install_generation"]}"', binary=True)
    request("PUT", target, expected=412, data=package_zip("theme", "1.1.0", True), match=f'"pkg-{original["install_generation"]}"', binary=True)
    refreshed = request("GET", old_url, expected=200)
    assert "updated storage fixture" in refreshed.text(), refreshed.text()
    current = theme("theme-js-starter")
    folder = root / "themes" / current["folder_slug"]
    held = root / "held-theme"
    folder.rename(held)
    try:
        assert themes()["active"]["theme_id"] == "theme-js-starter"
        assert theme("theme-js-starter")["availability"] == "missing"
        response = ctx.request.get(base + "/p/theme-js-starter/hello")
        assert response.status in (404, 503), response.text()
        request("GET", "/")
    finally:
        held.rename(folder)

    activate("opendash-starter")
    version = themes()["active"]["selection_version"]
    request("DELETE", target + "?selection_version=" + str(version), match=f'"pkg-{current["install_generation"]}"')
    assert not folder.exists()
    request("POST", "/api/admin/themes", expected=201, data=package_zip("theme", "1.1.0"), binary=True)
    assert theme("theme-js-starter")["install_generation"] > current["install_generation"]
    installed = theme("theme-js-starter")
    version = themes()["active"]["selection_version"]
    endpoint = target + "/unregister"
    request("POST", endpoint, expected=428, match=f'"pkg-{installed["install_generation"]}"')
    request("POST", endpoint, expected=412, match=f'"pkg-{installed["install_generation"]}"', extra_headers={"X-Theme-Selection-Version": str(version - 1)})
    result = request("POST", endpoint, match=f'"pkg-{installed["install_generation"]}"', extra_headers={"X-Theme-Selection-Version": str(version)}).json()
    assert result["unregistered"] and result["files_preserved"] and folder.is_dir()
    assert not theme("theme-js-starter")["registered"]
    activate("theme-js-starter")
    assert theme("theme-js-starter")["install_generation"] > installed["install_generation"]
    activate("opendash-starter")

    request("POST", "/api/admin/plugins", expected=201, data=package_zip("plugin"), binary=True)
    request("POST", "/api/admin/plugins/plugin-js-example/enable")
    assert request("GET", "/p/plugin-js-example/status").status == 200
    echo = request("POST", "/api/public/p/plugin-js-example/echo", data=json.dumps({"ping": True})).json()
    assert echo["hits"] == 1

    plugin = next(p for p in request("GET", "/api/admin/plugins").json() if p["id"] == "plugin-js-example")
    request("DELETE", "/api/admin/plugins/plugin-js-example", expected=409, match=f'"{plugin["cas_version"]}"')
    request("POST", "/api/admin/plugins/plugin-js-example/disable")
    plugin = next(p for p in request("GET", "/api/admin/plugins").json() if p["id"] == "plugin-js-example")
    request("DELETE", "/api/admin/plugins/plugin-js-example", match=f'"{plugin["cas_version"]}"')
    with sqlite3.connect(root / "database/opendash.sqlite") as db:
        assert db.execute("SELECT value_json FROM plugin_kv WHERE key='echo_hits'").fetchone()[0] == "1"

    request("POST", "/api/admin/plugins", expected=201, data=package_zip("plugin"), binary=True)
    plugin = next(p for p in request("GET", "/api/admin/plugins").json() if p["id"] == "plugin-js-example")
    assert not plugin["enabled"]
    request("PUT", "/api/admin/plugins/plugin-js-example/package", data=package_zip("plugin", "1.1.0"), match=f'"pkg-{plugin["install_generation"]}"', binary=True)
    plugin = next(p for p in request("GET", "/api/admin/plugins").json() if p["id"] == "plugin-js-example")
    folder = root / "plugins" / plugin["folder_slug"]
    result = request("POST", "/api/admin/plugins/plugin-js-example/unregister", match=f'"{plugin["cas_version"]}"').json()
    assert result["unregistered"] and result["files_preserved"] and folder.is_dir()
    discovered = next(p for p in request("GET", "/api/admin/plugins").json() if p["id"] == "plugin-js-example")
    assert not discovered["registered"] and discovered["install_generation"] == 0
    enabled = request("POST", "/api/admin/plugins/plugin-js-example/enable").json()
    assert enabled["enabled"] and enabled["install_generation"] > plugin["install_generation"]
    listed = next(p for p in request("GET", "/api/admin/plugins").json() if p["id"] == "plugin-js-example")
    assert enabled["cas_version"] == listed["cas_version"]
    status_after = request("GET", "/p/plugin-js-example/status").json()
    assert status_after["echo_hits"] == 1


def browser_checks(binary: Path, root: Path, artifacts: Path) -> None:
    from playwright.sync_api import expect, sync_playwright

    proc, base = launch_server(binary, root)
    errors: list[str] = []
    try:
        with sqlite3.connect(root / "database/opendash.sqlite") as db:
            assert db.execute("SELECT format FROM site_storage_layout WHERE id=1").fetchone()[0] == 2
        assert not (root / "runtime/storage-aliases.json").exists()

        with sync_playwright() as pw:
            browser = pw.chromium.launch(channel="chrome", headless=True)
            ctx = browser.new_context(viewport={"width": 1440, "height": 1000})
            api_json(
                ctx,
                "POST",
                base,
                "/auth/setup",
                {"username": "admin", "password": "Storage-Format2-Test-123!"},
                expected=201,
            )
            csrf = admin_login(ctx, base, "admin", "Storage-Format2-Test-123!", cms_locale="en")
            themes = api_json(ctx, "GET", base, "/api/admin/themes")
            assert themes["storage_format"] == 2
            assert len({p["package_id"] for p in themes["items"]}) == len(themes["items"])
            assert "revisions" not in themes
            active = themes["active"]["theme_id"]
            current = next(p for p in themes["items"] if p["package_id"] == active)
            css = "assets/style.css"

            retired_css = ctx.request.get(f'{base}/theme/{current["content_digest"]}/{css}')
            assert retired_css.status == 404, retired_css.status
            pkg_css = ctx.request.get(
                f'{base}/theme/package/{current["id_key"]}/{css}?v={current["content_digest"]}'
            )
            new_css = ctx.request.get(f'{base}/themes/{current["folder_slug"]}/{css}')
            assert pkg_css.status == new_css.status == 200
            expected_bytes = (root / "themes" / current["folder_slug"] / css).read_bytes()
            assert pkg_css.body() == new_css.body() == expected_bytes

            response = ctx.request.delete(
                base + "/api/admin/themes/package/" + current["id_key"] + "?selection_version=" + str(themes["active"]["selection_version"]),
                headers={"Origin": base, "X-CSRF-Token": csrf, "If-Match": f'"pkg-{current["install_generation"]}"'},
            )
            assert response.status == 409, response.text()

            upload = ctx.request.post(
                base + "/api/admin/media",
                headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "image/png", "X-File-Name": "phong-khach.png"},
                data=make_png(77, 50, 30),
            )
            assert upload.status == 201, upload.text()
            item = upload.json()
            assert ctx.request.get(base + "/api/admin/media/" + item["id"] + "/file").status == 200
            public = ctx.request.get(base + "/media/" + item["id"] + "/file")
            assert public.status in (403, 404), public.status
            with sqlite3.connect(root / "database/opendash.sqlite") as db:
                path, thumb = db.execute(
                    "SELECT original_relative_path,thumbnail_relative_path FROM media_assets WHERE id=?",
                    (item["id"],),
                ).fetchone()
                assert len(Path(path).parts) == 3 and thumb.endswith("-thumbnail.png")
                assert Path(path).parent == Path(thumb).parent

            package_lifecycle_checks(ctx, base, csrf, root)
            page = ctx.new_page()
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.goto(base + "/admin/#/themes")
            expect(page.get_by_test_id("theme-v1-revisions")).to_be_visible(timeout=20000)
            assert "Select a revision" not in page.locator("body").inner_text()
            page.screenshot(path=str(artifacts / "themes.png"), full_page=True)
            page.goto(base + "/admin/#/media")
            page.wait_for_timeout(500)
            page.screenshot(path=str(artifacts / "media.png"), full_page=True)
            assert not errors, errors
            browser.close()
    finally:
        stop_server(proc)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--legacy-fixture", required=False, type=Path)
    parser.add_argument("--artifacts", required=True, type=Path)
    parser.add_argument("--skip-browser", action="store_true")
    parser.add_argument("--browser-only", action="store_true")
    args = parser.parse_args()
    args.binary = args.binary.resolve()
    args.artifacts.mkdir(parents=True, exist_ok=True)
    if args.skip_browser:
        print(json.dumps({"chrome": "SKIPPED"}, indent=2))
        return
    with tempfile.TemporaryDirectory(prefix="opendash-direct-storage-") as temporary:
        root = Path(temporary) / "site"
        root.mkdir(parents=True, exist_ok=True)
        browser_checks(args.binary, root, args.artifacts)
    checks = {"chrome_format2_package_lifecycle_and_calendar_media": "PASS"}
    (args.artifacts / "results.json").write_text(json.dumps(checks, indent=2) + "\n")
    print(json.dumps(checks, indent=2))


if __name__ == "__main__":
    main()
