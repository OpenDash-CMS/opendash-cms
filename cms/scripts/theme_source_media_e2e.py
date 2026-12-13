"""Anonymous media access from a real active theme on an isolated temporary site."""
import argparse
import copy
import pathlib
import tempfile

from playwright.sync_api import sync_playwright
from e2e_helpers import admin_login, api_json, make_png, stop_server
from studio_template_regions_e2e import activate, document, install, launch_studio_server, reset, save


def exercise(ctx, guest, base):
    password = 'Synthetic-Theme-123!'
    api_json(ctx, 'POST', base, '/auth/setup', {'username': 'admin', 'password': password}, expected=201)
    csrf = admin_login(ctx, base, 'admin', password, cms_locale='en')
    upload = ctx.request.post(base + '/api/admin/media', data=make_png(seed=93), headers={
        'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'image/png', 'X-File-Name': 'source.png'})
    assert upload.status == 201, upload.text()
    asset = upload.json()
    media = asset['id']
    paths = [f'/media/{media}/file', '/uploads/' + asset['original_relative_path']]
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


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', required=True, type=pathlib.Path)
    parser.add_argument('--artifacts', required=True, type=pathlib.Path)
    args = parser.parse_args()
    args.artifacts.mkdir(parents=True, exist_ok=True)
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
