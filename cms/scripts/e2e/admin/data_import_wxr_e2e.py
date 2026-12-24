#!/usr/bin/env python3
"""Playwright Chrome E2E acceptance suite for Data Import Wave 1 (WordPress WXR)."""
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
import sqlite3
import subprocess
import tempfile
import threading
import urllib.parse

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


def start_mock_wp_media_server(png_bytes: bytes) -> tuple[ThreadingHTTPServer, int, threading.Thread]:
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            if self.path == "/wp-content/uploads/hero.png":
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


def build_sample_wxr(wp_origin: str) -> str:
    return f"""<?xml version="1.0" encoding="UTF-8" ?>
<rss version="2.0"
  xmlns:excerpt="http://wordpress.org/export/1.2/excerpt/"
  xmlns:content="http://purl.org/rss/1.0/modules/content/"
  xmlns:dc="http://purl.org/dc/elements/1.1/"
  xmlns:wp="http://wordpress.org/export/1.2/">
  <channel>
    <title>Legacy WordPress Blog</title>
    <link>{wp_origin}</link>
    <language>en-US</language>
    <wp:wxr_version>1.2</wp:wxr_version>
    <wp:base_site_url>{wp_origin}</wp:base_site_url>
    <wp:base_blog_url>{wp_origin}</wp:base_blog_url>
    <wp:category>
      <wp:term_id>11</wp:term_id>
      <wp:category_nicename>migration-news</wp:category_nicename>
      <wp:cat_name><![CDATA[Migration News]]></wp:cat_name>
    </wp:category>
    <wp:tag>
      <wp:term_id>12</wp:term_id>
      <wp:tag_slug>release</wp:tag_slug>
      <wp:tag_name><![CDATA[Release]]></wp:tag_name>
    </wp:tag>
    <item>
      <title>Hero Image</title>
      <wp:post_id>50</wp:post_id>
      <wp:post_type>attachment</wp:post_type>
      <wp:status>inherit</wp:status>
      <wp:attachment_url>{wp_origin}/wp-content/uploads/hero.png</wp:attachment_url>
    </item>
    <item>
      <title>Migrated E2E Post</title>
      <link>{wp_origin}/blog/2025/migrated-post</link>
      <content:encoded><![CDATA[<p>Hello OpenDash</p><p><img src="{wp_origin}/wp-content/uploads/hero.png" alt="Hero"/></p>]]></content:encoded>
      <excerpt:encoded><![CDATA[Short excerpt]]></excerpt:encoded>
      <wp:post_id>101</wp:post_id>
      <wp:post_name>migrated-post</wp:post_name>
      <wp:post_type>post</wp:post_type>
      <wp:status>publish</wp:status>
      <wp:post_date_gmt>2025-11-15 08:30:00</wp:post_date_gmt>
      <category domain="category" nicename="migration-news"><![CDATA[Migration News]]></category>
      <category domain="post_tag" nicename="release"><![CDATA[Release]]></category>
      <wp:postmeta>
        <wp:meta_key>_thumbnail_id</wp:meta_key>
        <wp:meta_value><![CDATA[50]]></wp:meta_value>
      </wp:postmeta>
      <wp:postmeta>
        <wp:meta_key>_yoast_wpseo_title</wp:meta_key>
        <wp:meta_value><![CDATA[Migrated E2E SEO Title]]></wp:meta_value>
      </wp:postmeta>
      <wp:postmeta>
        <wp:meta_key>_yoast_wpseo_metadesc</wp:meta_key>
        <wp:meta_value><![CDATA[Migrated E2E Meta Description]]></wp:meta_value>
      </wp:postmeta>
    </item>
    <item>
      <title>Contact Us Migrated</title>
      <link>{wp_origin}/company/contact-us</link>
      <content:encoded><![CDATA[<p>Reach our migrated team</p>]]></content:encoded>
      <wp:post_id>102</wp:post_id>
      <wp:post_name>contact-us</wp:post_name>
      <wp:post_type>page</wp:post_type>
      <wp:status>publish</wp:status>
    </item>
    <item>
      <title>Ignored Portfolio Item</title>
      <wp:post_id>103</wp:post_id>
      <wp:post_name>ignored-portfolio</wp:post_name>
      <wp:post_type>portfolio</wp:post_type>
      <wp:status>publish</wp:status>
    </item>
  </channel>
</rss>
"""


def raw_http_status(base_url: str, path: str) -> tuple[int, str | None, str]:
    parsed = urllib.parse.urlparse(base_url)
    conn = http.client.HTTPConnection(parsed.hostname, parsed.port, timeout=10)
    try:
        conn.request("GET", path)
        resp = conn.getresponse()
        body = resp.read().decode("utf-8", errors="replace")
        return resp.status, resp.getheader("Location"), body
    finally:
        conn.close()


