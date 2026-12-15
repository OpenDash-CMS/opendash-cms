"""Chrome checks for FC07. Only the picker APIs use fixture data."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import json
import re
from pathlib import Path
from urllib.parse import parse_qs, urlparse

from playwright.sync_api import expect


def check_pickers(page, base, artifacts):
    terms = [
        {'id': 11, 'name': 'Home', 'parent_id': None},
        {'id': 12, 'name': 'Tea', 'parent_id': 11},
        {'id': 21, 'name': 'Store', 'parent_id': None},
        {'id': 22, 'name': 'Tea', 'parent_id': 21},
    ]
    catalog = (Path(__file__).resolve().parents[3] / 'admin/src/fields/icons.ts').read_text()
    names = re.findall(r"name: '([^']+)', paths:", catalog)[:60]
    assert len(names) == 60
    icons = [{'source': 'core', 'name': name} for name in names]
    icons.append({'source': 'plugin', 'name': 'shop:parcel', 'owner_id': 'shop',
                  'metadata': {'category': 'commerce', 'keywords': ['đóng gói']}})
    fail = {'terms', 'entry'}

    def respond(route):
        url = urlparse(route.request.url)
        if url.path.endswith('/icons'):
            if 'icons' in fail:
                return route.fulfill(status=503, json={'error': 'Unavailable'})
            return route.fulfill(json={'icons': icons})
        if url.path.endswith('/definitions/category'):
            return route.fulfill(json={'key': 'category', 'hierarchical': True})
        if url.path.endswith('/terms'):
            if 'terms' in fail:
                return route.fulfill(status=403, json={'error': 'Forbidden'})
            return route.fulfill(json={'items': terms, 'total': len(terms)})
        if 'entry' in fail:
            return route.fulfill(status=503, json={'error': 'Unavailable'})
        query = parse_qs(url.query)
        name = query.get('q', ['Start'])[0]
        row = {'type_key': 'page', 'title': name, 'slug': name, 'id': 13,
               'public_url': '/vi/' + name, 'publication_status': 'published'}
        return route.fulfill(json={'items': [row] if '/page/' in url.path else []})

    for pattern in ['**/taxonomy/terms?*', '**/taxonomy/definitions/category',
                    '**/builder/icons', '**/entry-table?*']:
        page.route(pattern, respond)
    # Keep one old response pending even if the caller aborts its request.
    page.add_init_script('''const originalFetch = window.fetch;
      window.fetch = async (url, init) => {
        if (!String(url).includes('q=first')) return originalFetch(url, init);
        const old = await originalFetch(url, {...init, signal: undefined});
        await new Promise(resolve => window.setTimeout(resolve, 750));
        window.lateResult = true;
        return old;
      };''')
    page.goto(base + '/scripts/field-control-harness.html?pickers')

    def field(key):
        return page.get_by_test_id('unified-field-' + key)

    def values():
        return json.loads(page.locator('output').text_content())

    link = field('link')
    expect(link).to_contain_text('Custom name', timeout=15000)
    old = values()['link']
    link.get_by_role('button', name='Edit', exact=True).click()
    expect(link.get_by_role('switch')).to_have_count(0)
    link.locator('summary').click()
    expect(link.get_by_role('switch')).to_have_count(2)
    trigger = link.get_by_role('button', name='Choose page/post…')
    trigger.click()
    expect(link.get_by_role('alert')).to_be_visible()
    fail.remove('entry')
    link.get_by_text('Retry', exact=True).click()
    expect(link.locator('[data-link-result]')).to_have_count(1)
    search = link.get_by_role('searchbox')
    search.press('Escape')
    expect(trigger).to_be_focused()
    assert values()['link'] == old
    trigger.click()
    with page.expect_request(lambda req: 'entry-table?' in req.url and 'q=first' in req.url):
        search.fill('first')
    search.fill('final')
    result = link.locator('[data-link-result]')
    expect(result).to_contain_text('final')
    page.wait_for_function('window.lateResult === true')
    expect(result).to_contain_text('final')
    result.click()
    expect(trigger).to_be_focused()
    assert values()['link'] == dict(old, url='/vi/final')
    link.get_by_text('Close', exact=True).click()
    print('PASS Link search, cancel, retry and preservation', flush=True)

    multi = field('terms')
    expect(multi.get_by_role('alert')).to_be_visible()
    assert values()['terms'] == [12, 99]
    fail.remove('terms')
    for key in ['terms', 'single', 'tags', 'dropdown']:
        field(key).get_by_text('Retry', exact=True).click()
    expect(field('dropdown').locator('option:checked')).to_contain_text('Home › Tea')
    single = field('single')
    trigger = single.get_by_role('combobox')
    expect(trigger).to_have_value('Store › Tea · #22')
    expect(single.get_by_role('listbox')).to_have_count(0)
    trigger.click()
    expect(single.get_by_role('option', name='Store › Tea · #22')).to_have_attribute('aria-selected','true')
    trigger.fill('Home')
    trigger.press('ArrowDown')
    trigger.press('Enter')
    expect(trigger).to_have_value('Home › Tea · #12')
    expect(trigger).to_have_attribute('aria-expanded','false')
    assert values()['single']==12
    box = multi.get_by_role('combobox')
    expect(box).to_have_value('Selected (2)')
    expect(multi.get_by_role('listbox')).to_have_count(0)
    box.click()
    expect(multi.get_by_role('option',name='Home › Tea · #12')).to_have_attribute('aria-selected','true')
    box.fill('Store')
    expect(multi.get_by_text('Home › Tea · #12')).to_have_count(0)
    multi.get_by_role('option',name='Store › Tea · #22').click()
    assert values()['terms']==[12,99,22]
    expect(box).to_have_attribute('aria-expanded','true')
    expect(multi.get_by_role('option',name='Store',exact=True)).to_have_attribute('aria-disabled','true')
    box.press('Escape')
    expect(box).to_be_focused()
    expect(box).to_have_value('Selected (3)')
    expect(multi.get_by_role('option')).to_have_count(0)
    box.click()
    multi.get_by_role('option',name='#99').click()
    assert values()['terms']==[12,22]
    expect(multi.get_by_role('option',name='Home › Tea · #12')).to_have_attribute('aria-selected','true')
    page.locator('#pickers').screenshot(path=str(artifacts/'terms.png'))
    # Close via a visible area outside the popup before using a field beneath it.
    field('icon').get_by_text('Symbol', exact=True).click()
    expect(box).to_have_attribute('aria-expanded','false')
    field('tags').get_by_role('combobox').click()
    expect(field('tags').get_by_role('option',name='Store › Tea · #22')).to_have_attribute('aria-selected','true')
    page.keyboard.press('Tab')
    expect(field('tags').get_by_role('listbox')).to_have_count(0)
    print('PASS taxonomy dropdown, single, multiple, tags, limits, hierarchy and unavailable items',flush=True)

    icon = field('icon')
    expect(icon).to_contain_text('Plugin')
    opener = icon.get_by_role('button', name='Choose icon')
    opener.click()
    results = icon.locator('button[aria-pressed]')
    expect(results).to_have_count(48)
    icon.get_by_text('Next', exact=True).click()
    expect(results).to_have_count(13)
    icon.locator('select').first.select_option('plugin')
    icon.get_by_role('searchbox').fill('dong goi')
    expect(results).to_have_count(1)
    icon.get_by_role('searchbox').press('Escape')
    expect(opener).to_be_focused()
    icons.pop()
    opener.click()
    expect(icon).to_contain_text('No matching icon found.')
    assert values()['icon'] == 'shop:parcel'
    fail.add('icons')
    page.evaluate("window.dispatchEvent(new Event('focus'))")
    expect(icon.get_by_text('Retry')).to_be_visible()
    fail.remove('icons')
    icon.get_by_text('Retry').click()
    expect(results).to_have_count(48)
    for width in (240, 281, 307, 560):
        page.locator('#pickers').evaluate('(el,w)=>el.style.width=w+"px"', width)
        bad = page.locator('[data-field-key]').evaluate_all(
            'els=>els.filter(e=>e.scrollWidth>e.clientWidth+1).map(e=>e.dataset.fieldKey)')
        assert not bad, (width, bad)
        if width == 307:
            page.locator('#pickers').screenshot(path=str(artifacts / 'pickers.png'))
    results.first.click()
    assert values()['icon'] == names[0]
    expect(opener).to_be_focused()
    print('PASS icon sources, paging, unavailable selection, retry and widths', flush=True)
