#!/usr/bin/env python3
"""Chrome Playwright E2E for Package 2 (Open Plugin Platform: Editor, Root Routes, SQLite, Crypto, Purge)."""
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
import pathlib
import re
import shutil
import tempfile
import urllib.error
import urllib.request
import sys

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import (  # noqa: E402
    admin_login,
    api_json,
    confirm_dialog,
    launch_server,
    stop_server,
)

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
DEFAULT_BINARY = REPO_ROOT / "cms" / "target" / "debug" / "opendash"


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def http_get_no_redirect(url: str) -> tuple[int, str | None]:
    opener = urllib.request.build_opener(_NoRedirect())
    try:
        with opener.open(url, timeout=10) as resp:
            return resp.status, resp.headers.get("Location")
    except urllib.error.HTTPError as err:
        return err.code, err.headers.get("Location")


def mini_shop_manifest() -> str:
    return json.dumps(
        {
            "id": "mini-shop",
            "version": "1.0.0",
            "api_version": 1,
            "manifest_schema": 4,
            "min_host_version": "0.1.1",
            "name": "Mini Shop",
            "description": "E2E open mini shop",
            "entrypoint": "plugin.js",
            "permissions": {"sqlite": ["db"]},
            "routes": [
                {"id": "products", "method": "GET", "path": "/shop/products", "access": "public", "mount": "root"},
                {"id": "create-order", "method": "POST", "path": "/shop/orders", "access": "public", "mount": "root"},
                {"id": "patch-order", "method": "PATCH", "path": "/shop/orders/:id", "access": "public", "mount": "root"},
                {"id": "del-order", "method": "DELETE", "path": "/shop/orders/:id", "access": "public", "mount": "root"},
                {"id": "go", "method": "GET", "path": "/shop/go", "access": "public", "mount": "root"},
            ],
        },
        indent=2,
    )


def mini_shop_js(ver_tag: str) -> str:
    return f"""
function ensureSchema() {{
  od.db.exec("CREATE TABLE IF NOT EXISTS orders (id INTEGER PRIMARY KEY AUTOINCREMENT, item TEXT NOT NULL, qty INTEGER NOT NULL, status TEXT NOT NULL)");
}}

od.addRoute("create-order", (env) => {{
  ensureSchema();
  const req = env.payload || {{}};
  const body = req.body || {{}};
  const item = String(body.item || "Item");
  const qty = Number(body.qty || 1);
  const res = od.db.exec("INSERT INTO orders (item, qty, status) VALUES (?1, ?2, 'new')", [item, qty]);
  const hmac = od.crypto.hmacSha256("shop-secret", res.last_insert_rowid + ":" + item);
  return {{
    status: 201,
    cookies: [{{ name: "shop_order", value: String(res.last_insert_rowid), path: "/", httpOnly: true, sameSite: "Lax" }}],
    json: {{ ver: "{ver_tag}", id: res.last_insert_rowid, hmac }}
  }};
}});

od.addRoute("products", () => {{
  const res = od.db.query("SELECT id, item, qty, status FROM orders ORDER BY id ASC");
  return {{ json: {{ ver: "{ver_tag}", rows: res.rows }} }};
}});

od.addRoute("patch-order", (env) => {{
  const req = env.payload || {{}};
  const status = String((req.body && req.body.status) || "paid");
  const res = od.db.exec("UPDATE orders SET status = ?1 WHERE id = ?2", [status, Number(req.params.id)]);
  return {{ json: {{ updated: res.rows_affected, id: Number(req.params.id) }} }};
}});

od.addRoute("del-order", (env) => {{
  const req = env.payload || {{}};
  const res = od.db.exec("DELETE FROM orders WHERE id = ?1", [Number(req.params.id)]);
  return {{ json: {{ deleted: res.rows_affected }} }};
}});

od.addRoute("go", () => ({{ status: 302, redirect: "/shop/products" }}));
""".strip()


