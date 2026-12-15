"""Interaction checks for the input fixture in field_controls_matrix_e2e."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import json
from playwright.sync_api import expect


def check_inputs(page, base, artifacts):
    choices = [{'value': 'a', 'label': 'Alpha'}, {'value': 'b', 'label': 'Beta'}]
    page.route('**/fields/options-source?*', lambda r: r.fulfill(json={'items': choices}))
    page.goto(base + '/scripts/field-control-harness.html?inputs')
    def field(key):
        return page.get_by_test_id('unified-field-' + key)
    def current(key):
        return json.loads(page.locator('output').text_content()).get(key)
    title = field('title').locator('input')
    expect(title).to_be_visible(timeout=15000)
    title.fill('Ấm trà 🍵')
    assert current('title') == 'Ấm trà 🍵'
    bio = field('bio').locator('textarea')
    body = 'Hàng 1  \nHàng 2\n' * 14
    bio.fill(body)
    height = bio.bounding_box()['height']
    field('bio').get_by_role('button').click()
    assert bio.bounding_box()['height'] > height and current('bio') == body
    bio.fill('Một dòng')
    bio.fill('ữ' * 4001)
    expect(field('bio').get_by_role('alert')).to_be_visible()
    bio.press('Control+s')
    assert page.evaluate('window.committed===undefined') and current('bio') == 'Một dòng'
    bio.press('Escape')
    expect(bio).to_have_value('Một dòng')
    bio.dispatch_event('compositionstart')
    bio.press('Control+s')
    assert page.evaluate('window.committed===undefined')
    bio.dispatch_event('compositionend')
    page.wait_for_function("window.committed?.bio==='Một dòng'", timeout=3000)
    page.evaluate("delete window.committed")
    story = field('story')
    expect(story.locator('textarea')).to_have_value('<p>Gốm</p>')
    page.locator('#inputs').screenshot(path=str(artifacts/'inputs.png'))
    mail = field('email').locator('input')
    mail.fill('test@')
    mail.blur()
    expect(field('email').get_by_role('alert')).to_be_visible()
    mail.fill('demo@example.org')
    url = field('url').locator('input')
    url.fill('javascript:void(0)')
    url.blur()
    expect(field('url').get_by_role('alert')).to_be_visible()
    url.fill('/blog')
    assert current('url') == '/blog'
    rate = field('rate').locator('input')
    for partial in ['-', '1.', '4.25', '0.1']:
        rate.fill(partial)
        rate.press('Control+s')
        assert page.evaluate('window.committed===undefined') and current('rate') == 1.25
    rate.fill('-1,25')
    rate.press('Control+s')
    assert page.evaluate('window.committed.rate') == -1.25
    rate.fill('')
    assert current('rate') is None
    rate.fill('0')
    assert current('rate') == 0
    rate.press('ArrowUp')
    assert current('rate') == 0.25
    span = field('span')
    span.get_by_role('button', name='12', exact=True).click()
    expect(span.get_by_role('spinbutton')).to_have_value('12')
    span.get_by_role('slider').press('ArrowLeft')
    assert current('span') == 11
    span.get_by_role('spinbutton').fill('3')
    expect(span.get_by_role('slider')).to_have_value('3')
    for key, raw, saved in [('day','2026-12-25','2026-12-25'), ('hour','23:59:59','23:59:59'),
                            ('when','2026-12-25T23:59:59','2026-12-26T04:59:59Z')]:
        field(key).locator('input').fill(raw)
        assert current(key) == saved, (key,current(key))
        field(key).get_by_text('Clear', exact=True).click()
        assert current(key) == ''
    field('when').locator('input').fill('2026-03-08T02:30')
    expect(field('when').get_by_role('alert')).to_be_visible()
    field('when').locator('input').press('Escape')
    field('active').locator('label').click()
    assert current('active') is False
    field('active').get_by_role('switch').press('Space')
    assert current('active') is True
    for key in ['choice','opt_1','opt_4','opt_5','opt_15']:
        expect(field(key).locator('select')).to_be_visible()
    field('choice').locator('select').select_option('b')
    assert current('choice') == 'b'
    field('many').get_by_role('button').last.click()
    field('many').locator('select').select_option('b')
    assert current('many') == ['a','b']
    expect(field('many').locator('select')).to_be_disabled()
    expect(field('remote').locator('option:checked')).to_contain_text('gone')
    field('remote_many').locator('select').select_option('b')
    assert current('remote_many') == ['a','b']
    for key in ['radio','long','position']:
        group = field(key).get_by_role('radiogroup')
        group.get_by_role('radio').first.press('ArrowRight')
        assert current(key) == ({'desktop':'b'} if key=='position' else 'b')
    checks = field('checks').get_by_role('checkbox')
    checks.first.check()
    expect(checks.last).to_be_disabled()
    assert current('checks') == ['b','a']
    for width in (240,281,307,560):
        page.locator('#inputs').evaluate('(el,w)=>el.style.width=w+"px"',width)
        overflow = page.locator('[data-field-key]').evaluate_all(
            'els=>els.filter(e=>e.scrollWidth>e.clientWidth+1).map(e=>[e.dataset.fieldKey, e.scrollWidth, e.clientWidth])')
        assert not overflow, (width, overflow)
    page.get_by_text('Discard notice',exact=True).click()
    toast = page.locator('#autosave-discarded')
    expect(toast).to_contain_text('Server autosave discarded.')
    assert toast.evaluate("e=>getComputedStyle(e).position==='fixed' && innerHeight-e.getBoundingClientRect().bottom<=24")
    expect(toast).to_have_count(0,timeout=5500)
    page.get_by_text('Discard notice',exact=True).click()
    toast.locator('button').click()
    expect(toast).to_have_count(0)
