#!/usr/bin/env python3
"""Real Chrome + native binary acceptance on an automatically removed isolated site."""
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
import hashlib
import shutil
import pathlib
import subprocess
import os
import re
import time
import urllib.request
import tempfile
from playwright.sync_api import expect, sync_playwright
from editor_studio_tabs_e2e import check_tabs, edit_nested_text, pending_recovery, example_draft
from e2e_helpers import admin_login, api_json, free_port, stop_server, make_png, confirm_dialog

ROOT = pathlib.Path(__file__).resolve().parents[4]


def start_server(binary, root, artifacts):
    root = root.resolve()
    port = free_port()
    base = f"http://127.0.0.1:{port}"
    env = os.environ.copy()
    env.update(OPENDASH_SITE_ROOT=str(root), OPENDASH_DB_PATH=str(root / "database/opendash.sqlite"), OPENDASH_PORT=str(port))
    env.pop("OPENDASH_PUBLIC_ORIGIN", None)
    with (artifacts / "server.log").open("wb") as log:
        proc = subprocess.Popen([str(binary)], env=env, stdout=log, stderr=log)
    try:
        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            if proc.poll() is not None:
                raise AssertionError(f"Server exited: {proc.returncode}")
            try:
                with urllib.request.urlopen(base + "/api/health", timeout=1) as response:
                    if response.status == 200:
                        return proc, base
            except (OSError, TimeoutError):
                time.sleep(0.2)
        raise AssertionError("Isolated server startup exceeded 120 seconds")
    except BaseException:
        stop_server(proc)
        raise


def block(kind, identifier, props=None, children=None, meta=None):
    payload = {"id": identifier}
    if props:
        payload["props"] = props
    if meta:
        payload["meta"] = meta
    header = json.dumps(payload, ensure_ascii=True, separators=(",", ":")).replace("<", "\\u003c").replace(">", "\\u003e").replace("--", "\\u002d\\u002d")
    if children is None:
        return f"<!-- od:{kind} {header} /-->"
    return f"<!-- od:{kind} {header} -->\n{children}\n<!-- /od:{kind} -->"


def flat(document):
    result = []
    def walk(nodes, parent=None):
        for node in nodes:
            result.append((node, parent))
            walk(node.get("children", []), node["id"])
    walk(document["blocks"])
    return result


def snapshot(document):
    return {node["id"]: {"block_id": node["block_id"], "parent": parent,
            "props": node.get("props", {}), "meta": node.get("meta", {})}
            for node, parent in flat(document)}


def projected_editor(page):
    frame = page.frame_locator("iframe.tox-edit-area__iframe").first
    expect(frame.locator("[data-od-shell]").first).to_be_visible(timeout=45000)
    return frame


def _click_publish_box_save(page):
    draft_btn = page.get_by_test_id("publish-box-save-draft")
    if draft_btn.count():
        draft_btn.click()
    else:
        page.get_by_test_id("publish-box-primary-action").click()


def save_editor(page):
    with page.expect_response(lambda response: "/composite" in response.url and response.request.method == "PUT") as response:
        _click_publish_box_save(page)
    assert response.value.status == 200, response.value.text()
    expect(page.locator("header.od-topbar")).not_to_contain_text("Unsaved changes", timeout=20000)


def dom_checks(page, base, artifacts, media):
    fixture = artifacts / "browser-fixture.js"
    subprocess.run(["node", str(ROOT / "cms/admin/scripts/test-mixed-body-editor.mjs"), "--browser-bundle", str(fixture)], cwd=ROOT, check=True, capture_output=True)
    page.route("**/__mixed_fixture", lambda route: route.fulfill(content_type="text/html", body='<!doctype html><textarea id="fixture"></textarea>'))
    page.goto(base + "/__mixed_fixture")
    page.add_script_tag(path=str(fixture))
    bundle = next((ROOT / "cms/admin/dist/assets").glob("tinyMceBundle-*.js")).name
    result = page.evaluate(DOM_CHECKS, {"bundle": bundle, "media": media["id"], "readable": "/uploads/" + media["original_relative_path"]})
    page.evaluate("tinymce.remove()")
    return result

