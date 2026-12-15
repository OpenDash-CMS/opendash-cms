#!/usr/bin/env python3
"""Chrome Playwright E2E for Package 3 (Customers, 3-Tier Plugin Templates, Admin Pages, Metabox)."""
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
import sys
import tempfile

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import (  # noqa: E402
    admin_login,
    api_json,
    launch_server,
    stop_server,
)

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
DEFAULT_BINARY = REPO_ROOT / "cms" / "target" / "debug" / "opendash"


def mini_shop_manifest() -> str:
    return json.dumps({
        "id": "mini-shop",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": "0.1.1",
        "name": "Mini Shop",
        "description": "E2E package 3 storefront plugin",
        "entrypoint": "plugin.js",
        "permissions": {
            "sqlite": ["db"],
            "customer_read": True,
            "customer_write": True,
        },
        "declarations": {
            "content_types": [{"key": "product", "label": "Product"}],
        },
        "routes": [
            {"id": "shop-home", "method": "GET", "path": "/shop", "access": "public", "mount": "root"},
            {"id": "orders-ui", "method": "GET", "path": "/orders-ui", "access": "admin", "mount": "scoped"},
            {"id": "orders-ping", "method": "POST", "path": "/orders-ping", "access": "admin", "mount": "scoped"},
            {"id": "ui-schema", "method": "GET", "path": "/ui-schema", "access": "session", "mount": "scoped"},
            {"id": "pricing-check", "method": "GET", "path": "/pricing-check", "access": "admin", "mount": "scoped", "capabilities": ["db_read"]},
        ],
        "actions": [
            {"id": "save-pricing", "title": "Save Pricing", "required_role": "editor", "capabilities": ["db_read", "db_write", "db_migrate"]},
        ],
        "admin_extensions": {
            "schema_version": 1,
            "admin_pages": [
                {
                    "local_key": "orders",
                    "title": "Orders Manager",
                    "menu_label": "Orders",
                    "parent_menu": "top_level",
                    "order": 10,
                    "required_role": "admin",
                    "render_mode": "iframe",
                    "route_id": "orders-ui",
                },
                {
                    "local_key": "overview",
                    "title": "Shop Overview",
                    "menu_label": "Overview",
                    "parent_menu": "plugin:orders",
                    "order": 20,
                    "required_role": "editor",
                    "render_mode": "declarative",
                    "route_id": "ui-schema",
                },
            ],
        },
        "editor_panels": [
            {
                "local_key": "product_pricing",
                "title": "Product Pricing",
                "mode": "metabox",
                "save_action_id": "save-pricing",
                "fields": [
                    {"key": "price", "label": "Price", "field_type": "number", "required": True},
                    {"key": "sku", "label": "SKU", "field_type": "text"},
                ],
                "applies_to": ["product"],
                "default_region": "main_primary",
                "allowed_regions": ["main_primary", "sidebar"],
                "default_order": 40,
                "min_view_role": "editor",
                "min_edit_role": "editor",
            }
        ],
    }, indent=2)


def mini_shop_js() -> str:
    return """
od.addRoute("shop-home", () => ({
  template: "shop-home.html",
  data: { heading: "Mini Shop" },
  layout: "theme",
  title: "Mini Shop"
}));

od.addRoute("orders-ui", () => ({
  content_type: "text/html",
  layout: "standalone",
  title: "Orders UI",
  body: `<div style="padding:12px;font-family:sans-serif">
    <button id="ping-btn" type="button">Ping Server</button>
    <p id="ping-result">idle</p>
    <script>
      document.getElementById("ping-btn").addEventListener("click", async () => {
        const res = await fetch(window.__OD_ADMIN__.apiBase + "/orders-ping", {
          method: "POST",
          headers: {
            "Content-Type": "application/json",
            "X-CSRF-Token": window.__OD_ADMIN__.csrfToken
          },
          body: JSON.stringify({ from: "iframe" })
        });
        const j = await res.json();
        document.getElementById("ping-result").textContent = j.pong || ("err:" + res.status);
      });
    </script>
  </div>`
}));

od.addRoute("orders-ping", () => ({ json: { ok: true, pong: "pong-ok" } }));

od.addRoute("ui-schema", () => ({
  json: {
    plugin_id: "mini-shop",
    schema_version: 1,
    screens: [{
      id: "overview",
      title: "Shop Overview Screen",
      nodes: [{ kind: "list", id: "metrics", label: "Active Storefront Metrics" }]
    }]
  }
}));

od.addRoute("pricing-check", (env) => {
  const eid = Number(env.payload.query.entry_id || 0);
  const row = od.db.queryOne("SELECT entry_id, price, sku FROM product_pricing WHERE entry_id = ?1", [eid]);
  return { json: { item: row } };
});

od.addAction("save-pricing", (env) => {
  const p = env.payload || {};
  const d = p.data || {};
  od.db.exec("CREATE TABLE IF NOT EXISTS product_pricing (entry_id INTEGER PRIMARY KEY, price REAL, sku TEXT)");
  od.db.exec(
    "INSERT OR REPLACE INTO product_pricing (entry_id, price, sku) VALUES (?1, ?2, ?3)",
    [Number(p.entry_id), Number(d.price || 0), String(d.sku || "")]
  );
  return { saved: true };
});
"""