def save_editor_file(page, slug: str, rel_path: str, content: str) -> None:
    btn = page.get_by_test_id(f"plugin-file-{rel_path}")
    expect(btn).to_be_enabled(timeout=15000)
    status_bar = page.get_by_test_id("theme-editor-status-bar")
    expect(status_bar).to_be_visible(timeout=15000)
    if rel_path not in status_bar.inner_text():
        with page.expect_response(
            lambda r: r.url.endswith(f"/api/admin/plugins/{slug}/files/{rel_path}") and r.request.method == "GET"
        ):
            btn.click()
        expect(status_bar).to_contain_text(rel_path, timeout=15000)
    textarea = page.get_by_test_id("theme-editor-textarea")
    expect(textarea).to_be_editable(timeout=15000)
    textarea.fill(content)
    save_btn = page.get_by_test_id("plugin-editor-save-btn")
    expect(save_btn).to_be_enabled(timeout=15000)
    with page.expect_response(
        lambda r: r.url.endswith(f"/api/admin/plugins/{slug}/files/{rel_path}") and r.request.method == "PUT"
    ) as resp_info:
        save_btn.click()
    assert resp_info.value.status == 200, f"Save {rel_path} failed: {resp_info.value.text()}"


def run_suite(binary: pathlib.Path) -> dict:
    assert binary.exists(), f"Missing binary at {binary}"
    tmpdir = pathlib.Path(tempfile.mkdtemp(prefix="od-plugin-p2-e2e-")).resolve()
    proc = None
    checks: dict[str, str] = {}
    try:
        site_root = tmpdir / "site"
        site_root.mkdir(parents=True, exist_ok=True)
        proc, base = launch_server(binary, site_root)
        port = int(base.rsplit(":", 1)[1])
        assert port != 18964, "Refusing to use reserved demo port 18964"

        with sync_playwright() as p:
            browser = p.chromium.launch(headless=True)
            ctx = browser.new_context(viewport={"width": 1440, "height": 960})
            page = ctx.new_page()
            page_errors: list[str] = []
            page.on("pageerror", lambda err: page_errors.append(str(err)))

            api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Plugin-Admin-123!"}, expected=201)
            admin_login(ctx, base, "admin", "Plugin-Admin-123!", cms_locale="en")

            # 1. Create folder plugin mini-shop from Admin Plugins UI -> opens Code Editor
            page.goto(f"{base}/admin/#/plugins", wait_until="domcontentloaded")
            page.get_by_test_id("new-plugin-btn").click()
            expect(page.get_by_test_id("create-plugin-form")).to_be_visible(timeout=15000)
            page.get_by_test_id("new-plugin-slug").fill("mini-shop")
            page.get_by_test_id("new-plugin-name").fill("Mini Shop")
            page.get_by_test_id("new-plugin-description").fill("E2E open mini shop")
            page.get_by_test_id("create-plugin-submit-btn").click()
            expect(page.get_by_test_id("plugin-code-editor-page")).to_be_visible(timeout=15000)

            # 2. Edit manifest.json and plugin.js, Validate & Reload
            save_editor_file(page, "mini-shop", "manifest.json", mini_shop_manifest())
            save_editor_file(page, "mini-shop", "plugin.js", mini_shop_js("v1"))
            with page.expect_response(
                lambda r: r.url.endswith("/api/admin/plugins/mini-shop/validate") and r.request.method == "POST"
            ) as val_info:
                page.get_by_test_id("plugin-editor-validate-btn").click()
            assert val_info.value.status == 200
            assert val_info.value.json().get("valid") is True
            with page.expect_response(
                lambda r: r.url.endswith("/api/admin/plugins/mini-shop/reload") and r.request.method == "POST"
            ) as rel_info:
                page.get_by_test_id("plugin-editor-reload-btn").click()
            assert rel_info.value.status == 200
            checks["ui_scaffold_edit_validate_reload"] = "PASS"

            # 3. Enable mini-shop from Plugins UI
            page.goto(f"{base}/admin/#/plugins", wait_until="domcontentloaded")
            card = page.locator('[data-plugin-id="mini-shop"]')
            expect(card).to_be_visible(timeout=15000)
            card.get_by_role("button", name=re.compile(r"Enable", re.I)).click()
            confirm_dialog(page)
            expect(card.get_by_role("button", name=re.compile(r"Disable", re.I))).to_be_visible(timeout=15000)
            checks["ui_enable_plugin"] = "PASS"

            # 4. Exercise live root routes: POST + od.db + Set-Cookie + HMAC, GET, PATCH, DELETE, 302
            create_r = ctx.request.post(
                f"{base}/shop/orders",
                headers={"Origin": base, "Content-Type": "application/json"},
                data=json.dumps({"item": "Keyboard", "qty": 2}),
            )
            assert create_r.status == 201, create_r.text()
            create_j = create_r.json()
            assert create_j["ver"] == "v1"
            assert len(create_j["hmac"]) == 64
            set_cookie = create_r.headers.get("set-cookie", "")
            assert f"shop_order={create_j['id']}" in set_cookie, set_cookie
            plugin_db = site_root / "database" / "plugins" / "mini-shop.db"
            assert plugin_db.is_file(), f"Missing isolated SQLite DB at {plugin_db}"

            prods = ctx.request.get(f"{base}/shop/products").json()
            assert prods["ver"] == "v1" and len(prods["rows"]) == 1 and prods["rows"][0]["status"] == "new", prods

            patch_r = ctx.request.fetch(
                f"{base}/shop/orders/{create_j['id']}",
                method="PATCH",
                headers={"Origin": base, "Content-Type": "application/json"},
                data=json.dumps({"status": "paid"}),
            )
            assert patch_r.status == 200 and patch_r.json()["updated"] == 1
            prods2 = ctx.request.get(f"{base}/shop/products").json()
            assert prods2["rows"][0]["status"] == "paid", prods2

            del_r = ctx.request.fetch(
                f"{base}/shop/orders/{create_j['id']}",
                method="DELETE",
                headers={"Origin": base},
            )
            assert del_r.status == 200 and del_r.json()["deleted"] == 1
            prods3 = ctx.request.get(f"{base}/shop/products").json()
            assert prods3["rows"] == [], prods3

            redir_status, redir_loc = http_get_no_redirect(f"{base}/shop/go")
            assert redir_status == 302 and redir_loc == "/shop/products", (redir_status, redir_loc)
            checks["root_routes_db_crypto_cookie_redirect"] = "PASS"

            # 5. Live-edit in Code Editor + Reload -> instant v2 output without restart
            page.goto(f"{base}/admin/#/plugins/mini-shop/code", wait_until="domcontentloaded")
            expect(page.get_by_test_id("plugin-code-editor-page")).to_be_visible(timeout=15000)
            save_editor_file(page, "mini-shop", "plugin.js", mini_shop_js("v2"))
            with page.expect_response(
                lambda r: r.url.endswith("/api/admin/plugins/mini-shop/reload") and r.request.method == "POST"
            ) as rel2:
                page.get_by_test_id("plugin-editor-reload-btn").click()
            assert rel2.value.status == 200
            assert ctx.request.get(f"{base}/shop/products").json()["ver"] == "v2"
            checks["live_reload_warm_worker_eviction"] = "PASS"

            # 6. Disable & Delete with purge_data checked -> deletes isolated DB
            page.goto(f"{base}/admin/#/plugins", wait_until="domcontentloaded")
            card = page.locator('[data-plugin-id="mini-shop"]')
            card.get_by_role("button", name=re.compile(r"Disable", re.I)).click()
            del_btn = page.get_by_test_id("plugin-delete-btn-mini-shop")
            expect(del_btn).to_be_visible(timeout=15000)
            del_btn.click()
            dlg = page.get_by_test_id("confirm-delete-plugin")
            expect(dlg).to_be_visible(timeout=15000)
            page.get_by_test_id("plugin-delete-purge-data").check()
            page.get_by_test_id("confirm-delete-plugin-confirm").click()
            expect(dlg).to_be_hidden(timeout=15000)
            expect(card).to_be_hidden(timeout=15000)
            assert not plugin_db.exists(), f"Isolated DB still present after purge_data delete: {plugin_db}"
            checks["ui_delete_with_purge_data"] = "PASS"

            assert not page_errors, f"Unexpected browser page errors: {page_errors}"
            browser.close()
        return {"ok": True, "checks": checks}
    finally:
        if proc is not None:
            stop_server(proc)
        shutil.rmtree(tmpdir, ignore_errors=True)


def main() -> int:
    parser = argparse.ArgumentParser(description="Package 2 Chrome Playwright E2E checks.")
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BINARY)
    args = parser.parse_args()
    result = run_suite(args.binary)
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
