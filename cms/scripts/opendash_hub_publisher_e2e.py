#!/usr/bin/env python3
"""Chrome Playwright E2E for Official OpenDash Hub Publisher (#/tools/hub-publisher).

Tests the real UI end-to-end flow:
1. Theme & Plugin release .zip upload -> private hub-vault/
2. Publishing core_release (0.2.1) reflected live on /download
3. Browser-native WebCrypto Ed25519 signing using an authentic ring .pk8 key -> /updates/v1/*
4. Cloud ZIP import + publish + sync -> /templates, /templates/<slug>, and /cloud-library/v1/index.json
"""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import zipfile

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import admin_login, api_json, free_port, stop_server, wait_for_health

ROOT = pathlib.Path(__file__).resolve().parents[2]
THEME_DIR = ROOT / "cms" / "examples" / "themes" / "opendashcms-theme"
DEFAULT_BINARY = ROOT / "cms" / "target" / "debug" / "opendash"
RESERVED_PORTS = {18766, 10002, 18964}


def package_dir_zip(theme_dir: pathlib.Path) -> bytes:
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zf:
        for path in sorted(theme_dir.rglob("*")):
            if not path.is_file() or path.name in {"README.md", ".DS_Store"}:
                continue
            zf.write(path, path.relative_to(theme_dir).as_posix())
    return out.getvalue()


def build_theme_release_zip(pkg_id: str, version: str) -> bytes:
    manifest = {
        "manifest_version": 1,
        "theme_id": pkg_id,
        "name": "Hub E2E Sample Theme",
        "version": version,
        "design_tokens": {"colors": {"primary": "#111111"}},
        "templates": [
            {"kind": "index", "file": "index.html"},
            {"kind": "page", "file": "page.html"},
        ],
    }
    head = (
        '<!doctype html><html><head><meta charset="utf-8">'
        '<meta name="viewport" content="width=device-width,initial-scale=1">'
        "{{ od_head() }}</head><body>"
    )
    index_html = (
        head + '<main><h1>{{ site.title }}</h1><!-- od:layout {"key":"main"} --><!-- /od:layout --></main>'
        "{{ od_footer() }}</body></html>"
    )
    page_html = (
        head + '<main><!-- od:layout {"key":"main"} -->'
        '<!-- od:core/section {"id":"fix-sec","props":{}} -->'
        '<!-- od:core/row {"id":"fix-row","props":{}} -->'
        '<!-- od:core/column {"id":"fix-col","props":{}} -->'
        '<!-- od:core/entry-content {"id":"fix-content","props":{"prose_style":"none"}} /-->'
        "<!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->"
        "<!-- /od:layout --></main>{{ od_footer() }}</body></html>"
    )
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("theme.json", json.dumps(manifest, indent=2))
        zf.writestr("index.html", index_html)
        zf.writestr("page.html", page_html)
    return buf.getvalue()


def build_plugin_v4_zip(pkg_id: str, version: str) -> bytes:
    manifest = {
        "id": pkg_id,
        "version": version,
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": "0.1.0",
        "name": "Hub E2E Sample Plugin",
        "entrypoint": "plugin.js",
        "permissions": {},
        "public_assets": [],
        "routes": [],
    }
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("manifest.json", json.dumps(manifest, indent=2))
        zf.writestr("plugin.js", "export function onLoad() {}")
    return buf.getvalue()


def build_cloud_template_zip(slug: str, title: str) -> bytes:
    payload = {
        "schema_version": 1,
        "slug": slug,
        "title": title,
        "kind": "section",
        "category": "hero",
        "collection": "token-first-starter",
        "description": f"Imported via Hub E2E: {title}",
        "assets": [],
        "document": {
            "schema_version": 1,
            "blocks": [
                {
                    "id": f"sec-{slug}",
                    "block_id": "core/section",
                    "props": {"tag": "section", "content_width": "wide"},
                    "children": [
                        {
                            "id": f"hd-{slug}",
                            "block_id": "core/heading",
                            "props": {"level": "h2", "text": title, "size": "2xl"},
                        }
                    ],
                }
            ],
        },
    }
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("package.json", json.dumps(payload, indent=2))
    return buf.getvalue()


