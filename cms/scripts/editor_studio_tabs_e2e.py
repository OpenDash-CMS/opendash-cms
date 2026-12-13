"""Focused scenarios shared by the isolated TinyMCE and Studio acceptance run."""
from playwright.sync_api import expect


def check_tabs(page, frame, original):
    panel = page.get_by_test_id("inline-richtext-editor").first
    source = panel.locator('textarea[aria-label="HTML source"]')
    preview = panel.get_by_role("button", name="Preview", exact=True)
    html = panel.get_by_role("button", name="HTML", exact=True)
    expect(frame.locator("[data-od-shell]")).to_have_count(1)
    expect(frame.locator(".od-summary-text")).to_contain_text("Roundtrip text initial")
    expect(frame.locator("[data-od-shell] [data-od-slot]")).to_have_count(0)
    frame.locator(".od-source").first.click()
    expect(source).to_have_value(original)
    assert source.evaluate("t=>t.value.slice(t.selectionStart,t.selectionEnd)") == original
    for _ in range(10):
        preview.click()
        expect(frame.locator(".od-source")).to_have_count(1)
        html.click()
        assert source.input_value() == original
    broken = original.replace('"id":"text-one"', '"id":')
    assert broken != original
    source.fill(broken)
    preview.click()
    expect(source).to_have_value(broken)
    expect(panel.get_by_role("alert")).to_contain_text("Invalid block JSON")
    page.get_by_test_id("open-ux-builder-toolbar").click()
    expect(source).to_have_value(broken)
    source.fill("<p>Plain</p>")
    expect(panel.get_by_role("alert")).to_contain_text("section-one")
    source.fill(original)
    preview.click()
    expect(frame.locator(".od-source")).to_have_count(1)


def edit_nested_text(page, frame, index):
    frame.locator(".od-source").last.click()
    source = page.locator('textarea[aria-label="HTML source"]').first
    old = "Roundtrip text initial" if index == 0 else f"Roundtrip text Studio {index-1}"
    before = source.input_value()
    assert old in before
    source.fill(before.replace(old, f"Roundtrip text edited {index}"))
    page.get_by_test_id("inline-richtext-editor").first.get_by_role("button", name="Preview", exact=True).click()
    expect(frame.locator(".od-summary-text").filter(has_text=f"Roundtrip text edited {index}")).to_have_count(1)
