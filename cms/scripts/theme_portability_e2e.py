"""Exercise portability against two independent databases. All site roots are disposable."""
import argparse
import base64
from contextlib import closing
import copy
import io
import json
import zipfile
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile

from playwright.sync_api import sync_playwright
from e2e_helpers import admin_login, api_json, make_png, stop_server
from studio_template_regions_e2e import (activate, change, document, fixture_theme, install,
                                         launch_studio_server, reset, save)


def private_name(origin):
    return f'Gốm <b>https://{origin}.invalid</b> /private/{origin} pw=synthetic-{origin}'


def post(slug, **extra):
    return dict(content_type='page', slug=slug, title=slug.title(), **extra)


def product(slug):
    variant = dict(sku='DEMO-' + slug, title='Default', price_minor=12500,
                   track_inventory=False, stock_qty=0, is_default=True)
    return dict(slug=slug, title=slug.title(), categories=['ceramics'], tags=['new'],
                commerce=dict(product_kind='simple', variants=[variant]))


def blueprint(**data):
    return dict(blueprint_version=1, **data)


def install_with_options(ctx, base, csrf):
    raw = io.BytesIO(fixture_theme('portability'))
    out = io.BytesIO()
    with zipfile.ZipFile(raw) as src, zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as dst:
        for name in src.namelist():
            value = src.read(name)
            if name == 'index.html':
                assert b'"Home Hero"' in value
                value = value.replace(b'"Home Hero"', json.dumps(private_name('source')).encode(), 1)
            if name == 'theme.json':
                manifest = json.loads(value)
                manifest['options'].extend([
                    dict(key='featured', label='Featured', type='entry_ref', target_types=['product']),
                    dict(key='collection', label='Collection', type='term_ref', taxonomy='product_cat'),
                    dict(key='caption', label='Caption', type='text'),
                ])
                value = json.dumps(manifest)
            dst.writestr(name, value)
        image = dict(key='photo', type='media', label='Image', media_kind='image')
        cards = dict(type='repeater', key='cards', label='Cards', max_items=4, fields=[image])
        group = dict(type='group', key='gallery', label='Gallery', fields=[cards])
        dst.writestr('blocks/showcase/block.json', json.dumps(dict(
            schema_version=1, id='portability/showcase', title='Showcase', category='content',
            render='render.html', fields=[group])))
        dst.writestr('blocks/showcase/render.html', '<div>Showcase</div>')
    response = ctx.request.post(base + '/api/admin/themes', data=out.getvalue(), headers={
        'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'application/zip'})
    assert response.status == 201, response.text()[:300]
    return dict(theme_id='portability', revision_id=response.json().get('revision_id'))


def check_refs(apply, db):
    shared = [product('bowl'), product('vase')]
    bp = blueprint(commerce=dict(enabled=True, products=shared),
                   theme=dict(options=dict(featured='$product:vase', collection='$term:product_cat:ceramics',
                                           caption='$product:literal')),
                   terms=[dict(taxonomy='product_cat', slug='ceramics', name='Handmade')],
                   entries=[post('showcase', builder_blocks=[dict(
                       block_id='core/list', id='products', meta=dict(name=private_name('entry')), props=dict(
                           query_mode='manual', include_ids=['$product:vase', '$product:bowl']))])],
                   menus=[dict(key='showcase', title='Showcase', slot='primary', items=[
                       dict(label='Vase', entry_slug='vase', content_type='product')])])
    broken = copy.deepcopy(bp)
    ids = broken['entries'][0]['builder_blocks'][0]['props']['include_ids']
    for target in ('$product:missing', '$product:vase', '$term:category:unknown'):
        ids[1] = target
        issue = apply(broken, dry=True, status=422)['field_errors'][0]
        assert issue['path'].endswith('include_ids[1]'), issue
    cycle = copy.deepcopy(bp)
    cycle['entries'][0]['builder_blocks'][0]['props']['include_ids'] = ['$entry:page:showcase']
    assert apply(cycle, dry=True, status=422)['field_errors'][0]['related_path'] == 'entries[0]'
    invalid_product = copy.deepcopy(shared[0])
    invalid_product['builder_blocks'] = [dict(block_id='core/heading', id='heading', props=dict(text='bad\nheading'))]
    error = apply(blueprint(commerce=dict(enabled=True, products=[invalid_product])), dry=True, status=422)
    assert error['field_errors'][0]['path'].startswith('commerce.products[0].builder_blocks'), error
    apply(bp, dry=True)
    assert db.execute("SELECT COUNT(*) FROM content_entries WHERE slug='showcase'").fetchone()[0] == 0
    apply(bp)
    doc = db.execute("""SELECT d.document_json FROM entry_builder_documents d
        JOIN content_entries e ON e.id=d.entry_id WHERE e.slug='showcase'""").fetchone()[0]
    values = json.loads(doc)['blocks'][0]['props']['include_ids']
    assert len(values) == 2
    options = {k: json.loads(v) for k, v in db.execute(
        "SELECT option_key,value_json FROM theme_option_values WHERE owner_id='portability'")}
    assert options['caption'] == '$product:literal' and options['featured'] == values[0], options
    assert db.execute("SELECT slug FROM taxonomy_terms WHERE id=?", (options['collection'],)).fetchone() == ('ceramics',)
    apply(blueprint(commerce=dict(products=[product('pitcher')])))
    missing = blueprint(theme=dict(options=dict(collection='$term:product_cat:missing')))
    assert apply(missing, dry=True, status=422)['field_errors'][0]['path'] == 'theme.options.collection'
    mixed = copy.deepcopy(bp)
    mixed['entries'][0]['builder_blocks'][0]['props']['include_ids'] = ['$product:vase', values[0]]
    assert apply(mixed, dry=True, status=422)['field_errors'][0]['path'].endswith('include_ids[1]')
    assert [db.execute("SELECT slug FROM content_entries WHERE id=?", (i,)).fetchone()[0]
            for i in values] == ['vase', 'bowl']
    assert db.execute("SELECT name FROM taxonomy_terms WHERE kind='product_cat' AND slug='ceramics'").fetchall() == [('Handmade',)]
    assert db.execute("SELECT COUNT(*) FROM taxonomy_terms WHERE kind='product_tag' AND slug='new'").fetchone()[0] == 1
    print('PASS forward references, original list order, product diagnostics and shared terms', flush=True)
    return values


def check_starter(ctx, base, headers, root, binary, db, apply):
    from concurrent.futures import ThreadPoolExecutor
    from urllib.request import Request, urlopen
    from urllib.error import HTTPError
    token = ctx.request.post(base + '/api/admin/tokens', headers=headers, data={
        'name': 'portable', 'preset': 'full_stack_developer'}).json()['token']
    auth = {'Authorization': 'Bearer ' + token}
    endpoint = base + '/api/v1/themes/portability/starter'

    def starter(bp, status=200, **flags):
        r = ctx.request.post(endpoint, headers=auth, data=dict(blueprint=bp, **flags), timeout=90000)
        assert r.status == status, (r.status, r.text()[:300])
        return r.json()

    def mcp(name, args, failed=False):
        msg = {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call',
               'params': {'name': name, 'arguments': args}}
        r = ctx.request.post(base + '/mcp', headers=auth, data=msg, timeout=90000)
        result = r.json()['result']
        assert result['isError'] == failed, result['content'][0]['text'][:250]
        return result['content'][0]['text']

    def cli(*args, rpc=None, code=0):
        env = dict(os.environ, OPENDASH_URL=base, OPENDASH_TOKEN=token, OPENDASH_SITE_ROOT=str(root))
        result = subprocess.run([binary, *args], input=rpc, env=env, text=True, capture_output=True, timeout=90)
        assert result.returncode == code, (result.returncode, result.stderr[:160])
        return json.loads(result.stdout)

    def race(pair):
        bp, ticket = pair
        data = json.dumps(dict(blueprint=bp, apply=True, preview_token=ticket)).encode()
        req = Request(endpoint, headers={**auth, 'Content-Type': 'application/json'}, data=data)
        try:
            with urlopen(req, timeout=90) as response:
                return response.status
        except HTTPError as e:
            return e.code

    sample = blueprint(entries=[post('starter-sample')])
    denied = ctx.request.post(base + '/api/admin/tokens', headers=headers, data={
        'name': 'draft', 'preset': 'safe_draft_assistant'}).json()['token']
    assert ctx.request.post(endpoint, headers={'Authorization': 'Bearer ' + denied},
                            data={'blueprint': sample}).status == 403
    paths = ctx.request.get(base + '/api/v1/openapi.json', headers=auth).json()['paths']
    tools = ctx.request.post(base + '/mcp', headers=auth, data={
        'jsonrpc': '2.0', 'id': 8, 'method': 'tools/list'}).json()['result']['tools']
    for action in ['starter', 'audit']:
        assert any(t['name'] == 'theme_' + action for t in tools)
        assert 'post' in paths['/api/v1/themes/{slug}/' + action]
    starter(blueprint(menus=[dict(key='other', title='Other', slot='primary',
                                 items=[dict(label='Home', url='/')])]), 409)
    assert not db.execute("SELECT 1 FROM site_menus WHERE menu_key='other'").fetchone()
    print('PASS discovery, limited permissions and occupied menu protection', flush=True)
    mcp('blueprint_apply', {'blueprint': sample, 'mode': 'unknown-mode'}, failed=True)
    starter(blueprint(site={'title': 'do not change'}), 422)
    starter(blueprint(commerce={'enabled': True}), 422)
    starter(dict(sample, unknown=[]), 422)
    starter(sample, 422, apply=True)
    ticket = starter(sample)['preview_token']
    starter(blueprint(entries=[post('changed')]), 409, apply=True, preview_token=ticket)
    ticket = starter(sample)['preview_token']
    apply(blueprint(entries=[post('owner-edit')]))
    starter(sample, 409, apply=True, preview_token=ticket)
    assert not db.execute("SELECT 1 FROM content_entries WHERE slug='starter-sample'").fetchone()
    file = root / 'starter.json'
    file.write_text(json.dumps(sample))
    tickets = [cli('theme', 'starter', 'portability', file, '--json')['preview_token'],
               json.loads(mcp('theme_starter', {'slug': 'portability', 'blueprint': sample}))['preview_token']]
    with ThreadPoolExecutor(2) as pool:
        assert sorted(pool.map(race, [(sample, t) for t in tickets])) == [200, 409]
    starter(sample, 409, apply=True, preview_token=tickets[0])
    apply(blueprint(entries=[dict(post('starter-sample'), title='Owner title')]))
    starter(sample, 409)
    assert db.execute("SELECT title FROM content_entries WHERE slug='starter-sample'").fetchall() == [('Owner title',)]
    print('PASS preview token, changed site, concurrent imports and preservation of owner edits', flush=True)

    image = dict(key='sample', content_type='image/png', data_base64=base64.b64encode(make_png(seed=74)).decode())
    media = blueprint(media=[image])
    starter(blueprint(media=[image, dict(image, key='copy')]), 409)
    new = starter(media)
    starter(media, apply=True, preview_token=new['preview_token'])
    starter(media, 409)
    assert db.execute("SELECT count(*) FROM media_assets WHERE lifecycle_state='active'").fetchone()[0] == 1
    failure = blueprint(entries=[post('late-failure')], media=[
        dict(image, data_base64=base64.b64encode(make_png(seed=81)).decode())])
    db.execute("""CREATE TRIGGER deny_insert BEFORE INSERT ON content_entries
                  WHEN NEW.slug='late-failure' BEGIN SELECT RAISE(ABORT,'test rollback'); END""")
    db.commit()
    try:
        ticket = starter(failure)['preview_token']
        starter(failure, 500, apply=True, preview_token=ticket)
    finally:
        db.execute('DROP TRIGGER deny_insert')
        db.commit()
    assert db.execute("SELECT count(*) FROM media_assets WHERE lifecycle_state='active'").fetchone()[0] == 1
    assert not db.execute("SELECT 1 FROM content_entries WHERE slug='late-failure'").fetchone()
    starter(failure, 409, apply=True, preview_token=ticket)
    print('PASS existing image, duplicate image, rollback and cleanup of new uploads', flush=True)

    # Import a product onto an enabled shop without restating the edited term.
    bp = blueprint(commerce=dict(products=[product('teapot')]))
    starter(bp, apply=True, preview_token=starter(bp)['preview_token'])
    starter(bp, 409)
    assert db.execute("SELECT name FROM taxonomy_terms WHERE kind='product_cat' AND slug='ceramics'").fetchall() == [('Handmade',)]
    assert db.execute("SELECT COUNT(*) FROM commerce_variants WHERE sku='DEMO-teapot'").fetchone()[0] == 1
    starter(blueprint(terms=[dict(taxonomy='product_cat', slug='ceramics', name='Replace')]), 409)
    print('PASS starter product with shared category and protection from replacement', flush=True)
    return auth, mcp, cli


def check_channels(report, cli, mcp):
    call = {'jsonrpc': '2.0', 'id': 7, 'method': 'tools/call',
            'params': {'name': 'theme_audit', 'arguments': {'slug': 'portability'}}}
    rpc = cli('mcp', rpc=json.dumps(call) + '\n')['result']
    assert not rpc['isError']
    for result in (report, cli('theme', 'audit', 'portability', '--json',
                               code={'pass': 0, 'fail': 1, 'review': 2}[report['status']]),
                   json.loads(mcp('theme_audit', {'slug': 'portability'})), json.loads(rpc['content'][0]['text'])):
        assert result == report
        raw = json.dumps(result, ensure_ascii=False, separators=(',', ':'))
        assert len(raw.encode()) <= 512 * 1024
        for origin in ['source', 'override', 'entry']:
            for marker in [f'https://{origin}.invalid', f'/private/{origin}', f'synthetic-{origin}', '<b>', 'Gốm']:
                assert marker not in raw, (origin, marker)


def check_audit(ctx, base, auth, mcp, cli, db, root):
    endpoint = base + '/api/v1/themes/portability/audit'

    def audit(**data):
        res = ctx.request.post(endpoint, headers=auth, data=data, timeout=90000)
        assert res.ok, (res.status, res.text()[:300])
        return res.json()

    def snapshot():
        return tuple(db.execute("SELECT revision_id, version FROM runtime_theme_selection")) + tuple(
            db.execute("SELECT id,version,title,values_json FROM content_entries ORDER BY id")) + tuple(
            db.execute("SELECT entry_id,document_json FROM entry_builder_documents ORDER BY entry_id")) + tuple(
            db.execute("SELECT id,version,metadata_version FROM media_assets ORDER BY id"))

    before = snapshot()
    clean = audit()
    assert clean['status'] == 'pass', clean['diagnostics'][:5]
    assert clean['checks']['documents']['checked'] >= 1
    assert all(clean['checks'][k]['status'] == 'not_run' for k in ['install', 'reinstall', 'browser'])
    check_channels(clean, cli, mcp)
    edit = clean['editability']
    assert edit['version'] == 1 and not edit['truncated']
    assert set(edit) == {'version', 'scanned', 'omitted', 'truncated', 'targets', 'blocks', 'references'}
    for key in ('targets', 'blocks', 'references'):
        assert edit['scanned'][key] == len(edit[key]) and edit['omitted'][key] == 0
    targets = {(t['check'], t['target']): t for t in edit['targets']}
    assert len(targets) == len(edit['targets'])
    assert targets['source', 'index']['outside_region'] is True
    assert targets['source', 'index']['region_key'] == 'main'
    assert targets['source', 'part:header']['region_key'] is None
    assert all(t['opaque'] and t['region_key'] is None for t in edit['targets'] if t['kind'] == 'html')
    blocks = {(b['check'], b['target'], b['path']): b for b in edit['blocks']}
    assert blocks['source', 'index', 'blocks[0]']['named']
    assert any(not b['named'] for b in edit['blocks'])
    for (check, target, _), block in blocks.items():
        assert (check, target) in targets
        assert set(block) == {'check', 'target', 'path', 'block_type', 'named', 'opaque',
                              'local_policy', 'inherited_policy', 'effective_policy', 'protected_descendant'}
    for ref in edit['references']:
        assert set(ref) == {'check', 'target', 'path', 'block_path', 'kind'}
        assert (ref['check'], ref['target'], ref['block_path']) in blocks
    entry = db.execute("SELECT id FROM content_entries WHERE slug='showcase'").fetchone()[0]
    assert blocks['documents', f'entry:{entry}', 'blocks[0]']['named']
    assert [r['path'] for r in edit['references'] if r['target'] == f'entry:{entry}' and r['kind'] == 'entry'] == [
        f'blocks[0].props.include_ids[{i}]' for i in range(2)]
    legacy = {k: v for k, v in clean.items() if k != 'editability'}
    assert legacy['schema_version'] == 1 and legacy['status'] == 'pass' and legacy.get('editability') is None
    revision = clean['theme']['revision_id']
    assert audit(revision_id=revision) == clean
    assert ctx.request.post(endpoint, headers=auth, data={'revision_id': 'not-owned'}).status == 404
    bad = blueprint(entries=[post('invalid-audit', builder_blocks=[dict(
        block_id='core/list', id='broken', props=dict(query_mode='manual', include_ids=['$entry:page:absent']))])])
    broken = audit(blueprint=bad)
    assert broken['status'] == 'fail' and broken['diagnostics'][0]['path'].endswith('include_ids[0]'), broken
    assert broken == json.loads(mcp('theme_audit', {'slug': 'portability', 'blueprint': bad}))
    source = root / 'broken.json'
    source.write_text(json.dumps(bad))
    assert broken == cli('theme', 'audit', 'portability', '--blueprint', source, '--json', code=1)
    assert snapshot() == before
    print('PASS CLI, REST, HTTP and stdio MCP audit parity and unchanged content', flush=True)

    row = db.execute('SELECT entry_id,document_json FROM entry_builder_documents LIMIT 1').fetchone()
    modified = json.loads(row[1])
    # Exercise nested fields and locks in a retained document containing missing media.
    cards = [dict(photo='f'*64), dict(photo='f'*64)]
    widget = dict(id='nested', block_id='portability/showcase', props=dict(gallery=dict(cards=cards)))
    locked = dict(id='locked', block_id='core/section', meta=dict(edit_policy='locked'), children=[widget])
    modified['blocks'] = [dict(id='broken-image', block_id='core/image', props={'image': 'f'*64}),
                          dict(id='parent', block_id='core/section', children=[locked])]
    try:
        db.execute('UPDATE entry_builder_documents SET document_json=? WHERE entry_id=?', (json.dumps(modified), row[0]))
        db.commit()
        finding = audit()
        assert any(d['code'] == 'builder.invalid_media' for d in finding['diagnostics']), finding
        check_channels(finding, cli, mcp)
        inventory = finding['editability']
        target = f'entry:{row[0]}'
        nodes = [b for b in inventory['blocks'] if b['target'] == target]
        assert nodes[1]['protected_descendant'] and nodes[1]['effective_policy'] == 'none'
        assert nodes[3]['inherited_policy'] == nodes[3]['effective_policy'] == 'locked'
        assert nodes[3]['block_type'] == 'portability/showcase'
        assert [r['path'] for r in inventory['references'] if r['target'] == target] == [
            'blocks[0].props.image', *[f'blocks[1].children[0].children[0].props.gallery.cards[{i}].photo'
                                       for i in range(2)]]
        assert 'f'*64 not in json.dumps(inventory)
    finally:
        db.execute('UPDATE entry_builder_documents SET document_json=? WHERE entry_id=?', (row[1], row[0]))
        db.commit()
    assert snapshot() == before
    # Simulate the startup cleanup of a non-pattern Blueprint row. Builder now
    # reads the comment markers in values_json.body, even on the same revision.
    stored = db.execute('SELECT entry_id,document_json,updated_at FROM entry_builder_documents WHERE entry_id=?',
                        (entry,)).fetchone()
    try:
        db.execute('DELETE FROM entry_builder_documents WHERE entry_id=?', (entry,))
        db.commit()
        unified = audit()
        assert unified == clean
        check_channels(unified, cli, mcp)
        assert db.execute('SELECT 1 FROM entry_builder_documents WHERE entry_id=?', (entry,)).fetchone() is None
    finally:
        db.execute('INSERT OR REPLACE INTO entry_builder_documents(entry_id,document_json,updated_at) VALUES(?,?,?)',
                   stored)
        db.commit()
    assert snapshot() == before
    print('PASS nested fields, inherited policy, unified body and stored AST parity', flush=True)
    print('PASS missing media diagnostic in stored document', flush=True)


def check_override(ctx, base, csrf, auth, db, cli, mcp):
    source = document(ctx, base, 'part:header')
    ast = change(source['document'], 'Header override')
    ast['blocks'][0]['meta']['name'] = private_name('override')
    save(ctx, base, csrf, source, ast)
    endpoint = base + '/api/v1/themes/portability/audit'
    good = ctx.request.post(endpoint, headers=auth, data={}).json()
    assert good['checks']['overrides']['checked'] == 1 and good['status'] == 'pass', good
    row = db.execute("SELECT id,ast_json FROM template_overrides WHERE base_theme_scope='portability'").fetchone()
    check_channels(good, cli, mcp)
    edit = good['editability']
    pair = [t for t in edit['targets'] if t['canonical_target_key'] == 'part:header']
    assert [(t['check'], t['target']) for t in pair] == [('source', 'part:header'), ('overrides', f'override:{row[0]}')]
    assert next(b for b in edit['blocks'] if b['check'] == 'overrides')['named']
    try:
        db.execute("UPDATE template_overrides SET canonical_target_key='part:/private/key' WHERE id=?", (row[0],))
        db.commit()
        malformed = ctx.request.post(endpoint, headers=auth, data={}).json()
        assert '/private/key' not in json.dumps(malformed)
        assert any(d['code'] == 'override.invalid_target' for d in malformed['diagnostics'])
        db.execute("UPDATE template_overrides SET canonical_target_key='part:header',ast_json='[]' WHERE id=?", (row[0],))
        db.commit()
        bad = ctx.request.post(endpoint, headers=auth, data={}).json()
        check_channels(bad, cli, mcp)
        invalid = next(t for t in bad['editability']['targets'] if t['check'] == 'overrides')
        assert invalid['kind'] == 'invalid' and invalid['opaque'] and invalid['block_count'] == 0
        assert bad['checks']['source']['status'] == 'pass'
        assert bad['checks']['overrides']['status'] == 'fail' and bad['status'] == 'fail'
        assert db.execute('SELECT ast_json FROM template_overrides WHERE id=?', (row[0],)).fetchone() == ('[]',)
    finally:
        db.execute("UPDATE template_overrides SET canonical_target_key='part:header',ast_json=? WHERE id=?", (row[1], row[0]))
        db.commit()
    reset(ctx, base, csrf, document(ctx, base, 'part:header'))
    print('PASS corrupt override reported separately from the source without repair', flush=True)


def check_ambiguous_revision(ctx, base, auth, db):
    # The legacy layout, unlike direct packages, can retain several revisions.
    endpoint = base + '/api/v1/themes/inactive-sample/audit'
    previous = db.execute("SELECT format FROM site_storage_layout WHERE id=1").fetchone()[0]
    try:
        for i in (1, 2):
            db.execute("""INSERT INTO theme_revisions(revision_id,theme_id,version,revision_digest,
                       manifest_json,file_digests_json,provenance_json)
                       SELECT ?,theme_id,?,?,manifest_json,file_digests_json,provenance_json
                       FROM runtime_theme_revisions WHERE theme_id='inactive-sample' LIMIT 1""",
                       (f'fixture-{i}', f'1.0.{i}', str(i)*64))
        db.execute('UPDATE site_storage_layout SET format=1 WHERE id=1')
        db.commit()
        assert ctx.request.post(endpoint, headers=auth, data={}).status == 409
        assert ctx.request.post(endpoint, headers=auth, data={'revision_id': 'foreign'}).status == 404
    finally:
        db.execute('UPDATE site_storage_layout SET format=? WHERE id=1', (previous,))
        db.execute("DELETE FROM theme_revisions WHERE revision_id IN ('fixture-1','fixture-2')")
        db.commit()
    print('PASS explicit revision required for ambiguous inactive selection', flush=True)


def exercise(ctx, base, root, binary, offset):
    password = 'Synthetic-Portable-123!'
    api_json(ctx, 'POST', base, '/auth/setup', {'username': 'admin', 'password': password}, expected=201)
    csrf = admin_login(ctx, base, 'admin', password, cms_locale='en')
    headers = {'Origin': base, 'X-CSRF-Token': csrf}

    def apply(bp, dry=False, status=200):
        response = ctx.request.post(base + '/api/admin/blueprint/apply?dry_run=' + str(dry).lower(),
                                    headers=headers, data=bp, timeout=90000)
        assert response.status == status, (response.status, response.text()[:500])
        return response.json()

    with closing(sqlite3.connect(str(root / 'database/opendash.sqlite'))) as db:
        if offset:
            apply(blueprint(entries=[post('prior-' + str(i)) for i in range(offset)]))
        before = db.execute('SELECT COUNT(*) FROM content_entries').fetchone()
        activate(ctx, base, csrf, install_with_options(ctx, base, csrf))
        assert db.execute('SELECT COUNT(*) FROM content_entries').fetchone() == before
        ids = check_refs(apply, db)
        if not offset:
            auth, mcp, cli = check_starter(ctx, base, headers, root, binary, db, apply)
            check_audit(ctx, base, auth, mcp, cli, db, root)
            check_override(ctx, base, csrf, auth, db, cli, mcp)
            install(ctx, base, csrf, 'inactive-sample')
            inactive = ctx.request.post(base + '/api/v1/themes/inactive-sample/audit', headers=auth, data={})
            assert inactive.ok, inactive.text()[:250]
            report = inactive.json()
            assert not report['theme']['active'] and report['checks']['documents']['status'] == 'not_run'
            assert all(t['check'] == 'source' for t in report['editability']['targets'])
            assert report['checks']['source']['checked'] > 0
            print('PASS inactive theme source audit skips active site documents', flush=True)
            check_ambiguous_revision(ctx, base, auth, db)
        return ids


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--artifacts', type=Path, required=True)
    args = parser.parse_args()
    binary = args.binary.resolve()
    args.artifacts.mkdir(parents=True, exist_ok=True)
    results = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel='chrome', headless=True)
        for offset in (0, 4):
            with tempfile.TemporaryDirectory(prefix='od-portable-') as tmp:
                root = Path(tmp).resolve()
                proc, base = launch_studio_server(binary, root, args.artifacts / f'site-{offset}.log')
                try:
                    ctx = browser.new_context()
                    results.append(exercise(ctx, base, root, binary, offset))
                    ctx.close()
                finally:
                    stop_server(proc)
        browser.close()
    assert results[0] != results[1]
    print('PASS both sites use their own IDs', flush=True)


if __name__ == '__main__':
    main()
