#!/usr/bin/env python3
"""Full-root install validation and document integration checks on a disposable site."""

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
import tempfile
import zipfile
from types import SimpleNamespace
from playwright.sync_api import sync_playwright
from e2e_helpers import admin_login, api_json, launch_server, stop_server
from studio_template_regions_e2e import activate, document, fixture_theme, seed_content


def mutated(theme_id, mutate):
    original = zipfile.ZipFile(io.BytesIO(fixture_theme(theme_id)))
    output = io.BytesIO()
    with original, zipfile.ZipFile(output, 'w') as target:
        for name in original.namelist():
            value = original.read(name)
            if name == 'single.html':
                value = mutate(value.decode()).encode()
            target.writestr(name, value)
    return output.getvalue()


def index_only_package():
    original = zipfile.ZipFile(io.BytesIO(fixture_theme('full-index-only')))
    manifest = json.loads(original.read('theme.json'))
    removed = {item['file'] for item in manifest['templates'] if item['kind'] != 'index'}
    removed.update(item['file'] for item in manifest['page_layouts'])
    manifest['templates'] = [item for item in manifest['templates'] if item['kind'] == 'index']
    manifest['page_layouts'] = []
    output = io.BytesIO()
    with original, zipfile.ZipFile(output, 'w') as target:
        for name in original.namelist():
            if name not in removed:
                target.writestr(name, json.dumps(manifest) if name == 'theme.json' else original.read(name))
    return output.getvalue()


def run(binary, artifacts):
    artifacts.mkdir(parents=True, exist_ok=True)
    checks = {}
    with tempfile.TemporaryDirectory(prefix='opendash-full-documents-') as directory:
        process, base = launch_server(binary, pathlib.Path(directory))
        assert not base.endswith(':18766')
        try:
            with sync_playwright() as playwright:
                ctx = SimpleNamespace(request=playwright.request.new_context())
                api_json(ctx, 'POST', base, '/auth/setup', {'username': 'admin', 'password': 'Full-Document-123!'}, expected=201)
                csrf = admin_login(ctx, base, 'admin', 'Full-Document-123!')
                control = ctx.request.post(base + '/api/admin/themes', data=fixture_theme('full-valid-control'), headers={
                    'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'application/zip'})
                assert control.status == 201, ('valid_control', control.status, control.text())
                checks['valid_full_package_control'] = 'PASS'
                cases = {
                    'fragment': lambda source: '<main>Old fragment root</main>',
                    'missing-region': lambda source: source.replace('od:layout', 'ordinary-layout'),
                    'wrong-region': lambda source: source.replace('"key":"main"', '"key":"other"').replace('"key": "main"', '"key": "other"'),
                    'duplicate-head': lambda source: source.replace('{{ od_head() }}', '{{ od_head() }}{{ od_head() }}'),
                    'duplicate-body': lambda source: source.replace('</body>', '<body></body></body>'),
                    'duplicate-entry-consumer': lambda source: source.replace('</main>', '{{ od_content() }}</main>'),
                    'nested-region-parent': lambda source: source.replace('<!-- od:layout', '<div><!-- od:layout').replace('<!-- /od:layout -->', '<!-- /od:layout --></div>'),
                    'second-main': lambda source: source.replace('</main>', '</main><main></main>'),
                }
                for name, mutate in cases.items():
                    response = ctx.request.post(base + '/api/admin/themes', data=mutated('full-' + name, mutate), headers={
                        'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'application/zip'})
                    assert response.status == 400, (name, response.status, response.text())
                    checks['reject_' + name] = {'status': response.status, 'diagnostic': response.text()[:800]}
                # Exercise the installed built-in documents and the shared public finalizer.
                for route in ['/', '/posts', '/?s=full', '/missing-full-document']:
                    response = ctx.request.get(base + route)
                    expected = 404 if route == '/missing-full-document' else 200
                    assert response.status == expected, (route, response.status, response.text()[:500])
                    html = response.text()
                    for tag in ['html', 'head', 'body', 'title']:
                        assert len(re.findall(r'<' + tag + r'(?:\s|>)', html, re.I)) == 1, (route, tag)
                    assert html.lower().count('<!doctype html>') == 1, route
                    assert 'OD_FULL_DOCUMENT_' not in html and '{{ od_' not in html, route
                    checks['public_' + route] = {'status': response.status, 'single_document': True}
                for key in ['single', 'index', 'archive']:
                    preview = api_json(ctx, 'POST', base, '/api/admin/studio/preview', {'target': {'kind': key}}, csrf)
                    html = preview['html']
                    assert len(re.findall(r'<body(?:\s|>)', html, re.I)) == 1
                    assert 'OD_FULL_DOCUMENT_' not in html
                    checks['preview_' + key] = 'PASS'
                response = ctx.request.post(base + '/api/admin/themes', data=index_only_package(), headers={
                    'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'application/zip'})
                assert response.status == 201, response.text()
                activate(ctx, base, csrf, {'theme_id': 'full-index-only', 'revision_id': response.json().get('revision_id')})
                records = seed_content(ctx, base, csrf)
                for route, family, status in [(records['post']['url'], 'entry', 200),
                                               (records['page']['url'], 'entry', 200),
                                               ('/?s=original', 'search', 200),
                                               ('/missing-index-fallback', 'not-found', 404)]:
                    response = ctx.request.get(base + route)
                    html = response.text()
                    assert response.status == status, (route, response.status, html[:800])
                    assert 'od-core-fallback-' + family in html, (route, html[:800])
                    assert len(re.findall(r'<html(?:\s|>)', html, re.I)) == 1
                    assert 'OD_FULL_DOCUMENT_' not in html
                    if family == 'entry':
                        assert 'Original ' in html and 'content must survive' in html
                    checks['family_fallback_' + route] = 'PASS'
                for key in ['single', 'page', 'search', 'not_found']:
                    fallback = document(ctx, base, key)
                    assert not fallback['editable'] and fallback['effective_source']['kind'] == 'core_fallback', fallback
                    checks['read_only_fallback_' + key] = 'PASS'
                ctx.request.dispose()
        finally:
            stop_server(process)
    (artifacts / 'full-documents.json').write_text(json.dumps(checks, indent=2))
    print(json.dumps({'checks': len(checks), 'result': 'PASS'}))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=pathlib.Path)
    parser.add_argument('--artifacts', required=True, type=pathlib.Path)
    args = parser.parse_args()
    run(args.binary.resolve(), args.artifacts.resolve())
