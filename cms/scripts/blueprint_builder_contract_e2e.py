"""Compare structured validation diagnostics across the real authoring transports."""
import argparse
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile
from playwright.sync_api import sync_playwright
from e2e_helpers import admin_login, api_json, stop_server
from studio_template_regions_e2e import activate, install, launch_studio_server


def exercise(binary, root, ctx, base):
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
    ]:
        entry['builder_blocks'] = nodes
        request = {'blueprint': bp, 'dry_run': True}
        path = '/blueprint/apply?dry_run=true'
        resp = ctx.request.post(base + '/api/v1' + path, headers=auth, data=bp)
        assert resp.status == 422, resp.status
        expected = resp.json()['error']['details']
        assert expected['field_errors'][0]['code'] == code, expected
        assert json.loads(mcp('blueprint_apply', request, True)) == expected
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


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', required=True, type=Path)
    parser.add_argument('--artifacts', required=True, type=Path)
    args = parser.parse_args()
    args.artifacts.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='opendash-contract-') as directory:
        binary = args.binary.resolve()
        proc, base = launch_studio_server(binary, Path(directory), args.artifacts / 'contract-server.log')
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='chrome', headless=True)
                exercise(binary, Path(directory), browser.new_context(), base)
                browser.close()
        finally:
            stop_server(proc)
