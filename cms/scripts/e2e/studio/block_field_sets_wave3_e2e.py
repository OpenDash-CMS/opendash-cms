#!/usr/bin/env python3
"""Isolated Playwright Chrome E2E for Block Field Sets Wave 3 (content, entry, archive & Studio)."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import io
import json
import os
import pathlib
import platform
import re
import shutil
import sys
import tempfile
import zipfile

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import admin_login, api_json, launch_server, make_png, stop_server  # noqa: E402

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
STARTER_THEME_DIR = REPO_ROOT / "cms" / "crates" / "opendash-server" / "src" / "builtin_themes" / "opendash-starter"
E2E_THEME_ID = "wave3-starter-e2e"
EXE_NAME = "opendash.exe" if platform.system() == "Windows" else "opendash"


def resolve_default_binary() -> pathlib.Path:
    cands: list[pathlib.Path] = []
    if cargo_target := os.environ.get("CARGO_TARGET_DIR"):
        cands.append(pathlib.Path(cargo_target) / "debug" / EXE_NAME)
    cands.append(REPO_ROOT / "cms" / "target" / "debug" / EXE_NAME)
    for parent in (REPO_ROOT.parent, REPO_ROOT.parent.parent):
        cands.extend(p / "debug" / EXE_NAME for p in sorted(parent.glob(".cargo-target-*")))
    existing = [c for c in cands if c.is_file()]
    return max(existing, key=lambda c: c.stat().st_mtime) if existing else cands[0]


def build_wave3_theme_zip() -> bytes:
    """Package built-in opendash-starter as an isolated test theme with Wave 3 props wired."""
    overrides: dict[str, str] = {}
    manifest = json.loads((STARTER_THEME_DIR / "theme.json").read_text(encoding="utf-8"))
    manifest["theme_id"] = E2E_THEME_ID
    manifest["name"] = "Wave 3 Starter E2E"
    overrides["theme.json"] = json.dumps(manifest, indent=2)
    single_html = (STARTER_THEME_DIR / "single-post.html").read_text(encoding="utf-8")
    assert '"props":{"tag":"h1","size":"4xl"}' in single_html
    overrides["single-post.html"] = single_html.replace(
        '"props":{"tag":"h1","size":"4xl"}',
        '"props":{"tag":"h1","size":"4xl","font_family":"mono","margin":{"bottom":16}}',
    )
    overrides["template-part/article-cover.html"] = (
        '<!-- od:core/section {"id":"component-76","props":{"content_width":"full","padding":{"top":0,"right":0,"bottom":0,"left":0}},"meta":{"class_name":"od-route-section","name":"Article Cover"}} -->\n'
        '<!-- od:core/row {"id":"component-75","props":{"columns":1,"gap":0},"meta":{"class_name":"od-template-row"}} -->\n'
        '<!-- od:core/column {"id":"component-74","props":{"span":12}} -->\n'
        '<!-- od:core/entry-featured-image {"id":"component-73","props":{"aspect_ratio":"21_9","radius":"2xl","hide_if_empty":true,"margin":{"top":8}},"meta":{"class_name":"ods-article-cover"}} /-->\n'
        "<!-- /od:core/column -->\n<!-- /od:core/row -->\n<!-- /od:core/section -->\n"
    )
    related_html = (STARTER_THEME_DIR / "template-part" / "article-related.html").read_text(encoding="utf-8")
    assert '"props":{"heading":"Related Stories","columns":3}' in related_html
    overrides["template-part/article-related.html"] = related_html.replace(
        '"props":{"heading":"Related Stories","columns":3}',
        '"props":{"heading":"Related Stories","columns":3,"margin":{"top":24}}',
    )
    archive_post = (STARTER_THEME_DIR / "archive-post.html").read_text(encoding="utf-8")
    assert '"props":{"pagination_mode":"numbers","appearance":"plain"}' in archive_post
    overrides["archive-post.html"] = archive_post.replace(
        '"props":{"pagination_mode":"numbers","appearance":"plain"}',
        '"props":{"pagination_mode":"compact","appearance":"outlined","margin":{"top":20}}',
    )
    index_html = (STARTER_THEME_DIR / "index.html").read_text(encoding="utf-8")
    assert '"props":{"pagination_mode":"numbers","appearance":"plain"}' in index_html
    overrides["index.html"] = index_html.replace(
        '"props":{"pagination_mode":"numbers","appearance":"plain"}',
        '"props":{"pagination_mode":"compact","appearance":"outlined","margin":{"top":20}}',
    )
    tax_html = (STARTER_THEME_DIR / "taxonomy.html").read_text(encoding="utf-8")
    assert '<!-- od:core/archive-title {"id":"element-archive-title","props":{"size":"4xl"}} /-->' in tax_html
    overrides["taxonomy.html"] = tax_html.replace(
        '<!-- od:core/archive-title {"id":"element-archive-title","props":{"size":"4xl"}} /-->',
        '<!-- od:core/archive-title {"id":"element-archive-title","props":{"size":"4xl"}} /-->\n'
        '<!-- od:core/archive-featured-image {"id":"element-tax-cover","props":{"aspect_ratio":"21_9","radius":"2xl","hide_if_empty":true,"margin":{"bottom":24}}} /-->',
        1,
    )

    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for path in sorted(STARTER_THEME_DIR.rglob("*")):
            if path.is_file() and ".DS_Store" not in path.parts and path.name != "README.md" and path.suffix != ".mo":
                rel = path.relative_to(STARTER_THEME_DIR).as_posix()
                if rel in overrides:
                    zf.writestr(rel, overrides[rel])
                else:
                    zf.write(path, rel)
    return buf.getvalue()


def upload_and_activate_theme(ctx, base: str, csrf: str, zip_bytes: bytes) -> None:
    up = ctx.request.post(
        base + "/api/admin/themes",
        headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/zip"},
        data=zip_bytes, timeout=30000,
    )
    assert up.status == 201, (up.status, up.text()[:260])
    ver = api_json(ctx, "GET", base, "/api/admin/themes")["active"]["selection_version"]
    api_json(
        ctx, "PUT", base, "/api/admin/themes/active",
        {"theme_id": E2E_THEME_ID}, csrf, {"If-Match": f'"theme-selection-{ver}"'},
    )


def seed_content(ctx, base: str, csrf: str) -> dict[str, int | str]:
    img = ctx.request.post(
        base + "/api/admin/media",
        headers={"X-CSRF-Token": csrf, "Origin": base, "Content-Type": "image/png", "X-File-Name": "wave3-hero.png"},
        data=make_png(37, 160, 90), timeout=20000,
    )
    assert img.status == 201, img.text()
    media_id = img.json()["id"]

    news = api_json(
        ctx, "POST", base, "/api/admin/taxonomy/terms",
        {"kind": "category", "name": "News", "slug": "news", "parent_id": None, "featured_image_media_id": media_id},
        csrf, expected=201,
    )
    tok = api_json(ctx, "GET", base, "/api/admin/content-types/post/effective-editor-config")["schema_token"]
    for idx in range(1, 22):
        values = {"body": f"<p>Wave 3 dispatch body {idx}</p>"}
        if idx <= 3:
            values["featured_image"] = media_id
        api_json(
            ctx, "POST", base, "/api/admin/content-types/post/entries/composite",
            {
                "expected_schema_token": tok, "title": f"Wave3 Post {idx:02d}", "slug": f"wave3-post-{idx:02d}",
                "publication_status": "published", "values": values, "term_ids": [news["id"]],
            },
            csrf, expected=201,
        )

    page = api_json(
        ctx, "POST", base, "/api/admin/content-types/page/entries",
        {"title": "Wave 3 Showcase", "slug": "wave3-showcase", "values": {}}, csrf, expected=201,
    )
    doc = {
        "schema_version": 1,
        "blocks": [{
            "id": "w3-sec", "block_id": "core/section",
            "children": [
                {
                    "id": "w3-hdg", "block_id": "core/heading",
                    "props": {
                        "level": "h1", "text": "Initial Heading", "size": {"desktop": "3xl", "mobile": "base"},
                        "font_family": "mono", "align": "justify", "max_lines": "2", "margin": {"top": 16},
                    },
                },
                {
                    "id": "w3-btn-inline", "block_id": "core/button",
                    "props": {"link_source": "custom", "cta": {"url": "/posts", "label": "Inline CTA"}, "margin": {"right": 8}},
                },
                {
                    "id": "w3-btn-center", "block_id": "core/button",
                    "props": {"link_source": "custom", "cta": {"url": "/posts", "label": "Centered CTA"}, "align": "center", "margin": {"top": 24}},
                },
                {
                    "id": "w3-banner", "block_id": "core/banner",
                    "props": {
                        "bg_image": media_id, "bg_focal_x": 30, "bg_focal_y": 70, "radius": "theme",
                        "reveal": "fade_up", "reveal_delay": "200",
                        "padding": {"top": 48, "right": 24, "bottom": 48, "left": 24}, "margin": {"top": 32},
                    },
                    "children": [{"id": "w3-banner-hdg", "block_id": "core/heading", "props": {"level": "h2", "text": "Banner Wave 3"}}],
                },
                {
                    "id": "w3-pricing", "block_id": "core/pricing-card",
                    "props": {"name": "Scale Plan", "price": "$49", "reveal": "zoom_in"},
                },
            ],
        }],
    }
    api_json(ctx, "PUT", base, f"/api/admin/entries/page/{page['id']}/builder", doc, csrf, {"If-Match": f'"v{page["version"]}"'})
    return {"page_id": page["id"], "media_id": media_id}


def run_suite(binary: pathlib.Path) -> dict:
    assert binary.is_file(), f"Missing opendash binary at {binary}"
    assert STARTER_THEME_DIR.is_dir(), f"Missing starter theme at {STARTER_THEME_DIR}"
    tmpdir = pathlib.Path(tempfile.mkdtemp(prefix="wave3-fieldsets-e2e-")).resolve()
    proc = None
    checks: dict[str, str] = {}
    try:
        site = tmpdir / "site"
        site.mkdir(mode=0o700, parents=True, exist_ok=True)
        proc, base = launch_server(binary, site)
        with sync_playwright() as pw:
            browser = pw.chromium.launch(headless=True)
            try:
                ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                page = ctx.new_page()
                page.set_default_timeout(20000)
                page_errors: list[str] = []
                console_errors: list[str] = []
                bad_urls: list[str] = []
                page.on("pageerror", lambda err: page_errors.append(str(err)))
                page.on(
                    "console",
                    lambda msg: console_errors.append(msg.text)
                    if msg.type == "error" and not (msg.location or {}).get("url", "").endswith("/favicon.ico")
                    else None,
                )
                page.on(
                    "response",
                    lambda res: bad_urls.append(f"{res.status} {res.url}")
                    if res.status >= 400 and not res.url.endswith("/favicon.ico")
                    else None,
                )
                page.add_init_script(
                    "document.addEventListener('securitypolicyviolation', e => {"
                    " window.__odCspV = (window.__odCspV || []);"
                    " window.__odCspV.push(e.violatedDirective); });"
                )

                pw_admin = "Wave3-FieldSets-2026!"
                api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": pw_admin}, expected=201)
                csrf = admin_login(ctx, base, "admin", pw_admin, cms_locale="en")
                upload_and_activate_theme(ctx, base, csrf, build_wave3_theme_zip())
                seeded = seed_content(ctx, base, csrf)
                page_id = int(seeded["page_id"])

                # 1. Studio Mode 2 open & save draft + verify responsive "base" -> "md" persistence
                page.goto(f"{base}/admin/#/studio/entry/page/{page_id}", wait_until="networkidle")
                sec_btn = page.locator('button[role="treeitem"][data-node-id="w3-sec"]')
                expect(sec_btn).to_be_visible()
                expand_sec = sec_btn.locator("..").locator('button[aria-expanded="false"]').first
                if expand_sec.count() > 0:
                    expand_sec.click()
                hdg_node = page.locator('button[role="treeitem"][data-node-id="w3-hdg"]')
                expect(hdg_node).to_be_visible()
                hdg_node.dblclick()
                page.get_by_label("Heading Text").fill("Wave 3 Showcase Title")
                with page.expect_response(lambda r: r.request.method == "PUT" and "/builder" in r.url and r.status == 200):
                    page.get_by_test_id("studio-save-draft-btn").click()

                persisted = api_json(ctx, "GET", base, f"/api/admin/entries/page/{page_id}/builder")
                hdg_props = persisted["document"]["blocks"][0]["children"][0]["props"]
                assert hdg_props["size"]["mobile"] == "md", hdg_props
                checks["studio_mode2_save_and_base_to_md"] = "PASS"

                # 2. Studio Template preview with pagination_mode="none" shows canvas placeholder
                preview_doc = {
                    "schema_version": 1,
                    "blocks": [
                        {
                            "id": "p-sec",
                            "block_id": "core/section",
                            "children": [
                                {"id": "p-ap", "block_id": "core/archive-pagination", "props": {"pagination_mode": "none"}}
                            ],
                        }
                    ],
                }
                prev = api_json(
                    ctx,
                    "POST",
                    base,
                    "/api/admin/studio/preview",
                    {"target": {"kind": "archive", "content_type": "post"}, "document": preview_doc},
                    csrf,
                )
                assert "Archive Pagination (Hidden)" in prev.get("html", ""), prev
                checks["studio_pagination_none_placeholder"] = "PASS"

                # Publish showcase page and verify desktop + 320px responsive public routes
                cur_page = api_json(ctx, "GET", base, f"/api/admin/content-types/page/entries/{page_id}")
                api_json(
                    ctx,
                    "POST",
                    base,
                    f"/api/admin/content-types/page/entries/{page_id}/publication",
                    {"status": "published"},
                    csrf,
                    {"If-Match": f'"v{cur_page["version"]}"'},
                )

                for vp in ({"width": 1440, "height": 900}, {"width": 320, "height": 700}):
                    page.set_viewport_size(vp)
                    page.goto(f"{base}/wave3-showcase", wait_until="networkidle")
                    html = page.content()
                    h1 = page.get_by_role("heading", name="Wave 3 Showcase Title")
                    expect(h1).to_be_visible()
                    h1_cls = h1.get_attribute("class") or ""
                    for token in ("font-od-mono", "text-justify", "line-clamp-2", "mt-4"):
                        assert token in h1_cls, (token, h1_cls)
                    inline_cls = page.locator('a[href="/posts"]', has_text="Inline CTA").get_attribute("class") or ""
                    assert "mr-2" in inline_cls, inline_cls
                    expect(page.locator(".od-btn-wrap.justify-center.mt-6 a", has_text="Centered CTA")).to_be_visible()
                    banner = page.locator(".od-block-banner")
                    expect(banner).to_be_visible()
                    banner_cls = banner.get_attribute("class") or ""
                    assert "rounded-od-card" in banner_cls and "mt-8" in banner_cls, banner_cls
                    assert banner.get_attribute("data-od-reveal") == "fade_up"
                    assert banner.get_attribute("data-od-reveal-delay") == "200"
                    assert re.search(r"--od-banner-fx:\s*30%", html) and re.search(r"--od-banner-fy:\s*70%", html)
                    expect(page.locator('.od-block-pricing-card[data-od-reveal="zoom_in"]')).to_be_visible()
                    assert page.locator('script[src*="opendash-blocks.js"]').count() >= 1
                    assert page.evaluate("() => document.documentElement.scrollWidth - window.innerWidth") <= 1

                    page.goto(f"{base}/", wait_until="networkidle")
                    nav_pag = page.locator("nav.od-archive-pagination")
                    expect(nav_pag).to_be_visible()
                    expect(nav_pag).to_contain_text("1 / 2")
                    assert "mt-5" in (nav_pag.get_attribute("class") or "")
                    assert page.evaluate("() => document.documentElement.scrollWidth - window.innerWidth") <= 1

                    page.goto(f"{base}/category/news", wait_until="networkidle")
                    tax_cover = page.locator(".od-archive-featured-image")
                    expect(tax_cover).to_be_visible()
                    assert "aspect-[21/9]" in (tax_cover.get_attribute("class") or "")
                    assert "mb-6" in (tax_cover.get_attribute("class") or "")
                    assert page.evaluate("() => document.documentElement.scrollWidth - window.innerWidth") <= 1

                    page.goto(f"{base}/wave3-post-01", wait_until="networkidle")
                    single_h1 = page.locator("h1.od-entry-title")
                    expect(single_h1).to_be_visible()
                    assert "font-od-mono" in (single_h1.get_attribute("class") or "")
                    post_cover = page.locator(".od-entry-featured-image")
                    expect(post_cover).to_be_visible()
                    cover_cls = post_cover.get_attribute("class") or ""
                    assert "aspect-[21/9]" in cover_cls and "rounded-2xl" in cover_cls, cover_cls
                    expect(page.locator(".od-entry-related")).to_be_visible()
                    expect(page.locator(".od-entry-related")).to_contain_text("Wave3 Post")
                    assert page.evaluate("() => document.documentElement.scrollWidth - window.innerWidth") <= 1

                checks["public_routes_desktop_and_320px"] = "PASS"
                csp_v = page.evaluate("() => window.__odCspV || []")
                assert not page_errors and not console_errors and not bad_urls and not csp_v, (
                    page_errors, console_errors, bad_urls, csp_v
                )
                checks["zero_browser_errors"] = "PASS"
            finally:
                browser.close()
        return {"ok": True, "checks": checks}
    finally:
        if proc is not None:
            stop_server(proc)
        shutil.rmtree(tmpdir, ignore_errors=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=resolve_default_binary())
    print(json.dumps(run_suite(parser.parse_args().binary), indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