def ensure_english_locale(ctx, origin: str, csrf: str) -> None:
    locs = api_json(ctx, "GET", origin, "/api/admin/locales")
    if not locs.get("multilingual_enabled"):
        locs = api_json(
            ctx, "PUT", origin, "/api/admin/locales/multilingual",
            {"enabled": True}, csrf, {"If-Match": f'"v{locs["version"]}"'},
        )
    if not any(item["code"] == "en" for item in locs["items"]):
        api_json(
            ctx, "POST", origin, "/api/admin/locales",
            {"code": "en", "label": "English"}, csrf, {"If-Match": f'"v{locs["version"]}"'},
            expected=201,
        )
        locs = api_json(ctx, "GET", origin, "/api/admin/locales")
    if locs["default_code"] != "en":
        api_json(
            ctx, "POST", origin, "/api/admin/locales/en/set-default",
            {}, csrf, {"If-Match": f'"v{locs["version"]}"'},
        )
        locs = api_json(ctx, "GET", origin, "/api/admin/locales")
    if locs.get("multilingual_enabled"):
        api_json(
            ctx, "PUT", origin, "/api/admin/locales/multilingual",
            {"enabled": False}, csrf, {"If-Match": f'"v{locs["version"]}"'},
        )


def publish_cpt_entry(ctx, origin: str, csrf: str, type_key: str, entry_id: int) -> None:
    got = api_json(ctx, "GET", origin, f"/api/admin/content-types/{type_key}/entries/{entry_id}")
    api_json(
        ctx, "POST", origin, f"/api/admin/content-types/{type_key}/entries/{entry_id}/publication",
        {"status": "published"}, csrf, {"If-Match": f'"v{got["version"]}"'},
    )


