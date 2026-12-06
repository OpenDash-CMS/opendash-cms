#!/usr/bin/env python3
"""Chrome Playwright acceptance for Cloud Template Library Phase 1 (S01-S04).

Launches an isolated ephemeral OpenDash server behind a same-origin Python
ThreadingHTTPServer proxy serving /cloud-library/v1/* static feed + proxying
to the backend, verifying public /templates, Admin #/patterns/cloud, and
Studio Explore patterns -> Cloud library -> Insert a copy.
"""

from __future__ import annotations

import argparse
import functools
import hashlib
import http.client
import http.server
import io
import json
import mimetypes
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import zipfile
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import admin_login, api_json, free_port, stop_server, wait_for_health

ROOT = pathlib.Path(__file__).resolve().parents[2]
CMS = ROOT / "cms"
CLOUD_SRC = CMS / "cloud-library"
THEME_DIR = CMS / "examples" / "themes" / "opendashcms-theme"
BUILD_CLI = CMS / "scripts" / "build-cloud-library.py"
DEFAULT_BINARY = CMS / "target" / "debug" / "opendash"
RESERVED_PORTS = {18766, 18964}
HOP_BY_HOP = {
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailers",
    "transfer-encoding",
    "upgrade",
}


class CloudProxyHandler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def __init__(self, *args, dist_dir: pathlib.Path, proxy_origin: str, backend_port: int, **kwargs):
        self.dist_dir = dist_dir
        self.proxy_origin = proxy_origin
        self.backend_origin = f"http://127.0.0.1:{backend_port}"
        self.backend_port = backend_port
        super().__init__(*args, **kwargs)

    def log_message(self, format: str, *args) -> None:  # noqa: A002
        return

    def _serve_cloud_static(self, head_only: bool) -> bool:
        path = urlsplit(self.path).path
        if not path.startswith("/cloud-library/v1/"):
            return False
        rel = path[len("/cloud-library/v1/"):] or "index.json"
        if ".." in pathlib.PurePosixPath(rel).parts:
            self.send_error(403)
            return True
        target = (self.dist_dir / rel).resolve()
        if not target.is_relative_to(self.dist_dir.resolve()) or not target.is_file():
            self.send_error(404)
            return True
        data = target.read_bytes()
        etag = f'"{hashlib.sha256(data).hexdigest()[:16]}"'
        if self.headers.get("If-None-Match") == etag:
            self.send_response(304)
            self.send_header("ETag", etag)
            self.send_header("Content-Length", "0")
            self.end_headers()
            return True
        ctype = mimetypes.guess_type(target.name)[0] or "application/octet-stream"
        if target.suffix == ".json":
            ctype = "application/json; charset=utf-8"
        elif target.suffix == ".webp":
            ctype = "image/webp"
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("ETag", etag)
        self.send_header("Cache-Control", "public, max-age=60")
        self.end_headers()
        if not head_only:
            self.wfile.write(data)
        return True

    def _forward(self) -> None:
        if self.command in ("GET", "HEAD") and self._serve_cloud_static(self.command == "HEAD"):
            return
        length = int(self.headers.get("Content-Length") or "0")
        body = self.rfile.read(length) if length > 0 else None
        out_headers: dict[str, str] = {}
        for k, v in self.headers.items():
            kl = k.lower()
            if kl in HOP_BY_HOP or kl == "host" or kl == "content-length":
                continue
            if kl == "origin" and v == self.proxy_origin:
                out_headers[k] = self.backend_origin
            elif kl == "referer" and v.startswith(self.proxy_origin):
                out_headers[k] = self.backend_origin + v[len(self.proxy_origin):]
            else:
                out_headers[k] = v
        out_headers["Host"] = f"127.0.0.1:{self.backend_port}"
        if body is not None:
            out_headers["Content-Length"] = str(len(body))

        conn = http.client.HTTPConnection("127.0.0.1", self.backend_port, timeout=30)
        try:
            conn.request(self.command, self.path, body=body, headers=out_headers)
            resp = conn.getresponse()
            resp_body = b"" if self.command == "HEAD" else resp.read()
            self.send_response(resp.status, resp.reason)
            for key, val in resp.getheaders():
                kl = key.lower()
                if kl in HOP_BY_HOP or kl in {"content-length", "set-cookie"}:
                    continue
                if kl == "location" and val.startswith(self.backend_origin):
                    val = self.proxy_origin + val[len(self.backend_origin):]
                self.send_header(key, val)
            for cookie in resp.msg.get_all("Set-Cookie") or []:
                self.send_header("Set-Cookie", cookie)
            self.send_header("Content-Length", str(len(resp_body)))
            self.end_headers()
            if resp_body and self.command != "HEAD":
                self.wfile.write(resp_body)
        finally:
            conn.close()

    def do_GET(self) -> None:
        self._forward()

    def do_HEAD(self) -> None:
        self._forward()

    def do_POST(self) -> None:
        self._forward()

    def do_PUT(self) -> None:
        self._forward()

    def do_PATCH(self) -> None:
        self._forward()

    def do_DELETE(self) -> None:
        self._forward()


