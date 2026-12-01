#!/usr/bin/env python3
"""Studio component acceptance on an isolated site; --serve keeps it available for native-browser checks."""
import argparse
import copy
import io
import json
from pathlib import Path
import tempfile
import time
from urllib.parse import quote
import zipfile
from starter_blog.api import running_server
from starter_blog.seed import create_entry, published
from e2e_helpers import make_png

ROOT = Path(__file__).resolve().parents[2]
THEME_A = 'opendash-starter-theme'
THEME_B = 'opendash-starter'
USER = 'studio_fixture'
PASSWORD = 'Disposable-Studio-Fixture-123!'


def package(root):
    output = io.BytesIO()
    with zipfile.ZipFile(output, 'w', zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(root.rglob('*')):
            if path.is_file() and path.name != 'README.md':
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
    return api.json('PUT', '/api/admin/template-overrides', {
        'target': snapshot['target'], 'document': document, 'source_token': snapshot['source_token'],
        'region_key': snapshot['region_key'],
    }, headers={'If-Match': f'"v{snapshot["version"]}"'} if snapshot['version'] else {})


def seed(api):
    api.json('POST', '/auth/setup', {'username': USER, 'password': PASSWORD})
    api.login(USER, PASSWORD)
    api.json('POST', '/api/admin/themes', package(ROOT/'cms/examples/themes'/THEME_A), content_type='application/zip')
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
    page = create_entry(api, 'page', {'title': 'Studio information', 'slug': 'studio-information'}, {'body': '<p>Information page body.</p>'})
    published(api, 'page', page)
    api.update('/api/themes/' + THEME_A + '/options', {'values': {'featured_post': records[0]['id'], 'contact_cta': {'url': '/studio-information', 'label': 'Contact fixture'}}})
    rows = api.json('GET', '/api/admin/content-types/post/entry-table?limit=100')['items']
    return {'post_url': next(row['public_url'] for row in rows if row['id'] == records[0]['id']), 'entry_id': records[0]['id']}


def check(api):
    report = {}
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
        brand = next(node for node in nodes(changed) if node['block_id'].endswith('/header-brand'))
        brand.setdefault('props', {}).update(title_source='custom', title='Theme marker ' + theme)
        saved = save(api, header, changed)
        assert 'Theme marker ' + theme in api.json('GET', '/').decode()
        report[theme]['saved_header'] = {'id': saved['id'], 'version': saved['version']}
    activate(api, THEME_A)
    header = read(api, 'part:header')
    assert any(node.get('props', {}).get('title') == 'Theme marker ' + THEME_A for node in nodes(header['document']))
    assert 'Theme marker ' + THEME_B not in api.json('GET', '/').decode()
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


if __name__ == '__main__':
    main()