def run_e2e(binary: pathlib.Path) -> None:
    binary = binary.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="opendash-hub-pub-e2e-") as tmp:
        root_tmp = pathlib.Path(tmp).resolve()
        key_dir = root_tmp / "keys"
        site_root = root_tmp / "site"
        artifacts_dir = root_tmp / "artifacts"
        for d in (key_dir, site_root, artifacts_dir):
            d.mkdir(parents=True, exist_ok=True)

        keygen = subprocess.run(
            [str(binary), "updates", "keygen", "--out-dir", str(key_dir), "--force", "--json"],
            capture_output=True, text=True, check=True,
        )
        kp = json.loads(keygen.stdout)
        pk8_path = pathlib.Path(kp["private_key_path"])
        pub_hex = kp["public_key_hex"]

        theme_zip_bytes = build_theme_release_zip("hub-e2e-theme", "1.0.0")
        theme_sha = hashlib.sha256(theme_zip_bytes).hexdigest()
        theme_zip_path = artifacts_dir / "hub-e2e-theme.zip"
        plugin_zip_path = artifacts_dir / "hub-e2e-plugin.zip"
        cloud_zip_path = artifacts_dir / "hub-e2e-hero.zip"
        theme_zip_path.write_bytes(theme_zip_bytes)
        plugin_zip_path.write_bytes(build_plugin_v4_zip("hub-e2e-plugin", "1.0.0"))
        cloud_zip_path.write_bytes(build_cloud_template_zip("hub-e2e-hero", "Hub E2E Hero Section"))

        port = free_port()
        assert port not in RESERVED_PORTS
        origin = f"http://127.0.0.1:{port}"
        log_path = root_tmp / "opendash.log"

        env = os.environ.copy()
        env.update(
            OPENDASH_HOST="127.0.0.1",
            OPENDASH_PORT=str(port),
            OPENDASH_SITE_ROOT=str(site_root),
            OPENDASH_DB_PATH=str(site_root / "database" / "opendash.sqlite"),
            OPENDASH_PUBLIC_ORIGIN=origin,
            OPENDASH_UPDATES_ALLOW_LOOPBACK="1",
            OPENDASH_UPDATES_TEST_PUBKEY_HEX=pub_hex,
            OPENDASH_CLOUD_LIBRARY_URL=f"{origin}/cloud-library/v1/",
            OPENDASH_CLOUD_LIBRARY_ALLOW_LOOPBACK="1",
        )
        with log_path.open("wb") as lf:
            proc = subprocess.Popen([str(binary)], env=env, stdout=lf, stderr=subprocess.STDOUT)

        try:
            wait_for_health(origin, proc)
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel="chrome", headless=True)
                ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                api_json(ctx, "POST", origin, "/auth/setup", {"username": "admin", "password": "HubE2EPassword-123!"}, expected=201)
                csrf = admin_login(ctx, origin, "admin", "HubE2EPassword-123!", cms_locale="en")
                ensure_english_locale(ctx, origin, csrf)

                inst = ctx.request.post(
                    f"{origin}/api/admin/themes",
                    headers={"Origin": origin, "X-CSRF-Token": csrf, "Content-Type": "application/zip"},
                    data=package_dir_zip(THEME_DIR),
                )
                assert inst.status in (200, 201), inst.text()[:200]
                ver = api_json(ctx, "GET", origin, "/api/admin/themes")["active"]["selection_version"]
                api_json(ctx, "PUT", origin, "/api/admin/themes/active", {"theme_id": "opendashcms-theme"}, csrf, {"If-Match": f'"theme-selection-{ver}"'})

                # Seed download page + template_category + template_collection
                page_tok = api_json(ctx, "GET", origin, "/api/admin/content-types/page/entry-table")["schema_token"]
                dl_page = api_json(
                    ctx, "POST", origin, "/api/admin/content-types/page/entries/composite",
                    {"expected_schema_token": page_tok, "locale": "en", "title": "Download", "slug": "download", "publication_status": "draft", "page_layout_key": "full_width", "values": {"body": ""}},
                    csrf, expected=201,
                )["entry"]
                dl_pat = json.loads((THEME_DIR / "patterns/download-self-host.json").read_text(encoding="utf-8"))
                api_json(ctx, "PUT", origin, f'/api/admin/entries/page/{dl_page["id"]}/builder', {"schema_version": dl_pat["schema_version"], "blocks": dl_pat["blocks"]}, csrf, {"If-Match": f'"v{dl_page["version"]}"'})
                publish_cpt_entry(ctx, origin, csrf, "page", dl_page["id"])
                api_json(ctx, "POST", origin, "/api/admin/taxonomy/terms", {"kind": "template_category", "name": "Hero", "slug": "hero", "locale": "en"}, csrf, expected=201)
                api_json(ctx, "POST", origin, "/api/admin/taxonomy/terms", {"kind": "template_collection", "name": "Token-First", "slug": "token-first-starter", "locale": "en"}, csrf, expected=201)

                page = ctx.new_page()
                page_errors, console_errors, csp_violations = [], [], []
                page.on("pageerror", lambda e: page_errors.append(str(e)))
                page.on("console", lambda m: console_errors.append(m.text) if m.type == "error" and not m.location.get("url", "").endswith("/favicon.ico") else None)
                page.add_init_script("window.__csp = []; document.addEventListener('securitypolicyviolation', e => window.__csp.push(e.violatedDirective));")

                page.goto(f"{origin}/admin/#/tools/hub-publisher", wait_until="domcontentloaded")
                expect(page.locator('a[href="#/tools/hub-publisher"]')).to_be_visible(timeout=15000)
                expect(page.get_by_test_id("hub-prepare-updates-btn")).to_be_visible(timeout=15000)

                # 1. Upload Theme & Plugin ZIPs via UI
                page.get_by_test_id("hub-package-upload-input").set_input_files(str(theme_zip_path))
                page.get_by_test_id("hub-package-upload-btn").click()
                expect(page.locator("body")).to_contain_text("Stored theme release hub-e2e-theme v1.0.0 in Hub Vault.", timeout=15000)

                page.get_by_test_id("hub-package-upload-input").set_input_files(str(plugin_zip_path))
                page.get_by_test_id("hub-package-upload-btn").click()
                expect(page.locator("body")).to_contain_text("Stored plugin release hub-e2e-plugin v1.0.0 in Hub Vault.", timeout=15000)

                theme_id = api_json(ctx, "GET", origin, "/api/admin/content-types/theme_package/entry-table")["items"][0]["id"]
                plug_id = api_json(ctx, "GET", origin, "/api/admin/content-types/plugin_package/entry-table")["items"][0]["id"]
                publish_cpt_entry(ctx, origin, csrf, "theme_package", theme_id)
                publish_cpt_entry(ctx, origin, csrf, "plugin_package", plug_id)

                # 2. Publish core_release 0.2.1 -> verify dynamically reflected on /download
                rel_tok = api_json(ctx, "GET", origin, "/api/admin/content-types/core_release/entry-table")["schema_token"]
                rel = api_json(
                    ctx, "POST", origin, "/api/admin/content-types/core_release/entries/composite",
                    {
                        "expected_schema_token": rel_tok, "locale": "en", "title": "OpenDash CMS 0.2.1", "slug": "opendash-0-2-1",
                        "publication_status": "draft",
                        "values": {"body": "<p>Security update</p>", "release_version": "0.2.1", "security_advisory": True, "release_url": "https://github.com/thientran2359/opendash-cms/releases/tag/v0.2.1"},
                    },
                    csrf, expected=201,
                )["entry"]
                publish_cpt_entry(ctx, origin, csrf, "core_release", rel["id"])

                page.goto(f"{origin}/download", wait_until="networkidle")
                expect(page.locator("main")).to_contain_text("v0.2.1", timeout=10000)
                expect(page.locator("main")).to_contain_text("Security Advisory")

                # 3. WebCrypto Ed25519 signing on #/tools/hub-publisher
                page.goto(f"{origin}/admin/#/tools/hub-publisher", wait_until="domcontentloaded")
                expect(page.get_by_test_id("hub-prepare-updates-btn")).to_be_visible(timeout=15000)
                page.get_by_test_id("hub-prepare-updates-btn").click()
                expect(page.get_by_test_id("hub-pk8-file-input")).to_be_attached(timeout=10000)
                page.get_by_test_id("hub-pk8-file-input").set_input_files(str(pk8_path))
                page.get_by_test_id("hub-sign-publish-btn").click()
                expect(page.locator("body")).to_contain_text("Published signed Updates Feed sequence #1", timeout=15000)

                upd_idx = ctx.request.get(f"{origin}/updates/v1/index.json")
                assert upd_idx.status == 200
                upd_json = upd_idx.json()
                assert upd_json["sequence"] == 1 and upd_json["core"]["latest_version"] == "0.2.1", upd_json
                assert len(upd_json["packages"]) == 2, upd_json
                assert ctx.request.get(f"{origin}/updates/v1/index.json.sig").status == 200
                dl_pkg = ctx.request.get(f"{origin}/updates/v1/packages/themes/hub-e2e-theme-1.0.0.zip")
                assert dl_pkg.status == 200 and hashlib.sha256(dl_pkg.body()).hexdigest() == theme_sha

                # 4. Import Cloud Template ZIP + Publish + Sync + Public checks
                page.get_by_test_id("hub-template-import-input").set_input_files(str(cloud_zip_path))
                page.get_by_test_id("hub-template-import-btn").click()
                expect(page.locator("body")).to_contain_text("Imported draft Cloud Template", timeout=15000)
                tpl_id = api_json(ctx, "GET", origin, "/api/admin/content-types/cloud_template/entry-table")["items"][0]["id"]
                publish_cpt_entry(ctx, origin, csrf, "cloud_template", tpl_id)
                page.get_by_test_id("hub-sync-templates-btn").click()
                expect(page.locator("body")).to_contain_text("Synced Cloud Library feed", timeout=15000)

                cloud_idx = ctx.request.get(f"{origin}/cloud-library/v1/index.json")
                assert cloud_idx.status == 200 and any(i["slug"] == "hub-e2e-hero" for i in cloud_idx.json()["items"])
                page.goto(f"{origin}/templates", wait_until="networkidle")
                expect(page.locator('[data-cloud-card="hub-e2e-hero"]')).to_be_visible(timeout=15000)
                page.goto(f"{origin}/templates/hub-e2e-hero", wait_until="networkidle")
                expect(page.locator("main h1")).to_contain_text("Hub E2E Hero Section")

                csp = page.evaluate("window.__csp || []")
                overflow = page.evaluate("document.documentElement.scrollWidth - window.innerWidth")
                assert not page_errors, f"pageerrors: {page_errors}"
                assert not console_errors, f"console errors: {console_errors}"
                assert not csp, f"CSP violations: {csp}"
                assert overflow <= 0, f"horizontal overflow: {overflow}"
                ctx.close()
                browser.close()
        finally:
            stop_server(proc)

    print("PASS opendash_hub_publisher_e2e.py")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BINARY)
    args = parser.parse_args()
    run_e2e(args.binary)
    return 0


if __name__ == "__main__":
    sys.exit(main())
