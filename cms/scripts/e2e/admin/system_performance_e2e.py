"""Admin system routes, cache policy and browser guards on disposable sites."""
import argparse
import os
from pathlib import Path
import secrets
import sqlite3
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from _env import setup_paths
setup_paths()
from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, free_port, set_cms_locale
from full_page_cache_benchmark import server, setup

PATH = "/api/admin/settings/performance"


def check_layout(page, name, width):
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth+1"), name
    if out := os.getenv("OD_SYSTEM_SHOTS"):
        page.screenshot(path=str(Path(out) / f"{name}-{width}.png"), full_page=True, animations="disabled")


def exercise(ctx, base, csrf):
    page = ctx.new_page()
    expect.set_options(timeout=15000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script("Object.defineProperty(navigator,'clipboard',{value:undefined})")
    first = ctx.request.get(base + PATH)
    assert first.ok and first.headers["cache-control"] == "no-store"
    assert not first.json()["settings"]["enabled"]
    headers = {"Origin": base, "X-CSRF-Token": csrf}
    for status, extra, payload in [
        (428, {}, {"enabled": True}),
        (412, {"If-Match": '"performance-99"'}, {"enabled": True}),
        (400, {"If-Match": first.headers["etag"]}, {"ttl_seconds": 0, "max_mib": 1}),
        (400, {"If-Match": first.headers["etag"]}, {"enabled": True, "unexpected": 1}),
    ]:
        r = ctx.request.put(base + PATH, headers=headers | extra, data=payload)
        assert r.status == status and r.headers["cache-control"] == "no-store", (r.status, r.text())
    page.goto(base + "/admin/#/settings/performance")
    toggle = page.get_by_role("switch")
    expect(toggle).to_be_visible(timeout=20000)
    toggle.focus()
    toggle.press("Space")
    expect(toggle).to_have_attribute("aria-checked", "true")
    ttl = page.locator('[name="ttl_seconds"]')
    ttl.fill("25")
    page.locator('[name="max_mib"]').fill("8")
    expect(toggle).to_be_disabled()
    save = page.get_by_role("button", name="Save settings", exact=True)
    current = ctx.request.get(base + PATH)
    api_json(ctx, "PUT", base, PATH, {"ttl_seconds": 12, "max_mib": 4}, csrf,
             {"If-Match": current.headers["etag"]})
    save.click()
    expect(ttl).to_have_value("25")
    page.get_by_role("button", name="Keep my changes").click()
    save.click()
    expect(toggle).to_be_enabled()
    assert ctx.request.get(base + PATH).json()["settings"] == {"ttl_seconds": 25, "max_mib": 8, "enabled": True}
    with page.expect_response("**/api/admin/system/cache-clear") as response:
        page.get_by_test_id("system-cache-clear").click()
        page.get_by_role("button", name="Confirm", exact=True).click()
    assert response.value.ok and response.value.headers["cache-control"] == "no-store"
    # Independent sources, explicit DB failure and clipboard fallback.
    page.route("**/api/health", lambda r: r.fulfill(status=503, body="Database unavailable"), times=1)
    page.goto(base + "/admin/#/tools/health")
    expect(page).to_have_url(base + "/admin/#/system/overview")
    expect(page.get_by_test_id("system-overview")).to_contain_text("HTTP 503")
    page.get_by_test_id("system-status-retry").first.click()
    expect(page.get_by_test_id("system-overview")).to_contain_text("HTTP 200")
    page.get_by_role("button", name="Copy system report").click()
    report = page.get_by_role("textbox", name="System report").input_value()
    assert "OpenDash CMS" in report and all(x not in report for x in ["127.0.0.1", "csrf", "/Users/", "@"])
    # Old servers cannot prove package membership.
    def legacy(route):
        payload = route.fetch().json()
        payload.pop("inventory_status", None)
        payload["packages"] = [{"name": "Uninstalled Canary", "update_available": True}]
        route.fulfill(json=payload)
    page.route("**/api/admin/updates", legacy, times=1)
    page.goto(base + "/admin/#/tools/updates")
    expect(page).to_have_url(base + "/admin/#/system/updates")
    expect(page.get_by_test_id("updates-core-card")).to_be_visible()
    expect(page.get_by_text("Uninstalled Canary")).to_have_count(0)
    expect(page.get_by_test_id("update-preferences")).to_have_count(0)
    # A pre-Performance server lacks both the V1.1 endpoint and its V1 fallback.
    page.route("**" + PATH + "/v11/cache", lambda r: r.fulfill(status=404, json={}), times=1)
    page.route("**" + PATH, lambda r: r.fulfill(status=404, json={}), times=1)
    page.goto(base + "/admin/#/settings/performance")
    expect(page.get_by_test_id("performance")).to_contain_text("Upgrade the server")
    expect(page.get_by_role("switch")).to_have_count(0)
    for lang in ("en", "vi"):
        set_cms_locale(ctx, base, csrf, lang)
        for width in (1280, 390):
            page.set_viewport_size({"width": width, "height": 844})
            for path, selector in [("settings/performance", "full-page-cache"), ("system/overview", "system-app-version"),
                                   ("system/updates", "update-preferences")]:
                page.goto(base + "/admin/?locale=" + lang + "#/" + path, wait_until="networkidle")
                expect(page.get_by_test_id(selector)).to_be_visible()
                if path == "system/overview":
                    overview = page.get_by_test_id("system-overview")
                    expect(overview).to_contain_text("HTTP 200")
                    expect(overview).not_to_contain_text("Loading…" if lang == "en" else "Đang tải…")
                if lang == "vi" and path == "settings/performance":
                    expect(page.get_by_role("heading", name="Hiệu năng", exact=True)).to_be_visible()
                check_layout(page, lang + "-" + selector, width)
                print("PASS", lang, width, path, flush=True)
        page.go_back()
        expect(page.get_by_test_id("system-overview")).to_be_visible()
        page.go_forward()
        expect(page.get_by_test_id("updates-center-page")).to_be_visible()
        drawer = page.locator('button[aria-controls="admin-navigation"]')
        drawer.click()
        expect(drawer).to_have_attribute("aria-expanded", "true")
        page.locator('#admin-navigation a:not([data-menu-id])[href="#/system/overview"]').click()
        expect(drawer).to_have_attribute("aria-expanded", "false")
        expect(page.get_by_test_id("system-overview")).to_be_visible()
    assert not errors, errors


def check_failed_commit(ctx, base, csrf, database):
    # Fail only at COMMIT, after the runtime entered its pending state.
    original = ctx.request.get(base + PATH)
    with sqlite3.connect(database) as conn:
        conn.executescript("""
            CREATE TABLE fault_parent(id INTEGER PRIMARY KEY);
            CREATE TABLE fault_child(id INTEGER REFERENCES fault_parent(id) DEFERRABLE INITIALLY DEFERRED);
            CREATE TRIGGER commit_fault AFTER UPDATE ON site_global_option_values
            WHEN NEW.option_key = '_full_page_cache_v1'
            BEGIN INSERT INTO fault_child VALUES (1); END;
        """)
        try:
            result = ctx.request.put(base + PATH, data={"enabled": False}, headers={
                "Origin": base, "X-CSRF-Token": csrf, "If-Match": original.headers["etag"]})
            assert result.status >= 500 and result.headers["cache-control"] == "no-store", result.status
            after = ctx.request.get(base + PATH)
            assert after.ok and after.headers["etag"] == original.headers["etag"]
            assert after.json()["can_edit"] and after.json()["settings"] == original.json()["settings"]
            assert not conn.execute("SELECT count(*) FROM fault_child").fetchone()[0]
        finally:
            conn.executescript("DROP TRIGGER commit_fault; DROP TABLE fault_child; DROP TABLE fault_parent;")
    conn.close()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path(__file__).resolve().parents[3] / "target/debug/opendash")
    binary = parser.parse_args().binary.resolve(strict=True)
    password = secrets.token_hex(16) + "xZ2!"
    with tempfile.TemporaryDirectory(prefix="od-system-") as tmp, sync_playwright() as pw:
        site = Path(tmp).resolve()
        port = free_port()
        with server(binary, site, port, False, updates_disabled=True) as (api, _):
            setup(api, password)
            browser = pw.chromium.launch(channel="chrome", headless=True)
            ctx = browser.new_context()
            csrf = admin_login(ctx, api.base, "admin", password, cms_locale="en")
            api_json(ctx, "POST", api.base, "/api/admin/users",
                     {"username": "editor", "role": "editor", "password": password}, csrf, expected=201)
            exercise(ctx, api.base, csrf)
            check_failed_commit(ctx, api.base, csrf, site / "database/opendash.sqlite")
            editor = browser.new_context()
            admin_login(editor, api.base, "editor", password)
            for endpoint in [PATH, "/api/admin/updates", "/api/admin/updates/summary", "/api/admin/system/diagnostics"]:
                assert editor.request.get(api.base + endpoint).status == 403, endpoint
            page = editor.new_page()
            forbidden = []
            page.on("request", lambda r: forbidden.append(r.url) if any(x in r.url for x in
                    ["/api/admin/updates", PATH, "/api/admin/system/diagnostics"]) else None)
            for path in ["system/updates", "tools/health", "settings/performance"]:
                page.goto(api.base + "/admin/#/" + path, wait_until="networkidle")
                expect(page.get_by_test_id("updates-badge")).to_have_count(0)
            assert not forbidden, forbidden
            browser.close()
        with server(binary, site, port, False, updates_disabled=True) as (api, _):
            api.login("admin", password)
            assert api.json("GET", PATH)["settings"] == {"enabled": True, "ttl_seconds": 25, "max_mib": 8}
    print("PASS system performance and restart")


if __name__ == "__main__":
    main()
