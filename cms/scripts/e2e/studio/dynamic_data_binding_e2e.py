"""Single-entry F09 / F11a acceptance using only a disposable site and Admin HTTP."""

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
import secrets
import tempfile
import zipfile
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright
from remote_website_builder_e2e import mcp_call
from e2e_helpers import admin_login, api_json, stop_server
from studio_template_regions_e2e import activate, document, fixture_theme, launch_studio_server, mutation, open_studio, save


def install(ctx, base, csrf):
    theme = 'binding-sample'
    out = io.BytesIO()
    with zipfile.ZipFile(io.BytesIO(fixture_theme(theme))) as source, zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as dest:
        for name in source.namelist():
            data = source.read(name)
            if name == 'theme.json':
                manifest = json.loads(data)
                manifest['templates'].append({'kind': 'single', 'content_type': 'product', 'file': 'single-product.html'})
                data = json.dumps(manifest).encode()
            if name == 'single.html':
                dest.writestr('single-product.html', data)
                probe = ('{% if entry.terms.category and entry.terms.category[0].fields is defined %}'
                         '<p id="term-note">{{ entry.terms.category[0].fields.note }}</p>{% endif %}')
                data = data.replace(b'<main ', probe.encode() + b'<main ', 1)
            dest.writestr(name, data)
    r = ctx.request.post(base + '/api/admin/themes', data=out.getvalue(), headers={
        'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'application/zip'})
    assert r.status == 201, r.text()[:600]
    activate(ctx, base, csrf, {'theme_id': theme, 'revision_id': r.json().get('revision_id')})


def check_discovery(ctx, base, token):
    response = ctx.request.get(base + '/api/v1/blocks', headers={'Authorization': 'Bearer ' + token})
    assert response.status == 200, response.status
    schema = next(row['schema'] for row in response.json()['items'] if row['block_id'] == 'core/accordion')
    error, mcp = mcp_call(ctx, base, token, 'get_block_schema', {'block_ids': ['core/accordion']})
    assert not error and mcp['items'][0]['schema'] == schema
    assert {'source', 'taxonomy_key', 'field_key', 'title_key', 'body_key', 'link_key'} <= {f['key'] for f in schema['fields']}
    invalid = {'id': 'broken', 'block_id': 'core/accordion', 'props': {
        'source': 'term_repeater', 'taxonomy_key': 'category', 'field_key': 'faq',
        'title_key': 'row[0].question', 'body_key': 'answer'}}
    blueprint = {'blueprint_version': 1, 'entries': [{'content_type': 'page', 'slug': 'invalid-binding',
                 'status': 'published', 'title': 'Invalid', 'builder_blocks': [invalid]}]}
    rest = ctx.request.post(base + '/api/v1/blueprint/apply?dry_run=true', data=blueprint,
                            headers={'Authorization': 'Bearer ' + token})
    assert rest.status == 422, (rest.status, rest.text()[:350])
    error, details = mcp_call(ctx, base, token, 'blueprint_apply', {'blueprint': blueprint, 'dry_run': True})
    assert error and details == rest.json()['error']['details'], details
    assert details['field_errors'][0]['code'] == 'builder.invalid_field', details
    print('PASS REST and MCP schema, invalid Blueprint rejected by both transports', flush=True)


def exercise(ctx, guest, base):
    password = 'Test-' + secrets.token_hex(16) + '!9'
    api_json(ctx, 'POST', base, '/auth/setup', {'username': 'admin', 'password': password}, expected=201)
    csrf = admin_login(ctx, base, 'admin', password, cms_locale='en')

    api_json(ctx, 'POST', base, '/api/admin/commerce/toggle', {'enabled': True}, csrf)
    install(ctx, base, csrf)

    token = ctx.request.post(base + '/api/admin/tokens', headers={'Origin': base, 'X-CSRF-Token': csrf},
                             data={'name': 'binding-test', 'preset': 'full_stack_developer'}).json()['token']
    check_discovery(guest, base, token)

    def get(path):
        return api_json(ctx, 'GET', base, '/api/admin/' + path)

    def add(path, values):
        return api_json(ctx, 'POST', base, '/api/admin/' + path, values, csrf, expected=201)

    fields = [{'type': typ, 'key': key, 'label': key.title()} for typ, key in
              [('text', 'question'), ('textarea', 'answer'), ('link', 'cta')]]
    repeater = {'type': 'repeater', 'key': 'faq', 'label': 'Questions', 'fields': fields, 'max_items': 50}
    add('content-field-groups', {
        'local_key': 'category_help', 'title': 'Category help',
        'location': [[{'param': 'taxonomy_term', 'op': 'eq', 'value': 'category'}]],
        'fields': [repeater,
                   dict(repeater, key='reference', fields=[fields[0], dict(fields[1], default='A' * 1220)]),
                   {'type': 'text', 'key': 'note', 'label': 'Note'},
                   dict(repeater, key='internal', acl={'public_exposure': 'private'})],
    })
    config = get('taxonomy/definitions/category/effective-editor-config')
    assert set(config['binding_sources']) == {'faq', 'reference'}
    assert config['binding_sources']['faq'] == {'question': 'text', 'answer': 'textarea', 'cta': 'link'}
    editor_password = 'Test-' + secrets.token_hex(16) + '!9'
    add('users', {'username': 'binding_editor', 'password': editor_password, 'role': 'editor'})
    editor = ctx.browser.new_context()
    admin_login(editor, base, 'binding_editor', editor_password)
    editor_config = api_json(editor, 'GET', base, '/api/admin/taxonomy/definitions/category/effective-editor-config')
    assert editor_config['binding_sources'] == config['binding_sources']
    editor.close()
    print('PASS Editor source metadata', flush=True)
    rows = [{'question': 'First question', 'answer': 'A <script>bad()</script> & B',
             'cta': {'label': 'Contact us', 'url': '/contact', 'new_tab': True, 'nofollow': True}},
            {'question': 'Second question', 'answer': 'Second answer'}]
    term = add('taxonomy/terms', {'kind': 'category', 'name': 'Samples', 'slug': 'samples',
               'schema_token': config['schema_token'], 'values': {'faq': rows, 'note': 'Category note',
               'reference': [{'question': 'ref'} for _ in range(50)]}})
    token = get('content-types/post/effective-editor-config')['schema_token']
    add('content-types/post/entries/composite', {'expected_schema_token': token,
        'title': 'Sample post', 'slug': 'binding-sample', 'publication_status': 'published',
        'values': {'body': '<p>Preserved</p>'}, 'term_ids': [term['id']]})
    record = next(item for item in get('content-types/post/entry-table?limit=100')['items'] if item['title'] == 'Sample post')
    path = urlsplit(record['public_url']).path
    source = document(ctx, base, 'single')
    ast = copy.deepcopy(source['document'])
    target = ast['blocks'][0]['children'][0]['children'][0]['children']
    props = {'source': 'term_repeater', 'taxonomy_key': 'category', 'field_key': 'faq',
             'title_key': 'question', 'body_key': 'answer', 'link_key': 'cta', 'open_first': True}
    target.append({'id': 'bound-faq', 'block_id': 'core/accordion', 'props': props, 'children': [
        {'id': 'dormant', 'block_id': 'core/accordion-item', 'props': {'title': 'Manual only'}}]})
    save(ctx, base, csrf, source, ast)
    assert 'Manual only' in str(document(ctx, base, 'single')['document'])
    public = guest.new_page()
    for width in (1280, 390):
        public.set_viewport_size({'width': width, 'height': 900})
        response = public.goto(base + path)
        assert response.status == 200, (response.status, public.content()[:500])
        expect(public.locator('#term-note')).to_have_text('Category note')
        items = public.locator('details.od-accordion-item')
        expect(items).to_have_count(2)
        expect(items.first).to_have_attribute('open', '')
        expect(items.first.locator('p')).to_have_text(rows[0]['answer'])
        expect(items.first.locator('script')).to_have_count(0)
        expect(items.first.locator('a')).to_have_attribute('rel', 'noopener noreferrer nofollow')
        assert 'Manual only' not in public.content()
        items.last.locator('summary').press('Enter')
        expect(items.last).to_have_attribute('open', '')
        expect(items.first).not_to_have_attribute('open', '')
    print('PASS guest post and keyboard', flush=True)
    page = ctx.new_page()
    frame = open_studio(page, base, 'single', path)
    expect(frame.locator('[data-od-binding-term]')).to_have_text('Samples', timeout=20000)
    expect(frame.locator('details.od-accordion-item')).to_have_count(2)
    frame.locator('[data-od-binding-term]').click()
    node = page.locator('[data-node-id="bound-faq"]')
    if node.is_visible():
        node.dblclick()
    for name, selected in [('taxonomy_key', 'category'), ('field_key', 'faq'), ('title_key', 'question'),
                           ('body_key', 'answer'), ('link_key', 'cta')]:
        control = page.get_by_test_id('accordion-' + name)
        expect(control).to_be_enabled(timeout=12000)
        expect(control).to_have_value(selected)
        expect(control.locator(f'option[value="{selected}"]:not([disabled])')).to_have_count(1)
    expect(page.get_by_test_id('accordion-field_key').locator('option[value="internal"]')).to_have_count(0)
    expect(page.get_by_test_id('accordion-title_key').locator('option[value="answer"]')).to_have_count(0)
    selector = page.get_by_test_id('accordion-source')
    selector.select_option('manual')
    expect(frame.locator('details.od-accordion-item summary')).to_have_text(['Manual only'], timeout=20000)
    selector.select_option('term_repeater')
    expect(frame.locator('details.od-accordion-item')).to_have_count(2, timeout=15000)
    expect(page.get_by_test_id('accordion-field_key')).to_be_enabled()
    expect(page.get_by_test_id('accordion-field_key')).to_have_value('faq')
    page.get_by_test_id('studio-undo-btn').click()
    expect(frame.locator('details.od-accordion-item summary')).to_have_text(['Manual only'], timeout=20000)
    page.route('**/api/admin/taxonomy/definitions/category/effective-editor-config*', lambda route: route.abort())
    page.get_by_test_id('studio-redo-btn').click()
    expect(frame.locator('details.od-accordion-item')).to_have_count(2, timeout=20000)
    expect(page.get_by_text('No public source is available in this context.', exact=False)).to_be_visible()
    expect(page.get_by_test_id('accordion-field_key')).to_have_value('faq')
    expect(page.get_by_test_id('accordion-field_key')).to_be_disabled()
    print('PASS undo, redo and saved keys on source discovery failure', flush=True)
    page.close()
    page = ctx.new_page()
    print('PASS Studio eligibility and switching to manual and back', flush=True)
    # Near 64 KiB after applying defaults, still below the 16 KiB input limit on the term API.
    source = document(ctx, base, 'single')
    original_size = len(target)
    for index in range(1, 50):
        target.append({'id': f'faq-{index}', 'block_id': 'core/accordion', 'props': props})
    save(ctx, base, csrf, source, ast, expected=200, version=source['version'])
    response = public.goto(base + path)
    items = public.locator('details.od-accordion-item')
    expect(items).to_have_count(100)
    names = items.evaluate_all('nodes => nodes.map(n => n.name)')
    assert len(set(names)) == 50 and all(names)
    items.nth(1).locator('summary').press('Enter')
    expect(items.nth(0)).not_to_have_attribute('open', '')
    expect(items.nth(2)).to_have_attribute('open', '')
    print('PASS 50 independent accordions on a single entry', flush=True)
    term_url = 'taxonomy/terms/' + str(term['id'])
    config = get(term_url + '/effective-editor-config')
    api_json(ctx, 'PATCH', base, '/api/admin/' + term_url, {'schema_token': config['schema_token'],
        'values': {'faq': [], 'note': 'Edited note'}}, csrf, {'If-Match': '"v%d"' % term['version']})
    refreshed = guest.request.get(base + path, headers={'If-None-Match': response.headers.get('etag', '"old"')})
    assert refreshed.status == 200 and 'Edited note' in refreshed.text()
    assert 'First question' not in refreshed.text() and 'Manual only' not in refreshed.text()
    del target[original_size:]

    def preview_code(code):
        preview = mutation(ctx, 'POST', base, '/api/admin/studio/preview', {
            'target': source['target'], 'document': ast}, csrf)
        assert any(item['node_id'] == 'bound-faq' and item['code'] == code for item in preview['diagnostics']), preview['diagnostics']
    preview_code('binding_empty')
    props['field_key'] = 'removed'
    preview_code('binding_schema')
    props['field_key'] = 'faq'
    print('PASS empty and removed sources in preview', flush=True)
    add('content-field-groups', {
        'local_key': 'product_help', 'title': 'Product help',
        'location': [[{'param': 'taxonomy_term', 'op': 'eq', 'value': 'product_cat'}]], 'fields': [repeater],
    })
    product_schema = get('taxonomy/definitions/product_cat/effective-editor-config')
    product_cat = add('taxonomy/terms', {'kind': 'product_cat', 'name': 'Cups', 'slug': 'cups',
        'schema_token': product_schema['schema_token'], 'values': {'faq': rows}})
    add('content-types/product/entries/composite', {
        'expected_schema_token': get('content-types/product/effective-editor-config')['schema_token'],
        'title': 'Sample cup', 'slug': 'sample-cup', 'publication_status': 'published', 'term_ids': [product_cat['id']],
        'values': {}, 'commerce': {'product_kind': 'simple', 'requires_shipping': True,
        'variants': [{'sku': 'QA-CUP', 'price_minor': 90000, 'stock_qty': 10, 'is_default': True}]},
    })
    product = document(ctx, base, 'single:type:product')
    product_ast = copy.deepcopy(product['document'])
    product_ast['blocks'][0]['children'][0]['children'][0]['children'].append({
        'id': 'product-faq', 'block_id': 'core/accordion', 'props': dict(props, taxonomy_key='product_cat')})
    save(ctx, base, csrf, product, product_ast)
    product_response = public.goto(base + '/product/sample-cup')
    assert product_response.status == 200, (product_response.status, public.content()[:500])
    expect(public.locator('details.od-accordion-item')).to_have_count(2)
    frame = open_studio(page, base, 'single:type:product')
    expect(frame.locator('[data-od-binding-term]')).to_have_text('Cups', timeout=20000)
    print('PASS product single template, linked fields, visibility, manual retention, public desktop/mobile, keyboard, Studio and term edits')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--artifacts', type=Path, required=True)
    args = parser.parse_args()
    args.artifacts.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='binding-') as folder, sync_playwright() as pw:
        process, base = launch_studio_server(args.binary.resolve(), Path(folder), args.artifacts / 'server.log')
        try:
            browser = pw.chromium.launch(channel='chrome', headless=True)
            exercise(browser.new_context(), browser.new_context(), base)
            browser.close()
        finally:
            stop_server(process)


if __name__ == '__main__':
    main()
