#!/usr/bin/env python3
"""Phase 3 E2E verification: Folder Plugins, Boa async/await, Cron Jobs & Dashboard Widgets."""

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
    site_root = Path(tempfile.mkdtemp(prefix="opendash-phase3-e2e-")).resolve()
    plugin_dir = site_root / "plugins" / "e2e-p3"
    plugin_dir.mkdir(parents=True, exist_ok=True)
    (plugin_dir / "manifest.json").write_text(
        json.dumps(
            {
                "id": "e2e-p3",
                "version": "1.0.0",
                "api_version": 1,
                "manifest_schema": 3,
                "min_host_version": "0.1.0",
                "name": "E2E Phase 3",
                "entrypoint": "plugin.js",
                "permissions": {"sqlite": ["kv_read", "kv_write"]},
                "actions": [{"id": "bump", "title": "Bump", "required_role": "admin", "capabilities": ["kv_read", "kv_write"]}],
                "routes": [{"id": "stat-r", "method": "GET", "path": "/stat", "access": "session", "capabilities": ["kv_read"]}],
                "cron": [{"id": "tick", "schedule": "@every 5m"}],
                "admin_extensions": {
                    "schema_version": 1,
                    "columns": [],
                    "dashboard_widgets": [
                        {"local_key": "e2e_stat", "title": "E2E Stat", "kind": "stat", "route_id": "stat-r", "order": 1, "required_role": "admin"}
                    ],
                },
            }
        )
    )
    (plugin_dir / "plugin.js").write_text(
        'od.addAction("bump", async () => { const n = (await Promise.resolve(od.kv.get("n") || 0)) + 1; od.kv.set("n", n); return { n }; });\n'
        'od.addRoute("stat-r", async () => ({ status: 200, body: { value: await Promise.resolve(od.kv.get("n") || 0) } }));\n'
        'od.onCron("tick", async () => ({ ok: true }));\n'
    )

    port = free_port()
    base_url = f"http://127.0.0.1:{port}"
    env = os.environ.copy()
    env["OPENDASH_SITE_ROOT"] = str(site_root)
    env["OPENDASH_HOST"] = "127.0.0.1"
    env["OPENDASH_PORT"] = str(port)

    proc = subprocess.Popen([str(bin_path)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(80):
            try:
                with urllib.request.urlopen(f"{base_url}/api/health", timeout=1) as r:
                    if r.status == 200:
                        break
            except Exception:
                time.sleep(0.1)

        def call(path: str, method: str = "GET", body=None, headers=None):
            hdrs = dict(headers or {})
            data = None
            if body is not None:
                data = json.dumps(body).encode()
                hdrs["Content-Type"] = "application/json"
            req = urllib.request.Request(f"{base_url}{path}", data=data, headers=hdrs, method=method)
            with urllib.request.urlopen(req, timeout=5) as r:
                return r.status, r.headers, json.loads(r.read().decode()) if r.length != 0 else {}

        st, _, _ = call("/auth/setup", "POST", {"username": "admin", "password": "Password123!"})
        assert st == 201
        _, hdrs, login = call("/auth/login", "POST", {"username": "admin", "password": "Password123!"})
        cookie = hdrs.get("Set-Cookie", "").split(";")[0]
        csrf = login["csrf_token"]
        auth_h = {"Cookie": cookie, "x-csrf-token": csrf}

        st, _, _ = call("/api/admin/plugins/e2e-p3/enable", "POST", {}, auth_h)
        assert st == 200
        _, _, act = call("/api/admin/plugins/e2e-p3/actions/bump", "POST", {}, auth_h)
        assert act["data"]["n"] == 1
        _, _, cron_res = call("/api/admin/plugins/e2e-p3/cron/tick/run", "POST", {}, auth_h)
        assert cron_res["ok"] is True
        _, _, widgets = call("/api/admin/dashboard/widgets", "GET", None, {"Cookie": cookie})
        assert widgets["items"][0]["route_path"] == "/api/p/e2e-p3/stat"
        print("PASS phase3_plugin_dx_e2e: folder plugin -> async action -> cron -> dashboard widget")
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
        shutil.rmtree(site_root, ignore_errors=True)


if __name__ == "__main__":
    main()
