#!/usr/bin/env python3
"""Chrome Playwright E2E acceptance for Spec A (Live-Editable Auto-Discovered Themes).

Always runs on an isolated temporary site root and dynamic free port; never touches
live demo data or shared main repo runtime directories.
"""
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
import os
import pathlib
import subprocess
import sys
import tempfile
import time
import urllib.request
from playwright.sync_api import expect, sync_playwright

from e2e_helpers import (
    admin_login,
    api_json,
    confirm_dialog,
    free_port,
    launch_server,
    make_png,
    stop_server,
    wait_for_health,
)

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
DEFAULT_BINARY = REPO_ROOT / "cms" / "target" / "debug" / ("opendash.exe" if os.name == "nt" else "opendash")


def full_doc_html(head_extra: str = "", body_attrs: str = "", before_main: str = "", main_extra: str = "", entry_blocks: bool = False) -> str:
    blocks = (
        '<!-- od:core/section {"id":"section-layout-content","props":{"tag":"section","content_width":"full"},"meta":{"class_name":"od-route-section","name":"Layout Content"}} -->\n'
        '<!-- od:core/row {"id":"row-layout-content-row","props":{"columns":1,"gap":0},"meta":{"class_name":"od-template-row"}} -->\n'
        '<!-- od:core/column {"id":"column-layout-content-column","props":{"span":12}} -->\n'
        '<!-- od:core/entry-content {"id":"element-entry-content","props":{"prose_style":"none"},"meta":{"class_name":"od-route-content"}} /-->\n'
        '<!-- /od:core/column -->\n<!-- /od:core/row -->\n<!-- /od:core/section -->\n'
        if entry_blocks else ""
    )
    return (
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n"
        "<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n"
        f"{head_extra}\n{{{{ od_head() }}}}\n</head>\n<body{body_attrs}>\n"
        f"{before_main}<main>{main_extra}<!-- od:layout {{\"key\":\"main\"}} -->\n{blocks}<!-- /od:layout --></main>\n"
        "{{ od_footer() }}\n</body>\n</html>\n"
    )


def write_auto_theme(theme_dir: pathlib.Path, theme_id: str, name: str, *, with_functions: bool = False) -> None:
    for sub in ("template-part", "page-layouts", "partials", "patterns", "assets", "blocks/hero", "node_modules/pkg"):
        (theme_dir / sub).mkdir(parents=True, exist_ok=True)
    manifest: dict = {"manifest_version": 1, "theme_id": theme_id, "name": name, "version": "1.0.0"}
    if with_functions:
        manifest["functions"] = {"min_host_version": "0.1.0", "permissions": {}}
    (theme_dir / "theme.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    (theme_dir / "index.html").write_text(
        full_doc_html(
            head_extra="<link rel=\"stylesheet\" href=\"{{ theme_assets['assets/site.css'] }}\">",
            body_attrs=" style=\"background-image:url('{{ '' }}')\"",
            before_main="{{ od_part('header') }}\n{% include 'partials/badge.html' %}\n",
            main_extra="<div data-e2e=\"home-v1\">Home</div>",
        ),
        encoding="utf-8",
    )
    (theme_dir / "page-about.html").write_text(full_doc_html(main_extra="<div data-e2e=\"about\">About</div>", entry_blocks=True), encoding="utf-8")
    (theme_dir / "template-part" / "header.html").write_text("<header data-part=\"hdr\">{{ site.title }}</header>\n", encoding="utf-8")
    (theme_dir / "page-layouts" / "landing.html").write_text(full_doc_html(main_extra="<div data-layout=\"landing\">Landing</div>", entry_blocks=True), encoding="utf-8")
    (theme_dir / "partials" / "badge.html").write_text("<span data-badge=\"v1\">badge-v1</span>\n", encoding="utf-8")
    (theme_dir / "patterns" / "hero.json").write_text(
        json.dumps({
            "schema_version": 1,
            "title": "Hero Pattern",
            "category": "hero",
            "blocks": [{
                "id": "p-sec",
                "block_id": "core/section",
                "children": [{
                    "id": "p-row",
                    "block_id": "core/row",
                    "children": [{
                        "id": "p-col",
                        "block_id": "core/column",
                        "children": [{
                            "id": "p-hd",
                            "block_id": "core/heading",
                            "props": {"level": "h2", "text": "Hero"},
                        }],
                    }],
                }],
            }],
        }) + "\n",
        encoding="utf-8",
    )
    (theme_dir / "assets" / "site.css").write_text("html { scroll-behavior: smooth; }\nbody { color: #111; }\n", encoding="utf-8")
    (theme_dir / "assets" / "logo.png").write_bytes(make_png(17, width=8, height=8))
    (theme_dir / "blocks" / "hero" / "block.json").write_text(
        json.dumps({
            "schema_version": 1,
            "id": f"{theme_id}/hero",
            "title": "Hero",
            "category": "content",
            "render": "render.html",
            "fields": [{"key": "heading", "type": "text", "label": "Heading"}],
        }) + "\n",
        encoding="utf-8",
    )
    (theme_dir / "blocks" / "hero" / "render.html").write_text("<section class=\"hero\"><h3>{{ heading }}</h3></section>\n", encoding="utf-8")
    if with_functions:
        (theme_dir / "functions.js").write_text("/* e2e theme functions */\n", encoding="utf-8")
    (theme_dir / "node_modules" / "pkg" / "index.js").write_text("invalid {{{{\n", encoding="utf-8")
    (theme_dir / ".DS_Store").write_bytes(b"\x00\x01\x02")


