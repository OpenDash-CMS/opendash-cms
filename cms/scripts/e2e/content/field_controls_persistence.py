"""Save the matrix on a disposable site, using real IDs and the Builder contract."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import io
import json
import zipfile

from e2e_helpers import api_json, admin_login
from studio_interactive_blocks_e2e import upload_png
from studio_template_regions_e2e import activate, fixture_theme


def check_persistence(browser, base, password, fields, matrix):
    ctx = browser.new_context()
    try:
        csrf = admin_login(ctx, base, 'admin', password, cms_locale='en')
        archive = io.BytesIO()
        with zipfile.ZipFile(io.BytesIO(fixture_theme('field-check'))) as src, \
                zipfile.ZipFile(archive, 'w', zipfile.ZIP_DEFLATED) as dst:
            for path in src.namelist():
                dst.writestr(path, src.read(path))
            schema = dict(schema_version=1, id='field-check/matrix', title='Matrix',
                          category='content', render='render.html', fields=fields)
            dst.writestr('blocks/matrix/block.json', json.dumps(schema))
            dst.writestr('blocks/matrix/render.html', '<div>Matrix</div>')
        response = ctx.request.post(base + '/api/admin/themes', data=archive.getvalue(), headers={
            'Origin': base, 'X-CSRF-Token': csrf, 'Content-Type': 'application/zip'})
        assert response.status == 201, response.text()[:500]
        activate(ctx, base, csrf, dict(theme_id='field-check', revision_id=response.json().get('revision_id')))

        def add(path, body):
            return api_json(ctx, 'POST', base, '/api/admin/' + path, body, csrf, expected=201)

        media, posts, terms = [], [], []
        for i in (1, 2):
            name = f'sample-{i}'
            media.append(upload_png(ctx, base, csrf, name + '.png', i))
            terms.append(add('taxonomy/terms', dict(kind='category', name=name, slug=name))['id'])
            post = add('content-types/post/entries', dict(title=name, slug=name, values={}))
            posts.append(post['id'])
            api_json(ctx, 'POST', base, f'/api/admin/content-types/post/entries/{post["id"]}/publication',
                     dict(status='published'), csrf, {'If-Match': f'"v{post["version"]}"'})
        entry = add('content-types/page/entries', dict(title='Matrix', slug='matrix', values={}))
        path = f'/api/admin/entries/page/{entry["id"]}/builder'
        props = {c['path']: c['expected'] for c in matrix if '.' not in c['path'] and 'expected' in c}
        props.update(photo=media[0], photos=media[::-1], post=posts[0], posts=posts[::-1],
                     category=terms[0], categories=terms[1:])
        block = dict(id='example', block_id=schema['id'], props=props)
        doc = dict(schema_version=1, blocks=[block])
        version = {'If-Match': f'"v{entry["version"]}"'}
        api_json(ctx, 'PUT', base, path, doc, csrf, version)
        read = api_json(ctx, 'GET', base, path)['document']
        saved = read['blocks'][0]['props']
        assert props == saved, {k: (props.get(k), saved.get(k)) for k in props.keys() | saved.keys()
                                if props.get(k) != saved.get(k)}
        assert all(c['path'] not in saved for c in matrix if c['operation'] == 'navigate')
        # A stale update cannot overwrite the first save.
        stale = ctx.request.put(base + path, data=dict(schema_version=1, blocks=[]),
                                headers={'Origin': base, 'X-CSRF-Token': csrf, **version})
        assert stale.status == 412, stale.status
        anonymous = browser.new_context()
        try:
            assert anonymous.request.get(base + path).status == 401
        finally:
            anonymous.close()
        assert api_json(ctx, 'GET', base, path)['document'] == read
        print('PASS Builder persistence, UI-only fields omitted and stale update rejected')
    finally:
        ctx.close()
