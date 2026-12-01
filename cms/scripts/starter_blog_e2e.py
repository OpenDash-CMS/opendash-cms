#!/usr/bin/env python3
"""Native Starter reader journeys on a fresh isolated fixture."""
import argparse
from io import BytesIO
import json
import sqlite3
from pathlib import Path
import time
from urllib.parse import urlsplit
from zipfile import ZipFile
from playwright.sync_api import sync_playwright, expect
from direct_storage_e2e import package_zip
from starter_blog.capture import acceptance, browser_ready, record_browser
from starter_blog.api import API, running_server
from starter_blog.seed import package_theme, seed
from starter_blog.receipts import load_receipt


def fresh(binary, prefix):
    return seed(binary,f'{prefix}-{time.time_ns()}')[0]


def ready(page):
    browser_ready(page)

def public_plugin_archive(version, value, plugin_id='plugin-js-example'):
    entry, dependency = 'assets/widget.mjs', 'assets/value.mjs'
    archive = BytesIO()
    with ZipFile(BytesIO(package_zip('plugin'))) as fixture, ZipFile(archive, 'w') as out:
        for name in fixture.namelist():
            data = fixture.read(name)
            if name == 'manifest.json':
                manifest = json.loads(data)
                manifest.update(id=plugin_id, version=version, manifest_schema=4,
                                min_host_version='0.1.1', public_assets=[entry, dependency])
                data = json.dumps(manifest).encode()
            out.writestr(name, data)
        out.writestr(entry, "export async function result() { return (await import('./value.mjs')).value + 1; }")
        out.writestr(dependency, f"export const value = {value};")
    return archive.getvalue()


def verify_plugin_relative_import(api, page, site):
    plugin_id = 'plugin-js-example'
    public_path = f'/plugins/{plugin_id}/assets/widget.mjs'
    anonymous = API(api.base)
    api.json('POST', '/api/admin/plugins', public_plugin_archive('1.0.0', 41),
             content_type='application/zip')
    anonymous.request('GET', public_path, expected=(404,))
    api.json('POST', f'/api/admin/plugins/{plugin_id}/enable')
    assert page.goto(api.base + '/').status == 200
    run_module = 'path => import(path).then(module => module.result())'
    assert page.evaluate(run_module, public_path) == 42
    anonymous.request('GET', f'/plugins/{plugin_id}/plugin.js', expected=(404,))

    current = next(p for p in api.json('GET', '/api/admin/plugins') if p['id'] == plugin_id)
    api.json('PUT', f'/api/admin/plugins/{plugin_id}/package', public_plugin_archive('1.0.1', 99),
             content_type='application/zip',
             headers={'If-Match': f'"pkg-{current["install_generation"]}"'})
    assert page.reload().status == 200
    assert page.evaluate(run_module, public_path) == 100

    folder_id, slug = 'folder-asset-example', 'custom-plugin-folder'
    folder = site / 'plugins' / slug
    with ZipFile(BytesIO(public_plugin_archive('1.0.0', 8, folder_id))) as fixture:
        for name in fixture.namelist():
            file = folder / name
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(fixture.read(name))
    folder_path = f'/plugins/{slug}/assets/widget.mjs'
    anonymous.request('GET', folder_path, expected=(404,))
    api.json('POST', f'/api/admin/plugins/{folder_id}/enable')
    assert page.evaluate(run_module, folder_path) == 9


def verify_theme_relative_import_after_update(api, page, theme):
    archive = BytesIO()
    with ZipFile(BytesIO(package_theme())) as fixture, ZipFile(archive, 'w') as out:
        for name in fixture.namelist():
            data = fixture.read(name)
            if name == 'assets/starter.mjs':
                data += b"\nimport('./preferences.mjs').then(m => document.documentElement.dataset.assetUpdate = m.assetUpdate);"
            elif name == 'assets/preferences.mjs':
                data += b"\nexport const assetUpdate = 'loaded';"
            out.writestr(name, data)
    api.json('PUT', theme['hrefs']['package'], archive.getvalue(), content_type='application/zip',
             headers={'If-Match': f'"pkg-{theme["install_generation"]}"'})
    assert page.reload().status == 200
    expect(page.locator('html')).to_have_attribute('data-asset-update', 'loaded')


