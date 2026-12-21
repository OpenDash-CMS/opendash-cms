#!/usr/bin/env python3
"""Chrome Playwright E2E for Wave 2 P1-C: themes delete safety, Studio return, plugins/utilities/users UX."""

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
import pathlib
import shutil
import sys
import tempfile
import zipfile
from typing import Any

from playwright.sync_api import expect

SCRIPT_DIR = pathlib.Path(__file__).resolve().parents[2]
REPO_ROOT = SCRIPT_DIR.parent.parent

from e2e_helpers import (  # noqa: E402
    admin_login,
    api_json,
    launch_chrome_or_chromium,
    launch_server,
    managed_playwright,
    stop_playwright_safely,
    stop_server,
)


def default_binary() -> pathlib.Path:
    suffix = ".exe" if sys.platform == "win32" else ""
    return REPO_ROOT / "cms" / "target" / "debug" / f"opendash{suffix}"


def assert_zero_overflow(page: Any, label: str) -> None:
    metrics = page.evaluate(
        "() => ({ scrollWidth: document.documentElement.scrollWidth, clientWidth: document.documentElement.clientWidth })"
    )
    assert metrics["scrollWidth"] <= metrics["clientWidth"], (
        f"Horizontal overflow at {label}: {metrics['scrollWidth']} > {metrics['clientWidth']}"
    )


