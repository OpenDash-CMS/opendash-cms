#!/usr/bin/env python3
"""Real Chrome Playwright E2E for field-controls-and-models-ux (CUJ 1-4 + Desktop & Mobile)."""
from __future__ import annotations

import argparse
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile
import threading
import traceback

from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, confirm_dialog, launch_server, stop_server


def stop_playwright_safely(playwright, browser) -> None:
    driver_proc = getattr(
        getattr(getattr(getattr(playwright, "_impl_obj", None), "_connection", None), "_transport", None),
        "_proc",
        None,
    )
    done = threading.Event()

    def watchdog() -> None:
        if done.wait(4.0):
            return
        if driver_proc is not None and getattr(driver_proc, "returncode", None) is None:
            if sys.platform == "win32":
                subprocess.run(
                    ["taskkill", "/T", "/F", "/PID", str(driver_proc.pid)],
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    check=False,
                )
            else:
                driver_proc.kill()

    threading.Thread(target=watchdog, daemon=True).start()
    try:
        try:
            browser.close()
        except Exception:
            pass
        playwright.stop()
    finally:
        done.set()


def launch_chromium(playwright):
    try:
        return playwright.chromium.launch(headless=True)
    except Exception:
        return playwright.chromium.launch(channel="chrome", headless=True)


def assert_no_overflow(page, label: str) -> None:
    overflow = page.evaluate(
        "() => document.documentElement.scrollWidth - window.innerWidth"
    )
    assert overflow <= 1, f"{label}: horizontal overflow {overflow}px"


