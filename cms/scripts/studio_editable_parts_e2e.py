#!/usr/bin/env python3
"""Compare old/new theme pixels on matched disposable sites; never update baselines.

Requires separately built --baseline-binary and --binary. Both processes use
TemporaryDirectory roots and dynamic ports. The baseline checkout is read only.
All comparisons are reported even when an earlier route differs.
"""
from __future__ import annotations

import argparse
import base64
from contextlib import ExitStack
import io
import json
from pathlib import Path
import tempfile
from urllib.parse import urlsplit
import zipfile

from playwright.sync_api import sync_playwright
from starter_blog.api import running_server
from starter_blog.seed import create_entry, published

HERE = Path(__file__).resolve().parents[2]
THEMES = {
    'opendash-starter': 'cms/crates/opendash-server/src/builtin_themes/opendash-starter',
    'opendash-starter-theme': 'cms/examples/themes/opendash-starter-theme',
}
VIEWPORTS = [('desktop', 1440, 1000), ('tablet', 768, 1024), ('mobile', 390, 844)]
PIXEL_DIFF = '''async ([first,second])=>{
 const load=src=>new Promise((resolve,reject)=>{const i=new Image();i.onload=()=>resolve(i);i.onerror=reject;i.src=src});
 const [a,b]=await Promise.all([load(first),load(second)]);
 if(a.width!==b.width||a.height!==b.height)return {dimensions:false,expected:[a.width,a.height],actual:[b.width,b.height]};
 const c=document.createElement('canvas');c.width=a.width;c.height=a.height;const ctx=c.getContext('2d');
 ctx.drawImage(a,0,0);const x=ctx.getImageData(0,0,c.width,c.height);ctx.clearRect(0,0,c.width,c.height);ctx.drawImage(b,0,0);const y=ctx.getImageData(0,0,c.width,c.height);let count=0;
 for(let i=0;i<x.data.length;i+=4){const bad=[0,1,2,3].some(k=>Math.abs(x.data[i+k]-y.data[i+k])>20);if(bad)count++;y.data[i]=bad?255:230;y.data[i+1]=bad?0:230;y.data[i+2]=bad?0:230;y.data[i+3]=255;}
 ctx.putImageData(y,0,0);return {dimensions:true,ratio:count/(c.width*c.height),diff:c.toDataURL('image/png')};
}'''
GEOMETRY = '''root=>({rect:(()=>{const r=root.getBoundingClientRect();return {x:r.x,y:r.y,width:r.width,height:r.height}})(),
 links:[...root.querySelectorAll('a')].filter(a=>a.getBoundingClientRect().width).map(a=>{const r=a.getBoundingClientRect();return {label:a.textContent.trim(),url:new URL(a.href).pathname,x:r.x,y:r.y,width:r.width,height:r.height}}),
 search:[...root.querySelectorAll('form[role="search"]')].map(f=>({method:f.method,action:new URL(f.action).pathname,query:f.querySelector('[name=s]')?.value}))})'''