def seed_folder_theme(root: pathlib.Path, slug: str, name: str) -> pathlib.Path:
    src = REPO_ROOT / "cms" / "examples" / "themes" / "theme-js-starter"
    dst = root / "themes" / slug
    shutil.copytree(src, dst)
    manifest = json.loads((dst / "theme.json").read_text(encoding="utf-8"))
    manifest["theme_id"] = slug
    manifest["name"] = name
    (dst / "theme.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    return dst


def make_theme_zip(slug: str, name: str) -> bytes:
    src = REPO_ROOT / "cms" / "examples" / "themes" / "theme-js-starter"
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zf:
        for file_path in sorted(src.rglob("*")):
            if not file_path.is_file():
                continue
            rel = file_path.relative_to(src).as_posix()
            if rel == "theme.json":
                manifest = json.loads(file_path.read_text(encoding="utf-8"))
                manifest["theme_id"] = slug
                manifest["name"] = name
                zf.writestr(rel, json.dumps(manifest, indent=2))
            else:
                zf.write(file_path, rel)
    return buf.getvalue()


def make_plugin_zip(slug: str, name: str) -> bytes:
    src = REPO_ROOT / "cms" / "examples" / "plugins" / "plugin-js-example"
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zf:
        for file_path in sorted(src.rglob("*")):
            if not file_path.is_file():
                continue
            rel = file_path.relative_to(src).as_posix()
            if rel == "manifest.json":
                manifest = json.loads(file_path.read_text(encoding="utf-8"))
                manifest["id"] = slug
                manifest["name"] = name
                manifest["manifest_schema"] = 4
                manifest["cron"] = [
                    {
                        "id": "heartbeat",
                        "schedule": "@hourly",
                        "description": "Hourly cleanup check",
                    }
                ]
                manifest.setdefault("permissions", {})["jobs_enqueue"] = True
                zf.writestr(rel, json.dumps(manifest, indent=2))
            elif rel == "plugin.js":
                text = file_path.read_text(encoding="utf-8")
                text += '\nod.onCron("heartbeat", () => ({ ok: true }));\n'
                zf.writestr(rel, text)
            else:
                zf.write(file_path, rel)
    return buf.getvalue()


def run_suite(binary: pathlib.Path, artifacts: pathlib.Path) -> dict[str, Any]:
    artifacts.mkdir(parents=True, exist_ok=True)
    checks: dict[str, str] = {}
    with tempfile.TemporaryDirectory(prefix="opendash-p1c-e2e-") as tmp:
        root = pathlib.Path(tmp)
        keep_dir = seed_folder_theme(root, "folder-keep", "Folder Keep Theme")

        proc, base = launch_server(binary, root)
        try:
            with managed_playwright() as playwright:
                browser = launch_chrome_or_chromium(playwright)
                ctx = browser.new_context(
                    viewport={"width": 1440, "height": 900},
                    permissions=["clipboard-read", "clipboard-write"],
                )
                try:
                    admin_pw = "Admin-P1C-Passphrase-123!"
                    api_json(
                        ctx,
                        "POST",
                        base,
                        "/auth/setup",
                        {"username": "admin", "password": admin_pw},
                        expected=201,
                    )
                    csrf = admin_login(ctx, base, "admin", admin_pw, cms_locale="en")
                    plugin_resp = ctx.request.fetch(
                        f"{base}/api/admin/plugins",
                        method="POST",
                        headers={
                            "X-CSRF-Token": csrf,
                            "Content-Type": "application/zip",
                            "Origin": base,
                        },
                        data=make_plugin_zip("cron-demo", "Cron Demo Plugin"),
                        timeout=20000,
                    )
                    assert plugin_resp.status in (200, 201), (plugin_resp.status, plugin_resp.text())
                    install_resp = ctx.request.fetch(
                        f"{base}/api/admin/themes",
                        method="POST",
                        headers={
                            "X-CSRF-Token": csrf,
                            "Content-Type": "application/zip",
                            "Origin": base,
                        },
                        data=make_theme_zip("zip-purge", "Zip Purge Theme"),
                        timeout=20000,
                    )
                    assert install_resp.status == 201, (install_resp.status, install_resp.text())
                    purge_dir = root / "themes" / "zip-purge"
                    assert purge_dir.exists()
                    api_json(
                        ctx,
                        "POST",
                        base,
                        "/api/admin/users",
                        {"username": "alpha_editor", "email": "alpha@example.com", "password": "Editor-Password-123!", "role": "editor"},
                        csrf,
                        expected=201,
                    )

                    page = ctx.new_page()
                    page_errors: list[str] = []
                    console_errors: list[str] = []
                    bad_responses: list[tuple[int, str, str]] = []
                    page.on("pageerror", lambda err: page_errors.append(str(err)))
                    page.on(
                        "console",
                        lambda msg: console_errors.append(f"{msg.text} @ {msg.location}")
                        if msg.type == "error" and not (msg.location or {}).get("url", "").endswith("/favicon.ico")
                        else None,
                    )
                    page.on(
                        "response",
                        lambda resp: bad_responses.append((resp.status, resp.request.method, resp.url))
                        if resp.status >= 400 and not resp.url.endswith("/favicon.ico")
                        else None,
                    )

                    # 1. Themes tabs, Theme options/functions, Delete safety (Storage Format 2 + legacy folder deleteFiles guard)
                    themes_before = api_json(ctx, "GET", base, "/api/admin/themes")
                    raw_items = themes_before["items"] if "items" in themes_before else themes_before["revisions"]
                    rev_by_id = {
                        r.get("package_id", r.get("theme_id")): (
                            f"current:{r['package_id']}:{r['install_generation']}"
                            if "package_id" in r
                            else r["revision_id"]
                        )
                        for r in raw_items
                    }
                    keep_rev = rev_by_id["folder-keep"]
                    purge_rev = rev_by_id["zip-purge"]

                    page.goto(f"{base}/admin/#/appearance/themes", wait_until="networkidle")
                    expect(page.get_by_test_id("themes-workspace-tabs")).to_be_visible(timeout=15000)
                    expect(page.get_by_test_id("themes-workspace-tabs-installed")).to_be_visible()
                    expect(page.get_by_test_id("themes-workspace-tabs-options")).to_be_visible()
                    expect(page.get_by_test_id("themes-workspace-tabs-import")).to_be_visible()
                    page.get_by_test_id("theme-more-actions-folder-keep").click()
                    expect(page.get_by_test_id("edit-theme-code-folder-keep")).to_have_text("Theme Code")
                    page.keyboard.press("Escape")
                    assert_zero_overflow(page, "themes-desktop-1440")

                    page.set_viewport_size({"width": 390, "height": 844})
                    assert_zero_overflow(page, "themes-mobile-390")
                    page.set_viewport_size({"width": 1440, "height": 900})

                    # Activate folder-keep first to verify Theme options & functions tab + Discard changes
                    page.get_by_test_id(f"activate-theme-{keep_rev}").click()
                    expect(page.get_by_test_id("active-theme")).to_contain_text("folder-keep", timeout=15000)

                    page.goto(f"{base}/admin/#/appearance/themes?tab=options", wait_until="networkidle")
                    expect(page.get_by_test_id("theme-functions-section")).to_be_visible(timeout=15000)
                    banner_input = page.get_by_label("Banner Text", exact=True)
                    save_btn = page.get_by_test_id("theme-functions-settings-form").get_by_role("button", name="Save settings", exact=True)
                    discard_btn = page.get_by_test_id("theme-functions-settings-form").get_by_role("button", name="Discard changes", exact=True)
                    expect(save_btn).to_be_disabled()
                    expect(discard_btn).to_be_disabled()
                    banner_input.fill("Edited Banner Text")
                    expect(save_btn).to_be_enabled()
                    discard_btn.click()
                    expect(banner_input).to_have_value("Welcome to OpenDash JS Theme")
                    expect(save_btn).to_be_disabled()
                    checks["themes_options_functions_tab"] = "PASS"

                    # Studio Mode 1 exit origin return: from themes?tab=options -> Studio -> Exit returns to themes?tab=options
                    page.evaluate("() => { window.location.hash = '#/studio'; }")
                    expect(page.get_by_test_id("studio-exit-btn")).to_be_visible(timeout=20000)
                    page.get_by_test_id("studio-exit-btn").click()
                    expect(page.get_by_test_id("themes-workspace-tabs")).to_be_visible(timeout=15000)
                    assert "#/appearance/themes?tab=options" in page.url, page.url

                    # Origin return from #/settings/permalinks -> #/studio -> Exit returns to #/settings/permalinks
                    page.goto(f"{base}/admin/#/settings/permalinks", wait_until="networkidle")
                    page.evaluate("() => { window.location.hash = '#/studio'; }")
                    expect(page.get_by_test_id("studio-exit-btn")).to_be_visible(timeout=20000)
                    page.get_by_test_id("studio-exit-btn").click()
                    page.wait_for_function("() => window.location.hash === '#/settings/permalinks'", timeout=15000)

                    # Cold direct load in a fresh tab to #/studio -> Exit falls back to #/appearance/themes
                    cold_page = ctx.new_page()
                    cold_page.on("pageerror", lambda err: page_errors.append(str(err)))
                    cold_page.on(
                        "console",
                        lambda msg: console_errors.append(f"{msg.text} @ {msg.location}")
                        if msg.type == "error" and not (msg.location or {}).get("url", "").endswith("/favicon.ico")
                        else None,
                    )
                    cold_page.on(
                        "response",
                        lambda resp: bad_responses.append((resp.status, resp.request.method, resp.url))
                        if resp.status >= 400 and not resp.url.endswith("/favicon.ico")
                        else None,
                    )
                    cold_page.goto(f"{base}/admin/#/studio", wait_until="networkidle")
                    expect(cold_page.get_by_test_id("studio-exit-btn")).to_be_visible(timeout=20000)
                    cold_page.get_by_test_id("studio-exit-btn").click()
                    expect(cold_page.get_by_test_id("themes-workspace-tabs")).to_be_visible(timeout=15000)
                    assert "#/appearance/themes" in cold_page.url, cold_page.url
                    cold_page.close()
                    checks["studio_mode1_exit_return"] = "PASS"

                    # ?tab=import deep link
                    page.goto(f"{base}/admin/#/appearance/themes?tab=import", wait_until="networkidle")
                    expect(page.get_by_test_id("blueprint-import-section")).to_be_visible(timeout=15000)

                    # Storage Format 2 delete contract on live server (re-activate starter first)
                    page.goto(f"{base}/admin/#/appearance/themes", wait_until="networkidle")
                    starter_rev = rev_by_id["opendash-starter"]
                    page.get_by_test_id(f"activate-theme-{starter_rev}").click()
                    expect(page.get_by_test_id("active-theme")).to_contain_text("opendash-starter", timeout=15000)

                    # Blueprint import tab visibility parity
                    page.get_by_test_id("themes-workspace-tabs-import").click()
                    expect(page.get_by_test_id("blueprint-import-section")).to_be_visible(timeout=15000)
                    page.get_by_test_id("themes-workspace-tabs-installed").click()

                    page.get_by_test_id("theme-more-actions-zip-purge").click()
                    page.get_by_test_id(f"delete-theme-rev-{purge_rev}").click()
                    dlg_purge = page.get_by_test_id(f"confirm-delete-theme-{purge_rev}")
                    expect(dlg_purge).to_be_visible()
                    assert dlg_purge.get_by_test_id("theme-delete-files-checkbox").count() == 0
                    with page.expect_response(lambda r: "/api/admin/themes/" in r.url and r.request.method == "DELETE", timeout=15000) as del_resp:
                        dlg_purge.get_by_test_id(f"confirm-delete-theme-{purge_rev}-confirm").click()
                    resp_obj = del_resp.value
                    assert resp_obj.status == 200, (resp_obj.status, resp_obj.text())
                    expect(dlg_purge).to_be_hidden(timeout=15000)
                    expect(page.get_by_test_id("theme-more-actions-zip-purge")).to_have_count(0, timeout=15000)
                    assert not purge_dir.exists(), (resp_obj.text(), list((root / "themes").iterdir()))

                    # Legacy folder revision (install_generation === undefined) delete safety UX & opt-in query check
                    legacy_delete_urls: list[str] = []
                    legacy_summary = {
                        "version": 3,
                        "selection": {"revision_id": "rev-starter", "theme_id": "opendash-starter", "version": 3, "source_format": "v1"},
                        "revisions": [
                            {"revision_id": "rev-starter", "theme_id": "opendash-starter", "name": "OpenDash Starter", "version": "1.2.0", "source_format": "v1", "source_kind": "folder", "revision_digest": "d1"},
                            {"revision_id": "rev-legacy-folder", "theme_id": "legacy-folder", "name": "Legacy Folder", "version": "1.0.0", "source_format": "v1", "source_kind": "folder", "revision_digest": "d2"},
                        ],
                    }
                    def handle_legacy_themes(route):
                        req = route.request
                        if req.method == "GET" and req.url.endswith("/api/admin/themes"):
                            route.fulfill(status=200, content_type="application/json", body=json.dumps(legacy_summary))
                        elif req.method == "DELETE" and "/api/admin/themes/legacy-folder/revisions/rev-legacy-folder" in req.url:
                            legacy_delete_urls.append(req.url)
                            route.fulfill(status=200, content_type="application/json", body=json.dumps(legacy_summary))
                        else:
                            route.continue_()

                    page.route("**/api/admin/themes**", handle_legacy_themes)
                    page.reload(wait_until="networkidle")
                    page.get_by_test_id("theme-more-actions-legacy-folder").click()
                    page.get_by_test_id("delete-theme-rev-rev-legacy-folder").click()
                    dlg_legacy = page.get_by_test_id("confirm-delete-theme-rev-legacy-folder")
                    expect(dlg_legacy).to_be_visible()
                    cb = dlg_legacy.get_by_test_id("theme-delete-files-checkbox")
                    expect(cb).not_to_be_checked()
                    expect(dlg_legacy.get_by_test_id("theme-delete-files-warning")).to_be_hidden()
                    dlg_legacy.get_by_test_id("confirm-delete-theme-rev-legacy-folder-confirm").click()
                    expect(dlg_legacy).to_be_hidden(timeout=10000)
                    assert legacy_delete_urls and "delete_files=true" not in legacy_delete_urls[-1], legacy_delete_urls

                    # Now check opt-in box -> red warning appears -> confirm sends ?delete_files=true; and Cancel resets on reopen
                    page.get_by_test_id("theme-more-actions-legacy-folder").click()
                    page.get_by_test_id("delete-theme-rev-rev-legacy-folder").click()
                    expect(dlg_legacy).to_be_visible()
                    expect(cb).not_to_be_checked()
                    cb.check()
                    expect(dlg_legacy.get_by_test_id("theme-delete-files-warning")).to_be_visible()
                    dlg_legacy.get_by_test_id("confirm-delete-theme-rev-legacy-folder-cancel").click()
                    expect(dlg_legacy).to_be_hidden()
                    page.get_by_test_id("theme-more-actions-legacy-folder").click()
                    page.get_by_test_id("delete-theme-rev-rev-legacy-folder").click()
                    expect(cb).not_to_be_checked()
                    cb.check()
                    expect(dlg_legacy.get_by_test_id("theme-delete-files-warning")).to_be_visible()
                    dlg_legacy.get_by_test_id("confirm-delete-theme-rev-legacy-folder-confirm").click()
                    expect(dlg_legacy).to_be_hidden(timeout=10000)
                    assert "delete_files=true" in legacy_delete_urls[-1], legacy_delete_urls
                    page.unroute("**/api/admin/themes**")
                    assert (keep_dir / "theme.json").exists(), "Non-deleted folder theme untouched"
                    checks["themes_delete_safety"] = "PASS"

                    # 2. Plugins IA, retired developer runner checks, notice vs error alerts, read-only cron & jobs
                    page.goto(f"{base}/admin/#/plugins", wait_until="networkidle")
                    expect(page.get_by_test_id("plugins-tabs")).to_be_visible(timeout=15000)
                    assert page.get_by_test_id("plugins-tabs-run").count() == 0, "Legacy Run tab must not exist"
                    assert page.get_by_test_id("plugins-dev-tools-toggle").count() == 0, "Legacy Developer tools toggle must not exist"
                    assert page.get_by_test_id("plugins-dev-tools-panel").count() == 0, "Legacy Developer tools panel must not exist"
                    assert_zero_overflow(page, "plugins-desktop-1440")
                    page.set_viewport_size({"width": 390, "height": 844})
                    assert_zero_overflow(page, "plugins-mobile-390")
                    page.set_viewport_size({"width": 1440, "height": 900})

                    page.get_by_test_id("new-plugin-btn").click()
                    page.get_by_test_id("new-plugin-slug").fill("smoke-ext")
                    page.get_by_test_id("create-plugin-submit-btn").click()
                    page.wait_for_function("() => window.location.hash === '#/plugins/smoke-ext/code'", timeout=20000)
                    page.get_by_role("button", name="Back to Plugins", exact=True).click()
                    expect(page.get_by_test_id("plugins-tabs")).to_be_visible(timeout=15000)

                    # Delete smoke-ext to verify green plugins-notice (not red error)
                    page.get_by_test_id("plugin-delete-btn-smoke-ext").click()
                    dlg_plugin = page.get_by_test_id("confirm-delete-plugin")
                    expect(dlg_plugin).to_be_visible()
                    dlg_plugin.get_by_test_id("confirm-delete-plugin-confirm").click()
                    expect(dlg_plugin).to_be_hidden(timeout=15000)
                    notice_el = page.get_by_test_id("plugins-notice")
                    expect(notice_el).to_contain_text("Uninstalled plugin smoke-ext.", timeout=15000)
                    notice_cls = notice_el.get_attribute("class") or ""
                    assert "emerald" in notice_cls and "rose" not in notice_cls, notice_cls

                    page.get_by_test_id("plugin-logs-btn-cron-demo").click()
                    expect(page.get_by_test_id("plugin-logs-tab")).to_be_visible(timeout=15000)
                    cron_section = page.get_by_test_id("plugin-cron-jobs-section")
                    expect(cron_section).to_be_visible()
                    assert cron_section.get_by_role("button", name="Run now").count() == 0
                    assert cron_section.get_by_role("button", name="Retry").count() == 0
                    checks["plugins_ux_and_readonly_jobs"] = "PASS"

                    # 3. Utilities consolidation (no utilities subnav tabs; Activity reset/debounce, Reconcile disabled purge, Backups validation, Updates flat panels)
                    page.goto(f"{base}/admin/#/tools/activity", wait_until="networkidle")
                    expect(page.get_by_test_id("utilities-subnav-tabs")).to_have_count(0)
                    assert_zero_overflow(page, "utilities-activity-1440")
                    page.set_viewport_size({"width": 390, "height": 844})
                    assert_zero_overflow(page, "utilities-activity-390")
                    page.set_viewport_size({"width": 1440, "height": 900})

                    page.get_by_label("Search activity").fill("no-matching-activity-token-999")
                    expect(page.get_by_text("No activity matches the active filters.", exact=True)).to_be_visible(timeout=15000)
                    page.get_by_test_id("activity-reset-filters-btn").click()
                    expect(page.get_by_test_id("activity-reset-filters-btn")).to_be_hidden(timeout=15000)

                    page.goto(f"{base}/admin/#/tools/media-reconcile", wait_until="networkidle")
                    page.wait_for_function("() => window.location.hash === '#/tools/media-reconcile'", timeout=15000)
                    expect(page.get_by_test_id("reconcile-purge-btn")).to_be_disabled(timeout=15000)
                    expect(page.get_by_test_id("reconcile-purge-empty-hint")).to_be_visible()

                    page.goto(f"{base}/admin/#/tools/backup", wait_until="networkidle")
                    page.wait_for_function("() => window.location.hash === '#/tools/backup'", timeout=15000)
                    expect(page.get_by_test_id("backups-empty-state")).to_be_visible(timeout=15000)
                    pw_input = page.get_by_label("Encryption passphrase (16–128 characters, not stored on the server)", exact=True)
                    assert pw_input.get_attribute("minlength") == "16"
                    assert pw_input.get_attribute("maxlength") == "128"
                    pw_input.fill("shortpass")
                    assert pw_input.evaluate("el => el.checkValidity()") is False

                    page.goto(f"{base}/admin/#/tools/updates", wait_until="networkidle")
                    page.wait_for_function("() => window.location.hash === '#/system/updates'", timeout=15000)
                    expect(page.get_by_test_id("updates-center-page")).to_be_visible(timeout=15000)
                    expect(page.get_by_test_id("updates-center-page")).to_contain_text("Updates")
                    page.get_by_test_id("update-preferences").locator("summary").click()
                    expect(page.get_by_test_id("updates-save-policy-btn")).to_be_disabled()
                    expect(page.get_by_test_id("updates-discard-policy-btn")).to_be_disabled()
                    page.get_by_test_id("updates-check-enabled-checkbox").click()
                    expect(page.get_by_test_id("updates-discard-policy-btn")).to_be_enabled()
                    page.get_by_test_id("updates-discard-policy-btn").click()
                    expect(page.get_by_test_id("updates-save-policy-btn")).to_be_disabled()
                    page.set_viewport_size({"width": 390, "height": 844})
                    assert_zero_overflow(page, "utilities-updates-390")
                    page.set_viewport_size({"width": 1440, "height": 900})
                    checks["utilities_and_updates"] = "PASS"

                    # 4. Users unified 6-col table, action menu popover, 2FA filter/sort, #/users/new cancel, Profile independent forms
                    page.goto(f"{base}/admin/#/users/new", wait_until="networkidle")
                    page.get_by_test_id("users-new-cancel-btn").click()
                    page.wait_for_function("() => window.location.hash === '#/users'", timeout=15000)

                    table = page.locator(".od-users-table")
                    expect(table).to_be_visible(timeout=15000)
                    assert page.locator(".od-users-cards").count() == 0, "Mobile cards should be replaced by responsive table"
                    headers = [h.strip() for h in table.locator("thead th").all_inner_texts()]
                    assert "Version" not in headers, headers
                    assert len(headers) == 6, headers

                    page.get_by_test_id("users-twofa-filter").select_option("disabled")
                    expect(table).to_have_attribute("aria-busy", "false", timeout=10000)
                    expect(table).to_contain_text("alpha_editor")
                    page.get_by_test_id("users-twofa-filter").select_option("enabled")
                    expect(page.get_by_text("No accounts match the active filters.", exact=True)).to_be_visible(timeout=10000)
                    page.get_by_test_id("users-reset-filters-btn").click()
                    expect(table).to_have_attribute("aria-busy", "false", timeout=10000)
                    expect(table).to_contain_text("alpha_editor")
                    page.get_by_test_id("users-sort-select").select_option("username_asc")
                    expect(table).to_have_attribute("aria-busy", "false", timeout=10000)

                    page.set_viewport_size({"width": 390, "height": 844})
                    assert_zero_overflow(page, "users-mobile-390")
                    expect(table).to_be_visible()
                    menu_btn = page.get_by_label("More actions for alpha_editor", exact=True)
                    menu_btn.scroll_into_view_if_needed()
                    expect(menu_btn).to_be_enabled(timeout=10000)
                    menu_btn.click()
                    menu = page.get_by_role("menu", name="Account actions")
                    expect(menu).to_be_visible()
                    box = menu.bounding_box()
                    assert box is not None and box["x"] >= 0 and (box["x"] + box["width"]) <= 390, box
                    page.keyboard.press("Escape")
                    expect(menu).to_be_hidden()
                    page.set_viewport_size({"width": 1440, "height": 900})
                    checks["users_table_and_menu"] = "PASS"

                    # Profile independent Account / Password forms + Copied! feedback on 2FA secret
                    page.goto(f"{base}/admin/#/users/profile", wait_until="networkidle")
                    expect(page.get_by_test_id("user-profile-panel")).to_be_visible(timeout=15000)
                    acc_discard = page.get_by_test_id("profile-account-discard-btn")
                    expect(acc_discard).to_be_disabled()
                    page.get_by_test_id("profile-email-input").fill("changed@example.com")
                    expect(acc_discard).to_be_enabled()
                    acc_discard.click()
                    expect(page.get_by_test_id("profile-email-input")).to_have_value("")
                    expect(acc_discard).to_be_disabled()

                    page.get_by_test_id("profile-tabs-password").click()
                    pw_discard = page.get_by_test_id("profile-password-discard-btn")
                    expect(pw_discard).to_be_disabled()
                    page.locator("#profile-panel-password").get_by_label("Current password", exact=True).fill(admin_pw)
                    expect(pw_discard).to_be_enabled()
                    pw_discard.click()
                    expect(pw_discard).to_be_disabled()

                    page.get_by_test_id("profile-tabs-security").click()
                    page.locator("[data-testid='profile-2fa-section'] input[type='password']").fill(admin_pw)
                    page.get_by_test_id("2fa-start-setup").click()
                    expect(page.get_by_test_id("2fa-secret-base32")).to_be_visible(timeout=15000)
                    page.get_by_test_id("2fa-copy-secret-btn").click()
                    expect(page.get_by_test_id("2fa-copy-secret-btn")).to_contain_text("Copied!")
                    checks["profile_and_2fa_polish"] = "PASS"

                    assert not page_errors, f"Uncaught page errors: {page_errors}"
                    assert not bad_responses, f"Unexpected HTTP>=400 responses: {bad_responses}"
                    assert not console_errors, f"Console error logs: {console_errors}"
                    (artifacts / "summary.json").write_text(json.dumps({"checks": checks}, indent=2), encoding="utf-8")
                    return checks
                finally:
                    ctx.close()
                    stop_playwright_safely(playwright, browser)
        finally:
            stop_server(proc)


def main() -> int:
    parser = argparse.ArgumentParser(description="Wave 2 P1-C Chrome E2E verification")
    parser.add_argument("--binary", type=pathlib.Path, default=default_binary())
    parser.add_argument(
        "--artifacts",
        type=pathlib.Path,
        default=pathlib.Path(tempfile.gettempdir()) / "opendash-p1c-e2e-artifacts",
    )
    args = parser.parse_args()
    checks = run_suite(args.binary.resolve(), args.artifacts.resolve())
    print(json.dumps({"status": "PASS", "checks": checks}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
