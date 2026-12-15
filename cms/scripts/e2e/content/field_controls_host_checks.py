"""CMS integrations. Data and save callbacks here are synthetic, never capture a password input."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

from playwright.sync_api import expect


def check_hosts(page, base):
    url = base + '/scripts/field-control-harness.html?hosts'
    settings_reads = []
    def settings(route):
        settings_reads.append(route.request.method)
        route.fulfill(json=dict(has_functions=True, theme_id='sample', version=1, actions=[],
                                fields=[dict(type='text', key='label', label='Tagline')], values=dict(label='Old')))

    page.route(base + '/api/admin/themes/active/functions/settings', settings)
    page.route(base + '/api/admin/themes/active/functions/logs**', lambda route: route.fulfill(json={'items': []}))
    page.goto(url)
    content = page.locator('#content')
    product = page.locator('#product')
    expect(content).to_be_visible()
    functions = page.get_by_test_id('theme-functions-section')
    draft = functions.get_by_role('textbox', name='Tagline')
    draft.fill('Unsaved')
    with page.expect_response(lambda r: '/functions/logs' in r.url):
        functions.get_by_role('button', name='Reload logs').click()
    expect(draft).to_have_value('Unsaved')
    assert settings_reads == ['GET']
    for host in (content, page.locator('#term')):
        expect(host.locator('[data-field-key="fallback"] input')).to_be_disabled()
        for width in (240, 251, 281, 307, 319, 320, 333, 433, 559, 560, 723, 1024):
            cells = host.evaluate("""(root,width)=>{
              root.style.width=width+'px';
              return Array.from(root.querySelectorAll('.od-field-shell')).map(el=>{
                const r=el.getBoundingClientRect(), control=el.querySelector(':scope > .od-label-left');
                return {key:el.dataset.fieldKey, width:r.width, x:r.left, y:r.top,
                  overflow:el.scrollWidth-el.clientWidth,
                  left:control && getComputedStyle(control).display==='grid'};
              });
            }""", width)
            assert len(cells) == 6 and all(c['overflow'] <= 1 for c in cells), (width,cells)
            assert (cells[0]['y'] == cells[1]['y']) == (width >= 560), cells
            for cell in cells:
                if cell['left'] is not None:
                    assert cell['left'] == (cell['width'] >= 560), cell
                if width >= 560:
                    assert cell['width'] >= 239, cell
        title = host.locator('[data-field-key="title"] input')
        title.fill('Tách trà Việt')
        expect(title).to_have_value('Tách trà Việt')
    for width, height in [(1440,900), (1024,768), (768,900), (390,844), (320,568)]:
        page.set_viewport_size(dict(width=width, height=height))
        content.evaluate("el=>el.style.width='100%'")
        expect(content.get_by_role('textbox',name='Tiêu đề')).to_be_enabled()
        assert content.evaluate('el=>el.scrollWidth<=el.clientWidth+1'), width
    content.evaluate("el=>el.style.zoom='2'")
    assert content.evaluate('el=>el.scrollWidth<=el.clientWidth+1')
    content.evaluate("el=>el.style.zoom=''")
    page.set_viewport_size(dict(width=1024, height=768))
    expect(page.locator('#options textarea')).to_be_visible()
    expect(page.locator('#options').get_by_test_id('studio-open-richtext-btn')).to_be_enabled()
    handles = product.locator('[data-sort]')
    expect(handles).to_have_count(4)
    handles.first.drag_to(handles.last)
    expect(handles.last.locator('img')).to_have_attribute('alt', 'one')
    handles.last.press('Home')
    expect(handles.first).to_be_focused()
    product.get_by_role('button', name='Remove gallery image').first.click()
    expect(handles).to_have_count(3)
    expect(handles.first).to_be_focused()

    plugin = page.locator('#plugin')
    number = plugin.get_by_role('spinbutton')
    number.fill('-')
    theme = page.locator('#theme')
    theme.get_by_role('textbox',name='Name').fill('New')
    theme.locator('button[type=submit]').click()
    expect(theme.locator('output')).to_have_text('theme')
    expect(number).to_have_value('-')
    number.press('Escape')
    for kind in ('plugin','theme_functions'):
        host = page.locator('#' + kind)
        password = host.locator('input[type=password]')
        expect(password).to_have_count(0)
        save = host.locator('button[type=submit]')
        status = host.locator('output')
        host.get_by_role('textbox',name='Name').fill('Updated')
        save.click()
        expect(status).to_have_text('keep')
        for action in ['Discard changes', 'Save settings']:
            host.get_by_role('button', name='Replace').click()
            password.fill('fake-replacement')
            host.get_by_role('button',name=action,exact=True).click()
            expect(password).to_have_count(0)
        expect(status).to_have_text('replace')
        host.get_by_role('button', name='Clear secret').click()
        host.get_by_role('button', name='Keep existing').click()
        expect(save).to_be_disabled()
        host.get_by_role('button', name='Clear secret').click()
        save.click()
        expect(status).to_have_text('clear')
        expect(password).to_have_value('')
        assert page.evaluate("""()=>![localStorage,sessionStorage].some(s=>
            JSON.stringify(s).includes('fake-replacement'))""")
    page.goto(url + '&locked')
    expect(handles.first).to_be_disabled()
    for kind in ('theme','plugin','theme_functions'):
        host = page.locator('#' + kind)
        expect(host.locator('button[type=submit]')).to_be_disabled()
        expect(host.get_by_role('textbox',name='Name')).to_be_disabled()
        if kind != 'theme':
            expect(host.get_by_role('button',name='Replace')).to_be_disabled()
    print('PASS content and term grid, Studio options, product gallery, independent saves and owner secrets')
