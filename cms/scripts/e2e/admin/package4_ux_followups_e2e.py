#!/usr/bin/env python3
"""Two package-4 UX regressions against a disposable native site in Chrome."""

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
import tempfile
from playwright.sync_api import expect, sync_playwright
from admin_ops_ux_journeys import PLUGIN, seed_plugin
from e2e_helpers import admin_login, api_json, confirm_dialog, launch_server, stop_server


def run(binary, artifacts):
    artifacts.mkdir(parents=True, exist_ok=True)
    checks = {}
    with tempfile.TemporaryDirectory(prefix="opendash-package4-ux-") as directory:
        root = pathlib.Path(directory)
        seed_plugin(root)
        manifest_path = root / "plugins" / PLUGIN / "manifest.json"
        manifest = json.loads(manifest_path.read_text())
        manifest["declarations"]["content_types"][0]["rewrite_base"] = "plugin-records"
        manifest_path.write_text(json.dumps(manifest))
        process, base = launch_server(binary, root)
        try:
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch(channel="chrome", headless=True)
                ctx = browser.new_context(viewport={"width": 1440, "height": 1000})
                api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Package4-UX-Password-123!"}, expected=201)
                csrf = admin_login(ctx, base, "admin", "Package4-UX-Password-123!", cms_locale="en")
                page = ctx.new_page()
                errors = []
                page.on("pageerror", lambda error: errors.append(str(error)))
                page.goto(base + "/admin/#/plugins")
                card = page.locator(f'[data-plugin-id="{PLUGIN}"]')
                expect(card).to_be_visible()
                plugin = next(p for p in api_json(ctx, "GET", base, "/api/admin/plugins") if p["id"] == PLUGIN)
                assert plugin["cas_version"] == 0
                expect(card.get_by_role("button", name="Uninstall", exact=True)).to_have_count(0)
                checks["discovered_folder_has_no_uninstall"] = "PASS"
                page.screenshot(path=str(artifacts / "discovered-folder.png"), full_page=True)

                api_json(ctx, "POST", base, f"/api/admin/plugins/{PLUGIN}/enable", {}, csrf)
                catalog = api_json(ctx, "GET", base, "/api/admin/content-types")
                content_type = next(item for item in catalog if item["descriptor"]["key"] == "ops_record")
                assert content_type["provider_rewrite_base"] == "plugin-records"
                entry = api_json(ctx, "POST", base, "/api/admin/content-types/ops_record/entries", {"title": "UX record", "slug": "ux-record", "values": {"note": "Keep content"}}, csrf, expected=201)
                settings = api_json(ctx, "GET", base, "/api/admin/settings/permalinks")
                draft = {key: settings[key] for key in ("post_structure", "content_type_bases", "taxonomy_bases")}
                draft["content_type_bases"]["ops_record"] = "saved-records"
                api_json(ctx, "PUT", base, "/api/admin/settings/permalinks", draft, csrf, {"If-Match": f'"v{settings["version"]}"'})
                catalog = api_json(ctx, "GET", base, "/api/admin/content-types")
                content_type = next(item for item in catalog if item["descriptor"]["key"] == "ops_record")
                assert content_type["rewrite_base"] == "saved-records"
                assert content_type["provider_rewrite_base"] == "plugin-records"
                checks["provider_metadata_survives_site_override"] = "PASS"

                provider_before = ctx.request.get(base + "/plugin-records/ux-record", max_redirects=0)
                assert provider_before.status == 301
                redirect_before = provider_before.headers["location"]
                assert redirect_before.endswith("/saved-records/ux-record")
                page.goto(base + "/admin/#/settings/permalinks")
                preview = page.get_by_test_id("permalink-live-preview")
                expect(preview).to_contain_text("/saved-records/sample-entry")
                page.get_by_role("tab", name="Custom post types", exact=False).click()
                modes = page.locator('input[name="cpt-mode-ops_record"]')
                assert modes.count() == 3
                modes.nth(0).check()
                expect(preview).to_contain_text("/plugin-records/sample-entry")
                expect(preview).not_to_contain_text("/saved-records/sample-entry")
                modes.nth(1).check()
                expect(preview).to_contain_text("/ops_record/sample-entry")
                modes.nth(2).check()
                page.get_by_label("CPT base ops_record", exact=True).fill("draft-records")
                expect(preview).to_contain_text("/draft-records/sample-entry")
                modes.nth(0).check()
                expect(preview).to_contain_text("/plugin-records/sample-entry")
                # Editing only the preview must leave persisted settings and URLs alone.
                persisted = api_json(ctx, "GET", base, "/api/admin/settings/permalinks")
                assert persisted["content_type_bases"]["ops_record"] == "saved-records"
                public_before = ctx.request.get(base + "/saved-records/ux-record")
                assert public_before.status == 200
                provider_unsaved = ctx.request.get(base + "/plugin-records/ux-record", max_redirects=0)
                assert (provider_unsaved.status, provider_unsaved.headers.get("location")) == (301, redirect_before)
                checks["inherit_system_custom_preview_without_public_mutation"] = "PASS"
                page.screenshot(path=str(artifacts / "inherited-preview.png"), full_page=True)
                page.get_by_role("button", name="Save permalinks", exact=True).click()
                expect(page.get_by_test_id("permalink-settings").get_by_role("status")).to_contain_text("Permalinks saved")
                assert "ops_record" not in api_json(ctx, "GET", base, "/api/admin/settings/permalinks")["content_type_bases"]
                assert ctx.request.get(base + "/plugin-records/ux-record").status == 200
                checks["save_inherit_uses_canonical_provider_path"] = "PASS"

                api_json(ctx, "POST", base, f"/api/admin/plugins/{PLUGIN}/disable", {}, csrf)
                page.goto(base + "/admin/#/plugins")
                expect(card).to_be_visible()
                uninstall = card.get_by_role("button", name="Uninstall", exact=True)
                expect(uninstall).to_be_enabled()
                uninstall.click()
                confirm_dialog(page, "confirm-delete-plugin")
                expect(card).to_have_count(0)
                with __import__('sqlite3').connect(root / "database/opendash.sqlite") as db:
                    assert db.execute("SELECT COUNT(*) FROM content_entries WHERE id=?", (entry["id"],)).fetchone()[0] == 1
                assert manifest_path.is_file()
                checks["installed_folder_uninstall_preserves_content_and_source"] = "PASS"
                page.reload()
                expect(card).to_be_visible()
                expect(card.get_by_role("button", name="Uninstall", exact=True)).to_have_count(0)
                checks["rediscovered_source_has_no_uninstall"] = "PASS"
                assert errors == [], errors
                checks["no_javascript_page_errors"] = "PASS"
                browser.close()
        finally:
            stop_server(process)
    (artifacts / "summary.json").write_text(json.dumps(checks, indent=2))
    print(json.dumps(checks, indent=2), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=pathlib.Path)
    parser.add_argument("--artifact-dir", required=True, type=pathlib.Path)
    args = parser.parse_args()
    run(args.binary.resolve(), args.artifact_dir.resolve())