class ThreadingCloudProxy(http.server.ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = True


def package_theme_zip(theme_dir: pathlib.Path) -> bytes:
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zf:
        for path in sorted(theme_dir.rglob("*")):
            if not path.is_file() or path.name in {"README.md", ".DS_Store"}:
                continue
            zf.write(path, path.relative_to(theme_dir).as_posix())
    return out.getvalue()


def launch_proxied_server(
    binary: pathlib.Path, site_root: pathlib.Path, backend_port: int, proxy_origin: str, log_path: pathlib.Path
) -> subprocess.Popen:
    resolved_root = site_root.resolve()
    env = os.environ.copy()
    env["OPENDASH_SITE_ROOT"] = str(resolved_root)
    env["OPENDASH_DB_PATH"] = str(resolved_root / "database/opendash.sqlite")
    env["OPENDASH_PORT"] = str(backend_port)
    env["OPENDASH_CLOUD_LIBRARY_URL"] = f"{proxy_origin}/cloud-library/v1/"
    env["OPENDASH_CLOUD_LIBRARY_ALLOW_LOOPBACK"] = "1"
    env.pop("OPENDASH_PUBLIC_ORIGIN", None)
    log_file = log_path.open("wb")
    try:
        return subprocess.Popen([str(binary)], env=env, stdout=log_file, stderr=subprocess.STDOUT)
    finally:
        log_file.close()


def seed_site(ctx, base: str) -> None:
    api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Cloud-Library-Password-123!"}, expected=201)
    csrf = admin_login(ctx, base, "admin", "Cloud-Library-Password-123!", cms_locale="en")

    upload = ctx.request.post(
        base + "/api/admin/themes",
        headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/zip"},
        data=package_theme_zip(THEME_DIR),
        timeout=30000,
    )
    assert upload.status in (200, 201), (upload.status, upload.text()[:260])
    themes = api_json(ctx, "GET", base, "/api/admin/themes")
    if themes.get("storage_format") == 2:
        ver = themes["active"]["selection_version"]
        api_json(ctx, "PUT", base, "/api/admin/themes/active", {"theme_id": "opendashcms-theme"}, csrf, {"If-Match": f'"theme-selection-{ver}"'})
    else:
        rev_id = next(r["revision_id"] for r in themes["revisions"] if r.get("theme_id") == "opendashcms-theme")
        api_json(ctx, "PUT", base, "/api/admin/themes/active", {"revision_id": rev_id}, csrf, {"If-Match": f'"v{themes["version"]}"'})

    default_locale = api_json(ctx, "GET", base, "/api/admin/locales")["default_code"]
    token = api_json(ctx, "GET", base, "/api/admin/content-types/page/entry-table")["schema_token"]
    pages = {}
    for slug, title, layout, pat in [
        ("home", "OpenDash CMS — Home", "landing", "patterns/home-landing.json"),
        ("templates", "Cloud Template Library", "full_width", "patterns/templates-cloud-library.json"),
    ]:
        created = api_json(ctx, "POST", base, "/api/admin/content-types/page/entries/composite", {
            "expected_schema_token": token,
            "locale": default_locale,
            "title": title,
            "slug": slug,
            "publication_status": "draft",
            "page_layout_key": layout,
            "values": {"body": ""},
        }, csrf, expected=201)["entry"]
        ast_doc = json.loads((THEME_DIR / pat).read_text(encoding="utf-8"))
        api_json(ctx, "PUT", base, f'/api/admin/entries/page/{created["id"]}/builder', {
            "schema_version": ast_doc["schema_version"],
            "blocks": ast_doc["blocks"],
        }, csrf, {"If-Match": f'"v{created["version"]}"'})
        refreshed = api_json(ctx, "GET", base, f'/api/admin/content-types/page/entries/{created["id"]}')
        pages[slug] = api_json(ctx, "POST", base, f'/api/admin/content-types/page/entries/{created["id"]}/publication', {
            "status": "published",
        }, csrf, {"If-Match": f'"v{refreshed["version"]}"'})

    reading_resp = ctx.request.get(base + "/api/admin/settings/reading")
    assert reading_resp.status == 200, reading_resp.text()
    reading = reading_resp.json()
    api_json(ctx, "PUT", base, "/api/admin/settings/reading", {
        "homepage_page_id": pages["home"]["id"],
        "posts_page_id": reading.get("posts_page_id"),
    }, csrf, {"If-Match": reading_resp.headers["etag"]})


def attach_clean_telemetry(page) -> tuple[list[str], list[str], list[str]]:
    page_errors: list[str] = []
    console_errors: list[str] = []
    failed_responses: list[str] = []
    page.on("pageerror", lambda err: page_errors.append(str(err)))
    page.on(
        "console",
        lambda msg: console_errors.append(f"{msg.text} ({msg.location.get('url', '')})")
        if msg.type == "error" and not msg.location.get("url", "").endswith("/favicon.ico")
        else None,
    )
    page.on(
        "response",
        lambda resp: failed_responses.append(f"{resp.status} {resp.url}")
        if resp.status >= 400
        and not resp.url.endswith("/favicon.ico")
        and not resp.url.endswith("/saas-landing-starter")
        else None,
    )
    page.add_init_script(
        "window.__cspViolations = [];"
        "document.addEventListener('securitypolicyviolation', e => "
        "window.__cspViolations.push(e.violatedDirective + ':' + e.blockedURI));"
    )
    return page_errors, console_errors, failed_responses


def assert_clean_page(page, page_errors: list[str], console_errors: list[str], failed_responses: list[str], label: str) -> None:
    csp = page.evaluate("window.__cspViolations || []")
    overflow = page.evaluate("document.documentElement.scrollWidth - window.innerWidth")
    assert not page_errors, f"{label} pageerrors: {page_errors}"
    assert not console_errors, f"{label} console errors: {console_errors} (bad_http={failed_responses})"
    assert not failed_responses, f"{label} bad HTTP responses: {failed_responses}"
    assert not csp, f"{label} CSP violations: {csp}"
    assert overflow <= 0, f"{label} horizontal overflow: {overflow}px"


def run_e2e(binary: pathlib.Path) -> None:
    if not binary.is_file():
        raise FileNotFoundError(f"Missing OpenDash binary at {binary}; build opendash-server first.")

    with tempfile.TemporaryDirectory(prefix="opendash-cloud-e2e-") as tmp:
        root_tmp = pathlib.Path(tmp).resolve()
        dist_dir = root_tmp / "cloud-dist" / "v1"
        site_root = root_tmp / "site-root"
        site_root.mkdir(parents=True, exist_ok=True)
        log_path = root_tmp / "opendash-server.log"

        subprocess.run(
            [sys.executable, str(BUILD_CLI), "--source-dir", str(CLOUD_SRC), "--output-dir", str(dist_dir)],
            check=True,
        )
        for rel in ("index.json", "items/hero-split-token.json", "items/saas-landing-starter.json"):
            assert (dist_dir / rel).is_file(), f"Missing built cloud file: {rel}"

        proxy_port = free_port()
        backend_port = free_port()
        assert proxy_port not in RESERVED_PORTS and backend_port not in RESERVED_PORTS
        assert proxy_port != backend_port
        proxy_origin = f"http://127.0.0.1:{proxy_port}"

        handler = functools.partial(
            CloudProxyHandler,
            dist_dir=dist_dir,
            proxy_origin=proxy_origin,
            backend_port=backend_port,
        )
        httpd = ThreadingCloudProxy(("127.0.0.1", proxy_port), handler)
        thread = threading.Thread(target=httpd.serve_forever, daemon=True)
        thread.start()
        proc = launch_proxied_server(binary, site_root, backend_port, proxy_origin, log_path)

        try:
            try:
                wait_for_health(f"http://127.0.0.1:{backend_port}", proc)
            except Exception as exc:
                tail = log_path.read_text(encoding="utf-8", errors="replace")[-2000:] if log_path.is_file() else ""
                raise RuntimeError(f"Server startup failed: {exc}\n--- log ---\n{tail}") from exc
            with sync_playwright() as p:
                browser = p.chromium.launch(channel="chrome", headless=True)
                seed_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                seed_site(seed_ctx, proxy_origin)
                seed_ctx.close()

                # 1. Public /templates gallery (desktop + mobile)
                pub_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                pub_page = pub_ctx.new_page()
                pub_pe, pub_ce, pub_bad = attach_clean_telemetry(pub_page)
                pub_page.goto(f"{proxy_origin}/templates", wait_until="networkidle")
                expect(pub_page.locator('[data-cloud-card="hero-split-token"]')).to_be_visible(timeout=15000)
                expect(pub_page.locator('[data-cloud-card="saas-landing-starter"]')).to_be_visible()
                assert pub_page.evaluate(
                    "Array.from(document.querySelectorAll('[data-cloud-card] img')).every(i => i.complete && i.naturalWidth > 0)"
                ), "Expected all /templates card WebP images to load"

                pub_page.locator('[data-cloud-kind="section"]').click()
                expect(pub_page.locator('[data-cloud-card="hero-split-token"]')).to_be_visible()
                expect(pub_page.locator('[data-cloud-card="saas-landing-starter"]')).to_be_hidden()
                pub_page.locator('[data-cloud-kind="all"]').click()
                expect(pub_page.locator('[data-cloud-card="saas-landing-starter"]')).to_be_visible()

                pub_page.locator('[data-cloud-search]').fill("Landing Starter")
                expect(pub_page.locator('[data-cloud-card="saas-landing-starter"]')).to_be_visible()
                expect(pub_page.locator('[data-cloud-card="hero-split-token"]')).to_be_hidden()
                pub_page.locator('[data-cloud-search]').fill("")
                expect(pub_page.locator('[data-cloud-card="hero-split-token"]')).to_be_visible()

                pub_page.locator('[data-cloud-preview="hero-split-token"]').click()
                expect(pub_page.locator('[data-cloud-dialog]')).to_be_visible()
                pub_page.locator('[data-cloud-vp="mobile"]').click()
                pub_page.locator('[data-cloud-vp="desktop"]').click()
                pub_page.wait_for_function(
                    "() => { const img = document.querySelector('[data-cloud-dialog-frame] img');"
                    " return Boolean(img && img.complete && img.naturalWidth > 0); }",
                    timeout=10000,
                )
                pub_page.locator('[data-cloud-dialog-close]').click()
                expect(pub_page.locator('[data-cloud-dialog]')).to_be_hidden()

                assert_clean_page(pub_page, pub_pe, pub_ce, pub_bad, "public-/templates-1440")
                pub_page.set_viewport_size({"width": 390, "height": 844})
                assert_clean_page(pub_page, pub_pe, pub_ce, pub_bad, "public-/templates-390")
                pub_ctx.close()

                # 2. Admin #/patterns/cloud + Save Pattern + Create Draft Page -> 3. Studio Insert Copy
                admin_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                admin_page = admin_ctx.new_page()
                adm_pe, adm_ce, adm_bad = attach_clean_telemetry(admin_page)
                admin_page.goto(f"{proxy_origin}/admin/#/patterns/cloud", wait_until="domcontentloaded")
                expect(admin_page.locator("#auth-username")).to_be_visible(timeout=15000)
                admin_page.locator("#auth-username").fill("admin")
                admin_page.locator("#auth-password").fill("Cloud-Library-Password-123!")
                admin_page.locator("#auth-login").click()

                hero_card = admin_page.get_by_test_id("cloud-card-hero-split-token")
                saas_card = admin_page.get_by_test_id("cloud-card-saas-landing-starter")
                expect(hero_card).to_be_visible(timeout=15000)
                expect(saas_card).to_be_visible()
                admin_page.wait_for_function(
                    "() => Array.from(document.querySelectorAll('[data-testid^=\"cloud-card-\"] img'))"
                    ".every(i => i.complete && i.naturalWidth > 0)",
                    timeout=10000,
                )
                assert all(
                    r.startswith("401 ") and ("/auth/me" in r or "/api/admin/settings/general" in r)
                    for r in adm_bad
                ), f"Unexpected pre-login HTTP error: {adm_bad}"
                adm_pe.clear()
                adm_ce.clear()
                adm_bad.clear()

                admin_page.set_viewport_size({"width": 390, "height": 844})
                assert_clean_page(admin_page, adm_pe, adm_ce, adm_bad, "admin-cloud-390")
                admin_page.set_viewport_size({"width": 1440, "height": 900})
                assert_clean_page(admin_page, adm_pe, adm_ce, adm_bad, "admin-cloud-1440")

                admin_page.get_by_test_id("cloud-preview-hero-split-token").click()
                modal = admin_page.get_by_test_id("cloud-template-preview-modal")
                expect(modal).to_be_visible()
                modal.get_by_role("button", name="Close", exact=True).last.click()
                expect(modal).to_be_hidden()

                admin_page.get_by_test_id("cloud-save-pattern-hero-split-token").click()
                expect(hero_card.get_by_text("Saved", exact=True)).to_be_visible(timeout=15000)
                patterns_resp = api_json(admin_ctx, "GET", proxy_origin, "/api/admin/patterns")
                assert any("Split Hero" in p["title"] for p in patterns_resp["items"]), patterns_resp

                admin_page.get_by_test_id("cloud-create-page-saas-landing-starter").click()
                expect(admin_page).to_have_url(re.compile(r"#/studio/entry/page/\d+$"), timeout=15000)
                draft_resp = admin_ctx.request.get(f"{proxy_origin}/saas-landing-starter")
                assert draft_resp.status == 404, f"Expected draft page 404 publicly, got {draft_resp.status}"

                # 3. Studio Explore patterns -> Cloud library -> Insert a copy
                studio_btn = admin_page.get_by_test_id("studio-open-pattern-library")
                expect(studio_btn).to_be_visible(timeout=20000)
                studio_btn.click()
                cloud_tab = admin_page.get_by_test_id("pattern-tab-cloud")
                expect(cloud_tab).to_be_visible(timeout=15000)
                cloud_tab.click()
                insert_btn = admin_page.get_by_test_id("cloud-insert-hero-split-token")
                expect(insert_btn).to_be_visible(timeout=15000)
                insert_btn.click()
                expect(cloud_tab).to_be_hidden(timeout=20000)

                canvas = admin_page.frame_locator("#canvas")
                expect(canvas.get_by_text("Launch polished Studio layouts in seconds.")).to_be_visible(timeout=20000)
                first_img = canvas.locator("img").first
                expect(first_img).to_be_visible(timeout=15000)
                expect(first_img).to_have_js_property("complete", True, timeout=15000)
                assert first_img.evaluate("el => el.naturalWidth > 0"), (
                    "Expected sideloaded cloud image in #canvas to render"
                )
                assert_clean_page(admin_page, adm_pe, adm_ce, adm_bad, "studio-cloud-insert-1440")
                admin_ctx.close()
                browser.close()
        finally:
            stop_server(proc)
            httpd.shutdown()
            httpd.server_close()

    print("PASS cloud_template_library_e2e.py")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BINARY)
    args = parser.parse_args()
    run_e2e(args.binary)
    return 0


if __name__ == "__main__":
    sys.exit(main())
