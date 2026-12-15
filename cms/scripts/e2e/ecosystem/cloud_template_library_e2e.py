#!/usr/bin/env python3
"""Chrome Playwright acceptance for Cloud Template Library (Phase 1 + Phase 2 26-pack).

Launches an isolated ephemeral OpenDash server serving `<site_root>/cloud-library/v1/*`
natively via the single binary (`0` sidecar proxy), verifying `/templates`,
Admin `#/patterns/cloud` (category/collection filters, Desktop/Mobile toggles,
Save to My Patterns, Create draft page), and Studio `Cloud library -> Insert a copy`.
"""

from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import hashlib
import io
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import zipfile

from playwright.sync_api import expect

from e2e_helpers import (
    admin_login,
    api_json,
    free_port,
    launch_chrome_or_chromium,
    managed_playwright,
    stop_playwright_safely,
    stop_server,
    wait_for_health,
)

from hub_test_fixture import THEME_ID, build_hub_test_theme_zip, get_hub_test_pattern

ROOT = pathlib.Path(__file__).resolve().parents[4]
CMS = ROOT / "cms"
BUILD_CLI = CMS / "scripts" / "build-cloud-library.py"
DEFAULT_BINARY = CMS / "target" / "debug" / "opendash"
RESERVED_PORTS = {18766, 18964}
# Minimal valid 1x1 lossless WebP (RIFF/WEBP VP8L) for self-contained E2E fixtures.
MINIMAL_WEBP_BYTES = bytes.fromhex(
    "524946461a000000574542505650384c0e0000002f00000010071011118888fe0700"
)


