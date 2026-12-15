#!/usr/bin/env python3
"""Studio component acceptance on an isolated site; --serve keeps it available for native-browser checks."""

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
from pathlib import Path
import tempfile
import time
from urllib.parse import quote
import zipfile
from e2e_helpers import create_entry, make_png, published, running_server

ROOT = Path(__file__).resolve().parents[4]
THEME_A = 'studio-fixture-a'
THEME_B = 'opendash-starter'
STARTER_SRC = ROOT / 'cms/crates/opendash-server/src/builtin_themes/opendash-starter'
USER = 'studio_fixture'
PASSWORD = 'Disposable-Studio-Fixture-123!'


def package(root):
    output = io.BytesIO()
    with zipfile.ZipFile(output, 'w', zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(root.rglob('*')):
            if path.is_file() and path.name != 'README.md' and path.suffix != '.mo' and '.DS_Store' not in path.parts:
                if path.name == 'theme.json':
                    manifest = json.loads(path.read_text())
                    manifest['theme_id'] = THEME_A
                    manifest['name'] = 'Studio Fixture A'
                    # Fixture specialization proves generic editor disclosure follows the real route.
                    manifest['templates'].append({'kind': 'taxonomy', 'taxonomy': 'category', 'file': 'taxonomy.html'})
                    archive.writestr('theme.json', json.dumps(manifest))
                else:
                    archive.write(path, path.relative_to(root).as_posix())
    return output.getvalue()


def activate(api, theme):
    current = api.json('GET', '/api/admin/themes')['active']['selection_version']
    api.json('PUT', '/api/admin/themes/active', {'theme_id': theme},
             headers={'If-Match': f'"theme-selection-{current}"'})


def read(api, key):
    return api.json('GET', '/api/admin/studio/template-document?target=' + quote(key) + '&preview_locale=vi')


def nodes(document):
    def walk(children):
        for node in children:
            yield node
            yield from walk(node.get('children', []))
    return walk(document['blocks'])


def preview(api, snapshot, document=None, **extra):
    result = api.json('POST', '/api/admin/studio/preview', {
        'target': snapshot['target'], 'document': document or snapshot['document'],
        'preview_locale': 'vi', 'preview_annotations': True, 'validation_generation': 7, **extra,
    })
    assert result.get('valid'), (snapshot['canonical_target_key'], result.get('validation_issues'))
    assert not result['diagnostics'], (snapshot['canonical_target_key'], result['diagnostics'])
    assert result['html'].lower().count('<!doctype html>') == 1
    return result


def save(api, snapshot, document):
    prepared = preview(api, snapshot, document)
    return api.json('PUT', '/api/admin/template-overrides', {
        'target': snapshot['target'], 'document': document, 'source_token': snapshot['source_token'],
        'region_key': snapshot['region_key'], **({'candidate_token': prepared['candidate_token']} if prepared.get('candidate_token') else {}),
    }, headers={'If-Match': f'"v{snapshot["version"]}"'} if snapshot['version'] else {})


def seed(api):
    api.json('POST', '/auth/setup', {'username': USER, 'password': PASSWORD})
    api.login(USER, PASSWORD)
    api.json('POST', '/api/admin/themes', package(STARTER_SRC), content_type='application/zip')
    activate(api, THEME_A)
    descriptor = next(item for item in api.json('GET', '/api/admin/content-types') if item['descriptor']['key'] == 'post')
    supports = descriptor['descriptor']['settings']['supports']
    for support in ['featured_image', 'builder', 'excerpt']:
        if support not in supports:
            supports.append(support)
    api.json('PUT', '/api/admin/content-types/post', descriptor['descriptor'], headers={'If-Match': f'"v{descriptor["version"]}"'})
    media = api.json('POST', '/api/admin/media', make_png(71, 1200, 800), content_type='image/png', headers={'X-File-Name': 'studio-cover.png'})
    category = api.json('POST', '/api/admin/taxonomy/terms', {'kind': 'category', 'name': 'Studio collection', 'slug': 'studio-collection', 'locale': 'vi'})
    records = []
    for index in range(3):
        entry = create_entry(api, 'post', {'title': f'Studio story {index + 1}', 'slug': f'studio-story-{index + 1}'},
                             {'body': '<h2>First section</h2><p>Published fixture body.</p><h2>Second section</h2><p>Further details.</p>', 'featured_image': media['id']}, term_ids=[category['id']])
        records.append(published(api, 'post', entry))
    schema = api.json('GET', '/api/admin/content-types/page/entry-table')['schema_token']
    page = api.json('POST', '/api/admin/content-types/page/entries/composite', {
        'expected_schema_token': schema, 'locale': 'vi', 'title': 'Studio information', 'slug': 'studio-information',
        'publication_status': 'draft', 'page_layout_key': 'full_width', 'values': {'body': '<p>Information page body.</p>'}})['entry']
    published(api, 'page', page)
    api.update('/api/themes/' + THEME_A + '/options', {'values': {'featured_post': records[0]['id'], 'contact_cta': {'url': '/studio-information', 'label': 'Contact fixture'}}})
    rows = api.json('GET', '/api/admin/content-types/post/entry-table?limit=100')['items']
    return {'post_url': next(row['public_url'] for row in rows if row['id'] == records[0]['id']), 'entry_id': records[0]['id']}


def check(api):
    report = {}
    marker = lambda name: f"Tag [{'ext' if name == THEME_A else 'core'}]"
    for theme in [THEME_A, THEME_B]:
        activate(api, theme)
        targets = api.json('GET', '/api/admin/studio/targets')['items']
        selected = [item for item in targets if item['has_theme_source']]
        report[theme] = {}
        for target in selected:
            key = target['canonical_target_key']
            print('Checking ' + theme + ' / ' + key, flush=True)
            snapshot = read(api, key)
            assert snapshot['editable'], (theme, key, snapshot['diagnostics'])
            result = preview(api, snapshot)
            report[theme][key] = {'editable': True, 'valid': True, 'sample': result['resolved_sample']['mode']}
        header = read(api, 'part:header')
        changed = copy.deepcopy(header['document'])
        brand = next(
            node
            for node in nodes(changed)
            if node['block_id'].endswith('/header-brand') or node['block_id'] == 'core/site-brand'
        )
        if brand['block_id'] == 'core/site-brand':
            brand.setdefault('props', {}).update(badge_text=marker(theme))
        else:
            brand.setdefault('props', {}).update(title_source='custom', title=marker(theme))
        saved = save(api, header, changed)
        assert marker(theme) in api.json('GET', '/').decode()
        report[theme]['saved_header'] = {'id': saved['id'], 'version': saved['version']}
    activate(api, THEME_A)
    header = read(api, 'part:header')
    assert any(
        marker(THEME_A) in (
            node.get('props', {}).get('title', ''),
            node.get('props', {}).get('badge_text', ''),
        )
        for node in nodes(header['document'])
    )
    assert marker(THEME_B) not in api.json('GET', '/').decode()
    report['theme_A_B_A'] = 'PASS'
    # An invalid raw PUT must never create a record and must return node-addressable issues.
    snapshot = read(api, 'single')
    invalid = copy.deepcopy(snapshot['document'])
    def strip(children):
        return [dict(node, children=strip(node.get('children', []))) for node in children if node['block_id'] != 'core/entry-content']
    invalid['blocks'] = strip(invalid['blocks'])
    response = api.json('PUT', '/api/admin/template-overrides', {'target': snapshot['target'], 'document': invalid,
        'source_token': snapshot['source_token'], 'region_key': 'main'}, expected=(400,))
    assert response['code'] == 'template_layout_invalid' and response['validation_issues']
    assert read(api, 'single')['override_id'] == snapshot['override_id']
    report['invalid_put_no_write'] = 'PASS'
    page_result = preview(api, read(api, 'page'))
    assert page_result['resolution_details']['public_sample_source']['target_key'] == 'page_layout:full_width', page_result['resolution_details']
    assert page_result['resolution_details']['public_sample_url'].endswith('/studio-information')
    taxonomy_result = preview(api, read(api, 'taxonomy'), preview_term={'taxonomy_key': 'category', 'term_id': 1})
    assert taxonomy_result['resolution_details']['public_sample_source']['target_key'] == 'taxonomy:key:category', taxonomy_result['resolution_details']
    report['public_page_and_taxonomy_resolution'] = 'PASS'
    parent = read(api, 'index')
    ref = next(ref for ref in parent['references'] if ref['target_key'] == 'part:home-hero')
    hero_result = preview(api, read(api, 'part:home-hero'), preview_context={
        'parent_target_key': 'index', 'part_path': [{'kind': ref['kind'], 'reference_id': ref['reference_id']}]})
    assert 'Featured Image' not in hero_result['html'], 'Contextual parent lost Card image projection'
    assert 'Studio collection' in hero_result['html'], 'Contextual parent lost Card terms projection'
    report['contextual_parent_projection'] = 'PASS'
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', required=True, type=Path)
    parser.add_argument('--artifacts', required=True, type=Path)
    parser.add_argument('--serve', action='store_true')
    args = parser.parse_args()
    args.artifacts.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='opendash-studio-components-') as directory:
        site = Path(directory)
        with running_server(args.binary, site) as api:
            fixture = seed(api)
            ready = {'base': api.base, 'site': str(site), **fixture}
            (args.artifacts/'ready.json').write_text(json.dumps(ready, indent=2))
            print('READY ' + api.base, flush=True)
            try:
                report = check(api)
                report.update(check_candidate_dependency_fence(api))
                report.update(check_missing_root_family(api))
                (args.artifacts/'api-results.json').write_text(json.dumps(report, indent=2))
                print('PASS API component matrix and theme A/B/A', flush=True)
            except Exception:
                import traceback
                traceback.print_exc()
                if not args.serve:
                    raise
            finally:
                if args.serve:
                    print('Serving isolated fixture for native-browser acceptance.', flush=True)
                    while True:
                        time.sleep(1)



