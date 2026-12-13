#!/usr/bin/env python3
"""Chrome Playwright E2E regression for Wave 3 P2: Settings, SEO, Redirects/404, and Mobile EntryList."""
from __future__ import annotations

import argparse
import pathlib
import sys
import tempfile
import traceback

from playwright.sync_api import expect

from e2e_helpers import (
    admin_login,
    api_json,
    cancel_dialog,
    confirm_dialog,
    launch_chrome_or_chromium,
    launch_server,
    managed_playwright,
    stop_playwright_safely,
    stop_server,
)

ROOT = pathlib.Path(__file__).resolve().parents[2]
DEFAULT_BINARY = ROOT / "cms" / "target" / "debug" / "opendash"


def attach_telemetry(page):
    page_errors: list[str] = []
    console_errors: list[str] = []
    bad_responses: list[str] = []
    page.on("pageerror", lambda err: page_errors.append(str(err)))
    page.on(
        "console",
        lambda msg: console_errors.append(f"{msg.text} ({msg.location.get('url', '')})")
        if msg.type == "error" and not msg.location.get("url", "").endswith("/favicon.ico")
        else None,
    )
    page.on(
        "response",
        lambda res: bad_responses.append(f"{res.status} {res.url}")
        if res.status >= 400 and not res.url.endswith("/favicon.ico")
        else None,
    )
    page.add_init_script(
        "window.__cspViolations = [];"
        "document.addEventListener('securitypolicyviolation', e => "
        "window.__cspViolations.push(e.violatedDirective + ':' + e.blockedURI));"
    )
    return page_errors, console_errors, bad_responses


def assert_no_overflow(page, label: str) -> None:
    metrics = page.evaluate(
        "() => ({ sw: document.documentElement.scrollWidth, iw: window.innerWidth })"
    )
    assert metrics["sw"] <= metrics["iw"], f"{label}: horizontal overflow {metrics}"


def assert_clean(page, pe, ce, br, label: str) -> None:
    csp = page.evaluate("window.__cspViolations || []")
    assert not pe, f"{label} pageerror: {pe}"
    assert not ce, f"{label} console.error: {ce} (bad_http={br})"
    assert not br, f"{label} bad HTTP responses: {br}"
    assert not csp, f"{label} CSP violations: {csp}"
    assert_no_overflow(page, label)


def seed_site(ctx, base: str, csrf: str) -> None:
    for slug, title in [("about-us", "About Us"), ("news-hub", "News Hub")]:
        created = api_json(
            ctx,
            "POST",
            base,
            "/api/admin/content-types/page/entries",
            {"slug": slug, "title": title, "values": {"body": title}},
            csrf,
            expected=201,
        )
        api_json(
            ctx,
            "POST",
            base,
            f"/api/admin/content-types/page/entries/{created['id']}/publication",
            {"status": "published"},
            csrf,
            {"If-Match": f'"v{created["version"]}"'},
            expected=200,
        )
    post = api_json(
        ctx,
        "POST",
        base,
        "/api/admin/content-types/post/entries",
        {"slug": "launch-note", "title": "Launch Note", "values": {"body": "Launch body"}},
        csrf,
        expected=201,
    )
    api_json(
        ctx,
        "POST",
        base,
        f"/api/admin/content-types/post/entries/{post['id']}/publication",
        {"status": "published"},
        csrf,
        {"If-Match": f'"v{post["version"]}"'},
        expected=200,
    )
    for src, tgt in [("/old-one", "/about-us"), ("/old-two", "/news-hub")]:
        api_json(
            ctx,
            "POST",
            base,
            "/api/admin/redirects",
            {"source_path": src, "target_url": tgt, "status_code": 301, "enabled": True, "note": "p2"},
            csrf,
            expected=201,
        )
    assert ctx.request.get(f"{base}/missing-404-sweep").status == 404
    smtp_cur = api_json(ctx, "GET", base, "/api/admin/settings/smtp")
    api_json(
        ctx,
        "PUT",
        base,
        "/api/admin/settings/smtp",
        {
            "enabled": True,
            "provider": "smtp",
            "provider_config": {},
            "host": "smtp.example.com",
            "port": 587,
            "tls_mode": "starttls",
            "username": "",
            "password_update": {"mode": "keep"},
            "from_address": "noreply@example.com",
            "recipient_address": "ops@example.com",
        },
        csrf,
        {"If-Match": f'"v{smtp_cur["version"]}"'},
        expected=200,
    )


