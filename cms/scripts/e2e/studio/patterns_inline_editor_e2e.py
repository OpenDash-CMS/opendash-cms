#!/usr/bin/env python3
"""Chrome Playwright acceptance for Patterns Inline Editor & Patterns Hub."""
from __future__ import annotations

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

from playwright.sync_api import expect

from e2e_helpers import (
    admin_login,
    api_json,
    confirm_dialog,
    launch_chrome_or_chromium,
    launch_server,
    managed_playwright,
    stop_playwright_safely,
    stop_server,
)

ROOT = pathlib.Path(__file__).resolve().parents[4]
DEFAULT_BINARY = ROOT / "cms" / "target" / "debug" / "opendash"


def assert_zero_horizontal_overflow(page, label: str) -> None:
    metrics = page.evaluate(
        "() => ({ scroll: document.documentElement.scrollWidth, client: document.documentElement.clientWidth })"
    )
    assert metrics["scroll"] <= metrics["client"], f"Horizontal overflow on {label}: {metrics}"


def assert_responsive_no_overflow(page, label: str) -> None:
    page.set_viewport_size({"width": 1440, "height": 900})
    assert_zero_horizontal_overflow(page, f"{label} desktop")
    page.set_viewport_size({"width": 390, "height": 844})
    assert_zero_horizontal_overflow(page, f"{label} mobile")
    page.set_viewport_size({"width": 1440, "height": 900})


def attach_diagnostics(page):
    page_errors: list[str] = []
    console_errors: list[str] = []
    failed_http_urls: list[str] = []
    csp_violations: list[dict[str, str]] = []
    allow_expected_http = {"active": False}

    page.add_init_script(
        """
        window.__odCspViolations = [];
        document.addEventListener('securitypolicyviolation', (e) => {
          window.__odCspViolations.push({
            directive: e.violatedDirective || '',
            blocked: e.blockedURI || '',
            sample: e.sample || '',
          });
        });
        """
    )
    page.on("pageerror", lambda err: page_errors.append(str(err)))
    page.on("response", lambda res: failed_http_urls.append(f"{res.status} {res.url}") if res.status >= 400 and not res.url.endswith("/favicon.ico") and not allow_expected_http["active"] else None)

    def on_console(msg):
        if msg.type != "error":
            return
        if (msg.location or {}).get("url", "").endswith("/favicon.ico"):
            return
        text = msg.text
        if allow_expected_http["active"] and "the server responded with a status of" in text:
            return
        console_errors.append(text)

    page.on("console", on_console)
    return page_errors, console_errors, failed_http_urls, allow_expected_http


def verify_style_a_and_ia_cleanup(page, base: str) -> None:
    page.goto(base + "/admin/#/appearance/library")
    page.wait_for_function("() => location.hash === '#/appearance/themes?tab=overrides'")
    expect(page.get_by_test_id("themes-workspace-tabs-overrides")).to_have_attribute("aria-selected", "true")
    expect(page.get_by_test_id("themes-overrides-tab")).to_be_visible()
    expect(page.get_by_role("button", name="Open Templates in Studio", exact=True)).to_be_visible()
    assert page.get_by_role("tab", name="Synced patterns", exact=True).count() == 0

    page.goto(base + "/admin/#/appearance/library?tab=patterns")
    page.wait_for_function("() => location.hash === '#/patterns'")
    expect(page.get_by_test_id("pattern-workspace")).to_be_visible()
    expect(page.get_by_test_id("patterns-view-tabs-list")).to_have_attribute("aria-selected", "true")
    expect(page.get_by_test_id("patterns-view-tabs-theme")).to_be_visible()
    expect(page.get_by_test_id("patterns-view-tabs-cloud")).to_be_visible()
    assert_responsive_no_overflow(page, "patterns-hub")

    page.goto(base + "/admin/#/settings/api")
    expect(page.get_by_role("heading", name="API & MCP", exact=True).first).to_be_visible()


