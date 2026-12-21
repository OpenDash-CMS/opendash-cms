#!/usr/bin/env python3
"""Playwright Chromium E2E for Official OpenDash Update Center (`#/dashboard` + `#/tools/updates`)."""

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
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import admin_login, api_json, free_port, stop_server, wait_for_health

REPO_ROOT = Path(__file__).resolve().parents[4]
CMS_DIR = REPO_ROOT / "cms"


def build_and_find_opendash_bin() -> Path:
    cmd = [
        "cargo",
        "build",
        "--locked",
        "--manifest-path",
        str(CMS_DIR / "Cargo.toml"),
        "--bin",
        "opendash",
        "--message-format=json",
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    exe_path: Path | None = None
    for line in res.stdout.splitlines():
        if not line.strip().startswith("{"):
            continue
        ev = json.loads(line)
        if ev.get("reason") == "compiler-artifact" and ev.get("target", {}).get("name") == "opendash":
            if ev.get("executable"):
                exe_path = Path(ev["executable"])
    if not exe_path or not exe_path.is_file():
        raise RuntimeError("Could not locate compiled opendash executable from cargo build output.")
    return exe_path


def make_plugin_zip_bytes(plugin_id: str, version: str, js_marker: str) -> bytes:
    manifest = json.dumps(
        {
            "id": plugin_id,
            "version": version,
            "api_version": 1,
            "manifest_schema": 4,
            "min_host_version": "0.1.1",
            "name": "E2E Hello Official",
            "entrypoint": "plugin.js",
            "permissions": {},
            "routes": [
                {
                    "id": "ping",
                    "method": "GET",
                    "path": "/e2e-hello/ping",
                    "access": "public",
                    "mount": "root",
                }
            ],
        },
        indent=2,
    ).encode("utf-8")
    plugin_js = f'od.addRoute("ping", () => ({{ json: {{ ver: "{js_marker}" }} }}));\n'.encode(
        "utf-8"
    )
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("manifest.json", manifest)
        zf.writestr("plugin.js", plugin_js)
    return buf.getvalue()


def write_plugin_source_dir(dest: Path, plugin_id: str, version: str, js_marker: str) -> None:
    dest.mkdir(parents=True, exist_ok=True)
    (dest / "manifest.json").write_text(
        json.dumps(
            {
                "id": plugin_id,
                "version": version,
                "api_version": 1,
                "manifest_schema": 4,
                "min_host_version": "0.1.1",
                "name": "E2E Hello Official",
                "entrypoint": "plugin.js",
                "permissions": {},
                "routes": [
                    {
                        "id": "ping",
                        "method": "GET",
                        "path": "/e2e-hello/ping",
                        "access": "public",
                        "mount": "root",
                    }
                ],
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    (dest / "plugin.js").write_text(
        f'od.addRoute("ping", () => ({{ json: {{ ver: "{js_marker}" }} }}));\n',
        encoding="utf-8",
    )


def assert_zero_overflow(page, label: str) -> None:
    metrics = page.evaluate(
        "() => ({ scrollWidth: document.documentElement.scrollWidth, innerWidth: window.innerWidth })"
    )
    assert metrics["scrollWidth"] <= metrics["innerWidth"], (
        f"Horizontal overflow at {label}: {metrics}"
    )


def run_e2e() -> int:
    exe_path = Path(os.environ["OPENDASH_E2E_BINARY"]).resolve() if os.getenv("OPENDASH_E2E_BINARY") else build_and_find_opendash_bin()
    with tempfile.TemporaryDirectory(prefix="od-updates-e2e-") as tmp:
        root = Path(tmp).resolve()
        site_root = root / "site"
        src_root = root / "src"
        keys_dir = root / "keys"
        site_root.mkdir(parents=True, exist_ok=True)
        (site_root / "database").mkdir(parents=True, exist_ok=True)

        keygen_res = subprocess.run(
            [str(exe_path), "updates", "keygen", "--out-dir", str(keys_dir), "--force", "--json"],
            capture_output=True,
            text=True,
            check=True,
        )
        key_info = json.loads(keygen_res.stdout)
        pk8_path = Path(key_info["private_key_path"])
        pub_hex = key_info["public_key_hex"]

        plugin_id = "e2e-hello-plugin"
        v100_zip = make_plugin_zip_bytes(plugin_id, "1.0.0", "1.0.0")
        plug_v101_dir = src_root / plugin_id
        write_plugin_source_dir(plug_v101_dir, plugin_id, "1.0.1", "1.0.1")

        port = free_port()
        base = f"http://127.0.0.1:{port}"

        feed_cfg_path = root / "feed-config.json"
        feed_cfg_path.write_text(
            json.dumps(
                {
                    "sequence": 1,
                    "core": {
                        "latest_version": "9.9.9",
                        "security_advisory": True,
                        "release_url": "https://github.com/OpenDash-CMS/opendash-cms/releases/tag/v9.9.9",
                        "changelog_highlights": ["Official Update Center E2E verification"],
                    },
                    "themes": [],
                    "plugins": [
                        {
                            "source": str(plug_v101_dir),
                            "min_cms_version": "0.1.0",
                            "changelog_summary": "E2E patch release 1.0.1",
                        }
                    ],
                }
            ),
            encoding="utf-8",
        )

        subprocess.run(
            [
                sys.executable,
                str(CMS_DIR / "scripts" / "build-updates-feed.py"),
                "--config",
                str(feed_cfg_path),
                "--output-dir",
                str(site_root),
                "--json",
            ],
            check=True,
        )
        v1_index = site_root / "updates" / "v1" / "index.json"
        subprocess.run(
            [
                str(exe_path),
                "updates",
                "sign-index",
                "--index",
                str(v1_index),
                "--key-file",
                str(pk8_path),
                "--key-id",
                "opendash-2026-primary",
                "--json",
            ],
            check=True,
        )

        env = os.environ.copy()
        env["OPENDASH_SITE_ROOT"] = str(site_root)
        env["OPENDASH_DB_PATH"] = str(site_root / "database" / "opendash.sqlite")
        env["OPENDASH_HOST"] = "127.0.0.1"
        env["OPENDASH_PORT"] = str(port)
        env["OPENDASH_UPDATES_ALLOW_LOOPBACK"] = "1"
        env["OPENDASH_UPDATES_URL"] = f"{base}/updates/v1/"
        env["OPENDASH_UPDATES_TEST_PUBKEY_HEX"] = pub_hex
        env.pop("OPENDASH_PUBLIC_ORIGIN", None)

        proc = subprocess.Popen(
            [str(exe_path)],
            cwd=str(REPO_ROOT),
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            wait_for_health(base, proc)
            with sync_playwright() as playwright:
                try:
                    browser = playwright.chromium.launch(channel="chrome", headless=True)
                except Exception:
                    browser = playwright.chromium.launch(headless=True)
                ctx = browser.new_context(
                    viewport={"width": 1440, "height": 900},
                    permissions=["clipboard-read", "clipboard-write"],
                )
                admin_pw = "Updates-E2E-Password-123!"
                api_json(
                    ctx,
                    "POST",
                    base,
                    "/auth/setup",
                    {"username": "admin", "password": admin_pw},
                    expected=201,
                )
                csrf = admin_login(ctx, base, "admin", admin_pw, cms_locale="en")

                inst = ctx.request.post(
                    f"{base}/api/admin/plugins",
                    headers={
                        "Content-Type": "application/zip",
                        "Origin": base,
                        "X-CSRF-Token": csrf,
                    },
                    data=v100_zip,
                )
                assert inst.status in (200, 201), (inst.status, inst.text())
                api_json(
                    ctx,
                    "POST",
                    base,
                    f"/api/admin/plugins/{plugin_id}/enable",
                    {},
                    csrf,
                )

                page = ctx.new_page()
                page.set_default_timeout(15000)
                page.route("**/favicon.ico", lambda route: route.fulfill(status=204, body=b""))
                page_errors: list[str] = []
                console_errors: list[str] = []
                http_errors: list[str] = []
                page.on("pageerror", lambda err: page_errors.append(str(err)))
                page.on(
                    "console",
                    lambda msg: console_errors.append(f"{msg.text} location={msg.location}")
                    if msg.type == "error"
                    and not (msg.location or {}).get("url", "").endswith("/favicon.ico")
                    else None,
                )
                ctx.on(
                    "response",
                    lambda resp: http_errors.append(f"{resp.status} {resp.url}")
                    if resp.status >= 400
                    else None,
                )

                print("[e2e] 1. Open #/tools/updates & copy core command", flush=True)
                page.goto(f"{base}/admin/#/tools/updates", wait_until="domcontentloaded")
                expect(page.get_by_test_id("updates-core-card")).to_be_visible(timeout=15000)
                expect(page).to_have_url(base + "/admin/#/system/updates")
                page.get_by_test_id("updates-channel-select").select_option("linux_systemd")
                expect(page.get_by_test_id("updates-upgrade-command")).to_contain_text("v9.9.9")
                page.get_by_test_id("updates-copy-cmd-btn").click()
                expect(page.get_by_test_id("updates-copy-cmd-btn")).to_contain_text("Copied", timeout=5000)

                # Verify Dashboard banner deep-links back to #/tools/updates cleanly.
                print("[e2e] 2. Verify dashboard banner deep-link", flush=True)
                page.goto(f"{base}/admin/#/dashboard", wait_until="domcontentloaded")
                banner = page.get_by_test_id("dashboard-updates-banner")
                expect(banner).to_be_visible(timeout=15000)
                expect(banner).to_contain_text("9.9.9")
                banner.locator('a[href="#/system/updates"]').click()
                expect(page.get_by_test_id("updates-center-page")).to_be_visible(timeout=15000)

                assert_zero_overflow(page, "1440x900")

                # Auto-Update opt-in toggle
                print("[e2e] 3. Toggle auto-update policy", flush=True)
                page.get_by_test_id("update-preferences").locator("summary").click()
                auto_cb = page.get_by_test_id(f"update-auto-checkbox-plugin-{plugin_id}")
                expect(auto_cb).to_be_visible(timeout=15000)
                auto_cb.check()
                expect(page.get_by_test_id("updates-notice-alert")).to_contain_text("Update policy saved", timeout=15000)
                expect(auto_cb).to_be_checked()

                # Apply official plugin update 1.0.0 -> 1.0.1
                print("[e2e] 4. Apply plugin update 1.0.0 -> 1.0.1", flush=True)
                page.get_by_test_id(f"update-apply-btn-plugin-{plugin_id}").click()
                expect(page.get_by_test_id("updates-notice-alert")).to_contain_text("v1.0.1", timeout=20000)
                ping_v2 = ctx.request.get(f"{base}/e2e-hello/ping", timeout=10000).json()
                assert ping_v2["ver"] == "1.0.1", ping_v2

                # 1-Click Rollback 1.0.1 -> 1.0.0 via modal confirmation
                print("[e2e] 5. Rollback plugin 1.0.1 -> 1.0.0", flush=True)
                page.get_by_test_id("rollback-options").locator("summary").click()
                rb_btn = page.get_by_test_id(f"update-rollback-btn-plugin-{plugin_id}")
                expect(rb_btn).to_be_visible(timeout=15000)
                rb_btn.click()
                rb_dialog = page.get_by_test_id("updates-rollback-confirm-dialog")
                expect(rb_dialog).to_be_visible(timeout=15000)
                rb_dialog.get_by_test_id("updates-rollback-confirm-dialog-confirm").click()
                expect(rb_dialog).to_be_hidden(timeout=15000)
                expect(page.get_by_test_id("updates-notice-alert")).to_contain_text("v1.0.0", timeout=20000)
                ping_v1 = ctx.request.get(f"{base}/e2e-hello/ping", timeout=10000).json()
                assert ping_v1["ver"] == "1.0.0", ping_v1

                # Local Modified Confirmation Modal flow (1.0.0 -> 1.0.1 after disk edit)
                print("[e2e] 6. Local modified overwrite modal flow", flush=True)
                local_js = site_root / "plugins" / plugin_id / "plugin.js"
                assert local_js.is_file(), f"Missing rolled-back plugin file: {local_js}"
                local_js.write_text(
                    'od.addRoute("ping", () => ({ json: { ver: "1.0.0-local" } }));\n',
                    encoding="utf-8",
                )
                page.reload(wait_until="domcontentloaded")
                pkg_row = page.get_by_test_id(f"update-package-row-plugin-{plugin_id}")
                expect(pkg_row).to_contain_text("Modified on disk", timeout=15000)
                page.get_by_test_id(f"update-apply-btn-plugin-{plugin_id}").click()
                apply_dialog = page.get_by_test_id("updates-apply-confirm-dialog")
                expect(apply_dialog).to_be_visible(timeout=15000)
                apply_confirm_btn = apply_dialog.get_by_test_id("updates-apply-confirm-dialog-confirm")
                expect(apply_confirm_btn).to_be_disabled()
                apply_dialog.get_by_test_id("updates-confirm-overwrite-checkbox").check()
                expect(apply_confirm_btn).to_be_enabled()
                apply_confirm_btn.click()
                expect(apply_dialog).to_be_hidden(timeout=15000)
                expect(page.get_by_test_id("updates-notice-alert")).to_contain_text("v1.0.1", timeout=20000)
                ping_v2_again = ctx.request.get(f"{base}/e2e-hello/ping", timeout=10000).json()
                assert ping_v2_again["ver"] == "1.0.1", ping_v2_again

                # Mobile viewport responsiveness check (390x844)
                print("[e2e] 7. Mobile viewport overflow check", flush=True)
                page.set_viewport_size({"width": 390, "height": 844})
                page.wait_for_timeout(200)
                assert_zero_overflow(page, "390x844")

                assert not page_errors, f"Unexpected pageerror(s): {page_errors}"
                assert not http_errors, f"Unexpected HTTP >=400 response(s): {http_errors}"
                assert not console_errors, (
                    f"Unexpected console error(s): {console_errors}; HTTP>=400={http_errors}"
                )
                page.unroute_all(behavior="ignoreErrors")
        finally:
            stop_server(proc)

    print("PASS: Official Update Center Chrome E2E (1440x900 & 390x844)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.parse_args()
    return run_e2e()


if __name__ == "__main__":
    raise SystemExit(main())