def verify_seo(page, base: str, pe, ce, br) -> None:
    page.goto(f"{base}/admin/#/settings/seo", wait_until="domcontentloaded")
    expect(page.get_by_test_id("seo-redirects-link")).to_have_count(1, timeout=15000)
    expect(page.get_by_test_id("homepage-serp-preview")).to_be_visible()
    page.get_by_text("Advanced media ID", exact=True).click()
    expect(page.locator("#seo-og-image-input")).to_be_visible()
    page.get_by_role("tab", name="Sitemaps", exact=True).click()
    expect(page.get_by_test_id("sitemap-index-status")).to_be_visible(timeout=15000)
    page.get_by_test_id("sitemap-reason-filter").select_option("sitemap_scope_excluded")
    page.get_by_role("button", name="Filter", exact=True).click()
    expect(page.get_by_test_id("sitemap-diagnostics-empty")).to_be_visible(timeout=10000)
    page.get_by_test_id("sitemap-reset-filters-btn").click()
    page.get_by_test_id("sitemap-open-metadata-defaults").click()
    expect(page.get_by_role("button", name="Save defaults", exact=True)).to_be_visible(timeout=15000)
    assert_clean(page, pe, ce, br, "seo-1440")


def verify_redirects_and_404(page, base: str, pe, ce, br) -> None:
    page.goto(f"{base}/admin/#/tools/redirects", wait_until="domcontentloaded")
    expect(page.get_by_test_id("manual-redirects-panel")).to_be_visible(timeout=15000)

    page.get_by_test_id("redirect-add-btn").click()
    expect(page.get_by_test_id("redirect-form-modal")).to_be_visible()
    page.get_by_test_id("redirect-suggest-toggle").click()
    expect(page.get_by_test_id("redirect-suggest-panel")).to_be_visible()
    about_suggestion = page.get_by_test_id("redirect-target-suggestion").filter(has_text="/about-us").first
    expect(about_suggestion).to_be_visible(timeout=10000)
    about_suggestion.click()
    expect(page.get_by_test_id("redirect-target-input")).to_have_value("/about-us")

    modal_cancel = page.get_by_test_id("redirect-form-modal").get_by_role("button", name="Cancel", exact=True).first
    modal_cancel.click()
    cancel_dialog(page)
    expect(page.get_by_test_id("redirect-form-modal")).to_be_visible()
    modal_cancel.click()
    confirm_dialog(page)
    expect(page.get_by_test_id("redirect-form-modal")).to_have_count(0)

    page.get_by_label("Select redirect /old-one", exact=True).check()
    page.get_by_label("Select redirect /old-two", exact=True).check()
    expect(page.get_by_test_id("redirect-bulk-actions")).to_be_visible()
    page.get_by_test_id("redirect-bulk-disable-btn").click()
    expect(page.locator("tr", has_text="/old-one").get_by_text("Disabled")).to_be_visible(timeout=15000)

    page.get_by_label("Select redirect /old-one", exact=True).check()
    page.get_by_label("Select redirect /old-two", exact=True).check()
    page.get_by_test_id("redirect-bulk-delete-btn").click()
    confirm_dialog(page)
    expect(page.get_by_test_id("redirects-empty-state")).to_be_visible(timeout=15000)

    page.get_by_role("tab", name="404 Log", exact=True).click()
    expect(page.locator("tr", has_text="/missing-404-sweep")).to_be_visible(timeout=15000)
    page.get_by_test_id("not-found-search-input").fill("zz-missing-none-999")
    expect(page.get_by_test_id("not-found-empty-state")).to_be_visible(timeout=10000)
    page.get_by_test_id("not-found-reset-filters").click()
    expect(page.locator("tr", has_text="/missing-404-sweep")).to_be_visible(timeout=10000)
    assert_clean(page, pe, ce, br, "redirects-404-1440")


