#!/usr/bin/env python3
"""Playwright Chrome E2E acceptance suite for Data Import Wave 2 (WooCommerce CSV & Shopee XLSX)."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import http.client
import json
import os
import pathlib
import subprocess
import tempfile
import threading
import urllib.parse
import zipfile

from playwright.sync_api import expect
from e2e_helpers import (
    admin_login,
    api_json,
    free_port,
    launch_chrome_or_chromium,
    make_png,
    managed_playwright,
    stop_server,
    wait_for_health,
)


def start_mock_cdn_server(png_bytes: bytes) -> tuple[ThreadingHTTPServer, int, threading.Thread]:
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            if self.path in (
                "/media/woo-hero.png",
                "/media/shopee-hero.png",
                "/media/shopify-hero.png",
                "/media/shopify-gallery.png",
            ):
                self.send_response(200)
                self.send_header("Content-Type", "image/png")
                self.send_header("Content-Length", str(len(png_bytes)))
                self.end_headers()
                self.wfile.write(png_bytes)
                return
            self.send_response(404)
            self.end_headers()

        def log_message(self, format: str, *args) -> None:
            return

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server, port, thread


def launch_import_server(binary: pathlib.Path, root: pathlib.Path) -> tuple[subprocess.Popen, str]:
    root = root.resolve()
    port = free_port()
    base = f"http://127.0.0.1:{port}"
    env = os.environ.copy()
    env["OPENDASH_SITE_ROOT"] = str(root)
    env["OPENDASH_DB_PATH"] = str(root / "database/opendash.sqlite")
    env["OPENDASH_PORT"] = str(port)
    env["OPENDASH_IMPORT_ALLOW_LOOPBACK"] = "1"
    env.pop("OPENDASH_PUBLIC_ORIGIN", None)
    proc = subprocess.Popen([str(binary)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        wait_for_health(base, proc)
    except BaseException:
        stop_server(proc)
        raise
    return proc, base


def build_woocommerce_csv(cdn_origin: str) -> str:
    img = f"{cdn_origin}/media/woo-hero.png"
    return (
        "ID,Type,SKU,Name,Published,Short description,Description,Regular price,Sale price,Stock,Categories,Tags,Images,Parent,Position,Attribute 1 name,Attribute 1 value(s)\n"
        f'10,variable,WOO-E2E,Woo E2E Tee,1,Short line,<p>Body line</p>,,, ,Clothing > Tees,summer,{img},,,Size,"S, M"\n'
        "11,variation,WOO-E2E-S,Woo E2E Tee S,1,,,200000,180000,6,,,,10,1,Size,S\n"
        "12,variation,WOO-E2E-M,Woo E2E Tee M,1,,,220000,,10,,,,10,2,Size,M\n"
    )


def build_shopify_csv(cdn_origin: str) -> str:
    hero = f"{cdn_origin}/media/shopify-hero.png"
    gal = f"{cdn_origin}/media/shopify-gallery.png"
    return (
        "Handle,Title,Body (HTML),Product Category,Type,Tags,Published,Status,Gift Card,Option1 Name,Option1 Value,Variant SKU,Variant Grams,Variant Inventory Tracker,Variant Inventory Qty,Variant Price,Image Src,Image Position\n"
        f"shopify-e2e-hoodie,Shopify E2E Hoodie,<p>Fleece body</p>,Apparel > Hoodies,Hoodies,winter,TRUE,active,FALSE,Size,S,SHP-E2E-S,400,shopify,6,199000,{hero},1\n"
        "shopify-e2e-hoodie,,,,,,,,,,M,SHP-E2E-M,420,shopify,4,219000,,\n"
        f"shopify-e2e-hoodie,,,,,,,,,,,,,,,,{gal},2\n"
        f"shopify-e2e-mug,Shopify E2E Mug,<p>Ceramic</p>,Home > Kitchen,,mug,TRUE,active,FALSE,Title,Default Title,SHP-E2E-MUG,250,shopify,10,99000,{hero},1\n"
    )


def write_shopee_xlsx(dest: pathlib.Path, cdn_origin: str) -> None:
    img = f"{cdn_origin}/media/shopee-hero.png"
    wb = (
        '<?xml version="1.0" encoding="UTF-8"?>'
        '<workbook xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
        '<sheets><sheet name="Instructions" sheetId="1" r:id="rId1"/>'
        '<sheet name="Template" sheetId="2" r:id="rId2"/></sheets></workbook>'
    )
    rels = (
        '<?xml version="1.0" encoding="UTF-8"?><Relationships>'
        '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>'
        '<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/>'
        "</Relationships>"
    )
    s1 = '<?xml version="1.0" encoding="UTF-8"?><worksheet><sheetData><row r="1"><c t="inlineStr"><is><t>Guide sheet</t></is></c></row></sheetData></worksheet>'
    s2 = (
        '<?xml version="1.0" encoding="UTF-8"?><worksheet><sheetData>'
        '<row r="1"><c t="inlineStr"><is><t>et_title_product_id</t></is></c><c t="inlineStr"><is><t>ps_product_name</t></is></c><c t="inlineStr"><is><t>et_title_variation_name</t></is></c><c t="inlineStr"><is><t>ps_sku_short</t></is></c><c t="inlineStr"><is><t>ps_price</t></is></c><c t="inlineStr"><is><t>ps_stock</t></is></c><c t="inlineStr"><is><t>ps_item_cover_image</t></is></c></row>'
        f'<row r="2"><c><v>5001.0</v></c><c t="inlineStr"><is><t>Shopee E2E Bag</t></is></c><c t="inlineStr"><is><t>Black</t></is></c><c t="inlineStr"><is><t>SHP-E2E-B</t></is></c><c><v>199000.0</v></c><c><v>7</v></c><c t="inlineStr"><is><t>{img}</t></is></c></row>'
        f'<row r="3"><c><v>5001.0</v></c><c t="inlineStr"><is><t>Shopee E2E Bag</t></is></c><c t="inlineStr"><is><t>White</t></is></c><c t="inlineStr"><is><t>SHP-E2E-W</t></is></c><c><v>209000.0</v></c><c><v>3</v></c><c t="inlineStr"><is><t>{img}</t></is></c></row>'
        "</sheetData></worksheet>"
    )
    with zipfile.ZipFile(dest, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("xl/workbook.xml", wb)
        zf.writestr("xl/_rels/workbook.xml.rels", rels)
        zf.writestr("xl/worksheets/sheet1.xml", s1)
        zf.writestr("xl/worksheets/sheet2.xml", s2)


def raw_http_status(base_url: str, path: str) -> tuple[int, str]:
    parsed = urllib.parse.urlparse(base_url)
    conn = http.client.HTTPConnection(parsed.hostname, parsed.port, timeout=10)
    try:
        conn.request("GET", path)
        resp = conn.getresponse()
        body = resp.read().decode("utf-8", errors="replace")
        return resp.status, body
    finally:
        conn.close()


def run(binary: pathlib.Path, artifacts: pathlib.Path) -> None:
    artifacts.mkdir(parents=True, exist_ok=True)
    checks: dict[str, str] = {}
    cdn_srv, cdn_port, cdn_thread = start_mock_cdn_server(make_png(22, 16, 16))
    try:
        with tempfile.TemporaryDirectory(prefix="od-import-comm-e2e-") as tmp:
            tmp_path = pathlib.Path(tmp).resolve()
            root = tmp_path / "site"
            for sub in ("database", "themes", "uploads", "plugins", "runtime"):
                (root / sub).mkdir(parents=True, exist_ok=True)
            cdn_origin = f"http://127.0.0.1:{cdn_port}"
            wc_csv_path = tmp_path / "wc-products.csv"
            wc_csv_path.write_text(build_woocommerce_csv(cdn_origin), encoding="utf-8")
            shopee_xlsx_path = tmp_path / "shopee-mass-update.xlsx"
            write_shopee_xlsx(shopee_xlsx_path, cdn_origin)
            shopify_csv_path = tmp_path / "shopify-products.csv"
            shopify_csv_path.write_text(build_shopify_csv(cdn_origin), encoding="utf-8")

            proc, base = launch_import_server(binary, root)
            try:
                with managed_playwright() as pw:
                    browser = launch_chrome_or_chromium(pw)
                    try:
                        errors: list[str] = []
                        ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                        page = ctx.new_page()
                        page.on("pageerror", lambda err: errors.append(str(err)))

                        admin_pw = "DataImport-Comm-E2E-12345!"
                        api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": admin_pw}, expected=201)
                        csrf = admin_login(ctx, base, "admin", admin_pw, cms_locale="en")

                        try:
                            # 1. Verify Commerce-disabled warning alert appears on Commerce tabs
                            page.goto(base + "/admin/#/tools/import", wait_until="networkidle")
                            expect(page.get_by_test_id("data-import-panel")).to_be_visible()
                            page.get_by_test_id("data-import-source-tabs-woocommerce_csv").click()
                            expect(page.get_by_test_id("data-import-commerce-disabled-alert")).to_be_visible()
                            checks["commerce_disabled_banner"] = "PASS"

                            # 2. Enable Commerce and reload page
                            api_json(ctx, "POST", base, "/api/admin/commerce/toggle", {"enabled": True}, csrf=csrf)
                            page.reload(wait_until="networkidle")
                            page.get_by_test_id("data-import-source-tabs-woocommerce_csv").click()
                            expect(page.get_by_test_id("data-import-commerce-disabled-alert")).to_be_hidden()

                            # 3. WooCommerce CSV preflight -> start -> /shop & /product/woo-e2e-tee -> rollback
                            page.get_by_test_id("data-import-file-input").set_input_files(str(wc_csv_path))
                            preflight = page.get_by_test_id("data-import-preflight-panel")
                            expect(preflight).to_be_visible(timeout=15000)
                            expect(preflight).to_contain_text("Woo E2E Tee")
                            expect(preflight).to_contain_text("180.000")
                            checks["woo_preflight_ui"] = "PASS"

                            page.get_by_test_id("data-import-start-btn").click()
                            expect(page.get_by_test_id("data-import-panel")).to_contain_text(
                                "WooCommerce import finished successfully.", timeout=20000
                            )
                            expect(page.get_by_test_id("data-import-history-table")).to_contain_text("WooCommerce")
                            expect(page.get_by_test_id("data-import-history-table")).to_contain_text("Succeeded")

                            shop_st, shop_html = raw_http_status(base, "/shop")
                            assert shop_st == 200 and "Woo E2E Tee" in shop_html, (shop_st, shop_html[:300])
                            prod_st, prod_html = raw_http_status(base, "/product/woo-e2e-tee")
                            assert prod_st == 200 and "/uploads/" in prod_html, prod_st
                            checks["woo_storefront_sideload"] = "PASS"

                            page.locator("[data-testid^='data-import-rollback-btn-']").first.click()
                            expect(page.get_by_test_id("data-import-rollback-modal")).to_be_visible()
                            page.get_by_test_id("data-import-rollback-confirm-btn").click()
                            expect(page.get_by_test_id("data-import-rollback-modal")).to_be_hidden(timeout=15000)
                            expect(page.locator("[data-testid^='data-import-rollback-btn-']")).to_have_count(0, timeout=15000)
                            expect(page.get_by_test_id("data-import-history-table").locator("tbody tr").first).to_contain_text("Rolled back", timeout=15000)
                            after_woo, _ = raw_http_status(base, "/product/woo-e2e-tee")
                            assert after_woo == 404, after_woo
                            checks["woo_rollback_404"] = "PASS"

                            # 4. Shopee XLSX (multi-sheet) preflight -> start -> /product/shopee-e2e-bag -> rollback
                            page.get_by_test_id("data-import-source-tabs-shopee_export").click()
                            page.get_by_test_id("data-import-file-input").set_input_files(str(shopee_xlsx_path))
                            preflight2 = page.get_by_test_id("data-import-preflight-panel")
                            expect(preflight2).to_be_visible(timeout=15000)
                            expect(preflight2).to_contain_text("Shopee E2E Bag")
                            expect(preflight2).to_contain_text("199.000")
                            checks["shopee_xlsx_preflight_ui"] = "PASS"

                            page.get_by_test_id("data-import-start-btn").click()
                            expect(page.get_by_test_id("data-import-panel")).to_contain_text(
                                "Shopee import finished successfully.", timeout=20000
                            )
                            shp_st, shp_html = raw_http_status(base, "/product/shopee-e2e-bag")
                            assert shp_st == 200 and "/uploads/" in shp_html, shp_st
                            checks["shopee_storefront_sideload"] = "PASS"

                            page.locator("[data-testid^='data-import-rollback-btn-']").first.click()
                            expect(page.get_by_test_id("data-import-rollback-modal")).to_be_visible()
                            page.get_by_test_id("data-import-rollback-confirm-btn").click()
                            expect(page.get_by_test_id("data-import-rollback-modal")).to_be_hidden(timeout=15000)
                            expect(page.locator("[data-testid^='data-import-rollback-btn-']")).to_have_count(0, timeout=15000)
                            expect(page.get_by_test_id("data-import-history-table").locator("tbody tr").first).to_contain_text("Rolled back", timeout=15000)
                            after_shp, _ = raw_http_status(base, "/product/shopee-e2e-bag")
                            assert after_shp == 404, after_shp
                            checks["shopee_rollback_404"] = "PASS"

                            # 5. Shopify CSV preflight -> hidden weight unit -> start -> /product/shopify-e2e-hoodie -> rollback
                            page.get_by_test_id("data-import-source-tabs-shopify_csv").click()
                            page.get_by_test_id("data-import-file-input").set_input_files(str(shopify_csv_path))
                            preflight3 = page.get_by_test_id("data-import-preflight-panel")
                            expect(preflight3).to_be_visible(timeout=15000)
                            expect(preflight3).to_contain_text("Shopify E2E Hoodie")
                            expect(preflight3).to_contain_text("199.000")
                            assert page.locator("#commerce-weight-unit").count() == 0, "weight unit select should be hidden for Shopify"
                            checks["shopify_preflight_ui"] = "PASS"

                            page.get_by_test_id("data-import-start-btn").click()
                            expect(page.get_by_test_id("data-import-panel")).to_contain_text(
                                "Shopify import finished successfully.", timeout=20000
                            )
                            expect(page.get_by_test_id("data-import-history-table")).to_contain_text("Shopify")
                            sf_st, sf_html = raw_http_status(base, "/product/shopify-e2e-hoodie")
                            assert sf_st == 200 and "/uploads/" in sf_html, sf_st
                            checks["shopify_storefront_sideload"] = "PASS"

                            page.locator("[data-testid^='data-import-rollback-btn-']").first.click()
                            expect(page.get_by_test_id("data-import-rollback-modal")).to_be_visible()
                            page.get_by_test_id("data-import-rollback-confirm-btn").click()
                            expect(page.get_by_test_id("data-import-rollback-modal")).to_be_hidden(timeout=15000)
                            expect(page.locator("[data-testid^='data-import-rollback-btn-']")).to_have_count(0, timeout=15000)
                            expect(page.get_by_test_id("data-import-history-table").locator("tbody tr").first).to_contain_text("Rolled back", timeout=15000)
                            after_sf, _ = raw_http_status(base, "/product/shopify-e2e-hoodie")
                            assert after_sf == 404, after_sf
                            checks["shopify_rollback_404"] = "PASS"

                            assert not errors, f"unexpected browser page errors: {errors}"
                            checks["zero_page_errors"] = "PASS"
                        except Exception:
                            page.screenshot(path=str(artifacts / "failure.png"), full_page=True)
                            raise
                    finally:
                        browser.close()
            finally:
                stop_server(proc)
    finally:
        cdn_srv.shutdown()
        cdn_srv.server_close()
        cdn_thread.join(timeout=2)

    (artifacts / "summary.json").write_text(json.dumps(checks, ensure_ascii=False, indent=2))
    print(json.dumps(checks, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, default=pathlib.Path("cms/target/debug/opendash"))
    parser.add_argument("--artifact-dir", type=pathlib.Path, default=pathlib.Path("/tmp/data-import-commerce-e2e"))
    args = parser.parse_args()
    run(args.binary.resolve(), args.artifact_dir.resolve())