def build_synthetic_cloud_source(source_dir: pathlib.Path) -> None:
    """Create a minimal self-contained CloudLibraryV1 source tree for E2E without repo fixtures."""
    (source_dir / "items").mkdir(parents=True, exist_ok=True)
    (source_dir / "assets").mkdir(parents=True, exist_ok=True)
    (source_dir / "previews").mkdir(parents=True, exist_ok=True)

    categories = [
        {"key": "hero", "label": "Hero"},
        {"key": "features", "label": "Features & Bento"},
        {"key": "landing", "label": "Landing Pages"},
    ]
    collections = [
        {"key": "core", "label": "Core"},
        {"key": "saas", "label": "SaaS"},
    ]
    (source_dir / "categories.json").write_text(json.dumps(categories, indent=2), encoding="utf-8")
    (source_dir / "collections.json").write_text(json.dumps(collections, indent=2), encoding="utf-8")

    asset_sha = hashlib.sha256(MINIMAL_WEBP_BYTES).hexdigest()
    (source_dir / "assets" / "hero-showcase.webp").write_bytes(MINIMAL_WEBP_BYTES)

    items = [
        {
            "schema_version": 1,
            "slug": "hero-split-token",
            "title": "Split Token Hero",
            "description": "Hero section with headline, CTA, and sideloaded visual.",
            "kind": "section",
            "category": "hero",
            "collection": "core",
            "tags": ["hero", "saas"],
            "preview_url": "previews/hero-split-token.webp",
            "mobile_preview_url": "previews/hero-split-token-mobile.webp",
            "assets": [
                {
                    "key": "hero_img",
                    "url": "assets/hero-showcase.webp",
                    "sha256": asset_sha,
                    "mime_type": "image/webp",
                }
            ],
            "document": {
                "schema_version": 1,
                "blocks": [
                    {
                        "id": "hero-sec",
                        "block_id": "core/section",
                        "props": {"spacing_y": "lg"},
                        "children": [
                            {
                                "id": "hero-row",
                                "block_id": "core/row",
                                "props": {"columns": 2},
                                "children": [
                                    {
                                        "id": "hero-col-text",
                                        "block_id": "core/column",
                                        "props": {},
                                        "children": [
                                            {
                                                "id": "hero-h1",
                                                "block_id": "core/heading",
                                                "props": {
                                                    "level": "h1",
                                                    "text": "Launch polished Studio layouts in seconds.",
                                                },
                                            }
                                        ],
                                    },
                                    {
                                        "id": "hero-col-img",
                                        "block_id": "core/column",
                                        "props": {},
                                        "children": [
                                            {
                                                "id": "hero-img",
                                                "block_id": "core/image",
                                                "props": {"image": "$media:hero_img", "alt": "Hero showcase"},
                                            }
                                        ],
                                    },
                                ],
                            }
                        ],
                    }
                ],
            },
        },
        {
            "schema_version": 1,
            "slug": "bento-product-capabilities",
            "title": "Product Capabilities Bento Grid",
            "description": "Modular feature bento grid built with Core blocks.",
            "kind": "section",
            "category": "features",
            "collection": "core",
            "tags": ["bento", "features"],
            "preview_url": "previews/bento-product-capabilities.webp",
            "mobile_preview_url": "previews/bento-product-capabilities-mobile.webp",
            "assets": [],
            "document": {
                "schema_version": 1,
                "blocks": [
                    {
                        "id": "bento-sec",
                        "block_id": "core/section",
                        "props": {},
                        "children": [
                            {
                                "id": "bento-heading",
                                "block_id": "core/heading",
                                "props": {"level": "h2", "text": "Bento Capabilities"},
                            }
                        ],
                    }
                ],
            },
        },
        {
            "schema_version": 1,
            "slug": "saas-landing-starter",
            "title": "SaaS Landing Starter",
            "description": "Full-page SaaS landing template.",
            "kind": "page",
            "category": "landing",
            "collection": "saas",
            "tags": ["landing", "saas"],
            "preview_url": "previews/saas-landing-starter.webp",
            "mobile_preview_url": "previews/saas-landing-starter-mobile.webp",
            "assets": [
                {
                    "key": "hero_img",
                    "url": "assets/hero-showcase.webp",
                    "sha256": asset_sha,
                    "mime_type": "image/webp",
                }
            ],
            "document": {
                "schema_version": 1,
                "blocks": [
                    {
                        "id": "saas-sec",
                        "block_id": "core/section",
                        "props": {},
                        "children": [
                            {
                                "id": "saas-h1",
                                "block_id": "core/heading",
                                "props": {
                                    "level": "h1",
                                    "text": "Launch polished Studio layouts in seconds.",
                                },
                            },
                            {
                                "id": "saas-img",
                                "block_id": "core/image",
                                "props": {"image": "$media:hero_img", "alt": "SaaS preview"},
                            },
                        ],
                    }
                ],
            },
        },
    ]

    for item in items:
        slug = item["slug"]
        (source_dir / "previews" / f"{slug}.webp").write_bytes(MINIMAL_WEBP_BYTES)
        (source_dir / "previews" / f"{slug}-mobile.webp").write_bytes(MINIMAL_WEBP_BYTES)
        (source_dir / "items" / f"{slug}.json").write_text(json.dumps(item, indent=2), encoding="utf-8")


