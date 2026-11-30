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


def browser_checks(binary, root, artifacts, plan):
    from playwright.sync_api import sync_playwright, expect
    proc, base = launch_server(binary, root)
    errors = []
    try:
        with sync_playwright() as pw:
            browser = pw.chromium.launch(channel='chrome', headless=True)
            ctx = browser.new_context(viewport={'width': 1440, 'height': 1000})
            api_json(ctx, 'POST', base, '/auth/setup', {'username': 'admin', 'password': 'Storage-Migration-Test-123!'}, expected=201)
            csrf = admin_login(ctx, base, 'admin', 'Storage-Migration-Test-123!', cms_locale='en')
            themes = api_json(ctx, 'GET', base, '/api/admin/themes')
            assert themes['storage_format'] == 2
            assert len({p['package_id'] for p in themes['items']}) == len(themes['items'])
            assert 'revisions' not in themes
            active = themes['active']['theme_id']
            current = next(p for p in themes['items'] if p['package_id'] == active)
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
    args = parser.parse_args()
    args.binary = args.binary.resolve()
    args.artifacts.mkdir(parents=True, exist_ok=True)
    checks = {}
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
        if not args.skip_browser:
            browser_checks(args.binary, browser_root, args.artifacts, browser_plan)
            checks['chrome_admin_and_private_calendar_media'] = 'PASS'
        else:
            checks['chrome'] = 'NOT RUN'
    (args.artifacts / 'results.json').write_text(json.dumps(checks, indent=2) + '\n')
    print(json.dumps(checks, indent=2))


if __name__ == '__main__':
    main()