def wait_job_succeeded(ctx, base: str, job_id: str) -> dict:
    deadline = time.time() + 60
    while time.time() < deadline:
        job = api_json(ctx, "GET", base, f"/api/admin/operations/jobs/{job_id}")
        if job["state"] in ("succeeded", "failed", "cancelled", "interrupted"):
            assert job["state"] == "succeeded", job
            return job
        time.sleep(0.1)
    raise AssertionError(f"Job {job_id} timed out")


def launch_browser(playwright):
    try:
        return playwright.chromium.launch(channel="chrome", headless=True)
    except Exception:
        return playwright.chromium.launch(headless=True)


def run_cli_checks(binary: pathlib.Path, work: pathlib.Path) -> None:
    valid_dir = work / "cli-ok"
    write_auto_theme(valid_dir, "cli-ok", "CLI OK")
    ok = subprocess.run([str(binary), "check", "theme", str(valid_dir)], capture_output=True, text=True, check=False)
    assert ok.returncode == 0, ok.stdout + ok.stderr
    assert json.loads(ok.stdout)["ok"] is True

    broken_dir = work / "cli-broken"
    write_auto_theme(broken_dir, "cli-broken", "CLI Broken")
    (broken_dir / "index.html").write_text("<main>\n{% if broken %}\n</main>\n", encoding="utf-8")
    bad = subprocess.run([str(binary), "check", "theme", str(broken_dir)], capture_output=True, text=True, check=False)
    assert bad.returncode != 0
    bad_json = json.loads(bad.stdout)
    assert bad_json["ok"] is False
    assert bad_json["diagnostics"][0]["file"] == "index.html"
    assert bad_json["diagnostics"][0]["line"] >= 1


