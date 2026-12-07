#!/usr/bin/env python3
"""Playwright Chrome E2E verification for opendashcms-theme across CUJ 1-6."""
import argparse
import json
from pathlib import Path
import tempfile
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import admin_login, api_json
from opendashcms_site import ROOT
from opendashcms_site.api import API, free_port, running_server
from opendashcms_site.receipts import load_receipt
from opendashcms_site.seed import seed

CANARY = 'CANARY_UNPUBLISHED_OPENDASHCMS_TOKEN'


def _no_horizontal_overflow(page, label):
    overflow = page.evaluate('document.documentElement.scrollWidth - document.documentElement.clientWidth')
    assert overflow <= 0, f'Horizontal overflow ({overflow}px) on {label}'


def _assert_surface_clean(page, base, path, errors, console_errors, bad_responses):
    errors.clear()
    console_errors.clear()
    bad_responses.clear()
    resp = page.goto(base + path, wait_until='networkidle')
    assert resp is not None and resp.status == 200, (path, resp.status if resp else None)
    expect(page.locator('main h1:visible').first).to_be_visible()
    html = page.content()
    assert CANARY not in html, f'Draft canary leaked on {path}'
    page.evaluate('document.fonts.ready')
    assert page.evaluate('Array.from(document.images).every(i => (i.loading === "lazy" && !i.complete) || (i.complete && i.naturalWidth > 0))')
    assert not page.evaluate('window.__csp || []'), f'CSP violation on {path}'
    assert not bad_responses, f'Failed responses on {path}: {bad_responses}'
    assert not errors, f'Page errors on {path}: {errors}'
    assert not console_errors, f'Console errors on {path}: {console_errors}'
    external = page.evaluate(
        '() => performance.getEntriesByType("resource").map(e => e.name).filter(u => !u.startsWith(location.origin) && !u.startsWith("data:"))',
    )
    assert not external, f'Unexpected external requests on {path}: {external}'
    _no_horizontal_overflow(page, path)


