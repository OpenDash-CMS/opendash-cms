#!/usr/bin/env python3
"""Package 2 native API + real Chrome regression checks on a disposable site."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import json
import pathlib
import tempfile
import sqlite3
from playwright.sync_api import expect, sync_playwright
from e2e_helpers import api_json, admin_login, launch_server, stop_server, make_png, confirm_dialog


def expect_error(ctx, method, base, path, data=None, csrf=None, extra=None, expected=400):
    headers = dict(extra or {})
    if csrf: headers["X-CSRF-Token"] = csrf
    if method != "GET": headers["Origin"] = base
    if data is not None: headers["Content-Type"] = "application/json"
    response = ctx.request.fetch(base + path, method=method, headers=headers, data=json.dumps(data) if data is not None else None)
    assert response.status == expected, (path, response.status, response.text())


def run(binary, artifacts):
    artifacts.mkdir(parents=True, exist_ok=True)
    checks = {}
    with tempfile.TemporaryDirectory(prefix="opendash-package2-") as directory:
        proc, base = launch_server(binary, pathlib.Path(directory))
        try:
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch(channel="chrome", headless=True)
                ctx = browser.new_context(viewport={"width": 1440, "height": 1000})
                try:
                    api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Package2-Password-123!"}, expected=201)
                    csrf = admin_login(ctx, base, "admin", "Package2-Password-123!", cms_locale="en")
                    with sqlite3.connect(f"file:{directory}/database/opendash.sqlite?mode=ro", uri=True) as database:
                        objects = database.execute("SELECT COUNT(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'").fetchone()[0]
                        assert objects <= 256, objects
                    checks["schema_object_budget"] = objects
                    media = []
                    for seed, name in [(11, "zebra.png"), (12, "apple.png")]:
                        response = ctx.request.post(base + "/api/admin/media", headers={"Content-Type": "image/png", "X-CSRF-Token": csrf, "Origin": base, "X-File-Name": name}, data=make_png(seed))
                        assert response.status == 201, response.text()
                        media.append(response.json())
                    image = media[0]
                    path = "/api/admin/media/" + image["id"]
                    modified = api_json(ctx, "PATCH", base, path, {"title": "Sunset", "alt_text": "Orange sky"}, csrf, {"If-Match": '"mv1"'})
                    assert modified["metadata_version"] == 2 and modified["version"] == image["version"]
                    expect_error(ctx, "PATCH", base, path, {"title": "Stale"}, csrf, {"If-Match": '"mv1"'}, expected=412)
                    response = ctx.request.get(base + "/api/admin/media?limit=1&sort=name")
                    assert response.status == 200 and response.headers["x-total-count"] == "2"
                    assert response.json()[0]["filename"] == "apple.png"
                    assert api_json(ctx, "GET", base, "/api/admin/media?q=orange")[0]["id"] == image["id"]
                    checks["metadata_cas_and_server_search"] = "PASS"
                    api_json(ctx, "POST", base, "/api/admin/users", {"username": "editor", "password": "Package2-Editor-123!", "role": "editor"}, csrf, expected=201)
                    editor_ctx = browser.new_context()
                    admin_login(editor_ctx, base, "editor", "Package2-Editor-123!")
                    context = api_json(editor_ctx, "GET", base, "/api/admin/site-context")
                    assert context["timezone"] and context["site_title"]
                    dashboard = api_json(editor_ctx, "GET", base, "/api/admin/dashboard")
                    assert dashboard["recent_contact_count"] is None and dashboard["recent_404_count"] is None
                    expect_error(editor_ctx, "GET", base, "/api/admin/settings/general", expected=403)
                    editor_ctx.close()
                    checks["editor_site_context_and_dashboard_privacy"] = "PASS"
                    schema = api_json(ctx, "GET", base, "/api/admin/content-types/post/entry-table")["schema_token"]
                    category = api_json(ctx, "POST", base, "/api/admin/taxonomy/terms", {"kind": "category", "name": "Package2Category", "slug": "package2-category", "locale": "vi"}, csrf, expected=201)
                    tag = api_json(ctx, "POST", base, "/api/admin/taxonomy/terms", {"kind": "tag", "name": "Package2Tag", "slug": "package2-tag", "locale": "vi"}, csrf, expected=201)
                    payload = {"term_ids": [category["id"], tag["id"]], "expected_schema_token": schema, "title": "Package 2 entry", "slug": "package-2-entry", "locale": "vi", "publication_status": "draft", "values": {"body": f'<h2>Heading</h2><p>Draft image</p><img src="/media/{image["id"]}/file" data-od-media-id="{image["id"]}" alt="Orange sky"><table><tr><td>Cell</td></tr></table>'}}
                    entry = api_json(ctx, "POST", base, "/api/admin/content-types/post/entries/composite", payload, csrf, expected=201)["entry"]
                    combined = api_json(ctx, "GET", base, f'/api/admin/content-types/post/entry-table?category_id={category["id"]}&taxonomy_key=tag&term_id={tag["id"]}')
                    assert any(item["id"] == entry["id"] for item in combined["items"])
                    checks["combined_entry_table_filters"] = "PASS"
                    entry_path = f'/api/admin/content-types/post/entries/{entry["id"]}'
                    other_category = api_json(ctx, "POST", base, "/api/admin/taxonomy/terms", {"kind": "category", "name": "Other category", "slug": "other-category", "locale": "vi"}, csrf, expected=201)
                    other_tag = api_json(ctx, "POST", base, "/api/admin/taxonomy/terms", {"kind": "tag", "name": "Other tag", "slug": "other-tag", "locale": "vi"}, csrf, expected=201)
                    updated_terms = api_json(ctx, "PATCH", base, entry_path + "/metadata", {"expected_schema_token": schema, "taxonomies": [{"key": "category", "operation": "replace", "term_ids": [other_category["id"]]}, {"key": "tag", "operation": "add", "term_ids": [other_tag["id"]]}]}, csrf, {"If-Match": f'"v{entry["version"]}"'})
                    assert set(updated_terms["term_ids"]) == {other_category["id"], tag["id"], other_tag["id"]}
                    expect_error(ctx, "PATCH", base, entry_path + "/metadata", {"expected_schema_token": schema, "taxonomies": [{"key": "tag", "operation": "add", "term_ids": [other_tag["id"]]}, {"key": "tag", "operation": "remove", "term_ids": [other_tag["id"]]}]}, csrf, {"If-Match": f'"v{updated_terms["version"]}"'}, expected=422)
                    checks["multi_taxonomy_atomic_patch"] = "PASS"
                    assert ctx.request.get(base + f'/media/{image["id"]}/file').status == 404
                    details = api_json(ctx, "GET", base, path)
                    assert any(pin["entity_id"] == str(entry["id"]) for pin in details["pins"])
                    api_json(ctx, "DELETE", base, path, csrf=csrf, extra={"If-Match": f'"gv{image["generation"]}-v{image["version"]}"'}, expected=409)
                    copied = api_json(ctx, "POST", base, entry_path + "/duplicate", {}, csrf, expected=201)
                    assert copied["id"] != entry["id"] and copied["publication_status"] == "draft"
                    assert copied["translation_group_id"] != entry["translation_group_id"]
                    assert copied["values"]["body"] == entry["values"]["body"]
                    checks["draft_image_pins_acl_and_duplicate"] = "PASS"
                    page = ctx.new_page()
                    errors = []
                    page.on("pageerror", lambda error: errors.append(str(error)))
                    page.goto(base + f'/admin/#/posts/{entry["id"]}/edit')
                    expect(page.get_by_test_id("inline-richtext-editor").first).to_be_visible()
                    expect(page.get_by_test_id("publish-box-primary-action")).to_be_visible()
                    editor = page.get_by_test_id("inline-richtext-editor").first.get_by_role("textbox")
                    editor.click()
                    page.get_by_role("button", name="Horizontal rule", exact=True).click()
                    expect(editor.locator("hr")).to_have_count(1)
                    page.get_by_role("button", name="Undo", exact=True).click()
                    expect(editor.locator("hr")).to_have_count(0)
                    page.get_by_role("button", name="Redo", exact=True).click()
                    expect(editor.locator("hr")).to_have_count(1)
                    editor.click()
                    page.get_by_role("button", name="Image", exact=True).click()
                    picker = page.get_by_role("dialog")
                    expect(picker).to_be_visible()
                    picker.get_by_role("searchbox").fill("zebra")
                    picker.get_by_label("Sort media", exact=True).select_option("name")
                    expect(picker.get_by_title("zebra.png", exact=True)).to_be_visible()
                    picker.get_by_role("button", name="Reload", exact=True).click()
                    expect(picker.get_by_title("apple.png", exact=True)).to_have_count(0)
                    picker.get_by_title("zebra.png", exact=True).click()
                    picker.get_by_role("button", name="Use selected media", exact=True).click()
                    expect(editor.locator("img")).to_have_count(2)
                    page.get_by_role("button", name="Undo", exact=True).click()
                    expect(editor.locator("img")).to_have_count(1)
                    page.get_by_role("button", name="Redo", exact=True).click()
                    expect(editor.locator("img")).to_have_count(2)
                    checks["richtext_media_picker_history"] = "PASS"
                    editor.click()
                    page.keyboard.press("End")
                    page.keyboard.type(" More text")
                    with page.expect_response(lambda response: "/composite" in response.url and response.request.method == "PUT") as saved_first:
                        page.keyboard.press("Meta+s")
                    assert saved_first.value.status == 200, saved_first.value.text()
                    expect(page.locator("header.od-topbar")).not_to_contain_text("Unsaved changes", timeout=20000)
                    control = page.get_by_test_id("inline-richtext-editor").first
                    control.get_by_role("button", name="HTML", exact=True).click()
                    original_html = control.locator("textarea").input_value()
                    control.locator("textarea").fill('<h2>Safe</h2><img src="bad" onerror="window.__package2_xss=1"><script>window.__package2_xss=1</script>')
                    control.get_by_role("button", name="Preview", exact=True).click()
                    expect(editor).to_contain_text("Safe")
                    assert page.evaluate("window.__package2_xss") is None
                    expect(editor.locator("script, img")).to_have_count(0)
                    control.get_by_role("button", name="HTML", exact=True).click()
                    control.locator("textarea").fill(original_html)
                    control.get_by_role("button", name="Preview", exact=True).click()
                    with page.expect_response(lambda response: "/composite" in response.url and response.request.method == "PUT") as saved_restored:
                        page.keyboard.press("Meta+s")
                    assert saved_restored.value.status == 200, saved_restored.value.text()
                    expect(page.locator("header.od-topbar")).not_to_contain_text("Unsaved changes", timeout=20000)
                    page.screenshot(path=str(artifacts / "editor.png"), full_page=True)
                    checks["inline_editor_and_save_shortcut"] = "PASS"
                    page.goto(base + "/admin/#/posts")
                    page.get_by_test_id(f'entry-quick-edit-btn-{entry["id"]}').click()
                    expect(page.get_by_test_id("quick-edit-modal")).to_be_visible()
                    expect(page.get_by_test_id("quick-edit-published-at")).to_have_attribute("type", "datetime-local")
                    page.keyboard.press("Escape")
                    expect(page.get_by_test_id("quick-edit-modal")).to_be_hidden()
                    checks["quick_edit_modal"] = "PASS"
                    api_json(ctx, "POST", base, "/api/admin/content-types", {"key": "package2_tree", "label": "Package 2 Tree", "settings": {"public": True, "has_archive": True, "publication": "draft_publish", "supports": ["editor", "menu_order"], "hierarchical": True}}, csrf, expected=201)
                    page_schema = api_json(ctx, "GET", base, "/api/admin/content-types/package2_tree/entry-table")["schema_token"]
                    page_payload = {"expected_schema_token": page_schema, "title": "Parent page", "slug": "parent-page", "publication_status": "draft", "locale": "vi", "values": {"body": "<p>Page</p>"}}
                    parent = api_json(ctx, "POST", base, "/api/admin/content-types/package2_tree/entries/composite", page_payload, csrf, expected=201)["entry"]
                    child = api_json(ctx, "POST", base, "/api/admin/content-types/package2_tree/entries/composite", {**page_payload, "title": "Child page", "slug": "child-page", "parent_id": parent["id"], "menu_order": 1}, csrf, expected=201)["entry"]
                    page.goto(base + "/admin/#/cpt/package2_tree")
                    page.get_by_test_id(f'entry-quick-edit-btn-{child["id"]}').click()
                    page.get_by_test_id("quick-edit-parent").select_option("")
                    page.get_by_test_id("quick-edit-title").fill("Rebased child")
                    api_json(ctx, "PATCH", base, f'/api/admin/content-types/package2_tree/entries/{child["id"]}/metadata', {"expected_schema_token": page_schema, "menu_order": 9}, csrf, {"If-Match": f'"v{child["version"]}"'})
                    page.get_by_test_id("quick-edit-save-btn").click()
                    expect(page.get_by_test_id("quick-edit-conflict-412")).to_be_visible()
                    page.get_by_test_id("quick-edit-rebase-btn").click()
                    expect(page.get_by_test_id("quick-edit-parent")).to_have_value("")
                    expect(page.get_by_label("Menu order", exact=True)).to_have_value("9")
                    page.get_by_test_id("quick-edit-save-btn").click()
                    expect(page.get_by_test_id("quick-edit-modal")).to_be_hidden()
                    rebased = api_json(ctx, "GET", base, f'/api/admin/content-types/package2_tree/entries/{child["id"]}')
                    assert rebased["parent_id"] is None and rebased["menu_order"] == 9
                    page.get_by_test_id(f'entry-quick-edit-btn-{child["id"]}').click()
                    page.get_by_test_id("quick-edit-title").fill("Discard me")
                    page.keyboard.press("Escape")
                    confirm_dialog(page)
                    expect(page.get_by_test_id("quick-edit-modal")).to_be_hidden()
                    page.get_by_test_id(f'entry-quick-edit-btn-{child["id"]}').click()
                    expect(page.get_by_test_id("quick-edit-title")).to_have_value("Rebased child")
                    page.keyboard.press("Escape")
                    checks["quick_edit_412_hierarchy_and_discard"] = "PASS"
                    page.goto(base + "/admin/#/media")
                    page.get_by_role("searchbox", name="Search media", exact=True).fill("orange")
                    expect(page.get_by_role("button", name="View image details: zebra.png", exact=True)).to_be_visible()
                    expect(page.get_by_role("button", name="View image details: apple.png", exact=True)).to_have_count(0)
                    page.get_by_role("button", name="View image details: zebra.png", exact=True).click()
                    expect(page.get_by_label("Title", exact=True)).to_have_value("Sunset")
                    page.get_by_label("Title", exact=True).fill("Local metadata draft")
                    api_json(ctx, "PATCH", base, path, {"title": "Concurrent metadata"}, csrf, {"If-Match": '"mv2"'})
                    page.get_by_role("button", name="Save metadata", exact=True).click()
                    expect(page.get_by_text("Metadata changed. Your draft is retained; review it before saving again.", exact=True)).to_be_visible()
                    expect(page.get_by_label("Title", exact=True)).to_have_value("Local metadata draft")
                    page.get_by_role("button", name="Save metadata", exact=True).click()
                    expect(page.get_by_text("Saved media metadata.", exact=True)).to_be_visible()
                    metadata = api_json(ctx, "GET", base, path)
                    assert metadata["metadata_version"] == 4 and metadata["version"] == image["version"]
                    checks["metadata_ui_412_preserves_draft"] = "PASS"
                    page.set_viewport_size({"width": 390, "height": 844})
                    expect(page.get_by_test_id("media-details-drawer")).to_be_visible()
                    page.screenshot(path=str(artifacts / "media-mobile.png"), full_page=True)
                    checks["media_search_metadata_mobile_drawer"] = "PASS"
                    page.goto(base + "/admin/#/dashboard")
                    expect(page.get_by_role("link", name="View site ↗")).to_be_visible()
                    expect(page.get_by_text("Recent drafts & edits", exact=True)).to_be_visible()
                    checks["dashboard_and_site_link"] = "PASS"
                    current = api_json(ctx, "GET", base, entry_path)
                    api_json(ctx, "POST", base, entry_path + "/publication", {"status": "published"}, csrf, {"If-Match": f'"v{current["version"]}"'})
                    assert ctx.request.get(base + f'/media/{image["id"]}/file').status == 200
                    current = api_json(ctx, "GET", base, entry_path)
                    api_json(ctx, "POST", base, entry_path + "/trash", {}, csrf, {"If-Match": f'"v{current["version"]}"'})
                    assert ctx.request.get(base + f'/media/{image["id"]}/file').status == 404
                    result = api_json(ctx, "POST", base, "/api/admin/content-types/post/trash/empty", {}, csrf, {"X-Confirm-Purge": "true"})
                    assert result["purged_count"] == 1
                    checks["publish_revoke_acl_and_empty_trash"] = "PASS"
                    unused = media[1]
                    result = api_json(ctx, "POST", base, "/api/admin/media/bulk-delete", {"items": [{"id": unused["id"], "expected_generation": unused["generation"], "expected_version": unused["version"]}, {"id": image["id"], "expected_generation": image["generation"], "expected_version": image["version"]}]}, csrf)
                    assert unused["id"] in result["deleted"] and any(pin["id"] == image["id"] for pin in result["pinned"])
                    checks["bulk_delete_keeps_pinned_images"] = "PASS"
                    assert not errors, errors
                    (artifacts / "summary.json").write_text(json.dumps(checks, indent=2) + "\n")
                    print(json.dumps(checks, indent=2))
                finally:
                    (artifacts / "summary.json").write_text(json.dumps(checks, indent=2) + "\n")
                    browser.close()
        finally:
            stop_server(proc)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=pathlib.Path)
    parser.add_argument("--artifact-dir", required=True, type=pathlib.Path)
    args = parser.parse_args()
    run(args.binary.resolve(), args.artifact_dir.resolve())
