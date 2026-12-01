#!/usr/bin/env python3
"""Offline CLI crash/resume matrix plus real Chrome checks on disposable clones."""
from __future__ import annotations
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile
import zipfile
from e2e_helpers import api_json, admin_login, launch_server, stop_server, make_png


def invoke(binary, root, *args, failpoint=None, success=True):
    env = os.environ.copy()
    env.pop('OPENDASH_DB_PATH', None)
    env.pop('OPENDASH_STORAGE_FAILPOINT', None)
    if failpoint:
        env['OPENDASH_STORAGE_FAILPOINT'] = failpoint
    result = subprocess.run([str(binary), 'storage', args[0], '--site-root', str(root), *args[1:]],
                            env=env, capture_output=True, text=True, timeout=120)
    assert (result.returncode == 0) == success, (args, result.returncode, result.stdout, result.stderr)
    return json.loads(result.stdout) if success else result.stderr


def conversion(binary, root, work, failpoint=None):
    plan_path = work / 'plan.json'
    plan = invoke(binary, root, 'plan', '--output', str(plan_path))
    assert not plan['conflicts'], plan['conflicts']
    invoke(binary, root, 'backup', '--plan', str(plan_path), '--destination', str(work / 'backup'))
    args = ('migrate', '--plan', str(plan_path), '--backup-receipt', str(work / 'backup/receipt.json'))
    invoke(binary, root, *args, failpoint=failpoint, success=not failpoint)
    if failpoint:
        invoke(binary, root, *args)
    invoke(binary, root, 'verify', '--run', plan['run_id'])
    return plan


def assert_layout(root, plan):
    with sqlite3.connect(root / 'database/opendash.sqlite') as db:
        assert db.execute('SELECT format FROM site_storage_layout').fetchone()[0] == 2
        assert db.execute('SELECT count(*) FROM theme_revisions').fetchone()[0] == 0
        assert db.execute('SELECT count(*) FROM plugin_revisions').fetchone()[0] == 0
        assert db.execute('SELECT enabled,length(wasm_blob) FROM plugins WHERE id=?', ('plugin-js-example',)).fetchone() == (1, 0)
        assert db.execute('PRAGMA integrity_check').fetchone()[0] == 'ok'
        assert not db.execute('PRAGMA foreign_key_check').fetchall()
        assert db.execute('SELECT value_json FROM plugin_kv WHERE key=?', ('customer-state',)).fetchone()[0] == '{"retained":true}'
    for media in plan['media']:
        for file in media['copies']:
            assert hashlib.sha256((root / file['target']).read_bytes()).hexdigest() == file['sha256']
    for path in ('themes/revisions', 'plugins/revisions', 'uploads/media', 'uploads/variants'):
        assert not (root / path).exists(), path


def package_zip(kind, version='1.0.0', changed=False):
    directory = Path(__file__).resolve().parents[1] / 'examples' / ("themes/theme-js-starter" if kind == 'theme' else "plugins/plugin-js-example")
    out = io.BytesIO()
    manifest = 'theme.json' if kind == 'theme' else 'manifest.json'
    with zipfile.ZipFile(out, 'w', compression=zipfile.ZIP_STORED) as archive:
        for path in sorted(directory.rglob('*')):
            if not path.is_file() or path.name.startswith('.') or (kind == 'theme' and path.name == 'README.md'):
                continue
            name = path.relative_to(directory).as_posix()
            data = path.read_bytes()
            if name == manifest:
                value = json.loads(data)
                value['version'] = version
                data = json.dumps(value).encode()
            if changed and name == 'assets/style.css':
                data += b'\n/* updated storage fixture */\n'
            archive.writestr(name, data)
    return out.getvalue()