def run_e2e(binary):
    binary = Path(binary).resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        tmp_base = Path(tmp).resolve()
        site, result = seed(binary, 'e2e-suite', runtime_base=tmp_base)
        receipt = load_receipt(site)
        port = free_port()
        assert port != 18766

        with running_server(binary, site, port) as api, sync_playwright() as pw:
            try:
                browser = pw.chromium.launch(channel='chrome', headless=True)
            except Exception:
                browser = pw.chromium.launch(headless=True)

            try:
                ctx = browser.new_context(viewport={'width': 1440, 'height': 900})
                ctx.grant_permissions(['clipboard-read', 'clipboard-write'], origin=api.base)
                page = ctx.new_page()

                loaded_paths = set()
                errors, console_errors, bad_responses = [], [], []
                page.on('response', lambda r: loaded_paths.add(urlsplit(r.url).path) if r.status < 400 else (bad_responses.append((r.status, r.url)) if not r.url.endswith('/favicon.ico') else None))
                page.on('pageerror', lambda err: errors.append(str(err)))
                page.on('console', lambda msg: console_errors.append((msg.text, msg.location)) if msg.type == 'error' and not msg.location.get('url', '').endswith('/favicon.ico') else None)
                page.add_init_script("document.addEventListener('securitypolicyviolation', e => (window.__csp ||= []).push(e.violatedDirective))")

                post_slug = 'post:introducing-opendashcms-theme-v1'
                surfaces = [
                    '/',
                    '/features',
                    '/templates',
                    '/templates/hero-split-token',
                    '/template-category/hero',
                    '/template-collection/token-first-starter',
                    '/theme-catalog',
                    '/theme-category/official',
                    '/theme-catalog/opendash-starter',
                    '/plugins',
                    '/plugin-category/seo-analytics',
                    '/plugins/seo-sitemap-helper',
                    '/releases',
                    '/releases/opendash-v0-2-0',
                    '/docs',
                    '/docs/quickstart',
                    '/docs/theme-format-v1',
                    '/docs-section/getting-started',
                    '/blog',
                    receipt['routes'][post_slug],
                    '/download',
                ]
                for path in surfaces:
                    _assert_surface_clean(page, api.base, path, errors, console_errors, bad_responses)
                    if path == '/templates':
                        expect(page.locator('[data-cloud-card]').first).to_be_visible(timeout=10000)
                        assert page.locator('[data-cloud-card]').count() >= 24, (
                            f'Expected >= 24 cloud cards on /templates, got {page.locator("[data-cloud-card]").count()}'
                        )
                    if path == '/download':
                        expect(page.locator('main')).to_contain_text('0.2.0', timeout=5000)

                expected_assets = {
                    '/themes/opendashcms-theme/assets/style.css',
                    '/themes/opendashcms-theme/assets/site.mjs',
                    '/themes/opendashcms-theme/assets/docs-reader.mjs',
                    '/themes/opendashcms-theme/assets/code-copy.mjs',
                    '/themes/opendashcms-theme/assets/docs-search.mjs',
                    '/themes/opendashcms-theme/assets/fonts/inter-latin-vietnamese.woff2',
                }
                assert expected_assets <= loaded_paths, sorted(expected_assets - loaded_paths)

                # Verify 3-col docs reader features: TOC, Vietnamese + duplicate IDs, Copy, and Pager.
                _assert_surface_clean(page, api.base, '/docs/quickstart', errors, console_errors, bad_responses)
                assert page.locator('[data-odc-toc] a').count() >= 3
                assert page.locator('#configuration').count() == 1
                assert page.locator('#configuration-2').count() == 1
                expect(page.locator('[data-odc-pager]')).to_be_visible()
                assert page.locator('[data-odc-pager] a').count() >= 1
                first_copy = page.locator('.odc-copy-btn').first
                first_copy.click()
                expect(page.locator('[data-odc-copy-status]')).to_contain_text('Copied')

                _assert_surface_clean(page, api.base, '/docs/theme-format-v1', errors, console_errors, bad_responses)
                assert page.locator('#cau-hinh-tieng-viet-locale-prefix').count() == 1

                # Verify Cmd+K search modal keyboard flow & draft canary exclusion.
                _assert_surface_clean(page, api.base, '/', errors, console_errors, bad_responses)
                page.locator('[data-odc-search-open]').first.click()
                expect(page.locator('[data-odc-search-modal]')).to_be_visible()
                page.locator('[data-odc-search-input]').fill('Quickstart')
                expect(page.locator('[data-odc-search-results] a').first).to_be_visible()
                page.locator('[data-odc-search-input]').press('ArrowDown')
                expect(page.locator('[data-odc-search-results] a[aria-selected="true"]')).to_have_count(1)
                page.keyboard.press('Escape')
                expect(page.locator('[data-odc-search-modal]')).not_to_be_visible()

                anon = API(api.base)
                search_canary = anon.json('GET', f'/api/public/search?s={CANARY}&limit=10')
                assert len(search_canary.get('items', [])) == 0
                hidden_routes = [
                    '/docs/draft-secret-doc',
                    '/templates/draft-secret-template',
                    '/theme-catalog/draft-secret-theme',
                    '/plugins/draft-secret-plugin',
                    '/releases/draft-secret-release',
                    '/draft-secret-post',
                    '/non-existent-route',
                ]
                for hidden in hidden_routes:
                    _, _hdrs = anon.request('GET', hidden, expected=(404,))

                # JS-disabled static rendering, SSR entry-nav, and /?s= search fallback.
                no_js_ctx = browser.new_context(viewport={'width': 1440, 'height': 900}, java_script_enabled=False)
                no_js_page = no_js_ctx.new_page()
                assert no_js_page.goto(api.base + '/docs/quickstart').status == 200
                expect(no_js_page.locator('.odc-docs-sidebar [data-odc-sidebar-open="true"] ul').first).to_be_visible()
                expect(no_js_page.locator('.odc-entry-nav-slot a').first).to_be_visible()
                assert no_js_page.goto(api.base + '/?s=Quickstart').status == 200
                assert 'Quickstart' in no_js_page.locator('main').inner_text()
                no_js_ctx.close()

                # Responsive breakpoints (1024x768, 390x844, 320x700) & mobile sidebar drawer.
                for width, height in [(1024, 768), (390, 844), (320, 700)]:
                    page.set_viewport_size({'width': width, 'height': height})
                    for p in ['/', '/features', '/templates', '/theme-catalog', '/plugins', '/releases', '/docs/quickstart', '/blog', '/download']:
                        _assert_surface_clean(page, api.base, p, errors, console_errors, bad_responses)
                    if width <= 768:
                        page.goto(api.base + '/docs/quickstart', wait_until='networkidle')
                        page.locator('button[data-odc-sidebar-open]').click()
                        expect(page.locator('[data-odc-sidebar].is-open')).to_be_visible()
                        page.keyboard.press('Escape')
                        expect(page.locator('[data-odc-sidebar].is-open')).to_have_count(0)

                # Admin login, Studio Mode 2 check, and Theme Options persistence.
                page.set_viewport_size({'width': 1440, 'height': 900})
                admin = receipt['credentials']['admin']
                csrf = admin_login(ctx, api.base, **admin, cms_locale='en')
                home_id = receipt['entries']['page:home']['id']
                assert page.goto(f'{api.base}/admin/#/studio/entry/page/{home_id}', wait_until='domcontentloaded').status == 200
                expect(page.locator('body')).to_contain_text('Editing OpenDash CMS — Single Rust Binary CMS', timeout=15000)
                expect(page.frame_locator('main iframe').locator('h1').first).to_contain_text('rebuilt as a single Rust binary', timeout=15000)

                page.goto(f'{api.base}/admin/#/studio/options/theme/default', wait_until='domcontentloaded')
                expect(page.locator('body')).to_contain_text('Version Badge', timeout=15000)

                cur_opts = ctx.request.get(f'{api.base}/api/themes/opendashcms-theme/options')
                assert cur_opts.status == 200
                etag = cur_opts.headers['etag']
                merged_vals = {**cur_opts.json()['values'], 'version_badge': 'v0.2-e2e'}
                api_json(
                    ctx,
                    'PUT',
                    api.base,
                    '/api/themes/opendashcms-theme/options',
                    {'values': merged_vals},
                    csrf,
                    {'If-Match': etag},
                )
                page.goto(api.base + '/', wait_until='networkidle')
                expect(page.locator('.odc-version-pill').first).to_have_text('v0.2-e2e')

                ctx.close()
            finally:
                browser.close()

    return {'status': 'PASS', 'surfaces': len(surfaces), 'counts': result['counts']}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=ROOT / 'cms/target/debug/opendash')
    args = parser.parse_args()
    report = run_e2e(args.binary)
    print(report)


if __name__ == '__main__':
    main()
