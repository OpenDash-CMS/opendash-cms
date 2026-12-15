#!/usr/bin/env python3
"""Playwright Chrome E2E acceptance suite for Wave 2 P1-B (CUJ-01 .. CUJ-05)."""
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
import platform
import tempfile
import traceback

from playwright.sync_api import expect
from e2e_helpers import (
    admin_login,
    api_json,
    confirm_dialog,
    launch_chrome_or_chromium,
    launch_server,
    make_png,
    managed_playwright,
    stop_playwright_safely,
    stop_server,
)


def assert_zero_overflow(page, label: str) -> None:
    metrics = page.evaluate(
        "() => ({ sw: document.documentElement.scrollWidth, iw: window.innerWidth })"
    )
    assert metrics["sw"] <= metrics["iw"], (label, metrics)


def run(binary: pathlib.Path, artifacts: pathlib.Path, checks: dict[str, str]) -> None:
    parent_dir = artifacts.parent.resolve()
    with tempfile.TemporaryDirectory(prefix="p1b-e2e-", dir=str(parent_dir)) as temporary:
        root = pathlib.Path(temporary).resolve() / "site"
        root.mkdir(mode=0o700)
        server, base = launch_server(binary, root)
        try:
            with managed_playwright() as playwright:
                browser = launch_chrome_or_chromium(playwright)
                try:
                    errors: list[str] = []
                    console_errors: list[str] = []
                    setup_complete = False

                    def record_console(msg) -> None:
                        if msg.type != "error":
                            return
                        url = (msg.location or {}).get("url", "")
                        if url.endswith("/favicon.ico") and "404" in msg.text:
                            return
                        if not setup_complete and "401" in msg.text and url.endswith("/auth/me"):
                            return
                        console_errors.append(f"{msg.text} ({url})")

                    ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                    page = ctx.new_page()
                    page.on("pageerror", lambda err: errors.append(str(err)))
                    page.on("console", record_console)

                    # Setup Admin + Editor + Options Page + CPT + Contact Form + Submission.
                    page.goto(base + "/admin/", wait_until="domcontentloaded")
                    expect(page.locator("#auth-setup")).to_have_attribute("type", "submit")
                    page.get_by_role("button", name="Show password", exact=True).click()
                    expect(page.locator("#auth-password")).to_have_attribute("type", "text")
                    page.get_by_role("button", name="Hide password", exact=True).click()
                    checks["setup_primary_cta_and_password_toggle"] = "PASS"

                    admin_pw = "P1B-Admin-Pass-12345!"
                    editor_pw = "P1B-Editor-Pass-12345!"
                    api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": admin_pw}, expected=201)
                    csrf = admin_login(ctx, base, "admin", admin_pw, cms_locale="en")
                    setup_complete = True
                    api_json(
                        ctx, "POST", base, "/api/admin/users",
                        {"username": "editor", "password": editor_pw, "role": "editor"},
                        csrf, expected=201,
                    )
                    api_json(
                        ctx, "POST", base, "/api/admin/content-types",
                        {
                            "key": "case_study",
                            "label": "Case Studies",
                            "settings": {"public": True, "has_archive": True, "publication": "draft_publish", "supports": ["editor"]},
                        },
                        csrf, expected=201,
                    )
                    api_json(
                        ctx, "POST", base, "/api/admin/options-pages",
                        {
                            "page_key": "brand_hub",
                            "title": "Brand Hub",
                            "menu_label": "Brand Hub",
                            "description": "",
                            "menu_icon": "settings",
                            "parent_menu": "content",
                            "menu_position": 15,
                            "min_edit_role": "editor",
                        },
                        csrf, expected=201,
                    )
                    form = api_json(
                        ctx, "POST", base, "/api/admin/contact/forms",
                        {
                            "slug": "support",
                            "title": "Support",
                            "status": "active",
                            "schema": {
                                "version": 1,
                                "fields": [
                                    {"key": "name", "label": "Name", "kind": "text", "required": True},
                                    {"key": "agree", "label": "Agree", "kind": "checkbox", "required": False},
                                ],
                                "reply_to_field": None,
                            },
                        },
                        csrf, expected=201,
                    )
                    sub1 = ctx.request.post(
                        base + f'/api/public/contact/{form["id"]}',
                        headers={"Origin": base, "Content-Type": "application/x-www-form-urlencoded"},
                        data=f"form_version={form['version']}&nonce={'a' * 64}&name=Alice&agree=true",
                        max_redirects=0,
                    )
                    assert sub1.status == 303, (sub1.status, sub1.text()[:200])
                    sub2 = ctx.request.post(
                        base + f'/api/public/contact/{form["id"]}',
                        headers={"Origin": base, "Content-Type": "application/x-www-form-urlencoded"},
                        data=f"form_version={form['version']}&nonce={'b' * 64}&name=Bob&agree=true",
                        max_redirects=0,
                    )
                    assert sub2.status == 303, (sub2.status, sub2.text()[:200])

                    # CUJ-01: Command Palette, Breadcrumb links, options-page title, persistent sidebar expansion.
                    page.goto(base + "/admin/#/dashboard", wait_until="domcontentloaded")
                    page.reload(wait_until="domcontentloaded")
                    expect(page.get_by_test_id("dashboard-quick-draft")).to_be_visible(timeout=20000)
                    assert_zero_overflow(page, "admin_desktop_dashboard")

                    nav = page.locator("#admin-navigation nav")
                    nav.locator('button[aria-controls="od-nav-sub-plugins"]').click()
                    expect(nav.locator('button[aria-controls="od-nav-sub-plugins"]')).to_have_attribute("aria-expanded", "true")

                    modifier = "Meta" if platform.system() == "Darwin" else "Control"
                    page.keyboard.press(f"{modifier}+k")
                    expect(page.get_by_test_id("command-palette-modal")).to_be_visible(timeout=10000)
                    page.get_by_test_id("command-palette-input").fill("Brand Hub")
                    page.keyboard.press("Enter")
                    expect(page).to_have_url(base + "/admin/#/options/brand_hub", timeout=10000)
                    expect(page.get_by_role("heading", name="Brand Hub", exact=True)).to_be_visible()
                    expect(nav.locator('button[aria-controls="od-nav-sub-plugins"]')).to_have_attribute("aria-expanded", "true")
                    nav.locator('a[href="#/dashboard"]').click()
                    expect(page).to_have_url(base + "/admin/#/dashboard")
                    checks["cuj01_command_palette_breadcrumbs_options_title"] = "PASS"

                    # CUJ-02: Activity Bell per-item vs Mark all read.
                    bell = page.get_by_test_id("topbar-activity-bell")
                    expect(bell).to_be_visible()
                    bell.click()
                    popover = page.get_by_test_id("activity-bell-popover")
                    expect(popover).to_be_visible()
                    first_unread_before = popover.locator('[data-activity-unread="true"]').count()
                    assert first_unread_before >= 1, first_unread_before
                    popover.get_by_test_id("activity-bell-view-all").click()
                    expect(page).to_have_url(base + "/admin/#/tools/activity")
                    bell.click()
                    expect(popover.locator('[data-activity-unread="true"]')).to_have_count(first_unread_before)
                    popover.get_by_test_id("activity-mark-all-read").click()
                    expect(popover.locator('[data-activity-unread="true"]')).to_have_count(0)
                    checks["cuj02_activity_bell_mark_read"] = "PASS"

                    # CUJ-03: Dashboard Quick Draft -> Recent drafts & edits + non-flicker refresh.
                    page.goto(base + "/admin/#/dashboard", wait_until="domcontentloaded")
                    expect(page.get_by_test_id("dashboard-open-studio")).to_be_visible()
                    expect(page.get_by_test_id("dashboard-cpt-shortcuts")).to_have_count(1)
                    page.locator("#quick-draft-title").fill("Quick Draft Entry")
                    page.locator("#quick-draft-notes").fill("Body line 1")
                    page.get_by_test_id("quick-draft-submit").click()
                    expect(page.get_by_text('Saved draft “Quick Draft Entry”.')).to_be_visible(timeout=15000)
                    expect(page.get_by_test_id("dashboard-recent-entries")).to_contain_text("Quick Draft Entry")
                    checks["cuj03_dashboard_quick_draft_and_recent_entries"] = "PASS"

                    # CUJ-04: Media direct upload + split checked vs inspected + MediaPicker invalid notice fix.
                    bad_file = root / "bad.txt"
                    bad_file.write_text("not an image", encoding="utf-8")
                    good_png = root / "sample.png"
                    good_png.write_bytes(make_png(77, 16, 16))
                    page.goto(base + "/admin/#/media/upload", wait_until="domcontentloaded")
                    expect(page.get_by_role("heading", name="Media library", exact=True)).to_be_visible()
                    expect(page.get_by_test_id("media-kind-filter")).to_be_visible()
                    page.locator("#od-media-files").set_input_files(str(good_png))
                    expect(page.get_by_text("Uploaded 1 files. The library has been updated.")).to_be_visible(timeout=15000)
                    expect(page.get_by_test_id("media-upload-dialog")).to_have_count(0)

                    card = page.get_by_role("button", name="View image details: sample.png")
                    card.click()
                    expect(page.get_by_test_id("media-details-drawer")).to_be_visible()
                    expect(card).to_have_attribute("data-media-inspected", "true")
                    expect(page.get_by_role("button", name="Save metadata")).to_be_disabled()
                    page.get_by_label("Title", exact=True).fill("Temp Title")
                    expect(page.get_by_role("button", name="Save metadata")).to_be_enabled()
                    page.get_by_role("button", name="Discard changes").click()
                    expect(page.get_by_role("button", name="Save metadata")).to_be_disabled()
                    page.get_by_test_id("media-details-drawer").get_by_role("button", name="Close").click()

                    page.goto(base + "/admin/#/posts/new", wait_until="domcontentloaded")
                    img_btn = page.get_by_role("button", name="Image", exact=True)
                    expect(img_btn).to_be_visible(timeout=20000)
                    img_btn.click()
                    picker = page.get_by_test_id("media-picker-dialog")
                    expect(picker).to_be_visible(timeout=15000)
                    expect(picker.get_by_text("Search media library")).to_be_visible()
                    picker.locator('input[type="file"]').set_input_files(str(bad_file))
                    expect(picker.get_by_text("Uploaded 0 media files.")).to_have_count(0)
                    expect(picker.get_by_role("alert")).to_be_visible()
                    picker.get_by_role("button", name="Close").click()
                    checks["cuj04_media_and_picker_style_a"] = "PASS"

                    # CUJ-05: Contact unread badge, dirty switch guard, unsaved popover Discard, split-pane inbox, in-place auto-read.
                    page.goto(base + "/admin/#/contact", wait_until="domcontentloaded")
                    expect(page.get_by_test_id("contact-tabs-inbox")).to_contain_text("2", timeout=15000)
                    page.get_by_label("Title", exact=True).fill("Support Edited")
                    expect(page.get_by_test_id("unsaved-changes-trigger")).to_be_visible()
                    page.get_by_test_id("unsaved-changes-trigger").click()
                    expect(page.get_by_test_id("unsaved-changes-popover")).to_be_visible()
                    page.get_by_test_id("unsaved-discard-contact").click()
                    confirm_dialog(page)
                    expect(page.get_by_label("Title", exact=True)).to_have_value("Support")

                    page.get_by_test_id("contact-tabs-inbox").click()
                    expect(page).to_have_url(base + "/admin/#/contact/inbox")
                    page.get_by_label("Message status").select_option("unread")
                    expect(page.get_by_test_id("contact-open-message")).to_have_count(2, timeout=15000)
                    page.get_by_test_id("contact-open-message").first.click()
                    expect(page.get_by_test_id("contact-message-split-pane")).to_be_visible()
                    expect(page.get_by_test_id("contact-open-message")).to_have_count(2)
                    expect(page.get_by_test_id("contact-message-split-pane")).to_contain_text("Yes")
                    expect(page.get_by_test_id("contact-tabs-inbox")).to_contain_text("1")
                    expect(page.locator("#user-panel")).to_have_count(0)
                    expect(page.get_by_test_id("sidebar-cms-version")).to_contain_text("v0.")
                    checks["cuj05_contact_dirty_unread_and_split_pane"] = "PASS"

                    # Mobile 390x844 checks: zero overflow + sidebar footer profile/logout + Contact modal.
                    page.set_viewport_size({"width": 390, "height": 844})
                    assert_zero_overflow(page, "mobile_contact_inbox")
                    expect(page.get_by_test_id("contact-message-modal")).to_be_visible()
                    page.get_by_test_id("contact-message-modal").get_by_role("button", name="Close").first.click()
                    page.get_by_role("button", name="Open menu").click()
                    expect(page.get_by_test_id("sidebar-profile-link")).to_be_visible()
                    expect(page.get_by_test_id("sidebar-auth-logout")).to_be_visible()
                    page.keyboard.press("Escape")
                    assert_zero_overflow(page, "mobile_topbar")
                    checks["mobile_390_zero_overflow_and_modal"] = "PASS"

                    # Editor RBAC check: no Open Studio on Dashboard, no admin items in Command Palette.
                    ed_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                    ed_page = ed_ctx.new_page()
                    ed_page.on("pageerror", lambda err: errors.append(str(err)))
                    ed_page.on("console", record_console)
                    api_json(ed_ctx, "POST", base, "/auth/login", {"username": "editor", "password": editor_pw})
                    ed_page.goto(base + "/admin/#/dashboard", wait_until="domcontentloaded")
                    expect(ed_page.get_by_test_id("dashboard-quick-draft")).to_be_visible(timeout=20000)
                    expect(ed_page.get_by_test_id("dashboard-open-studio")).to_have_count(0)
                    ed_page.keyboard.press(f"{modifier}+k")
                    ed_page.get_by_test_id("command-palette-input").fill("backup")
                    expect(ed_page.get_by_text("No matching admin pages found.")).to_be_visible()
                    ed_ctx.close()
                    checks["editor_rbac_dashboard_and_palette"] = "PASS"

                    assert not errors, errors
                    assert not console_errors, console_errors
                    checks["zero_console_and_page_errors"] = "PASS"
                finally:
                    stop_playwright_safely(playwright, browser)
        finally:
            stop_server(server)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, required=True)
    parser.add_argument("--artifact-dir", type=pathlib.Path, required=True)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    artifacts = args.artifact_dir.resolve()
    artifacts.mkdir(mode=0o700, parents=True, exist_ok=True)
    checks: dict[str, str] = {}
    try:
        run(binary, artifacts, checks)
    except Exception:
        checks["error"] = traceback.format_exc()
        (artifacts / "summary.json").write_text(json.dumps(checks, indent=2), encoding="utf-8")
        raise
    (artifacts / "summary.json").write_text(json.dumps(checks, indent=2), encoding="utf-8")
    print(json.dumps(checks, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
