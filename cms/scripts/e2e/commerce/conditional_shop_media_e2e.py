"""Prove Shop image access and revocation with isolated, synthetic site data."""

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
import secrets
import tempfile
import zipfile
from contextlib import contextmanager
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import sync_playwright

from e2e_helpers import admin_login, api_json, make_png, stop_server
from live_editable_themes_e2e import wait_job_succeeded
from studio_template_regions_e2e import (
    activate, document, install, launch_studio_server, reset, save, seed_content,
)

THEME = 'conditional-shop'
GUARD = 'commerce is defined and commerce.total_pages is defined'


def block(kind, props, children=''):
    meta = json.dumps({'id': 'shop-' + kind, 'props': props})
    prefix = f'<!-- od:core/{kind} {meta}'
    return prefix + (f' -->{children}<!-- /od:core/{kind} -->' if children else ' /-->')


def package(images):
    shell = ('<!doctype html><html><head><meta charset="utf-8">'
             '<meta name="viewport" content="width=device-width,initial-scale=1">'
             '{{ od_head() }}</head><body><main>CONTENT</main>{{ od_footer() }}</body></html>')
    parts = {name: 'template-part/' + name + '.html' for name in images}
    manifest = {'manifest_version': 1, 'theme_id': THEME, 'name': 'Conditional shop', 'version': '1.0.0',
                'templates': [{'kind': k, 'file': k + '.html'} for k in ('index', 'page')],
                'parts': parts, 'part_formats': dict.fromkeys(parts, 'blocks')}
    page = ('{% if ' + GUARD + ' %}{{ od_part("cover") }}'
            '{% if commerce.page == 999 %}{{ od_part("restricted") }}{% endif %}{{ od_part("shared") }}{% endif %}'
            '{{ od_content() }}{% if ' + GUARD + ' %}{{ od_part("promo") }}{% endif %}')
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, 'w', zipfile.ZIP_DEFLATED) as out:
        out.writestr('theme.json', json.dumps(manifest))
        out.writestr('index.html', shell.replace('CONTENT', '{{ od_part("shared") }}{{ od_content() }}'))
        out.writestr('page.html', shell.replace('CONTENT', page))
        for name, (media, _, _) in images.items():
            inner = (block('banner', {'bg_image': media}, block('heading', {'text': 'Shop promotion'}))
                     if name == 'promo' else block('image', {'image': media, 'alt': name}))
            out.writestr(parts[name], block('section', {}, block('row', {}, block('column', {}, inner))))
    return buf.getvalue()


