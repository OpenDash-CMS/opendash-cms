"""Exercise portability against two independent databases. All site roots are disposable."""
import argparse
import base64
from contextlib import closing
import copy
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile

from playwright.sync_api import sync_playwright
from e2e_helpers import admin_login, api_json, make_png, stop_server
from studio_template_regions_e2e import activate, install, launch_studio_server


def post(slug, **extra):
    return dict(content_type='page', slug=slug, title=slug.title(), **extra)


def product(slug):
    variant = dict(sku='DEMO-' + slug, title='Default', price_minor=12500,
                   track_inventory=False, stock_qty=0, is_default=True)
    return dict(slug=slug, title=slug.title(), categories=['ceramics'], tags=['new'],
                commerce=dict(product_kind='simple', variants=[variant]))


def blueprint(**data):
    return dict(blueprint_version=1, **data)


def check_refs(apply, db, offset):
    if offset:
        apply(blueprint(entries=[post('prior-' + str(i)) for i in range(offset)]))
    shared = [product('bowl'), product('vase')]
    bp = blueprint(commerce=dict(enabled=True, products=shared),
                   terms=[dict(taxonomy='product_cat', slug='ceramics', name='Handmade')],
                   entries=[post('showcase', builder_blocks=[dict(
                       block_id='core/list', id='products', props=dict(
                           query_mode='manual', include_ids=['$product:vase', '$product:bowl']))])],
                   menus=[dict(key='showcase', title='Showcase', items=[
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
    print('PASS existing image, duplicate image, rollback and cleanup of new uploads', flush=True)
    return auth, mcp, cli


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
        before = db.execute('SELECT COUNT(*) FROM content_entries').fetchone()
        activate(ctx, base, csrf, install(ctx, base, csrf, 'portability'))
        assert db.execute('SELECT COUNT(*) FROM content_entries').fetchone() == before
        ids = check_refs(apply, db, offset)
        if not offset:
            auth, mcp, cli = check_starter(ctx, base, headers, root, binary, db, apply)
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