def package_lifecycle_checks(ctx, base, csrf, root):
    def request(method, path, expected=200, data=None, match=None, binary=False, extra_headers=None):
        headers = {'Origin': base, 'X-CSRF-Token': csrf}
        headers.update(extra_headers or {})
        if match is not None:
            headers['If-Match'] = match
        if data is not None:
            headers['Content-Type'] = 'application/zip' if binary else 'application/json'
        response = ctx.request.fetch(base + path, method=method, headers=headers, data=data)
        assert response.status == expected, (method, path, response.status, response.text())
        return response
    def themes():
        return request('GET', '/api/admin/themes').json()
    def theme(theme_id):
        return next(p for p in themes()['items'] if p['package_id'] == theme_id)
    def activate(theme_id):
        version = themes()['active']['selection_version']
        request('PUT', '/api/admin/themes/active', data=json.dumps({'theme_id': theme_id}), match=f'"theme-selection-{version}"')
    request('POST', '/api/admin/themes', expected=201, data=package_zip('theme'), binary=True)
    activate('theme-js-starter')
    assert request('GET', '/p/theme-js-starter/hello').status == 200
    original = theme('theme-js-starter')
    old_url = '/theme/package/' + original['id_key'] + '/assets/style.css?v=' + original['content_digest']
    request('GET', old_url)
    target = '/api/admin/themes/package/' + original['id_key']
    request('PUT', target, data=package_zip('theme', '1.1.0', True), match=f'"pkg-{original["install_generation"]}"', binary=True)
    request('PUT', target, expected=412, data=package_zip('theme', '1.1.0', True), match=f'"pkg-{original["install_generation"]}"', binary=True)
    request('GET', old_url, expected=410)
    current = theme('theme-js-starter')
    folder = root / 'themes' / current['folder_slug']
    held = root / 'held-theme'
    folder.rename(held)
    try:
        assert themes()['active']['theme_id'] == 'theme-js-starter'
        assert theme('theme-js-starter')['availability'] == 'missing'
        response = ctx.request.get(base + '/p/theme-js-starter/hello')
        assert response.status in (404, 503), response.text()
        request('GET', '/')
    finally:
        held.rename(folder)
    activate('opendash-starter')
    version = themes()['active']['selection_version']
    request('DELETE', target + '?selection_version=' + str(version), match=f'"pkg-{current["install_generation"]}"')
    assert not folder.exists()
    request('POST', '/api/admin/themes', expected=201, data=package_zip('theme', '1.1.0'), binary=True)
    assert theme('theme-js-starter')['install_generation'] > current['install_generation']
    installed = theme('theme-js-starter')
    version = themes()['active']['selection_version']
    endpoint = target + '/unregister'
    request('POST', endpoint, expected=428, match=f'"pkg-{installed["install_generation"]}"')
    request('POST', endpoint, expected=412, match=f'"pkg-{installed["install_generation"]}"', extra_headers={'X-Theme-Selection-Version': str(version - 1)})
    result = request('POST', endpoint, match=f'"pkg-{installed["install_generation"]}"', extra_headers={'X-Theme-Selection-Version': str(version)}).json()
    assert result['unregistered'] and result['files_preserved'] and folder.is_dir()
    assert not theme('theme-js-starter')['registered']
    activate('theme-js-starter')
    assert theme('theme-js-starter')['install_generation'] > installed['install_generation']
    activate('opendash-starter')
    plugins = request('GET', '/api/admin/plugins').json()
    plugin = next(p for p in plugins if p['id'] == 'plugin-js-example')
    request('DELETE', '/api/admin/plugins/plugin-js-example', expected=409, match=f'"{plugin["cas_version"]}"')
    request('POST', '/api/admin/plugins/plugin-js-example/disable')
    plugin = next(p for p in request('GET', '/api/admin/plugins').json() if p['id'] == 'plugin-js-example')
    request('DELETE', '/api/admin/plugins/plugin-js-example', match=f'"{plugin["cas_version"]}"')
    with sqlite3.connect(root / 'database/opendash.sqlite') as db:
        assert db.execute("SELECT value_json FROM plugin_kv WHERE key='customer-state'").fetchone()[0] == '{"retained":true}'
    assert (root / 'database/secrets/plugins/plugin-js-example/retained.json').read_bytes() == b'retained encrypted secret fixture'
    request('POST', '/api/admin/plugins', expected=201, data=package_zip('plugin'), binary=True)
    plugin = next(p for p in request('GET', '/api/admin/plugins').json() if p['id'] == 'plugin-js-example')
    assert not plugin['enabled']
    request('PUT', '/api/admin/plugins/plugin-js-example/package', data=package_zip('plugin', '1.1.0'), match=f'"pkg-{plugin["install_generation"]}"', binary=True)
    plugin = next(p for p in request('GET', '/api/admin/plugins').json() if p['id'] == 'plugin-js-example')
    folder = root / 'plugins' / plugin['folder_slug']
    result = request('POST', '/api/admin/plugins/plugin-js-example/unregister', match=f'"{plugin["cas_version"]}"').json()
    assert result['unregistered'] and result['files_preserved'] and folder.is_dir()
    discovered = next(p for p in request('GET', '/api/admin/plugins').json() if p['id'] == 'plugin-js-example')
    assert not discovered['registered'] and discovered['install_generation'] == 0
    enabled = request('POST', '/api/admin/plugins/plugin-js-example/enable').json()
    assert enabled['enabled'] and enabled['install_generation'] > plugin['install_generation']
    listed = next(p for p in request('GET', '/api/admin/plugins').json() if p['id'] == 'plugin-js-example')
    assert enabled['cas_version'] == listed['cas_version']
    request('GET', '/p/plugin-js-example/status')


