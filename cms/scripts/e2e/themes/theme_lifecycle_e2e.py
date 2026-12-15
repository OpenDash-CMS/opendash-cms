"""R14. Exercise synthetic packages only, on fresh private loopback sites."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
from contextlib import closing, contextmanager, ExitStack
from hashlib import file_digest, sha256
from io import BytesIO
import json
import os
from pathlib import Path
import re
import secrets
import sqlite3
import sys
from tempfile import TemporaryDirectory, NamedTemporaryFile
import traceback
from zipfile import ZipFile, ZipInfo, ZIP_STORED

from playwright.sync_api import sync_playwright

from e2e_helpers import admin_login, api_json, stop_server
from studio_template_regions_e2e import (activate, change, document, fixture_theme,
                                         launch_studio_server, save, seed_content)
from theme_portability_e2e import blueprint, post, product

THEME = 'lifecycle-sample'
ADMIN = '/api/admin'
THEMES = ADMIN + '/themes'
COLOR = '#126c57'
STAGES = ('fixtures install_pair local_resolution owner_edits upgrade stale_package '
          'stale_source stale_version wrong_package clean_c lost_region rollback restart control').split()


def digest(data):
    return sha256(data).hexdigest()


def package(letter):
    slug = THEME if letter != 'D' else 'lifecycle-other'
    buf = BytesIO()
    with ZipFile(BytesIO(fixture_theme(slug))) as src, ZipFile(buf, 'w') as dst:
        for name in sorted(src.namelist()):
            data = src.read(name)
            if name == 'theme.json':
                manifest = json.loads(data)
                manifest['version'] = f'1.0.{"ABCD".index(letter)}'
                data = json.dumps(manifest, sort_keys=True, separators=(',', ':')).encode()
            elif name == 'single.html':
                assert data.count(b'<!-- od:layout ') == 1
                data = data.replace(b'<!-- od:layout ', f'<p>Fixture-{letter}</p>\n<!-- od:layout '.encode())
                if letter == 'C':
                    data = re.sub(rb'<!-- od:layout .*?<!-- /od:layout -->', b'{{ od_content() }}', data, flags=re.S)
                    assert b'od:layout' not in data
            elif name == 'assets/style.css':
                data += f'\n/* Fixture-{letter} */\n'.encode()
            info = ZipInfo(name, (2020, 1, 1, 0, 0, 0))
            info.create_system = 3
            info.external_attr = 0o100644 << 16
            dst.writestr(info, data, compress_type=ZIP_STORED)
    return buf.getvalue()


class CheckError(Exception):
    pass


def require(condition, reason='assertion_failed'):
    if not condition:
        raise CheckError(reason)


def status(response, expected):
    require(response.status == expected, 'unexpected_status')


class Site:
    def __init__(self, binary, browser, root):
        self.binary, self.browser, self.root = binary, browser, root
        self.password = 'Private-' + secrets.token_hex(18) + 'Z1!'
        self.process = self.ctx = None

    def start(self, fresh=True):
        self.process, self.base = launch_studio_server(self.binary, self.root, self.root / 'server.log')
        self.ctx = self.browser.new_context(service_workers='block')
        if fresh:
            api_json(self.ctx, 'POST', self.base, '/auth/setup',
                     dict(username='admin', password=self.password), expected=201)
        self.csrf = admin_login(self.ctx, self.base, 'admin', self.password, cms_locale='en')
        self.headers = {'Origin': self.base, 'X-CSRF-Token': self.csrf}
        self.auth = {'Authorization': 'Bearer ' + self.api('POST', ADMIN + '/tokens',
                     dict(name='local-fixture', preset='full_stack_developer'), expected=201)['token']}

    def close(self):
        try:
            if self.ctx:
                self.ctx.close()
        finally:
            self.ctx = None
            if self.process:
                stop_server(self.process)
                self.process = None

    def api(self, method, path, data=None, extra=None, expected=200):
        return api_json(self.ctx, method, self.base, path, data, self.csrf, extra, expected)

    def apply(self, data):
        return self.api('POST', ADMIN + '/blueprint/apply?dry_run=false', data)

    def install(self, data):
        response = self.ctx.request.post(self.base + THEMES, data=data,
                                         headers={**self.headers, 'Content-Type': 'application/zip'})
        status(response, 201)
        activate(self.ctx, self.base, self.csrf, dict(theme_id=THEME))
        self.post = seed_content(self.ctx, self.base, self.csrf)['post']

    def seed(self, offset=False):
        if offset:
            self.apply(blueprint(entries=[post('unrelated')]))
        self.apply(blueprint(
            commerce=dict(enabled=True, products=[dict(product('bowl'), status='published')]),
            entries=[post('featured-bowl', status='published', builder_blocks=[dict(
                block_id='core/list', id='manual', props=dict(query_mode='manual', include_ids=['$product:bowl']))])]))

        self.listing_id, = self.one("SELECT id FROM content_entries WHERE slug='featured-bowl' AND content_type_key='page'")

    def one(self, query, params=()):
        # Inspect only our own disposable database. Mutations always use APIs.
        uri = (self.root / 'database/opendash.sqlite').as_uri() + '?mode=ro'
        with closing(sqlite3.connect(uri, uri=True)) as db:
            return db.execute(query, params).fetchone()

    def resolution(self):
        # The regular entry body survives the startup cleanup of imported AST
        # rows. Ask Builder for the effective document in both representations.
        opened = self.api('GET', ADMIN + f'/entries/page/{self.listing_id}/builder')
        item, = opened['document']['blocks'][0]['props']['include_ids']
        require(self.one("SELECT slug,content_type_key FROM content_entries WHERE id=?", (item,)) == ('bowl', 'product'))
        return item

    def current(self):
        data = self.api('GET', THEMES)
        require(data['storage_format'] == 2 and data['active']['theme_id'] == THEME)
        return next(p for p in data['items'] if p['package_id'] == THEME), data['active']

    def update(self, data, generation, expected=200):
        item, _ = self.current()
        href = item['hrefs']['package']
        require(href.startswith(THEMES + '/'))
        response = self.ctx.request.put(self.base + href, headers={
            **self.headers, 'If-Match': f'"pkg-{generation}"', 'Content-Type': 'application/zip'
        }, data=data, max_redirects=0)
        status(response, expected)

    def source(self):
        return document(self.ctx, self.base, 'single')

    def edit(self):
        source = self.source()
        first = save(self.ctx, self.base, self.csrf, source, change(source['document'], 'Initial'))
        opened = self.source()
        save(self.ctx, self.base, self.csrf, opened, change(opened['document'], 'Owner'),
             version=opened['version'], expected=200)
        self.apply(blueprint(theme=dict(options=dict(color_primary=COLOR))))
        path = ADMIN + f'/content-types/post/entries/{self.post["id"]}'
        current = self.api('GET', path)
        changed = self.api('PUT', path, dict(title='Owner post edit', slug='studio-layout-post',
                           values=dict(body='<p>Owner body edit</p>')), {'If-Match': f'"v{current["version"]}"'})
        self.api('POST', path + '/publication', {'status': 'published'},
                 {'If-Match': f'"v{changed["version"]}"'})
        final = self.source()
        require(final['version'] > first['version'])
        return final, first['version']

    def stored(self):
        return self.one("""SELECT id, canonical_target_key, version, ast_json FROM template_overrides
            WHERE base_theme_scope=? AND canonical_target_key='single'""", (THEME,))

    def snapshot(self, letter, data, edited=False, *, audit=True):
        pkg, selection = self.current()
        generation, runtime = pkg['install_generation'], pkg['content_digest']
        require(re.fullmatch('[0-9a-f]{64}', runtime))
        folder = self.root / 'themes' / pkg['folder_slug']
        with ZipFile(BytesIO(data)) as bundle:
            for name in ('assets/style.css', 'single.html', 'theme.json'):
                require((folder / name).read_bytes() == bundle.read(name), 'snapshot_changed')
        override = self.stored()
        option = self.one("SELECT value_json FROM theme_option_values WHERE owner_id=? AND option_key='color_primary'",
                          (THEME,))
        entry = self.one('SELECT version,title,values_json FROM content_entries WHERE id=?', (self.post['id'],))
        response = self.ctx.request.get(self.base + self.post['url'], max_redirects=0)
        status(response, 200)
        html = response.text()
        markers = re.findall(r'Fixture-([ABC])', html)
        require(markers == [letter])
        if edited:
            require(override and option and json.loads(option[0]) == COLOR)
            require(entry[1] == 'Owner post edit' and 'Owner body edit' in entry[2])
            if letter != 'C':
                require('studio-owner' in html and 'Owner body edit' in html and COLOR in html.lower())
        else:
            require(not override and 'studio-owner' not in html)
            if letter != 'C':
                require('Original post content' in html)
        if audit:
            audited = self.ctx.request.post(self.base + f'/api/v1/themes/{THEME}/audit', headers=self.auth, data={})
            status(audited, 200)
            report = audited.json()
            require(report['theme']['active'] and report['theme']['digest'] == runtime)
            if hasattr(self, 'listing_id'):
                handle = f'entry:{self.listing_id}'
                refs = [r for r in report['editability']['references'] if r['target'] == handle]
                require(len(refs) == 1 and refs[0]['kind'] == 'entry'
                        and refs[0]['path'] == 'blocks[0].props.include_ids[0]')
            if letter == 'C':
                plain = next(t for t in report['editability']['targets']
                             if t['check'] == 'source' and t['target'] == 'single')
                require(plain['kind'] == 'html' and plain['opaque'] and plain['region_key'] is None)
            if edited and letter == 'C':
                require(report['status'] == 'fail' and report['counts']['errors'] == 1)
                require(any(d['code'] == 'override.stale' and d['target'] == f'override:{override[0]}'
                            for d in report['diagnostics']))
            else:
                require(report['status'] == 'pass')
        return dict(generation=generation, runtime_digest=runtime, selection=selection,
                    owner=(override, option, entry), markers=markers)


@contextmanager
def site(binary, browser):
    with TemporaryDirectory(prefix='od-lifecycle-') as root:
        s = Site(binary, browser, Path(root).resolve())
        try:
            s.start()
            yield s
        finally:
            s.close()


class Evidence:
    def __init__(self):
        self.rows = [dict(name=n, status='not_run', reason=None, http_status=None, generation=None,
                          runtime_digest=None, owner_unchanged=None, control_unchanged=None) for n in STAGES]
        self.data = dict(schema_version=1, status='fail', binary_sha256=None,
                         zip_sha256=dict.fromkeys('ABCD'), checks=self.rows)
        self.index = 0
        self.control = None

    def record(self, stage, snapshot=None, http=None, owner=None):
        row = self.rows[self.index]
        require(stage == row['name'])
        row.update(http_status=http)
        if snapshot:
            row.update(generation=snapshot['generation'], runtime_digest=snapshot['runtime_digest'])
            if owner is not None:
                row['owner_unchanged'] = owner == snapshot['owner']
                require(row['owner_unchanged'], 'snapshot_changed')
        if self.control:
            row['control_unchanged'] = self.control()
            require(row['control_unchanged'], 'snapshot_changed')
        row.update(status='pass', reason='ok')
        self.index += 1
        print('PASS', stage, flush=True)

    def fail(self, exc):
        index = min(self.index, len(self.rows)-1)
        row = self.rows[index]
        reason = ('setup_failed' if index == 0 else 'execution_error')
        if isinstance(exc, CheckError):
            reason = str(exc)
        elif isinstance(exc, AssertionError):
            reason = 'assertion_failed'
        row.update(status='fail', reason=reason)
        for pending in self.rows[index+1:]:
            pending['reason'] = 'blocked_by:' + row['name']
        # No exception strings, source fragments, paths, tokens or HTTP bodies.
        lines = [f'{f.name}:{f.lineno}' for f in traceback.extract_tb(exc.__traceback__)]
        print('FAIL', row['name'], reason, ' '.join(lines), file=sys.stderr)

    def write(self, directory):
        directory.mkdir(mode=0o700, parents=True, exist_ok=True)
        with NamedTemporaryFile('w', dir=directory, delete=False) as stream:
            json.dump(self.data, stream, indent=2, sort_keys=True)
            stream.write('\n')
        os.replace(stream.name, directory / 'lifecycle-evidence.json')


def exercise(binary, browser, packages, evidence, fail_after_upgrade):
    a, b, c, d = (packages[k] for k in 'ABCD')
    with ExitStack() as stack:
        primary = stack.enter_context(site(binary, browser))
        control = stack.enter_context(site(binary, browser))
        primary.install(a)
        control.install(a)
        primary.seed()
        control.seed(offset=True)
        original = primary.snapshot('A', a)
        baseline = control.snapshot('A', a)
        require(original['runtime_digest'] == baseline['runtime_digest'])
        control_product = control.resolution()
        evidence.control = lambda: control.snapshot('A', a, audit=False) == baseline
        evidence.record('install_pair', original, 201)
        primary_product = primary.resolution()
        require(primary_product != control_product)
        evidence.record('local_resolution', original)
        source_a, old_version = primary.edit()
        before = primary.snapshot('A', a, True)
        evidence.record('owner_edits', before)
        primary.update(b, before['generation'])
        upgraded = primary.snapshot('B', b, True)
        source_b = primary.source()
        require(upgraded['generation'] == before['generation'] + 1)
        require(upgraded['runtime_digest'] != original['runtime_digest'])
        require(source_a['source_token'] != source_b['source_token'])
        require(source_a['version'] == source_b['version'] and source_a['document'] == source_b['document'])
        require(primary.resolution() == primary_product)
        require(before['owner'] == upgraded['owner'], 'snapshot_changed')
        if fail_after_upgrade:
            raise CheckError('forced_failure')
        evidence.record('upgrade', upgraded, 200, before['owner'])

        for name, expected in [('stale_package', 412), ('stale_source', 412), ('stale_version', 412),
                               ('wrong_package', 409)]:
            fresh = primary.snapshot('B', b, True, audit=False)
            require(fresh == upgraded, 'snapshot_changed')
            if name == 'stale_package':
                primary.update(a, before['generation'], expected)
            elif name == 'wrong_package':
                primary.update(d, upgraded['generation'], expected)
            else:
                opened = primary.source()
                save(primary.ctx, primary.base, primary.csrf, opened, change(opened['document'], 'Rejected'),
                     expected=expected, token=source_a['source_token'] if name == 'stale_source' else opened['source_token'],
                     version=old_version if name == 'stale_version' else opened['version'])
            after = primary.snapshot('B', b, True, audit=False)
            require(fresh == after, 'snapshot_changed')
            evidence.record(name, after, expected, before['owner'])

        with site(binary, browser) as clean:
            clean.install(c)
            sample = clean.snapshot('C', c)
            evidence.record('clean_c', sample, 201)
        with site(binary, browser) as probe:
            probe.install(a)
            probe.edit()
            saved = probe.snapshot('A', a, True)
            probe.update(c, saved['generation'])
            lost = probe.snapshot('C', c, True)
            require(lost['generation'] == saved['generation']+1 and lost['runtime_digest'] == sample['runtime_digest'])
            evidence.record('lost_region', lost, 200, saved['owner'])

        primary.update(a, upgraded['generation'])
        restored = primary.snapshot('A', a, True)
        require(restored['generation'] == upgraded['generation']+1)
        require(restored['runtime_digest'] == original['runtime_digest'])
        evidence.record('rollback', restored, 200, before['owner'])
        primary.close()
        primary.start(fresh=False)
        restart = primary.snapshot('A', a, True)
        require(restart == restored and primary.resolution() == primary_product, 'snapshot_changed')
        evidence.record('restart', restart, owner=before['owner'])
        require(control.snapshot('A', a) == baseline and control.resolution() == control_product, 'snapshot_changed')
        evidence.record('control', baseline, owner=baseline['owner'])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--artifacts', type=Path, required=True)
    parser.add_argument('--fail-after-upgrade', action='store_true', help='Test evidence on a controlled failure')
    args = parser.parse_args()
    evidence = Evidence()
    try:
        require(__debug__, 'setup_failed')
        binary = args.binary.resolve(strict=True)
        with binary.open('rb') as f:
            evidence.data['binary_sha256'] = file_digest(f, 'sha256').hexdigest()
        packages = {letter: package(letter) for letter in 'ABCD'}
        evidence.data['zip_sha256'] = {k: digest(v) for k, v in packages.items()}
        evidence.record('fixtures')
        with sync_playwright() as pw:
            browser = pw.chromium.launch(channel='chrome', headless=True)
            try:
                exercise(binary, browser, packages, evidence, args.fail_after_upgrade)
            finally:
                browser.close()
        with binary.open('rb') as f:
            require(file_digest(f, 'sha256').hexdigest() == evidence.data['binary_sha256'], 'snapshot_changed')
        require(all(row['status'] == 'pass' for row in evidence.rows))
        evidence.data['status'] = 'pass'
    except Exception as exc:
        evidence.fail(exc)
    finally:
        evidence.write(args.artifacts)
    print(evidence.data['status'].upper(), 'lifecycle', evidence.index, '/', len(STAGES))
    return int(evidence.data['status'] != 'pass')


if __name__ == '__main__':
    sys.exit(main())
