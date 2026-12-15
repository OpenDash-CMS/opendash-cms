#!/usr/bin/env python3
"""Live E2E verification for Agent REST API v1 & Built-in MCP Server v2."""

from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import base64
import http.cookiejar
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request


ROOT = Path(__file__).resolve().parents[4]
BIN = ROOT / "cms" / "target" / "debug" / "opendash"

# Valid 1x1 transparent PNG
TINY_PNG_B64 = (
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk"
    "YAAAAAYAAjCB0C8AAAAASUVORK5CYII="
)


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def http_req(
    opener: urllib.request.OpenerDirector,
    method: str,
    url: str,
    body: dict | None = None,
    headers: dict[str, str] | None = None,
) -> tuple[int, dict[str, str], str]:
    data = json.dumps(body).encode("utf-8") if body is not None else None
    req = urllib.request.Request(url, data=data, method=method)
    if body is not None:
        req.add_header("Content-Type", "application/json")
    for k, v in (headers or {}).items():
        req.add_header(k, v)
    try:
        with opener.open(req, timeout=10) as resp:
            return resp.status, dict(resp.headers), resp.read().decode("utf-8", errors="replace")
    except urllib.error.HTTPError as err:
        return err.code, dict(err.headers), err.read().decode("utf-8", errors="replace")


def mcp_call(
    opener: urllib.request.OpenerDirector,
    base: str,
    headers: dict[str, str],
    req_id: int,
    tool_name: str,
    arguments: dict,
) -> tuple[bool, dict | str]:
    st, _, raw = http_req(
        opener,
        "POST",
        f"{base}/mcp",
        {
            "jsonrpc": "2.0",
            "id": req_id,
            "method": "tools/call",
            "params": {"name": tool_name, "arguments": arguments},
        },
        headers,
    )
    assert st == 200, f"MCP {tool_name} HTTP {st}: {raw}"
    res = json.loads(raw)["result"]
    is_err = bool(res.get("isError"))
    text = res["content"][0]["text"]
    try:
        return is_err, json.loads(text)
    except Exception:
        return is_err, text


