"""Single-entry F09 / F11a acceptance using only a disposable site and Admin HTTP."""
import argparse
import copy
import io
import secrets
import tempfile
import zipfile
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, stop_server
from studio_template_regions_e2e import activate, document, fixture_theme, launch_studio_server, open_studio, save


def install(ctx, base, csrf):
    theme = 'binding-sample'
    out = io.BytesIO()
    with zipfile.ZipFile(io.BytesIO(fixture_theme(theme))) as source, zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as dest:
        for name in source.namelist():
            data = source.read(name)
            if name == 'single.html':
                probe = ('{% if entry.terms.category and entry.terms.category[0].fields is defined %}'
                         '<p id="term-note">{{ entry.terms.category[0].fields.note }}</p>{% endif %}')
                data = data.replace(b'<main ', probe.encode() + b'<main ', 1)
            dest.writestr(name, data)
    r = ctx.request.post(base + '/api/admin/themes', data=out.getvalue(), headers={
        'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'application/zip'})
    assert r.status == 201, r.text()[:600]
    activate(ctx, base, csrf, {'theme_id': theme, 'revision_id': r.json().get('revision_id')})


def exercise(ctx, guest, base):
    password = 'Test-' + secrets.token_hex(16) + '!9'
    api_json(ctx, 'POST', base, '/auth/setup', {'username': 'admin', 'password': password}, expected=201)
    csrf = admin_login(ctx, base, 'admin', password, cms_locale='en')
    install(ctx, base, csrf)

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
        'fields': [repeater, {'type': 'text', 'key': 'note', 'label': 'Note'},
                   dict(repeater, key='internal', acl={'public_exposure': 'private'})],
    })
    config = get('taxonomy/definitions/category/effective-editor-config')
    assert config['binding_sources'] == {'faq': {'question': 'text', 'answer': 'textarea', 'cta': 'link'}}
    rows = [{'question': 'First question', 'answer': 'A <script>bad()</script> & B',
             'cta': {'label': 'Contact us', 'url': '/contact', 'new_tab': True, 'nofollow': True}},
            {'question': 'Second question', 'answer': 'Second answer'}]
    term = add('taxonomy/terms', {'kind': 'category', 'name': 'Samples', 'slug': 'samples',
               'schema_token': config['schema_token'], 'values': {'faq': rows, 'note': 'Category note'}})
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
    page = ctx.new_page()
    frame = open_studio(page, base, 'single', path)
    expect(frame.locator('[data-od-binding-term]')).to_have_text('Samples', timeout=20000)
    expect(frame.locator('details.od-accordion-item')).to_have_count(2)
    term_url = 'taxonomy/terms/' + str(term['id'])
    config = get(term_url + '/effective-editor-config')
    api_json(ctx, 'PATCH', base, '/api/admin/' + term_url, {'schema_token': config['schema_token'],
        'values': {'faq': [], 'note': 'Edited note'}}, csrf, {'If-Match': '"v%d"' % term['version']})
    refreshed = guest.request.get(base + path, headers={'If-None-Match': response.headers.get('etag', '"old"')})
    assert refreshed.status == 200 and 'Edited note' in refreshed.text()
    assert 'First question' not in refreshed.text() and 'Manual only' not in refreshed.text()
    print('PASS linked fields, visibility, manual retention, public desktop/mobile, keyboard, Studio and term edits')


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
