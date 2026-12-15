#!/usr/bin/env python3
"""Playwright Chrome E2E for Password Reset, 2FA (TOTP), Active Sessions, and Policy Gate."""

from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import base64
import hashlib
import hmac
import os
from pathlib import Path
import sqlite3
import socket
import struct
import subprocess
import sys
import tempfile
import time
from urllib.parse import urlparse
import urllib.request

from e2e_helpers import managed_playwright, stop_playwright_safely

REPO_ROOT = Path(__file__).resolve().parents[4]
CMS_DIR = REPO_ROOT / "cms"

try:
    from playwright.sync_api import sync_playwright
except ModuleNotFoundError:
    if __name__ == "__main__" and os.environ.get("_OD_VENV_REEXEC") != "1":
        for candidate in (
            REPO_ROOT.parent / ".venv-e2e" / "bin" / "python",
            REPO_ROOT.parent.parent / ".venv-e2e" / "bin" / "python",
        ):
            if candidate.is_file():
                os.environ["_OD_VENV_REEXEC"] = "1"
                os.execv(str(candidate), [str(candidate), __file__, *sys.argv[1:]])
    raise


def pick_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def wait_for_health(base_url: str, timeout: float = 30.0) -> None:
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(f"{base_url}/api/health", timeout=2) as resp:
                if resp.status == 200:
                    return
        except Exception:
            time.sleep(0.25)
    raise RuntimeError(f"Server did not become healthy at {base_url}")