def verify_settings(page, base: str, pe, ce, br) -> None:
    page.goto(f"{base}/admin/#/settings/general", wait_until="domcontentloaded")
    title_input = page.locator("#od-site-title")
    expect(title_input).to_be_visible(timeout=15000)
    orig_title = title_input.input_value()
    current_tz = page.locator("#od-timezone").input_value()
    page.get_by_test_id("timezone-search-input").fill("Tokyo")
    options = page.locator("#od-timezone option").all_text_contents()
    assert current_tz in options and "Asia/Tokyo" in options, options

    title_input.fill(f"{orig_title} Modified")
    page.get_by_test_id("general-discard-btn").click()
    confirm_dialog(page)
    expect(title_input).to_have_value(orig_title)
    expect(page.get_by_test_id("public-csp-mode-select")).to_be_hidden()
    expect(page.get_by_test_id("auth-2fa-policy-select")).to_be_hidden()

    updated_title = f"{orig_title} Live Sync"
    gen_save_btn = page.locator("#general-settings-panel-general").get_by_role("button", name="Save settings", exact=True)
    title_input.fill(updated_title)
    gen_save_btn.click()
    expect(page.get_by_text("Website settings saved.")).to_be_visible(timeout=15000)
    expect(gen_save_btn).to_be_disabled(timeout=15000)
    expect(page.locator("#admin-navigation a.od-brand")).to_contain_text(updated_title)
    title_input.fill(orig_title)
    gen_save_btn.click()
    expect(gen_save_btn).to_be_disabled(timeout=15000)
    expect(page.locator("#admin-navigation a.od-brand")).to_contain_text(orig_title)

    page.goto(f"{base}/admin/#/settings/security", wait_until="domcontentloaded")
    expect(page.get_by_test_id("public-csp-mode-select")).to_be_visible(timeout=15000)
    expect(page.get_by_test_id("auth-2fa-policy-select")).to_be_visible(timeout=15000)
    expect(page).to_have_url(f"{base}/admin/#/settings/general?tab=security")

    page.goto(f"{base}/admin/#/settings/nonexistent", wait_until="domcontentloaded")
    expect(page.get_by_test_id("settings-not-found")).to_be_visible(timeout=15000)
    expect(page.locator("h1")).to_have_text("Settings page not found")
    expect(page.get_by_test_id("settings-not-found").get_by_role("heading", name="Settings page not found", exact=True)).to_be_visible()
    page.get_by_role("button", name="Back to General settings", exact=True).click()
    expect(page.locator("#od-site-title")).to_be_visible(timeout=15000)

    page.goto(f"{base}/admin/#/settings/reading", wait_until="domcontentloaded")
    home_search = page.get_by_test_id("reading-page-search")
    posts_search = page.get_by_test_id("reading-posts-page-search")
    expect(home_search).to_be_visible(timeout=15000)
    home_search.fill("About")
    posts_search.fill("News")
    expect(home_search).to_have_value("About")
    expect(posts_search).to_have_value("News")
    expect(page.locator('nav[aria-label="Related settings"]')).to_have_count(0)
    page.goto(f"{base}/admin/#/settings/permalinks", wait_until="domcontentloaded")
    expect(page.get_by_test_id("permalink-settings")).to_be_visible(timeout=15000)
    expect(page.locator('nav[aria-label="Related settings"]')).to_have_count(0)
    page.goto(f"{base}/admin/#/settings/reading", wait_until="domcontentloaded")
    expect(page.get_by_test_id("reading-settings")).to_be_visible(timeout=15000)

    page.goto(f"{base}/admin/#/settings/multilingual", wait_until="domcontentloaded")
    page.get_by_role("tab", name="Language packs", exact=True).click()
    pack_locale = page.get_by_test_id("l10n-pack-locale")
    expect(pack_locale).to_be_visible(timeout=15000)
    expect(page.get_by_text("Embedded core").first).to_be_visible(timeout=15000)
    expect(page.get_by_text("embedded_core")).to_have_count(0)
    pack_locale.fill("fr")
    page.locator("#multilingual-tab-languages").click()
    cancel_dialog(page)
    expect(pack_locale).to_be_visible()
    page.get_by_test_id("l10n-pack-clear").click()
    page.locator("#multilingual-tab-languages").click()
    expect(page.get_by_test_id("content-locales-section")).to_be_visible(timeout=15000)

    page.goto(f"{base}/admin/#/settings/smtp", wait_until="domcontentloaded")
    expect(page.get_by_test_id("smtp-send-test-btn")).to_be_visible(timeout=15000)
    expect(page.get_by_role("button", name="Save email settings", exact=True)).to_be_disabled()
    host_input = page.get_by_label("SMTP host", exact=True)
    host_input.fill("smtp2.example.com")
    expect(page.get_by_role("button", name="Save & send test", exact=True)).to_be_visible()
    page.get_by_test_id("smtp-discard-btn").click()
    confirm_dialog(page)
    expect(host_input).to_have_value("smtp.example.com")
    expect(page.get_by_test_id("smtp-send-test-btn")).to_be_visible()
    assert_clean(page, pe, ce, br, "settings-1440")


