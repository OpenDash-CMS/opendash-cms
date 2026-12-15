#!/usr/bin/env python3
"""Chrome Playwright E2E for Package 1 (Open Theme, Content & Query Freedom) CUJ 1-4."""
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
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import (  # noqa: E402
    admin_login,
    api_json,
    create_content_type_fixture,
    launch_server,
    make_png,
    stop_server,
)

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
DEFAULT_BINARY = REPO_ROOT / "cms" / "target" / "debug" / "opendash"


def write_trusted_theme(theme_dir: pathlib.Path) -> bytes:
    """Create a Package 1 trusted theme on disk (for CLI check) and return its ZIP bytes."""
    manifest = {
        "manifest_version": 1,
        "theme_id": "freedom-e2e-theme",
        "name": "Freedom E2E Theme",
        "version": "1.0.0",
        "tailwind": "runtime",
        "templates": [
            {"kind": "index", "file": "index.html"},
            {"kind": "single", "file": "single.html"},
            {"kind": "page", "file": "page.html"},
        ],
    }
    base_html = (
        "<!doctype html><html><head>"
        "<meta charset=\"utf-8\">"
        "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">"
        "{{ od_head() }}"
        "<style>@import url(\"https://fonts.example.test/demo.css\"); body { scroll-behavior: smooth; }</style>"
        "<style type=\"text/tailwindcss\">@theme { --color-soft-cream: #f5f0e6; }</style>"
        "</head><body>"
        "{% block content %}{% endblock %}"
        "{{ od_footer() }}"
        "</body></html>"
    )
    index_html = (
        "{% extends \"layouts/base.html\" %}"
        "{% block content %}<main id=\"home-main\" class=\"bg-soft-cream p-4\">"
        "<h1>Freedom Home</h1></main>{% endblock %}"
    )
    single_html = (
        "{% extends \"layouts/base.html\" %}"
        "{% block content %}"
        "<main id=\"single-main\">"
        "<div id=\"tw-theme-probe\" class=\"bg-soft-cream p-3\">Cream</div>"
        "<button id=\"od-click\" type=\"button\" onclick=\"window.__odClicked=true\">Click</button>"
        "<iframe id=\"od-frame\" srcdoc=\"<p>iframe-ok</p>\"></iframe>"
        "<article id=\"single-entry-body\">{{ od_content() }}</article>"
        "</main>"
        "{% endblock %}"
    )
    page_html = (
        "{% extends \"layouts/base.html\" %}"
        "{% block content %}"
        "<main id=\"page-main\">{{ od_content() }}"
        "<section id=\"od-tours-list\">"
        "{% set tours = od_query(\"tour\", limit=4, sort=\"menu_order_asc\") %}"
        "{% for t in tours %}"
        "<article class=\"tour-card\" data-slug=\"{{ t.slug }}\">"
        "<h2>{{ t.title }}</h2>"
        "{% if t.featured_image %}{{ od_image(t.featured_image, \"100vw\", \"w-full\") }}{% endif %}"
        "</article>"
        "{% endfor %}"
        "</section>"
        "</main>"
        "{% endblock %}"
    )
    featured_banner = (
        "<aside id=\"od-featured-banner\" class=\"bg-soft-cream p-3\">"
        "Featured Banner Part"
        "</aside>"
    )
    files = {
        "theme.json": json.dumps(manifest, indent=2),
        "layouts/base.html": base_html,
        "index.html": index_html,
        "single.html": single_html,
        "page.html": page_html,
        "template-part/featured-banner.html": featured_banner,
    }
    for rel, content in files.items():
        dest = theme_dir / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(content, encoding="utf-8")

    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zf:
        for rel, content in files.items():
            zf.writestr(rel, content)
    return buf.getvalue()


