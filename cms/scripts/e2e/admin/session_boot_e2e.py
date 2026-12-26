"""Check session boot before first paint of any guest UI on a disposable site."""
import argparse
from pathlib import Path
import secrets
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from _env import setup_paths
setup_paths()
from playwright.sync_api import expect, sync_playwright
from e2e_helpers import free_port
from full_page_cache_benchmark import server

OBSERVE = """
window.bootTrace = {};
new MutationObserver(records => {
  for (const record of records) for (const node of record.addedNodes) {
    if (node.nodeType !== 1) continue;
    for (const [key, selector] of Object.entries({
      guest: '#auth-main, #guest-panel',
      start: '[data-testid=session-boot]',
      loading: '[data-testid=session-boot] [role=status]',
    })) if (node.matches(selector) || node.querySelector(selector)) {
      window.bootTrace[key] ??= performance.now();
    }
  }
}).observe(document, { childList: true, subtree: true });
"""


def exercise(browser, base, password, width, height):
    ctx = browser.new_context(viewport={"width": width, "height": height}, is_mobile=width < 600,
                              has_touch=width < 600)
    page = ctx.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.add_init_script(OBSERVE)
    url = base + "/admin/#/settings/performance"
    boot = page.get_by_test_id("session-boot")
    guest = page.locator("#auth-main")
    toggle = page.get_by_role("switch")
    me = "**/auth/me"

    def check_admin():
        expect(toggle).to_be_visible()
        expect(page).to_have_url(url)
        assert "guest" not in page.evaluate("bootTrace")

    page.goto(url)
    expect(guest).to_be_visible()
    page.locator("#auth-username").fill("admin")
    page.locator("#auth-password").fill(password)
    page.locator("#auth-login").click()
    expect(toggle).to_be_visible()
    page.reload()
    check_admin()

    # Hold both requests independently. The shell must appear before plugins complete.
    checks, plugins = [], []
    page.route(me, lambda route: checks.append(route), times=1)
    page.route("**/api/admin/plugins", lambda route: plugins.append(route), times=1)
    page.reload(wait_until="domcontentloaded")
    expect(boot.get_by_role("status")).to_be_visible()
    expect(guest).to_have_count(0)
    trace = page.evaluate("bootTrace")
    assert trace["loading"] - trace["start"] >= 185, trace
    checks[0].continue_()
    check_admin()
    for _ in range(100):
        if plugins:
            break
        page.wait_for_timeout(20)
    assert plugins
    plugins[0].continue_()

    for failure in [lambda r: r.abort(), lambda r: r.fulfill(status=503, json={}),
                    lambda r: r.fulfill(json={})]:
        page.route(me, failure, times=1)
        page.reload()
        expect(boot.get_by_role("alert")).to_be_visible()
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        expect(guest).to_have_count(0)
        boot.get_by_role("button").click()
        check_admin()

    def require_setup(route):
        body = route.fetch().json()
        route.fulfill(json={**body, "totp_setup_required": True})

    page.route(me, require_setup, times=1)
    page.reload()
    expect(page).to_have_url(base + "/admin/#/users/profile?tab=security")
    assert "guest" not in page.evaluate("bootTrace")

    # Revoke on the server and replay the stale cookie.
    cookies = ctx.cookies()
    csrf = ctx.request.get(base + "/auth/me").json()["csrf_token"]
    assert ctx.request.post(base + "/auth/logout", headers={"Origin": base, "X-CSRF-Token": csrf}).ok
    ctx.add_cookies(cookies)
    assert ctx.request.get(base + "/auth/me").status == 401
    page.reload()
    expect(page.locator("#auth-login")).to_be_visible()
    assert not errors, errors
    ctx.close()
    print(f"PASS Chrome {width}x{height} guest, login, reload, delayed auth/plugins, retry, 2FA guard, revoked cookie")


def check_update_session(browser, base, password, width, height):
    ctx = browser.new_context(viewport={"width": width, "height": height}, is_mobile=width < 600,
                              has_touch=width < 600)
    page = ctx.new_page()
    # Hold the background request until its actual fetch signal is cancelled.
    page.add_init_script("""
        const original = window.fetch;
        window.notices = [];
        window.fetch = function(url, options) {
          if (url === '/api/admin/updates/summary') {
            const signal = options.signal;
            notices.push(signal);
            return new Promise((resolve, reject) => {
              signal.throwIfAborted();
              signal.addEventListener('abort', () => reject(signal.reason), {once: true});
            });
          }
          return original.apply(this, arguments);
        };
    """)
    page.goto(base + "/admin/#/dashboard")

    def login():
        page.locator("#auth-username").fill("admin")
        page.locator("#auth-password").fill(password)
        page.locator("#auth-login").click()
        expect(page.locator("#dashboard-main")).to_be_visible()

    def logout():
        if width < 600 and page.locator(".od-menu-toggle").get_attribute("aria-expanded") == "false":
            page.locator(".od-menu-toggle").click()
        page.locator("#auth-logout").click()

    def signals():
        return page.evaluate("notices.map(signal => signal?.aborted)")

    login()
    page.wait_for_function("() => notices.length > 0")
    assert signals() == [False], signals()
    held = []
    page.route("**/auth/logout", lambda route: held.append(route), times=1)
    with page.expect_request("**/auth/logout"):
        logout()
    page.evaluate("dispatchEvent(new Event('focus')); dispatchEvent(new Event('od:inventory'))")
    assert signals() == [True], signals()
    held[0].fulfill(status=503, json={})
    page.wait_for_function("() => notices.length >= 2")
    assert signals() == [True, False], signals()
    page.evaluate("dispatchEvent(new Event('od:inventory'))")
    assert signals() == [True, True, False], signals()
    logout()
    expect(page.locator("#auth-login")).to_be_visible()
    page.evaluate("dispatchEvent(new Event('focus'))")
    assert signals() == [True, True, True], signals()
    login()
    page.wait_for_function("() => notices.length >= 4")
    assert signals() == [True, True, True, False], signals()
    ctx.close()
    print(f"PASS Chrome {width}x{height} shared Summary, logout cancellation, retry, inventory, re-login")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path(__file__).resolve().parents[3] / "target/debug/opendash")
    binary = parser.parse_args().binary.resolve(strict=True)
    password = secrets.token_hex(16) + "xZ2!"
    with tempfile.TemporaryDirectory(prefix="od-session-") as tmp, sync_playwright() as pw:
        with server(binary, Path(tmp).resolve(), free_port(), False, updates_disabled=True) as (api, _):
            browser = pw.chromium.launch(channel="chrome")
            page = browser.new_page()
            page.goto(api.base + "/admin/")
            expect(page.locator("#auth-setup")).to_be_visible()
            page.close()
            api.json("POST", "/auth/setup", {"username": "admin", "password": password})
            for size in [(1440, 900), (390, 844)]:
                exercise(browser, api.base, password, *size)
                check_update_session(browser, api.base, password, *size)
            browser.close()


if __name__ == "__main__":
    main()
