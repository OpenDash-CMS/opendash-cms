"""Exercise the production React block inspector in Chrome with isolated catalog and entry fixtures."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import json
from pathlib import Path
import socket
import secrets
import tempfile
from e2e_helpers import launch_server, stop_server
import subprocess
from time import monotonic, sleep
from urllib.request import urlopen

from playwright.sync_api import sync_playwright, expect

ADMIN = Path(__file__).resolve().parents[3] / 'admin'


def compare_host(pw, binary, browser):
    """Check the real Studio capability list without using any existing site or credentials."""
    fixture, matrix = json.loads(subprocess.check_output(['node', '--input-type=module', '-e',
        "import {fixture,matrix} from './scripts/field-control-matrix.mjs'; console.log(JSON.stringify([fixture,matrix]))"], cwd=ADMIN))
    with tempfile.TemporaryDirectory(prefix='opendash-controls-') as tmp:
        site = Path(tmp).resolve()
        server, base = launch_server(binary, site)
        try:
            ctx = pw.request.new_context()
            try:
                password = secrets.token_urlsafe(32) + 'Aa1!'
                setup = ctx.post(base + '/auth/setup', headers={'Origin': base},
                    data={'username':'admin', 'password':password})
                assert setup.status == 201, setup.status
                command = [binary, '--site', site, 'token', 'create', '--name', 'matrix', '--user', 'admin',
                           '--preset', 'custom', '--scopes', 'site:read,mcp:access', '--expires-days', '1', '--json']
                token = json.loads(subprocess.check_output(command))['token']
                listing = ctx.get(base + '/api/v1/field-types', headers={'Authorization': 'Bearer ' + token})
                assert listing.status == 200, listing.status
                from remote_website_builder_e2e import mcp_call
                data = listing.json()
                remote = browser.new_context()
                try:
                    assert mcp_call(remote, base, token, 'list_field_types', {}) == (False, data)
                finally:
                    remote.close()
                studio = {c['type'] for c in matrix}
                owner = set('text textarea number range boolean select radio_buttons checkbox email url media secret group tab accordion message'.split())
                capabilities = dict(studio_block=studio, options=studio, owner_settings=owner,
                                    content=studio-{'spacing'}, term=studio-{'spacing'})
                assert {c for item in data['items'] for c in item['contexts']} == set(capabilities)
                for context, expected in capabilities.items():
                    actual = [item['id'] for item in data['items'] if context in item['contexts']]
                    assert sorted(actual) == sorted(expected), (context, actual, expected)
                print('PASS REST and MCP capabilities for five contexts')
                from field_controls_persistence import check_persistence
                check_persistence(browser, base, password, fixture, matrix)
            finally:
                ctx.dispose()
        finally:
            stop_server(server)


def catalog():
    data = subprocess.check_output(['node', '--input-type=module', '-e',
        "import {fixture} from './scripts/field-control-matrix.mjs'; console.log(JSON.stringify(fixture))"], cwd=ADMIN)
    fixtures = {f['key']: f for f in json.loads(data)}
    fixtures['posts']['max_items'] = 13
    fields = [fixtures[key] for key in ['content', 'title', 'photos', 'posts', 'post',
                                        'devices', 'padding', 'color']]
    fields += [{'key': 'style_tab', 'label': 'Style', 'type': 'tab'}, fixtures['scale']]
    fields[1]['instructions'] = 'Trường văn bản có nhãn và hướng dẫn nhập liệu.'
    return {'items': [{'block_id':'core/section', 'owner_kind':'core', 'owner_id':'core',
            'status':'active', 'declaration_state':'declared', 'schema':{'id':'core/section',
            'schema_version':1, 'title':'Section', 'category':'layout', 'render':'core',
            'supports_children':True, 'fields':fields}}]}


def check(page, base, artifacts):
    rows = [{'id':i, 'title':f'Bộ trà {i}', 'type_key':'post', 'publication_status':'published',
             'locale':'vi', 'slug':str(i)} for i in range(1, 15)]
    blocks = catalog()
    def route_api(route):
        url = route.request.url
        result = blocks if '/builder/blocks' in url else rows if 'entries-resolve' in url else (
            {'items':rows} if 'entry-table' in url else {})
        if '/media/' in url and 'thumbnail' in url and 'three' not in url:
            route.fulfill(content_type='image/svg+xml',body='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 48"><rect width="64" height="48" fill="#dedad2"/><circle cx="30" cy="23" r="16" fill="#a65e3d"/></svg>')
            return
        if '/media' in url:
            result = {'items':[], 'total':0}
        if 'i18n' in url:
            result = dict(entries={}, context_entries={}, plural_entries={}, context_plural_entries={}, nplurals=2)
        route.fulfill(json=result)
    page.route(base + '/api/**', route_api)
    page.on('console',lambda m: print(m.text[:320]) if m.type=='error' else None)
    errors = []
    page.on('pageerror', lambda e: errors.append(str(e)))
    page.goto(base + '/scripts/field-control-harness.html')
    page.set_default_timeout(7000)
    test = page.get_by_test_id
    header = test('studio-inline-back-btn')
    expect(header).to_have_text('Section - Home hero', timeout=25000)
    assert page.get_by_role('tab').count() == 0
    assert test('unified-field-scale').count() == 1
    props = lambda: json.loads(page.locator('output').text_content())
    gallery = test('field-gallery-photos')
    scroll = page.locator('#scroll')
    for width in [240,251,281,307,319,320,333,433,559,560,723]:
        scroll.evaluate('(el,w)=>{el.style.width=w+"px";el.scrollTop=0}',width)
        assert gallery.evaluate('el=>el.scrollWidth<=el.clientWidth+1'), width
        tiles = gallery.locator('li')
        assert tiles.evaluate_all('''items=>{
            const rects=items.map(b=>b.getBoundingClientRect());
            const rows=new Map();
            for (const r of rects) rows.set(r.y, (rows.get(r.y)||0)+1);
            return [...rows.values()].join(',')==='3,3,1' && rects.every(r=>Math.abs(r.width-r.height)<1)
        }'''), width
        expect(gallery.get_by_role('button', name='Move down')).to_have_count(0)
        for btn in (tiles.first, tiles.last):
            remove = btn.get_by_role('button',name='Remove')
            remove.scroll_into_view_if_needed()
            assert remove.evaluate('''b=>{const r=b.getBoundingClientRect();
                return r.width>=28 && r.height>=28 && b.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2))
            }'''),width
    scroll.evaluate('el=>{el.style.width="307px";el.scrollTop=0}')
    gallery.screenshot(path=str(artifacts/'gallery.png'))
    # The coarse-pointer remove target must not cover the drag origin on small tiles.
    touch = page.context.browser.new_page(has_touch=True, viewport={'width': 390, 'height': 840})
    try:
        touch.route(base + '/api/**', route_api)
        touch.goto(base + '/scripts/field-control-harness.html')
        touch.locator('#scroll').evaluate('el=>el.style.width="240px"')
        handles = touch.get_by_test_id('field-gallery-photos').locator('[data-sort]')
        handles.first.scroll_into_view_if_needed()
        cdp = touch.context.new_cdp_session(touch)
        for event, index in [('touchStart', 0), ('touchMove', 4), ('touchEnd', None)]:
            points = []
            if index is not None:
                rect = handles.nth(index).bounding_box()
                points.append(dict(id=1, x=round(rect['x'] + rect['width']/2),
                                   y=round(rect['y'] + rect['height']/2)))
            cdp.send('Input.dispatchTouchEvent', dict(type=event, touchPoints=points))
        assert json.loads(touch.locator('output').text_content())['photos'] == [
            'two', 'three', 'four', 'five', 'one', 'six', 'seven']
    finally:
        touch.close()
    picker = gallery.get_by_role('button',name='Edit gallery')
    picker.click()
    expect(test('media-picker-dialog')).to_be_visible()
    page.keyboard.press('Escape')
    expect(picker).to_be_focused()
    original = ['one','two','three','four','five','six','seven']
    assert props()['photos']==original
    handles = gallery.locator('[data-sort]')
    handles.first.drag_to(handles.nth(4))
    assert props()['photos']==['two','three','four','five','one','six','seven']
    expect(handles.nth(4)).to_be_focused()
    handles.nth(4).press('Home')
    assert props()['photos']==original
    handles.first.press('ArrowDown')
    assert props()['photos']==['two','three','four','one','five','six','seven']
    handles.nth(3).press('ArrowUp')
    expect(handles.first).to_be_focused()
    assert props()['photos']==original
    for escape in (True,False):
        handles.first.hover()
        page.mouse.down()
        handles.nth(4).hover(force=True)
        if escape:
            page.keyboard.press('Escape')
        else:
            page.mouse.move(600,180)
        page.mouse.up()
        assert props()['photos']==original
    handles.last.drag_to(handles.first)
    assert props()['photos']==['seven',*original[:-1]]
    tiles.first.get_by_role('button',name='Remove').click()
    expect(handles.first).to_be_focused()
    assert props()['photos']==original[:-1]
    print('PASS gallery 3+3+1, cross-row drag, keyboard, cancellation and removal')
    multi = test('field-entry-ref-posts')
    trigger = multi.locator('button[aria-expanded]')
    expect(trigger).to_contain_text('12')
    trigger.click()
    expect(multi.locator('input')).to_be_focused()
    multi.locator('input').fill('trà')
    multi.locator('[data-result]').nth(12).wait_for()
    scroll.screenshot(path=str(artifacts/'dropdown.png'))
    multi.locator('[data-result]').nth(12).click()
    assert props()['posts'][-1] == 13
    expect(multi.locator('[data-result]').last).to_be_disabled()
    expect(multi.get_by_text('Selection limit reached.')).to_be_visible()
    multi.get_by_text('Selected (13)',exact=True).last.click()
    multi.get_by_role('button',name='Move down').first.click()
    assert props()['posts'][:2] == [2,1]
    scroll.screenshot(path=str(artifacts/'selected.png'))
    page.keyboard.press('Escape')
    expect(trigger).to_be_focused()
    scroll.evaluate('el=>el.style.width="240px"')
    trigger.click()
    expect(multi.locator('input')).to_be_focused()
    expect(multi.locator('[data-result]').last).to_be_disabled()
    assert multi.evaluate('''el => {
        const menu = el.querySelector('.od-entry-menu').getBoundingClientRect();
        const panel = el.closest('#scroll').getBoundingClientRect();
        return menu.left >= panel.left && menu.right <= panel.right+1 && menu.bottom <= panel.bottom+1;
    }''')
    multi.get_by_text('Selected (13)',exact=True).last.click()
    multi.get_by_role('button',name='Remove').last.click()
    assert props()['posts']==[2,1,*range(3,13)]
    expect(multi.locator('[data-remove-entry]').last).to_be_focused()
    page.keyboard.press('Escape')
    expect(trigger).to_be_focused()
    trigger.click()
    multi.locator('[data-manage-entries]').click()
    for _ in range(12):
        multi.locator('[data-remove-entry]').first.press('Enter')
    expect(multi.locator('[data-manage-entries]')).to_be_focused()
    assert props()['posts']==[]
    page.keyboard.press('Escape')
    expect(trigger).to_be_focused()
    trigger.click()
    page.mouse.click(450,100)
    expect(trigger).to_have_attribute('aria-expanded','false')
    single = test('field-entry-ref-post')
    single.locator('button[aria-expanded]').click()
    single.locator('[data-result]').first.wait_for()
    page.keyboard.press('ArrowDown')
    page.keyboard.press('Enter')
    assert props()['post']==1
    expect(single.locator('button[aria-expanded]')).to_have_attribute('aria-expanded','false')
    single.locator('button[aria-expanded]').click()
    single.locator('input').fill('khác')
    page.keyboard.press('Escape')
    assert props()['post']==1
    expect(single.locator('button[aria-expanded]')).to_be_focused()
    pad = test('unified-field-padding')
    before = props()['padding']
    for width in [240,251,281,307,319,320,333,433,559,560,723]:
        scroll.evaluate('(el,w)=>el.style.width=w+"px"',width)
        assert pad.evaluate('''el => {
          const buttons=Array.from(el.querySelectorAll('button'), b=>b.getBoundingClientRect());
          return el.scrollWidth <= el.clientWidth+1 && buttons.every((a,i)=>buttons.slice(i+1).every(b=>
            a.bottom<=b.top || b.bottom<=a.top || a.right<=b.left || b.right<=a.left))
        }'''),width
    scroll.evaluate('el=>el.style.width="307px"')
    pad.get_by_text('Presets',exact=True).click()
    assert props()['padding']==before
    pad.get_by_text('Reset Tablet and Mobile').click()
    page.get_by_role('button',name='Cancel',exact=True).click()
    assert props()['padding']==before
    page.get_by_text('mobile',exact=True).first.click()
    pad.get_by_text('Reset',exact=True).click()
    assert props()['padding']=={k:v for k,v in before.items() if k!='mobile'}
    expect(pad.locator('[data-source]')).to_have_attribute('data-source','tablet')
    pad.get_by_text('Custom px',exact=True).click()
    field = pad.locator('input').first
    field.fill('-')
    page.get_by_text('Save',exact=True).click()
    assert page.evaluate('window.saved===undefined')
    field.press('Control+s')
    assert page.evaluate('window.shortcut===undefined')
    field.dispatch_event('compositionstart')
    field.press('Control+s')
    assert page.evaluate('window.shortcut===undefined')
    field.fill('5')
    field.dispatch_event('compositionend')
    page.wait_for_function('window.shortcut?.padding?.mobile?.top === 5', timeout=5000)
    page.get_by_text('Save',exact=True).click()
    assert page.evaluate('!!window.saved.padding.mobile')
    color = test('field-color-color')
    color.locator('input[type=text]').fill('#badvalue')
    page.get_by_text('desktop',exact=True).click()
    expect(color.locator('input[type=text]')).to_have_value('#badvalue')
    previous = color.locator('input[type=text]').element_handle()
    page.evaluate('window.remount()')
    previous.wait_for_element_state('hidden')
    expect(color.locator('input[type=text]')).to_have_value('#badvalue')
    color.locator('input[type=text]').press('Escape')
    expect(color.locator('input[type=text]')).not_to_have_value('#badvalue')
    assert props()['color']=='#11335580'
    scroll.evaluate('el=>el.scrollTop=el.scrollHeight')
    assert abs(header.bounding_box()['y']-scroll.bounding_box()['y']) < 12
    scroll.screenshot(path=str(artifacts/'controls.png'))
    header.click()
    expect(page.get_by_role('treeitem',name='Section - Home hero')).to_be_focused()
    page.get_by_role('treeitem',name='Section - Home hero').dblclick()
    toggle = test('field-accordion-devices').locator('button[aria-expanded]').first
    toggle.click()
    expect(toggle).to_have_attribute('aria-expanded','false')
    page.get_by_text('tablet',exact=True).click()
    expect(toggle).to_have_attribute('aria-expanded','false')
    header.click()
    page.get_by_role('treeitem',name='Section - Home hero').dblclick()
    expect(toggle).to_have_attribute('aria-expanded','false')
    page.goto(base + '/scripts/field-control-harness.html?admin')
    expect(page.get_by_role('tab')).to_have_count(2)
    title = test('unified-field-title')
    expect(title.locator('input')).to_be_disabled()
    expect(title.locator('input')).to_have_accessible_description('Read me Required')
    for width in [240, 320, 559, 560, 723]:
        page.locator('#admin').evaluate('(el,w)=>el.style.width=w+"px"',width)
        assert title.evaluate('el=>el.scrollWidth<=el.clientWidth+1'),width
    page.get_by_role('tab',name='Media').click()
    expect(gallery).to_be_visible()
    expect(gallery.locator('li')).to_have_count(3)
    from field_controls_input_checks import check_inputs
    check_inputs(page, base, artifacts)
    from field_controls_picker_checks import check_pickers
    check_pickers(page, base, artifacts)
    from field_controls_row_checks import check_rows
    check_rows(page, base, artifacts)
    from field_controls_host_checks import check_hosts
    check_hosts(page, base)
    assert not errors,errors


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--artifact-dir', type=Path, required=True)
    parser.add_argument('--binary', type=Path, required=True)
    args = parser.parse_args()
    artifacts = args.artifact_dir.resolve()
    artifacts.mkdir(exist_ok=True,parents=True)
    with socket.socket() as sock:
        sock.bind(('127.0.0.1',0))
        port = sock.getsockname()[1]
    base = f'http://127.0.0.1:{port}'
    server = subprocess.Popen(['node','node_modules/vite/bin/vite.js','--port',str(port),'--strictPort'], cwd=ADMIN)
    try:
        deadline = monotonic()+30
        while True:
            try:
                with urlopen(base+'/@vite/client',timeout=2):
                    break
            except OSError:
                if server.poll() is not None or monotonic()>deadline:
                    raise
                sleep(.25)
        with sync_playwright() as pw:
            browser = pw.chromium.launch(channel='chrome',headless=True)
            compare_host(pw, args.binary.resolve(), browser)
            page = browser.new_page()
            try:
                check(page,base,artifacts)
                print('PASS Studio field controls matrix')
            except Exception:
                if '?hosts' not in page.url:
                    print(page.locator('body').inner_text()[:800])
                    page.screenshot(path=str(artifacts/'failure.png'))
                raise
            finally:
                browser.close()
    finally:
        server.terminate()
        server.wait(timeout=15)


if __name__=='__main__':
    main()