DOM_CHECKS = 'async ({bundle, media, readable})=>{\n const F=MixedBodyFixture;\n const text=\'<p>Hello <strong>world</strong></p>\';\n const source=\'<!-- od:core/section {"id":"section-one"} --><!-- od:core/row {"id":"row-one"} --><!-- od:core/column {"id":"column-one"} --><!-- od:core/text {"id":"text-one"} -->\\n\'+text+\'\\n<!-- /od:core/text --><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->\';\n const catalog=[\'section\',\'row\',\'column\',\'text\'].map(name=>({block_id:\'core/\'+name,status:\'active\',declaration_state:\'declared\',schema:{id:\'core/\'+name,title:name,supports_children:name!==\'text\',allowed_children:name===\'row\'?[\'core/column\']:name===\'section\'?[\'core/row\']:[\'*\'],fields:name===\'text\'?[{type:\'richtext\',key:\'content\',label:\'Content\'}]:[]}}));\n const projection=F.projectMixedBody(source,catalog);\n const tiny=(await import(\'/assets/\'+bundle)).default;\n const [editor]=await tiny.init({target:document.querySelector(\'#fixture\'),license_key:\'gpl\',skin_url:\'default\',content_css:\'default\',menubar:false,editable_root:false,noneditable_class:\'od-builder-protected\',editable_class:\'od-builder-editable\',extended_valid_elements:\'div[class|contenteditable|data-od-shell|data-od-slot]\'});\n editor.setContent(projection.html); F.bindProjection(projection,editor.getBody());\n if(F.extractMixedBody(projection,editor.getBody())!==source)throw Error(\'No-op changed canonical source\');\n const slot=projection.slots.find(s=>s.block?.payload.id===\'text-one\');\n editor.getBody().querySelector(\'[data-od-slot="\'+slot.token+\'"]\').innerHTML=\'<p>Edited <em>text</em></p>\';\n const changed=F.extractMixedBody(projection,editor.getBody());\n if(!changed.includes(\'<p>Edited <em>text</em></p>\')||!changed.includes(\'"id":"section-one"\'))throw Error(\'Edit failed\');\n const before=projection.slots[0];editor.getBody().querySelector(\'[data-od-slot="\'+before.token+\'"]\').innerHTML=\'<p>Added before</p>\';\n const added=F.extractMixedBody(projection,editor.getBody());\n const fixtureDoc=F.prepareBodyForStudio(added,catalog);\n if(fixtureDoc.blocks[0].block_id!==\'core/text\'||fixtureDoc.blocks[1].id!==\'section-one\')throw Error(\'Wrong wrap position\');\n const readableSource=\'<!-- od:core/text {"id":"readable-text"} -->\\n<p>Readable image <img src="\'+readable+\'" data-od-media-id="\'+media+\'" alt="Keep image"></p>\\n<!-- /od:core/text -->\';\n await F.resolveMixedBodyMedia(readableSource);\n const readableProjection=F.projectMixedBody(readableSource,catalog);\n editor.setContent(readableProjection.html);F.bindProjection(readableProjection,editor.getBody());\n const imageSlot=readableProjection.slots.find(s=>s.block?.payload.id===\'readable-text\');\n editor.getBody().querySelector(\'[data-od-slot="\'+imageSlot.token+\'"] p\').append(\' edited\');\n const readableResult=F.extractMixedBody(readableProjection,editor.getBody());\n if(!readableResult.includes(\'/media/\'+media+\'/file\')||!readableResult.includes(\' edited\'))throw Error(\'Readable image lost\');\n editor.setContent(projection.html);F.bindProjection(projection,editor.getBody());\n const parts=F.splitTextHtml(\'<p><strong>\'+(\'α😀\'.repeat(700000))+\'</strong></p>\');\n if(parts.length<2||parts.some(x=>Array.from(x).length>F.TEXT_CHARS||new TextEncoder().encode(x).length>4194304))throw Error(\'Chunk budget\');\n if(parts.map(x=>new DOMParser().parseFromString(x,\'text/html\').body.textContent).join(\'\')!==\'α😀\'.repeat(700000))throw Error(\'Chunk data loss\');\n editor.getBody().querySelector(\'[data-od-shell]\').remove();let refused=false;try{F.extractMixedBody(projection,editor.getBody())}catch{refused=true}if(!refused)throw Error(\'Deleted shell accepted\');\n return {noop:true,edit:true,wrap:true,unicode_chunks:parts.length,deleted_shell_refused:refused,readable_image_preserved:true};\n}'


