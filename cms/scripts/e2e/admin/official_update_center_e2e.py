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
            "name": plugin_id,
            "entrypoint": "plugin.js",
            "permissions": {},
            "routes": [
                {
                    "id": "ping",
                    "method": "GET",
                    "path": "/e2e-hello/ping" if plugin_id == "e2e-hello-plugin" else f"/{plugin_id}/ping",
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
                "name": plugin_id,
                "entrypoint": "plugin.js",
                "permissions": {},
                "routes": [
                    {
                        "id": "ping",
                        "method": "GET",
                        "path": "/e2e-hello/ping" if plugin_id == "e2e-hello-plugin" else f"/{plugin_id}/ping",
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


def install_package(ctx, base, csrf, package, version):
    result = ctx.request.post(base + "/api/admin/plugins", data=make_plugin_zip_bytes(package, version, version),
                              headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/zip"})
    assert result.status in (200, 201), result.text()


def exercise_second_site(browser, root, env, binary, password):
    # Consume the first site's signed feed with a disjoint installation set.
    port = free_port()
    site = root / "second"
    (site / "database").mkdir(parents=True)
    base = f"http://127.0.0.1:{port}"
    proc = subprocess.Popen([str(binary), "--site", str(site)], cwd=site,
                            env=dict(env, OPENDASH_PORT=str(port), OPENDASH_SITE_ROOT=str(site),
                                     OPENDASH_DB_PATH=str(site / "database/opendash.sqlite")),
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        wait_for_health(base, proc)
        ctx = browser.new_context()
        api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": password}, expected=201)
        csrf = admin_login(ctx, base, "admin", password, cms_locale="en")
        install_package(ctx, base, csrf, "absent-one", "1.0.0")
        status = api_json(ctx, "GET", base, "/api/admin/updates?refresh=true")
        assert [p["package_id"] for p in status["packages"] if p["update_available"]] == ["absent-one"]
        assert "absent-two" not in json.dumps(status) and "absent-theme" not in json.dumps(status)
        ctx.close()
    finally:
        stop_server(proc)


def check_reinstall(ctx, base, csrf):
    path = "/api/admin/updates"
    key = "plugin:inactive-one"
    status = api_json(ctx, "GET", base, path)
    policy = dict(status["policy"], policy_guard=status["policy_guard"])
    policy["auto_update_packages"] = [key]
    api_json(ctx, "PUT", base, path + "/policy", policy, csrf)
    item = next(p for p in status["packages"] if p["package_id"] == "inactive-one")
    payload = dict(kind="plugin", package_id="inactive-one", expected_generation=item["install_generation"],
                   expected_version=item["latest_version"], expected_content_digest=item["content_digest"])
    api_json(ctx, "POST", base, path + "/apply", payload, csrf)
    latest = api_json(ctx, "GET", base, path)
    before = next(p for p in latest["packages"] if p["package_id"] == "inactive-one")
    assert not before["is_active"] and before["rollback_available"]
    plugin = next(p for p in api_json(ctx, "GET", base, "/api/admin/plugins") if p["id"] == "inactive-one")
    delete = ctx.request.delete(base + "/api/admin/plugins/inactive-one",
                                headers={"Origin": base, "X-CSRF-Token": csrf,
                                         "If-Match": '"%s"' % plugin["cas_version"]})
    assert delete.ok, delete.text()
    assert "inactive-one" not in json.dumps(api_json(ctx, "GET", base, path))
    api_json(ctx, "POST", base, path + "/apply", payload, csrf, expected=412)
    install_package(ctx, base, csrf, "inactive-one", "1.0.1")
    api_json(ctx, "PUT", base, path + "/policy", dict(latest["policy"], policy_guard=latest["policy_guard"]),
             csrf, expected=412)
    after = next(p for p in api_json(ctx, "GET", base, path)["packages"] if p["package_id"] == "inactive-one")
    assert not after["rollback_available"] and not after["auto_update_enabled"]
    payload["expected_generation"] = after["install_generation"]
    api_json(ctx, "POST", base, path + "/apply", payload, csrf, expected=422)


def check_health_states(page, ctx, base, csrf):
    """Inject only the status DTO. Manual retry returns to the actual local server."""
    from e2e_helpers import set_cms_locale
    status = api_json(ctx, "GET", base, "/api/admin/updates")
    assert status["state"]["feed_protocol"] == "v2"
    pattern = "**/api/admin/updates"
    for locale in ("en", "vi"):
        if locale == "vi":
            set_cms_locale(ctx, base, csrf, locale)
        for width, height in ((1440, 900), (390, 844)):
            page.set_viewport_size(dict(width=width, height=height))
            for flag, test_id in [("updates_disabled", "updates-disabled-banner"),
                                  ("safe_mode", "updates-safe-mode-banner"), ("failure", "feed-health")]:
                failed = dict(status, feed_status="unavailable")
                if flag == "failure":
                    failed["state"] = dict(status["state"], prolonged_failure=True,
                                           failure_since="2020-01-01T00:00:00Z",
                                           last_error="updates.upstream_timeout", stale=True)
                else:
                    failed[flag] = True
                page.route(pattern, lambda route: route.fulfill(json=failed))
                page.reload(wait_until="domcontentloaded")
                notice = page.get_by_test_id(test_id)
                expect(notice).to_be_visible()
                button = page.get_by_test_id("updates-refresh-btn")
                assert_zero_overflow(page, f"{locale} {width} {flag}")
                page.unroute(pattern)
                if flag == "failure":
                    expect(notice).to_contain_text("48 giờ" if locale == "vi" else "48 hours")
                    expect(button).to_be_enabled()
                    with page.expect_response(lambda r: "/api/admin/updates?refresh=true" in r.url,
                                              timeout=30000) as retry:
                        button.press("Enter")
                    response = retry.value
                    assert response.ok, response.status
                    data = response.json()
                    assert data["feed_status"] == "fresh", data.get("degraded_error")
                    expect(notice).to_have_count(0, timeout=15000)
                    expect(page.get_by_test_id("updates-core-card")).to_be_visible()
                else:
                    expect(button).to_be_disabled()
    print("PASS: EN/VI, prolonged outage, keyboard retry, safe mode, disabled")


def run_e2e(protocol="v1") -> int:
    from contextlib import ExitStack
    from updates_v2_fixture import serve
    exe_path = Path(os.environ["OPENDASH_E2E_BINARY"]).resolve() if os.getenv("OPENDASH_E2E_BINARY") else build_and_find_opendash_bin()
    with tempfile.TemporaryDirectory(prefix="od-updates-e2e-") as tmp, ExitStack() as stack:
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

        more = []
        for package in ("inactive-one", "current-one", "current-two", "absent-one", "absent-two"):
            write_plugin_source_dir(src_root / package, package, "1.0.1", "1.0.1")
            more.append({"source": str(src_root / package), "security_advisory": package.startswith("absent")})

        theme = src_root / "absent-theme"
        theme.mkdir()
        (theme / "theme.json").write_text(json.dumps({
            "theme_id": theme.name, "name": theme.name, "version": "2.0.0"
        }), encoding="utf-8")
        (theme / "index.html").write_text("<h1>Absent</h1>", encoding="utf-8")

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
                    "themes": [{"source": str(theme), "security_advisory": True}],
                    "plugins": [*more,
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
        feed_url = f"{base}/updates/v1/"
        if protocol == "v2":
            index = json.loads(v1_index.read_bytes())
            index.pop("expires_at")
            index.update(schema_version=2, generated_at="2020-01-01T00:00:00Z")
            v1_index.write_text(json.dumps(index))
            feed_url = stack.enter_context(serve(v1_index.parent))
        subprocess.run(
            [
                str(exe_path),
                "updates",
                "sign-index", "--protocol", protocol,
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
        env["OPENDASH_UPDATES_URL"] = feed_url
        env["OPENDASH_UPDATES_PROTOCOL"] = protocol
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

                exercise_second_site(browser, root, env, exe_path, admin_pw)
                empty = api_json(ctx, "GET", base, "/api/admin/updates?refresh=true")
                assert empty["inventory_status"] == "ready" and empty["feed_status"] == "fresh", empty
                assert not any(x["kind"] == "plugin" for x in empty["packages"])
                assert "absent-" not in json.dumps(empty)
                for other in ("inactive-one", "current-one", "current-two"):
                    install_package(ctx, base, csrf, other, "1.0.0" if other.startswith("inactive") else "1.0.1")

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

                status = api_json(ctx, "GET", base, "/api/admin/updates")
                assert "absent-" not in json.dumps(status)
                due = [p for p in status["packages"] if p["update_available"]]
                assert len(due) == 2 and sum(p["is_active"] for p in due) == 1, due
                summary = api_json(ctx, "GET", base, "/api/admin/updates/summary")
                assert summary["package_updates_count"] == 2 and summary["core_update_available"], summary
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
                expect(page.get_by_test_id("updates-badge")).to_have_text("3", timeout=20000)
                expect(page.locator('[data-testid^="update-apply-btn-"]')).to_have_count(2)
                expect(page.get_by_test_id("updates-packages-section")).not_to_contain_text("absent-")
                expect(page.get_by_test_id("updates-packages-section")).to_contain_text("Up to date (2)")
                page.get_by_test_id("updates-channel-select").select_option("linux_systemd")
                expect(page.get_by_test_id("updates-upgrade-command")).to_contain_text("v9.9.9")
                page.get_by_test_id("updates-copy-cmd-btn").click()
                expect(page.get_by_test_id("updates-copy-cmd-btn")).to_contain_text("Copied", timeout=5000)

                # Verify Dashboard banner deep-links back to #/system/updates cleanly.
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
                # Server-confirmed preference. Wait for the guarded PUT and subsequent GET.
                with page.expect_response(lambda res: res.url.endswith("/api/admin/updates/policy")
                                          and res.request.method == "PUT") as write:
                    auto_cb.click()
                assert write.value.ok, write.value.text()
                expect(page.get_by_test_id("updates-notice-alert")).to_contain_text("Update policy saved", timeout=15000)
                expect(auto_cb).to_be_checked(timeout=15000)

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

                check_reinstall(ctx, base, csrf)

                # Mobile viewport responsiveness check (390x844)
                print("[e2e] 7. Mobile viewport overflow check", flush=True)
                page.set_viewport_size({"width": 390, "height": 844})
                page.wait_for_timeout(200)
                assert_zero_overflow(page, "390x844")

                if protocol == "v2":
                    check_health_states(page, ctx, base, csrf)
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
    parser.add_argument("--protocol", choices=("v1", "v2"), default="v1")
    return run_e2e(parser.parse_args().protocol)


if __name__ == "__main__":
    raise SystemExit(main())