def save_general_policy_select(page, base: str, test_id: str, value: str) -> None:
    page.goto(f"{base}/admin/#/settings/general?tab=security", wait_until="domcontentloaded")
    select = page.get_by_test_id(test_id)
    expect(select).to_be_visible(timeout=20000)
    select.select_option(value)
    with page.expect_response(
        lambda r: r.url.endswith("/api/admin/settings/general") and r.request.method == "PUT"
    ) as saved:
        page.get_by_role("button", name="Save settings", exact=True).click()
    assert saved.value.status == 200, f"General settings save failed: {saved.value.text()}"
    expect(page.get_by_text("Website settings saved.")).to_be_visible(timeout=15000)


def run_suite(binary: pathlib.Path) -> dict:
    assert binary.exists(), f"Missing binary at {binary}"
    tmpdir = pathlib.Path(tempfile.mkdtemp(prefix="od-freedom-e2e-")).resolve()
    proc = None
    checks: dict[str, object] = {}
    try:
        theme_dir = tmpdir / "theme-src"
        theme_zip = write_trusted_theme(theme_dir)
        cli = subprocess.run(
            [str(binary), "check", "theme", str(theme_dir)],
            capture_output=True,
            text=True,
            check=False,
        )
        assert cli.returncode == 0, f"check theme failed: {cli.stdout}\n{cli.stderr}"
        cli_json = json.loads(cli.stdout)
        assert cli_json.get("ok") is True, cli_json
        checks["cli_check_theme"] = "PASS"

        site_root = tmpdir / "site"
        site_root.mkdir(parents=True, exist_ok=True)
        proc, base = launch_server(binary, site_root)
        port = int(base.rsplit(":", 1)[1])
        assert port != 18964, "Refusing to use reserved demo port 18964"

        with sync_playwright() as p:
            browser = p.chromium.launch(headless=True)
            ctx = browser.new_context(viewport={"width": 1440, "height": 960})
            page_errors: list[str] = []

            def handle_fonts(route):
                route.fulfill(status=200, content_type="text/css", body="/* offline stub */")

            ctx.route("https://fonts.example.test/**", handle_fonts)

            api_json(
                ctx,
                "POST",
                base,
                "/auth/setup",
                {"username": "admin", "password": "Freedom-Admin-123!"},
                expected=201,
            )
            csrf = admin_login(ctx, base, "admin", "Freedom-Admin-123!", cms_locale="en")
            site_ctx = api_json(ctx, "GET", base, "/api/admin/site-context")
            content_locale = site_ctx.get("default_content_locale") or "vi"

            # Install and activate trusted theme
            install_resp = ctx.request.post(
                f"{base}/api/admin/themes",
                headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/zip"},
                data=theme_zip,
            )
            assert install_resp.status == 201, install_resp.text()
            sel_ver = api_json(ctx, "GET", base, "/api/admin/themes")["active"]["selection_version"]
            api_json(
                ctx,
                "PUT",
                base,
                "/api/admin/themes/active",
                {"theme_id": "freedom-e2e-theme"},
                csrf,
                {"If-Match": f'"theme-selection-{sel_ver}"'},
            )

            # Seed media + tour CPT (1 published, 1 draft) for CUJ 3
            media_resp = ctx.request.post(
                f"{base}/api/admin/media",
                headers={
                    "Origin": base,
                    "X-CSRF-Token": csrf,
                    "Content-Type": "image/png",
                    "X-File-Name": "tour-cover.png",
                },
                data=make_png(seed=19, width=48, height=32),
            )
            assert media_resp.status == 201, media_resp.text()
            media = media_resp.json()

            create_content_type_fixture(
                ctx,
                base,
                csrf,
                {
                    "key": "tour",
                    "label": "Tours",
                    "singular_label": "Tour",
                    "settings": {
                        "public": True,
                        "has_archive": True,
                        "publication": "draft_publish",
                        "supports": ["editor", "featured_image", "menu_order", "excerpt"],
                    },
                },
            )
            tour_schema = api_json(ctx, "GET", base, "/api/admin/content-types/tour/entry-table")[
                "schema_token"
            ]
            api_json(
                ctx,
                "POST",
                base,
                "/api/admin/content-types/tour/entries/composite",
                {
                    "expected_schema_token": tour_schema,
                    "title": "Ha Long Bay Tour",
                    "slug": "ha-long-bay",
                    "locale": content_locale,
                    "publication_status": "published",
                    "menu_order": 1,
                    "values": {"featured_image": media["id"], "body": "<p>Published tour</p>"},
                },
                csrf,
                expected=201,
            )
            api_json(
                ctx,
                "POST",
                base,
                "/api/admin/content-types/tour/entries/composite",
                {
                    "expected_schema_token": tour_schema,
                    "title": "Secret Draft Tour",
                    "slug": "secret-draft-tour",
                    "locale": content_locale,
                    "publication_status": "draft",
                    "menu_order": 2,
                    "values": {"body": "<p>Hidden draft tour</p>"},
                },
                csrf,
                expected=201,
            )

            # Seed sample post for CUJ 1 + Builder page with core/html & core/template-part for CUJ 2/3
            post_schema = api_json(ctx, "GET", base, "/api/admin/content-types/post/entry-table")[
                "schema_token"
            ]
            sample_post = api_json(
                ctx,
                "POST",
                base,
                "/api/admin/content-types/post/entries/composite",
                {
                    "expected_schema_token": post_schema,
                    "title": "Trusted Theme Post",
                    "slug": "trusted-theme-post",
                    "locale": content_locale,
                    "publication_status": "published",
                    "values": {"body": "<p>Trusted post content</p>"},
                },
                csrf,
                expected=201,
            )["entry"]

            page_schema = api_json(ctx, "GET", base, "/api/admin/content-types/page/entry-table")[
                "schema_token"
            ]
            created_page = api_json(
                ctx,
                "POST",
                base,
                "/api/admin/content-types/page/entries/composite",
                {
                    "expected_schema_token": page_schema,
                    "title": "Freedom Landing",
                    "slug": "freedom-landing",
                    "locale": content_locale,
                    "publication_status": "published",
                    "content_mode": "builder",
                    "values": {"body": "<p>Builder placeholder</p>"},
                },
                csrf,
                expected=201,
            )["entry"]
            builder_doc = {
                "schema_version": 1,
                "blocks": [
                    {
                        "id": "html-tailwind-1",
                        "block_id": "core/html",
                        "props": {
                            "html": (
                                '<style type="text/tailwindcss">@theme { --color-brand-mint: #10b981; }</style>'
                                '<div id="tw-html-probe" class="bg-brand-mint p-4">Mint Probe</div>'
                            )
                        },
                    },
                    {
                        "id": "part-banner-1",
                        "block_id": "core/template-part",
                        "props": {"part_key": "featured-banner"},
                    },
                ],
            }
            api_json(
                ctx,
                "PUT",
                base,
                f'/api/admin/entries/page/{created_page["id"]}/builder',
                builder_doc,
                csrf,
                {"If-Match": f'"v{created_page["version"]}"'},
            )

            page = ctx.new_page()
            page.on("pageerror", lambda err: page_errors.append(str(err)))

            # --- CUJ 1: Trusted theme + Public CSP off/strict toggle + /admin strict CSP ---
            sample_post_path = sample_post.get("public_url") or f"/{sample_post['slug']}"
            pub_resp = ctx.request.get(f"{base}{sample_post_path}")
            assert pub_resp.status == 200, pub_resp.text()
            pub_headers = {k.lower(): v for k, v in pub_resp.headers.items()}
            assert "content-security-policy" not in pub_headers, pub_headers
            admin_resp = ctx.request.get(f"{base}/admin/")
            assert admin_resp.status == 200
            admin_headers = {k.lower(): v for k, v in admin_resp.headers.items()}
            assert "content-security-policy" in admin_headers, admin_headers

            page.goto(f"{base}{sample_post_path}", wait_until="domcontentloaded")
            expect(page.locator("#od-frame")).to_be_visible()
            page.locator("#od-click").click()
            assert page.evaluate("window.__odClicked === true"), "onclick did not run under public_csp_mode=off"

            save_general_policy_select(page, base, "public-csp-mode-select", "strict")
            strict_resp = ctx.request.get(f"{base}{sample_post_path}")
            assert strict_resp.status == 200
            strict_headers = {k.lower(): v for k, v in strict_resp.headers.items()}
            assert "content-security-policy" in strict_headers, strict_headers

            save_general_policy_select(page, base, "public-csp-mode-select", "off")
            off_resp = ctx.request.get(f"{base}{sample_post_path}")
            assert "content-security-policy" not in {
                k.lower(): v for k, v in off_resp.headers.items()
            }
            checks["cuj1_trusted_theme_and_csp_toggle"] = "PASS"

            # --- CUJ 2 & CUJ 3: Tailwind v4 Runtime, core/html raw render, core/template-part, od_query, Studio iframe ---
            landing_path = created_page.get("public_url") or f"/{created_page['slug']}"
            landing_url = f"{base}{landing_path}"
            landing_resp = ctx.request.get(landing_url)
            assert landing_resp.status == 200, landing_resp.text()
            landing_html = landing_resp.text()
            runtime_match = re.search(
                r'(/assets/opendash-tailwind-runtime\.js\?v=[A-Za-z0-9_-]+)', landing_html
            )
            assert runtime_match, "Missing /assets/opendash-tailwind-runtime.js?v=... script tag"
            runtime_url = f"{base}{runtime_match.group(1)}"
            rt_200 = ctx.request.get(runtime_url)
            assert rt_200.status == 200
            etag = rt_200.headers.get("etag") or rt_200.headers.get("ETag")
            assert etag, "Missing ETag on tailwind runtime asset"
            rt_304 = ctx.request.get(runtime_url, headers={"If-None-Match": etag})
            assert rt_304.status == 304, f"Expected 304 Not Modified, got {rt_304.status}"

            # Verify core/html outputs raw markup inside the Builder root without any block wrapper <div>
            assert re.search(
                r'<div data-builder-version="1">\s*<style type="text/tailwindcss">@theme \{ --color-brand-mint: #10b981; \}</style><div id="tw-html-probe"',
                landing_html,
            ), f"core/html should render raw without an extra block wrapper <div>; got: {landing_html[:900]}"
            assert 'data-block-id="core/html"' not in landing_html

            # Verify CUJ 3 on public landing page
            assert "Featured Banner Part" in landing_html
            assert "Ha Long Bay Tour" in landing_html
            assert "Secret Draft Tour" not in landing_html
            assert "<img" in landing_html or "<picture" in landing_html

            page.goto(landing_url, wait_until="domcontentloaded")
            expect(page.locator("#tw-html-probe")).to_have_css(
                "background-color", "rgb(16, 185, 129)", timeout=20000
            )
            expect(page.locator("#od-featured-banner")).to_have_css(
                "background-color", "rgb(245, 240, 230)", timeout=20000
            )
            expect(page.locator("#od-tours-list img").first).to_be_visible()

            # Verify Studio Live Preview iframe & core/html plain textarea inspector
            page.goto(f"{base}/admin/#/studio/entry/page/{created_page['id']}", wait_until="domcontentloaded")
            expect(page.get_by_test_id("studio-builder-core")).to_be_visible(timeout=20000)
            node_row = page.get_by_test_id("studio-tree-node-html-tailwind-1")
            expect(node_row).to_be_visible(timeout=20000)
            node_row.get_by_role("treeitem").dblclick()
            html_textarea = page.get_by_role("textbox", name="HTML Code", exact=True)
            expect(html_textarea).to_be_visible(timeout=15000)
            assert html_textarea.evaluate("el => el.tagName") == "TEXTAREA"
            assert "tw-html-probe" in html_textarea.input_value()

            canvas = page.frame_locator("iframe#canvas")
            expect(canvas.locator("#tw-html-probe")).to_have_css(
                "background-color", "rgb(16, 185, 129)", timeout=25000
            )
            expect(canvas.locator("#od-featured-banner")).to_have_css(
                "background-color", "rgb(245, 240, 230)", timeout=25000
            )
            checks["cuj2_tailwind_runtime_and_studio_preview"] = "PASS"
            checks["cuj3_template_part_and_od_query"] = "PASS"

            # --- CUJ 4: >40 KiB TinyMCE RichText + AdminOnly author-role isolation ---
            long_post = api_json(
                ctx,
                "POST",
                base,
                "/api/admin/content-types/post/entries/composite",
                {
                    "expected_schema_token": post_schema,
                    "title": "Long HTML Post",
                    "slug": "long-html-post",
                    "locale": content_locale,
                    "publication_status": "published",
                    "values": {"body": "<p>Initial short body</p>"},
                },
                csrf,
                expected=201,
            )["entry"]
            filler = "<p>OpenDash long article paragraph content block for unfiltered 45KB threshold check.</p>" * 520
            long_html = (
                '<section class="promo-band"><details open><summary>FAQ</summary>'
                '<iframe srcdoc="<p>embed</p>"></iframe></details></section>' + filler
            )
            assert len(long_html.encode("utf-8")) > 45_000

            page.goto(f"{base}/admin/#/posts/{long_post['id']}/edit", wait_until="domcontentloaded")
            editor_box = page.get_by_test_id("inline-richtext-editor").first
            expect(editor_box).to_be_visible(timeout=20000)
            editor_box.get_by_role("button", name="HTML", exact=True).click()
            html_box = editor_box.locator("textarea").first
            expect(html_box).to_be_visible(timeout=10000)
            html_box.fill(long_html)
            editor_box.get_by_role("button", name="Preview", exact=True).click()
            page.wait_for_function(
                "() => Boolean(window.tinymce && tinymce.get().some(e => e.initialized && e.getContent().includes('promo-band')))",
                timeout=20000,
            )
            with page.expect_response(
                lambda r: "/composite" in r.url and r.request.method == "PUT"
            ) as saved_long:
                page.get_by_test_id("publish-box-primary-action").click()
            assert saved_long.value.status == 200, saved_long.value.text()

            long_post_path = long_post.get("public_url") or f"/{long_post['slug']}"
            long_resp = ctx.request.get(f"{base}{long_post_path}")
            assert long_resp.status == 200
            long_rendered = long_resp.text()
            assert len(long_rendered.encode("utf-8")) > 45_000
            assert '<section class="promo-band">' in long_rendered
            assert "<details open" in long_rendered
            assert "<iframe" in long_rendered

            # Create Editor user & capture an Editor post written under AdminAndEditor before AdminOnly switch
            api_json(
                ctx,
                "POST",
                base,
                "/api/admin/users",
                {
                    "username": "freedom_editor",
                    "password": "Freedom-Editor-123!",
                    "role": "editor",
                },
                csrf,
                expected=201,
            )
            editor_ctx = browser.new_context(viewport={"width": 1280, "height": 800})
            editor_csrf = admin_login(editor_ctx, base, "freedom_editor", "Freedom-Editor-123!")
            pre_switch_editor_post = api_json(
                editor_ctx,
                "POST",
                base,
                "/api/admin/content-types/post/entries/composite",
                {
                    "expected_schema_token": post_schema,
                    "title": "Editor Pre-Switch Raw Post",
                    "slug": "editor-preswitch-raw",
                    "locale": content_locale,
                    "publication_status": "published",
                    "values": {
                        "body": '<script>window.__preSwitchEditor=1;</script><iframe srcdoc="<p>pre</p>"></iframe><p>PreSwitchKeep</p>'
                    },
                },
                editor_csrf,
                expected=201,
            )["entry"]

            # Toggle Unfiltered HTML -> Admin Only and verify Admin vs Editor isolation (save + render + metadata PATCH)
            save_general_policy_select(page, base, "unfiltered-html-policy-select", "admin_only")
            admin_raw = api_json(
                ctx,
                "POST",
                base,
                "/api/admin/content-types/post/entries/composite",
                {
                    "expected_schema_token": post_schema,
                    "title": "Admin Raw Under AdminOnly",
                    "slug": "admin-raw-only",
                    "locale": content_locale,
                    "publication_status": "published",
                    "values": {
                        "body": '<script>window.__adminRaw=1;</script><iframe srcdoc="<p>adm</p>"></iframe><p>AdminRawBody</p>'
                    },
                },
                csrf,
                expected=201,
            )["entry"]

            editor_post = api_json(
                editor_ctx,
                "POST",
                base,
                "/api/admin/content-types/post/entries/composite",
                {
                    "expected_schema_token": post_schema,
                    "title": "Editor Filtered Under AdminOnly",
                    "slug": "editor-filtered-only",
                    "locale": content_locale,
                    "publication_status": "published",
                    "values": {
                        "body": '<script>window.__editorBlocked=1;</script><iframe srcdoc="<p>ed</p>"></iframe><p>EditorSafeBody</p>'
                    },
                },
                editor_csrf,
                expected=201,
            )["entry"]

            # Editor updating metadata on Admin-authored post under AdminOnly must preserve Admin's raw HTML
            api_json(
                editor_ctx,
                "PATCH",
                base,
                f'/api/admin/content-types/post/entries/{admin_raw["id"]}/metadata',
                {"expected_schema_token": post_schema, "title": "Admin Raw Renamed By Editor"},
                editor_csrf,
                {"If-Match": f'"v{admin_raw["version"]}"'},
            )
            editor_ctx.close()

            admin_raw_path = admin_raw.get("public_url") or f"/{admin_raw['slug']}"
            admin_pub = ctx.request.get(f"{base}{admin_raw_path}").text()
            assert "Admin Raw Renamed By Editor" in admin_pub
            assert "<script>window.__adminRaw=1;</script>" in admin_pub
            assert "<iframe" in admin_pub
            page.goto(f"{base}{admin_raw_path}", wait_until="domcontentloaded")
            assert page.evaluate("window.__adminRaw === 1")

            for checked_path, expected_text, stored_body in [
                (
                    editor_post.get("public_url") or f"/{editor_post['slug']}",
                    "EditorSafeBody",
                    editor_post["values"]["body"],
                ),
                (
                    pre_switch_editor_post.get("public_url") or f"/{pre_switch_editor_post['slug']}",
                    "PreSwitchKeep",
                    "",
                ),
            ]:
                pub_html = ctx.request.get(f"{base}{checked_path}").text()
                body_match = re.search(
                    r'<article id="single-entry-body">(.*?)</article>',
                    pub_html,
                    re.DOTALL,
                )
                assert body_match, f"Missing single-entry-body container for {checked_path}"
                rendered_body = body_match.group(1)
                assert expected_text in rendered_body
                assert "<script" not in rendered_body.lower()
                assert "<iframe" not in rendered_body.lower()
                if stored_body:
                    assert "<script" not in stored_body.lower()
                    assert "<iframe" not in stored_body.lower()
            page.goto(f"{base}{editor_post.get('public_url') or '/' + editor_post['slug']}", wait_until="domcontentloaded")
            assert page.evaluate("window.__editorBlocked") is None
            page.goto(
                f"{base}{pre_switch_editor_post.get('public_url') or '/' + pre_switch_editor_post['slug']}",
                wait_until="domcontentloaded",
            )
            assert page.evaluate("window.__preSwitchEditor") is None
            checks["cuj4_long_tinymce_and_admin_only_isolation"] = "PASS"

            assert not page_errors, f"Unexpected browser page errors: {page_errors}"
            browser.close()
        return {"ok": True, "checks": checks}
    finally:
        if proc is not None:
            stop_server(proc)
        shutil.rmtree(tmpdir, ignore_errors=True)


def main() -> int:
    parser = argparse.ArgumentParser(description="Package 1 Chrome Playwright E2E checks.")
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BINARY)
    args = parser.parse_args()
    result = run_suite(args.binary)
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