def main() -> int:
    if not BIN.is_file():
        print(f"Missing binary: {BIN}", file=sys.stderr)
        return 1

    port = free_port()
    base = f"http://127.0.0.1:{port}"
    site_root = Path(tempfile.mkdtemp(prefix="od-api-mcp-v2-e2e-")).resolve()
    env = os.environ.copy()
    env["OPENDASH_SITE_ROOT"] = str(site_root)
    env["OPENDASH_HOST"] = "127.0.0.1"
    env["OPENDASH_PORT"] = str(port)

    proc = subprocess.Popen(
        [str(BIN), "serve"],
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        text=True,
    )
    try:
        opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))
        for _ in range(100):
            try:
                st, _, _ = http_req(opener, "GET", f"{base}/api/health")
                if st == 200:
                    break
            except Exception:
                pass
            time.sleep(0.1)
        else:
            err_out = proc.stderr.read() if proc.stderr and proc.poll() is not None else "still running"
            raise RuntimeError(f"Server did not become healthy in time: {err_out}")

        st, _, _ = http_req(opener, "POST", f"{base}/auth/setup", {"username": "admin", "password": "Password123!"})
        assert st == 201, f"setup failed: {st}"

        st, _, raw = http_req(opener, "POST", f"{base}/auth/login", {"username": "admin", "password": "Password123!"})
        assert st == 200, f"login failed: {st}"
        csrf = json.loads(raw)["csrf_token"]

        # Create safe_draft_assistant & full_site_builder tokens
        st, _, raw = http_req(
            opener,
            "POST",
            f"{base}/api/admin/tokens",
            {"name": "e2e-safe", "preset": "safe_draft_assistant"},
            {"x-csrf-token": csrf},
        )
        assert st == 201, f"create safe token failed: {st} {raw}"
        safe_tok = json.loads(raw)
        safe_id, safe_bearer = safe_tok["id"], {"Authorization": f"Bearer {safe_tok['token']}"}

        st, _, raw = http_req(
            opener,
            "POST",
            f"{base}/api/admin/tokens",
            {"name": "e2e-full", "preset": "full_site_builder"},
            {"x-csrf-token": csrf},
        )
        assert st == 201, f"create full token failed: {st} {raw}"
        full_bearer = {"Authorization": f"Bearer {json.loads(raw)['token']}"}

        # Hard Bearer Deny-List + /api/admin/* isolation
        no_cookie = urllib.request.build_opener()
        for path in ["/api/admin/tokens", "/api/admin/users", "/api/admin/settings/smtp", "/api/admin/operations/backups", "/api/admin/dashboard"]:
            st, _, _ = http_req(no_cookie, "GET", f"{base}{path}", headers=safe_bearer)
            assert st == 403, f"expected 403 on {path}, got {st}"

        # REST /api/v1/*
        for path in ["/api/v1/openapi.json", "/api/v1/site/overview", "/api/v1/blocks", "/api/v1/patterns"]:
            st, _, _ = http_req(no_cookie, "GET", f"{base}{path}", headers=safe_bearer)
            assert st == 200, f"expected 200 on {path}, got {st}"

        # Streamable HTTP /mcp initialize
        st, hdrs, raw = http_req(
            no_cookie,
            "POST",
            f"{base}/mcp",
            {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}},
            safe_bearer,
        )
        assert st == 200, f"mcp initialize failed: {st} {raw}"
        sid = hdrs.get("mcp-session-id") or hdrs.get("Mcp-Session-Id")
        assert sid, "missing Mcp-Session-Id"
        safe_mcp = {**safe_bearer, "Mcp-Session-Id": sid}

        # DNS rebinding check on GET /mcp
        st, _, _ = http_req(no_cookie, "GET", f"{base}/mcp", headers={**safe_bearer, "Origin": "https://evil.test"})
        assert st == 403, f"expected 403 on evil Origin GET /mcp, got {st}"

        # tools/list, resources/list, prompts/list
        st, _, raw = http_req(no_cookie, "POST", f"{base}/mcp", {"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}, safe_mcp)
        tools = json.loads(raw)["result"]["tools"]
        assert len(tools) >= 45, f"expected >=45 tools, got {len(tools)}"
        for idx, m in enumerate(["resources/list", "prompts/list"], 3):
            st, _, raw = http_req(no_cookie, "POST", f"{base}/mcp", {"jsonrpc": "2.0", "id": idx, "method": m, "params": {}}, safe_mcp)
            assert st == 200 and "result" in json.loads(raw), f"{m} failed"

        # 1. safe_draft_assistant workflow: create draft -> publish denied -> patch blocks -> preview -> revisions -> trash/restore
        err, page = mcp_call(no_cookie, base, safe_mcp, 10, "create_entry", {
            "content_type": "page",
            "title": "Landing",
            "slug": "landing",
        })
        assert not err and page["publication_status"] == "draft", f"create_entry failed: {page}"
        page_id, page_ver = page["id"], page["version"]

        err, pub_denied = mcp_call(no_cookie, base, safe_mcp, 11, "publish_entry", {
            "content_type": "page", "id": page_id, "version": page_ver, "publish": True,
        })
        assert err, f"expected publish_entry to fail for safe_draft_assistant, got {pub_denied}"

        err, patched = mcp_call(no_cookie, base, safe_mcp, 12, "patch_page_blocks", {
            "content_type": "page",
            "id": page_id,
            "version": 1,
            "ops": [{"op": "insert_block", "block": {"id": "hero-1", "block_id": "core/heading", "props": {"text": "Hello OpenDash AI"}}}],
        })
        assert not err and patched["outline"], f"patch_page_blocks failed: {patched}"
        page_ver = patched["version"]

        err, preview = mcp_call(no_cookie, base, safe_mcp, 13, "preview_page", {"content_type": "page", "id": page_id})
        assert not err and "Hello OpenDash AI" in preview["html"], f"preview_page missing text: {preview}"

        err, revs = mcp_call(no_cookie, base, safe_mcp, 14, "list_revisions", {"content_type": "page", "id": page_id})
        assert not err and len(revs.get("items", [])) >= 1, f"list_revisions empty: {revs}"

        err, trashed = mcp_call(no_cookie, base, safe_mcp, 15, "trash_entry", {
            "content_type": "page", "id": page_id, "version": page_ver,
        })
        assert not err, f"trash_entry failed: {trashed}"
        err, restored = mcp_call(no_cookie, base, safe_mcp, 16, "restore_entry", {
            "content_type": "page", "id": page_id, "version": trashed["version"],
        })
        assert not err, f"restore_entry failed: {restored}"
        page_ver = restored["version"]

        # Verify audit log recorded MCP writes
        st, _, raw = http_req(opener, "GET", f"{base}/api/admin/tokens/audit-logs")
        assert st == 200 and len(json.loads(raw)["items"]) >= 3, f"audit logs missing: {raw}"

        # 2. full_site_builder workflow: publish, design tokens, menu, reading settings, SEO, media upload, CAS 412
        st, hdrs, raw = http_req(no_cookie, "POST", f"{base}/mcp", {"jsonrpc": "2.0", "id": 20, "method": "initialize", "params": {}}, full_bearer)
        assert st == 200
        full_mcp = {**full_bearer, "Mcp-Session-Id": hdrs.get("mcp-session-id") or hdrs.get("Mcp-Session-Id")}

        err, pub_ok = mcp_call(no_cookie, base, full_mcp, 21, "publish_entry", {
            "content_type": "page", "id": page_id, "version": page_ver, "publish": True,
        })
        assert not err and pub_ok["publication_status"] == "published", f"publish_entry failed: {pub_ok}"
        page_ver = pub_ok["version"]

        err, read_res = mcp_call(no_cookie, base, full_mcp, 22, "update_reading_settings", {
            "version": 1, "homepage_page_id": page_id,
        })
        assert not err and read_res.get("homepage_page_id") == page_id, f"update_reading_settings failed: {read_res}"

        err, menu_res = mcp_call(no_cookie, base, full_mcp, 23, "manage_menu", {
            "action": "create", "menu_key": "primary", "title": "Main Nav",
        })
        assert not err, f"manage_menu create failed: {menu_res}"

        err, seo_res = mcp_call(no_cookie, base, full_mcp, 24, "update_seo", {
            "content_type": "page", "id": page_id, "version": page_ver, "title": "Landing SEO", "description": "AI built",
        })
        assert not err, f"update_seo failed: {seo_res}"

        assert len(base64.b64decode(TINY_PNG_B64)) > 0
        err, media_res = mcp_call(no_cookie, base, full_mcp, 25, "upload_media", {
            "filename": "pixel.png", "content_type": "image/png", "data_base64": TINY_PNG_B64,
        })
        assert not err and media_res.get("id"), f"upload_media failed: {media_res}"

        # Nhóm 1 & 2 tools E2E
        err, gen_res = mcp_call(no_cookie, base, full_mcp, 26, "update_general_settings", {
            "version": 1, "site_title": "AI Built Site", "tagline": "Built via MCP", "timezone": "UTC",
        })
        assert not err and gen_res.get("site_title") == "AI Built Site", f"update_general_settings failed: {gen_res}"

        err, term_res = mcp_call(no_cookie, base, full_mcp, 27, "create_term", {
            "kind": "category", "name": "AI News", "slug": "ai-news",
        })
        assert not err and term_res.get("slug") == "ai-news", f"create_term failed: {term_res}"

        err, meta_res = mcp_call(no_cookie, base, full_mcp, 28, "update_media_metadata", {
            "id": media_res["id"], "version": media_res.get("metadata_version", 1), "alt_text": "Logo",
        })
        assert not err and meta_res.get("alt_text") == "Logo", f"update_media_metadata failed: {meta_res}"

        err, dup_res = mcp_call(no_cookie, base, full_mcp, 29, "duplicate_entry", {
            "content_type": "page", "id": page_id,
        })
        assert not err and "(Copy)" in dup_res.get("title", ""), f"duplicate_entry failed: {dup_res}"

        err, hseo_res = mcp_call(no_cookie, base, full_mcp, 30, "update_home_seo", {
            "version": 1, "title": "Home AI", "description": "Home Desc",
        })
        assert not err and hseo_res.get("title") == "Home AI", f"update_home_seo failed: {hseo_res}"

        err, redir_res = mcp_call(no_cookie, base, full_mcp, 31, "create_redirect", {
            "source_path": "/old-ai", "target_url": "/landing", "status_code": 301,
        })
        assert not err and redir_res.get("source_path") == "/old-ai", f"create_redirect failed: {redir_res}"

        for idx, tname in enumerate(["list_themes", "list_options_pages", "list_contact_submissions", "list_redirects"], 32):
            err, lres = mcp_call(no_cookie, base, full_mcp, idx, tname, {})
            assert not err, f"{tname} failed: {lres}"

        # REST CAS 412 JSON error envelope
        st, _, raw = http_req(
            no_cookie,
            "PUT",
            f"{base}/api/v1/content-types/page/entries/{page_id}",
            {"title": "Stale", "slug": "landing", "values": {}},
            {**full_bearer, "If-Match": '"v999"'},
        )
        assert st == 412 and json.loads(raw)["error"]["code"] == "precondition_failed", f"expected 412 CAS: {st} {raw}"

        # Revoke safe token -> subsequent /mcp returns 401
        st, _, _ = http_req(opener, "DELETE", f"{base}/api/admin/tokens/{safe_id}", headers={"x-csrf-token": csrf})
        assert st == 204, f"revoke failed: {st}"
        st, _, _ = http_req(no_cookie, "POST", f"{base}/mcp", {"jsonrpc": "2.0", "id": 99, "method": "ping", "params": {}}, safe_bearer)
        assert st == 401, f"expected 401 after revoke, got {st}"

        print("PASS agent_api_mcp_v2_e2e.py")
        return 0
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
        shutil.rmtree(site_root, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
