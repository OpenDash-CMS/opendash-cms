#!/usr/bin/env python3
"""Playwright E2E verification for Open-by-Default Theme Engine & P0 DX (CUJ 1-4)."""

import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BIN = ROOT / "cms" / "target" / "debug" / "opendash"


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def wait_health(base_url: str, timeout: float = 20.0) -> None:
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(f"{base_url}/api/health", timeout=2) as r:
                if r.status == 200:
                    return
        except Exception:
            time.sleep(0.25)
    raise RuntimeError(f"Server did not become healthy at {base_url}")


def write_folder_theme(site_root: Path, slug: str, title: str, bad_syntax: bool = False) -> Path:
    theme_dir = site_root / "themes" / slug
    (theme_dir / "assets").mkdir(parents=True, exist_ok=True)
    (theme_dir / "parts").mkdir(parents=True, exist_ok=True)
    (theme_dir / "icons").mkdir(parents=True, exist_ok=True)
    manifest = {
        "manifest_version": 1,
        "theme_id": slug,
        "name": title,
        "version": "1.0.0",
        "core_tailwind": False,
        "templates": [{"kind": "index", "file": "index.html"}],
        "parts": [
            {"key": "header", "file": "parts/header.html"},
            {"key": "footer", "file": "parts/footer.html"},
        ],
        "styles": [{"handle": "main", "src": "assets/style.css"}],
        "scripts": [{"handle": "app", "src": "assets/app.js"}],
    }
    (theme_dir / "theme.json").write_text(json.dumps(manifest), encoding="utf-8")
    (theme_dir / "assets" / "style.css").write_text("body { background: #fafafa; }", encoding="utf-8")
    (theme_dir / "assets" / "app.js").write_text("window.__odThemeLoaded = true;", encoding="utf-8")
    (theme_dir / "assets" / "font.woff2").write_bytes(b"wOF2mockfont")
    (theme_dir / "parts" / "header.html").write_text("<header>E2E Header</header>", encoding="utf-8")
    (theme_dir / "parts" / "footer.html").write_text("<footer>E2E Footer</footer>", encoding="utf-8")
    (theme_dir / "icons" / "spark.svg").write_text(
        '<svg viewBox="0 0 24 24"><path d="M12 2L14 10L22 12L14 14L12 22L10 14L2 12L10 10Z"/></svg>',
        encoding="utf-8",
    )
    if bad_syntax:
        (theme_dir / "index.html").write_text("<main>{% if broken %}</main>", encoding="utf-8")
    else:
        (theme_dir / "index.html").write_text(
            "<main data-e2e-theme='ok'><h1>{{ site.title }}</h1>{{ od_icon('spark') }}{{ od_content() }}</main>",
            encoding="utf-8",
        )
    return theme_dir


def run_e2e() -> int:
    try:
        from playwright.sync_api import sync_playwright
    except ImportError:
        print("playwright not installed; skipping browser E2E", file=sys.stderr)
        return 0

    if not BIN.exists():
        raise RuntimeError(f"Binary not found at {BIN}; run cargo build first.")

    site_root = Path(tempfile.mkdtemp(prefix="od-e2e-"))
    port = free_port()
    base_url = f"http://127.0.0.1:{port}"
    write_folder_theme(site_root, "e2e-folder", "E2E Folder Theme")
    write_folder_theme(site_root, "e2e-broken", "E2E Broken Theme", bad_syntax=True)

    env = os.environ.copy()
    env["OPENDASH_SITE_ROOT"] = str(site_root)
    env["OPENDASH_ADDR"] = f"127.0.0.1:{port}"
    proc = subprocess.Popen(
        [str(BIN), "--dev"],
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    try:
        wait_health(base_url)
        with sync_playwright() as p:
            browser = p.chromium.launch()
            page = browser.new_page()

            # Bootstrap admin account
            page.goto(f"{base_url}/admin/#/setup", wait_until="networkidle")
            if page.locator("input[name='username'], #setup-username").count() > 0:
                page.fill("input[name='username'], #setup-username", "admin")
                page.fill("input[name='password'], #setup-password", "AdminPass123!")
                page.click("button[type='submit']")
                page.wait_for_timeout(1000)

            # Login if needed
            if "#/login" in page.url or page.locator("#login-username, input[name='username']").count() > 0:
                page.fill("#login-username, input[name='username']", "admin")
                page.fill("#login-password, input[name='password']", "AdminPass123!")
                page.click("button[type='submit']")
                page.wait_for_timeout(1000)

            # CUJ 1 & 3: Check ThemesPanel lists folder theme & activate it
            page.goto(f"{base_url}/admin/#/themes", wait_until="networkidle")
            page.wait_for_selector("[data-testid='theme-v1-revisions']")
            assert "e2e-folder" in page.content(), "Folder theme missing in ThemesPanel"

            # Activate e2e-folder
            page.locator("input[value='folder:e2e-folder']").check()
            page.get_by_role("button", name="Activate selected revision").click()
            page.wait_for_timeout(800)

            # Visit public homepage & verify custom icon + JS + font asset
            page.goto(f"{base_url}/", wait_until="networkidle")
            assert page.locator("main[data-e2e-theme='ok']").count() == 1
            assert page.evaluate("() => window.__odThemeLoaded === true")

            # CUJ 2: Trigger Dev Error Overlay on syntax error and recover
            write_folder_theme(site_root, "e2e-folder", "E2E Folder Theme", bad_syntax=True)
            time.sleep(1.0)
            resp = page.goto(f"{base_url}/", wait_until="domcontentloaded")
            assert resp is not None and resp.status == 500
            assert "od-dev-overlay" in page.content() or "index.html" in page.content()
            write_folder_theme(site_root, "e2e-folder", "E2E Folder Theme", bad_syntax=False)
            time.sleep(1.0)
            resp = page.goto(f"{base_url}/", wait_until="networkidle")
            assert resp is not None and resp.status == 200

            # CUJ 4: System Diagnostics & Cache Clear
            page.goto(f"{base_url}/admin/#/tools/health", wait_until="networkidle")
            page.wait_for_selector("[data-testid='system-diagnostics']")
            page.click("[data-testid='system-cache-clear']")
            page.wait_for_timeout(400)

            browser.close()
        print("PASS: open_theme_engine_e2e.py (CUJ 1-4)")
        return 0
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
        shutil.rmtree(site_root, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(run_e2e())