def check_dev_theme_assets(binary: pathlib.Path, work: pathlib.Path) -> None:
    dev_site = (work / "dev-site").resolve()
    dev_site.mkdir(parents=True, exist_ok=True)
    dev_theme = (work / "dev-auto").resolve()
    write_auto_theme(dev_theme, "dev-auto", "Dev Auto")
    port = free_port()
    base = f"http://127.0.0.1:{port}"
    env = os.environ.copy()
    env.update({"OPENDASH_SITE_ROOT": str(dev_site), "OPENDASH_DB_PATH": str(dev_site / "database/opendash.sqlite"), "OPENDASH_PORT": str(port)})
    proc = subprocess.Popen([str(binary), "--dev", "--dev-theme", str(dev_theme)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        wait_for_health(base, proc)
        with urllib.request.urlopen(f"{base}/themes/dev-auto/assets/site.css") as r1:
            assert r1.status == 200 and "#111" in r1.read().decode("utf-8")
        (dev_theme / "assets" / "site.css").write_text("html { scroll-behavior: smooth; }\nbody { color: #555; }\n", encoding="utf-8")
        with urllib.request.urlopen(f"{base}/themes/dev-auto/assets/site.css") as r2:
            assert r2.status == 200 and "#555" in r2.read().decode("utf-8")
    finally:
        stop_server(proc)


def run(binary: pathlib.Path, artifacts: pathlib.Path) -> None:
    if not binary.exists():
        raise FileNotFoundError(f"Binary not found: {binary}")
    artifacts.mkdir(parents=True, exist_ok=True)
    checks = {}
    with tempfile.TemporaryDirectory(prefix="opendash-live-themes-e2e-") as tmp:
        work = pathlib.Path(tmp).resolve()
        run_cli_checks(binary, work)
        checks["cli_auto_discovery_and_diagnostics"] = "PASS"
        check_dev_theme_assets(binary, work)
        checks["dev_theme_live_assets"] = "PASS"

        site_root = work / "site"
        theme_dir = site_root / "themes" / "e2e-live"
        write_auto_theme(theme_dir, "e2e-live", "E2E Live Theme", with_functions=True)
        proc, base = launch_server(binary, site_root)
        try:
            with sync_playwright() as p:
                browser = launch_browser(p)
                ctx = browser.new_context(viewport={"width": 1440, "height": 1000})
                page = ctx.new_page()
                errors: list[str] = []
                page.on("pageerror", lambda err: errors.append(f"pageerror: {err}"))

                api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "LiveTheme-E2E-Pass-123!"}, expected=201)
                csrf = admin_login(ctx, base, "admin", "LiveTheme-E2E-Pass-123!", cms_locale="en")

                themes_summary = api_json(ctx, "GET", base, "/api/admin/themes")
                sel_ver = themes_summary["active"]["selection_version"]
                api_json(ctx, "PUT", base, "/api/admin/themes/active", {"theme_id": "e2e-live"}, csrf, {"If-Match": f'"theme-selection-{sel_ver}"'})

                # 1. Verify live disk edit CSS (new ETag + 304) and HTML + functions.js + theme.json version bump
                css_r1 = ctx.request.get(base + "/themes/e2e-live/assets/site.css")
                assert css_r1.status == 200 and "scroll-behavior: smooth;" in css_r1.text()
                etag1 = css_r1.headers["etag"]
                (theme_dir / "assets" / "site.css").write_text("html { scroll-behavior: smooth; }\nbody { color: #222; }\n", encoding="utf-8")
                (theme_dir / "partials" / "badge.html").write_text("<span data-badge=\"v2\">badge-v2</span>\n", encoding="utf-8")
                (theme_dir / "functions.js").write_text("/* updated live js */\n", encoding="utf-8")
                (theme_dir / "theme.json").write_text(
                    json.dumps({
                        "manifest_version": 1,
                        "theme_id": "e2e-live",
                        "name": "E2E Live Theme",
                        "version": "1.0.1",
                        "functions": {"min_host_version": "0.1.0", "permissions": {}},
                    }) + "\n",
                    encoding="utf-8",
                )

                css_r2 = ctx.request.get(base + "/themes/e2e-live/assets/site.css", headers={"If-None-Match": etag1})
                assert css_r2.status == 200 and "#222" in css_r2.text() and css_r2.headers["etag"] != etag1
                assert ctx.request.get(base + "/themes/e2e-live/assets/site.css", headers={"If-None-Match": css_r2.headers["etag"]}).status == 304
                home_r = ctx.request.get(base + "/")
                assert home_r.status == 200 and "badge-v2" in home_r.text()
                checks["live_disk_edit_no_410_or_fallback"] = "PASS"

                # 2. Browser UI: Navigate to Appearance -> Themes -> open Actions menu -> click Theme Code (ctx already authenticated via admin_login)
                page.goto(f"{base}/admin/#/appearance/themes", wait_until="networkidle")
                page.get_by_test_id("theme-more-actions-e2e-live").click()
                edit_btn = page.get_by_test_id("edit-theme-code-e2e-live")
                expect(edit_btn).to_be_visible()
                edit_btn.click()
                expect(page.get_by_test_id("theme-code-editor-page")).to_be_visible()

                # Binary preview on assets/logo.png
                page.get_by_test_id("theme-file-assets/logo.png").click()
                expect(page.get_by_test_id("theme-editor-binary-preview")).to_be_visible()

                # 422 validation diagnostic + click-to-jump + disk unchanged
                page.get_by_test_id("theme-file-index.html").click()
                textarea = page.get_by_test_id("theme-editor-textarea")
                expect(textarea).to_be_visible()
                expect(textarea).to_have_attribute("aria-label", "index.html")
                original_index = textarea.input_value()
                textarea.fill(full_doc_html(before_main="{% if broken_syntax %}\n"))
                page.get_by_test_id("theme-editor-save-btn").click()
                expect(page.get_by_test_id("theme-editor-diagnostics")).to_be_visible()
                page.get_by_test_id("theme-diagnostic-0").click()
                expect(page.get_by_test_id("theme-editor-status-bar")).to_contain_text("Ln ")
                assert (theme_dir / "index.html").read_text(encoding="utf-8") == original_index

                # Valid save
                updated_index = original_index.replace('data-e2e="home-v1"', 'data-e2e="home-ui-saved"')
                textarea.fill(updated_index)
                page.get_by_test_id("theme-editor-save-btn").click()
                expect(page.get_by_test_id("theme-editor-notice")).to_be_visible()
                assert "home-ui-saved" in ctx.request.get(base + "/").text()

                # Create preset file & Delete via ConfirmDialog
                page.get_by_test_id("theme-editor-new-file-btn").click()
                expect(page.get_by_test_id("theme-editor-new-file-dialog")).to_be_visible()
                page.get_by_test_id("theme-editor-new-slug").fill("promo")
                page.get_by_test_id("theme-editor-new-file-dialog-confirm").click()
                expect(page.get_by_test_id("theme-file-page-promo.html")).to_be_visible()
                page.get_by_test_id("theme-editor-delete-btn").click()
                confirm_dialog(page, test_id="theme-editor-confirm-delete", expected_substring="page-promo.html")
                expect(page.get_by_test_id("theme-file-page-promo.html")).to_have_count(0)

                # External disk edit -> 412 conflict banner -> Reload from Disk
                page.get_by_test_id("theme-file-page-about.html").click()
                expect(textarea).to_have_attribute("aria-label", "page-about.html")
                textarea.fill("<main data-e2e=\"stale-edit\">{{ od_content() }}</main>\n")
                (theme_dir / "page-about.html").write_text(full_doc_html(main_extra="<div data-e2e=\"external-disk\">External</div>", entry_blocks=True), encoding="utf-8")
                page.get_by_test_id("theme-editor-save-btn").click()
                expect(page.get_by_test_id("theme-editor-conflict-banner")).to_be_visible()
                page.get_by_test_id("theme-editor-conflict-banner").get_by_role("button", name="Reload from Disk").click()
                expect(page.get_by_test_id("theme-editor-conflict-banner")).to_have_count(0)
                assert "external-disk" in textarea.input_value()

                page.get_by_test_id("theme-editor-reload-btn").click()
                expect(page.get_by_test_id("theme-editor-notice")).to_contain_text("1.0.1")
                assert not errors, errors
                checks["admin_code_editor_ui"] = "PASS"

                # Verify studio activity log & Backup/Restore + Safe Mode 423 roundtrip
                acts = api_json(ctx, "GET", base, "/api/admin/activity?category=studio&limit=30")
                action_names = {item["action"] for item in acts["items"]}
                assert {"theme_file_create", "theme_file_save", "theme_file_delete", "theme_reload"}.issubset(action_names), action_names
                checks["studio_activity_logs"] = "PASS"

                bkp_pass = "LiveThemeE2EBackupPass-2026!"
                bkp = api_json(
                    ctx, "POST", base, "/api/admin/operations/backups",
                    {"passphrase": bkp_pass, "confirm_passphrase": bkp_pass, "reason": "e2e-live-theme"},
                    csrf, expected=202,
                )
                wait_job_succeeded(ctx, base, bkp["id"])
                arc_resp = ctx.request.get(f"{base}/api/admin/operations/backups/{bkp['id']}/file")
                assert arc_resp.status == 200
                up_resp = ctx.request.post(
                    f"{base}/api/admin/operations/restore-uploads",
                    headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/octet-stream"},
                    data=arc_resp.body(),
                )
                assert up_resp.status == 201, up_resp.text()
                rst = api_json(
                    ctx, "POST", base, "/api/admin/operations/restores",
                    {"upload_id": up_resp.json()["upload_id"], "passphrase": bkp_pass, "reason": "e2e-rst"},
                    csrf, expected=202,
                )
                rst_done = wait_job_succeeded(ctx, base, rst["id"])
                target_root = pathlib.Path(json.loads(rst_done["summary_json"])["target_root"])
                assert (target_root / "READY.json").is_file()
                assert "#222" in (target_root / "themes/e2e-live/assets/site.css").read_text(encoding="utf-8")
                assert not (target_root / "themes/e2e-live/node_modules").exists()

                browser.close()
        finally:
            stop_server(proc)

        proc2, base2 = launch_server(binary, target_root)
        try:
            with sync_playwright() as p2:
                b2 = launch_browser(p2)
                ctx2 = b2.new_context(viewport={"width": 1440, "height": 1000})
                csrf2 = admin_login(ctx2, base2, "admin", "LiveTheme-E2E-Pass-123!")
                listing2 = api_json(ctx2, "GET", base2, "/api/admin/themes/e2e-live/files")
                assert listing2["readonly_reason"] == "safe_mode"
                locked = ctx2.request.put(
                    f"{base2}/api/admin/themes/e2e-live/files/page-about.html",
                    headers={"Origin": base2, "X-CSRF-Token": csrf2, "Content-Type": "application/json"},
                    data=json.dumps({"content": full_doc_html(entry_blocks=True)}),
                )
                assert locked.status == 423, locked.text()
                page2 = ctx2.new_page()
                page2.goto(f"{base2}/admin/#/appearance/themes/editor/e2e-live", wait_until="networkidle")
                expect(page2.get_by_test_id("theme-editor-readonly-banner")).to_be_visible()
                b2.close()
                checks["backup_restore_and_safe_mode_423"] = "PASS"
        finally:
            stop_server(proc2)
    (artifacts / "summary.json").write_text(json.dumps(checks, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(checks, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BINARY)
    parser.add_argument("--artifact-dir", type=pathlib.Path, default=pathlib.Path(tempfile.gettempdir()) / "opendash-live-themes-e2e-artifacts")
    args = parser.parse_args()
    run(args.binary.resolve(), args.artifact_dir.resolve())