def test_cuj01_create_conflict_and_starter(page, api_ctx, base: str, api_csrf: str) -> int:
    api_json(api_ctx, "POST", base, "/api/admin/patterns", {"title": "Seed Conflict", "slug": "seed-conflict"}, api_csrf, expected=201)
    page.goto(base + "/admin/#/patterns/new")
    expect(page.get_by_test_id("pattern-slug-input")).to_be_editable()
    assert_responsive_no_overflow(page, "patterns-new")

    kind_select = page.get_by_role("combobox", name="Inline content block type", exact=True)
    kind_select.select_option("core/text")
    expect(kind_select).to_have_value("core/text")
    kind_select.select_option("core/html")
    expect(kind_select).to_have_value("core/html")

    starter_select = page.get_by_role("combobox", name="Start from Theme pattern", exact=True)
    expect(starter_select.locator("option")).not_to_have_count(1)
    starter_select.select_option(index=1)
    expect(page.get_by_test_id("pattern-editor-alert")).to_contain_text("as starter layout.")
    expect(page.get_by_test_id("pattern-complex-summary")).to_be_visible()

    page.get_by_test_id("pattern-editor-tabs-json").click()
    json_box = page.get_by_test_id("pattern-json-textarea")
    json_box.fill(json.dumps({
        "schema_version": 1,
        "blocks": [{"id": "blk-hero-html", "block_id": "core/html", "props": {"html": "<section>Hero Promo v1</section>"}}],
    }, indent=2))
    page.get_by_test_id("pattern-editor-tabs-content").click()
    expect(page.get_by_test_id("pattern-inline-textarea")).to_have_value("<section>Hero Promo v1</section>")

    page.get_by_role("textbox", name="Pattern title", exact=True).fill("Hero Promo")
    page.get_by_test_id("pattern-slug-input").fill("seed-conflict")
    page.get_by_test_id("pattern-create-submit").click()

    expect(page.get_by_test_id("pattern-editor-alert")).to_contain_text("already exists")
    expect(page.get_by_role("textbox", name="Pattern title", exact=True)).to_have_value("Hero Promo")
    expect(page.get_by_test_id("pattern-inline-textarea")).to_have_value("<section>Hero Promo v1</section>")

    page.get_by_test_id("pattern-slug-input").fill("hero-promo")
    page.get_by_test_id("pattern-create-submit").click()
    page.wait_for_function("() => /^#\\/patterns\\/\\d+\\/edit$/.test(location.hash)")
    return int(page.url.split("#/patterns/")[1].split("/")[0])


