#!/usr/bin/env python3
"""Chrome E2E acceptance test for Package B: Contact Form -> Google Sheets Apps Script."""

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
import traceback
from contextlib import contextmanager

from playwright.sync_api import expect

from e2e_helpers import (
    admin_login,
    api_json,
    launch_chrome_or_chromium,
    launch_server,
    managed_playwright,
    set_cms_locale,
    stop_playwright_safely,
    stop_server,
)

VALID_EXEC_URL = "https://script.google.com/macros/s/AKfycbz1234567890_abc-DEF/exec"


@contextmanager
def capture_failure(page, artifacts: pathlib.Path):
    try:
        yield
    except Exception:
        traceback.print_exc()
        (artifacts / "failure-url.txt").write_text(page.url, encoding="utf-8")
        (artifacts / "failure-dom.txt").write_text(
            page.locator("body").inner_text(), encoding="utf-8"
        )
        page.screenshot(path=str(artifacts / "failure.png"), full_page=True)
        raise


def run(binary: pathlib.Path, artifacts: pathlib.Path) -> None:
    artifacts.mkdir(parents=True, exist_ok=True)
    checks: dict[str, str] = {}
    with tempfile.TemporaryDirectory(prefix="opendash-sheets-e2e-") as directory:
        root = pathlib.Path(directory).resolve()
        process, base = launch_server(binary, root)
        try:
            with managed_playwright() as playwright:
                browser = launch_chrome_or_chromium(playwright)
                try:
                    ctx = browser.new_context(
                        viewport={"width": 1440, "height": 1000},
                        permissions=["clipboard-read", "clipboard-write"],
                    )
                    api_json(
                        ctx,
                        "POST",
                        base,
                        "/auth/setup",
                        {"username": "admin", "password": "Sheets-E2E-Password-123!"},
                        expected=201,
                    )
                    csrf = admin_login(
                        ctx, base, "admin", "Sheets-E2E-Password-123!", cms_locale="en"
                    )

                    page = ctx.new_page()
                    errors: list[str] = []
                    page.on("pageerror", lambda err: errors.append(str(err)))

                    with capture_failure(page, artifacts):
                        # 1. Create form and reveal Google Sheets panel.
                        page.goto(base + "/admin/#/contact")
                        expect(
                            page.get_by_text(
                                "Save this contact form first to connect Google Sheets sync.",
                                exact=True,
                            )
                        ).to_be_visible()

                        page.get_by_label("Title", exact=True).fill("Website Leads")
                        page.get_by_label("Slug", exact=True).fill("leads")
                        with page.expect_response(
                            lambda r: r.url.endswith("/api/admin/contact/forms")
                            and r.request.method == "POST"
                        ) as create_resp:
                            page.get_by_role("button", name="Create form", exact=True).click()
                        assert create_resp.value.status == 201, create_resp.value.status
                        created = create_resp.value.json()
                        form_id = created["id"]
                        form_ver = created["version"]

                        sheet_panel = page.get_by_test_id("contact-form-sheets-panel")
                        expect(sheet_panel).to_be_visible()
                        enable_cb = sheet_panel.get_by_label(
                            "Enable Google Sheets sync for this form", exact=True
                        )
                        expect(enable_cb).to_be_enabled()
                        checks["create_form_reveals_sheet_panel"] = "PASS"

                        # 2. Setup guide, Generate secret, Copy Apps Script, Clear secret.
                        sheet_panel.get_by_text(
                            "Setup guide & Apps Script code (3 steps)", exact=True
                        ).click()
                        snippet = sheet_panel.get_by_test_id("apps-script-snippet")
                        expect(snippet).to_contain_text("const OPENDASH_SECRET = '';")

                        sheet_panel.get_by_role(
                            "button", name="Generate secret", exact=True
                        ).click()
                        generated = sheet_panel.get_by_label(
                            "New shared secret", exact=True
                        ).input_value()
                        assert len(generated) == 48, len(generated)
                        expect(snippet).to_contain_text(
                            f'const OPENDASH_SECRET = "{generated}";'
                        )

                        copy_btn = sheet_panel.get_by_test_id("copy-apps-script-btn")
                        copy_btn.click()
                        expect(copy_btn).to_contain_text("Copied Apps Script code")

                        secret_action = sheet_panel.get_by_label(
                            "Shared secret action", exact=True
                        )
                        secret_action.select_option("clear")
                        expect(snippet).to_contain_text("const OPENDASH_SECRET = '';")
                        checks["apps_script_guide_generate_and_copy"] = "PASS"

                        # 3. Validation (400) for SSRF host and invalid sheet tab, then save + reload.
                        enable_cb.check()
                        url_input = sheet_panel.get_by_label(
                            "Apps Script Web App URL", exact=True
                        )
                        tab_input = sheet_panel.get_by_label(
                            "Sheet tab name (optional)", exact=True
                        )
                        save_btn = sheet_panel.get_by_role(
                            "button", name="Save Google Sheets settings", exact=True
                        )

                        url_input.fill("https://evil.example.com/hook")
                        with page.expect_response(
                            lambda r: r.url.endswith(f"/forms/{form_id}/sheet")
                            and r.request.method == "PUT"
                        ) as bad_host_resp:
                            save_btn.click()
                        assert bad_host_resp.value.status == 400
                        expect(sheet_panel.get_by_role("alert").first).to_be_visible()

                        url_input.fill(VALID_EXEC_URL)
                        tab_input.fill("Bad/Tab")
                        with page.expect_response(
                            lambda r: r.url.endswith(f"/forms/{form_id}/sheet")
                            and r.request.method == "PUT"
                        ) as bad_tab_resp:
                            save_btn.click()
                        assert bad_tab_resp.value.status == 400
                        expect(sheet_panel.get_by_role("alert").first).to_be_visible()

                        tab_input.fill("Leads")
                        sheet_panel.get_by_role(
                            "button", name="Generate secret", exact=True
                        ).click()
                        save_btn.click()
                        expect(
                            sheet_panel.get_by_text(
                                "Google Sheets settings saved.", exact=True
                            )
                        ).to_be_visible()
                        expect(sheet_panel.get_by_text("Configured", exact=True)).to_be_visible()

                        page.reload()
                        expect(url_input).to_have_value(VALID_EXEC_URL)
                        expect(enable_cb).to_be_checked()
                        expect(tab_input).to_have_value("Leads")
                        expect(sheet_panel.get_by_text("Configured", exact=True)).to_be_visible()
                        expect(secret_action).to_have_value("keep")
                        sheet_panel.get_by_text(
                            "Setup guide & Apps Script code (3 steps)", exact=True
                        ).click()
                        expect(snippet).to_contain_text("'PASTE_YOUR_SECRET_HERE'")
                        checks["validation_save_and_reload_persistence"] = "PASS"

                        # 4. Concurrent 409 conflict rebase + mocked Save & test connection (200 / 502).
                        api_json(
                            ctx,
                            "PUT",
                            base,
                            f"/api/admin/contact/forms/{form_id}/sheet",
                            {
                                "enabled": True,
                                "webhook_url": VALID_EXEC_URL,
                                "sheet_name": "RemoteTab",
                                "secret_update": {"mode": "keep"},
                            },
                            csrf,
                            {"If-Match": '"v1"'},
                        )

                        test_calls: list[str] = []

                        def mock_test_ok(route):
                            test_calls.append(route.request.url)
                            route.fulfill(status=200, json={"ok": True})

                        page.route("**/api/admin/contact/forms/*/sheet/test", mock_test_ok)
                        tab_input.fill("LocalTab")
                        test_btn = sheet_panel.get_by_role(
                            "button", name="Save & test connection", exact=True
                        )
                        with page.expect_response(
                            lambda r: r.url.endswith(f"/forms/{form_id}/sheet")
                            and r.request.method == "PUT"
                        ) as conflict_resp:
                            test_btn.click()
                        assert conflict_resp.value.status == 409
                        assert len(test_calls) == 0, "Test must not run when save hits 409"
                        expect(tab_input).to_have_value("LocalTab")

                        sheet_panel.get_by_role(
                            "button",
                            name="Review latest settings and keep changes",
                            exact=True,
                        ).click()
                        expect(
                            sheet_panel.get_by_text(
                                "Latest Google Sheets settings loaded. Review your changes before saving.",
                                exact=True,
                            )
                        ).to_be_visible()
                        expect(tab_input).to_have_value("LocalTab")

                        test_btn.click()
                        expect(
                            sheet_panel.get_by_text(
                                "Google Sheets connection succeeded.", exact=True
                            )
                        ).to_be_visible()
                        assert len(test_calls) == 1

                        page.unroute("**/api/admin/contact/forms/*/sheet/test", mock_test_ok)

                        def mock_test_fail(route):
                            route.fulfill(
                                status=502,
                                json={
                                    "error": "Could not connect to Google Sheets (apps_script_auth_required)."
                                },
                            )

                        page.route("**/api/admin/contact/forms/*/sheet/test", mock_test_fail)
                        test_btn.click()
                        expect(sheet_panel.get_by_role("alert").first).to_contain_text(
                            "apps_script_auth_required"
                        )
                        page.unroute("**/api/admin/contact/forms/*/sheet/test", mock_test_fail)
                        checks["conflict_409_and_save_before_test"] = "PASS"

                        # 5. Disable sync before public submit to avoid live outbound calls.
                        enable_cb.uncheck()
                        save_btn.click()
                        expect(
                            sheet_panel.get_by_text(
                                "Google Sheets settings saved.", exact=True
                            )
                        ).to_be_visible()

                        # 6. Public submission + Inbox state + Details manual sync.
                        sub_resp = ctx.request.post(
                            base + f"/api/public/contact/{form_id}",
                            headers={
                                "Origin": base,
                                "Content-Type": "application/x-www-form-urlencoded",
                            },
                            data=(
                                f"form_version={form_ver}&nonce={'a' * 64}"
                                "&name=Alice&email=alice%40example.com&message=Hello+Sheets"
                            ),
                            max_redirects=0,
                        )
                        assert sub_resp.status == 303, (sub_resp.status, sub_resp.text()[:200])

                        page.goto(base + "/admin/#/contact/inbox")
                        expect(page.get_by_test_id("inbox-sheet-state").first).to_have_text(
                            "Disabled"
                        )

                        page.get_by_test_id("contact-open-message").first.click()
                        history = page.get_by_test_id("contact-sheet-history")
                        expect(history).to_be_visible()
                        expect(history).to_contain_text("Not synced yet.")
                        sync_btn = page.get_by_test_id("contact-sync-sheet-btn")
                        expect(sync_btn).to_have_text("Sync to Google Sheets")

                        sync_requests: list[tuple[str | None, object]] = []

                        def mock_sync(route):
                            sync_requests.append(
                                (
                                    route.request.headers.get("if-match"),
                                    route.request.post_data_json,
                                )
                            )
                            route.fulfill(
                                status=200,
                                json={
                                    "id": 1,
                                    "attempt_number": 1,
                                    "version": 1,
                                    "state": "sent",
                                    "diagnostic_code": None,
                                    "started_at": "2026-12-04T00:00:00Z",
                                    "finished_at": "2026-12-04T00:00:01Z",
                                },
                            )

                        page.route("**/api/admin/contact/submissions/*/sync-sheet", mock_sync)
                        with page.expect_response(
                            lambda r: r.url.endswith("/sync-sheet")
                            and r.request.method == "POST"
                        ):
                            sync_btn.click()
                        page.unroute("**/api/admin/contact/submissions/*/sync-sheet", mock_sync)
                        assert sync_requests == [('"v0"', {"acknowledge_duplicate_risk": False})], sync_requests
                        checks["inbox_state_and_manual_sync_ui"] = "PASS"

                        # 7. Switch CMS locale to Vietnamese and force a full SPA reload to refresh i18n bootstrap.
                        set_cms_locale(ctx, base, csrf, "vi")
                        page.goto(base + "/admin/#/contact")
                        page.reload()
                        expect(
                            page.get_by_text("Đồng bộ Google Sheets (Apps Script)", exact=True)
                        ).to_be_visible()
                        checks["vietnamese_locale_ui"] = "PASS"

                        page.screenshot(path=str(artifacts / "contact-sheets-vi.png"), full_page=True)
                        assert not errors, errors
                        checks["zero_javascript_page_errors"] = "PASS"
                        (artifacts / "summary.json").write_text(
                            json.dumps(checks, ensure_ascii=False, indent=2), encoding="utf-8"
                        )
                finally:
                    stop_playwright_safely(playwright, browser)
        finally:
            stop_server(process)
    print(json.dumps(checks, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--binary",
        type=pathlib.Path,
        default=pathlib.Path("cms/target/debug/opendash"),
    )
    parser.add_argument(
        "--artifact-dir",
        type=pathlib.Path,
        default=pathlib.Path("/private/tmp/contact-google-sheets-e2e"),
    )
    args = parser.parse_args()
    run(args.binary.resolve(), args.artifact_dir.resolve())