def check_candidate_dependency_fence(api):
    """A newly referenced component changing after preview must fence the parent write."""
    activate(api, THEME_A)
    parent = read(api, 'index')
    child = read(api, 'part:editorial-profile')
    candidate = copy.deepcopy(parent['document'])
    candidate['blocks'].append({'id': 'fence-section', 'block_id': 'core/section', 'children': [
        {'id': 'fence-row', 'block_id': 'core/row', 'props': {'columns': 1}, 'children': [
            {'id': 'fence-column', 'block_id': 'core/column', 'children': [
                {'id': 'fence-reference', 'block_id': 'core/template-part', 'props': {'part_key': 'editorial-profile'}}]}]}]})
    prepared = preview(api, parent, candidate)
    changed = copy.deepcopy(child['document'])
    changed['blocks'][0].setdefault('props', {})['padding'] = {'top': 3, 'right': 0, 'bottom': 0, 'left': 0}
    saved_child = save(api, child, changed)
    payload = {'target': parent['target'], 'document': candidate, 'source_token': parent['source_token'], 'region_key': parent['region_key']}
    if prepared.get('candidate_token'):
        payload['candidate_token'] = prepared['candidate_token']
    result, headers = api.request('PUT', '/api/admin/template-overrides', payload,
        headers={'If-Match': f'"v{parent["version"]}"'} if parent['version'] else {}, expected=(200, 201, 412))
    current = read(api, 'index')
    accepted = current['version'] != parent['version']
    # Restore only records written by this disposable regression.
    if accepted:
        if parent['override_id'] is None:
            api.json('POST', f'/api/admin/template-overrides/{current["override_id"]}/reset', {'source_token': current['source_token']}, headers={'If-Match': f'"v{current["version"]}"'})
        else:
            save(api, current, parent['document'])
    current_child = read(api, 'part:editorial-profile')
    if child['override_id'] is None:
        api.json('POST', f'/api/admin/template-overrides/{saved_child["id"]}/reset', {'source_token': current_child['source_token']}, headers={'If-Match': f'"v{current_child["version"]}"'})
    else:
        save(api, current_child, child['document'])
    assert not accepted, 'Parent accepted a changed newly referenced component after preview; expected 412'
    return {'candidate_dependency_fence': 'PASS'}