def check_chunk_error_and_posts_page_ux(ctx, page, base, csrf, entry, checks):
    chunk_pattern = "**/assets/tinyMceBundle-*.js"
    def fail_chunk(route):
        route.fulfill(status=404, content_type="text/plain", body="Missing stale chunk")
    page.goto("about:blank")
    page.route(chunk_pattern, fail_chunk)
    try:
        page.goto(base + f'/admin/#/pages/{entry["id"]}/edit')
        expect(page.get_by_test_id("tinymce-editor-error")).to_be_visible(timeout=20000)
        expect(page.get_by_test_id("tinymce-editor-reload")).to_be_visible()
        assert page.locator('[data-testid="tinymce-editor"] textarea').evaluate(
            "el => el.getBoundingClientRect().width <= 2 && !el.value.includes('od-builder-editable')"
        )
    finally:
        page.unroute(chunk_pattern, fail_chunk)
    page.get_by_test_id("tinymce-editor-reload").click()
    projected_editor(page)
    checks["tinymce_stale_chunk_and_hidden_fallback"] = "PASS"

    csrf = api_json(ctx, "GET", base, "/auth/me")["csrf_token"]
    reading_res = ctx.request.get(base + "/api/admin/settings/reading")
    assert reading_res.status == 200
    api_json(
        ctx, "PUT", base, "/api/admin/settings/reading",
        {"homepage_page_id": None, "posts_page_id": entry["id"]},
        csrf, {"If-Match": reading_res.headers["etag"]},
    )
    page.goto("about:blank")
    page.goto(base + f'/admin/#/pages/{entry["id"]}/edit')
    expect(page.get_by_test_id("single-edit-posts-page-banner")).to_be_visible(timeout=20000)
    page.get_by_test_id("single-edit-posts-page-open-studio").click()
    expect(page).to_have_url(re.compile(r"#/studio/templates/archive"), timeout=20000)
    checks["posts_page_banner_opens_studio_archive"] = "PASS"

    page.goto(base + f'/{entry["slug"]}')
    bar = page.locator("#od-admin-bar")
    expect(bar).to_be_visible(timeout=20000)
    bar.locator("summary", has_text="Edit Templates").click()
    expect(bar.locator('a[href*="/admin/#/studio/templates/archive%3Atype%3Apost"]')).to_be_visible()
    expect(bar.locator('a[href*="/admin/#/studio/templates/part%3Aheader"]')).to_be_visible()
    expect(bar.locator('a[href*="/admin/#/studio/templates/part%3Afooter"]')).to_be_visible()
    checks["archive_admin_bar_edit_templates"] = "PASS"