def run_suite(binary: pathlib.Path) -> dict:
    assert binary.exists(), f"Missing binary at {binary}"
    tmpdir = pathlib.Path(tempfile.mkdtemp(prefix="od-plugin-p3-e2e-")).resolve()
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
            admin_ctx = browser.new_context(viewport={"width": 1440, "height": 960})
            page = admin_ctx.new_page()
            page_errors: list[str] = []
            console_errors: list[str] = []
            page.on("pageerror", lambda err: page_errors.append(str(err)))
            page.on("console", lambda msg: console_errors.append(msg.text) if msg.type == "error" else None)

            api_json(admin_ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Plugin-Admin-123!"}, expected=201)
            csrf = admin_login(admin_ctx, base, "admin", "Plugin-Admin-123!", cms_locale="en")
            pub_old = api_json(admin_ctx, "GET", base, "/api/admin/settings/public")
            api_json(
                admin_ctx, "PUT", base, "/api/admin/settings/public",
                {"public_origin": base, "content_language": pub_old["content_language"], "indexing_enabled": True},
                csrf=csrf, extra={"If-Match": f'"v{pub_old["version"]}"'},
            )
            dev_tok = api_json(
                admin_ctx, "POST", base, "/api/admin/tokens",
                {"name": "p3-e2e-dev", "preset": "theme_developer", "expires_days": 1}, csrf=csrf, expected=201,
            )["token"]

            # 1. Create & enable mini-shop plugin
            api_json(admin_ctx, "POST", base, "/api/admin/plugins/create", {"slug": "mini-shop", "name": "Mini Shop"}, csrf=csrf, expected=201)
            api_json(
                admin_ctx, "POST", base, "/api/admin/plugins/mini-shop/files/batch",
                {
                    "files": [
                        {"path": "manifest.json", "content": mini_shop_manifest()},
                        {"path": "plugin.js", "content": mini_shop_js()},
                        {
                            "path": "templates/shop-home.html",
                            "content": '<section id="shop-tpl" data-tier="plugin-default"><h1>{{ data.heading }}</h1><p id="shop-user">{% if od_customer() %}Customer:{{ od_customer().display_name }}{% else %}Guest{% endif %}</p></section>',
                        },
                    ]
                },
                csrf=csrf,
            )
            api_json(admin_ctx, "POST", base, "/api/admin/plugins/mini-shop/enable", None, csrf=csrf)
            checks["plugin_install_and_enable"] = "PASS"

            # 2. Storefront customer isolation + plugin default template
            cust_ctx = browser.new_context(viewport={"width": 1280, "height": 800})
            cust_page = cust_ctx.new_page()
            cust_errors: list[str] = []
            cust_page.on("pageerror", lambda err: cust_errors.append(str(err)))
            cust_page.goto(f"{base}/shop", wait_until="domcontentloaded")
            expect(cust_page.locator("#shop-tpl")).to_contain_text("Mini Shop", timeout=15000)
            expect(cust_page.locator("#shop-user")).to_have_text("Guest", timeout=15000)

            reg = cust_ctx.request.post(
                f"{base}/api/customer/register",
                headers={"Origin": base, "Content-Type": "application/json"},
                data=json.dumps({"email": "alice@example.com", "password": "Customer-Pass-2026!", "display_name": "Alice Shopper"}),
            )
            assert reg.status == 201, reg.text()
            assert cust_ctx.request.get(f"{base}/api/admin/dashboard").status == 401
            cust_page.reload(wait_until="domcontentloaded")
            expect(cust_page.locator("#shop-user")).to_have_text("Customer:Alice Shopper", timeout=15000)
            checks["customer_auth_isolation_and_storefront"] = "PASS"

            # 3. Theme override wins on /shop
            fork_r = admin_ctx.request.post(
                f"{base}/api/v1/themes/opendash-starter/fork",
                headers={"Authorization": f"Bearer {dev_tok}", "Content-Type": "application/json"},
                data=json.dumps({"new_slug": "shop-theme", "name": "Shop Theme"}),
            )
            assert fork_r.status == 201, fork_r.text()
            themes = api_json(admin_ctx, "GET", base, "/api/admin/themes")
            sel_ver = themes["active"]["selection_version"]
            api_json(
                admin_ctx, "PUT", base, "/api/admin/themes/active",
                {"theme_id": "shop-theme"}, csrf=csrf, extra={"If-Match": f'"theme-selection-{sel_ver}"'},
            )
            api_json(
                admin_ctx, "PUT", base, "/api/admin/themes/shop-theme/files/templates/plugins/mini-shop/shop-home.html",
                {"content": '<section id="shop-tpl" data-tier="theme-override"><h2>THEME OVERRIDE: {{ data.heading }}</h2></section>'},
                csrf=csrf, extra={"If-None-Match": "*"}, expected=201,
            )
            cust_page.reload(wait_until="domcontentloaded")
            expect(cust_page.locator("#shop-tpl")).to_contain_text("THEME OVERRIDE: Mini Shop", timeout=15000)
            cust_ctx.close()
            assert not cust_errors, f"Customer page errors: {cust_errors}"
            checks["theme_template_override"] = "PASS"

            # 4. Admin sidebar -> Iframe page (__OD_ADMIN__ CSRF POST) & Declarative page
            page.goto(f"{base}/admin/#/dashboard", wait_until="domcontentloaded")
            sidebar_link = page.locator('a[href="#/plugin-pages/mini-shop/orders"]').first
            expect(sidebar_link).to_be_visible(timeout=15000)
            sidebar_link.click()
            frame_loc = page.get_by_test_id("plugin-page-iframe-mini-shop-orders")
            expect(frame_loc).to_be_visible(timeout=15000)
            iframe = page.frame_locator('[data-testid="plugin-page-iframe-mini-shop-orders"]')
            iframe.locator("#ping-btn").click()
            expect(iframe.locator("#ping-result")).to_have_text("pong-ok", timeout=15000)
            checks["admin_sidebar_and_iframe_page"] = "PASS"

            page.goto(f"{base}/admin/#/plugin-pages/mini-shop/overview", wait_until="domcontentloaded")
            decl_wrap = page.get_by_test_id("plugin-page-declarative-mini-shop-overview")
            expect(decl_wrap).to_be_visible(timeout=15000)
            expect(decl_wrap).to_contain_text("Active Storefront Metrics", timeout=15000)
            checks["admin_declarative_plugin_page"] = "PASS"

            # 5. CPT product editor metabox create -> /edit -> od.db persistence -> reload
            page.goto(f"{base}/admin/#/cpt/product/new", wait_until="domcontentloaded")
            expect(page.locator("#entry-title-input")).to_be_visible(timeout=15000)
            page.locator("#entry-title-input").fill("Pro Coffee")
            price_input = page.get_by_test_id("metabox-field-plugin:mini-shop:product_pricing-price")
            sku_input = page.get_by_test_id("metabox-field-plugin:mini-shop:product_pricing-sku")
            expect(price_input).to_be_visible(timeout=15000)
            price_input.fill("49")
            sku_input.fill("COF-01")
            page.get_by_test_id("publish-box-primary-action").click()

            page.wait_for_url(re.compile(r".*#/cpt/product/\d+/edit"), timeout=15000)
            m = re.search(r"#/cpt/product/(\d+)/edit", page.url)
            assert m, f"Expected edit URL after create, got {page.url}"
            entry_id = m.group(1)

            stored = api_json(admin_ctx, "GET", base, f"/api/p/mini-shop/pricing-check?entry_id={entry_id}")
            assert stored["item"]["price"] == 49, stored
            assert stored["item"]["sku"] == "COF-01", stored

            page.reload(wait_until="domcontentloaded")
            expect(page.locator("#entry-title-input")).to_have_value("Pro Coffee", timeout=15000)
            checks["cpt_metabox_create_handoff_and_db_save"] = "PASS"

            assert not page_errors, f"Unexpected admin page errors: {page_errors}"
            assert not console_errors, f"Unexpected admin console errors: {console_errors}"
            browser.close()
        return {"ok": True, "checks": checks}
    finally:
        if proc is not None:
            stop_server(proc)
        shutil.rmtree(tmpdir, ignore_errors=True)


def main() -> int:
    parser = argparse.ArgumentParser(description="Package 3 Chrome Playwright E2E checks.")
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BINARY)
    args = parser.parse_args()
    result = run_suite(args.binary)
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