def upload(ctx, base, csrf, name, seed):
    response = ctx.request.post(base + '/api/admin/media', data=make_png(seed, 900, 500), headers={
        'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'image/png', 'X-File-Name': name + '.png'})
    assert response.status == 201, response.text()
    mid = response.json()['id']
    asset = api_json(ctx, 'GET', base, '/api/admin/media/' + mid)
    paths = {}
    derivatives = set()
    original = '/uploads/' + asset['original_relative_path']

    def collect(resource, canonical):
        auth = ctx.request.get(base + '/api/admin' + resource)
        assert auth.status == 200 and auth.headers['content-type'].startswith('image/'), resource
        paths[resource] = paths[canonical] = auth.body()
        if '/variant/' in resource:
            derivatives.update((resource, canonical))

    collect('/media/' + mid + '/file', original)
    collect('/media/' + mid + '/thumbnail', '/uploads/' + asset['thumbnail_relative_path'])
    assert asset['variants']
    for variant in asset['variants']:
        path = urlsplit(variant['url']).path.removeprefix('/api/admin')
        collect(path, original.rsplit('.', 1)[0] + '-' + path.split('/')[-1])
    return mid, paths, derivatives


def restore(ctx, base, csrf):
    secret = secrets.token_urlsafe(28)
    job = api_json(ctx, 'POST', base, '/api/admin/operations/backups', {
        'passphrase': secret, 'confirm_passphrase': secret, 'reason': 'Shop media test'}, csrf, expected=202)
    wait_job_succeeded(ctx, base, job['id'])
    archive = ctx.request.get(base + '/api/admin/operations/backups/' + job['id'] + '/file')
    assert archive.status == 200
    upload = ctx.request.post(base + '/api/admin/operations/restore-uploads', data=archive.body(),
                              headers={'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'application/octet-stream'})
    assert upload.status == 201, upload.text()
    job = api_json(ctx, 'POST', base, '/api/admin/operations/restores', {
        'upload_id': upload.json()['upload_id'], 'passphrase': secret, 'reason': 'Shop restore'}, csrf, expected=202)
    result = wait_job_succeeded(ctx, base, job['id'])
    return Path(json.loads(result['summary_json'])['target_root'])


@contextmanager
def server(binary, root, log):
    proc, base = launch_studio_server(binary.resolve(), root, log)
    try:
        yield base
    finally:
        stop_server(proc)


def exercise(args, root, admin, guest):
    password = secrets.token_urlsafe(24) + 'aA1!'
    validators = {}

    def check(label, allowed=(), shared=True, pending=False):
        for name, (_, paths, variants) in images.items():
            authorized = name in allowed or (name == 'shared' and shared)
            for path, expected in paths.items():
                ok = authorized and not (pending and path in variants)
                headers = [{}]
                if not ok and path in validators:
                    headers.append({'If-None-Match': validators[path]})
                for h in headers:
                    for method in ('GET', 'HEAD'):
                        r = guest.fetch(base + path, method=method, headers=h, max_redirects=0)
                        assert r.status == (200 if ok else 404), (label, name, method, path, r.status)
                        if ok and method == 'GET':
                            assert r.body() == expected and r.headers.get('etag'), (label, path)
                            validators[path] = r.headers['etag']
                        if method == 'HEAD':
                            assert not r.body()
                        r.dispose()
        print('PASS', label, flush=True)

    def render():
        r = guest.get(base + '/shop')
        assert r.status == 200, r.status
        html = r.text()
        assert 'data-od-shop-page' in html
        for name in ('cover', 'promo'):
            assert any(path in html for path in images[name][1]), (name, html[:500])
        assert not any(path in html for path in images['restricted'][1])

    def toggle(enabled):
        api_json(admin, 'POST', base, '/api/admin/commerce/toggle', {'enabled': enabled}, csrf)

    live = ('cover', 'promo')
    with server(args.baseline, root, args.artifacts / 'baseline.log') as base:
        api_json(admin, 'POST', base, '/auth/setup', {'username': 'admin', 'password': password}, expected=201)
        csrf = admin_login(admin, base, 'admin', password)
        toggle(True)
        images = {name: upload(admin, base, csrf, name, i)
                  for i, name in enumerate((*live, 'restricted', 'shared'), 41)}
        res = admin.request.post(base + '/api/admin/themes', data=package(images), headers={
            'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'application/zip'})
        assert res.status == 201, res.text()[:1000]
        selected = {'theme_id': THEME, 'revision_id': res.json().get('revision_id')}
        activate(admin, base, csrf, selected)
        render()
        check('baseline renders both references, guest receives 404')

    with server(args.binary, root, args.artifacts / 'upgrade.log') as base:
        check('upgrade before first Shop visit', live)
        render()
        check('after empty Shop render', live)
        csrf = admin_login(admin, base, 'admin', password)
        toggle(False)
        check('Commerce disabled')
        seed_content(admin, base, csrf)
        check('unrelated published page')
        toggle(True)
        check('Commerce re-enabled', live)
        part = document(admin, base, 'part:cover')
        replacement = json.loads(json.dumps(part['document']))
        replacement['blocks'][0]['children'][0]['children'][0]['children'] = [
            {'id': 'replacement', 'block_id': 'core/heading', 'props': {'text': 'Replacement'}}]
        save(admin, base, csrf, part, replacement)
        check('masked part', ('promo',))
        reset(admin, base, csrf, document(admin, base, 'part:cover'))
        check('reset', live)
        other = install(admin, base, csrf, 'shop-other')
        activate(admin, base, csrf, other)
        check('switch away', shared=False)
        activate(admin, base, csrf, selected)
        api_json(admin, 'POST', base, f'/api/admin/themes/{THEME}/reload', {}, csrf)
        check('reactivated and reloaded', live)
        restored = restore(admin, base, csrf)
        assert (restored / 'READY.json').is_file()
        toggle(False)

    for label, folder in [('restart', root), ('restore', restored)]:
        with server(args.binary, folder, args.artifacts / (label + '.log')) as base:
            if label == 'restart':
                check('restart while Commerce is disabled')
                csrf = admin_login(admin, base, 'admin', password)
                toggle(True)
            else:
                # Restore drops generated variants by design. Authorize the
                # original and thumbnail first, then rebuild via the Admin API.
                check('restored originals and thumbnails', live, pending=True)
                csrf = admin_login(admin, base, 'admin', password)
                info = api_json(admin, 'GET', base, '/api/admin/media/variants/status')
                assert info['pending_images'] == len(images), info
                job = api_json(admin, 'POST', base, '/api/admin/media/variants/regenerate',
                               {'batch_size': len(images)}, csrf)
                assert job['done'] and job['batch_succeeded'] == len(images), job
            check(label + ' before first Shop visit', live)
            render()


def main():
    parser = argparse.ArgumentParser()
    for name in ('baseline', 'binary', 'artifacts'):
        parser.add_argument('--' + name, required=True, type=Path)
    args = parser.parse_args()
    args.artifacts.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='conditional-shop-') as tmp, sync_playwright() as pw:
        browser = pw.chromium.launch(channel='chrome', headless=True)
        try:
            exercise(args, Path(tmp) / 'site', browser.new_context(), pw.request.new_context())
        finally:
            browser.close()


if __name__ == '__main__':
    main()