def verify_public_plugin_backup(api, binary, site):
    operations = '/api/admin/operations'
    passphrase = 'readable-assets-e2e-passphrase'

    def completed(job_id):
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline:
            job = api.json('GET', f'{operations}/jobs/{job_id}')
            if job['state'] not in ('queued', 'running'):
                assert job['state'] == 'succeeded', job
                return job
            time.sleep(0.25)
        raise AssertionError(f'operation did not complete: {job_id}')

    backup = api.json('POST', f'{operations}/backups',
                      {'passphrase': passphrase, 'confirm_passphrase': passphrase,
                       'reason': 'readable asset fixture verification'}, expected=(202,))
    completed(backup['id'])
    payload = api.json('GET', f'{operations}/backups/{backup["id"]}/file')
    upload = api.json('POST', f'{operations}/restore-uploads', payload,
                      content_type='application/octet-stream', expected=(201,))
    restored = api.json('POST', f'{operations}/restores',
                        {'upload_id': upload['upload_id'], 'passphrase': passphrase,
                         'reason': 'readable asset fixture restore'}, expected=(202,))
    root = Path(json.loads(completed(restored['id'])['summary_json'])['target_root'])
    assert root.resolve() != site.resolve() and (root / 'READY.json').is_file()
    for slug in ('plugin-js-example', 'custom-plugin-folder'):
        relative = Path('plugins') / slug / 'assets/value.mjs'
        assert (root / relative).read_bytes() == (site / relative).read_bytes()
    with running_server(binary, root) as recovered:
        recovered.request('GET', '/plugins/plugin-js-example/assets/value.mjs', expected=(404,))