def launch_native_server(
    binary: pathlib.Path, site_root: pathlib.Path, port: int, log_path: pathlib.Path
) -> subprocess.Popen:
    resolved_root = site_root.resolve()
    origin = f"http://127.0.0.1:{port}"
    env = os.environ.copy()
    env["OPENDASH_SITE_ROOT"] = str(resolved_root)
    env["OPENDASH_DB_PATH"] = str(resolved_root / "database/opendash.sqlite")
    env["OPENDASH_PORT"] = str(port)
    env["OPENDASH_CLOUD_LIBRARY_URL"] = f"{origin}/cloud-library/v1/"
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
        data=build_hub_test_theme_zip(),
        timeout=30000,
    )
    assert upload.status in (200, 201), (upload.status, upload.text()[:260])
    themes = api_json(ctx, "GET", base, "/api/admin/themes")
    ver = themes["active"]["selection_version"]
    api_json(ctx, "PUT", base, "/api/admin/themes/active", {"theme_id": THEME_ID}, csrf, {"If-Match": f'"theme-selection-{ver}"'})

    default_locale = api_json(ctx, "GET", base, "/api/admin/locales")["default_code"]
    token = api_json(ctx, "GET", base, "/api/admin/content-types/page/entry-table")["schema_token"]
    pages = {}
    for slug, title, layout, pat in [
        ("home", "OpenDash CMS — Home", "landing", "patterns/home-landing.json"),
        ("cloud-templates", "Cloud Template Library Page", "full_width", "patterns/templates-cloud-library.json"),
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
        ast_doc = get_hub_test_pattern(pat)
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
        site_root = root_tmp / "site-root"
        feed_dir = site_root / "cloud-library" / "v1"
        site_root.mkdir(parents=True, exist_ok=True)
        log_path = root_tmp / "opendash-server.log"

        cloud_src = root_tmp / "cloud-src"
        build_synthetic_cloud_source(cloud_src)
        subprocess.run(
            [sys.executable, str(BUILD_CLI), "--source-dir", str(cloud_src), "--output-dir", str(feed_dir)],
            check=True,
        )
        for rel in ("index.json", "items/hero-split-token.json", "items/bento-product-capabilities.json", "items/saas-landing-starter.json"):
            assert (feed_dir / rel).is_file(), f"Missing built cloud file: {rel}"

        port = free_port()
        assert port not in RESERVED_PORTS
        origin = f"http://127.0.0.1:{port}"
        proc = launch_native_server(binary, site_root, port, log_path)

        try:
            try:
                wait_for_health(origin, proc)
            except Exception as exc:
                tail = log_path.read_text(encoding="utf-8", errors="replace")[-2000:] if log_path.is_file() else ""
                raise RuntimeError(f"Server startup failed: {exc}\n--- log ---\n{tail}") from exc

            with managed_playwright() as p:
                browser = launch_chrome_or_chromium(p)
                seed_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                seed_site(seed_ctx, origin)
                seed_ctx.close()

                # 1. Public /templates and standalone /cloud-templates gallery via native binary feed
                pub_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                pub_page = pub_ctx.new_page()
                pub_pe, pub_ce, pub_bad = attach_clean_telemetry(pub_page)
                pub_page.goto(f"{origin}/cloud-templates", wait_until="networkidle")
                expect(pub_page.locator('[data-cloud-card="hero-split-token"]')).to_be_visible(timeout=15000)
                pub_page.goto(f"{origin}/templates", wait_until="networkidle")
                expect(pub_page.locator('[data-cloud-card="hero-split-token"]')).to_be_visible(timeout=15000)
                total_cards = pub_page.locator("[data-cloud-card]").count()
                assert total_cards >= 3, f"Expected >= 3 cloud cards on /templates, got {total_cards}"
                expect(pub_page.locator('[data-cloud-card="bento-product-capabilities"]')).to_be_visible()
                expect(pub_page.locator('[data-cloud-card="saas-landing-starter"]')).to_be_visible()
                assert pub_page.evaluate(
                    "Array.from(document.querySelectorAll('[data-cloud-card] img')).slice(0, 6)"
                    ".every(i => i.complete && i.naturalWidth > 0) && "
                    "Array.from(document.querySelectorAll('[data-cloud-card] img'))"
                    ".every(i => (i.loading === 'lazy' && !i.complete) || (i.complete && i.naturalWidth > 0))"
                ), "Expected /templates WebP previews to load cleanly"

                pub_page.locator('[data-cloud-kind="section"]').click()
                expect(pub_page.locator('[data-cloud-card="hero-split-token"]')).to_be_visible()
                expect(pub_page.locator('[data-cloud-card="saas-landing-starter"]')).to_be_hidden()
                pub_page.locator('[data-cloud-kind="all"]').click()
                expect(pub_page.locator('[data-cloud-card="saas-landing-starter"]')).to_be_visible()

                pub_page.locator('[data-cloud-category]').select_option("features")
                expect(pub_page.locator('[data-cloud-card="bento-product-capabilities"]')).to_be_visible()
                expect(pub_page.locator('[data-cloud-card="hero-split-token"]')).to_be_hidden()
                pub_page.locator('[data-cloud-category]').select_option("all")

                pub_page.locator('[data-cloud-search]').fill("Landing Starter")
                expect(pub_page.locator('[data-cloud-card="saas-landing-starter"]')).to_be_visible()
                expect(pub_page.locator('[data-cloud-card="hero-split-token"]')).to_be_hidden()
                pub_page.locator('[data-cloud-search]').fill("")
                expect(pub_page.locator('[data-cloud-card="hero-split-token"]')).to_be_visible()

                pub_page.locator('[data-cloud-preview="hero-split-token"]').click()
                expect(pub_page.locator('[data-cloud-dialog]')).to_be_visible()
                pub_page.locator('[data-cloud-vp="mobile"]').click()
                pub_page.wait_for_function(
                    "() => { const img = document.querySelector('[data-cloud-dialog-frame] img');"
                    " return Boolean(img && img.src.includes('-mobile.webp') && img.complete && img.naturalWidth > 0); }",
                    timeout=10000,
                )
                pub_page.locator('[data-cloud-vp="desktop"]').click()
                pub_page.wait_for_function(
                    "() => { const img = document.querySelector('[data-cloud-dialog-frame] img');"
                    " return Boolean(img && !img.src.includes('-mobile.webp') && img.complete && img.naturalWidth > 0); }",
                    timeout=10000,
                )
                pub_page.locator('[data-cloud-dialog-close]').click()
                expect(pub_page.locator('[data-cloud-dialog]')).to_be_hidden()

                assert_clean_page(pub_page, pub_pe, pub_ce, pub_bad, "public-/templates-1440")
                pub_page.set_viewport_size({"width": 390, "height": 844})
                assert_clean_page(pub_page, pub_pe, pub_ce, pub_bad, "public-/templates-390")
                pub_ctx.close()

                # 2. Admin #/patterns/cloud + Save Pattern (Bento) + Create Draft Page -> 3. Studio Insert Copy
                admin_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                admin_page = admin_ctx.new_page()
                adm_pe, adm_ce, adm_bad = attach_clean_telemetry(admin_page)
                admin_page.goto(f"{origin}/admin/#/patterns/cloud", wait_until="domcontentloaded")
                expect(admin_page.locator("#auth-username")).to_be_visible(timeout=15000)
                admin_page.locator("#auth-username").fill("admin")
                admin_page.locator("#auth-password").fill("Cloud-Library-Password-123!")
                admin_page.locator("#auth-login").click()

                hero_card = admin_page.get_by_test_id("cloud-card-hero-split-token")
                bento_card = admin_page.get_by_test_id("cloud-card-bento-product-capabilities")
                saas_card = admin_page.get_by_test_id("cloud-card-saas-landing-starter")
                expect(hero_card).to_be_visible(timeout=15000)
                expect(bento_card).to_be_visible()
                expect(bento_card.get_by_text("Features & Bento", exact=True)).to_be_visible()
                expect(saas_card).to_be_visible()
                admin_count = admin_page.locator('[data-testid^="cloud-card-"]').count()
                assert admin_count >= 3, f"Expected >= 3 cards in Admin Cloud tab, got {admin_count}"
                admin_page.get_by_test_id("cloud-search-input").fill("zz-no-match-999")
                expect(admin_page.get_by_test_id("cloud-library-empty-state")).to_be_visible(timeout=10000)
                admin_page.get_by_test_id("cloud-reset-filters").click()
                expect(hero_card).to_be_visible(timeout=10000)
                admin_page.wait_for_function(
                    "() => Array.from(document.querySelectorAll('[data-testid^=\"cloud-card-\"] img')).slice(0, 6)"
                    ".every(i => i.complete && i.naturalWidth > 0) && "
                    "Array.from(document.querySelectorAll('[data-testid^=\"cloud-card-\"] img'))"
                    ".every(i => (i.loading === 'lazy' && !i.complete) || (i.complete && i.naturalWidth > 0))",
                    timeout=10000,
                )
                assert all(
                    r.startswith("401 ") and "/auth/me" in r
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

                admin_page.get_by_test_id("cloud-save-pattern-bento-product-capabilities").click()
                expect(bento_card.get_by_text("Saved", exact=True)).to_be_visible(timeout=15000)
                patterns_resp = api_json(admin_ctx, "GET", origin, "/api/admin/patterns")
                bento_pattern = next(
                    (p for p in patterns_resp["items"] if "Bento Grid" in p["title"]),
                    None,
                )
                assert bento_pattern is not None, patterns_resp

                admin_page.get_by_test_id("cloud-create-page-saas-landing-starter").click()
                expect(admin_page).to_have_url(re.compile(r"#/studio/entry/page/\d+$"), timeout=15000)
                draft_page_id = int(admin_page.url.rsplit("/", 1)[-1])
                draft_entry = api_json(
                    admin_ctx, "GET", origin, f"/api/admin/content-types/page/entries/{draft_page_id}"
                )
                assert draft_entry.get("page_layout_key") == "full_width", (
                    f"Expected default full_width page_layout_key, got {draft_entry.get('page_layout_key')!r}"
                )
                draft_resp = admin_ctx.request.get(f"{origin}/saas-landing-starter")
                assert draft_resp.status == 404, f"Expected draft page 404 publicly, got {draft_resp.status}"

                # 3. Studio Explore patterns -> Cloud library -> Insert a copy
                canvas = admin_page.frame_locator("#canvas")
                expect(canvas.get_by_role("heading", name="Launch polished Studio layouts in seconds.")).to_have_count(
                    1, timeout=20000
                )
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

                hero_headings = canvas.get_by_role("heading", name="Launch polished Studio layouts in seconds.")
                expect(hero_headings).to_have_count(2, timeout=20000)
                expect(hero_headings.nth(1)).to_be_visible(timeout=20000)
                first_img = canvas.locator("img").first
                expect(first_img).to_be_visible(timeout=15000)
                expect(first_img).to_have_js_property("complete", True, timeout=15000)
                assert first_img.evaluate("el => el.naturalWidth > 0"), (
                    "Expected sideloaded cloud image in #canvas to render"
                )
                assert_clean_page(admin_page, adm_pe, adm_ce, adm_bad, "studio-cloud-insert-1440")

                admin_page.goto(f"{origin}/admin/#/patterns", wait_until="domcontentloaded")
                leave_dialog = admin_page.get_by_test_id("unsaved-leave-dialog")
                try:
                    leave_dialog.wait_for(state="visible", timeout=3000)
                    leave_dialog.get_by_role("button", name="Leave page").click()
                except Exception:
                    pass
                expect(admin_page).to_have_url(re.compile(r"#/patterns$"), timeout=15000)
                expect(admin_page.get_by_role("button", name="Export Cloud ZIP").first).to_be_visible(timeout=15000)
                export_resp = admin_ctx.request.get(
                    f'{origin}/api/admin/cloud-library/export/pattern/{bento_pattern["id"]}'
                )
                assert export_resp.status == 200, (export_resp.status, export_resp.text()[:260])
                assert "application/zip" in export_resp.headers.get("content-type", ""), export_resp.headers
                with zipfile.ZipFile(io.BytesIO(export_resp.body())) as zf:
                    zip_names = zf.namelist()
                    expected_item_json = f'items/{bento_pattern["slug"]}.json'
                    assert expected_item_json in zip_names, (expected_item_json, zip_names)
                    pkg = json.loads(zf.read(expected_item_json).decode("utf-8"))
                    assert pkg.get("schema_version") == 1 and "document" in pkg, list(pkg.keys())
                admin_ctx.close()
                stop_playwright_safely(p, browser)
        finally:
            stop_server(proc)

    print("PASS cloud_template_library_e2e.py")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BINARY)
    args = parser.parse_args()
    run_e2e(args.binary)
    return 0


if __name__ == "__main__":
    sys.exit(main())