def test_cuj02_edit_preview_json_cas_and_401(page, ui_ctx, api_ctx, base: str, api_csrf: str, pattern_id: int, password: str) -> None:
    page.goto(f"{base}/admin/#/patterns/{pattern_id}/edit")
    expect(page.get_by_test_id("pattern-inline-textarea")).to_have_value("<section>Hero Promo v1</section>")
    assert_responsive_no_overflow(page, "patterns-edit")

    page.get_by_test_id("pattern-inline-textarea").fill("<section><h2>Hero Promo v2</h2><p>Inline live</p></section>")
    page.get_by_test_id("pattern-editor-tabs-preview").click()
    frame_el = page.locator('[data-testid="builder-preview-viewport"] iframe#canvas')
    expect(frame_el).to_be_visible()
    assert frame_el.get_attribute("sandbox") == ""
    srcdoc = frame_el.get_attribute("srcdoc") or ""
    assert "<script" not in srcdoc.lower(), f"Disallowed script tag found in sandbox='' srcdoc: {srcdoc[:200]}"
    expect(page.frame_locator('[data-testid="builder-preview-viewport"] iframe#canvas').locator("body")).to_contain_text("Hero Promo v2")

    page.get_by_test_id("pattern-preview-viewport-tablet").click()
    expect(page.get_by_test_id("pattern-preview-viewport-tablet")).to_have_attribute("aria-pressed", "true")
    page.get_by_test_id("pattern-preview-viewport-mobile").click()
    expect(page.get_by_test_id("pattern-preview-viewport-mobile")).to_have_attribute("aria-pressed", "true")
    page.get_by_test_id("pattern-preview-viewport-desktop").click()
    page.get_by_test_id("pattern-preview-refresh").click()

    page.get_by_test_id("pattern-editor-tabs-json").click()
    json_box = page.get_by_test_id("pattern-json-textarea")
    json_box.fill("{bad")
    expect(page.get_by_test_id("pattern-json-error")).to_be_visible()
    expect(page.get_by_test_id("pattern-save-btn")).to_be_disabled()

    json_box.fill(json.dumps({
        "schema_version": 1,
        "blocks": [{
            "id": "sec-1",
            "block_id": "core/section",
            "children": [{
                "id": "row-1",
                "block_id": "core/row",
                "children": [{
                    "id": "col-1",
                    "block_id": "core/column",
                    "children": [{"id": "bad-ref", "block_id": "core/pattern-ref", "props": {"pattern_id": str(pattern_id)}}],
                }],
            }],
        }],
    }))
    expect(page.get_by_test_id("pattern-json-error")).to_contain_text("core/pattern-ref")
    expect(page.get_by_test_id("pattern-save-btn")).to_be_disabled()

    json_box.fill(json.dumps({
        "schema_version": 1,
        "blocks": [{"id": "blk-hero-html", "block_id": "core/html", "props": {"html": "<section><h2>Hero Promo v2</h2></section>"}}],
    }))
    page.get_by_role("button", name="Format JSON", exact=True).click()
    expect(page.get_by_test_id("pattern-save-btn")).to_be_enabled()
    page.keyboard.press("Control+s")
    expect(page.get_by_test_id("pattern-editor-alert")).to_contain_text("Pattern saved.")

    # 412 conflict check: advance server version via background API
    current = api_json(api_ctx, "GET", base, f"/api/admin/patterns/{pattern_id}")
    api_json(
        api_ctx, "PUT", base, f"/api/admin/patterns/{pattern_id}",
        {"title": "Hero Promo Server", "slug": "hero-promo"}, api_csrf,
        {"If-Match": f'"v{current["version"]}"'},
    )
    page.get_by_test_id("pattern-editor-tabs-content").click()
    page.get_by_test_id("pattern-inline-textarea").fill("<section><h2>Draft Before 412</h2></section>")
    page.get_by_test_id("pattern-save-btn").click()
    expect(page.get_by_test_id("pattern-editor-alert")).to_contain_text("(412)")
    expect(page.get_by_test_id("pattern-inline-textarea")).to_have_value("<section><h2>Draft Before 412</h2></section>")
    page.get_by_role("button", name="Reload latest", exact=True).click()
    confirm_dialog(page)
    expect(page.get_by_role("textbox", name="Pattern title", exact=True)).to_have_value("Hero Promo Server")

    # 401 session expiration draft quarantine check
    page.get_by_test_id("pattern-inline-textarea").fill("<section><h2>Quarantined 401 Draft</h2></section>")
    ui_ctx.clear_cookies()
    page.get_by_test_id("pattern-save-btn").click()
    expect(page.locator("#auth-username")).to_be_visible()
    page.locator("#auth-username").fill("admin")
    page.locator("#auth-password").fill(password)
    page.locator("#auth-login").click()
    expect(page.get_by_test_id("admin-layout")).to_be_visible()
    expect(page.get_by_test_id("pattern-editor-alert")).to_contain_text("retained after reauthentication")
    expect(page.get_by_test_id("pattern-inline-textarea")).to_have_value("<section><h2>Quarantined 401 Draft</h2></section>")
    page.get_by_test_id("pattern-save-btn").click()
    expect(page.get_by_test_id("pattern-editor-alert")).to_contain_text("Pattern saved.")


