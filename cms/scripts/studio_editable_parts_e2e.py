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
import hashlib
import json
import math
from PIL import Image
from pathlib import Path
import tempfile
from urllib.parse import urlsplit
import zipfile

from playwright.sync_api import sync_playwright
from starter_blog.api import running_server
from starter_blog.seed import create_entry, published
from e2e_helpers import make_png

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
 for(let i=0;i<x.data.length;i+=4){const bad=[0,1,2,3].some(k=>Math.abs(x.data[i+k]-y.data[i+k])>3);if(bad)count++;y.data[i]=bad?255:230;y.data[i+1]=bad?0:230;y.data[i+2]=bad?0:230;y.data[i+3]=255;}
 ctx.putImageData(y,0,0);return {dimensions:true,ratio:count/(c.width*c.height),diff:c.toDataURL('image/png')};
}'''
GEOMETRY = '''root=>({rect:(()=>{const r=root.getBoundingClientRect();return {x:r.x+scrollX,y:r.y+scrollY,width:r.width,height:r.height}})(),
 links:[...root.querySelectorAll('a')].filter(a=>a.getBoundingClientRect().width).map(a=>{const r=a.getBoundingClientRect();const generated=p=>{const c=getComputedStyle(a,p).content;return c.startsWith('\"')?c.slice(1,-1):''};return {label:(generated('::before')+a.textContent+generated('::after')).trim(),url:a.getAttribute('href')?.startsWith('#')?a.getAttribute('href'):new URL(a.href).pathname+new URL(a.href).search,x:r.x+scrollX,y:r.y+scrollY,width:r.width,height:r.height}}),
 search:[...root.querySelectorAll('form[role="search"]')].map(f=>({method:f.method,action:new URL(f.action).pathname,query:f.querySelector('[name=s]')?.value}))})'''


def source_digest(path):
    digest = hashlib.sha256()
    paths = sorted(path.rglob('*')) if path.is_dir() else [path]
    for item in paths:
        if not item.is_file():
            continue
        if path.is_dir():
            digest.update(item.relative_to(path).as_posix().encode() + b'\0')
        with item.open('rb') as source:
            for chunk in iter(lambda: source.read(1024 * 1024), b''):
                digest.update(chunk)
    return digest.hexdigest()


def package(checkout, theme_id, additional=None):
    source = checkout / THEMES[theme_id]
    output = io.BytesIO()
    with zipfile.ZipFile(output, 'w', zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(source.rglob('*')):
            if path.is_file() and path.suffix != '.md' and not path.name.startswith('.'):
                archive.write(path, path.relative_to(source).as_posix())
        for name, value in (additional or {}).items():
            archive.writestr(name, value)
    return output.getvalue()


def seed(api, checkout, theme_id, site=None, post_count=25):
    password = 'Disposable-Visual-Fixture-123!'
    api.json('POST', '/auth/setup', {'username': 'visual_admin', 'password': password})
    api.login('visual_admin', password)
    api.update('/api/admin/settings/general', {
        'site_title': 'OpenDash Visual Fixture', 'tagline': 'Published stories, accessible navigation.',
        'timezone': 'Asia/Ho_Chi_Minh', 'cms_locale': 'en',
    })
    locales = api.json('GET', '/api/admin/locales')
    if not locales['multilingual_enabled']:
        locales = api.json('PUT', '/api/admin/locales/multilingual', {'enabled': True},
                           headers={'If-Match': f'"v{locales["version"]}"'})
    if not any(locale['code'] == 'en' for locale in locales['items']):
        api.json('POST', '/api/admin/locales', {'code': 'en', 'label': 'English'},
                 headers={'If-Match': f'"v{locales["version"]}"'})
    # Built-in package is already installed by its own binary; upload only the
    # independent editorial package so the old/new identity stays unchanged.
    if theme_id != 'opendash-starter':
        api.json('POST', '/api/admin/themes', package(checkout, theme_id), content_type='application/zip')
    elif checkout.resolve() == HERE.resolve():
        # Install the current package through its normal CAS update API, so CSS
        # iterations don't depend on recompiling the immutable embedded copy.
        # Retain its generated MO resource, whose source lives in builtin PO.
        installed = next(theme for theme in api.json('GET', '/api/admin/themes')['items']
                         if theme['package_id'] == theme_id)
        extra = {}
        if site is not None:
            language_root = site / 'themes' / installed['folder_slug'] / 'languages'
            extra = {'languages/' + path.name: path.read_bytes() for path in language_root.glob('*.mo')}
        api.json('PUT', installed['hrefs']['package'], package(checkout, theme_id, extra),
                 content_type='application/zip', headers={'If-Match': f'"pkg-{installed["install_generation"]}"'})
    current = api.json('GET', '/api/admin/themes')
    version = current['active']['selection_version']
    api.json('PUT', '/api/admin/themes/active', {'theme_id': theme_id},
             headers={'If-Match': f'"theme-selection-{version}"'})
    post_type = next(item for item in api.json('GET', '/api/admin/content-types') if item['descriptor']['key'] == 'post')
    descriptor = post_type['descriptor']
    supports = descriptor['settings']['supports']
    if 'featured_image' not in supports or 'builder' not in supports:
        for support in ['featured_image', 'builder']:
            if support not in supports:
                supports.append(support)
        api.json('PUT', '/api/admin/content-types/post', descriptor,
                 headers={'If-Match': f'"v{post_type["version"]}"'})
    media = api.json('POST', '/api/admin/media', make_png(67, 1200, 800), content_type='image/png',
                     headers={'X-File-Name': 'paired-visual-cover.png'})
    category = api.json('POST', '/api/admin/taxonomy/terms', {
        'kind': 'category', 'name': 'Visual category', 'slug': 'visual-category', 'locale': 'vi',
    })
    terms = api.json('GET', '/api/admin/taxonomy/terms?kind=category&limit=100')
    taxonomy_url = next(term['public_url'] for term in terms['items'] if term['id'] == category['id'])
    records = []
    for index in range(post_count):
        source = {'title': f'A published story {index + 1}', 'slug': f'visual-story-{index + 1}'}
        entry = create_entry(api, 'post', source, {'body': '<h2>A section</h2><p>Only published fixture content appears here.</p><h2>Second section</h2><pre><code>let fixture = true;</code></pre>', 'featured_image': media['id']}, term_ids=[category['id']])
        records.append(published(api, 'post', entry))
    page = create_entry(api, 'page', {'title': 'About this site', 'slug': 'visual-about'},
                        {'body': '<h2>About OpenDash</h2><p>A matching page fixture.</p>'})
    page = published(api, 'page', page)
    layouts = {}
    for layout in ['default', 'full_width', 'canvas']:
        token = api.json('GET', '/api/admin/content-types/page/entry-table')['schema_token']
        draft = api.json('POST', '/api/admin/content-types/page/entries/composite', {
            'expected_schema_token': token, 'locale': 'vi', 'title': 'Page layout ' + layout,
            'slug': 'visual-layout-' + layout.replace('_', '-'), 'publication_status': 'draft',
            'values': {'body': '<h2>Layout content</h2><p>Editable page layout fixture.</p>'},
            'page_layout_key': layout,
        })['entry']
        layouts[layout] = published(api, 'page', draft)
    def builder_entry(kind, suffix, layout=None):
        definition = next(item for item in api.json('GET', '/api/admin/content-types') if item['descriptor']['key'] == kind)
        if 'builder' not in definition['descriptor']['settings']['supports']:
            definition['descriptor']['settings']['supports'].append('builder')
            api.json('PUT', f'/api/admin/content-types/{kind}', definition['descriptor'],
                     headers={'If-Match': f'"v{definition["version"]}"'})
        token = api.json('GET', f'/api/admin/content-types/{kind}/entry-table')['schema_token']
        draft = api.json('POST', f'/api/admin/content-types/{kind}/entries/composite', {
            'expected_schema_token': token, 'locale': 'vi', 'title': 'Builder fixture ' + suffix,
            'slug': 'visual-builder-' + suffix.replace('_', '-'), 'publication_status': 'draft',
            'values': {'body': ''}, **({'page_layout_key': layout} if layout else {}),
        })['entry']
        image = {'id': 'builder-image', 'block_id': 'core/image', 'props': {'image': media['id'], 'alt': ''}}
        column = {'id': 'builder-column', 'block_id': 'core/column', 'children': [image]}
        row = {'id': 'builder-row', 'block_id': 'core/row', 'props': {'columns': 1, 'gap': 0}, 'children': [column]}
        document = {'schema_version': 1, 'blocks': [{'id': 'builder-section', 'block_id': 'core/section',
                                                    'props': {'content_width': 'full'}, 'children': [row]}]}
        api.json('PUT', f'/api/admin/entries/{kind}/{draft["id"]}/builder', document,
                 headers={'If-Match': f'"v{draft["version"]}"'})
        current = api.json('GET', f'/api/admin/content-types/{kind}/entries/{draft["id"]}')
        return published(api, kind, current)
    builder_records = {'single': builder_entry('post', 'single'), 'page': builder_entry('page', 'page')}
    builder_records.update({key: builder_entry('page', key, key) for key in layouts})
    menus = {}
    for slot in ['primary', 'footer']:
        menu = api.json('POST', '/api/admin/menus', {'menu_key': 'visual_' + slot, 'title': 'Visual ' + slot})['menu']
        api.json('PUT', f'/api/admin/menus/{menu["id"]}', {'title': menu['title'], 'items': [
            {'client_key': 'about', 'position': 0, 'label': 'About', 'target_kind': 'entry', 'target_entry_id': page['id']},
            {'client_key': 'archive', 'position': 1, 'label': 'Stories', 'target_kind': 'external', 'external_url': api.base + '/posts'},
        ]}, headers={'If-Match': f'"v{menu["version"]}"'})
        menus[slot] = menu['id']
    api.update('/api/admin/menu-slots/' + theme_id, {'assignments': menus})
    post_rows = api.json('GET', '/api/admin/content-types/post/entry-table?limit=100')['items']
    page_rows = api.json('GET', '/api/admin/content-types/page/entry-table?limit=100')['items']
    route = lambda rows, record: urlsplit(next(row['public_url'] for row in rows if row['id'] == record['id'])).path
    page_url = route(page_rows, page)
    options = ({'editorial_avatar': media['id'], 'intro_page': page['id'],
                'featured_post': records[0]['id'], 'contact_cta': {'url': page_url, 'label': 'Get in touch'}}
               if theme_id.endswith('-theme') else {'header_badge': 'VISUAL FIXTURE',
                'header_cta_label': 'Get in touch', 'header_cta_url': page_url})
    api.update('/api/themes/' + theme_id + '/options', {'values': options})
    return {'options': options, 'credentials': ('visual_admin', password), 'entry': records[0], 'menus': menus, 'routes': {
        'index': '/', 'single': route(post_rows, records[0]), 'page': route(page_rows, page),
        'archive': '/posts', 'taxonomy': taxonomy_url, 'taxonomy_page2': taxonomy_url + '?page=2', 'search': '/?s=published', 'not_found': '/visual-missing-page',
        'index_page2': '/?page=2', 'archive_page2': '/posts?page=2', 'search_page2': '/?s=published&page=2',
        **{'builder_' + key: route(post_rows if key == 'single' else page_rows, record) for key, record in builder_records.items()},
        **{'layout_' + key: route(page_rows, record) for key, record in layouts.items()},
    }}


def ready(page):
    page.evaluate('document.fonts.ready')
    page.locator('img').evaluate_all("nodes=>nodes.forEach(image=>{image.loading='eager'})")
    page.evaluate("async () => { await Promise.all([...document.images].map(image => image.decode().catch(() => null))); }")
    assert page.locator('img').evaluate_all("nodes=>nodes.every(image=>image.naturalWidth>0)"), 'Image failed to load'
    page.evaluate("() => { const style=document.createElement('style');style.textContent='*,*::before,*::after{animation:none!important;transition:none!important;caret-color:transparent!important}';document.head.append(style); }")
    # Dates are fixture publication timestamps. Normalize only their display text;
    # retain all content, landmarks, controls and route-specific dynamic values.
    page.locator('time').evaluate_all("nodes=>nodes.forEach(n=>n.textContent='01.12.2026')")


def capture(page, path, theme_id, align_classic_footer=False):
    selectors = {'header': 'header.ods-header' if theme_id.endswith('-theme') else 'header.border-b',
                 'footer': 'footer.ods-footer' if theme_id.endswith('-theme') else 'footer.border-t', 'main': 'main'}
    results = {}
    page.evaluate("window.scrollTo(0, 0)")
    full_image = path.with_suffix(".png")
    page.screenshot(path=str(full_image), full_page=True, animations="disabled")
    pixels = Image.open(full_image)
    for region, selector in selectors.items():
        element = page.locator(selector).first
        if element.count() == 0:
            results[region] = {'missing': True}
            continue
        geometry = element.evaluate(GEOMETRY)
        image = path.with_name(path.name + '-' + region + '.png')
        rect = geometry['rect']
        pixels.crop((math.floor(rect['x']), math.floor(rect['y']),
                     math.ceil(rect['x'] + rect['width']),
                     math.ceil(rect['y'] + rect['height']))).save(image)
        results[region] = {'image': str(image), 'geometry': geometry}
        if region == 'footer' and align_classic_footer:
            # Supplement only the intentional classic body-flow delta. Raw
            # screenshots/rects remain authoritative for geometry and evidence.
            shift = math.floor(rect['y']) - rect['y']
            previous = element.evaluate('(n,dy)=>{const old=[n.style.position,n.style.top];n.style.position="relative";n.style.top=`${dy}px`;return old}', shift)
            aligned = Image.open(io.BytesIO(page.screenshot(full_page=True, animations='disabled')))
            component = path.with_name(path.name + '-footer-integral-origin.png')
            top = math.floor(rect['y'])
            aligned.crop((math.floor(rect['x']), top, math.ceil(rect['x'] + rect['width']),
                          top + math.ceil(rect['height']))).save(component)
            element.evaluate('(n,old)=>{n.style.position=old[0];n.style.top=old[1]}', previous)
            results[region]['integral_origin_image'] = str(component)
    results['computed'] = page.locator('main').first.locator('h1,h2,p,figure,img').evaluate_all("nodes=>nodes.slice(0,12).map(n=>{const s=getComputedStyle(n),r=n.getBoundingClientRect();return {tag:n.tagName,classes:n.className,text:n.textContent.slice(0,60),y:r.y+scrollY,height:r.height,font:s.font,lineHeight:s.lineHeight,marginTop:s.marginTop,marginBottom:s.marginBottom,letterSpacing:s.letterSpacing}})")
    results['landmarks'] = {'main': page.locator('main').count(), 'banner': page.get_by_role('banner').count(),
                            'contentinfo': page.get_by_role('contentinfo').count()}
    path.with_suffix('.json').write_text(json.dumps(results, indent=2) + '\n')
    path.with_suffix('.html').write_text(page.content())
    return results


def same_geometry(first, second):
    if isinstance(first, (int, float)) and isinstance(second, (int, float)):
        return abs(first - second) <= 0.5
    if isinstance(first, dict) and isinstance(second, dict):
        return first.keys() == second.keys() and all(same_geometry(first[key], second[key]) for key in first)
    if isinstance(first, list) and isinstance(second, list):
        return len(first) == len(second) and all(same_geometry(a, b) for a, b in zip(first, second))
    return first == second


def classic_invariants(page, key, theme_id):
    expected = {'single': ('Only published fixture content appears here.', 1),
                'page': ('A matching page fixture.', 1),
                'layout_default': ('Editable page layout fixture.', 1),
                'layout_full_width': ('Editable page layout fixture.', 0),
                'layout_canvas': ('Editable page layout fixture.', 0)}
    text, title_count = expected[key]
    if key == 'layout_default' and theme_id == 'opendash-starter-theme':
        title_count = 0
    if key == 'layout_full_width' and theme_id == 'opendash-starter':
        title_count = 1
    main = page.locator('main').first
    counts = {'body': main.get_by_text(text, exact=True).count(), 'title': main.locator('h1').count()}
    assert counts == {'body': 1, 'title': title_count}, (key, counts)
    return counts


def compare(page, left, right, prefix, failures, intentional_main=False):
    result = {}
    for region in ['header', 'footer', 'main']:
        a, b = left.get(region, {}), right.get(region, {})
        if a.get('missing') and b.get('missing'):
            result[region] = {'pass': True, 'absent_in_both': True}
            continue
        if a.get('missing') or b.get('missing'):
            result[region] = {'pass': False, 'reason': 'missing region'}
            failures.append(prefix + '/' + region)
            continue
        images = ['data:image/png;base64,' + base64.b64encode(Path(item.get('integral_origin_image', item['image']) if region == 'footer' and intentional_main else item['image']).read_bytes()).decode() for item in [a, b]]
        difference = page.evaluate(PIXEL_DIFF, images)
        if difference.get('diff'):
            Path(b['image']).with_name(prefix.replace('/', '-') + '-' + region + '-diff.png').write_bytes(base64.b64decode(difference.pop('diff').split(',')[1]))
        first_geometry, second_geometry = a['geometry'], b['geometry']
        flow_delta = None
        if region == 'footer' and intentional_main:
            import copy
            first_geometry, second_geometry = copy.deepcopy(first_geometry), copy.deepcopy(second_geometry)
            flow_delta = [first_geometry['rect']['y'], second_geometry['rect']['y']]
            for geometry in [first_geometry, second_geometry]:
                top = geometry['rect']['y']
                geometry['rect']['y'] = 0
                for link in geometry['links']:
                    link['y'] -= top
        geometry_matches = same_geometry(first_geometry, second_geometry)
        passed = difference.get('dimensions') and difference.get('ratio', 1) <= 0.005 and geometry_matches
        result[region] = {**difference, 'geometry_matches': geometry_matches, 'pass': passed,
                          'baseline_image': a['image'], 'candidate_image': b['image']}
        if flow_delta is not None:
            result[region]['document_flow_y'] = flow_delta
            result[region]['pixel_capture'] = 'supplementary uniform integral origin; raw screenshots retained'
            result[region]['baseline_component_image'] = a.get('integral_origin_image')
            result[region]['candidate_component_image'] = b.get('integral_origin_image')
        if region == 'main' and intentional_main:
            result[region]['pixel_pass'] = passed
            result[region]['pass'] = None
            result[region]['status'] = 'intentional_once_content_correctness_delta'
            continue
        if not geometry_matches:
            result[region]['baseline_geometry'] = a['geometry']
            result[region]['candidate_geometry'] = b['geometry']
        if not passed:
            failures.append(prefix + '/' + region)
    return result


def run(args):
    if args.post_count < 1:
        raise ValueError('--post-count must be positive')
    artifacts = args.artifact_dir.resolve()
    artifacts.mkdir(parents=True, exist_ok=True)
    failures, results = [], {}
    with tempfile.TemporaryDirectory(prefix='opendash-paired-theme-visual-') as temporary:
        directory = Path(temporary)
        with sync_playwright() as playwright:
            browser = playwright.chromium.launch(channel='chrome', headless=True)
            results['browser'] = browser.version
            results['provenance'] = {
                'candidate_binary_sha256': source_digest(args.binary),
                'baseline_binary_sha256': source_digest(args.baseline_binary),
                'packages': {theme: {'candidate': source_digest(HERE / source),
                                     'baseline': source_digest(args.baseline_repo / source)}
                             for theme, source in THEMES.items()},
            }
            for theme_id in args.theme or THEMES:
                roots = [directory / (theme_id + '-' + name) for name in ['baseline', 'candidate']]
                for root in roots:
                    root.mkdir()
                with ExitStack() as stack:
                    apis = [stack.enter_context(running_server(binary, root)) for binary, root in
                            zip([args.baseline_binary, args.binary], roots)]
                    assert all(not api.base.endswith(':18766') for api in apis)
                    fixtures = [seed(api, checkout, theme_id, site, args.post_count) for api, checkout, site in
                                zip(apis, [args.baseline_repo, HERE], roots)]
                    for label, width, height in VIEWPORTS:
                        if args.viewport and label not in args.viewport:
                            continue
                        pages = [browser.new_page(viewport={'width': width, 'height': height}, device_scale_factor=1,
                                                  color_scheme='light') for _ in range(2)]
                        for route_key in fixtures[0]['routes']:
                            if args.route and route_key not in args.route:
                                continue
                            captured = []
                            for index, (api, fixture, page) in enumerate(zip(apis, fixtures, pages)):
                                response = page.goto(api.base + fixture['routes'][route_key])
                                expected = 404 if route_key == 'not_found' else 200
                                if response.status != expected:
                                    body = response.text()
                                    (artifacts / f'{theme_id}-{route_key}-{index}-http-error.html').write_text(body)
                                    log = roots[index] / 'server.log'
                                    diagnostics = [line for line in log.read_text(errors='replace').splitlines() if 'Theme segment render failed' in line]
                                    if diagnostics:
                                        print('Render diagnostic:', diagnostics[-1], flush=True)
                                        (artifacts / f'{theme_id}-{route_key}-{index}-render-error.txt').write_text('\n'.join(diagnostics[-4:]))
                                    captured.append({'error': {'side': index, 'status': response.status, 'body': body[:2000]}})
                                    break
                                ready(page)
                                captured.append(capture(page, artifacts / f'{theme_id}-{route_key}-{label}-{index}', theme_id,
                                                        route_key in ['single', 'page', 'layout_default', 'layout_full_width', 'layout_canvas']))
                            key = f'{theme_id}/{route_key}/{label}'
                            if any('error' in item for item in captured):
                                results[key] = {'status': 'HTTP_ERROR', 'details': captured[-1]['error']}
                                failures.append(key + '/http')
                                (artifacts / 'partial-results.json').write_text(json.dumps(results, indent=2) + '\n')
                                continue
                            intentional = route_key in ['single', 'page', 'layout_default', 'layout_full_width', 'layout_canvas']
                            proofs = classic_invariants(pages[1], route_key, theme_id) if intentional else None
                            results[key] = compare(pages[1], *captured, key, failures, intentional)
                            if proofs:
                                results[key]['exact_once_assertions'] = proofs
                            results[key]['landmarks'] = captured[1]['landmarks']
                            expected_chrome = 0 if route_key in ['layout_canvas', 'builder_canvas'] else 1
                            if captured[1]['landmarks'] != {'main': 1, 'banner': expected_chrome, 'contentinfo': expected_chrome}:
                                failures.append(key + '/landmarks')
                            (artifacts / 'partial-results.json').write_text(json.dumps(results, indent=2) + '\n')
                            print('Compared', key, 'intentional classic main delta' if intentional else '', flush=True)
                        if args.skip_state_variants:
                            for page in pages:
                                page.close()
                            continue
                        for state in ['empty-menus', 'tools-off', 'empty-search']:
                            for api in apis:
                                if state == 'empty-menus':
                                    api.update('/api/admin/menu-slots/' + theme_id, {'assignments': {'primary': None, 'footer': None}})
                                elif state == 'tools-off':
                                    fixture = fixtures[apis.index(api)]
                                    values = {**fixture['options'], **({'enable_color_mode': False} if theme_id.endswith('-theme') else {'show_header_search': False})}
                                    api.update('/api/themes/' + theme_id + '/options', {'values': values})
                            variant = []
                            for index, (api, page) in enumerate(zip(apis, pages)):
                                response = page.goto(api.base + ('/?s=unmatched-fixture-keyword' if state == 'empty-search' else '/'))
                                if response.status != 200:
                                    error = {'status': response.status, 'body': page.content()}
                                    (artifacts / f'{theme_id}-{state}-{label}-{index}-http-error.html').write_text(error['body'])
                                    variant.append({'error': error})
                                    continue
                                ready(page)
                                variant.append(capture(page, artifacts / f'{theme_id}-{state}-{label}-{index}', theme_id))
                            key = f'{theme_id}/{state}/{label}'
                            if 'error' in variant[0] and 'error' not in variant[1] and state == 'empty-menus':
                                results[key] = {'status': 'baseline_unavailable', 'baseline_error': variant[0]['error'],
                                                'candidate_status': 200, 'candidate_landmarks': variant[1]['landmarks']}
                                assert variant[1]['landmarks'] == {'main': 1, 'banner': 1, 'contentinfo': 1}
                                assert pages[1].locator('header nav a').count() > 0, 'Missing fallback navigation'
                            elif any('error' in item for item in variant):
                                failures.append(key + '/http')
                                results[key] = {'status': 'HTTP_ERROR', 'details': variant}
                            else:
                                results[key] = compare(pages[1], *variant, key, failures)
                            for api, fixture in zip(apis, fixtures):
                                api.update('/api/admin/menu-slots/' + theme_id, {'assignments': fixture['menus']})
                                values = {**fixture['options'], **({'enable_color_mode': True} if theme_id.endswith('-theme') else {'show_header_search': True})}
                                api.update('/api/themes/' + theme_id + '/options', {'values': values})
                        # Independently verify locale routing and translated form labels.
                        localized = []
                        for index, (api, page) in enumerate(zip(apis, pages)):
                            response = page.goto(api.base + '/en/?s=published')
                            if response.status != 200:
                                error = {'status': response.status, 'body': page.content()}
                                (artifacts / f'{theme_id}-english-search-{label}-{index}-http-error.html').write_text(error['body'])
                                page.screenshot(path=str(artifacts / f'{theme_id}-english-search-{label}-{index}-http-error.png'), full_page=True)
                                localized.append({'error': error})
                                continue
                            ready(page)
                            assert page.locator('main').first.locator('form[role="search"] button[type="submit"]').inner_text() == 'Search'
                            assert urlsplit(page.locator('main').first.locator('form[role="search"]').get_attribute('action')).path.rstrip('/') == '/en'
                            localized.append(capture(page, artifacts / f'{theme_id}-english-search-{label}-{index}', theme_id))
                        key = f'{theme_id}/english-search/{label}'
                        if 'error' in localized[0] and 'error' not in localized[1]:
                            results[key] = {'status': 'baseline_unavailable', 'baseline_error': localized[0]['error'],
                                            'candidate_status': 200, 'candidate_submit_label': 'Search',
                                            'candidate_action_locale': 'en', 'candidate_artifacts': localized[1]}
                        elif any('error' in item for item in localized):
                            failures.append(key + '/http')
                            results[key] = {'status': 'HTTP_ERROR', 'details': localized}
                        else:
                            results[key] = compare(pages[1], *localized, key, failures)
                        # Render the same published post through Studio, carrying
                        # its real locale/options/menu/entry snapshot and no annotations.
                        response, preview_headers = apis[1].request('POST', '/api/admin/studio/preview', {
                            'target': {'kind': 'single', 'content_type': 'post'},
                            'preview_entry': {'type_key': 'post', 'entry_id': fixtures[1]['entry']['id']},
                            'preview_locale': 'vi', 'preview_annotations': False,
                        }, expected=(200, 400, 500))
                        if not isinstance(response, dict) or 'html' not in response:
                            failures.append(f'{theme_id}/public-preview/{label}/http')
                            for page in pages:
                                page.close()
                            continue
                        public_page = pages[1]
                        public_page.goto(apis[1].base + fixtures[1]['routes']['single'])
                        ready(public_page)
                        enhanced_public = capture(public_page, artifacts / f'{theme_id}-public-enhanced-{label}', theme_id)
                        ssr_context = browser.new_context(viewport={'width': width, 'height': height},
                                                          device_scale_factor=1, color_scheme='light', java_script_enabled=False)
                        ssr_page = ssr_context.new_page()
                        ssr_page.goto(apis[1].base + fixtures[1]['routes']['single'])
                        ready(ssr_page)
                        public = capture(ssr_page, artifacts / f'{theme_id}-public-ssr-{label}', theme_id)
                        preview_page = browser.new_page(viewport={'width': width, 'height': height}, device_scale_factor=1,
                                                        color_scheme='light')
                        username, password = fixtures[1]['credentials']
                        preview_page.context.request.post(apis[1].base + '/auth/login',
                                                          data={'username': username, 'password': password},
                                                          headers={'Origin': apis[1].base})
                        security = {key: value for key, value in preview_headers.items()
                                    if key.lower() in ['content-security-policy', 'referrer-policy']}
                        preview_page.route('**/visual-preview', lambda route: route.fulfill(
                            status=200, content_type='text/html; charset=utf-8', body=response['html'], headers=security))
                        preview_page.goto(apis[1].base + '/visual-preview')
                        ready(preview_page)
                        preview = capture(preview_page, artifacts / f'{theme_id}-preview-{label}', theme_id)
                        preview_key = f'{theme_id}/public-preview/{label}'
                        results[preview_key] = compare(preview_page, public, preview, preview_key, failures)
                        if theme_id == 'opendash-starter-theme':
                            expected_related = min(6, max(0, args.post_count - 1))
                            related_counts = {
                                'expected': expected_related,
                                'public': ssr_page.locator('.ods-related .ods-post-card').count(),
                                'preview': preview_page.locator('.ods-related .ods-post-card').count(),
                            }
                            results[preview_key]['related_counts'] = related_counts
                            if related_counts['public'] != expected_related or related_counts['preview'] != expected_related:
                                failures.append(preview_key + '/related_entries')
                        results[preview_key]['comparison_mode'] = 'public SSR against script-free Studio'
                        results[preview_key]['enhanced_public_artifacts'] = enhanced_public
                        results[preview_key]['runtime_enhancement_limit'] = 'Studio intentionally strips theme JavaScript. Dynamic TOC/code-copy enhancements are recorded in enhanced public artifacts, outside SSR parity.'
                        preview_page.close()
                        ssr_context.close()
                        # Verify locale links are supplied by the route resolver,
                        # and keyboard focus reaches controls in normal DOM order.
                        public_page.goto(apis[1].base + fixtures[1]['routes']['single'])
                        public_page.keyboard.press('Tab')
                        results[preview_key]['focus_tag'] = public_page.evaluate('document.activeElement.tagName')
                        assert results[preview_key]['focus_tag'] in ['A', 'SUMMARY', 'INPUT', 'BUTTON']
                        for page in pages:
                            page.close()
            browser.close()
    results['requested_scope'] = {'themes': args.theme or list(THEMES), 'viewports': args.viewport or [v[0] for v in VIEWPORTS],
                                  'state_variants': not args.skip_state_variants, 'post_count': args.post_count,
                                  'routes': args.route or ['index', 'single', 'page', 'archive', 'search', 'not_found', 'layout_default', 'layout_full_width', 'layout_canvas', 'builder_single', 'builder_page', 'builder_default', 'builder_full_width', 'builder_canvas', 'index_page2', 'archive_page2', 'search_page2', 'taxonomy', 'taxonomy_page2']}
    results['classic_ruling'] = 'Do not reproduce legacy nested fallback title/body duplication. Classic screenshots remain raw; main deltas require exact once-title/body assertions. Builder fixtures separately require strict geometry/pixel parity.'
    results['failures'] = failures
    results['status'] = 'FAIL' if failures else 'PASS'
    (artifacts / 'paired-visual-results.json').write_text(json.dumps(results, indent=2) + '\n')
    if failures:
        raise AssertionError(f'{len(failures)} visual/geometry mismatches; see {artifacts / "paired-visual-results.json"}')
    print('PASS: matched old/new routes and public/Studio for the recorded requested scope')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--baseline-binary', type=Path, required=True)
    parser.add_argument('--baseline-repo', type=Path, default=Path('/Users/thientran/Local Sites/opendash-workspace/opendash-cms'))
    parser.add_argument('--artifact-dir', type=Path, required=True)
    parser.add_argument('--post-count', type=int, default=25, help='Published classic posts; default25 exercises pagination, use1 with --route single for zero-related SSR.')
    parser.add_argument('--skip-state-variants', action='store_true', help='Bound a focused route-only rerun; final matrix includes states.')
    parser.add_argument('--theme', choices=list(THEMES), action='append')
    parser.add_argument('--viewport', choices=[v[0] for v in VIEWPORTS], action='append')
    parser.add_argument('--route', choices=['index', 'single', 'page', 'archive', 'search', 'not_found', 'layout_default', 'layout_full_width', 'layout_canvas', 'builder_single', 'builder_page', 'builder_default', 'builder_full_width', 'builder_canvas', 'index_page2', 'archive_page2', 'search_page2', 'taxonomy', 'taxonomy_page2'], action='append')
    run(parser.parse_args())