def run(binary: pathlib.Path, artifacts: pathlib.Path) -> None:
    artifacts.mkdir(parents=True, exist_ok=True)
    checks: dict[str, str] = {}
    wp_srv, wp_port, wp_thread = start_mock_wp_media_server(make_png(16, 16))
    try:
        with tempfile.TemporaryDirectory(prefix="od-import-e2e-") as tmp:
            tmp_path = pathlib.Path(tmp).resolve()
            root = tmp_path / "site"
            for sub in ("database", "themes", "uploads", "plugins", "runtime"):
                (root / sub).mkdir(parents=True, exist_ok=True)
            wxr_path = tmp_path / "legacy-blog-export.xml"
            wxr_path.write_text(build_sample_wxr(f"http://127.0.0.1:{wp_port}"), encoding="utf-8")

            proc, base = launch_import_server(binary, root)
            try:
                with managed_playwright() as pw:
                    browser = launch_chrome_or_chromium(pw)
                    try:
                        errors: list[str] = []
                        ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                        page = ctx.new_page()
                        page.on("pageerror", lambda err: errors.append(str(err)))

                        admin_pw = "DataImport-E2E-Pass-12345!"
                        api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": admin_pw}, expected=201)
                        admin_login(ctx, base, "admin", admin_pw, cms_locale="en")

                        try:
                            page.goto(base + "/admin/#/tools/import", wait_until="networkidle")
                            expect(page.get_by_test_id("data-import-panel")).to_be_visible()
                            page.get_by_test_id("data-import-file-input").set_input_files(str(wxr_path))

                            preflight = page.get_by_test_id("data-import-preflight-panel")
                            expect(preflight).to_be_visible(timeout=15000)
                            expect(preflight).to_contain_text("Legacy WordPress Blog")
                            expect(preflight).to_contain_text("portfolio (1)")
                            checks["preflight_rendered"] = "PASS"

                            page.get_by_test_id("data-import-start-btn").click()
                            expect(page.get_by_test_id("data-import-panel")).to_contain_text(
                                "WordPress import finished successfully.",
                                timeout=20000,
                            )
                            expect(page.get_by_test_id("data-import-history-table")).to_contain_text("Succeeded")
                            checks["import_succeeded_via_ui"] = "PASS"

                            status, _, post_html = raw_http_status(base, "/migrated-post")
                            assert status == 200, f"expected 200 for /migrated-post, got {status}"
                            assert "Migrated E2E SEO Title" in post_html
                            assert "Migrated E2E Meta Description" in post_html
                            assert "/uploads/" in post_html
                            assert "wp-content/uploads" not in post_html
                            checks["public_post_seo_and_sideload"] = "PASS"

                            r_status, r_location, _ = raw_http_status(base, "/company/contact-us")
                            assert r_status == 301, f"expected 301 redirect, got {r_status}"
                            assert r_location and r_location.endswith("/contact-us"), r_location
                            c_status, _, c_html = raw_http_status(base, "/contact-us")
                            assert c_status == 200 and "Reach our migrated team" in c_html
                            checks["redirect_301_verified"] = "PASS"

                            page.locator("[data-testid^='data-import-rollback-btn-']").first.click()
                            expect(page.get_by_test_id("data-import-rollback-modal")).to_be_visible()
                            page.get_by_test_id("data-import-rollback-confirm-btn").click()
                            expect(page.get_by_test_id("data-import-history-table")).to_contain_text(
                                "Rolled back",
                                timeout=15000,
                            )
                            checks["rollback_via_ui"] = "PASS"

                            after_post, _, _ = raw_http_status(base, "/migrated-post")
                            after_redir, _, _ = raw_http_status(base, "/company/contact-us")
                            assert after_post == 404, f"expected 404 after rollback, got {after_post}"
                            assert after_redir == 404, f"expected 404 redirect after rollback, got {after_redir}"

                            conn = sqlite3.connect(root / "database/opendash.sqlite")
                            try:
                                manual_left = conn.execute("SELECT COUNT(*) FROM manual_redirects").fetchone()[0]
                                canonical_left = conn.execute(
                                    "SELECT COUNT(*) FROM permalink_route_redirects WHERE origin = 'canonical'"
                                ).fetchone()[0]
                                entries_left = conn.execute(
                                    "SELECT COUNT(*) FROM content_entries WHERE slug = 'migrated-post'"
                                ).fetchone()[0]
                                assert manual_left == 0, f"expected 0 manual redirects, got {manual_left}"
                                assert canonical_left == 0, f"expected 0 canonical tombstones, got {canonical_left}"
                                assert entries_left == 0, f"expected 0 migrated entries, got {entries_left}"
                            finally:
                                conn.close()
                            checks["post_rollback_zero_tombstones"] = "PASS"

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
        wp_srv.shutdown()
        wp_srv.server_close()
        wp_thread.join(timeout=2)

    (artifacts / "summary.json").write_text(json.dumps(checks, ensure_ascii=False, indent=2))
    print(json.dumps(checks, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, default=pathlib.Path("cms/target/debug/opendash"))
    parser.add_argument("--artifact-dir", type=pathlib.Path, default=pathlib.Path("/tmp/data-import-wxr-e2e"))
    args = parser.parse_args()
    run(args.binary.resolve(), args.artifact_dir.resolve())
