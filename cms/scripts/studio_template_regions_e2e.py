#!/usr/bin/env python3
"""Effective Studio documents, CAS fencing and exact theme isolation on a disposable site."""
from __future__ import annotations
import argparse
import copy
import io
import json
import pathlib
import re
import tempfile
import urllib.parse
import zipfile
from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, launch_server, make_png, stop_server

TARGETS = ['part:header', 'part:footer', 'single', 'index', 'archive']


def document(ctx, base, key):
    return api_json(ctx, 'GET', base, '/api/admin/studio/template-document?' + urllib.parse.urlencode({'target': key}))


def save(ctx, base, csrf, source, ast, expected=201, token=None, version=None):
    return api_json(ctx, 'PUT', base, '/api/admin/template-overrides', {
        'target': source['target'], 'document': ast, 'region_key': source['region_key'],
        'source_token': source['source_token'] if token is None else token,
    }, csrf, {'If-Match': f'"v{version}"'} if version else None, expected=expected)


def reset(ctx, base, csrf, source, expected=200):
    return api_json(ctx, 'POST', base, f'/api/admin/template-overrides/{source["override_id"]}/reset',
                    {'source_token': source['source_token']}, csrf,
                    {'If-Match': f'"v{source["version"]}"'}, expected=expected)


def change(ast, label):
    ast = copy.deepcopy(ast)
    ast['blocks'][0].setdefault('meta', {})['name'] = label
    ast['blocks'][0]['meta']['html_id'] = 'studio-' + re.sub('[^a-z0-9]+', '-', label.lower()).strip('-')
    return ast


def fixture_theme(theme_id):
    # Use all files from the converted starter so the test exercises actual
    # package component declarations and full route roots in two namespaces.
    root = pathlib.Path(__file__).resolve().parents[1] / 'examples/themes/opendash-starter-theme'
    manifest = json.loads((root / 'theme.json').read_text())
    old_id = manifest['theme_id']
    manifest['theme_id'] = theme_id
    manifest['name'] = 'Isolated ' + theme_id
    out = io.BytesIO()
    with zipfile.ZipFile(out, 'w') as package:
        for path in root.rglob('*'):
            if not path.is_file() or path.suffix.lower() == '.md' or path.name.startswith('.'):
                continue
            relative = str(path.relative_to(root))
            if relative == 'theme.json':
                value = json.dumps(manifest).replace(old_id + '/', theme_id + '/')
                package.writestr(relative, value)
            elif path.suffix in ['.json', '.html', '.css']:
                package.writestr(relative, path.read_text().replace(old_id + '/', theme_id + '/'))
            else:
                package.writestr(relative, path.read_bytes())
        if not (root / manifest['screenshot']).is_file():
            package.writestr(manifest['screenshot'], make_png())
    return out.getvalue()


def activate(ctx, base, csrf, revision):
    current = api_json(ctx, 'GET', base, '/api/admin/themes')
    api_json(ctx, 'PUT', base, '/api/admin/themes/active', {'revision_id': revision}, csrf,
             {'If-Match': f'"v{current["version"]}"'})


