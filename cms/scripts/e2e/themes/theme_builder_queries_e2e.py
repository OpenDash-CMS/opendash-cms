"""Run the R08/R09 contract against an isolated local site and Chrome."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
from copy import deepcopy
import json
from pathlib import Path
import secrets
from urllib.parse import urlsplit
import tempfile

from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, stop_server
from studio_template_regions_e2e import activate, document, install, launch_studio_server, mutation, reset, save


def exercise(ctx, base):
    password = secrets.token_urlsafe(22) + 'Aa1!'
    api_json(ctx, 'POST', base, '/auth/setup', {'username': 'admin', 'password': password}, expected=201)
    csrf = admin_login(ctx, base, 'admin', password, cms_locale='en')
    activate(ctx, base, csrf, install(ctx, base, csrf, 'queries-contract'))
    headers = {'Origin': base, 'X-CSRF-Token': csrf}
    token = ctx.request.post(base + '/api/admin/tokens', headers=headers, data={
        'name': 'queries-contract', 'preset': 'full_stack_developer'}).json()['token']
    auth = {'Authorization': 'Bearer ' + token}

    def mcp(name, arguments, fail=False):
        rpc = {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': name, 'arguments': arguments}}
        result = ctx.request.post(base + '/mcp', headers=auth, data=rpc).json()['result']
        text = result['content'][0]['text']
        assert bool(result.get('isError')) == fail, (name, text[:180])
        return json.loads(text)

    schema = ctx.request.get(base + '/api/v1/schemas/builder', headers=auth).json()
    assert schema == mcp('schema_get', {'kind': 'builder'})
    assert schema['x-opendash-edit-policy']['remote_change'] is False
    catalog = mcp('get_block_schema', {'block_ids': ['core/list', 'core/term-list']})
    assert all(key in json.dumps(catalog) for key in ['term_source', 'current_term', 'entry_terms', 'show_count'])
    news = api_json(ctx, 'POST', base, '/api/admin/taxonomy/terms', {
        'kind': 'category', 'name': 'News', 'slug': 'r09-news', 'parent_id': None}, csrf, expected=201)
    config = api_json(ctx, 'GET', base, '/api/admin/content-types/post/effective-editor-config')
    api_json(ctx, 'POST', base, '/api/admin/content-types/post/entries/composite', {
        'expected_schema_token': config['schema_token'], 'title': 'Outside context', 'slug': 'outside-context',
        'publication_status': 'published', 'values': {'body': '<p>Post</p>'}, 'term_ids': [news['id']]}, csrf, expected=201)
    blocks = [{'id': 'hero', 'block_id': 'core/section', 'children': [
        {'id': 'title', 'block_id': 'core/heading', 'props': {'text': 'Shop title'}},
        {'id': 'terms', 'block_id': 'core/term-list', 'props': {'taxonomy_key': 'category', 'show_count': True}},
        {'id': 'related', 'block_id': 'core/list', 'props': {
            'type_key': 'post', 'taxonomy_key': 'category', 'term_source': 'current_term',
            'include_descendants': True, 'empty_state': {'empty_message': 'No archive context'}}}]}]
    entry = {'content_type': 'page', 'slug': 'r08-query', 'title': 'Query', 'status': 'published', 'builder_blocks': blocks}
    bp = {'blueprint_version': 1, 'entries': [entry]}
    mcp('blueprint_apply', {'blueprint': bp, 'dry_run': False})
    pages = api_json(ctx, 'GET', base, '/api/admin/content-types/page/entries')
    page_id = next(p['id'] for p in pages if p['slug'] == entry['slug'])
    route = f'/api/admin/entries/page/{page_id}/builder'
    read = lambda: api_json(ctx, 'GET', base, route)
    opened = read()
    doc = opened['document']
    preview = api_json(ctx, 'POST', base, route + '/preview', doc, csrf)
    for html in [preview['html'], ctx.request.get(base + '/r08-query').text()]:
        assert 'builder-term-list' in html and 'r09-news' in html and 'No archive context' in html, html[:200]
    print('PASS discovery, directory, empty context and preview/public parity', flush=True)

    def put(candidate, version, intent=None):
        h = {**headers, 'If-Match': f'"v{version}"'}
        if intent is not None:
            h['X-OpenDash-Policy-Only'] = intent
        return ctx.request.put(base + route, headers=h, data=candidate)

    version = opened['version']
    doc['blocks'][0]['meta'] = {'edit_policy': 'structure'}
    editor = ctx.browser.new_context()
    policy_headers = {'Origin': base, 'If-Match': f'"v{version}"', 'X-OpenDash-Policy-Only': '1'}
    assert editor.request.put(base + route, headers=policy_headers, data=doc).status == 401
    api_json(ctx, 'POST', base, '/api/admin/users', {
        'username': 'query_editor', 'password': password, 'role': 'editor'}, csrf, expected=201)
    editor_csrf = admin_login(editor, base, 'query_editor', password)
    rejected = editor.request.put(base + route, headers={**policy_headers, 'X-CSRF-Token': editor_csrf}, data=doc)
    assert rejected.status == 403, (rejected.status, rejected.text()[:180])
    editor.close()
    assert put(doc, version, 'bad').status == 400
    assert put(doc, version).status == 403
    locked = put(doc, version, '1')
    assert locked.ok, (locked.status, locked.text()[:240])
    assert put(doc, version, '1').status == 412
    version = locked.json()['version']
    rejected_reset = ctx.request.post(base + route + '/reset', data={'confirm': True},
                                      headers={**headers, 'If-Match': f'"v{version}"'})
    assert rejected_reset.status == 422 and 'builder_policy_violation' in rejected_reset.text()
    combined = deepcopy(doc)
    combined['blocks'][0]['meta']['edit_policy'] = 'locked'
    combined['blocks'][0]['children'][0]['props']['text'] = 'Also changed'
    assert put(combined, version, '1').status == 422
    revisions = f'/api/admin/content-types/page/entries/{page_id}/revisions'
    history = api_json(ctx, 'GET', base, revisions)
    baseline = min(history['items'], key=lambda item: item['revision_number'])
    restored = ctx.request.post(base + revisions + f'/{baseline["id"]}/restore',
                                headers={**headers, 'If-Match': f'"v{version}"'},
                                data={'acknowledge_missing_refs': False})
    assert not restored.ok and 'builder_policy_violation' in restored.text(), (restored.status, restored.text()[:240])
    assert api_json(ctx, 'GET', base, revisions)['total'] == history['total']
    invalid = deepcopy(doc)
    invalid['blocks'][0]['children'].reverse()
    blocked = put(invalid, version)
    assert blocked.status == 422 and 'builder_policy_violation' in blocked.text(), blocked.text()[:200]
    for dry in [True, False]:
        result = mcp('blueprint_apply', {'blueprint': bp, 'dry_run': dry}, True)
        assert 'builder_policy_violation' in json.dumps(result), str(result)[:200]
    assert read()['version'] == version
    initial = deepcopy(bp)
    initial['entries'][0]['slug'] = 'initial-policy'
    initial['entries'][0]['builder_blocks'][0]['meta'] = {'edit_policy': 'structure'}
    for dry in ['true', 'false']:
        path = '/blueprint/apply?mode=upsert&dry_run=' + dry
        remote = ctx.request.post(base + '/api/v1' + path, headers=auth, data=initial)
        assert remote.status == 422 and 'builder_policy_violation' in remote.text(), remote.text()[:180]
        created = ctx.request.post(base + '/api/admin' + path, headers=headers, data=initial)
        assert created.ok, (created.status, created.text()[:240])
    print('PASS session-only policy authority, new Admin Blueprint and remote rejection', flush=True)
    doc['blocks'][0]['children'][0]['props']['text'] = 'Edited shop'
    saved = put(doc, version)
    assert saved.ok, saved.text()[:250]
    print('PASS isolated policy change, stale save, structural rejection, import rollback and content edit', flush=True)

    page = ctx.new_page()
    page.goto(base + f'/admin/#/studio/entry/page/{page_id}', wait_until='networkidle')
    section = page.locator('button[role="treeitem"][data-node-id="hero"]')
    expect(section).to_be_visible(timeout=20000)
    expect(page.get_by_test_id('studio-tree-node-hero')).to_have_attribute('draggable', 'false')
    section.focus()
    page.keyboard.press('Delete')
    expect(section).to_be_visible()
    section.dblclick()
    policy = page.get_by_label('Editing policy')
    expect(policy).to_have_value('structure')
    with page.expect_response(lambda r: r.request.method == 'PUT' and r.url.endswith(route)) as write:
        policy.select_option('locked')
    assert write.value.ok, write.value.text()[:240]
    page.keyboard.press('Control+z')
    page.reload(wait_until='networkidle')
    section.dblclick()
    expect(policy).to_have_value('locked')
    doc['blocks'][0]['meta']['edit_policy'] = 'locked'
    doc['blocks'][0]['children'][0]['props']['text'] = 'Forbidden change'
    assert put(doc, read()['version']).status == 422
    with page.expect_response(lambda r: r.request.method == 'PUT' and r.url.endswith(route)) as write:
        policy.select_option('')
    assert write.value.ok and not read()['document']['blocks'][0].get('meta')
    print('PASS Chrome tree, policy controls, undo boundary, reload and unlock', flush=True)

    def template_policy(source, lock):
        ast = deepcopy(source['document'])
        meta = ast['blocks'][0].setdefault('meta', {})
        if lock:
            meta['edit_policy'] = 'locked'
        else:
            del meta['edit_policy']
        checked = mutation(ctx, 'POST', base, '/api/admin/studio/preview',
                           {'target': source['target'], 'document': source['document']}, csrf)
        extra = {'X-OpenDash-Policy-Only': '1'}
        if source['version']:
            extra['If-Match'] = f'"v{source["version"]}"'
        mutation(ctx, 'PUT', base, '/api/admin/template-overrides', {
            'target': source['target'], 'document': ast, 'region_key': source['region_key'],
            'source_token': source['source_token'], 'candidate_token': checked['candidate_token'],
        }, csrf, extra, expected=200 if source['version'] else 201)

    template_policy(document(ctx, base, 'part:header'), True)
    protected = document(ctx, base, 'part:header')
    rejection = ctx.request.post(base + f'/api/admin/template-overrides/{protected["override_id"]}/reset',
                                 headers={**headers, 'If-Match': f'"v{protected["version"]}"'},
                                 data={'source_token': protected['source_token']})
    assert not rejection.ok and 'builder_policy_violation' in rejection.text(), rejection.text()[:240]
    assert document(ctx, base, 'part:header')['version'] == protected['version']
    template_policy(protected, False)
    reset(ctx, base, csrf, document(ctx, base, 'part:header'))
    print('PASS revision rollback and protected template part reset', flush=True)

    other = api_json(ctx, 'POST', base, '/api/admin/taxonomy/terms', {
        'kind': 'category', 'name': 'Retail', 'slug': 'r09-retail', 'parent_id': None}, csrf, expected=201)
    for slug, title, term in [('news-pair', 'News sibling', news), ('retail-only', 'Retail only', other)]:
        api_json(ctx, 'POST', base, '/api/admin/content-types/post/entries/composite', {
            'expected_schema_token': config['schema_token'], 'title': title, 'slug': slug,
            'publication_status': 'published', 'values': {'body': '<p>Body</p>'}, 'term_ids': [term['id']]},
            csrf, expected=201)
    rows = api_json(ctx, 'GET', base, '/api/admin/content-types/post/entry-table?limit=100')['items']
    links = {row['title']: urlsplit(row['public_url']).path for row in rows if row.get('public_url')}
    entry_ids = {urlsplit(row['public_url']).path: row['id'] for row in rows if row.get('public_url')}
    public = ctx.new_page()
    preview_page = ctx.browser.new_page(java_script_enabled=False)
    public.goto(base + '/r08-query')
    urls = {item.inner_text(): urlsplit(item.get_attribute('href')).path
            for item in public.locator('.builder-term-list a').all()}
    for target, source, cases in [
        ('single', 'entry_terms', [(links['Outside context'], ['News sibling'], ['Outside context', 'Retail only']),
                                  (links['Retail only'], ['Empty scope'], ['News sibling'])]),
        ('taxonomy', 'current_term', [(urls['Retail'], ['Retail only'], ['News sibling']),
                                    (urls['News'], ['News sibling', 'Outside context'], ['Retail only'])]),
    ]:
        original = document(ctx, base, target)
        candidate = deepcopy(original['document'])
        candidate['blocks'].append({'id': 'scope-check', 'block_id': 'core/list',
                                    'meta': {'html_id': 'scope-check'},
                                    'props': {'type_key': 'post', 'taxonomy_key': 'category', 'term_source': source,
                                              'empty_state': {'empty_message': 'Empty scope'}}})
        save(ctx, base, csrf, original, candidate)
        for path, include, exclude in cases + cases[:1]:
            if target == 'single':
                selection = {'preview_entry': {'type_key': 'post', 'entry_id': entry_ids[path]}}
            else:
                term = other if path == urls['Retail'] else news
                selection = {'preview_term': {'taxonomy_key': 'category', 'term_id': term['id']}}
            preview = mutation(ctx, 'POST', base, '/api/admin/studio/preview', {
                'target': original['target'], 'document': candidate, 'preview_annotations': False, **selection}, csrf)
            preview_page.set_content(preview['html'], wait_until='domcontentloaded')
            rendered = preview_page.locator('#scope-check').text_content(timeout=5000)
            assert all(text in rendered for text in include) and all(text not in rendered for text in exclude), (path, rendered)
            public.goto(base + path)
            scope = public.locator('#scope-check')
            assert scope.count() == 1, (target, path, public.locator('.builder-list').count())
            content = scope.inner_text()
            assert all(text in content for text in include) and all(text not in content for text in exclude), (path, content)
        reset(ctx, base, csrf, document(ctx, base, target))
        print('PASS Studio preview, isolated public contexts and reset', target, flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='opendash-queries-') as folder:
        root = Path(folder)
        server, url = launch_studio_server(args.binary.resolve(), root, root / 'server.log')
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='chrome', headless=True)
                exercise(browser.new_context(), url)
                browser.close()
        finally:
            stop_server(server)
