#!/usr/bin/env python3
"""Isolated Chrome Playwright, MCP, and REST /api/v1 E2E suite for Remote Website Builder v1."""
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
import json
import os
import pathlib
import platform
import subprocess
import sys
import tempfile
import time
import traceback
import urllib.request

from playwright.sync_api import sync_playwright
from e2e_helpers import admin_login, api_json, free_port, make_png, stop_server

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
DEFAULT_BIN = REPO_ROOT / "cms/target/debug/opendash"



def mint_preset_token(binary: pathlib.Path, site_root: pathlib.Path, name: str, preset: str) -> str:
    env = {
        **os.environ,
        "OPENDASH_SITE_ROOT": str(site_root),
        "OPENDASH_DB_PATH": str(site_root / "database/opendash.sqlite"),
    }
    res = subprocess.run(
        [str(binary), "token", "create", "--name", name, "--preset", preset, "--json"],
        env=env,
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(res.stdout)["token"]


def mcp_call(ctx, base: str, token: str, name: str, args: dict) -> tuple[bool, dict | str]:
    resp = ctx.request.post(
        f"{base}/mcp",
        headers={"Authorization": f"Bearer {token}", "Content-Type": "application/json"},
        data=json.dumps(
            {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}
        ),
        timeout=25000,
    )
    assert resp.status == 200, (name, resp.status, resp.text()[:300])
    body = resp.json()
    assert "result" in body, (name, body)
    res = body["result"]
    text = res["content"][0]["text"]
    try:
        return bool(res.get("isError")), json.loads(text)
    except ValueError:
        return bool(res.get("isError")), text


def bearer_req(ctx, method: str, base: str, path: str, token: str, data=None, extra=None):
    headers = {"Authorization": f"Bearer {token}", **(extra or {})}
    if data is not None:
        headers.setdefault("Content-Type", "application/json")
    return ctx.request.fetch(
        f"{base}{path}",
        method=method,
        headers=headers,
        data=json.dumps(data) if data is not None else None,
        timeout=25000,
    )


def launch_e2e_server(binary: pathlib.Path, root: pathlib.Path, timeout_secs: float = 60.0) -> tuple[subprocess.Popen, str]:
    root = root.resolve()
    port = free_port()
    while port == 18964:
        port = free_port()
    base = f"http://127.0.0.1:{port}"
    env = os.environ.copy()
    env["OPENDASH_SITE_ROOT"] = str(root)
    env["OPENDASH_DB_PATH"] = str(root / "database/opendash.sqlite")
    env["OPENDASH_HOST"] = "127.0.0.1"
    env["OPENDASH_PORT"] = str(port)
    env.pop("OPENDASH_PUBLIC_ORIGIN", None)
    log_path = root / "server.log"
    with log_path.open("wb") as log_file:
        proc = subprocess.Popen([str(binary)], env=env, stdout=log_file, stderr=subprocess.STDOUT)
    try:
        deadline = time.monotonic() + timeout_secs
        while time.monotonic() < deadline:
            if proc.poll() is not None:
                tail = log_path.read_text(encoding="utf-8", errors="replace")[-1500:]
                raise AssertionError(f"Native OpenDash exited early ({proc.returncode}):\n{tail}")
            try:
                with urllib.request.urlopen(base + "/api/health", timeout=1) as resp:
                    if resp.status == 200:
                        return proc, base
            except (OSError, TimeoutError):
                time.sleep(0.1)
        tail = log_path.read_text(encoding="utf-8", errors="replace")[-1500:]
        raise AssertionError(f"Native OpenDash health did not become ready within {timeout_secs:.0f}s:\n{tail}")
    except Exception:
        stop_server(proc)
        raise


def run_suite(binary: pathlib.Path, checks: list[str], qa_runner: pathlib.Path) -> dict:
    with tempfile.TemporaryDirectory(prefix="remote-website-builder-e2e-", ignore_cleanup_errors=True) as tmpdir:
        site_root = pathlib.Path(tmpdir).resolve() / "site"
        site_root.mkdir(mode=0o700)
        server, base = launch_e2e_server(binary, site_root)
        try:
            with sync_playwright() as pw:
                try:
                    browser = pw.chromium.launch(channel="chrome", headless=True)
                except Exception:
                    browser = pw.chromium.launch(headless=True)
                try:
                    ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                    ed_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                    page = ctx.new_page()
                    page_errors: list[str] = []
                    console_errors: list[str] = []
                    bad_responses: list[str] = []
                    page.on("pageerror", lambda err: page_errors.append(str(err)))
                    page.on(
                        "console",
                        lambda msg: console_errors.append(msg.text)
                        if msg.type == "error" and not msg.location.get("url", "").endswith("/favicon.ico")
                        else None,
                    )
                    page.on(
                        "response",
                        lambda r: bad_responses.append(f"{r.status} {r.url}")
                        if r.status >= 400 and not r.url.endswith("/favicon.ico")
                        else None,
                    )
                    page.add_init_script(
                        "document.addEventListener('securitypolicyviolation', e => {"
                        " window.__odCspV = (window.__odCspV || []);"
                        " window.__odCspV.push(e.violatedDirective + ':' + e.blockedURI); });"
                    )

                    # 1. Setup Admin + mint full_stack_developer & theme_developer PATs + create Editor cookie session
                    admin_pw = "Remote-Builder-Admin-123!"
                    editor_pw = "Remote-Editor-Pass-123!"
                    api_json(ctx, "POST", base, "/auth/setup", {"username": "rb_admin", "password": admin_pw}, expected=201)
                    admin_csrf = admin_login(ctx, base, "rb_admin", admin_pw)
                    pat_full = mint_preset_token(binary, site_root, "e2e-full", "full_stack_developer")
                    pat_theme = mint_preset_token(binary, site_root, "e2e-theme", "theme_developer")

                    api_json(
                        ctx,
                        "POST",
                        base,
                        "/api/admin/users",
                        {"username": "rb_editor", "password": editor_pw, "role": "editor"},
                        admin_csrf,
                        expected=201,
                    )
                    api_json(ed_ctx, "POST", base, "/auth/login", {"username": "rb_editor", "password": editor_pw})

                    # Enable multilingual + English secondary locale (default locale on fresh boot is 'vi')
                    loc_get = ctx.request.get(f"{base}/api/admin/locales")
                    assert loc_get.status == 200
                    loc_ver = int(loc_get.headers["etag"].strip('"').lstrip("v"))
                    ml = api_json(
                        ctx,
                        "PUT",
                        base,
                        "/api/admin/locales/multilingual",
                        {"enabled": True},
                        admin_csrf,
                        {"If-Match": f'"v{loc_ver}"'},
                    )
                    loc_ver = int(ml["version"])
                    if "en" not in {it["code"] for it in ml["items"]}:
                        api_json(
                            ctx,
                            "POST",
                            base,
                            "/api/admin/locales",
                            {"code": "en", "label": "English"},
                            admin_csrf,
                            {"If-Match": f'"v{loc_ver}"'},
                            expected=201,
                        )
                    checks.append("setup_admin_editor_tokens_and_locales")

                    # 2. Negative auth & security gates (Role::Editor Cookie blocked 403 on Admin /api/v1/* endpoints)
                    assert ed_ctx.request.get(f"{base}/api/v1/plugins").status == 403
                    assert ed_ctx.request.get(f"{base}/api/v1/contact/forms").status == 403
                    assert ed_ctx.request.get(f"{base}/api/v1/themes/opendash-starter/assets/style.css").status == 403
                    assert ed_ctx.request.post(
                        f"{base}/api/v1/blueprint/apply",
                        headers={"Origin": base, "Content-Type": "application/json"},
                        data=json.dumps({"blueprint_version": 1}),
                    ).status == 403
                    assert bearer_req(ctx, "POST", base, "/api/admin/blueprint/apply", pat_full, {"blueprint_version": 1}).status in (401, 403)
                    assert bearer_req(
                        ctx,
                        "POST",
                        base,
                        "/api/v1/blueprint/apply",
                        pat_theme,
                        {
                            "blueprint_version": 1,
                            "entries": [{"content_type": "page", "slug": "denied-p", "title": "Denied", "status": "published"}],
                        },
                    ).status == 403
                    assert bearer_req(
                        ctx,
                        "POST",
                        base,
                        "/api/v1/blueprint/apply",
                        pat_full,
                        {"blueprint_version": 1, "media": [{"key": "bad", "file": "media/local.png"}]},
                    ).status in (400, 422)

                    # Sheet-backed contact form secret deletion guard (403 over Bearer)
                    sheet_form_resp = bearer_req(
                        ctx,
                        "POST",
                        base,
                        "/api/v1/contact/forms",
                        pat_full,
                        {
                            "slug": "sheet-locked",
                            "title": "Sheet Locked Form",
                            "status": "active",
                            "schema": {
                                "version": 1,
                                "reply_to_field": "email",
                                "fields": [{"key": "email", "label": "Email", "kind": "email", "required": True}],
                            },
                        },
                    )
                    assert sheet_form_resp.status == 201, sheet_form_resp.text()
                    sf = sheet_form_resp.json()
                    api_json(
                        ctx,
                        "PUT",
                        base,
                        f"/api/admin/contact/forms/{sf['id']}/sheet",
                        {
                            "enabled": True,
                            "webhook_url": "https://script.google.com/macros/s/AKfycbzE2ESheetTest_abc123/exec",
                            "sheet_name": "Leads",
                            "secret_update": {"mode": "replace", "value": "sheet_secret_e2e_keep_hidden"},
                        },
                        admin_csrf,
                        {"If-Match": '"v0"'},
                    )
                    sf_view = bearer_req(ctx, "GET", base, f"/api/v1/contact/forms/{sf['id']}", pat_full)
                    assert sf_view.status == 200
                    sf_body = sf_view.text()
                    assert sf_view.json()["has_sheet_config"] is True
                    assert "sheet_secret_e2e_keep_hidden" not in sf_body and "webhook_url" not in sf_body
                    sf_del = bearer_req(
                        ctx,
                        "DELETE",
                        base,
                        f"/api/v1/contact/forms/{sf['id']}",
                        pat_full,
                        extra={"If-Match": f'"v{sf["version"]}"'},
                    )
                    assert sf_del.status == 403, (sf_del.status, sf_del.text())
                    checks.append("negative_role_scope_blueprint_and_sheet_secret_guards")

                    # 3. CUJ 2 & 4: Schema-4 plugin lifecycle, binary assets/*, auto .po->.mo, settings/logs/jobs/actions
                    plugin_slug = "e2e-remote-plugin"
                    is_err, created_p = mcp_call(ctx, base, pat_full, "create_plugin", {"slug": plugin_slug, "name": "E2E Remote Plugin"})
                    assert not is_err, created_p

                    for bad_path, bad_body in [
                        ("assets/xss.svg", {"content": "<svg xmlns='http://www.w3.org/2000/svg'/>"}),
                        ("assets/bad.html", {"content": "<html><script>alert(1)</script></html>"}),
                        ("assets/fake.png", {"content_base64": base64.b64encode(b"NOT_A_PNG").decode("ascii")}),
                        ("plugin.wasm", {"content_base64": base64.b64encode(b"\x00asm\x01\x00\x00\x00").decode("ascii")}),
                        (f"languages/{plugin_slug}-vi.mo", {"content_base64": base64.b64encode(b"mo").decode("ascii")}),
                    ]:
                        r = bearer_req(ctx, "PUT", base, f"/api/v1/plugins/{plugin_slug}/files/{bad_path}", pat_full, bad_body)
                        assert r.status in (400, 422), (bad_path, r.status, r.text())

                    badge_png = make_png(seed=19, width=24, height=24)
                    badge_b64 = base64.b64encode(badge_png).decode("ascii")
                    p_manifest = {
                        "id": plugin_slug,
                        "version": "1.0.0",
                        "api_version": 1,
                        "manifest_schema": 4,
                        "min_host_version": "0.1.1",
                        "text_domain": plugin_slug,
                        "name": "E2E Remote Plugin",
                        "description": "Schema-4 JS plugin uploaded over REST/MCP.",
                        "entrypoint": "plugin.js",
                        "permissions": {"sqlite": ["kv_read", "kv_write"], "content_purge": ["page"]},
                        "public_assets": ["assets/badge.png", "assets/widget.css"],
                        "settings_schema": [
                            {"key": "greeting", "label": "Greeting", "type": "text", "default": "hello"},
                            {"key": "api_secret", "label": "Secret", "type": "secret"},
                        ],
                        "actions": [
                            {"id": "hello", "title": "Hello", "required_role": "admin", "capabilities": ["kv_read", "kv_write", "log"]},
                            {"id": "purge-all", "title": "Purge All", "required_role": "admin", "capabilities": ["content_purge"]},
                        ],
                    }
                    p_js = (
                        'od.addAction("hello", () => {\n'
                        '  od.log.info("e2e plugin ping");\n'
                        '  od.kv.set("last_ping", true);\n'
                        '  return { pong: true };\n'
                        '});\n'
                        'od.addAction("purge-all", () => ({ purged: true }));\n'
                    )
                    p_po = (
                        'msgid ""\nmsgstr "Content-Type: text/plain; charset=UTF-8\\n"\n\n'
                        'msgid "E2E Plugin Phrase"\nmsgstr "Cum tu Plugin E2E"\n'
                    )
                    p_batch = bearer_req(
                        ctx,
                        "POST",
                        base,
                        f"/api/v1/plugins/{plugin_slug}/files/batch",
                        pat_full,
                        {
                            "files": [
                                {"path": "assets/badge.png", "content_base64": badge_b64},
                                {"path": "assets/widget.css", "content": ".e2e-badge{border-radius:4px;}"},
                                {"path": "manifest.json", "content": json.dumps(p_manifest, indent=2)},
                                {"path": "plugin.js", "content": p_js},
                                {"path": f"languages/{plugin_slug}-vi.po", "content": p_po},
                            ]
                        },
                    )
                    assert p_batch.status == 200, p_batch.text()

                    is_err, p_files = mcp_call(ctx, base, pat_full, "list_plugin_files", {"slug": plugin_slug})
                    assert not is_err, p_files
                    p_paths = {f["path"] for f in p_files["files"]}
                    assert f"languages/{plugin_slug}-vi.mo" in p_paths, p_paths

                    is_err, p_read = mcp_call(
                        ctx, base, pat_full, "read_plugin_file", {"slug": plugin_slug, "path": "assets/badge.png", "encoding": "base64"}
                    )
                    assert not is_err and p_read["content_base64"] == badge_b64, p_read

                    for tname, targs in [
                        ("validate_plugin", {"slug": plugin_slug}),
                        ("reload_plugin", {"slug": plugin_slug}),
                        ("toggle_plugin", {"slug": plugin_slug, "enabled": True}),
                    ]:
                        err_f, out_v = mcp_call(ctx, base, pat_full, tname, targs)
                        assert not err_f, (tname, out_v)

                    pub_badge = ctx.request.get(f"{base}/plugins/{plugin_slug}/assets/badge.png")
                    assert pub_badge.status == 200 and pub_badge.body() == badge_png

                    is_err, set_snap = mcp_call(ctx, base, pat_full, "get_plugin_settings", {"slug": plugin_slug})
                    assert not is_err, set_snap
                    set_ver = int(set_snap["version"])
                    is_err, set_upd = mcp_call(
                        ctx,
                        base,
                        pat_full,
                        "update_plugin_settings",
                        {"slug": plugin_slug, "version": set_ver, "values": {"greeting": "xin chao", "api_secret": "super_secret_e2e_999"}},
                    )
                    assert not is_err and "super_secret_e2e_999" not in json.dumps(set_upd), set_upd
                    is_err, set_after = mcp_call(ctx, base, pat_full, "get_plugin_settings", {"slug": plugin_slug})
                    assert not is_err and "super_secret_e2e_999" not in json.dumps(set_after), set_after

                    is_err, act_ok = mcp_call(ctx, base, pat_full, "run_plugin_action", {"slug": plugin_slug, "action": "hello"})
                    assert not is_err, act_ok
                    is_err, act_bad = mcp_call(ctx, base, pat_full, "run_plugin_action", {"slug": plugin_slug, "action": "purge-all"})
                    assert is_err, act_bad
                    assert bearer_req(ctx, "POST", base, f"/api/v1/plugins/{plugin_slug}/actions/purge-all", pat_full, {}).status == 403

                    is_err, logs_res = mcp_call(ctx, base, pat_full, "list_plugin_logs", {"slug": plugin_slug, "limit": 10})
                    assert not is_err and len(logs_res.get("items", [])) >= 1, logs_res
                    is_err, jobs_res = mcp_call(ctx, base, pat_full, "list_plugin_jobs", {"slug": plugin_slug})
                    assert not is_err and "items" in jobs_res, jobs_res
                    checks.append("cuj2_cuj4_plugin_binary_assets_auto_mo_and_ops")

                    # 4. CUJ 1 & 3: Fork opendash-starter, singular --od-* tokens, binary PNG, auto .po->.mo, pre-activation --preview-theme QA
                    fork_slug = "starter-remote"
                    is_err, forked = mcp_call(
                        ctx,
                        base,
                        pat_full,
                        "fork_theme",
                        {"source_slug": "opendash-starter", "new_slug": fork_slug, "name": "Starter Remote"},
                    )
                    assert not is_err, forked

                    _, tjson_f = mcp_call(ctx, base, pat_full, "read_theme_file", {"slug": fork_slug, "path": "theme.json"})
                    manifest = json.loads(tjson_f["content"])
                    manifest["text_domain"] = fork_slug
                    if isinstance(manifest.get("assets"), list) and manifest["assets"] and "assets/hero-mark.png" not in manifest["assets"]:
                        manifest["assets"].append("assets/hero-mark.png")
                    manifest["design_tokens"] = {
                        "colors": {
                            "primary": "#0f766e",
                            "primary-text": "#ffffff",
                            "surface": "#f8fafc",
                            "text": "#0f172a",
                        }
                    }

                    _, idx_f = mcp_call(ctx, base, pat_full, "read_theme_file", {"slug": fork_slug, "path": "index.html"})
                    _, page_f = mcp_call(ctx, base, pat_full, "read_theme_file", {"slug": fork_slug, "path": "page.html"})

                    def inject_banner(src: str, use_h1: bool) -> str:
                        heading = "<h1>{{ __('Remote Builder Phrase') }}</h1>" if use_h1 else "<h2 data-e2e-l10n='1'>{{ __('Remote Builder Phrase') }}</h2>"
                        banner = (
                            '<section data-e2e-banner="1" style="background:var(--od-color-primary);color:#ffffff;padding:12px;">'
                            f"{heading}"
                            '<img data-e2e-hero="1" src="{{ theme_assets[\'assets/hero-mark.png\'] }}" width="32" height="16" alt="Hero Mark">'
                            f'<img data-e2e-pbadge="1" src="/plugins/{plugin_slug}/assets/badge.png" width="24" height="24" alt="Plugin Badge">'
                            "</section>"
                        )
                        marker = '<!-- od:layout {"key":"main"} -->'
                        assert marker in src
                        return src.replace(marker, banner + "\n" + marker, 1)

                    hero_png = make_png(seed=88, width=32, height=16)
                    hero_b64 = base64.b64encode(hero_png).decode("ascii")
                    theme_po = (
                        'msgid ""\nmsgstr "Content-Type: text/plain; charset=UTF-8\\n"\n\n'
                        'msgid "Remote Builder Phrase"\nmsgstr "Cum Tu Dung Web Tu Xa"\n'
                    )
                    is_err, tw = mcp_call(
                        ctx,
                        base,
                        pat_full,
                        "write_theme_files",
                        {
                            "slug": fork_slug,
                            "files": [
                                {"path": "theme.json", "content": json.dumps(manifest, indent=2)},
                                {"path": "index.html", "content": inject_banner(idx_f["content"], use_h1=True)},
                                {"path": "page.html", "content": inject_banner(page_f["content"], use_h1=False)},
                                {"path": "assets/hero-mark.png", "content_base64": hero_b64},
                                {"path": f"languages/{fork_slug}-vi.po", "content": theme_po},
                            ],
                        },
                    )
                    assert not is_err, tw

                    is_err, tfiles = mcp_call(ctx, base, pat_full, "list_theme_files", {"slug": fork_slug})
                    assert not is_err, tfiles
                    tpaths = {f["path"] for f in tfiles["files"]}
                    assert f"languages/{fork_slug}-vi.mo" in tpaths, tpaths

                    is_err, tval = mcp_call(ctx, base, pat_full, "validate_theme", {"slug": fork_slug})
                    assert not is_err and tval.get("valid") is True, tval

                    # Pre-activation 4-viewport visual QA using --preview-theme!
                    qa_dir = site_root / "qa-shots"
                    qa_proc = subprocess.run(
                        [
                            sys.executable,
                            str(qa_runner),
                            "--base-url",
                            base,
                            "--preview-theme",
                            fork_slug,
                            "--locale",
                            "en",
                            "--routes",
                            "/,/missing-e2e-404:404",
                            "--out-dir",
                            str(qa_dir),
                        ],
                        env={**os.environ, "OPENDASH_TOKEN": pat_full},
                        capture_output=True,
                        text=True,
                        timeout=120,
                    )
                    assert qa_proc.returncode == 0, (
                        f"visual_qa_runner failed ({qa_proc.returncode}):\nSTDOUT:\n{qa_proc.stdout}\nSTDERR:\n{qa_proc.stderr}"
                    )
                    qa_report = json.loads(qa_proc.stdout)
                    assert qa_report["ok"] is True, json.dumps(qa_report, indent=2)
                    assert qa_report["surface_checks"] == 8, qa_report
                    checks.append("cuj1_cuj3_fork_auto_mo_and_4viewport_preview_qa")

                    # 5. Live Blueprint Apply (dry_run -> upsert) + Contact Forms CRUD + Chrome verification
                    cover_png = make_png(seed=140, width=48, height=24)
                    cover_b64 = base64.b64encode(cover_png).decode("ascii")
                    blueprint_payload = {
                        "blueprint_version": 1,
                        "theme": {"activate": f"folder:{fork_slug}"},
                        "media": [
                            {
                                "key": "landing_cover",
                                "data_base64": cover_b64,
                                "content_type": "image/png",
                                "title": "Landing Cover",
                                "alt": "Remote Landing Cover",
                            }
                        ],
                        "contact_forms": [
                            {
                                "slug": "sales-lead",
                                "title": "Sales Inquiry",
                                "status": "active",
                                "schema": {
                                    "version": 1,
                                    "reply_to_field": "email",
                                    "fields": [
                                        {"key": "name", "label": "Full Name", "kind": "text", "required": True},
                                        {"key": "email", "label": "Email", "kind": "email", "required": True},
                                        {"key": "message", "label": "Message", "kind": "textarea", "required": True},
                                    ],
                                },
                            }
                        ],
                        "entries": [
                            {
                                "content_type": "page",
                                "slug": "landing",
                                "title": "Remote Landing",
                                "status": "published",
                                "builder_blocks": [
                                    {
                                        "id": "rb-sec",
                                        "block_id": "core/section",
                                        "props": {"surface": "alt"},
                                        "children": [
                                            {"id": "rb-h1", "block_id": "core/heading", "props": {"level": "h1", "text": "Assembled Remotely"}},
                                            {"id": "rb-img", "block_id": "core/image", "props": {"image": "$media:landing_cover", "alt": "Remote Landing Cover"}},
                                            {"id": "rb-form", "block_id": "core/contact-form", "props": {"form_id": "$form:sales-lead", "submit_label": "Send Inquiry"}},
                                        ],
                                    }
                                ],
                            }
                        ],
                        "reading": {"home_page_slug": "landing"},
                    }
                    is_err, bp_dry = mcp_call(
                        ctx, base, pat_full, "blueprint_apply", {"blueprint": blueprint_payload, "dry_run": True, "mode": "upsert"}
                    )
                    assert not is_err, bp_dry
                    is_err, bp_ok = mcp_call(
                        ctx, base, pat_full, "blueprint_apply", {"blueprint": blueprint_payload, "dry_run": False, "mode": "upsert"}
                    )
                    assert not is_err, bp_ok
                    assert "landing_cover" in (bp_ok.get("media_ids") or {}), bp_ok
                    assert "sales-lead" in (bp_ok.get("form_ids") or {}), bp_ok

                    # Exercise MCP contact forms list & explicit-version update
                    is_err, cf_list = mcp_call(ctx, base, pat_full, "list_contact_forms", {})
                    assert not is_err, cf_list
                    sales_form = next(it for it in cf_list["items"] if it["slug"] == "sales-lead")
                    is_err, cf_upd = mcp_call(
                        ctx,
                        base,
                        pat_full,
                        "update_contact_form",
                        {
                            "id": sales_form["id"],
                            "version": sales_form["version"],
                            "slug": "sales-lead",
                            "title": "Sales Inquiry Updated",
                            "status": "active",
                            "schema": sales_form["schema"],
                        },
                    )
                    assert not is_err and cf_upd["title"] == "Sales Inquiry Updated", cf_upd
                    checks.append("blueprint_apply_and_mcp_contact_forms_crud")

                    # Live Chrome verification across / (default 'vi'), /en, and contact form submission
                    page_errors.clear()
                    console_errors.clear()
                    bad_responses.clear()

                    page.goto(f"{base}/", wait_until="networkidle")
                    live_metrics = page.evaluate(
                        """() => {
                            const csRoot = getComputedStyle(document.documentElement);
                            const banner = document.querySelector('[data-e2e-banner="1"]');
                            const imgs = Array.from(document.images);
                            return {
                                tokenPrimary: csRoot.getPropertyValue('--od-color-primary').trim(),
                                bannerBg: banner ? getComputedStyle(banner).backgroundColor : '',
                                text: document.body.innerText,
                                imgCount: imgs.length,
                                brokenImgs: imgs.filter(i => !i.complete || i.naturalWidth === 0).map(i => i.src),
                                hasHero: Boolean(document.querySelector('[data-e2e-hero="1"]')),
                                hasPluginBadge: Boolean(document.querySelector('[data-e2e-pbadge="1"]')),
                            };
                        }"""
                    )
                    assert live_metrics["tokenPrimary"] == "#0f766e", live_metrics
                    assert live_metrics["bannerBg"] == "rgb(15, 118, 110)", live_metrics
                    assert "Assembled Remotely" in live_metrics["text"], live_metrics
                    assert "Cum Tu Dung Web Tu Xa" in live_metrics["text"], live_metrics
                    assert live_metrics["imgCount"] >= 3 and not live_metrics["brokenImgs"], live_metrics
                    assert live_metrics["hasHero"] and live_metrics["hasPluginBadge"], live_metrics

                    page.goto(f"{base}/en", wait_until="networkidle")
                    assert "Remote Builder Phrase" in page.inner_text("body")

                    page.goto(f"{base}/", wait_until="networkidle")
                    form = page.locator("form.builder-contact-form")
                    form.locator('input[name="name"]').fill("Alice Remote")
                    form.locator('input[name="email"]').fill("alice@example.com")
                    form.locator('textarea[name="message"]').fill("Assembled over MCP + API v1")
                    with page.expect_navigation(wait_until="networkidle"):
                        form.locator('button[type="submit"]').click()

                    is_err, subs = mcp_call(ctx, base, pat_full, "list_contact_submissions", {"limit": 10})
                    assert not is_err, subs
                    assert any(s.get("reply_to_email") == "alice@example.com" for s in subs.get("items", [])), subs

                    csp_v = page.evaluate("() => window.__odCspV || []")
                    assert not page_errors, page_errors
                    assert not console_errors, console_errors
                    assert not csp_v, csp_v
                    assert not bad_responses, bad_responses
                    checks.append("live_chrome_tokens_images_l10n_and_contact_submit")
                    return {"chrome_version": browser.version, "preview_qa_checks": qa_report["surface_checks"]}
                finally:
                    browser.close()
        finally:
            stop_server(server)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BIN)
    parser.add_argument("--skills-repo", type=pathlib.Path, required=True)
    args = parser.parse_args()
    from skills_repo import QA, checkout
    checks: list[str] = []
    out = {"task": "remote_website_builder_e2e", "platform": platform.platform(), "checks": checks, "status": "FAIL"}
    try:
        binary = args.binary.resolve(strict=True)
        out.update(run_suite(binary, checks, checkout(args.skills_repo) / QA))
        out["status"] = "PASS"
        print(json.dumps(out, indent=2, ensure_ascii=False))
        return 0
    except Exception as exc:
        out["error"] = str(exc)
        out["traceback"] = traceback.format_exc(limit=8)
        print(json.dumps(out, indent=2, ensure_ascii=False))
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