def run(binary, artifacts):
    artifacts.mkdir(parents=True, exist_ok=True)
    checks = {}
    with tempfile.TemporaryDirectory(prefix='opendash-template-regions-') as directory:
        process, base = launch_server(binary, pathlib.Path(directory))
        assert not base.endswith(':18766')
        try:
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch(channel='chrome', headless=True)
                ctx = browser.new_context(viewport={'width': 1440, 'height': 1000})
                api_json(ctx, 'POST', base, '/auth/setup', {'username': 'admin', 'password': 'Template-Regions-123!'}, expected=201)
                csrf = admin_login(ctx, base, 'admin', 'Template-Regions-123!', cms_locale='en')
                before = api_json(ctx, 'GET', base, '/api/admin/template-overrides')
                defaults = {key: document(ctx, base, key) for key in TARGETS}
                assert api_json(ctx, 'GET', base, '/api/admin/template-overrides') == before
                for key, source in defaults.items():
                    assert source['editable'] and source['document']['blocks'], (key, source)
                    assert source['override_id'] is None and source['version'] is None
                    assert source['region_key'] == (None if key.startswith('part:') else 'main')
                    assert re.fullmatch('[0-9a-f]{64}', source['source_token'])
                checks['zero_write_open_actual_trees'] = 'PASS'

                page = ctx.new_page()
                for key in TARGETS:
                    page.goto(base + '/admin/#/studio/templates/' + urllib.parse.quote(key, safe=''))
                    expect(page.get_by_test_id('studio-panel-template-editor')).to_be_visible()
                    expect(page.get_by_text('Theme default · Editable', exact=True)).to_be_visible()
                    assert page.get_by_test_id('studio-init-template-override').count() == 0
                    assert page.get_by_test_id('studio-replace-html-part').count() == 0
                    expect(page.get_by_test_id('studio-builder-core')).to_be_visible()
                    expect(page.get_by_test_id('studio-save-btn')).to_be_disabled()
                    page.get_by_role('button', name=re.compile('^Open actions for ')).first.click()
                    page.get_by_role('menuitem', name='Edit', exact=True).click()
                    page.get_by_text('Block attributes & visibility', exact=True).click()
                    page.get_by_role('textbox', name='Custom label', exact=True).fill('UI edit ' + key)
                    expect(page.get_by_test_id('studio-save-btn')).to_be_enabled()
                    expect(page.get_by_text('Theme default · Editable', exact=True)).to_be_visible()
                    page.get_by_test_id('studio-save-btn').click()
                    expect(page.get_by_text('Site customization', exact=True)).to_be_visible()
                    assert document(ctx, base, key)['document']['blocks'][0]['meta']['name'] == 'UI edit ' + key
                    reset(ctx, base, csrf, document(ctx, base, key))
                checks['builder_defaults_open_without_initialize'] = 'PASS'

                source = defaults['part:header']
                api_json(ctx, 'PUT', base, '/api/admin/template-overrides', {
                    'target': source['target'], 'document': source['document'], 'region_key': None,
                }, csrf, expected=428)
                save(ctx, base, csrf, source, source['document'], expected=400, token='malformed')
                checks['missing_and_malformed_token_status'] = 'PASS'
                for key, source in defaults.items():
                    ast = change(source['document'], 'Region saved: ' + key)
                    saved = save(ctx, base, csrf, source, ast)
                    opened = document(ctx, base, key)
                    assert opened['document'] == ast and opened['override_id'] == saved['id']
                    assert opened['effective_source']['kind'] == 'db_override'
                    assert saved['source_token'] == opened['source_token'] != source['source_token']
                    preview = api_json(ctx, 'POST', base, '/api/admin/studio/preview', {'target': opened['target']}, csrf)
                    assert ast['blocks'][0]['meta']['html_id'] in preview['html']
                    if not key.startswith('part:'):
                        assert len(re.findall(r'<html(?:\s|>)', preview['html'], re.I)) == 1
                        assert len(re.findall(r'<head(?:\s|>)', preview['html'], re.I)) == 1
                    save(ctx, base, csrf, opened, ast, expected=428)
                    save(ctx, base, csrf, source, ast, expected=412)
                    reset(ctx, base, csrf, opened)
                    restored = document(ctx, base, key)
                    assert restored['document'] == source['document'] and restored['override_id'] is None
                checks['five_targets_save_reopen_reset_and_stale_token'] = 'PASS'

                a = api_json(ctx, 'GET', base, '/api/admin/themes')['selection']['revision_id']
                source_a = document(ctx, base, 'part:header')
                ast_a = change(source_a['document'], 'Theme A only')
                save(ctx, base, csrf, source_a, ast_a)
                a_saved = document(ctx, base, 'part:header')
                response = ctx.request.post(base + '/api/admin/themes', data=fixture_theme('studio-region-b'), headers={
                    'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'application/zip'})
                assert response.status == 201, response.text()
                b = response.json()['revision_id']
                activate(ctx, base, csrf, b)
                source_b = document(ctx, base, 'part:header')
                assert source_b['override_id'] is None and source_b['active_theme_id'] != source_a['active_theme_id']
                ast_b = change(source_b['document'], 'Theme B only')
                save(ctx, base, csrf, source_b, ast_b)
                b_saved = document(ctx, base, 'part:header')
                assert b_saved['version'] == a_saved['version']
                save(ctx, base, csrf, a_saved, ast_a, expected=412, version=a_saved['version'])
                reset(ctx, base, csrf, a_saved, expected=412)
                activate(ctx, base, csrf, a)
                assert document(ctx, base, 'part:header')['document'] == ast_a
                reset(ctx, base, csrf, document(ctx, base, 'part:header'))
                activate(ctx, base, csrf, b)
                assert document(ctx, base, 'part:header')['document'] == ast_b
                checks['theme_a_b_a_namespace_and_equal_version_identity_fences'] = 'PASS'
                page.screenshot(path=str(artifacts / 'studio-template-document.png'))
                browser.close()
        finally:
            stop_server(process)
    (artifacts / 'results.json').write_text(json.dumps(checks, indent=2) + '\n')
    print(json.dumps(checks, indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=pathlib.Path)
    parser.add_argument('--artifacts', type=pathlib.Path, default=pathlib.Path('/tmp/opendash-studio-template-regions'))
    args = parser.parse_args()
    run(args.binary.resolve(), args.artifacts.resolve())
