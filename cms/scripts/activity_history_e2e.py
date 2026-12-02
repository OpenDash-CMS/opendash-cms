#!/usr/bin/env python3
"""Playwright Chrome E2E for Admin Activity History (Dashboard + #/tools/activity)."""

from __future__ import annotations

import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request

from playwright.sync_api import sync_playwright

REPO_ROOT = Path(__file__).resolve().parents[2]
CMS_DIR = REPO_ROOT / "cms"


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


def main() -> int:
    port = pick_port()
    base_url = f"http://127.0.0.1:{port}"
    with tempfile.TemporaryDirectory(prefix="od-activity-e2e-") as tmp:
        site_root = Path(tmp)
        env = os.environ.copy()
        env["OPENDASH_SITE_ROOT"] = str(site_root)
        env["OPENDASH_LISTEN"] = f"127.0.0.1:{port}"
        env["OPENDASH_TRUSTED_ORIGINS"] = base_url

        bin_path = CMS_DIR / "target" / "debug" / "opendash"
        if not bin_path.exists():
            subprocess.run(
                ["cargo", "build", "--manifest-path", str(CMS_DIR / "Cargo.toml"), "--bin", "opendash"],
                check=True,
            )

        proc = subprocess.Popen(
            [str(bin_path)],
            cwd=str(REPO_ROOT),
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
        try:
            wait_for_health(base_url)
            with sync_playwright() as p:
                browser = p.chromium.launch(headless=True)
                page = browser.new_page()
                errors: list[str] = []
                page.on("pageerror", lambda err: errors.append(str(err)))
                page.on(
                    "console",
                    lambda msg: errors.append(msg.text) if msg.type == "error" else None,
                )

                page.goto(f"{base_url}/admin/", wait_until="networkidle")
                # Initial admin setup if needed
                if page.locator("input[name='username']").count() > 0:
                    page.fill("input[name='username']", "admin")
                    page.fill("input[name='password']", "admin-password-123")
                    page.click("button[type='submit']")
                    page.wait_for_timeout(800)

                page.goto(f"{base_url}/admin/#/dashboard", wait_until="networkidle")
                page.wait_for_selector("#dashboard-activity-heading", timeout=10000)
                assert page.locator("text=Recent entries").count() == 0, "Recent entries should be replaced"
                assert page.locator("#dashboard-activity-heading").is_visible()

                # Navigate to #/tools/activity
                page.goto(f"{base_url}/admin/#/tools/activity", wait_until="networkidle")
                page.wait_for_selector("#activity-history-heading", timeout=10000)
                assert page.locator("#activity-history-heading").is_visible()
                assert not errors, f"Console/page errors: {errors}"
                browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)
    print("PASS activity_history_e2e")
    return 0


if __name__ == "__main__":
    sys.exit(main())
