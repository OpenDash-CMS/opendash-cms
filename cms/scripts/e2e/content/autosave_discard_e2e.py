#!/usr/bin/env python3
"""Check the Studio status toast, failed discard, retained recovery, and a real retry."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import secrets
import tempfile
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import admin_login, api_json, launch_server, stop_server
from revisions_autosave_e2e import create_composite


def check_surface(ctx, base, csrf, surface):
    item = create_composite(ctx, base, csrf, 'page', surface, 'demo-' + surface,
                            {'body': '<p>Original</p>'})
    eid = item['id']
    path = f'/api/admin/content-types/page/entries/{eid}/autosave'
    data = {'source_surface': surface, 'base_version': item['version'], 'client_seq': 1}
    if surface == 'studio':
        data['builder_document'] = {'schema_version': 1, 'blocks': [
            {'id': 'hero', 'block_id': 'core/text', 'props': {'content': '<p>Recover me</p>'}},
        ]}
    else:
        data.update(title='Test changes', values={'body': '<p>Recover me</p>'})
    api_json(ctx, 'PUT', base, path, data, csrf)
    original = api_json(ctx, 'GET', base, path)['autosave']
    assert original
    page = ctx.new_page()
    try:
        route = f'pages/{eid}/edit' if surface == 'editor' else f'studio/entry/page/{eid}'
        page.goto(base + '/admin/#/' + route)
        button = page.get_by_test_id('autosave-banner-discard')
        notice = page.locator('#autosave-discarded')
        expect(button).to_be_visible(timeout=20000)
        if surface == 'studio':
            status = page.locator('#studio-status-toast')
            expect(status).to_be_in_viewport()
            expect(status).to_have_attribute('role', 'status')
            expect(status).to_contain_text('Editing studio.')
            expect(page.locator('aside').get_by_text('Editing studio.', exact=True)).to_have_count(0)
            assert status.evaluate("""el => {
                const box = el.getBoundingClientRect();
                return getComputedStyle(el).position === 'fixed' &&
                    innerHeight - box.bottom <= 32 && innerWidth - box.right <= 32;
            }""")
            expect(status).to_have_count(0, timeout=5500)
            page.reload()
            status.get_by_role('button', name='Dismiss notification').click(timeout=20000)
            expect(status).to_have_count(0, timeout=1000)
            print('PASS Studio editing toast placement, automatic and manual dismissal', flush=True)

        def reject(request):
            if request.request.method == 'DELETE':
                return request.fulfill(status=500, json={'error': 'Test discard error'})
            return request.continue_()

        def deleting(response):
            return response.url.endswith(path) and response.request.method == 'DELETE'

        page.route(base + path, reject)
        with page.expect_response(deleting) as failed:
            button.click()
        assert failed.value.status == 500
        if surface == 'studio':
            failure = page.get_by_test_id('studio-discard-error')
            expect(failure).to_be_visible()
            expect(failure).to_be_in_viewport()
            expect(failure).to_have_attribute('role', 'alert')
            expect(status).to_have_count(0)
        expect(button).to_be_enabled()
        expect(page.get_by_test_id('autosave-banner-restore')).to_be_visible()
        expect(notice).to_have_count(0)
        assert api_json(ctx, 'GET', base, path)['autosave'] == original

        page.unroute(base + path, reject)
        with page.expect_response(deleting) as retry:
            button.click()
        assert retry.value.ok
        expect(button).to_have_count(0)
        if surface == 'studio':
            expect(failure).to_have_count(0)
        expect(notice).to_be_visible()
        expect(page.get_by_text('Server autosave discarded.', exact=True)).to_have_count(1)
        expect(notice).to_have_count(0, timeout=5500)
        assert api_json(ctx, 'GET', base, path)['autosave'] is None
        print('PASS', surface, '500 retained recovery and retry discarded once', flush=True)
    finally:
        page.close()


def run(binary):
    with tempfile.TemporaryDirectory(prefix='opendash-discard-') as directory:
        proc, base = launch_server(binary, Path(directory))
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='chrome', headless=True)
                ctx = browser.new_context()
                password = 'A1!' + secrets.token_urlsafe(26)
                api_json(ctx, 'POST', base, '/auth/setup',
                         {'username': 'admin', 'password': password}, expected=201)
                csrf = admin_login(ctx, base, 'admin', password, cms_locale='en')
                for surface in ['studio', 'editor']:
                    check_surface(ctx, base, csrf, surface)
                browser.close()
        finally:
            stop_server(proc)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', required=True, type=Path)
    run(parser.parse_args().binary.resolve())
