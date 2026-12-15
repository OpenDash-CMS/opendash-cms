"""Compare structured validation diagnostics across the real authoring transports."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
from contextlib import closing
import sqlite3
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile
from playwright.sync_api import sync_playwright
from e2e_helpers import admin_login, api_json, make_png, stop_server
from studio_template_regions_e2e import activate, install, launch_studio_server


def verify_recovery(ctx, base, csrf, root, guest):
    headers = {'Origin': base, 'X-CSRF-Token': csrf}
    asset = ctx.request.post(base + '/api/admin/media', data=make_png(seed=224),
                             headers={**headers, 'Content-Type': 'image/png', 'X-File-Name': 'isolation.png'})
    media = asset.json()['id']
    activate(ctx, base, csrf, install(ctx, base, csrf, 'recover-first', media))
    assert guest.get(f'{base}/media/{media}/file').status == 200
    install(ctx, base, csrf, 'recover-other')
    block = {'block_id': 'core/text', 'id': 'unit-text', 'props': {'content': '<p>Body</p>'}}
    entry = {'slug': 'check-recovery', 'title': 'Recovery', 'status': 'published',
             'content_type': 'page', 'builder_blocks': [block]}
    bp = {'blueprint_version': 1, 'theme': {'activate': 'folder:recover-other'}, 'entries': [entry]}

    def apply(dry=False):
        return ctx.request.post(base + '/api/admin/blueprint/apply?mode=upsert&dry_run=' + str(dry).lower(),
                                headers=headers, data=bp, timeout=90000)

    # Inject a late write failure on the disposable site only. Two version increments
    # distinguish a compensated activation from a request rejected before activation.
    with closing(sqlite3.connect(str(root / 'database/opendash.sqlite'), timeout=15)) as db:
        def snapshot():
            return db.execute("""SELECT r.theme_id, r.revision_digest, a.version,
                (SELECT count(*) FROM media_assets WHERE lifecycle_state='active'),
                (SELECT count(*) FROM content_entries WHERE slug='check-recovery')
                FROM runtime_theme_selection a JOIN runtime_theme_revisions r
                ON r.revision_id=a.revision_id""").fetchone()

        start = snapshot()
        assert start[0] == 'recover-first' and start[4] == 0
        assert apply(dry=True).ok and snapshot() == start
        db.execute("""CREATE TRIGGER integration_failure BEFORE INSERT ON content_entries
            WHEN NEW.slug='check-recovery' BEGIN SELECT RAISE(ABORT,'Synthetic rollback'); END""")
        db.commit()
        try:
            failed = apply()
        finally:
            db.execute('DROP TRIGGER integration_failure')
            db.commit()
        assert not failed.ok and snapshot() == (*start[:2], start[2] + 2, *start[3:])
        assert guest.get(f'{base}/media/{media}/file').status == 200
        print('PASS dry run and compensation of theme and public media policy', flush=True)
        bp['theme']['activate'] = 'folder:recover-first'
        assert apply().ok and snapshot()[4] == 1
        row = db.execute("SELECT id FROM content_entries WHERE slug='check-recovery'").fetchone()

    route = f'/api/admin/entries/page/{row[0]}/builder'
    opened = api_json(ctx, 'GET', base, route)
    assert opened['public_url'] == '/check-recovery'
    doc = opened['document']
    doc['blocks'][0]['props']['content'] = '<p>Edited body</p>'
    saved = api_json(ctx, 'PUT', base, route, doc, csrf, {'If-Match': f'"v{opened["version"]}"'})
    assert saved['public_url'] == '/check-recovery'
    assert 'Edited body' in guest.get(base + saved['public_url']).text()
    print('PASS reapply selected folder, open and save Builder, read public page', flush=True)


def exercise(binary, root, ctx, base, guest):
    password = 'Synthetic-Contract-123!'
    api_json(ctx, 'POST', base, '/auth/setup', {'username': 'admin', 'password': password}, expected=201)
    csrf = admin_login(ctx, base, 'admin', password, cms_locale='en')
    activate(ctx, base, csrf, install(ctx, base, csrf, 'contract-theme'))
    headers = {'Origin': base, 'X-CSRF-Token': csrf}
    token = ctx.request.post(base + '/api/admin/tokens', headers=headers, data={
        'name': 'contract-test', 'preset': 'full_stack_developer'}).json()['token']
    auth = {'Authorization': 'Bearer ' + token}
    env = dict(os.environ, OPENDASH_SITE_ROOT=str(root), OPENDASH_URL=base, OPENDASH_TOKEN=token)
    env.pop('OPENDASH_DB_PATH', None)

    def mcp(name, arguments, fail=False):
        body = {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': name, 'arguments': arguments}}
        response = ctx.request.post(base + '/mcp', headers=auth, data=body)
        assert response.status == 200, (name, response.status)
        result = response.json()['result']
        assert result['isError'] == fail, (name, result['content'][0]['text'][:120])
        return result['content'][0]['text']

    for target in [{'kind': 'index'}, {'kind': 'part', 'part_key': 'header'}]:
        source = json.loads(mcp('get_template_document', {'target': target}))
        args = {key: source[key] for key in ['target', 'document', 'source_token']}
        mcp('update_template_override', dict(args, region_key='foreign'), fail=True)
        if source.get('region_key'):
            mcp('update_template_override', args, fail=True)
            args['region_key'] = source['region_key']
        args['document']['blocks'][0].setdefault('meta', {})['name'] = 'Updated from MCP'
        mcp('update_template_override', args)
        mcp('update_template_override', args, fail=True)
    print('PASS scoped and unscoped MCP override tokens', flush=True)

    entry = {'content_type': 'page', 'slug': 'contract-page', 'title': 'Contract', 'status': 'published'}
    bp = {'blueprint_version': 1, 'entries': [entry]}
    for nodes, code in [
        ([{'id': 'hero', 'block_id': 'core/stack', 'children': [{'id': 'hero', 'block_id': 'core/heading'}]}], 'builder.duplicate_node_id'),
        ([{'id': 'hero', 'block_id': 'core/heading', 'props': {'text': 'a\nb'}}], 'builder.invalid_field'),
        ([{'id': 'hero', 'block_id': 'core/text', 'props': {'content': '<p onclick="ignore()">Invalid</p>'}}], 'builder.invalid_field'),
    ]:
        entry['builder_blocks'] = nodes
        request = {'blueprint': bp, 'dry_run': True}
        path = '/blueprint/apply?dry_run=true'
        resp = ctx.request.post(base + '/api/v1' + path, headers=auth, data=bp)
        assert resp.status == 422, resp.status
        expected = resp.json()['error']['details']
        assert expected['field_errors'][0]['code'] == code, expected
        if nodes[0]['block_id'] == 'core/text':
            assert expected['field_errors'][0]['path'].endswith('.props.content')
        assert json.loads(mcp('blueprint_apply', request, True)) == expected
        assert json.loads(mcp('blueprint_apply', dict(request, dry_run=False), True)) == expected
        applied = ctx.request.post(base + '/api/v1/blueprint/apply?dry_run=false', headers=auth, data=bp)
        assert applied.status == 422 and applied.json()['error']['details'] == expected
        archive = io.BytesIO()
        with zipfile.ZipFile(archive, 'w') as out:
            out.writestr('blueprint.json', json.dumps(bp))
        for suffix, data, mime in [('', bp, 'application/json'), ('-zip', archive.getvalue(), 'application/zip')]:
            res = ctx.request.post(base + '/api/admin/blueprint/apply' + suffix + '?dry_run=true',
                                   headers={**headers, 'Content-Type': mime}, data=data)
            assert res.status == 422 and res.json()['field_errors'] == expected['field_errors'], res.text()[:300]
        src = root / 'invalid.json'
        src.write_text(json.dumps(bp))
        cli = subprocess.run([binary, 'blueprint', 'apply', src, '--dry-run', '--json'], env=env,
                             capture_output=True, text=True, timeout=60)
        assert cli.returncode != 0 and json.loads(cli.stdout)['error']['details'] == expected
        rpc = {'jsonrpc': '2.0', 'id': 5, 'method': 'tools/call', 'params': {'name': 'blueprint_apply', 'arguments': request}}
        bridge = subprocess.run([binary, 'mcp'], input=json.dumps(rpc) + '\n', env=env,
                                capture_output=True, text=True, timeout=60, check=True)
        result = json.loads(bridge.stdout)['result']
        assert result['isError'] and json.loads(result['content'][0]['text']) == expected
        print('PASS', code, 'REST, Admin, ZIP, CLI, HTTP MCP, stdio', flush=True)

    entry['builder_blocks'] = [{'id': 'hero', 'block_id': 'core/heading', 'props': {'text': 'Safe contract heading'}}]
    mcp('blueprint_apply', {'blueprint': bp, 'dry_run': False})
    assert 'Safe contract heading' in ctx.request.get(base + '/contract-page').text()
    print('PASS imported public heading', flush=True)
    verify_recovery(ctx, base, csrf, root, guest)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', required=True, type=Path)
    parser.add_argument('--artifacts', required=True, type=Path)
    args = parser.parse_args()
    args.artifacts.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='opendash-contract-') as directory:
        binary = args.binary.resolve()
        root = Path(directory).resolve()
        proc, base = launch_studio_server(binary, root, args.artifacts / 'contract-server.log')
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='chrome', headless=True)
                exercise(binary, root, browser.new_context(), base, pw.request.new_context())
                browser.close()
        finally:
            stop_server(proc)

        # Run offline seed after releasing the server's exclusive site lock.
        env = dict(os.environ, OPENDASH_SITE_ROOT=str(root), OPENDASH_DB_PATH=str(root / 'database/opendash.sqlite'))
        for key in ('OPENDASH_URL', 'OPENDASH_TOKEN'):
            env.pop(key, None)
        seed = subprocess.run([binary, 'seed', root / 'invalid.json', '--dry-run', '--json'],
                              env=env, text=True, capture_output=True, timeout=90)
        assert seed.returncode and 'field_errors' in seed.stderr, seed.stderr[:200]
        print('PASS offline seed validation', flush=True)
