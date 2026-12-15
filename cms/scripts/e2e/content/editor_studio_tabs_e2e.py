"""Focused scenarios shared by the isolated TinyMCE and Studio acceptance run."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import re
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


def pending_recovery(page, base, entry_id, body, checks):
    """Deliver an outstanding revisions 401 after an incomplete source edit."""
    url = base + f"/admin/#/pages/{entry_id}/edit"
    pattern = f"**/entries/{entry_id}/revisions?*"
    for damaged in (False, True):
        page.goto("about:blank")
        pending = []
        page.route(pattern, lambda route: pending.append(route), times=1)
        page.goto(url)
        frame = page.frame_locator("iframe.tox-edit-area__iframe").first
        expect(frame.locator(".od-source").first).to_be_visible(timeout=45000)
        source = page.locator('textarea[aria-label="HTML source"]').first
        if damaged:
            page.evaluate("""() => {
              const e=tinymce.get().find(e=>e.getBody()?.querySelector('[data-od-shell]'));
              e.getBody().querySelector('[data-od-slot]').innerHTML='<p>Copy this draft</p>';
              e.getBody().querySelector('[data-od-shell]').remove();
              e.dispatch('input');
            }""")
            expect(page.get_by_text("Restore last valid content", exact=True)).to_be_visible()
        else:
            frame.locator(".od-source").first.click()
            raw = body.replace('"id":"text-one"', '"id":')
            assert raw != body
            source.fill(raw)
            expect(page.get_by_text("Invalid block JSON.", exact=False)).to_be_visible()
        assert pending, "Expected one outstanding history request"
        pending[0].fulfill(status=401, content_type="application/json", body='{"error":"expired"}')
        page.get_by_label("Username", exact=True).fill("admin")
        page.get_by_label("Password", exact=True).fill("Tiny-Disposable-123!")
        page.get_by_role("button", name="Sign in", exact=True).click()
        if damaged:
            expect(page.get_by_label("Recovered edits for copying")).to_have_value(
                re.compile('Copy this draft'), timeout=45000)
            page.get_by_text("Restore last valid content", exact=True).click()
            checks["preview_recovery_after_login"] = "PASS"
        else:
            expect(source).to_have_value(raw, timeout=45000)
            source.fill(body)
            checks["unfinished_json_after_login"] = "PASS"


def example_draft(ctx, page, base, csrf, schema, artifacts, checks):
    from e2e_helpers import api_json, set_cms_locale
    set_cms_locale(ctx, base, csrf, "vi")
    plain = "<h2>Giới thiệu Gốm Làng Mộc</h2>"
    box = """<!-- od:core/stack {"id":"cover-inner","props":{}} -->
<!-- od:core/text {"id":"crumb"} -->
<p><a href="/">Trang chủ</a> / Liên hệ</p>
<!-- /od:core/text -->
<!-- od:core/heading {"id":"cover-title","props":{"text":"Liên hệ"}} /-->
<!-- /od:core/stack -->"""
    after = "<p>Chúng tôi chuyên cung cấp các sản phẩm gốm thủ công.</p>"
    endpoint = "/api/admin/content-types/page/entries"
    entry = api_json(ctx, "POST", base, endpoint + "/composite", {
        "expected_schema_token": schema, "title": "Giới thiệu Gốm Làng Mộc", "slug": "gom-lang-moc",
        "locale": "vi", "publication_status": "draft", "content_mode": "editor",
        "values": {"body": plain}}, csrf, expected=201)["entry"]
    page.goto("about:blank")
    page.goto(base + f'/admin/#/pages/{entry["id"]}/edit')
    panel = page.get_by_test_id("inline-richtext-editor").first
    frame = page.frame_locator("iframe.tox-edit-area__iframe").first
    expect(frame.locator("h2")).to_have_text("Giới thiệu Gốm Làng Mộc", timeout=45000)
    expect(panel.get_by_test_id("open-ux-builder-toolbar")).to_contain_text("Sửa với Studio")
    panel.locator('button[aria-pressed]').first.click()
    source = panel.locator("textarea").first
    expect(source).to_have_value(plain)
    source.fill(plain + "\n" + box + "\n" + after)
    panel.locator('button[aria-pressed]').last.click()
    assert frame.locator(".od-summary-text").inner_text() == "Trang chủ / Liên hệ\nLiên hệ"
    expect(frame.locator("[data-od-shell]")).to_have_count(1)
    page.set_viewport_size({"width": 360, "height": 800})
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    expect(page.locator("#admin-navigation")).not_to_be_in_viewport()
    panel.screenshot(path=str(artifacts / "vi-mobile.png"))
    page.set_viewport_size({"width": 1440, "height": 1000})
    panel.screenshot(path=str(artifacts / "vi-preview.png"))
    heading = frame.locator("h2")
    heading.click()
    heading.evaluate("""h => {
        const s = h.ownerDocument.getSelection();
        s.selectAllChildren(h);
    }""")
    page.keyboard.insert_text("Gốm thủ công")
    expect(heading).to_have_text("Gốm thủ công")
    frame.locator(".od-source").click()
    assert source.evaluate("t=>t.value.slice(t.selectionStart,t.selectionEnd)") == box
    panel.screenshot(path=str(artifacts / "vi-source.png"))
    page.get_by_test_id("open-ux-builder-toolbar").click()
    page.get_by_test_id("builder-prompt-cancel").click()
    assert "Gốm thủ công" in source.input_value()
    with page.expect_response(lambda r: r.url.endswith("/composite") and r.request.method == "PUT") as response:
        page.get_by_test_id("publish-box-save-draft").click()
    assert response.value.status == 200, response.value.text()
    saved = api_json(ctx, "GET", base, endpoint + '/' + str(entry["id"]))
    assert saved["publication_status"] == "draft"
    assert saved["values"]["body"] == "<h2>Gốm thủ công</h2>\n" + box + "\n" + after
    assert "Gốm thủ công" in saved["values"]["body"]
    checks["vi_draft_mixed_stack_protected_and_cancel"] = "PASS"
    set_cms_locale(ctx, base, csrf, "en")
    page.goto("about:blank")
