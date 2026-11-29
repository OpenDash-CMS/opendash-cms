#!/usr/bin/env python3
"""Phase 2 E2E verification: Admin API Tokens, Design Tokens, Blueprint Apply, and MCP Server."""

import json
import os
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def find_opendash_bin(repo_root: Path) -> Path:
    for candidate in [
        repo_root / "cms" / "target" / "debug" / "opendash",
        repo_root / "cms" / "target" / "release" / "opendash",
    ]:
        if candidate.is_file():
            return candidate
    raise FileNotFoundError("opendash binary not found in cms/target/{debug,release}/opendash")


def main() -> None:
    repo_root = Path(__file__).resolve().parents[2]
    bin_path = find_opendash_bin(repo_root)
    site_root = Path(tempfile.mkdtemp(prefix="opendash-phase2-e2e-")).resolve()
    port = free_port()
    base_url = f"http://127.0.0.1:{port}"
    env = os.environ.copy()
    env["OPENDASH_SITE_ROOT"] = str(site_root)
    env["OPENDASH_HOST"] = "127.0.0.1"
    env["OPENDASH_PORT"] = str(port)

    proc = subprocess.Popen(
        [str(bin_path)],
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        for _ in range(80):
            try:
                with urllib.request.urlopen(f"{base_url}/api/health", timeout=1) as r:
                    if r.status == 200:
                        break
            except Exception:
                time.sleep(0.1)

        # 1. Setup admin & login
        req = urllib.request.Request(
            f"{base_url}/auth/setup",
            data=json.dumps({"username": "admin", "password": "Password123!"}).encode(),
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=5) as r:
            assert r.status == 201

        req = urllib.request.Request(
            f"{base_url}/auth/login",
            data=json.dumps({"username": "admin", "password": "Password123!"}).encode(),
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=5) as r:
            cookie = r.headers.get("Set-Cookie", "").split(";")[0]
            csrf = json.loads(r.read().decode())["csrf_token"]

        # 2. Create Admin API Token
        req = urllib.request.Request(
            f"{base_url}/api/admin/tokens",
            data=json.dumps({"name": "e2e-agent", "expires_days": 7}).encode(),
            headers={
                "Content-Type": "application/json",
                "Cookie": cookie,
                "x-csrf-token": csrf,
            },
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=5) as r:
            pat = json.loads(r.read().decode())["token"]
        assert pat.startswith("od_pat_")

        # 3. Scaffold theme + apply blueprint via MCP stdio
        mcp_env = env.copy()
        mcp_env["OPENDASH_URL"] = base_url
        mcp_env["OPENDASH_TOKEN"] = pat
        mcp_reqs = [
            {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}},
            {
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {"name": "theme_scaffold", "arguments": {"slug": "e2e-ai", "name": "E2E AI"}},
            },
            {
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "blueprint_apply",
                    "arguments": {
                        "blueprint": {
                            "blueprint_version": 1,
                            "site": {"title": "E2E AI Site"},
                            "theme": {
                                "activate": "folder:e2e-ai",
                                "design_tokens_override": {"colors": {"primary": "#2563eb"}},
                            },
                            "entries": [
                                {"content_type": "page", "slug": "home", "title": "AI Home", "status": "published"}
                            ],
                            "reading": {"home_page_slug": "home"},
                        }
                    },
                },
            },
            {"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "site_info", "arguments": {}}},
        ]
        mcp_out = subprocess.check_output(
            [str(bin_path), "mcp"],
            input="\n".join(json.dumps(x) for x in mcp_reqs) + "\n",
            text=True,
            env=mcp_env,
            timeout=15,
        )
        lines = [json.loads(line) for line in mcp_out.strip().splitlines() if line.strip()]
        assert len(lines) == 4, f"expected 4 MCP responses, got {len(lines)}"
        assert lines[1]["result"]["isError"] is False, lines[1]
        assert lines[2]["result"]["isError"] is False, lines[2]
        assert lines[3]["result"]["isError"] is False, lines[3]

        # 4. Verify public homepage contains overridden CSS variable
        try:
            with urllib.request.urlopen(f"{base_url}/", timeout=5) as r:
                html = r.read().decode()
        except urllib.error.HTTPError as exc:
            raise RuntimeError(f"GET / failed {exc.code}: {exc.read().decode()}") from exc
        assert "od-theme-tokens" in html
        assert "--od-color-primary:#2563eb" in html
        print("PASS phase2_ai_e2e: token -> mcp theme_scaffold -> blueprint_apply -> CSS tokens")
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
        shutil.rmtree(site_root, ignore_errors=True)


if __name__ == "__main__":
    main()