def browser_checks(binary, root, artifacts, plan):
    from playwright.sync_api import sync_playwright, expect
    proc, base = launch_server(binary, root)
    errors = []
    try:
        with sync_playwright() as pw:
            browser = pw.chromium.launch(channel='chrome', headless=True)
            ctx = browser.new_context(viewport={'width': 1440, 'height': 1000})
            csrf = admin_login(ctx, base, 'admin', 'Storage-Migration-Test-123!', cms_locale='en')
            themes = api_json(ctx, 'GET', base, '/api/admin/themes')
            assert themes['storage_format'] == 2
            assert len({p['package_id'] for p in themes['items']}) == len(themes['items'])
            assert 'revisions' not in themes
            active = themes['active']['theme_id']
            current = next(p for p in themes['items'] if p['package_id'] == active)
            aliases = json.loads((root / 'runtime/storage-aliases.json').read_text())
            css = 'assets/style.css'
            digest = next(digest for digest, alias in aliases.items()
                          if alias['package_id'] == active and css in alias['files'])
            old_css = ctx.request.get(f'{base}/theme/{digest}/{css}')
            new_css = ctx.request.get(f'{base}/themes/{current["folder_slug"]}/{css}')
            assert old_css.status == new_css.status == 200
            assert old_css.body() == new_css.body() == (
                root / 'themes' / current['folder_slug'] / css
            ).read_bytes()
            response = ctx.request.delete(base + '/api/admin/themes/package/' + current['id_key'] + '?selection_version=' + str(themes['active']['selection_version']),
                                          headers={'Origin': base, 'X-CSRF-Token': csrf, 'If-Match': f'"pkg-{current["install_generation"]}"'})
            assert response.status == 409, response.text()
            old = plan['media'][0]
            image_id = old['id']
            response = ctx.request.get(base + '/api/admin/media/' + image_id + '/file')
            assert response.status == 200, response.text()
            public = ctx.request.get(base + '/media/' + image_id + '/file')
            assert public.status in (403, 404), public.status
            upload = ctx.request.post(base + '/api/admin/media', headers={'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'image/png', 'X-File-Name': 'phong-khach.png'}, data=make_png(77, 50, 30))
            assert upload.status == 201, upload.text()
            item = upload.json()
            with sqlite3.connect(root / 'database/opendash.sqlite') as db:
                path, thumb = db.execute('SELECT original_relative_path,thumbnail_relative_path FROM media_assets WHERE id=?', (item['id'],)).fetchone()
                assert len(Path(path).parts) == 3 and thumb.endswith('-thumbnail.png')
                assert Path(path).parent == Path(thumb).parent
            package_lifecycle_checks(ctx, base, csrf, root)
            page = ctx.new_page()
            page.on('pageerror', lambda e: errors.append(str(e)))
            page.goto(base + '/admin/#/themes')
            expect(page.get_by_test_id('theme-v1-revisions')).to_be_visible(timeout=20000)
            assert 'Select a revision' not in page.locator('body').inner_text()
            page.screenshot(path=str(artifacts / 'themes.png'), full_page=True)
            page.goto(base + '/admin/#/media')
            page.wait_for_timeout(500)
            page.screenshot(path=str(artifacts / 'media.png'), full_page=True)
            assert not errors, errors
            browser.close()
    finally:
        stop_server(proc)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=Path)
    parser.add_argument('--legacy-fixture', required=True, type=Path)
    parser.add_argument('--artifacts', required=True, type=Path)
    parser.add_argument('--skip-browser', action='store_true')
    parser.add_argument('--browser-only', action='store_true')
    args = parser.parse_args()
    args.binary = args.binary.resolve()
    args.artifacts.mkdir(parents=True, exist_ok=True)
    checks = {}
    if args.browser_only:
        saved = json.loads((args.artifacts / 'browser-fixture.json').read_text())
        with tempfile.TemporaryDirectory(prefix='opendash-storage-browser-') as temporary:
            root = Path(temporary) / 'site'
            shutil.copytree(saved['root'], root)
            browser_checks(args.binary, root, args.artifacts, saved['plan'])
        print('Chrome package lifecycle and media: PASS')
        return
    with tempfile.TemporaryDirectory(prefix='opendash-direct-storage-') as temporary:
        workspace = Path(temporary)
        browser_root = None
        browser_plan = None
        for point in ('after_copy', 'after_db_commit', 'during_cleanup'):
            work = workspace / point
            work.mkdir()
            root = work / 'site'
            shutil.copytree(args.legacy_fixture, root)
            plan = conversion(args.binary, root, work, None if point == 'during_cleanup' else point)
            if point == 'during_cleanup':
                invoke(args.binary, root, 'finalize', '--run', plan['run_id'], failpoint=point, success=False)
            invoke(args.binary, root, 'finalize', '--run', plan['run_id'])
            invoke(args.binary, root, 'finalize', '--run', plan['run_id'])
            assert_layout(root, plan)
            checks[point + '_resume_and_finalize'] = 'PASS'
            print(point + ': PASS', flush=True)
            browser_root, browser_plan = root, plan
        work = workspace / 'rollback'
        work.mkdir()
        root = work / 'site'
        shutil.copytree(args.legacy_fixture, root)
        plan_path = work / 'plan.json'
        plan = invoke(args.binary, root, 'plan', '--output', str(plan_path))
        invoke(args.binary, root, 'backup', '--plan', str(plan_path), '--destination', str(work / 'backup'))
        invoke(args.binary, root, 'migrate', '--plan', str(plan_path), '--backup-receipt', str(work / 'backup/receipt.json'), failpoint='after_copy', success=False)
        invoke(args.binary, root, 'rollback', '--run', plan['run_id'])
        with sqlite3.connect(root / 'database/opendash.sqlite') as db:
            assert db.execute('SELECT max(version) FROM _sqlx_migrations').fetchone()[0] == 68
        checks['rollback_before_cutover'] = 'PASS'
        pristine = args.artifacts / ('migrated-site-' + browser_plan['run_id'])
        shutil.copytree(browser_root, pristine)
        (args.artifacts / 'browser-fixture.json').write_text(json.dumps({'root': str(pristine.resolve()), 'plan': browser_plan}))
        (args.artifacts / 'results.json').write_text(json.dumps(checks, indent=2) + '\n')
        if not args.skip_browser:
            browser_checks(args.binary, browser_root, args.artifacts, browser_plan)
            checks['chrome_admin_and_private_calendar_media'] = 'PASS'
        else:
            checks['chrome'] = 'NOT RUN'
    (args.artifacts / 'results.json').write_text(json.dumps(checks, indent=2) + '\n')
    print(json.dumps(checks, indent=2))


if __name__ == '__main__':
    main()
