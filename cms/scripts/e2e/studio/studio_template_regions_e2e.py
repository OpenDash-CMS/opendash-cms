#!/usr/bin/env python3
"""Actual five-target Studio layout edits and theme isolation on a disposable site."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import copy
import io
import json
import pathlib
import os
import subprocess
import time
import urllib.request
import re
import tempfile
import urllib.parse
import zipfile
from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, confirm_dialog, free_port, make_png, stop_server

TARGETS = ['part:header', 'part:footer', 'single', 'index', 'archive']


def launch_studio_server(binary, root, log):
    root = root.resolve()
    port = free_port()
    assert port != 18766
    base = f'http://127.0.0.1:{port}'
    env = os.environ.copy()
    env.update(OPENDASH_SITE_ROOT=str(root), OPENDASH_DB_PATH=str(root / 'database/opendash.sqlite'), OPENDASH_PORT=str(port))
    env.pop('OPENDASH_PUBLIC_ORIGIN', None)
    with log.open('w') as output:
        process = subprocess.Popen([str(binary)], env=env, stdout=output, stderr=output)
    try:
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline:
            if process.poll() is not None:
                raise AssertionError(f'Native server exited {process.returncode}; see {log}')
            try:
                with urllib.request.urlopen(base + '/api/health', timeout=1) as response:
                    if response.status == 200:
                        return process, base
            except (OSError, TimeoutError):
                time.sleep(0.2)
        raise AssertionError(f'Native server health timed out; see {log}')
    except BaseException:
        stop_server(process)
        raise


def document(ctx, base, key):
    return api_json(ctx, 'GET', base, '/api/admin/studio/template-document?' + urllib.parse.urlencode({'target': key}))


def mutation(ctx, method, base, path, payload, csrf, extra=None, expected=200):
    headers = {'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'application/json', **(extra or {})}
    response = ctx.request.fetch(base + path, method=method, data=json.dumps(payload), headers=headers)
    assert response.status == expected, (method, path, response.status, response.text()[:2000])
    return response.json() if expected < 400 else {'error': response.text()}


def save(ctx, base, csrf, source, ast, expected=201, token=None, version=None):
    checked = mutation(ctx, 'POST', base, '/api/admin/studio/preview', {'target': source['target'], 'document': ast}, csrf)
    return mutation(ctx, 'PUT', base, '/api/admin/template-overrides', {
        'target': source['target'], 'document': ast, 'region_key': source['region_key'],
        'source_token': source['source_token'] if token is None else token,
        'candidate_token': checked.get('candidate_token', ''),
    }, csrf, {'If-Match': f'"v{version}"'} if version else None, expected=expected)


def reset(ctx, base, csrf, source, expected=200):
    return mutation(ctx, 'POST', base, f'/api/admin/template-overrides/{source["override_id"]}/reset',
                    {'source_token': source['source_token']}, csrf,
                    {'If-Match': f'"v{source["version"]}"'}, expected=expected)


def change(ast, label, padding=53):
    ast = copy.deepcopy(ast)
    root = ast['blocks'][0]
    root.setdefault('meta', {})['name'] = label
    root['meta']['html_id'] = 'studio-' + re.sub('[^a-z0-9]+', '-', label.lower()).strip('-')
    values = root.setdefault('props', {}).get('padding', {})
    desktop = dict(values.get('desktop', values))
    desktop['top'] = padding
    root['props']['padding'] = {'desktop': desktop}
    return ast


def assert_saved_document(requested, saved, opened):
    # Save intentionally strips schema-default props; the returned canonical AST
    # is the persistence contract. Explicit edits and the complete node tree must survive.
    def shape(nodes):
        return [(node['id'], node['block_id'], shape(node.get('children', []))) for node in nodes]
    assert opened['document'] == saved['ast_json']
    assert opened['override_id'] == saved['id'] and opened['version'] == saved['version']
    assert shape(opened['document']['blocks']) == shape(requested['blocks'])
    actual, wanted = opened['document']['blocks'][0], requested['blocks'][0]
    assert actual['props']['padding']['desktop']['top'] == wanted['props']['padding']['desktop']['top']
    assert actual['meta']['name'] == wanted['meta']['name']
    assert actual['meta']['html_id'] == wanted['meta']['html_id']


def fixture_theme(theme_id, header_image=None):
    # Keep the shipped block sources; remove more-specific roots so the exact
    # generic Single/Archive targets under test also win the public routes.
    root = pathlib.Path(__file__).resolve().parents[3] / 'crates/opendash-server/src/builtin_themes/opendash-starter'
    manifest = json.loads((root / 'theme.json').read_text())
    old_id = manifest['theme_id']
    manifest['theme_id'] = theme_id
    manifest['name'] = 'Isolated ' + theme_id
    excluded_roots = {item['file'] for item in manifest['templates'] if item.get('content_type')}
    manifest['templates'] = [item for item in manifest['templates'] if not item.get('content_type')]
    out = io.BytesIO()
    with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as package:
        for path in root.rglob('*'):
            if not path.is_file() or path.suffix.lower() == '.md' or path.name.startswith('.'):
                continue
            relative = path.relative_to(root).as_posix()
            if relative in excluded_roots:
                continue
            if relative == 'theme.json':
                package.writestr(relative, json.dumps(manifest).replace(old_id + '/', theme_id + '/'))
            elif header_image and relative == manifest['parts']['header']:
                raw = path.read_text().replace(old_id + '/', theme_id + '/')
                payload = {'id': 'header-photo', 'props': {'image': header_image, 'alt': 'Source only'}}
                marker = '<!-- od:core/image ' + json.dumps(payload) + ' /-->'
                package.writestr(relative, raw.replace('<!-- /od:core/column -->', marker + '<!-- /od:core/column -->', 1))
            elif path.suffix in ['.json', '.html', '.css']:
                package.writestr(relative, path.read_text().replace(old_id + '/', theme_id + '/'))
            else:
                package.writestr(relative, path.read_bytes())
        if manifest.get('screenshot') and not (root / manifest['screenshot']).is_file():
            package.writestr(manifest['screenshot'], make_png())
    return out.getvalue()


def install(ctx, base, csrf, theme_id, header_image=None):
    response = ctx.request.post(base + '/api/admin/themes', data=fixture_theme(theme_id, header_image), headers={
        'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'application/zip'})
    assert response.status == 201, response.text()
    return {'theme_id': theme_id, 'revision_id': response.json().get('revision_id')}


def activate(ctx, base, csrf, selection):
    current = api_json(ctx, 'GET', base, '/api/admin/themes')
    if current.get('storage_format') == 2:
        payload = {'theme_id': selection['theme_id']}
        version = f'"theme-selection-{current["active"]["selection_version"]}"'
    else:
        payload = {'revision_id': selection['revision_id']}
        version = f'"v{current["version"]}"'
    api_json(ctx, 'PUT', base, '/api/admin/themes/active', payload, csrf, {'If-Match': version})


def seed_content(ctx, base, csrf):
    records = {}
    for kind in ['post', 'page']:
        entry = api_json(ctx, 'POST', base, f'/api/admin/content-types/{kind}/entries', {
            'title': f'Studio published {kind}', 'slug': f'studio-layout-{kind}',
            'values': {'body': f'<p>Original {kind} content must survive every layout edit.</p>'},
        }, csrf, expected=201)
        published = api_json(ctx, 'POST', base, f'/api/admin/content-types/{kind}/entries/{entry["id"]}/publication',
                             {'status': 'published'}, csrf, {'If-Match': f'"v{entry["version"]}"'})
        table = api_json(ctx, 'GET', base, f'/api/admin/content-types/{kind}/entry-table?limit=100')
        row = next(item for item in table['items'] if item['id'] == entry['id'])
        records[kind] = {'id': entry['id'], 'record': published,
                         'url': urllib.parse.urlsplit(row['public_url']).path}
    return records


def open_studio(page, base, key, post_path=None):
    page.bring_to_front()
    page.goto(base + '/admin/#/studio/templates/' + urllib.parse.quote(key, safe=''))
    expect(page.get_by_test_id('studio-panel-template-editor')).to_be_visible()
    expect(page.get_by_test_id('studio-builder-core')).to_be_visible()
    if key == 'single' and post_path:
        # Studio selects a published sample automatically. Verify the exact target.
        link = page.get_by_test_id('studio-sidebar-footer').get_by_role('link', name='Open public page')
        expect(link).to_have_attribute('href', urllib.parse.urljoin(base, post_path), timeout=20000)
    frame = page.frame_locator('iframe#canvas')
    expect(frame.locator('html')).to_have_count(1, timeout=15000)
    expect(frame.locator('head')).to_have_count(1)
    expect(frame.locator('body')).to_have_count(1)
    return frame


def inner_for_root(surface, root_id, html_id=None):
    selector = f'#{html_id}' if html_id else f'[data-node-id="{root_id}"]'
    return surface.locator(selector + ' > .od-section-inner').first


def assert_padding(surface, html_id, pixels):
    inner = inner_for_root(surface, '', html_id)
    expect(inner).to_be_visible(timeout=15000)
    inner.scroll_into_view_if_needed()
    expect(inner).to_have_css('padding-top', f'{pixels}px', timeout=15000)
    return inner


def assert_public(public_page, base, path, html_id, pixels):
    public_page.bring_to_front()
    response = public_page.goto(base + path)
    assert response.status == 200, (path, response.status, response.text()[:4000])
    expect(public_page.locator('html')).to_have_count(1)
    expect(public_page.locator('head')).to_have_count(1)
    expect(public_page.locator('body')).to_have_count(1)
    return assert_padding(public_page, html_id, pixels)


def run(binary, artifacts, public_checks=True):
    artifacts.mkdir(parents=True, exist_ok=True)
    checks = {} if public_checks else {'public_render_checks': 'NOT RUN (--ui-only diagnostic mode)'}
    with tempfile.TemporaryDirectory(prefix='opendash-template-regions-') as directory:
        process, base = launch_studio_server(binary, pathlib.Path(directory), artifacts / 'native-server.log')
        assert not base.endswith(':18766')
        try:
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch(channel='chrome', headless=True)
                ctx = browser.new_context(viewport={'width': 1440, 'height': 1000})
                api_json(ctx, 'POST', base, '/auth/setup', {'username': 'admin', 'password': 'Template-Regions-123!'}, expected=201)
                csrf = admin_login(ctx, base, 'admin', 'Template-Regions-123!', cms_locale='en')
                a = install(ctx, base, csrf, 'studio-region-a')
                activate(ctx, base, csrf, a)
                records = seed_content(ctx, base, csrf)
                paths = {'part:header': '/', 'part:footer': '/', 'single': records['post']['url'], 'index': '/', 'archive': '/posts'}
                entry_before = {kind: api_json(ctx, 'GET', base, f'/api/admin/content-types/{kind}/entries/{item["id"]}')
                                for kind, item in records.items()}
                before = api_json(ctx, 'GET', base, '/api/admin/template-overrides')
                defaults = {key: document(ctx, base, key) for key in TARGETS}
                assert api_json(ctx, 'GET', base, '/api/admin/template-overrides') == before
                for key, source in defaults.items():
                    assert source['editable'] and source['document']['blocks'], (key, source)
                    assert source['override_id'] is None and source['version'] is None
                    assert source['region_key'] == (None if key.startswith('part:') else 'main')
                    assert re.fullmatch('[0-9a-f]{64}', source['source_token'])
                checks['zero_write_open_actual_trees'] = 'PASS'

                page, public_page = ctx.new_page(), ctx.new_page()
                network_log = artifacts / 'studio-network.jsonl'
                network_log.write_text('')
                def record_response(response):
                    if '/api/admin/studio/' not in response.url:
                        return
                    item = {'url': response.url, 'status': response.status}
                    if response.request.method == 'POST':
                        item['target'] = response.request.post_data_json.get('target')
                    if response.status >= 400:
                        item['body'] = response.text()[:2000]
                    with network_log.open('a') as output:
                        output.write(json.dumps(item) + '\n')
                page.on('response', record_response)
                try:
                    for index, key in enumerate(TARGETS):
                        source = defaults[key]
                        root_id = source['document']['blocks'][0]['id']
                        html_id = 'studio-ui-' + key.replace(':', '-')
                        pixels = 37 + index * 2  # Distinct non-preset values exercise the scoped CSS path.
                        frame = open_studio(page, base, key, records['post']['url'])
                        expect(page.get_by_test_id('studio-template-save-status')).to_have_text('Using theme default', timeout=15000)
                        expect(page.get_by_test_id('studio-save-btn')).to_be_disabled()
                        assert page.get_by_test_id('studio-init-template-override').count() == 0
                        assert page.get_by_test_id('studio-replace-html-part').count() == 0
                        before_inner = inner_for_root(frame, root_id)
                        expect(before_inner).to_be_visible(timeout=15000)
                        baseline_padding = before_inner.evaluate('node=>getComputedStyle(node).paddingTop')
                        page.get_by_role('button', name=re.compile('^Open actions for ')).first.click()
                        page.get_by_role('menuitem', name='Edit', exact=True).click()
                        page.get_by_test_id('field-spacing-padding-mode-sides').click()
                        page.get_by_test_id('field-spacing-padding-unit-px').click()
                        page.get_by_test_id('field-spacing-padding-top').fill(str(pixels))
                        page.get_by_text('Block attributes & visibility', exact=True).click()
                        page.get_by_role('textbox', name='HTML anchor ID', exact=True).fill(html_id)
                        expect(page.get_by_test_id('studio-save-btn')).to_be_enabled()
                        expect(page.get_by_test_id('studio-template-save-status')).to_have_text('Unsaved changes', timeout=15000)
                        assert_padding(frame, html_id, pixels)
                        page.screenshot(path=str(artifacts / f'{html_id}-dirty-preview.png'))
                        page.get_by_test_id('studio-save-btn').click()
                        expect(page.get_by_test_id('studio-template-save-status')).to_have_text('All changes saved', timeout=15000)
                        opened = document(ctx, base, key)
                        assert opened['document']['blocks'][0]['props']['padding']['desktop']['top'] == pixels
                        if public_checks:
                            assert_public(public_page, base, paths[key], html_id, pixels)
                            public_page.screenshot(path=str(artifacts / f'{html_id}-saved-public.png'))
                        frame = open_studio(page, base, key, records['post']['url'])
                        expect(page.get_by_test_id('studio-template-save-status')).to_have_text('All changes saved', timeout=15000)
                        expect(page.get_by_test_id('studio-save-btn')).to_be_disabled()
                        assert_padding(frame, html_id, pixels)
                        page.get_by_test_id('studio-more-menu-btn').click()
                        page.get_by_test_id('studio-reset-btn').click()
                        confirm_dialog(page)
                        expect(page.get_by_test_id('studio-template-save-status')).to_have_text('Using theme default', timeout=15000)
                        restored = document(ctx, base, key)
                        assert restored['document'] == source['document'] and restored['override_id'] is None
                        restored_inner = inner_for_root(frame, root_id)
                        expect(restored_inner).to_have_css('padding-top', baseline_padding, timeout=15000)
                        expect(frame.locator('#' + html_id)).to_have_count(0)
                        if public_checks:
                            public_page.goto(base + paths[key])
                            expect(public_page.locator('#' + html_id)).to_have_count(0)
                        checks[f'{key}_visual_ui_preview_save_reopen_reset' + ('_public' if public_checks else '')] = 'PASS'
                        print(f'PASS {key}: visual UI edit, preview, save, reopen, reset' + (' and public' if public_checks else ' (public NOT RUN)'), flush=True)

                    error_message = 'Studio preview unavailable in acceptance probe'
                    page.route('**/api/admin/studio/preview', lambda route: route.fulfill(
                        status=400, content_type='text/plain', body=error_message))
                    page.bring_to_front()
                    page.goto(base + '/admin/#/studio/templates/index')
                    expect(page.get_by_test_id('studio-workspace').get_by_text(error_message, exact=True)).to_be_visible()
                    page.unroute('**/api/admin/studio/preview')
                    page.reload()
                    open_studio(page, base, 'index')
                    checks['preview_request_errors_visible_in_studio'] = 'PASS'

                    source = defaults['part:header']
                    mutation(ctx, 'PUT', base, '/api/admin/template-overrides', {
                        'target': source['target'], 'document': source['document'], 'region_key': None,
                    }, csrf, expected=428)
                    save(ctx, base, csrf, source, source['document'], expected=400, token='malformed')
                    checks['missing_and_malformed_token_status'] = 'PASS'
                    for key, source in defaults.items():
                        ast = change(source['document'], 'Region saved ' + key)
                        saved = save(ctx, base, csrf, source, ast)
                        opened = document(ctx, base, key)
                        assert_saved_document(ast, saved, opened)
                        assert saved['source_token'] == opened['source_token'] != source['source_token']
                        save(ctx, base, csrf, opened, ast, expected=428)
                        save(ctx, base, csrf, source, ast, expected=412)
                        reset(ctx, base, csrf, opened)
                    checks['five_targets_stale_token_and_missing_if_match'] = 'PASS'

                    isolation_keys = ['part:header', 'single']
                    sources_a, asts_a, saved_a = {}, {}, {}
                    for key in isolation_keys:
                        sources_a[key] = document(ctx, base, key)
                        asts_a[key] = change(sources_a[key]['document'], 'Theme A ' + key, 61)
                        saved = save(ctx, base, csrf, sources_a[key], asts_a[key])
                        saved_a[key] = document(ctx, base, key)
                        assert_saved_document(asts_a[key], saved, saved_a[key])
                        asts_a[key] = saved['ast_json']
                    b = install(ctx, base, csrf, 'studio-region-b')
                    activate(ctx, base, csrf, b)
                    page.reload()
                    asts_b, saved_b = {}, {}
                    for key in isolation_keys:
                        source_b = document(ctx, base, key)
                        assert source_b['override_id'] is None and source_b['active_theme_id'] != sources_a[key]['active_theme_id']
                        asts_b[key] = change(source_b['document'], 'Theme B ' + key, 79)
                        saved = save(ctx, base, csrf, source_b, asts_b[key])
                        saved_b[key] = document(ctx, base, key)
                        assert_saved_document(asts_b[key], saved, saved_b[key])
                        asts_b[key] = saved['ast_json']
                        frame = open_studio(page, base, key, records['post']['url'])
                        assert_padding(frame, asts_b[key]['blocks'][0]['meta']['html_id'], 79)
                        assert saved_b[key]['version'] == saved_a[key]['version']
                        if public_checks:
                            assert_public(public_page, base, paths[key], asts_b[key]['blocks'][0]['meta']['html_id'], 79)
                        save(ctx, base, csrf, saved_a[key], asts_a[key], expected=412, version=saved_a[key]['version'])
                        reset(ctx, base, csrf, saved_a[key], expected=412)
                    activate(ctx, base, csrf, a)
                    page.reload()
                    for key in isolation_keys:
                        assert document(ctx, base, key)['document'] == asts_a[key]
                        frame = open_studio(page, base, key, records['post']['url'])
                        assert_padding(frame, asts_a[key]['blocks'][0]['meta']['html_id'], 61)
                        if public_checks:
                            assert_public(public_page, base, paths[key], asts_a[key]['blocks'][0]['meta']['html_id'], 61)
                        reset(ctx, base, csrf, document(ctx, base, key))
                    activate(ctx, base, csrf, b)
                    page.reload()
                    for key in isolation_keys:
                        assert document(ctx, base, key)['document'] == asts_b[key]
                        frame = open_studio(page, base, key, records['post']['url'])
                        assert_padding(frame, asts_b[key]['blocks'][0]['meta']['html_id'], 79)
                        if public_checks:
                            assert_public(public_page, base, paths[key], asts_b[key]['blocks'][0]['meta']['html_id'], 79)
                    checks['header_and_single_a_b_a_equal_version_identity_fences'] = 'PASS'
                    for kind, item in records.items():
                        assert api_json(ctx, 'GET', base, f'/api/admin/content-types/{kind}/entries/{item["id"]}') == entry_before[kind]
                    checks['entry_values_and_versions_unchanged_by_layout_saves'] = 'PASS'
                except Exception as error:
                    checks['failure'] = str(error)
                    (artifacts / 'results.json').write_text(json.dumps(checks, indent=2) + '\n')
                    page.screenshot(path=str(artifacts / 'studio-failure.png'), full_page=True)
                    (artifacts / 'studio-failure.html').write_text(page.content())
                    if page.locator('iframe#canvas').count():
                        outer_geometry = page.locator('iframe#canvas').evaluate("""node=>{let out=[];for(let n=node;n;n=n.parentElement){let c=getComputedStyle(n),r=n.getBoundingClientRect();out.push({tag:n.tagName,classes:n.className,display:c.display,width:r.width,height:r.height,flex:c.flex,position:c.position,overflow:c.overflow})}return out}""")
                        (artifacts / 'studio-failure-outer-geometry.json').write_text(json.dumps(outer_geometry, indent=2))
                        failed_frame = page.locator('iframe#canvas').element_handle().content_frame()
                        if failed_frame:
                            (artifacts / 'studio-failure-frame.html').write_text(failed_frame.content())
                            geometry = failed_frame.evaluate("""()=>[...document.querySelectorAll('[data-node-id]')].slice(0,30).map(node=>({id:node.dataset.nodeId,html:node.outerHTML.slice(0,300),ancestors:(()=>{let out=[];for(let n=node;n;n=n.parentElement){let c=getComputedStyle(n),r=n.getBoundingClientRect();out.push({tag:n.tagName,classes:n.className,hidden:n.hidden,display:c.display,visibility:c.visibility,opacity:c.opacity,contentVisibility:c.contentVisibility,width:r.width,height:r.height})}return out})()}))""")
                            (artifacts / 'studio-failure-geometry.json').write_text(json.dumps(geometry, indent=2))
                    public_page.screenshot(path=str(artifacts / 'public-failure.png'), full_page=True)
                    (artifacts / 'public-failure.html').write_text(public_page.content())
                    raise
                browser.close()
        finally:
            stop_server(process)
    (artifacts / 'results.json').write_text(json.dumps(checks, indent=2) + '\n')
    print(json.dumps(checks, indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=pathlib.Path)
    parser.add_argument('--ui-only', action='store_true', help='Diagnose Studio flows; explicitly report public checks NOT RUN')
    parser.add_argument('--artifacts', type=pathlib.Path, default=pathlib.Path('/tmp/opendash-studio-template-regions'))
    args = parser.parse_args()
    run(args.binary.resolve(), args.artifacts.resolve(), public_checks=not args.ui_only)