def test_cuj03_complex_and_references(page, api_ctx, base: str, api_csrf: str) -> int:
    complex_pat = api_json(
        api_ctx, "POST", base, "/api/admin/patterns",
        {
            "title": "Complex Nested Section",
            "slug": "complex-nested",
            "document": {
                "schema_version": 1,
                "blocks": [
                    {
                        "id": "sec-1",
                        "block_id": "core/section",
                        "children": [
                            {
                                "id": "row-1",
                                "block_id": "core/row",
                                "children": [
                                    {
                                        "id": "col-1",
                                        "block_id": "core/column",
                                        "children": [
                                            {"id": "hd-1", "block_id": "core/heading", "props": {"text": "Complex Title", "level": "h2"}},
                                            {"id": "tx-1", "block_id": "core/text", "props": {"content": "Nested body copy"}},
                                        ],
                                    }
                                ],
                            }
                        ],
                    }
                ],
            },
        },
        api_csrf, expected=201,
    )
    pat_id = complex_pat["id"]
    locale = api_json(api_ctx, "GET", base, "/api/admin/locales")["default_code"]
    token = api_json(api_ctx, "GET", base, "/api/admin/content-types/page/entry-table")["schema_token"]
    created_page = api_json(
        api_ctx, "POST", base, "/api/admin/content-types/page/entries/composite",
        {
            "expected_schema_token": token,
            "locale": locale,
            "title": "Pattern Reference Page",
            "slug": "pattern-reference-page",
            "publication_status": "draft",
            "values": {"body": ""},
        },
        api_csrf, expected=201,
    )["entry"]
    api_json(
        api_ctx, "PUT", base, f'/api/admin/entries/page/{created_page["id"]}/builder',
        {
            "schema_version": 1,
            "blocks": [{
                "id": "sec-ref",
                "block_id": "core/section",
                "children": [{
                    "id": "row-ref",
                    "block_id": "core/row",
                    "children": [{
                        "id": "col-ref",
                        "block_id": "core/column",
                        "children": [{"id": "ref-1", "block_id": "core/pattern-ref", "props": {"pattern_id": str(pat_id)}}],
                    }],
                }],
            }],
        },
        api_csrf, {"If-Match": f'"v{created_page["version"]}"'},
    )

    page.goto(f"{base}/admin/#/patterns/{pat_id}/edit")
    expect(page.get_by_test_id("pattern-complex-summary")).to_contain_text("Multi-block layout")
    refs_panel = page.get_by_test_id("pattern-referenced-by")
    expect(refs_panel).to_contain_text("Pattern Reference Page")
    refs_panel.locator(f'a[href="#/pages/{created_page["id"]}/edit"]').click()
    page.wait_for_function(f"() => location.hash === '#/pages/{created_page['id']}/edit'")
    return pat_id


def test_cuj04_discard_duplicate_export_and_delete(page, base: str, hero_id: int, complex_id: int) -> None:
    page.goto(f"{base}/admin/#/patterns/{hero_id}/edit")
    page.get_by_test_id("pattern-inline-textarea").fill("<section>Temporary Unsaved</section>")
    page.get_by_test_id("pattern-discard-btn").click()
    confirm_dialog(page)
    expect(page.get_by_test_id("pattern-inline-textarea")).to_contain_text("Quarantined 401 Draft")
    expect(page.get_by_test_id("pattern-save-btn")).to_be_disabled()

    page.get_by_test_id("pattern-duplicate-btn").click()
    page.wait_for_function(f"() => /^#\\/patterns\\/\\d+\\/edit$/.test(location.hash) && location.hash !== '#/patterns/{hero_id}/edit'")
    expect(page.get_by_test_id("pattern-slug-input")).to_have_value("hero-promo-copy")

    page.get_by_test_id("pattern-inline-textarea").fill("<section>Dirty Before Delete</section>")
    expect(page.get_by_test_id("pattern-delete-btn")).to_be_enabled()
    page.get_by_test_id("pattern-delete-btn").click()
    confirm_dialog(page)
    page.wait_for_function("() => location.hash === '#/patterns'")

    page.goto(f"{base}/admin/#/patterns/{complex_id}/edit")
    with page.expect_download() as dl_info:
        page.get_by_test_id("pattern-export-zip-btn").click()
    assert dl_info.value.suggested_filename == "complex-nested-cloud-package.zip"
    expect(page.get_by_test_id("pattern-editor-alert")).to_contain_text("Exported Cloud package")

    page.get_by_test_id("pattern-delete-btn").click()
    dialog = page.get_by_test_id("confirm-dialog")
    expect(dialog).to_contain_text("Delete pattern")
    page.get_by_test_id("confirm-dialog-confirm").click()
    confirm_dialog(page, expected_substring="referenced")
    page.wait_for_function("() => location.hash === '#/patterns'")


