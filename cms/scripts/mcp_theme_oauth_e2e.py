#!/usr/bin/env python3
"""Playwright E2E for Theme Authoring MCP + OAuth 2.1 DCR Consent & Revocation."""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import admin_login, api_json, confirm_dialog, launch_server, stop_server

ROOT = pathlib.Path(__file__).resolve().parents[2]
DEFAULT_BINARY = ROOT / "cms" / "target" / "debug" / (
    "opendash.exe" if sys.platform == "win32" else "opendash"
)


def mcp_call(ctx, base: str, token: str, req_id: int, method: str, params: dict) -> dict:
    resp = ctx.request.post(
        f"{base}/mcp",
        headers={
            "Authorization": f"Bearer {token}",
            "Content-Type": "application/json",
            "MCP-Protocol-Version": "2025-03-26",
        },
        data=json.dumps({
            "jsonrpc": "2.0",
            "id": req_id,
            "method": method,
            "params": params,
        }),
        timeout=20000,
    )
    assert resp.status == 200, (method, params, resp.status, resp.text()[:300])
    assert resp.headers.get("mcp-protocol-version") == "2025-03-26", resp.headers
    return resp.json()


def mcp_tool(ctx, base: str, token: str, req_id: int, name: str, arguments: dict) -> dict:
    payload = mcp_call(
        ctx,
        base,
        token,
        req_id,
        "tools/call",
        {"name": name, "arguments": arguments},
    )
    res = payload["result"]
    assert not res.get("isError"), f"MCP tool {name} returned error: {res}"
    return json.loads(res["content"][0]["text"])


def launch_chromium(playwright):
    try:
        return playwright.chromium.launch(headless=True)
    except Exception:
        return playwright.chromium.launch(channel="chrome", headless=True)


def stop_playwright_safely(playwright, browser) -> None:
    driver_proc = getattr(
        getattr(getattr(getattr(playwright, "_impl_obj", None), "_connection", None), "_transport", None),
        "_proc",
        None,
    )
    done = threading.Event()

    def watchdog() -> None:
        if done.wait(4.0):
            return
        if driver_proc is not None and getattr(driver_proc, "returncode", None) is None:
            if sys.platform == "win32":
                subprocess.run(
                    ["taskkill", "/T", "/F", "/PID", str(driver_proc.pid)],
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    check=False,
                )
            else:
                driver_proc.kill()

    timer = threading.Thread(target=watchdog, daemon=True)
    timer.start()
    try:
        if browser is not None:
            try:
                browser.close()
            except Exception:
                pass
        try:
            playwright.stop()
        except Exception:
            pass
    finally:
        done.set()
        timer.join(timeout=1.0)