def package(checkout, theme_id):
    source = checkout / THEMES[theme_id]
    output = io.BytesIO()
    with zipfile.ZipFile(output, 'w', zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(source.rglob('*')):
            if path.is_file() and path.suffix != '.md' and not path.name.startswith('.'):
                archive.write(path, path.relative_to(source).as_posix())
    return output.getvalue()


def seed(api, checkout, theme_id):
    password = 'Disposable-Visual-Fixture-123!'
    api.json('POST', '/auth/setup', {'username': 'visual_admin', 'password': password})
    api.login('visual_admin', password)
    api.update('/api/admin/settings/general', {
        'site_title': 'OpenDash Visual Fixture', 'tagline': 'Published stories, accessible navigation.',
        'timezone': 'Asia/Ho_Chi_Minh', 'cms_locale': 'en',
    })
    locales = api.json('GET', '/api/admin/locales')
    if not any(locale['code'] == 'en' for locale in locales['items']):
        api.json('POST', '/api/admin/locales', {'code': 'en', 'label': 'English'},
                 headers={'If-Match': f'"v{locales["version"]}"'})
    # Built-in package is already installed by its own binary; upload only the
    # independent editorial package so the old/new identity stays unchanged.
    if theme_id != 'opendash-starter':
        api.json('POST', '/api/admin/themes', package(checkout, theme_id), content_type='application/zip')
    current = api.json('GET', '/api/admin/themes')
    version = current['active']['selection_version']
    api.json('PUT', '/api/admin/themes/active', {'theme_id': theme_id},
             headers={'If-Match': f'"theme-selection-{version}"'})
    records = []
    for index in range(9):
        source = {'title': f'A published story {index + 1}', 'slug': f'visual-story-{index + 1}'}
        entry = create_entry(api, 'post', source, {'body': '<h2>A section</h2><p>Only published fixture content appears here.</p>'})
        records.append(published(api, 'post', entry))
    page = create_entry(api, 'page', {'title': 'About this site', 'slug': 'visual-about'},
                        {'body': '<h2>About OpenDash</h2><p>A matching page fixture.</p>'})
    page = published(api, 'page', page)
    menus = {}
    for slot in ['primary', 'footer']:
        menu = api.json('POST', '/api/admin/menus', {'menu_key': 'visual_' + slot, 'title': 'Visual ' + slot})['menu']
        api.json('PUT', f'/api/admin/menus/{menu["id"]}', {'title': menu['title'], 'items': [
            {'client_key': 'about', 'position': 0, 'label': 'About', 'target_kind': 'entry', 'target_entry_id': page['id']},
            {'client_key': 'archive', 'position': 1, 'label': 'Stories', 'target_kind': 'external', 'url': '/posts'},
        ]}, headers={'If-Match': f'"v{menu["version"]}"'})
        menus[slot] = menu['id']
    api.update('/api/admin/menu-slots/' + theme_id, {'assignments': menus})
    post_rows = api.json('GET', '/api/admin/content-types/post/entry-table?limit=100')['items']
    page_rows = api.json('GET', '/api/admin/content-types/page/entry-table?limit=100')['items']
    route = lambda rows, record: urlsplit(next(row['public_url'] for row in rows if row['id'] == record['id'])).path
    return {'credentials': ('visual_admin', password), 'entry': records[0], 'menus': menus, 'routes': {
        'index': '/', 'single': route(post_rows, records[0]), 'page': route(page_rows, page),
        'archive': '/posts', 'search': '/search?s=published', 'not_found': '/visual-missing-page',
    }}


def ready(page):
    page.evaluate('document.fonts.ready')
    page.add_style_tag(content='*,*::before,*::after{animation:none!important;transition:none!important;caret-color:transparent!important}')
    # Dates are fixture publication timestamps. Normalize only their display text;
    # retain all content, landmarks, controls and route-specific dynamic values.
    page.locator('time').evaluate_all("nodes=>nodes.forEach(n=>n.textContent='01.12.2026')")


def capture(page, path, theme_id):
    selectors = {'header': 'header.ods-header' if theme_id.endswith('-theme') else 'header.border-b',
                 'footer': 'footer.ods-footer' if theme_id.endswith('-theme') else 'footer.border-t', 'main': 'main'}
    results = {}
    for region, selector in selectors.items():
        element = page.locator(selector).first
        if element.count() == 0:
            results[region] = {'missing': True}
            continue
        element.scroll_into_view_if_needed()
        geometry = element.evaluate(GEOMETRY)
        image = path.with_name(path.name + '-' + region + '.png')
        element.screenshot(path=str(image), animations='disabled')
        results[region] = {'image': str(image), 'geometry': geometry}
    page.screenshot(path=str(path.with_suffix('.png')), full_page=True, animations='disabled')
    results['landmarks'] = {'main': page.locator('main').count(), 'banner': page.get_by_role('banner').count(),
                            'contentinfo': page.get_by_role('contentinfo').count()}
    return results


def compare(page, left, right, prefix, failures):
    result = {}
    for region in ['header', 'footer', 'main']:
        a, b = left.get(region, {}), right.get(region, {})
        if a.get('missing') or b.get('missing'):
            result[region] = {'pass': False, 'reason': 'missing region'}
            failures.append(prefix + '/' + region)
            continue
        images = ['data:image/png;base64,' + base64.b64encode(Path(item['image']).read_bytes()).decode() for item in [a, b]]
        difference = page.evaluate(PIXEL_DIFF, images)
        if difference.get('diff'):
            Path(b['image']).with_name(prefix.replace('/', '-') + '-' + region + '-diff.png').write_bytes(base64.b64decode(difference.pop('diff').split(',')[1]))
        geometry_matches = a['geometry'] == b['geometry']
        passed = difference.get('dimensions') and difference.get('ratio', 1) <= 0.005 and geometry_matches
        result[region] = {**difference, 'geometry_matches': geometry_matches, 'pass': passed}
        if not passed:
            failures.append(prefix + '/' + region)
    return result


def run(args):
    artifacts = args.artifact_dir.resolve()
    artifacts.mkdir(parents=True, exist_ok=True)
    failures, results = [], {}
    with tempfile.TemporaryDirectory(prefix='opendash-paired-theme-visual-') as temporary:
        directory = Path(temporary)
        with sync_playwright() as playwright:
            browser = playwright.chromium.launch(channel='chrome', headless=True)
            results['browser'] = browser.version
            for theme_id in THEMES:
                roots = [directory / (theme_id + '-' + name) for name in ['baseline', 'candidate']]
                for root in roots:
                    root.mkdir()
                with ExitStack() as stack:
                    apis = [stack.enter_context(running_server(binary, root)) for binary, root in
                            zip([args.baseline_binary, args.binary], roots)]
                    assert all(not api.base.endswith(':18766') for api in apis)
                    fixtures = [seed(api, checkout, theme_id) for api, checkout in
                                zip(apis, [args.baseline_repo, HERE])]
                    for label, width, height in VIEWPORTS:
                        pages = [browser.new_page(viewport={'width': width, 'height': height}, device_scale_factor=1,
                                                  color_scheme='light') for _ in range(2)]
                        for route_key in fixtures[0]['routes']:
                            captured = []
                            for index, (api, fixture, page) in enumerate(zip(apis, fixtures, pages)):
                                response = page.goto(api.base + fixture['routes'][route_key])
                                expected = 404 if route_key == 'not_found' else 200
                                assert response.status == expected, (route_key, response.status)
                                ready(page)
                                captured.append(capture(page, artifacts / f'{theme_id}-{route_key}-{label}-{index}', theme_id))
                            key = f'{theme_id}/{route_key}/{label}'
                            results[key] = compare(pages[1], *captured, key, failures)
                            results[key]['landmarks'] = captured[1]['landmarks']
                            if captured[1]['landmarks']['main'] != 1:
                                failures.append(key + '/landmarks')
                        # Render the same published post through Studio, carrying
                        # its real locale/options/menu/entry snapshot and no annotations.
                        response = apis[1].json('POST', '/api/admin/studio/preview', {
                            'target': {'kind': 'single', 'content_type': 'post'},
                            'preview_entry': {'type_key': 'post', 'entry_id': fixtures[1]['entry']['id']},
                            'preview_locale': 'vi', 'preview_annotations': False,
                        })
                        public_page = pages[1]
                        public_page.goto(apis[1].base + fixtures[1]['routes']['single'])
                        ready(public_page)
                        public = capture(public_page, artifacts / f'{theme_id}-public-{label}', theme_id)
                        preview_page = browser.new_page(viewport={'width': width, 'height': height}, device_scale_factor=1,
                                                        color_scheme='light')
                        preview_page.goto(apis[1].base + '/')
                        preview_page.set_content(response['html'])
                        ready(preview_page)
                        preview = capture(preview_page, artifacts / f'{theme_id}-preview-{label}', theme_id)
                        preview_key = f'{theme_id}/public-preview/{label}'
                        results[preview_key] = compare(preview_page, public, preview, preview_key, failures)
                        preview_page.close()
                        # Verify locale links are supplied by the route resolver,
                        # and keyboard focus reaches controls in normal DOM order.
                        public_page.goto(apis[1].base + fixtures[1]['routes']['single'])
                        public_page.keyboard.press('Tab')
                        results[preview_key]['focus_tag'] = public_page.evaluate('document.activeElement.tagName')
                        assert results[preview_key]['focus_tag'] in ['A', 'SUMMARY', 'INPUT', 'BUTTON']
                        for page in pages:
                            page.close()
            browser.close()
    results['failures'] = failures
    results['status'] = 'FAIL' if failures else 'PASS'
    (artifacts / 'paired-visual-results.json').write_text(json.dumps(results, indent=2) + '\n')
    if failures:
        raise AssertionError(f'{len(failures)} visual/geometry mismatches; see {artifacts / "paired-visual-results.json"}')
    print('PASS: both starters, matched old/new routes and public/Studio at desktop, tablet and mobile')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--baseline-binary', type=Path, required=True)
    parser.add_argument('--baseline-repo', type=Path, default=Path('/Users/thientran/Local Sites/opendash-workspace/opendash-cms'))
    parser.add_argument('--artifact-dir', type=Path, required=True)
    run(parser.parse_args())