def run(binary, artifacts):
    site = fresh(binary,'reader')
    receipt = load_receipt(site)
    checks = []
    with running_server(binary,site) as api, sync_playwright() as pw:
        browser = pw.chromium.launch(channel='chrome',headless=True,ignore_default_args=['--disable-back-forward-cache'])
        record_browser(browser)
        ctx = browser.new_context(viewport={'width':1440,'height':1000})
        ctx.grant_permissions(['clipboard-read','clipboard-write'],origin=api.base)
        page = ctx.new_page()
        errors, bad, loaded = [], [], set()
        page.on('response', lambda response: loaded.add(urlsplit(response.url).path)
                if response.ok else None)
        page.on('pageerror', lambda error:errors.append(str(error)))
        page.on('response',lambda response:bad.append((response.status,response.url)) if response.status>=400 else None)
        page.add_init_script("document.addEventListener('securitypolicyviolation',e => (window.__csp ||= []).push(e.violatedDirective))")
        for name in ['home','chu-de','gioi-thieu','lien-he','thiet-ke-blog-toi-gian']:
            response = page.goto(api.base+receipt['routes'][name])
            assert response.status==200,(name,response.status)
            expect(page.locator('main h1:visible')).to_be_visible()
            assert 'STARTER_PRIVATE_DRAFT_SENTINEL' not in page.content()
            ready(page)
            assert page.evaluate('Array.from(document.images).every(i=>i.complete && i.naturalWidth>0)')
            assert not page.evaluate('window.__csp || []')
        checks.append('four reference surfaces, contact, local assets, CSP and private draft exclusion')
        prefix = '/themes/opendash-starter-theme/assets/'
        expected = {prefix + name for name in
                    ('style.css', 'starter.mjs', 'preferences.mjs', 'reader-tools.mjs',
                     'fonts/inter-latin-vietnamese.woff2')}
        assert expected <= loaded, sorted(expected - loaded)
        assert any(path.startswith('/uploads/') for path in loaded), sorted(loaded)
        checks.append('Chrome loads readable stylesheet, entry module, both relative imports and public media')
        page.goto(api.base+'/')
        seen = set()
        while True:
            urls = page.locator('.ods-post-card h2 a').evaluate_all('(nodes)=>nodes.map(n=>n.getAttribute("href"))')
            assert not seen.intersection(urls),'duplicated pagination entries'
            seen.update(urls)
            next_link = page.locator('a[rel=next]')
            if next_link.count()==0:break
            next_link.click()
        assert len(seen)==24,len(seen)
        checks.append('all 24 published posts reachable exactly once through native pagination')
        api.login(**receipt['credentials']['admin'])
        terms=api.json('GET','/api/admin/taxonomy/terms?kind=category&limit=100')
        terms=terms['items'] if isinstance(terms,dict) else terms
        urls={x['slug']:x['public_url'] for x in terms}
        page.goto(api.base+urls['thiet-ke'])
        assert page.locator('.ods-post-card').count()==20
        page.locator('a[rel=next]').click()
        assert page.locator('.ods-post-card').count()==1
        for slug in ['typography']:
            page.goto(api.base+urls[slug])
            assert page.locator('a[rel=next]').count()==0
        checks.append('populated category pagination and sparse/empty taxonomy archives')
        page.goto(api.base+receipt['routes']['thiet-ke-blog-toi-gian'])
        expect(page.locator('[data-ods-toc]').first).to_be_visible()
        ids = page.locator('[data-ods-article-content] h2,[data-ods-article-content] h3').evaluate_all('(nodes)=>nodes.map(n=>n.id)')
        page.locator('[data-ods-toc] a').first.click()
        assert page.locator('[data-ods-article-content] h2').first.bounding_box()['y']>=64
        assert len(ids)==len(set(ids)) and all(ids)
        button = page.locator('[data-ods-copy-code]').first
        expect(button).to_be_visible()
        expected_code=page.locator('pre > code').first.text_content()
        button.click()
        assert page.evaluate('navigator.clipboard.readText()')==expected_code
        page.locator('[data-ods-copy-link]').click()
        assert page.evaluate('navigator.clipboard.readText()')==page.evaluate("document.querySelector('link[rel=canonical]')?.href || document.querySelector('[data-ods-permalink]').href")
        bookmark = page.locator('[data-ods-bookmark]').first
        bookmark.click()
        expect(bookmark).to_have_attribute('aria-pressed','true')
        page.reload()
        expect(page.locator('[data-ods-bookmark]').first).to_have_attribute('aria-pressed','true')
        page.locator('[data-ods-color]').click()
        assert page.locator('html').get_attribute('data-ods-mode')=='dark'
        page.evaluate("import(document.querySelector('script[src*=starter]').src).then(m=>{m.initialize();m.initialize()})")
        assert page.locator('[data-ods-copy-code]').count()==1
        article_url=page.url
        page.goto(api.base+receipt['routes']['chu-de'])
        page.go_back(wait_until='commit')
        assert page.url==article_url
        expect(page.locator('[data-ods-copy-code]')).to_have_count(1)
        before_back=page.locator('[data-ods-bookmark]').first.get_attribute('aria-pressed')
        page.locator('[data-ods-bookmark]').first.click()
        expect(page.locator('[data-ods-bookmark]').first).to_have_attribute('aria-pressed','false' if before_back=='true' else 'true')
        # Also force the cache lifecycle events so the regression is covered when Chrome chooses not to cache under automation.
        page.evaluate("dispatchEvent(new PageTransitionEvent('pagehide',{persisted:true}));dispatchEvent(new PageTransitionEvent('pageshow',{persisted:true}))")
        expect(page.locator('[data-ods-copy-code]')).to_have_count(1)
        page.locator('[data-ods-copy-code]').click()
        assert page.evaluate('navigator.clipboard.readText()')==expected_code
        page.evaluate("() => { Storage.prototype.setItem=function(){throw new DOMException('Quota exceeded','QuotaExceededError')}; }")
        before=page.locator('[data-ods-bookmark]').first.get_attribute('aria-pressed')
        page.locator('[data-ods-bookmark]').first.click()
        expect(page.locator('[data-ods-status]')).to_contain_text('Không lưu được')
        assert page.locator('[data-ods-bookmark]').first.get_attribute('aria-pressed')==before
        checks.append('duplicate heading IDs, exact clipboard output, persisted bookmarks, honest quota failure, dark mode, Back/cache restoration and idempotent initialization')
        page.goto(api.base+receipt['routes']['chu-de'])
        page.locator('[data-ods-directory-input]').fill('thiet ke')
        assert page.locator('[data-ods-term]:visible').count()==1
        for width in [320,390,768,1440]:
            page.set_viewport_size({'width':width,'height':844})
            for slug in ['home','chu-de','gioi-thieu','thiet-ke-blog-toi-gian']:
                page.goto(api.base+receipt['routes'][slug]);ready(page)
                assert page.evaluate('document.documentElement.scrollWidth <= innerWidth+1'),(slug,width)
        checks.append('accent-insensitive topic directory and four-width reflow')
        page.goto(api.base+'/?s=thi%E1%BA%BFt+k%E1%BA%BF')
        assert page.locator('.ods-search-results article').count()>0
        page.goto(api.base+'/?s=zzznomatchingstarterzzz')
        assert page.locator('.ods-search-results article').count()==0
        assert not errors,errors
        assert not bad,bad
        verify_plugin_relative_import(api, page, site)
        checks.append('Chrome executes relative imports for ZIP and folder plugins and reloads updated dependencies')
        theme = next(item for item in api.json('GET', '/api/admin/themes')['items']
                     if item['package_id'] == 'opendash-starter-theme')
        verify_theme_relative_import_after_update(api, page, theme)
        assert not errors, errors
        assert not bad, bad
        assert not page.evaluate('window.__csp || []')
        checks.append('Chrome reloads the updated theme and executes its dynamic relative import')
        ctx.close()
        nojs = browser.new_context(java_script_enabled=False)
        plain = nojs.new_page()
        for slug in ['home','chu-de','gioi-thieu','thiet-ke-blog-toi-gian']:
            assert plain.goto(api.base+receipt['routes'][slug]).status==200
            expect(plain.locator('main h1:visible')).to_be_visible()
        plain.set_viewport_size({'width':390,'height':844})
        plain.goto(api.base+'/')
        menu=plain.locator('.ods-mobile-menu')
        menu.locator('summary').focus();menu.locator('summary').press('Enter')
        expect(menu).to_have_attribute('open','')
        menu.get_by_role('link',name='Chủ đề',exact=True).focus()
        menu.get_by_role('link',name='Chủ đề',exact=True).press('Enter')
        expect(plain.locator('main h1')).to_contain_text('Khám phá')
        assert plain.goto(api.base+'/starter-does-not-exist').status==404
        nojs.close();browser.close()
        anonymous = API(api.base)
        theme_id = 'opendash-starter-theme'
        themes = api.json('GET', '/api/admin/themes')
        theme = next(item for item in themes['items'] if item['package_id'] == theme_id)
        digest = theme['content_digest']
        rel_path = 'assets/preferences.mjs'
        current = anonymous.json('GET', f'/themes/{theme_id}/{rel_path}')
        assert current == anonymous.json('GET', f'/theme/{digest}/{rel_path}')
        assert current == anonymous.json(
            'GET', f'/theme/package/{theme_id.encode().hex()}/{rel_path}?v={digest}',
        )
        checks.append('both existing theme asset formats serve the same module bytes')
        draft = receipt['entries']['ban-nhap-1']
        if draft.get('public_url'):
            anonymous.request('GET',draft['public_url'],expected=(404,))
        anonymous.request('GET',f'/media/{receipt["media"]["draft-only"]}/file',expected=(404,))
        db_path = (site / 'database/opendash.sqlite').resolve().as_uri()
        with sqlite3.connect(db_path + '?mode=ro', uri=True) as db:
            for name, public in [('cover-design', True), ('draft-only', False)]:
                media_id = receipt['media'][name]
                original, thumb = db.execute(
                    'SELECT original_relative_path, thumbnail_relative_path FROM media_assets WHERE id = ?',
                    (media_id,),
                ).fetchone()
                for relative, old_kind in ((original, 'file'), (thumb, 'thumbnail')):
                    if public:
                        current = anonymous.json('GET', '/uploads/' + relative)
                        legacy = anonymous.json('GET', f'/media/{media_id}/{old_kind}')
                        assert current == legacy == (site / 'uploads' / relative).read_bytes()
                    else:
                        anonymous.request('GET', '/uploads/' + relative, expected=(404,))
        checks.append('readable and legacy public paths serve identical bytes while draft images remain private')
        verify_public_plugin_backup(api, binary, site)
        checks.append('encrypted backup restores declared assets and recovery mode keeps them private')
        checks.append('search accents/empty, JS-disabled reading, real 404 and draft-only media exclusion')
    artifacts.mkdir(parents=True,exist_ok=True)
    (artifacts/'reader-results.json').write_text(json.dumps({'site':str(site),'checks':checks},ensure_ascii=False,indent=2))
    print(json.dumps(checks,ensure_ascii=False,indent=2))


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary',type=Path,required=True)
    parser.add_argument('--artifact-dir',type=Path,required=True)
    args=parser.parse_args();acceptance(args.binary,args.artifact_dir,'reader',lambda:run(args.binary,args.artifact_dir))


if __name__=='__main__':main()
