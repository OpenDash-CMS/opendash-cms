#!/usr/bin/env python3
"""Package 3 Chrome acceptance on a disposable site; never touches Owner runtime."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import io
import json
import pathlib
import tempfile
import zipfile
from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, launch_server, stop_server, make_png, confirm_dialog


def theme_zip(version):
    manifest = {"manifest_version": 1, "theme_id": "studio-polish-test", "name": "Studio Polish Test", "version": version,
                "description": "A studio acceptance theme", "screenshot": "assets/screenshot.png", "assets": ["assets/screenshot.png"],
                "templates": [{"kind": "index", "file": "index.html"}]}
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as package:
        package.writestr("theme.json", json.dumps(manifest))
        package.writestr("index.html", "<main>Studio acceptance</main>")
        package.writestr("assets/screenshot.png", make_png(17))
    return out.getvalue()


def assert_error(ctx, base, path, csrf, version, expected):
    response = ctx.request.delete(base + path, headers={"Origin": base, "X-CSRF-Token": csrf, "If-Match": f'"v{version}"'})
    assert response.status == expected, (response.status, response.text())


def run(binary, artifacts):
    artifacts.mkdir(parents=True, exist_ok=True)
    checks = {}
    with tempfile.TemporaryDirectory(prefix="opendash-studio-polish-") as directory:
        process, base = launch_server(binary, pathlib.Path(directory))
        try:
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch(channel="chrome", headless=True)
                ctx = browser.new_context(viewport={"width": 1440, "height": 1000})
                api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Studio-Polish-Password-123!"}, expected=201)
                csrf = admin_login(ctx, base, "admin", "Studio-Polish-Password-123!", cms_locale="en")
                themes = api_json(ctx, "GET", base, "/api/admin/themes")
                starter_id = themes["selection"]["revision_id"]
                starter = next(item for item in themes["revisions"] if item["revision_id"] == starter_id)
                assert starter["name"] and starter["description"] and starter["created_at"]
                assert starter["screenshot_url"].startswith(("/themes/", "/theme/package/"))
                assert ctx.request.get(base + starter["screenshot_url"]).status == 200
                assert not any(key in starter for key in ["manifest_json", "file_digests", "provenance_json", "path"])
                checks["bounded_theme_presentation"] = "PASS"

                revisions = []
                for version in ["1.0.0", "1.0.1"]:
                    response = ctx.request.post(base + "/api/admin/themes", headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/zip"}, data=theme_zip(version))
                    assert response.status == 201, response.text()
                    revisions.append(response.json()["revision_id"])
                before = api_json(ctx, "GET", base, "/api/admin/themes")
                root = "/api/admin/themes/studio-polish-test/revisions/"
                assert_error(ctx, base, root + revisions[0], csrf, before["version"] + 1, 412)
                assert_error(ctx, base, "/api/admin/themes/wrong-owner/revisions/" + revisions[0], csrf, before["version"], 404)
                api_json(ctx, "PUT", base, "/api/admin/themes/active", {"revision_id": revisions[1]}, csrf, {"If-Match": f'"v{before["version"]}"'})
                active = api_json(ctx, "GET", base, "/api/admin/themes")
                assert_error(ctx, base, root + revisions[1], csrf, active["version"], 409)
                assert_error(ctx, base, "/api/admin/themes/opendash-starter/revisions/" + starter_id, csrf, active["version"], 409)
                deleted = api_json(ctx, "DELETE", base, root + revisions[0], csrf=csrf, extra={"If-Match": f'"v{active["version"]}"'})
                assert not any(item["revision_id"] == revisions[0] for item in deleted["revisions"])
                assert deleted["version"] == active["version"] + 1
                checks["revision_ownership_cas_active_starter_guards"] = "PASS"
                api_json(ctx, "PUT", base, "/api/admin/themes/active", {"revision_id": starter_id}, csrf, {"If-Match": f'"v{deleted["version"]}"'})
                api_json(ctx, "POST", base, "/api/admin/users", {"username": "editor", "password": "Studio-Editor-Password-123!", "role": "editor"}, csrf, expected=201)
                editor_ctx = browser.new_context()
                editor_csrf = admin_login(editor_ctx, base, "editor", "Studio-Editor-Password-123!")
                assert_error(editor_ctx, base, root + revisions[1], editor_csrf, deleted["version"] + 1, 403)
                editor_ctx.close()
                checks["revision_editor_rbac"] = "PASS"

                page = ctx.new_page()
                errors = []
                page.on("pageerror", lambda error: errors.append(str(error)))
                page.goto(base + "/admin/#/appearance/themes")
                expect(page.get_by_test_id("themes-panel")).to_be_visible()
                expect(page.get_by_alt_text("Preview of OpenDash Starter").first).to_be_visible()
                expect(page.get_by_text("An editorial blog theme built 100% with OpenDash Core blocks.")).to_be_visible()
                assert page.get_by_test_id("themes-panel").get_by_text("SHA", exact=False).count() == 0
                page.screenshot(path=str(artifacts / "theme-cards.png"))
                checks["theme_cards_metadata"] = "PASS"
                page.get_by_test_id("themes-workspace-tabs-import").click()
                expect(page.get_by_test_id("blueprint-import-section")).to_be_visible()
                checks["blueprint_import_tab_visible"] = "PASS"
                page.goto(base + '/admin/#/appearance/themes/install')
                page.route('**/api/admin/themes/active', lambda route: route.fulfill(status=412, content_type='application/json', body=json.dumps({'error': 'Concurrent theme selection'})) if route.request.method == 'PUT' else route.continue_())
                page.get_by_label('Activate after installation').check()
                page.get_by_test_id('themes-upload').set_input_files({'name': 'studio-test.zip', 'mimeType': 'application/zip', 'buffer': theme_zip('1.0.2')})
                page.get_by_test_id('themes-upload-submit').click()
                expect(page.get_by_text('Theme installed, but activation failed. The installed version is retained; retry activation or choose it from Installed themes.', exact=True)).to_be_visible()
                assert any(item['version'] == '1.0.2' for item in api_json(ctx, 'GET', base, '/api/admin/themes')['revisions'])
                page.unroute('**/api/admin/themes/active')
                checks['install_success_activation_failure_is_visible'] = 'PASS'

                page.goto(base + "/admin/#/patterns/new")
                page.get_by_role("textbox", name="Pattern title", exact=True).fill("Studio quick pattern")
                page.get_by_role("button", name="Create & open in Visual Studio", exact=True).click()
                expect(page).to_have_url(__import__('re').compile(r"studio/entry/pattern/\d+"))
                expect(page.get_by_test_id("studio-workspace")).to_be_visible()
                checks["one_step_pattern_creation"] = "PASS"
                page.get_by_test_id("studio-open-pattern-library").click()
                dialog = page.get_by_test_id("pattern-library-overlay")
                expect(dialog.get_by_role("tab", name="Theme patterns", exact=True)).to_be_visible()
                assert any(item['title'] == 'Studio quick pattern' for item in api_json(ctx, 'GET', base, '/api/admin/patterns')['items'])
                dialog.get_by_role("tab", name="Synced patterns", exact=True).click()
                expect(dialog.get_by_role('tab', name='Synced patterns', exact=True)).to_have_attribute('aria-selected', 'true')
                expect(dialog.get_by_text("Studio quick pattern", exact=True)).to_be_visible()
                dialog.get_by_role("button", name="Close pattern library", exact=True).click()
                checks["two_pattern_sources"] = "PASS"

                entry = api_json(ctx, "POST", base, "/api/admin/content-types/page/entries", {"title": "Studio long page", "slug": "studio-long-page", "values": {}}, csrf, expected=201)
                doc = {"schema_version": 1, "blocks": [{"id": "studio-section", "block_id": "core/section", "children": [{"id": "studio-row", "block_id": "core/row", "children": [{"id": "studio-column", "block_id": "core/column", "children": [{"id": "studio-text", "block_id": "core/text", "props": {"content": "".join(f"<p>Long preview line {index}</p>" for index in range(100))}}]}]}]}]}
                api_json(ctx, "PUT", base, f'/api/admin/entries/page/{entry["id"]}/builder', doc, csrf, {"If-Match": '"v1"'})
                page.goto(base + f'/admin/#/studio/entry/page/{entry["id"]}')
                frame_element = page.locator("iframe#canvas")
                expect(frame_element).to_be_visible()
                frame = frame_element.element_handle().content_frame()
                expect(frame.locator("body")).to_contain_text("Long preview line 99")
                frame.evaluate("window.__studioIdentity='same-window';window.scrollTo(0,400)")
                page.evaluate("window.__studioFrame=document.querySelector('iframe#canvas')")
                # An authenticated parent message still cannot smuggle scripts/handlers through a swap.
                nonce = frame.locator('meta[name="od-studio-nonce"]').get_attribute("content")
                page.evaluate("({nonce})=>document.querySelector('iframe#canvas').contentWindow.postMessage({type:'od-studio-swap',nonce,html:'<body><script>window.__unsafe=1</script><div onclick=\"window.__unsafe=2\">Safe swap</div><div style=\"height:3000px\"></div></body>'},'*')", {"nonce": nonce})
                expect(frame.locator("body")).to_contain_text("Safe swap")
                assert frame.evaluate("window.__unsafe === undefined && document.querySelector('script') === null && document.querySelector('[onclick]') === null")
                assert frame.evaluate("window.__studioIdentity") == "same-window"
                assert frame.evaluate("window.scrollY") >= 350
                assert page.evaluate("window.__studioFrame===document.querySelector('iframe#canvas')")
                checks["stable_opaque_iframe_scroll_and_sanitized_swap"] = "PASS"
                assert frame.evaluate("typeof window.__odBlocksInit") == "function"
                frame.evaluate("window.__odBlocksInit();window.__odBlocksInit()")
                checks["block_runtime_rebind"] = "PASS"
                page.locator('button[role="treeitem"][data-node-id="studio-section"]').dblclick()
                page.get_by_text('Block attributes & visibility', exact=True).click()
                page.get_by_role('textbox', name='HTML anchor ID', exact=True).fill('studio-updated')
                expect(frame.locator("body")).to_contain_text("Long preview line 99")
                assert frame.evaluate("window.__studioIdentity") == "same-window"
                assert page.evaluate("window.__studioFrame===document.querySelector('iframe#canvas')")
                with page.expect_response(lambda response: response.request.method == 'PUT' and '/builder' in response.url):
                    page.keyboard.press('Control+s')
                checks["live_edit_swap_and_save_shortcut"] = "PASS"
                separator = page.get_by_test_id("studio-sidebar-resizer")
                separator.focus(); separator.press("ArrowRight")
                expect(separator).to_have_attribute("aria-valuenow", "330")
                page.reload()
                expect(page.get_by_test_id("studio-sidebar-resizer")).to_have_attribute("aria-valuenow", "330")
                page.get_by_test_id("studio-viewport-tablet").click()
                expect(page.locator("iframe#canvas")).to_be_visible()
                assert page.locator("iframe#canvas").evaluate("node=>node.getBoundingClientRect().width <= node.parentElement.clientWidth + 1")
                checks["sidebar_persistence_and_viewport_fit"] = "PASS"

                menu = api_json(ctx, "POST", base, "/api/admin/menus", {"menu_key": "studio_main", "title": "Studio Main"}, csrf, expected=201)
                menu_id = menu["menu"]["id"]
                api_json(ctx, "PUT", base, f"/api/admin/menus/{menu_id}", {"title": "Studio Main", "items": [{"label": "Parent", "target_kind": "external", "external_url": "https://example.org", "position": 0}, {"label": "Sibling", "target_kind": "external", "external_url": "https://example.org/next", "position": 1}]}, csrf, {"If-Match": f'"v{menu["menu"]["version"]}"'})
                page.goto(base + "/admin/#/studio/menus")
                page.locator('#studio-menu-slot-primary').select_option(str(menu_id))
                page.get_by_test_id("studio-menu-item-studio_main").click()
                expect(page.get_by_test_id("studio-menu-editor")).to_be_visible()
                title_input = page.get_by_test_id("studio-menu-editor").locator('input[type="text"]').first
                title_input.fill("Studio Main Updated")
                rows = page.get_by_test_id("studio-menu-editor").locator('[draggable="true"]')
                rows.first.drag_to(rows.nth(1))
                assert page.get_by_test_id("studio-menu-save-btn").count() == 0
                save = page.get_by_test_id("studio-sidebar-footer").get_by_role("button", name=__import__('re').compile(r"^Save"))
                save.first.click()
                expect(page.get_by_text('Menu saved and preview updated.', exact=True)).to_be_visible()
                saved_menu = api_json(ctx, "GET", base, f"/api/admin/menus/{menu_id}")
                assert saved_menu["menu"]["title"] == "Studio Main Updated"
                assert [item['label'] for item in saved_menu['items']] == ['Sibling', 'Parent']
                slots = api_json(ctx, 'GET', base, '/api/admin/menu-slots/opendash-starter')
                assert slots['assignments']['primary'] == menu_id
                checks["one_footer_menu_save"] = "PASS"
                page.get_by_role('checkbox', name='Browse links', exact=True).check()
                mode1_frame = page.locator('iframe#canvas').element_handle().content_frame()
                mode1_frame.locator('a[href="/"]').first.click()
                expect(page).to_have_url(__import__('re').compile(r'studio/templates/index'))
                checks['mode1_browse_stays_in_studio'] = 'PASS'
                assert not errors, errors
                checks["zero_javascript_page_errors"] = "PASS"
                page.screenshot(path=str(artifacts / "studio-desktop.png"))
                (artifacts / "summary.json").write_text(json.dumps(checks, indent=2) + "\n")
                browser.close()
        except Exception:
            if 'page' in locals():
                try:
                    page.screenshot(path=str(artifacts / 'failure.png'))
                    (artifacts / 'failure.txt').write_text(page.locator('body').inner_text())
                except Exception:
                    pass
            (artifacts / 'partial-summary.json').write_text(json.dumps(checks, indent=2) + '\n')
            raise
        finally:
            stop_server(process)
    print(json.dumps(checks, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, required=True)
    parser.add_argument("--artifact-dir", type=pathlib.Path, required=True)
    args = parser.parse_args()
    run(args.binary.resolve(), args.artifact_dir.resolve())
