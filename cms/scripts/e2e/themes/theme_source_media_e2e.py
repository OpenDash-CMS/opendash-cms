"""Anonymous media access from a real active theme on an isolated temporary site."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import copy
import pathlib
import tempfile

from playwright.sync_api import sync_playwright
from e2e_helpers import admin_login, api_json, make_png, stop_server
from studio_template_regions_e2e import activate, document, install, launch_studio_server, reset, save


def seed(ctx, base):
    password = 'Synthetic-Theme-123!'
    api_json(ctx, 'POST', base, '/auth/setup', {'username': 'admin', 'password': password}, expected=201)
    csrf = admin_login(ctx, base, 'admin', password, cms_locale='en')
    upload = ctx.request.post(base + '/api/admin/media', data=make_png(seed=93), headers={
        'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'image/png', 'X-File-Name': 'source.png'})
    assert upload.status == 201, upload.text()
    asset = upload.json()
    media = asset['id']
    paths = [f'/media/{media}/file', '/uploads/' + asset['original_relative_path']]
    return csrf, media, paths


def exercise(ctx, guest, base):
    csrf, media, paths = seed(ctx, base)
    validators = {}

    def visible(label, allowed):
        for path in paths:
            headers = {'If-None-Match': validators[path]} if not allowed and path in validators else {}
            res = guest.get(base + path, headers=headers)
            assert res.status == (200 if allowed else 404), (label, path, res.status)
            if allowed:
                assert res.headers['content-type'].startswith('image/')
                if 'etag' in res.headers:
                    validators[path] = res.headers['etag']
        print('PASS', label, flush=True)

    theme = install(ctx, base, csrf, 'media-source', media)
    visible('installed inactive theme', False)
    activate(ctx, base, csrf, theme)
    visible('active source before first save', True)
    assert 'Source only' in guest.get(base + '/').text()
    source = document(ctx, base, 'part:header')
    assert source['override_id'] is None
    ast = copy.deepcopy(source['document'])
    column = ast['blocks'][0]['children'][0]['children'][0]
    assert column['children'][-1]['id'] == 'header-photo'
    column['children'].pop()
    save(ctx, base, csrf, source, ast)
    visible('masked part with cached validator', False)
    reset(ctx, base, csrf, document(ctx, base, 'part:header'))
    visible('reset source', True)
    other = install(ctx, base, csrf, 'media-other')
    activate(ctx, base, csrf, other)
    visible('theme switch with cached validator', False)
    activate(ctx, base, csrf, theme)
    visible('reactivated theme', True)
    assert len(validators) == len(paths), 'Both media URLs must have cache validators'


def check_upgrade(old_binary, binary, artifacts):
    # No override, save, login or reactivation after upgrading the site.
    with tempfile.TemporaryDirectory(prefix='opendash-media-upgrade-') as tmp, sync_playwright() as pw:
        root = pathlib.Path(tmp)
        proc, base = launch_studio_server(old_binary, root, artifacts / 'before-upgrade.log')
        try:
            browser = pw.chromium.launch(channel='chrome', headless=True)
            ctx = browser.new_context()
            guest = pw.request.new_context()
            csrf, media, paths = seed(ctx, base)
            activate(ctx, base, csrf, install(ctx, base, csrf, 'upgrade-source', media))
            assert document(ctx, base, 'part:header')['override_id'] is None
            before = [guest.get(base + path).status for path in paths]
            browser.close()
        finally:
            stop_server(proc)
        for phase in ('upgrade', 'restart'):
            proc, base = launch_studio_server(binary, root, artifacts / (phase + '.log'))
            try:
                for path in paths:
                    res = guest.get(base + path)
                    assert res.status == 200 and res.headers['content-type'].startswith('image/'), (phase, res.status)
                print('PASS', phase, 'both anonymous image URLs before any save, prior statuses', before, flush=True)
            finally:
                stop_server(proc)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', required=True, type=pathlib.Path)
    parser.add_argument('--artifacts', required=True, type=pathlib.Path)
    parser.add_argument('--upgrade-from', type=pathlib.Path, help='Optional pre-0086 binary for a separate upgrade site')
    args = parser.parse_args()
    args.artifacts.mkdir(parents=True, exist_ok=True)
    if args.upgrade_from:
        check_upgrade(args.upgrade_from.resolve(), args.binary.resolve(), args.artifacts)
    with tempfile.TemporaryDirectory(prefix='opendash-source-media-') as tmp:
        proc, base = launch_studio_server(args.binary.resolve(), pathlib.Path(tmp), args.artifacts / 'source-media.log')
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='chrome', headless=True)
                exercise(browser.new_context(), pw.request.new_context(), base)
                browser.close()
        finally:
            stop_server(proc)


if __name__ == '__main__':
    main()