def run(binary, artifacts):
    artifacts.mkdir(parents=True, exist_ok=True)
    checks = {}
    with tempfile.TemporaryDirectory(prefix="opendash-tinymce-") as directory:
        proc, base = start_server(binary, pathlib.Path(directory), artifacts)
        try:
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch(channel="chrome", headless=True)
                ctx = browser.new_context(viewport={"width": 1440, "height": 1000})
                errors, external = [], []
                ctx.route("**/*", lambda route: route.continue_() if route.request.url.startswith(base) or route.request.url.startswith("blob:") else (external.append(route.request.url), route.abort()))
                api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Tiny-Disposable-123!"}, expected=201)
                csrf = admin_login(ctx, base, "admin", "Tiny-Disposable-123!", cms_locale="en")
                image_response = ctx.request.post(base + "/api/admin/media", headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "image/png", "X-File-Name": "roundtrip.png"}, data=make_png(75))
                assert image_response.status == 201, image_response.text()
                media_asset = image_response.json()
                media = media_asset["id"]
                pattern = api_json(ctx, "POST", base, "/api/admin/patterns", {"title": "Keep dynamic pattern", "slug": "keep-pattern"}, csrf, expected=201)
                pattern_doc = {"schema_version": 1, "blocks": [{"id": "pattern-text", "block_id": "core/text", "props": {"content": "<p>Dynamic pattern output</p>"}}]}
                api_json(ctx, "PUT", base, f'/api/admin/entries/pattern/{pattern["id"]}/builder', pattern_doc, csrf, {"If-Match": f'"v{pattern["version"]}"'})
                picture = f'<p><img src="/media/{media}/file" data-od-media-id="{media}" alt="Text image"></p>'
                text = block("core/text", "text-one", {"align": {"desktop": "left", "mobile": "center"}}, "<p>Roundtrip text initial</p>" + picture)
                widgets = block("core/image", "image-one", {"image": media, "alt": "Keep image"}) + block("core/pattern-ref", "pattern-one", {"pattern_id": str(pattern["id"])})
                raw = block("core/section", "section-one", children=block("core/row", "row-one", children=block("core/column", "column-one", {"span": {"desktop": 12, "mobile": 12}}, text + widgets)), meta={"name": "Keep section", "class_name": "keep-layout"})
                schema = api_json(ctx, "GET", base, "/api/admin/content-types/page/entry-table")["schema_token"]
                entry = api_json(ctx, "POST", base, "/api/admin/content-types/page/entries/composite", {"expected_schema_token": schema, "title": "TinyMCE roundtrip", "slug": "tinymce-roundtrip", "locale": "vi", "publication_status": "published", "content_mode": "builder", "values": {"body": raw}}, csrf, expected=201)["entry"]
                entry_path = f'/api/admin/content-types/page/entries/{entry["id"]}'
                builder_path = f'/api/admin/entries/page/{entry["id"]}/builder'
                original = snapshot(api_json(ctx, "GET", base, builder_path)["document"])
                page = ctx.new_page()
                page.set_default_timeout(45000)
                page.on("pageerror", lambda error: errors.append(str(error)))
                checks["browser_dom_interoperability"] = dom_checks(page, base, artifacts, media_asset)
                example_draft(ctx, page, base, csrf, schema, artifacts, checks)
                for index in range(3):
                    page.goto(base + f'/admin/#/pages/{entry["id"]}/edit')
                    frame = projected_editor(page)
                    if index == 0:
                        page.screenshot(path=str(artifacts / "editor-desktop.png"), full_page=True)
                        check_tabs(page, frame, raw)
                        checks["ten_tab_cycles_and_invalid_source"] = "PASS"
                    edit_nested_text(page, frame, index)
                    # New HTML stays separate from the protected Section subtree.
                    first = frame.locator("[data-od-slot]").first
                    first.fill(f"Added before layout {index}")
                    save_editor(page)
                    current = api_json(ctx, "GET", base, entry_path)
                    assert f"Roundtrip text edited {index}" in current["values"]["body"]
                    assert f"Added before layout {index}" in current["values"]["body"]
                    assert "data-od-shell" not in current["values"]["body"]
                    assert "data-od-slot" not in current["values"]["body"]
                    page.get_by_test_id("open-ux-builder-toolbar").click()
                    page.get_by_test_id("studio-builder-core").wait_for(state="attached")
                    back = page.get_by_test_id("studio-inline-back-btn")
                    if back.count():
                        back.click()
                    expect(page.get_by_test_id("studio-tree-node-section-one")).to_be_visible(timeout=30000)
                    # Edit actual Studio HTML field; force an explicit Builder save on each cycle.
                    for identifier in ["section-one", "row-one", "column-one"]:
                        ancestor = page.get_by_test_id(f"studio-tree-node-{identifier}")
                        toggles = ancestor.locator('button[aria-expanded="false"]')
                        if toggles.count():
                            toggles.first.click()
                    row = page.get_by_test_id("studio-tree-node-text-one")
                    item = row.get_by_role("treeitem")
                    item.scroll_into_view_if_needed()
                    item.focus()
                    item.dblclick()
                    source = page.locator('textarea[aria-label="Content"]').first
                    expect(source).to_be_visible(timeout=30000)
                    source.fill(f"<p>Roundtrip text Studio {index}</p>" + picture)
                    save = page.get_by_test_id("studio-save-btn")
                    if not save.count():
                        save = page.get_by_test_id("studio-save-draft-btn")
                    with page.expect_response(lambda response: response.url.endswith("/builder") and response.request.method == "PUT") as saved:
                        save.click()
                    assert saved.value.status == 200, saved.value.text()
                    opened = api_json(ctx, "GET", base, builder_path)
                    assert opened["public_url"] == "/tinymce-roundtrip"
                    public_link = page.get_by_test_id("studio-sidebar-footer").get_by_role("link", name="Open public page")
                    expect(public_link).to_have_attribute("href", base + opened["public_url"])
                    response = ctx.request.get(base + opened["public_url"])
                    assert response.ok and f"Roundtrip text Studio {index}" in response.text()
                    checks["studio_saved_public_link"] = "PASS"
                    actual = snapshot(opened["document"])
                    assert [identifier for identifier in actual if identifier in original] == list(original), "Existing block order changed"
                    all_ids = [node["id"] for node, _parent in flat(opened["document"])]
                    assert len(all_ids) == len(set(all_ids)), "Duplicate Builder IDs"
                    assert f"Roundtrip text Studio {index}" in actual["text-one"]["props"]["content"]
                    for identifier, expected in original.items():
                        assert actual[identifier]["block_id"] == expected["block_id"]
                        assert actual[identifier]["parent"] == expected["parent"]
                        assert actual[identifier]["meta"] == expected["meta"]
                        for key, value in expected["props"].items():
                            if key != "content":
                                assert actual[identifier]["props"].get(key) == value, (identifier, key)
                    assert actual["pattern-one"]["props"]["pattern_id"] == str(pattern["id"])
                    checks[f"roundtrip_{index + 1}_structure_refs_and_text"] = "PASS"
                    print(f"PASS roundtrip {index + 1}", flush=True)
                # FC08: use the actual HTML source as the baseline, including whitespace.
                opener = page.get_by_test_id("studio-open-richtext-btn")
                source = page.locator('textarea[aria-label="Content"]').first
                html = '<p>Gốm  <a href="/guide">Guide</a></p>\n' + picture
                source.fill(html)
                expect(source).to_have_value(html)
                expect(page.locator('[data-studio-field-scroll] a[href="/guide"]')).to_have_count(0)
                opener.click()
                modal = page.get_by_test_id("studio-richtext-lightbox")
                body = modal.frame_locator("iframe.tox-edit-area__iframe").first.locator("body")
                expect(body).to_be_editable(timeout=30000)
                expect(body.locator('a[href="/guide"]')).to_have_text('Guide')
                expect(body.locator('img[alt="Text image"]')).to_have_count(1)
                body.fill("Cancelled popup text")
                modal.get_by_role("button", name="Cancel", exact=True).click()
                confirm_dialog(page, expected_substring="Discard")
                expect(modal).to_be_hidden()
                expect(opener).to_be_focused()
                expect(source).to_have_value(html)
                opener.click()
                expect(body).to_be_editable(timeout=30000)
                body.locator('p').first.click()
                # Dispatch an HTML paste without modifying the system clipboard.
                body.evaluate("""el => {
                    const transfer = new DataTransfer();
                    transfer.setData('text/html', '<strong>Applied popup text</strong>');
                    transfer.setData('text/plain', 'Applied popup text');
                    el.dispatchEvent(new ClipboardEvent('paste', {
                        bubbles: true, cancelable: true, clipboardData: transfer
                    }));
                }""")
                expect(body).to_contain_text("Applied popup text")
                modal.get_by_role("button", name="Undo", exact=True).click()
                expect(body).not_to_contain_text("Applied popup text")
                modal.get_by_role("button", name="Redo", exact=True).click()
                expect(body).to_contain_text("Applied popup text")
                modal.get_by_test_id("studio-richtext-apply").click()
                expect(modal).to_be_hidden()
                expect(opener).to_be_focused()
                applied = source.input_value()
                assert "Applied popup text" in applied and '/guide' in applied and media in applied
                checks["studio_html_popup_cancel_apply"] = "PASS"
                checks["studio_popup_paste_undo_link_image_focus"] = "PASS"
                # Explicitly persist the applied Studio buffer before leaving the dirty workspace.
                with page.expect_response(lambda response: response.url.endswith("/builder") and response.request.method == "PUT") as applied_save:
                    page.get_by_test_id("studio-save-btn").click()
                assert applied_save.value.status == 200, applied_save.value.text()
                page.goto(base + f'/admin/#/pages/{entry["id"]}/edit')
                projected_editor(page)
                current = api_json(ctx, "GET", base, entry_path)
                original_body = current["values"]["body"]
                assert "Applied popup text" in original_body and "/guide" in original_body and media in original_body
                assert "<!-- od:core/text" in original_body and "<!-- /od:core/text" in original_body
                save_editor(page)
                assert api_json(ctx, "GET", base, entry_path)["values"]["body"] == original_body
                checks["editor_noop_exact_body"] = "PASS"
                # Structural damage must not issue a composite save or overwrite the server.
                page.evaluate("""() => { const e=tinymce.get().find(e=>e.getBody()?.querySelector('[data-od-shell]')); e.getBody().querySelector('[data-od-shell]').remove();e.dispatch('input'); }""")
                _click_publish_box_save(page)
                expect(page.get_by_text("The last edit could not be saved. Undo it or restore the last valid content.")).to_be_visible()
                assert api_json(ctx, "GET", base, entry_path)["values"]["body"] == original_body
                page.get_by_role("button", name="Restore last valid content", exact=True).click()
                checks["protected_block_deletion_refused"] = "PASS"
                details = api_json(ctx, "GET", base, f"/api/admin/media/{media}")
                assert any(pin["entity_id"] == str(entry["id"]) for pin in details["pins"])
                checks["mixed_text_image_media_pins"] = "PASS"
                page.set_viewport_size({"width": 390, "height": 844})
                assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), "mobile overflow"
                page.screenshot(path=str(artifacts / "editor-mobile.png"), full_page=True)
                checks["mobile_no_horizontal_overflow"] = "PASS"
                # Fault injection verifies the shared TinyMCE draft reaches existing RAM recovery.
                page.set_viewport_size({"width": 1440, "height": 1000})
                projected_editor(page)
                marker = "Retained TinyMCE fault draft"
                page.frame_locator("iframe.tox-edit-area__iframe").first.locator("[data-od-slot]").first.fill(marker)
                route_pattern = f"**/api/admin/content-types/page/entries/{entry['id']}/composite"
                for status in [412, 401]:
                    def reject(route, _request, code=status):
                        route.fulfill(status=code, content_type="application/json", body=json.dumps({"error": "Injected save failure"}))
                    page.route(route_pattern, reject)
                    with page.expect_response(lambda response: response.url.endswith("/composite") and response.request.method == "PUT") as rejected:
                        _click_publish_box_save(page)
                    assert rejected.value.status == status
                    page.unroute(route_pattern, reject)
                    if status == 412:
                        expect(page.get_by_text("Version or schema conflict (412). Your draft is retained for resolution.")).to_be_visible()
                        assert marker in page.frame_locator("iframe.tox-edit-area__iframe").first.locator("body").inner_text()
                    else:
                        expect(page.get_by_label("Username", exact=True)).to_be_visible()
                        page.get_by_label("Username", exact=True).fill("admin")
                        page.get_by_label("Password", exact=True).fill("Tiny-Disposable-123!")
                        page.get_by_role("button", name="Sign in", exact=True).click()
                        projected_editor(page)
                        assert marker in page.frame_locator("iframe.tox-edit-area__iframe").first.locator("body").inner_text()
                    checks[f"http_{status}_draft_retained"] = "PASS"
                assert api_json(ctx, "GET", base, entry_path)["values"]["body"] == original_body
                pending_recovery(page, base, entry["id"], original_body, checks)
                assert api_json(ctx, "GET", base, entry_path)["values"]["body"] == original_body
                check_chunk_error_and_posts_page_ux(ctx, page, base, csrf, entry, checks)
                assert not external, external
                assert not errors, errors
                checks["packaged_same_origin_assets_no_external_requests"] = "PASS"
                checks["browser_runtime_errors"] = errors
                checks["binary"] = str(binary)
                (artifacts / "results.json").write_text(json.dumps(checks, indent=2))
                print(json.dumps(checks), flush=True)
                ctx.close()
                browser.close()
        finally:
            stop_server(proc)