def verify_mobile_390(page, base: str, pe, ce, br) -> None:
    page.set_viewport_size({"width": 390, "height": 844})
    for route in ["#/settings/seo", "#/tools/redirects", "#/settings/general", "#/settings/general?tab=security", "#/settings/commerce"]:
        page.goto(f"{base}/admin/{route}", wait_until="domcontentloaded")
        page.wait_for_timeout(300)
        assert_clean(page, pe, ce, br, f"mobile-390-{route}")

    page.goto(f"{base}/admin/#/posts", wait_until="domcontentloaded")
    expect(page.get_by_test_id("entry-mobile-cards")).to_be_visible(timeout=15000)
    expect(page.get_by_test_id("pagination-page-input")).to_be_visible(timeout=15000)
    expect(page.get_by_test_id("entry-table")).to_be_hidden()
    assert_clean(page, pe, ce, br, "mobile-390-posts")

    page.locator("#entry-table-search-post").fill("zz-no-post-match-999")
    expect(page.get_by_test_id("entry-list-empty-state")).to_be_visible(timeout=10000)
    page.get_by_test_id("entry-reset-filters").click()
    expect(page.get_by_test_id("entry-mobile-cards")).to_be_visible(timeout=10000)
    assert_clean(page, pe, ce, br, "mobile-390-posts-reset")


def run(binary: pathlib.Path, artifacts: pathlib.Path) -> None:
    artifacts.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="p2-style-a-sweep-", dir=str(artifacts)) as tmp:
        root = pathlib.Path(tmp) / "site"
        root.mkdir(mode=0o700)
        server, base = launch_server(binary, root)
        try:
            with managed_playwright() as pw:
                browser = launch_chrome_or_chromium(pw)
                ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                api_json(
                    ctx,
                    "POST",
                    base,
                    "/auth/setup",
                    {"username": "admin", "password": "StyleA-Sweep-Pass-123!"},
                    expected=201,
                )
                csrf = admin_login(ctx, base, "admin", "StyleA-Sweep-Pass-123!", cms_locale="en")
                seed_site(ctx, base, csrf)
                page = ctx.new_page()
                pe, ce, br = attach_telemetry(page)
                try:
                    verify_seo(page, base, pe, ce, br)
                    verify_redirects_and_404(page, base, pe, ce, br)
                    verify_settings(page, base, pe, ce, br)
                    verify_mobile_390(page, base, pe, ce, br)
                except Exception:
                    traceback.print_exc()
                    (artifacts / "failure-url.txt").write_text(page.url, encoding="utf-8")
                    raise
                finally:
                    ctx.close()
                    stop_playwright_safely(pw, browser)
        finally:
            stop_server(server)
    print("PASS settings_seo_style_a_sweep_e2e.py")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BINARY)
    parser.add_argument("--artifact-dir", type=pathlib.Path, default=pathlib.Path(tempfile.gettempdir()) / "p2-e2e")
    args = parser.parse_args()
    run(args.binary, args.artifact_dir)
    return 0


if __name__ == "__main__":
    sys.exit(main())