def run_suite(binary: pathlib.Path, artifact_dir: pathlib.Path) -> dict:
    artifact_dir.mkdir(parents=True, exist_ok=True)
    root = artifact_dir / "site-root"
    root.mkdir(parents=True, exist_ok=True)
    proc, base = launch_server(binary, root)
    checks: dict[str, str] = {}
    console_errors: list[str] = []
    page_errors: list[str] = []
    server_errors: list[str] = []

    try:
        with sync_playwright() as p:
            browser = launch_chromium(p)
            try:
                ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                csrf = admin_login(ctx, base, "admin", "dev-admin-password", cms_locale="en")
                page = ctx.new_page()
                page.set_default_timeout(15000)
                page.on("console", lambda m: console_errors.append(m.text) if m.type == "error" else None)
                page.on("pageerror", lambda err: page_errors.append(str(err)))
                page.on("response", lambda r: server_errors.append(f"{r.status} {r.url}") if r.status >= 500 else None)

                def go(route_hash: str) -> None:
                    page.goto(f"{base}/admin#{route_hash}", wait_until="domcontentloaded")
                    page.wait_for_load_state("networkidle")

                # Seed CUJ 1 Options Page & Left-Label Field Group via Admin API
                api_json(
                    ctx, "POST", base, "/api/admin/options-pages",
                    {
                        "page_key": "brand_ux",
                        "title": "Brand UX Options",
                        "menu_label": "Brand UX",
                        "description": "UX test screen",
                        "parent_menu": "settings",
                        "menu_icon": "sliders",
                        "menu_position": 40,
                        "min_edit_role": "admin",
                    },
                    csrf, expected=201,
                )
                fg = api_json(
                    ctx, "POST", base, "/api/admin/content-field-groups",
                    {
                        "local_key": "brand_ux_fields",
                        "title": "Brand UX Fields",
                        "domain": "options_page",
                        "location": [[{"param": "options_page", "op": "eq", "value": "custom:brand_ux"}]],
                        "presentation": {"placement": "normal", "style": "default", "label_placement": "left"},
                        "fields": [
                            {"key": "headline", "label": "Headline", "type": "text", "required": True},
                            {"key": "count_num", "label": "Count Number", "type": "number", "default": 5},
                            {"key": "accent", "label": "Accent Color", "type": "color", "default": "#2563eb"},
                            {"key": "pad_box", "label": "Box Padding", "type": "spacing"},
                            {"key": "featured", "label": "Featured Switch", "type": "boolean"},
                            {
                                "key": "hero_group", "label": "Hero Group", "type": "group",
                                "fields": [{"key": "subtitle", "label": "Subtitle", "type": "text", "required": True}],
                            },
                            {
                                "key": "items", "label": "Repeater Items", "type": "repeater",
                                "fields": [{"key": "item_name", "label": "Item Name", "type": "text", "required": True}],
                            },
                        ],
                    },
                    csrf, expected=201,
                )
                fg_id = fg["id"]

                # CUJ 1: Field Controls Decoupling, .od-label-left, Ctrl+S, Field Errors, Repeater Prefix, Discard
                go("/options/brand_ux")
                opt_view = page.get_by_test_id("custom-options-page-view")
                expect(opt_view).to_be_visible()
                assert_no_overflow(page, "desktop custom-options-page")

                # Verify .od-label-left CSS Grid & zero sky-* Studio leaks
                grid_info = opt_view.evaluate(
                    """() => {
                      const row = document.querySelector('.od-label-left');
                      const inp = document.querySelector('.od-label-left input[type="text"]');
                      const sky = Array.from(document.querySelectorAll('[data-testid="custom-options-page-view"] *'))
                        .filter(el => typeof el.className === 'string' && /\\b(?:outline|text|bg)-sky-/.test(el.className)).length;
                      return {
                        display: row ? getComputedStyle(row).display : null,
                        cols: row ? getComputedStyle(row).gridTemplateColumns.split(' ').length : 0,
                        inputHeight: inp ? inp.getBoundingClientRect().height : 0,
                        skyCount: sky,
                      };
                    }"""
                )
                assert grid_info["display"] == "grid", grid_info
                assert grid_info["cols"] == 2, grid_info
                assert grid_info["inputHeight"] >= 34, grid_info
                assert grid_info["skyCount"] == 0, grid_info

                # Nested repeater row isolation + fieldPathPrefix validation
                opt_view.get_by_role("button", name="+ Add Repeater Items", exact=False).click()
                opt_view.get_by_role("button", name="+ Add Repeater Items", exact=False).click()
                item_inputs = opt_view.locator('input[placeholder=""]').all()
                row_inputs = opt_view.get_by_label("Item Name").all()
                assert len(row_inputs) == 2, len(row_inputs)
                row_inputs[0].fill("Alpha Row")
                row_inputs[1].fill("Beta Row")
                expect(row_inputs[0]).to_have_value("Alpha Row")
                expect(row_inputs[1]).to_have_value("Beta Row")

                # Ctrl+S with empty required Headline triggers inline field error
                opt_view.get_by_label("Headline").focus()
                page.keyboard.press("Control+s")
                expect(opt_view.locator(".od-field-error").first).to_be_visible()

                opt_view.get_by_label("Headline").fill("Hello UX")
                opt_view.get_by_label("Subtitle").fill("Sub UX")
                with page.expect_response(lambda r: "/api/admin/options-pages/brand_ux/values" in r.url and r.request.method == "PUT") as save_res:
                    page.keyboard.press("Control+s")
                assert save_res.value.status == 200, save_res.value.text()

                # Discard changes restores saved value
                opt_view.get_by_label("Headline").fill("Modified Unsaved")
                opt_view.get_by_role("button", name="Discard changes", exact=True).click()
                confirm_dialog(page)
                expect(opt_view.get_by_label("Headline")).to_have_value("Hello UX")
                checks["cuj1_field_controls_and_options"] = "PASS"

                # CUJ 2: Field Group Editor Overhaul + Prefill URL + Auto-Expand + Duplicate + Sticky Bar + Error Reveal
                go("/content-structure/field-groups/new?param=content_type&value=post")
                fg_editor = page.get_by_test_id("field-group-editor")
                expect(fg_editor).to_be_visible()
                expect(page.get_by_test_id("location-rules-builder").get_by_label("Rule value")).to_have_value("post")
                sticky = page.get_by_test_id("field-group-sticky-bar")
                expect(sticky).to_be_visible()
                assert "bg-zinc-50" in (sticky.get_attribute("class") or "")

                fg_editor.get_by_label("Group title *").fill("Post UX Spec")
                fg_editor.get_by_label("Local key *").fill("post_ux_spec")
                first_card = fg_editor.locator('[data-testid^="field-builder-card-"]').first
                first_card.get_by_label("Field label *").fill("Primary Tag")
                first_card.get_by_label("Field key *").fill("primary_tag")

                # Duplicate inserts cleanly right at idx + 1
                first_card.get_by_role("button", name="Duplicate", exact=True).click()
                cards = fg_editor.locator('[data-testid^="field-builder-card-"]')
                assert cards.count() == 2
                expect(cards.nth(1).locator('button[aria-expanded="true"]')).to_be_visible()

                # Collapse all, clear duplicate label, save -> auto-reveals collapsed invalid card
                fg_editor.get_by_role("button", name="Collapse all", exact=True).click()
                expect(cards.nth(0).locator('button[aria-expanded="false"]')).to_be_visible()
                cards.nth(1).locator('button[aria-expanded]').click()
                cards.nth(1).get_by_label("Field label *").fill("")
                cards.nth(1).locator('button[aria-expanded]').click()
                expect(cards.nth(1).locator('button[aria-expanded="false"]')).to_be_visible()
                page.get_by_test_id("save-field-group-btn").click()
                expect(cards.nth(1).locator('button[aria-expanded="true"]')).to_be_visible()
                expect(cards.nth(1).get_by_text("Field label is required.")).to_be_visible()

                cards.nth(1).get_by_label("Field label *").fill("Secondary Tag")
                cards.nth(1).get_by_label("Field key *").fill("secondary_tag")
                with page.expect_response(lambda r: r.url.endswith("/api/admin/content-field-groups") and r.request.method == "POST") as post_fg:
                    page.get_by_test_id("save-field-group-btn").click()
                assert post_fg.value.status == 201, post_fg.value.text()
                post_fg_id = post_fg.value.json()["id"]
                assert_no_overflow(page, "desktop field-group-editor")
                checks["cuj2_field_group_editor"] = "PASS"

                # CUJ 3: Content Models Single-Tab Taxonomies Search/Filter + Attach Cross-Link + Options Pages Filter
                go("/content-structure/taxonomies")
                tax_page = page.get_by_test_id("taxonomy-definitions-page")
                expect(tax_page).to_be_visible()
                assert page.get_by_test_id("taxonomy-definitions-tabs").count() == 0
                tax_page.get_by_role("button", name="+ Add taxonomy", exact=True).click()
                tax_page.locator("#tax-key").fill("ux_topic")
                tax_page.locator("#tax-label").fill("UX Topic")
                with page.expect_response(lambda r: r.url.endswith("/api/admin/taxonomy/definitions") and r.request.method == "POST") as tax_res:
                    tax_page.get_by_role("button", name="Save definition", exact=True).click()
                assert tax_res.value.status == 201, tax_res.value.text()
                attach_link = tax_page.get_by_role("link", name="Attach field group", exact=True)
                expect(attach_link).to_be_visible()
                assert "param=taxonomy_term" in (attach_link.get_attribute("href") or "")
                tax_page.get_by_label("Search taxonomies").fill("UX Topic")
                expect(tax_page.get_by_text("ux_topic")).to_be_visible()

                go("/content-structure/options-pages")
                ops_list = page.get_by_test_id("options-pages-list-page")
                expect(ops_list).to_be_visible()
                ops_list.get_by_label("Search options pages").fill("Brand UX")
                expect(ops_list.locator('[data-options-page-key="brand_ux"]')).to_be_visible()
                ops_list.get_by_role("button", name="Delete", exact=True).click()
                expect(page.locator('dialog[aria-labelledby="delete-options-page-title"]')).to_be_visible()
                page.locator('dialog[aria-labelledby="delete-options-page-title"]').get_by_role("button", name="Cancel", exact=True).click()
                checks["cuj3_content_models_ux"] = "PASS"

                # CUJ 4: Editor Layout Schematic & Subgroups (Rename, Reorder, Cross-subgroup move, Edit field group link)
                go("/content-structure/content-types")
                ct_page = page.get_by_test_id("content-type-schema-settings")
                expect(ct_page).to_be_visible()
                ct_page.get_by_role("button", name="Posts (post)").click()
                page.get_by_test_id("content-type-tab-layout").click()
                layout_cfg = page.get_by_test_id("editor-layout-configurator")
                expect(layout_cfg).to_be_visible()
                expect(page.get_by_test_id("editor-layout-schematic")).to_be_visible()
                expect(layout_cfg.locator(f'a[href="#/content-structure/field-groups/{post_fg_id}"]')).to_be_visible()

                sub_btn = layout_cfg.get_by_role("button", name="Subgroups (0)").first
                sub_btn.click()
                sub_panel = layout_cfg.locator('[data-testid^="subgroups-panel-"]').first
                sub_panel.get_by_label("New subgroup title").fill("Alpha Group")
                sub_panel.get_by_role("button", name="+ Add subgroup", exact=True).click()
                sub_panel.get_by_label("New subgroup title").fill("Beta Group")
                sub_panel.get_by_role("button", name="+ Add subgroup", exact=True).click()
                sub_panel.get_by_role("button", name="Rename", exact=True).first.click()
                sub_panel.get_by_label("Rename subgroup").fill("Renamed Alpha")
                sub_panel.get_by_role("button", name="Apply", exact=True).click()
                expect(sub_panel.get_by_text("Renamed Alpha")).to_be_visible()
                sub_panel.get_by_role("button", name="Move subgroup Renamed Alpha down", exact=True).click()
                with page.expect_response(lambda r: "/api/admin/content-types/post/editor-layout" in r.url and r.request.method == "PUT") as layout_put:
                    layout_cfg.get_by_role("button", name="Save layout", exact=True).click()
                assert layout_put.value.status == 200, layout_put.value.text()
                assert_no_overflow(page, "desktop editor-layout")
                checks["cuj4_editor_layout_subgroups"] = "PASS"

                # Mobile 390x844 layout & overflow check
                page.set_viewport_size({"width": 390, "height": 844})
                for mobile_hash in (
                    "/options/brand_ux",
                    f"/content-structure/field-groups/{fg_id}",
                    "/content-structure/content-types",
                    "/content-structure/taxonomies",
                    "/content-structure/options-pages",
                ):
                    go(mobile_hash)
                    assert_no_overflow(page, f"mobile {mobile_hash}")
                checks["mobile_390x844_zero_overflow"] = "PASS"

                assert not console_errors, f"console errors: {console_errors}"
                assert not page_errors, f"page errors: {page_errors}"
                assert not server_errors, f"5xx responses: {server_errors}"
                checks["runtime_cleanliness"] = "PASS"
            finally:
                stop_playwright_safely(p, browser)
    finally:
        stop_server(proc)
        if not args.artifact_dir:
            shutil.rmtree(root, ignore_errors=True)
    return checks


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    default_bin = pathlib.Path(__file__).resolve().parents[1] / "target/debug/opendash"
    if sys.platform == "win32":
        default_bin = default_bin.with_suffix(".exe")
    parser.add_argument("--binary", type=pathlib.Path, default=default_bin)
    parser.add_argument("--artifact-dir", type=pathlib.Path, default=None)
    args = parser.parse_args()
    temp_dir = None
    art_dir = args.artifact_dir
    if art_dir is None:
        temp_dir = pathlib.Path(tempfile.mkdtemp(prefix="opendash-e2e-ux-"))
        art_dir = temp_dir
    try:
        summary = run_suite(args.binary, art_dir)
        print(json.dumps({"status": "PASS", "checks": summary}, indent=2))
    except Exception:
        traceback.print_exc()
        sys.exit(1)
    finally:
        if temp_dir is not None:
            shutil.rmtree(temp_dir, ignore_errors=True)