def check_missing_root_family(api):
    """Studio must not disclose an Index inheritance for entry-only families."""
    theme = 'studio-fallback-proof'
    output = io.BytesIO()
    doc = '<!-- od:core/section {"id":"section-root"} --><!-- od:core/row {"id":"row-root","props":{"columns":1}} --><!-- od:core/column {"id":"column-root"} --><!-- od:core/heading {"id":"heading-root","props":{"text":"Listing only"}} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    with zipfile.ZipFile(output, 'w') as archive:
        archive.writestr('theme.json', json.dumps({'manifest_version': 1, 'theme_id': theme, 'name': 'Fallback fixture', 'version': '1.0.0', 'templates': [{'kind': 'index', 'file': 'index.html'}]}))
        archive.writestr('index.html', '<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">{{ od_head() }}</head><body><main><!-- od:layout {"key":"main"} -->'+doc+'<!-- /od:layout --></main>{{ od_footer() }}</body></html>')
    api.json('POST', '/api/admin/themes', output.getvalue(), content_type='application/zip')
    try:
        activate(api, theme)
        for key in ['single', 'page']:
            snapshot = read(api, key)
            assert not snapshot['editable'] and snapshot['effective_source']['kind'] == 'core_fallback', (key, snapshot['effective_source'])
    finally:
        activate(api, THEME_A)
        summary = api.json('GET', '/api/admin/themes')
        current = next(item for item in summary['items'] if item['package_id'] == theme)
        api.json('DELETE', '/api/admin/themes/package/'+theme.encode().hex()+'?selection_version='+str(summary['active']['selection_version']), headers={'If-Match': f'"pkg-{current["install_generation"]}"'})
    return {'missing_root_family': 'PASS'}


if __name__ == '__main__':
    main()
