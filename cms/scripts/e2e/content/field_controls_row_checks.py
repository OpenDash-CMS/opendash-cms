"""Keyboard, identity and late validation for shared repeater controls."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import json

from playwright.sync_api import expect


def check_rows(page, base, artifacts):
    url = base + '/scripts/field-control-harness.html?rows='
    root = page.locator('#rows')
    faq = page.get_by_test_id('field-repeater-faq')
    rows = faq.locator('[data-row-id]')

    def button(name):
        return root.get_by_role('button', name=name, exact=True)

    def ids():
        return rows.evaluate_all('rows=>rows.map(r=>r.dataset.rowId)')

    def action(index, name):
        row = rows.nth(index)
        more = row.get_by_role('button', name='More actions')
        if more.is_visible():
            more.click()
        return row.get_by_role('button', name=name, exact=True)

    def no_overflow():
        assert root.evaluate("""el=>[el, ...el.querySelectorAll('[data-field-key], [data-row-id]')]
            .every(item=>item.scrollWidth<=item.clientWidth+1)""")

    for layout in ('accordion', 'block', 'table'):
        page.goto(url + layout + ('&context=studio_block' if layout == 'accordion' else ''))
        expect(rows).to_have_count(2)
        if layout == 'accordion':
            expect(rows.first).to_contain_text('Same question')
        original = ids()
        assert original[0] != original[1]
        button('Submit').click()
        button('Submit').click()
        button('Old response').click()
        expect(root.get_by_role('alert')).to_have_count(0)
        for width in (240, 281, 307, 560):
            root.evaluate('(el,w)=>el.style.width=w+"px"', width)
            no_overflow()
            if width < 420:
                more = rows.first.get_by_role('button', name='More actions')
                more.press('Enter')
                expect(rows.first.get_by_role('button', name='Move up')).to_be_disabled()
                icons = rows.first.locator('.od-row-buttons button')
                expect(icons.locator('svg')).to_have_count(4)
                assert icons.evaluate_all('''bs=>new Set(bs.map(b=>b.getBoundingClientRect().top)).size===1 &&
                    bs.every(b=>!b.innerText.trim() && b.title && b.title===b.ariaLabel)''')
                no_overflow()
                if width == 281:
                    root.screenshot(path=str(artifacts / ('rows-' + layout + '.png')))
                more.press('Escape')
                expect(more).to_be_focused()
        action(1, 'Move up').click()
        assert ids() == original[::-1]
        assert rows.first.evaluate('el=>el.contains(document.activeElement)')
        button('Respond').click()
        error = root.get_by_text('Check this', exact=True)
        expect(error).to_have_count(1)
        expect(page.get_by_test_id('unified-field-content.faq[0].title')).to_contain_text('Check this')
        root.evaluate('el=>el.style.width="281px"')
        action(0, 'Duplicate row').click()
        after = ids()
        assert len(set(after)) == 3 and after[0] == original[1] and after[2] == original[0]
        assert rows.nth(1).evaluate('el=>el.contains(document.activeElement)')
        expect(error).to_have_count(1)
        expect(button('+ Add item')).to_be_disabled()
        action(0, 'Remove').click()
        assert ids() == after[1:]
        assert rows.first.evaluate('el=>el.contains(document.activeElement)')
        expect(faq.get_by_role('alert')).to_have_count(0)
        expect(root.locator('[data-field-key="content.faq"] > [role=alert]')).to_contain_text('Check this')
        button('Undo').click()
        assert ids() == after
        expect(rows.first.get_by_role('alert')).to_have_count(1)
        button('Redo').click()
        assert ids() == after[1:]
        button('Undo').click()
        rows.first.locator('input').first.fill('Changed')
        expect(error).to_have_count(0)
        expect(rows.first.locator('input').first).to_be_focused()
        button('Submit').click()
        button('Short').click()
        expect(root.get_by_role('alert')).to_have_count(1)
        expect(root.locator('[data-field-key="content.faq"] > [role=alert]')).to_contain_text('Ambiguous')
        action(2, 'Remove').click()
        action(1, 'Remove').click()
        expect(action(0, 'Remove')).to_be_disabled()
        page.keyboard.press('Escape')
        button('+ Add item').click()
        assert rows.last.evaluate('el=>el.contains(document.activeElement)')
        expect(rows.last.locator('input')).to_be_visible()
        data = json.loads(root.locator('output').text_content())
        assert all(set(item) <= {'title', 'answer'} for item in data['content']['faq'])
        print('PASS rows', layout, 'identity, focus, errors, undo, limits and geometry', flush=True)

    page.goto(url + 'block&readonly')
    expect(button('+ Add item')).to_be_disabled()
    expect(rows.first.get_by_role('button', name='More actions')).to_be_disabled()
    expect(rows.first.locator('input')).to_be_disabled()
