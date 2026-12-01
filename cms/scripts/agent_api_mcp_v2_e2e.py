#!/usr/bin/env python3
"""Live E2E verification for Agent REST API v1 & Built-in MCP Server v2."""

from __future__ import annotations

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


ROOT = Path(__file__).resolve().parents[2]
BIN = ROOT / "cms" / "target" / "debug" / "opendash"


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

        # Create safe_draft_assistant token
        st, _, raw = http_req(
            opener,
            "POST",
            f"{base}/api/admin/tokens",
            {"name": "e2e-safe", "preset": "safe_draft_assistant"},
            {"x-csrf-token": csrf},
        )
        assert st == 201, f"create token failed: {st} {raw}"
        tok_data = json.loads(raw)
        tok_id = tok_data["id"]
        pat = tok_data["token"]
        bearer = {"Authorization": f"Bearer {pat}"}

        # Hard Bearer Deny-List + /api/admin/* isolation
        for path in ["/api/admin/tokens", "/api/admin/users", "/api/admin/settings/smtp", "/api/admin/operations/backups", "/api/admin/dashboard"]:
            st, _, _ = http_req(urllib.request.build_opener(), "GET", f"{base}{path}", headers=bearer)
            assert st == 403, f"expected 403 on {path}, got {st}"

        # REST /api/v1/*
        for path in ["/api/v1/openapi.json", "/api/v1/site/overview", "/api/v1/blocks", "/api/v1/patterns"]:
            st, _, _ = http_req(urllib.request.build_opener(), "GET", f"{base}{path}", headers=bearer)
            assert st == 200, f"expected 200 on {path}, got {st}"

        # Streamable HTTP /mcp
        no_cookie = urllib.request.build_opener()
        st, hdrs, raw = http_req(
            no_cookie,
            "POST",
            f"{base}/mcp",
            {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}},
            bearer,
        )
        assert st == 200, f"mcp initialize failed: {st} {raw}"
        sid = hdrs.get("mcp-session-id") or hdrs.get("Mcp-Session-Id")
        assert sid, "missing Mcp-Session-Id"

        # DNS rebinding check on GET /mcp
        st, _, _ = http_req(no_cookie, "GET", f"{base}/mcp", headers={**bearer, "Origin": "https://evil.test"})
        assert st == 403, f"expected 403 on evil Origin GET /mcp, got {st}"

        # Valid tools/list, resources/list, prompts/list
        for idx, m in enumerate(["tools/list", "resources/list", "prompts/list"], 2):
            st, _, raw = http_req(
                no_cookie,
                "POST",
                f"{base}/mcp",
                {"jsonrpc": "2.0", "id": idx, "method": m, "params": {}},
                {**bearer, "Mcp-Session-Id": sid},
            )
            assert st == 200 and "result" in json.loads(raw), f"{m} failed: {st} {raw}"

        # Revoke token -> subsequent /mcp returns 401
        st, _, _ = http_req(opener, "DELETE", f"{base}/api/admin/tokens/{tok_id}", headers={"x-csrf-token": csrf})
        assert st == 204, f"revoke failed: {st}"
        st, _, _ = http_req(
            no_cookie,
            "POST",
            f"{base}/mcp",
            {"jsonrpc": "2.0", "id": 9, "method": "ping", "params": {}},
            bearer,
        )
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