def test_cuj05_hub_list_theme_and_cloud_tabs(page, api_ctx, base: str, api_csrf: str, hero_id: int) -> None:
    portable = api_json(
        api_ctx, "POST", base, "/api/admin/patterns",
        {
            "title": "Portable Text Banner",
            "slug": "portable-banner",
            "document": {
                "schema_version": 1,
                "blocks": [{"id": "txt-port", "block_id": "core/text", "props": {"content": "Portable copy"}}],
            },
        },
        api_csrf, expected=201,
    )
    portable_id = portable["id"]

    page.goto(base + "/admin/#/patterns")
    page.reload()
    page.get_by_test_id("pattern-list-search").fill("hero-promo")
    expect(page.get_by_test_id(f"pattern-row-{hero_id}")).to_be_visible()
    page.get_by_test_id("pattern-list-search").fill("")
    page.get_by_test_id("pattern-list-usage-filter").select_option("unused")
    expect(page.get_by_test_id(f"pattern-row-{portable_id}")).to_be_visible()
    page.get_by_test_id("pattern-list-sort").select_option("title_asc")
    with page.expect_download() as dl_info:
        page.get_by_test_id(f"pattern-row-{portable_id}").get_by_role("button", name="Export Cloud ZIP", exact=True).click()
    assert dl_info.value.suggested_filename == "portable-banner-cloud-package.zip"
    page.get_by_test_id(f"pattern-dup-{portable_id}").click()
    expect(page.get_by_text("portable-banner-copy", exact=True)).to_be_visible()
    page.get_by_test_id(f"pattern-del-{portable_id}").click()
    confirm_dialog(page)
    expect(page.get_by_test_id(f"pattern-row-{portable_id}")).to_have_count(0)

    page.get_by_test_id("patterns-view-tabs-theme").click()
    expect(page.get_by_test_id("theme-patterns-tab")).to_be_visible()
    assert_responsive_no_overflow(page, "theme-patterns-tab")
    first_preview = page.locator('[data-testid^="theme-pattern-preview-"]').first
    expect(first_preview).to_be_visible()
    first_preview.click()
    modal = page.get_by_test_id("theme-pattern-preview-modal")
    expect(modal).to_be_visible()
    expect(modal).to_contain_text("Included blocks")
    modal.get_by_role("button", name="Close", exact=True).click()
    expect(modal).to_be_hidden()

    page.locator('[data-testid^="theme-pattern-save-"]').first.click()
    page.get_by_role("button", name="Edit pattern", exact=True).click()
    page.wait_for_function("() => /^#\\/patterns\\/\\d+\\/edit$/.test(location.hash)")

    page.route(
        "**/api/admin/cloud-library*",
        lambda route: route.fulfill(
            status=200,
            content_type="application/json",
            body=json.dumps({
                "schema_version": 1,
                "generated_at": "2026-12-07T00:00:00Z",
                "cached_at_age_secs": 0,
                "stale": False,
                "categories": [],
                "collections": [],
                "items": [],
            }),
        ),
    )
    page.goto(base + "/admin/#/patterns/cloud")
    expect(page.get_by_test_id("patterns-view-tabs-cloud")).to_have_attribute("aria-selected", "true")
    expect(page.get_by_test_id("pattern-workspace")).to_be_visible()
    page.unroute("**/api/admin/cloud-library*")

    page.goto(base + "/admin/#/patterns/new")
    page.get_by_role("textbox", name="Pattern title", exact=True).fill("Studio Quick Pattern")
    page.get_by_role("button", name="Create & open in Visual Studio", exact=True).click()
    page.wait_for_function("() => /^#\\/studio\\/entry\\/pattern\\/\\d+$/.test(location.hash)")
    expect(page.get_by_test_id("studio-workspace")).to_be_visible()