def run(binary: pathlib.Path) -> None:
    assert binary.is_file(), f"Missing opendash binary: {binary}"
    root = (
        pathlib.Path(tempfile.gettempdir())
        / f"opendash-mcp-oauth-e2e-{os.getpid()}-{time.time_ns()}"
    ).resolve()
    root.mkdir(parents=True, exist_ok=True)
    try:
        process, base = launch_server(binary, root)
        try:
            playwright = sync_playwright().start()
            browser = None
            try:
                browser = launch_chromium(playwright)
                ctx = browser.new_context(viewport={"width": 1440, "height": 960})

                api_json(
                    ctx,
                    "POST",
                    base,
                    "/auth/setup",
                    {"username": "admin", "password": "PwOAuthE2ePassword123!"},
                    expected=201,
                )
                admin_login(ctx, base, "admin", "PwOAuthE2ePassword123!", cms_locale="en")

                page = ctx.new_page()
                page_errors: list[str] = []
                page.on("pageerror", lambda err: page_errors.append(str(err)))
                api_boot_requests: list[str] = []

                def track_api_requests(req) -> None:
                    path = urllib.parse.urlparse(req.url).path
                    if path.startswith("/api/admin/tokens") or path.startswith("/api/admin/oauth/clients"):
                        api_boot_requests.append(f"{req.method} {path}")

                page.on("request", track_api_requests)

                # 0. Verify lazy zero-request boot on #/dashboard and clean separation on #/users.
                page.goto(f"{base}/admin/#/dashboard", wait_until="networkidle")
                expect(page.get_by_test_id("admin-layout")).to_be_visible(timeout=15000)
                page.goto(f"{base}/admin/#/users", wait_until="networkidle")
                expect(page.get_by_role("heading", name="Accounts")).to_be_visible(timeout=15000)
                expect(page.get_by_label("API Tokens")).to_have_count(0)
                expect(page.get_by_label("Connected OAuth Apps")).to_have_count(0)
                assert not api_boot_requests, f"Expected zero API/OAuth fetches outside #/settings/api: {api_boot_requests}"
                page.remove_listener("request", track_api_requests)

                # 1. Verify #/settings/mcp redirects to #/settings/api, endpoints card, and Theme Developer PAT.
                page.goto(f"{base}/admin/#/settings/mcp")
                expect(page).to_have_url(f"{base}/admin/#/settings/api", timeout=15000)
                endpoints_section = page.get_by_label("MCP and REST API Endpoints")
                expect(endpoints_section).to_be_visible(timeout=15000)
                expect(endpoints_section.get_by_test_id("mcp-endpoint-url")).to_have_text(f"{base}/mcp")
                expect(endpoints_section.get_by_test_id("rest-endpoint-url")).to_have_text(f"{base}/api/v1")
                mcp_copy_btn = endpoints_section.get_by_test_id("copy-mcp-endpoint")
                mcp_copy_btn.click()
                expect(mcp_copy_btn).to_have_text("Copied", timeout=5000)
                rest_copy_btn = endpoints_section.get_by_test_id("copy-rest-endpoint")
                rest_copy_btn.click()
                expect(rest_copy_btn).to_have_text("Copied", timeout=5000)

                tokens_section = page.get_by_label("API Tokens")
                expect(tokens_section).to_be_visible(timeout=15000)
                tokens_section.get_by_placeholder("cursor-agent").fill("pw-theme-dev")
                tokens_section.get_by_label("Permission preset").select_option("theme_developer")
                tokens_section.get_by_role("button", name="Create token").click()
                expect(tokens_section.locator("code", has_text="od_pat_")).to_be_visible(timeout=15000)
                tok_row = tokens_section.locator("tr", has_text="pw-theme-dev")
                expect(tok_row).to_be_visible()
                expect(tok_row.get_by_text("admin", exact=True)).to_be_visible()
                expect(tok_row.get_by_text("theme_code:write", exact=True)).to_be_visible()
                expect(tok_row.get_by_text(re.compile(r"^\d+ scopes?$"))).to_be_visible()
                expect(tokens_section.get_by_test_id("api-audit-full-history-link")).to_have_attribute("href", "#/tools/activity")

                for vp in ({"width": 1440, "height": 900}, {"width": 390, "height": 844}):
                    page.set_viewport_size(vp)
                    overflow = page.evaluate(
                        "() => ({ w: document.documentElement.scrollWidth, iw: window.innerWidth })"
                    )
                    assert overflow["w"] <= overflow["iw"], (vp, overflow)
                page.set_viewport_size({"width": 1440, "height": 960})

                # 2. Register OAuth 2.1 MCP client via Dynamic Client Registration.
                redirect_uri = "http://127.0.0.1:39123/callback"
                reg_resp = ctx.request.post(
                    f"{base}/oauth/register",
                    headers={"Content-Type": "application/json"},
                    data=json.dumps({
                        "client_name": "Playwright MCP E2E",
                        "redirect_uris": [redirect_uri],
                        "token_endpoint_auth_method": "none",
                        "scope": "site:read theme_code:write mcp:access",
                    }),
                    timeout=15000,
                )
                assert reg_resp.status == 201, (reg_resp.status, reg_resp.text())
                client_id = reg_resp.json()["client_id"]

                # 3. Complete PKCE S256 authorization flow via Admin consent UI.
                verifier = base64.urlsafe_b64encode(os.urandom(36)).rstrip(b"=").decode("ascii")
                challenge = base64.urlsafe_b64encode(
                    hashlib.sha256(verifier.encode("ascii")).digest()
                ).rstrip(b"=").decode("ascii")

                captured: dict[str, str] = {}

                def intercept_callback(route):
                    parsed = urllib.parse.urlparse(route.request.url)
                    qs = urllib.parse.parse_qs(parsed.query)
                    for k, vals in qs.items():
                        if vals:
                            captured[k] = vals[0]
                    route.fulfill(
                        status=200,
                        content_type="text/html",
                        body="<html><body>OAuth Callback Captured</body></html>",
                    )

                page.route("http://127.0.0.1:39123/callback*", intercept_callback)
                auth_query = urllib.parse.urlencode({
                    "response_type": "code",
                    "client_id": client_id,
                    "redirect_uri": redirect_uri,
                    "scope": "site:read theme_code:write mcp:access",
                    "code_challenge": challenge,
                    "code_challenge_method": "S256",
                    "state": "e2e_state",
                })
                page.goto(f"{base}/oauth/authorize?{auth_query}")
                expect(page.get_by_role("heading", name="Authorize MCP Application")).to_be_visible(timeout=15000)
                expect(page.get_by_text("Playwright MCP E2E")).to_be_visible()
                expect(page.get_by_text("High-privilege scope requested:")).to_be_visible()
                page.get_by_role("button", name="Approve").click()
                page.wait_for_url("http://127.0.0.1:39123/callback*", timeout=15000)
                page.unroute("http://127.0.0.1:39123/callback*")

                assert captured.get("state") == "e2e_state", captured
                assert captured.get("code"), captured

                # 4. Exchange code -> od_oat_ token.
                tok_resp = ctx.request.post(
                    f"{base}/oauth/token",
                    headers={"Content-Type": "application/x-www-form-urlencoded"},
                    data=urllib.parse.urlencode({
                        "grant_type": "authorization_code",
                        "code": captured["code"],
                        "redirect_uri": redirect_uri,
                        "client_id": client_id,
                        "code_verifier": verifier,
                    }),
                    timeout=15000,
                )
                assert tok_resp.status == 200, (tok_resp.status, tok_resp.text())
                tokens_json = tok_resp.json()
                access_token = tokens_json["access_token"]
                assert access_token.startswith("od_oat_"), tokens_json
                assert tokens_json["refresh_token"].startswith("od_ort_"), tokens_json

                # 5. Exercise MCP theme authoring + functions.js + non-active preview.
                mcp_call(
                    ctx,
                    base,
                    access_token,
                    1,
                    "initialize",
                    {
                        "protocolVersion": "2025-03-26",
                        "capabilities": {},
                        "clientInfo": {"name": "playwright-e2e", "version": "1.0"},
                    },
                )
                created = mcp_tool(
                    ctx,
                    base,
                    access_token,
                    2,
                    "create_theme",
                    {"slug": "pw-ai-theme", "name": "Playwright AI Theme"},
                )
                assert created["folder_slug"] == "pw-ai-theme", created

                manifest_doc = mcp_tool(
                    ctx,
                    base,
                    access_token,
                    3,
                    "read_theme_file",
                    {"slug": "pw-ai-theme", "path": "theme.json"},
                )
                manifest = json.loads(manifest_doc["content"])
                manifest["functions"] = {}

                index_doc = mcp_tool(
                    ctx,
                    base,
                    access_token,
                    4,
                    "read_theme_file",
                    {"slug": "pw-ai-theme", "path": "index.html"},
                )
                assert "Welcome" in index_doc["content"], index_doc["content"]
                updated_index = index_doc["content"].replace("Welcome", "PW_E2E_PREVIEW_MARKER")

                mcp_tool(
                    ctx,
                    base,
                    access_token,
                    5,
                    "write_theme_files",
                    {
                        "slug": "pw-ai-theme",
                        "files": [
                            {"path": "theme.json", "content": json.dumps(manifest, indent=2)},
                            {
                                "path": "functions.js",
                                "content": "od.addFilter(\"filter:render/head\", () => '<meta name=\"pw\" content=\"1\">');\n",
                            },
                            {"path": "index.html", "content": updated_index},
                        ],
                    },
                )
                preview = mcp_tool(
                    ctx,
                    base,
                    access_token,
                    6,
                    "preview_theme_route",
                    {"slug": "pw-ai-theme", "route": "/"},
                )
                assert preview["status"] == 200, preview
                assert "PW_E2E_PREVIEW_MARKER" in preview["html"], preview

                live_home = ctx.request.get(f"{base}/", timeout=15000)
                assert live_home.status == 200
                assert "PW_E2E_PREVIEW_MARKER" not in live_home.text()

                # 6. Revoke connected OAuth client in Admin UI (#/settings/api) and confirm 401 on /mcp.
                page.goto(f"{base}/admin/#/settings/api")
                apps_section = page.get_by_label("Connected OAuth Apps")
                expect(apps_section).to_be_visible(timeout=15000)
                app_row = apps_section.locator("tr", has_text="Playwright MCP E2E")
                expect(app_row).to_be_visible(timeout=15000)
                expect(app_row.get_by_text("Active")).to_be_visible()
                app_row.get_by_role("button", name="Revoke").click()
                confirm_dialog(page, expected_substring="revoke")
                expect(app_row.get_by_text("Revoked")).to_be_visible(timeout=15000)

                revoked_mcp = ctx.request.post(
                    f"{base}/mcp",
                    headers={
                        "Authorization": f"Bearer {access_token}",
                        "Content-Type": "application/json",
                    },
                    data=json.dumps({"jsonrpc": "2.0", "id": 7, "method": "tools/list", "params": {}}),
                    timeout=15000,
                )
                assert revoked_mcp.status == 401, (revoked_mcp.status, revoked_mcp.text())
                assert not page_errors, page_errors

                page.close()
                ctx.close()
            finally:
                stop_playwright_safely(playwright, browser)
        finally:
            stop_server(process)
    finally:
        shutil.rmtree(root, ignore_errors=True)
    print("MCP_THEME_OAUTH_E2E: PASS")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BINARY)
    args = parser.parse_args()
    run(args.binary)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