def packaged_smoke(binary, artifacts):
    artifacts.mkdir(parents=True, exist_ok=True)
    dist = ROOT / "cms/admin/dist"
    hidden = ROOT / "cms/admin/.tinymce-dist-smoke"
    assert not hidden.exists(), "Previous smoke directory needs recovery"
    expected = {"/admin/": (dist / "index.html").read_bytes()}
    expected.update({"/" + path.relative_to(dist).as_posix(): path.read_bytes()
                     for path in (dist / "assets").rglob("*") if path.is_file()})
    with tempfile.TemporaryDirectory(prefix="opendash-tinymce-packaged-") as directory:
        detached = pathlib.Path(directory).resolve()
        (detached / "site").mkdir()
        executable = detached / "opendash"
        shutil.copy2(binary, executable)
        proc = None
        dist.rename(hidden)
        try:
            proc, base = start_server(executable, detached / "site", artifacts)
            for path, payload in expected.items():
                with urllib.request.urlopen(base + path, timeout=30) as response:
                    assert response.status == 200
                    assert response.read() == payload, f"Embedded asset differs: {path}"
            result = {"source_dist_hidden": True, "detached_executable": True,
                      "embedded_assets_verified": len(expected), "result": "PASS",
                      "binary_sha256": hashlib.sha256(executable.read_bytes()).hexdigest()}
            (artifacts / "results.json").write_text(json.dumps(result, indent=2))
            print(json.dumps(result), flush=True)
        finally:
            if proc is not None:
                stop_server(proc)
            hidden.rename(dist)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=pathlib.Path)
    parser.add_argument("--artifacts", required=True, type=pathlib.Path)
    parser.add_argument("--packaged-smoke", action="store_true")
    options = parser.parse_args()
    action = packaged_smoke if options.packaged_smoke else run
    action(options.binary.resolve(), options.artifacts.resolve())