def compute_totp(secret_b32: str, step_offset: int = 0) -> str:
    padded = secret_b32.strip().upper() + "=" * ((8 - len(secret_b32.strip()) % 8) % 8)
    key = base64.b32decode(padded)
    counter = (int(time.time()) // 30) + step_offset
    msg = struct.pack(">Q", counter)
    digest = hmac.new(key, msg, hashlib.sha1).digest()
    offset = digest[-1] & 0x0F
    code_int = (struct.unpack(">I", digest[offset : offset + 4])[0] & 0x7FFFFFFF) % 1_000_000
    return f"{code_int:06d}"


def seed_reset_token(db_path: Path, user_id: int, raw_token: str) -> None:
    now = int(time.time())
    tok_hash = hashlib.sha256(raw_token.encode()).hexdigest()
    with sqlite3.connect(db_path) as conn:
        conn.execute(
            "INSERT INTO password_reset_tokens (user_id, token_hash, expires_at, created_at) VALUES (?, ?, ?, ?)",
            (user_id, tok_hash, now + 600, now),
        )
        conn.commit()


def main(argv: list[str] | None = None) -> int:
    default_bin = CMS_DIR / "target" / "debug" / ("opendash.exe" if sys.platform == "win32" else "opendash")
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=default_bin)
    args = parser.parse_args(argv)

    port = pick_port()
    base_url = f"http://127.0.0.1:{port}"
    with tempfile.TemporaryDirectory(prefix="od-auth-sec-e2e-") as tmp:
        site_root = Path(tmp).resolve()
        db_path = site_root / "database" / "opendash.sqlite"
        env = os.environ.copy()
        env["OPENDASH_SITE_ROOT"] = str(site_root)
        env["OPENDASH_DB_PATH"] = str(db_path)
        env["OPENDASH_PORT"] = str(port)
        env["OPENDASH_PUBLIC_ORIGIN"] = base_url

        bin_path = args.binary.resolve()
        if not bin_path.exists():
            subprocess.run(
                ["cargo", "build", "--manifest-path", str(CMS_DIR / "Cargo.toml"), "--bin", "opendash"],
                check=True,
            )

        proc = subprocess.Popen(
            [str(bin_path)],
            cwd=str(REPO_ROOT),
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            wait_for_health(base_url)
            with managed_playwright() as p:
                browser = p.chromium.launch(headless=True)
                ctx1 = browser.new_context()
                page = ctx1.new_page()
                page_errors: list[str] = []
                console_errors: list[str] = []
                bad_responses: list[tuple[int, str, str]] = []

                def watch_page(pg) -> None:
                    pg.on("pageerror", lambda err: page_errors.append(str(err)))
                    pg.on("console", lambda msg: console_errors.append(msg.text) if msg.type == "error" else None)
                    pg.on("response", lambda r: bad_responses.append((r.status, r.request.method, urlparse(r.url).path)) if r.status >= 400 else None)

                watch_page(page)

                # 1. Setup admin with optional email -> enable Resend via API -> guest forgot & reset password
                page.goto(f"{base_url}/admin/", wait_until="networkidle")
                page.fill("#auth-username", "admin")
                page.fill("#auth-password", "AdminPass123!")
                page.fill("#auth-setup-email", "admin@example.com")
                page.click("#auth-setup")
                page.wait_for_selector("text=Administrator created", timeout=10000)

                page.click("#auth-login")
                page.wait_for_selector("[data-testid='admin-layout']", timeout=10000)
                csrf = page.evaluate("""async () => {
                    const me = await (await fetch('/auth/me')).json();
                    const smtp = await (await fetch('/api/admin/settings/smtp')).json();
                    await fetch('/api/admin/settings/smtp', {
                        method: 'PUT',
                        headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': me.csrf_token, 'If-Match': `"v${smtp.version}"` },
                        body: JSON.stringify({ enabled: true, provider: 'resend', from_address: 'noreply@example.com', recipient_address: 'ops@example.com', password_update: { mode: 'replace', value: 're_e2e_key' } }),
                    });
                    return me.csrf_token;
                }""")
                assert csrf

                page.click("#auth-logout")
                page.wait_for_selector("[data-testid='forgot-password-link']", timeout=10000)
                page.click("[data-testid='forgot-password-link']")
                page.wait_for_selector("[data-testid='forgot-password-form']", timeout=10000)
                page.fill("#forgot-password-identifier", "admin@example.com")
                page.click("#forgot-password-submit")
                page.wait_for_selector("[data-testid='forgot-password-sent']", timeout=10000)

                raw_reset = "abcdef0123456789" * 4
                seed_reset_token(db_path, 1, raw_reset)
                page.goto(f"{base_url}/admin/#/reset-password?token={raw_reset}", wait_until="networkidle")
                page.wait_for_selector("[data-testid='reset-password-form']", timeout=10000)
                assert "?token=" not in page.url and "token=" not in page.evaluate("() => window.location.hash")
                pw_inputs = page.locator("[data-testid='reset-password-form'] input[type='password']")
                pw_inputs.nth(0).fill("AdminResetPass456!")
                pw_inputs.nth(1).fill("AdminResetPass456!")
                page.click("#reset-password-submit")
                page.wait_for_selector("[data-testid='reset-password-success']", timeout=10000)
                page.click("[data-testid='reset-password-success'] button")
                page.wait_for_selector("#auth-login", timeout=10000)

                # 2. Sign in -> enable 2FA -> verify QR <img> & login 2FA challenge
                page.fill("#auth-username", "admin")
                page.fill("#auth-password", "AdminResetPass456!")
                page.click("#auth-login")
                page.wait_for_selector("[data-testid='admin-layout']", timeout=10000)

                page.goto(f"{base_url}/admin/#/users/profile?tab=security", wait_until="networkidle")
                page.wait_for_selector("[data-testid='2fa-start-setup']", timeout=10000)
                page.fill("[data-testid='profile-2fa-section'] input[type='password']", "AdminResetPass456!")
                page.click("[data-testid='2fa-start-setup']")
                page.wait_for_selector("[data-testid='2fa-qr-image']", timeout=10000)
                qr_ok = page.evaluate("""() => {
                    const img = document.querySelector('[data-testid="2fa-qr-image"]');
                    return Boolean(img && img.src.startsWith('data:image/svg+xml;utf8,') && img.complete && img.naturalWidth > 0);
                }""")
                assert qr_ok, "2FA QR image failed to load"
                secret_b32 = page.locator("[data-testid='2fa-secret-base32']").inner_text().strip()
                page.fill("[data-testid='2fa-confirm-code']", compute_totp(secret_b32))
                page.click("[data-testid='2fa-confirm-submit']")
                page.wait_for_selector("[data-testid='2fa-recovery-codes']", timeout=10000)
                rec_code = page.locator("[data-testid='2fa-recovery-codes'] span").nth(2).inner_text().strip()
                assert rec_code
                page.click("[data-testid='2fa-recovery-codes-dialog'] button:has-text('Done')")

                page.click("#auth-logout")
                page.fill("#auth-username", "admin")
                page.fill("#auth-password", "AdminResetPass456!")
                page.click("#auth-login")
                page.wait_for_selector("[data-testid='login-2fa-form']", timeout=10000)
                page.click("[data-testid='toggle-recovery-code']")
                page.fill("#login-2fa-code", rec_code)
                page.click("#login-2fa-submit")
                page.wait_for_selector("[data-testid='admin-layout']", timeout=10000)

                # 3. Second session on ctx2 -> revoke other devices from ctx1 -> ctx2 returns 401
                ctx2 = browser.new_context()
                page2 = ctx2.new_page()
                watch_page(page2)
                page2.goto(f"{base_url}/admin/", wait_until="networkidle")
                page2.fill("#auth-username", "admin")
                page2.fill("#auth-password", "AdminResetPass456!")
                page2.click("#auth-login")
                page2.wait_for_selector("[data-testid='login-2fa-form']", timeout=10000)
                page2.fill("#login-2fa-code", compute_totp(secret_b32, step_offset=1))
                page2.click("#login-2fa-submit")
                page2.wait_for_selector("[data-testid='admin-layout']", timeout=10000)

                page.goto(f"{base_url}/admin/#/users/profile?tab=sessions", wait_until="networkidle")
                page.wait_for_selector("[data-testid='revoke-other-sessions']:not([disabled])", timeout=10000)
                page.click("[data-testid='revoke-other-sessions']")
                page.click("[data-testid='confirm-dialog'] button:has-text('Confirm')")
                page.wait_for_selector("text=Signed out 1 other session", timeout=10000)
                assert ctx2.request.get(f"{base_url}/auth/me").status == 401
                ctx2.close()

                # 4. Create editor -> Admin enables require_all -> Editor locked to 2FA setup -> confirms & unlocks -> Admin resets 2FA
                page.goto(f"{base_url}/admin/#/users/new", wait_until="networkidle")
                page.fill("form input[minlength='3']", "ed_ui")
                page.fill("form input[type='email']", "ed_ui@example.com")
                ed_pw = page.locator("form input[type='password']")
                ed_pw.nth(0).fill("EditorPass123!")
                ed_pw.nth(1).fill("EditorPass123!")
                page.click("form button[type='submit']")
                page.wait_for_selector("text=Created account ed_ui", timeout=10000)

                page.goto(f"{base_url}/admin/#/settings/general?tab=security", wait_until="networkidle")
                page.wait_for_selector("[data-testid='auth-2fa-policy-select']", timeout=10000)
                page.select_option("[data-testid='auth-2fa-policy-select']", "require_all")
                page.click("[data-testid='auth-2fa-policy-save']")
                page.wait_for_selector("text=Authentication security policy updated", timeout=10000)

                ctx_ed = browser.new_context()
                page_ed = ctx_ed.new_page()
                watch_page(page_ed)
                page_ed.goto(f"{base_url}/admin/", wait_until="networkidle")
                page_ed.fill("#auth-username", "ed_ui")
                page_ed.fill("#auth-password", "EditorPass123!")
                page_ed.click("#auth-login")
                page_ed.wait_for_selector("[data-testid='mandatory-2fa-banner']", timeout=10000)
                assert "#/users/profile?tab=security" in page_ed.url

                page_ed.fill("[data-testid='profile-2fa-section'] input[type='password']", "EditorPass123!")
                page_ed.click("[data-testid='2fa-start-setup']")
                page_ed.wait_for_selector("[data-testid='2fa-secret-base32']", timeout=10000)
                ed_secret = page_ed.locator("[data-testid='2fa-secret-base32']").inner_text().strip()
                page_ed.fill("[data-testid='2fa-confirm-code']", compute_totp(ed_secret))
                page_ed.click("[data-testid='2fa-confirm-submit']")
                page_ed.wait_for_selector("[data-testid='2fa-recovery-codes']", timeout=10000)
                page_ed.click("[data-testid='2fa-recovery-codes-dialog'] button:has-text('Done')")
                page_ed.wait_for_function("() => !document.querySelector('[data-testid=\"mandatory-2fa-banner\"]')", timeout=10000)
                ctx_ed.close()

                page.goto(f"{base_url}/admin/#/users", wait_until="networkidle")
                page.locator("section[aria-label='Users'] button:has-text('Refresh')").first.click()
                page.wait_for_selector(".od-users-table tbody tr:has-text('ed_ui') [data-testid^='user-actions-menu-']", timeout=10000)
                page.click(".od-users-table tbody tr:has-text('ed_ui') [data-testid^='user-actions-menu-']")
                page.wait_for_selector(".od-users-table [data-testid='user-reset-2fa-button']", timeout=10000)
                page.click(".od-users-table [data-testid='user-reset-2fa-button']")
                page.wait_for_selector("[data-testid='user-reset-2fa-dialog']", timeout=10000)
                page.fill("[data-testid='reset-2fa-admin-password']", "AdminResetPass456!")
                page.click("[data-testid='reset-2fa-confirm']")
                page.wait_for_selector("text=Disabled 2FA and revoked sessions for ed_ui", timeout=10000)

                assert not page_errors, f"Uncaught page errors detected: {page_errors}"
                unexpected_http = [
                    item
                    for item in bad_responses
                    if not (item[0] == 401 and item[1] == "GET" and item[2] in ("/auth/me",))
                ]
                assert not unexpected_http, f"Unexpected HTTP error responses: {unexpected_http}"
                unexpected_console = [
                    msg
                    for msg in console_errors
                    if msg != "Failed to load resource: the server responded with a status of 401 (Unauthorized)"
                ]
                assert not unexpected_console, f"Unexpected console errors: {unexpected_console}"
                stop_playwright_safely(p, browser)
        finally:
            proc.terminate()
            proc.wait(timeout=10)
    print("PASS auth_security_reset_2fa_sessions_e2e")
    return 0


if __name__ == "__main__":
    sys.exit(main())