def run(binary: pathlib.Path, artifacts: pathlib.Path) -> dict[str, str]:
    artifacts.mkdir(parents=True, exist_ok=True)
    checks: dict[str, str] = {}
    password = "Patterns-E2E-Password-123!"
    with tempfile.TemporaryDirectory(prefix="opendash-patterns-e2e-") as directory:
        process, base = launch_server(binary, pathlib.Path(directory))
        try:
            with managed_playwright() as playwright:
                browser = launch_chrome_or_chromium(playwright)
                api_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                ui_ctx = browser.new_context(viewport={"width": 1440, "height": 900}, accept_downloads=True)
                try:
                    api_json(api_ctx, "POST", base, "/auth/setup", {"username": "admin", "password": password}, expected=201)
                    api_csrf = admin_login(api_ctx, base, "admin", password, cms_locale="en")
                    admin_login(ui_ctx, base, "admin", password, cms_locale="en")

                    page = ui_ctx.new_page()
                    page_errors, console_errors, failed_http_urls, allow_http = attach_diagnostics(page)

                    verify_style_a_and_ia_cleanup(page, base)
                    checks["style_a_and_ia_cleanup"] = "PASS"

                    allow_http["active"] = True
                    hero_id = test_cuj01_create_conflict_and_starter(page, api_ctx, base, api_csrf)
                    allow_http["active"] = False
                    checks["cuj01_create_conflict_and_starter"] = "PASS"

                    allow_http["active"] = True
                    test_cuj02_edit_preview_json_cas_and_401(page, ui_ctx, api_ctx, base, api_csrf, hero_id, password)
                    allow_http["active"] = False
                    checks["cuj02_edit_preview_json_cas_and_401"] = "PASS"

                    complex_id = test_cuj03_complex_and_references(page, api_ctx, base, api_csrf)
                    checks["cuj03_complex_and_references"] = "PASS"

                    allow_http["active"] = True
                    test_cuj04_discard_duplicate_export_and_delete(page, base, hero_id, complex_id)
                    allow_http["active"] = False
                    checks["cuj04_discard_duplicate_export_and_delete"] = "PASS"

                    test_cuj05_hub_list_theme_and_cloud_tabs(page, api_ctx, base, api_csrf, hero_id)
                    checks["cuj05_hub_list_theme_and_cloud_tabs"] = "PASS"

                    csp_violations = page.evaluate("() => window.__odCspViolations || []")
                    assert not page_errors, f"Uncaught page errors: {page_errors}"
                    assert not console_errors, f"Unexpected console errors: {console_errors} (http>=400: {failed_http_urls})"
                    assert not csp_violations, f"CSP violations detected: {csp_violations}"
                    checks["diagnostics_zero_errors_csp"] = "PASS"
                finally:
                    api_ctx.close()
                    ui_ctx.close()
                    stop_playwright_safely(playwright, browser)
        finally:
            stop_server(process)
    return checks


def main() -> None:
    parser = argparse.ArgumentParser(description="Patterns Inline Editor & Patterns Hub Chrome E2E")
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BINARY)
    parser.add_argument("--artifacts", type=pathlib.Path, default=pathlib.Path(tempfile.gettempdir()) / "opendash-patterns-e2e-artifacts")
    args = parser.parse_args()
    checks = run(args.binary.resolve(), args.artifacts.resolve())
    print(json.dumps({"status": "PASS", "checks": checks}, indent=2))


if __name__ == "__main__":
    main()
