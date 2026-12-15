#!/usr/bin/env python3
"""Playwright E2E acceptance suite for Wave 2 P1-A (Single Edit, SEO, Quick Edit, Revisions, Taxonomies)."""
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
import re
import tempfile
import traceback

from playwright.sync_api import Page, expect
from e2e_helpers import (
    admin_login,
    api_json,
    confirm_dialog,
    create_content_type_fixture,
    launch_chrome_or_chromium,
    launch_server,
    managed_playwright,
    set_cms_locale,
    stop_playwright_safely,
    stop_server,
)


def assert_zero_overflow(page: Page, label: str) -> None:
    metrics = page.evaluate("() => ({ sw: document.documentElement.scrollWidth, cw: document.documentElement.clientWidth })")
    assert metrics["sw"] <= metrics["cw"] + 1, f"{label}: horizontal overflow sw={metrics['sw']} cw={metrics['cw']}"


def create_post(ctx, base: str, csrf: str, schema_token: str, title: str, slug: str, body: str, status: str = "draft", term_ids: list[int] | None = None) -> dict:
    return api_json(
        ctx,
        "POST",
        base,
        "/api/admin/content-types/post/entries/composite",
        {
            "expected_schema_token": schema_token,
            "title": title,
            "slug": slug,
            "locale": "vi",
            "publication_status": status,
            "values": {"body": body},
            "term_ids": term_ids or [],
        },
        csrf,
        expected=201,
    )["entry"]


def run(binary: pathlib.Path, artifact_dir: pathlib.Path) -> None:
    artifact_dir.mkdir(parents=True, exist_ok=True)
    checks: list[str] = []
    console_errors: list[str] = []
    page_errors: list[str] = []

    with tempfile.TemporaryDirectory(prefix="opendash-p1a-e2e-", dir=artifact_dir.parent) as td:
        root = pathlib.Path(td).resolve()
        proc, base = launch_server(binary, root)
        try:
            with managed_playwright() as pw:
                browser = launch_chrome_or_chromium(pw)
                try:
                    ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                    pw_admin = "P1A-Admin-Pass-2026!"
                    api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": pw_admin}, expected=201)
                    csrf = admin_login(ctx, base, "admin", pw_admin)
                    set_cms_locale(ctx, base, csrf, "en")

                    # Seed taxonomies (category + 10 tags for checklist search) & immediate CPT
                    cat = api_json(ctx, "POST", base, "/api/admin/taxonomy/terms", {"kind": "category", "name": "Guides", "slug": "guides", "locale": "vi"}, csrf, expected=201)
                    tags = [
                        api_json(ctx, "POST", base, "/api/admin/taxonomy/terms", {"kind": "tag", "name": f"Tag{i:02d}", "slug": f"tag-{i:02d}", "locale": "vi"}, csrf, expected=201)
                        for i in range(1, 11)
                    ]
                    create_content_type_fixture(ctx, base, csrf, {
                        "key": "faq_item", "label": "FAQ Items", "singular_label": "FAQ Item",
                        "settings": {"public": True, "has_archive": True, "publication": "immediate", "supports": ["editor", "builder"]},
                        "fields": [{"key": "answer", "label": "Answer", "type": "text"}],
                    })
                    create_content_type_fixture(ctx, base, csrf, {
                        "key": "doc_page", "label": "Docs", "singular_label": "Doc",
                        "settings": {"public": True, "has_archive": True, "publication": "draft_publish", "hierarchical": True, "supports": ["editor", "menu_order"]},
                    })

                    post_token = api_json(ctx, "GET", base, "/api/admin/content-types/post/effective-editor-config")["schema_token"]
                    post1 = create_post(ctx, base, csrf, post_token, "Alpha Post", "alpha-post", "<p>Initial body copy</p>", status="published", term_ids=[cat["id"], tags[0]["id"]])
                    # Second revision for humanized diff test
                    api_json(
                        ctx,
                        "PUT",
                        base,
                        f"/api/admin/content-types/post/entries/{post1['id']}/composite",
                        {
                            "expected_version": post1["version"],
                            "expected_schema_token": post_token,
                            "title": "Alpha Post v2",
                            "slug": "alpha-post",
                            "publication_status": "published",
                            "values": {"body": "<p>Revised readable body paragraph</p>"},
                            "term_ids": [cat["id"], tags[0]["id"]],
                        },
                        csrf,
                    )

                    # Seed hierarchical doc_page entries (Root -> Child -> Grandchild)
                    doc_cfg = api_json(ctx, "GET", base, "/api/admin/content-types/doc_page/effective-editor-config")
                    d_tok = doc_cfg["schema_token"]
                    root_pg = api_json(ctx, "POST", base, "/api/admin/content-types/doc_page/entries/composite", {"expected_schema_token": d_tok, "title": "Parent Root", "slug": "parent-root", "locale": "vi", "publication_status": "published", "values": {"body": "<p>Root</p>"}}, csrf, expected=201)["entry"]
                    child_pg = api_json(ctx, "POST", base, "/api/admin/content-types/doc_page/entries/composite", {"expected_schema_token": d_tok, "title": "Child Leaf", "slug": "child-leaf", "locale": "vi", "parent_id": root_pg["id"], "publication_status": "published", "values": {"body": "<p>Child</p>"}}, csrf, expected=201)["entry"]
                    grand_pg = api_json(ctx, "POST", base, "/api/admin/content-types/doc_page/entries/composite", {"expected_schema_token": d_tok, "title": "Grandchild Leaf", "slug": "grandchild-leaf", "locale": "vi", "parent_id": child_pg["id"], "publication_status": "published", "values": {"body": "<p>Grand</p>"}}, csrf, expected=201)["entry"]
                    peer_pg = api_json(ctx, "POST", base, "/api/admin/content-types/doc_page/entries/composite", {"expected_schema_token": d_tok, "title": "Peer Page", "slug": "peer-page", "locale": "vi", "publication_status": "published", "values": {"body": "<p>Peer</p>"}}, csrf, expected=201)["entry"]

                    page = ctx.new_page()
                    page.set_default_timeout(20000)
                    failed_urls: list[tuple[int, str]] = []
                    page.on(
                        "console",
                        lambda m: console_errors.append(f"{m.text} @ {m.location}")
                        if m.type == "error"
                        and "412" not in m.text
                        and not m.location.get("url", "").endswith("/favicon.ico")
                        else None,
                    )
                    page.on("pageerror", lambda e: page_errors.append(str(e)))
                    page.on(
                        "response",
                        lambda r: failed_urls.append((r.status, r.url))
                        if r.status >= 400 and not r.url.endswith("/favicon.ico")
                        else None,
                    )

                    page.goto(f"{base}/admin#/dashboard", wait_until="domcontentloaded")
                    expect(page.get_by_test_id("admin-layout")).to_be_visible()

                    # ----------------------------------------------------------
                    # CUJ-1: Sticky header bar, Discard changes, TinyMCE Ctrl+S,
                    # PublishBox policy & Cancel, MixedBody, BuilderPrompt, 412/401
                    # ----------------------------------------------------------
                    page.goto(f"{base}/admin#/posts/{post1['id']}/edit", wait_until="domcontentloaded")
                    expect(page.get_by_test_id("publish-box-primary-action")).to_be_visible(timeout=20000)
                    expect(page.get_by_test_id("single-edit-header-bar")).to_have_count(0)
                    expect(page.get_by_test_id("publish-box-view-live")).to_be_visible()
                    expect(page.get_by_test_id("publish-box-save-draft")).to_have_count(0)
                    assert_zero_overflow(page, "single-edit-1440")

                    # Status edit -> Cancel restores Published & keeps duplicate Save draft hidden
                    page.get_by_test_id("publish-box-status-edit").click()
                    page.get_by_test_id("publish-box-status-select").select_option("draft")
                    page.get_by_test_id("publish-box-status-cancel").click()
                    expect(page.get_by_test_id("publish-box-primary-action")).to_contain_text("Update")

                    # Discard changes clears dirty & RAM draft
                    title_inp = page.locator("#entry-title-input")
                    title_inp.fill("Temp Unsaved Title")
                    expect(page.get_by_test_id("single-edit-dirty-badge")).to_be_visible()
                    page.get_by_test_id("single-edit-discard-btn").click()
                    confirm_dialog(page, "confirm-dialog", "Discard")
                    expect(title_inp).to_have_value("Alpha Post v2")
                    expect(page.get_by_test_id("single-edit-dirty-badge")).to_have_count(0)

                    # TinyMCE iframe edit + Ctrl+S saves directly without form reload
                    tiny_frame = page.frame_locator("iframe[id$='_ifr']")
                    expect(tiny_frame.locator("body")).to_be_visible(timeout=20000)
                    tiny_frame.locator("body").click()
                    page.keyboard.type(" SavedViaTinyShortcut")
                    expect(page.get_by_test_id("single-edit-dirty-badge")).to_be_visible()
                    with page.expect_response(lambda r: f"/entries/{post1['id']}/composite" in r.url and r.request.method == "PUT") as save_res:
                        page.keyboard.press("Control+s")
                    assert save_res.value.status == 200, save_res.value.text()
                    expect(page.get_by_test_id("single-edit-dirty-badge")).to_have_count(0)
                    expect(page.get_by_text("Saved successfully.", exact=True)).to_be_visible(timeout=10000)

                    # Immediate CPT PublishBox behavior
                    page.goto(f"{base}/admin#/cpt/faq_item/new", wait_until="domcontentloaded")
                    expect(page.get_by_test_id("publish-box-immediate-badge")).to_contain_text("Live")
                    expect(page.get_by_test_id("publish-box-save-draft")).to_have_count(0)
                    expect(page.get_by_test_id("publish-box-primary-action")).to_have_text("Publish now")

                    # SingleEditBuilderPromptDialog shows dirty summary sections & saves to Studio
                    page.locator("#entry-title-input").fill("FAQ Live Entry")
                    expect(page.get_by_test_id("single-edit-dirty-badge")).to_be_visible()
                    page.get_by_test_id("open-ux-builder-toolbar").click()
                    expect(page.get_by_test_id("builder-prompt-dirty-sections")).to_contain_text("Title & slug")
                    page.get_by_test_id("builder-prompt-save").click()
                    expect(page).to_have_url(re.compile(r"#/studio/entry/faq_item/\d+"), timeout=20000)

                    # 412 conflict retains unsaved title and shows conflict badge
                    p_latest = api_json(ctx, "GET", base, f"/api/admin/content-types/post/entries/{post1['id']}")
                    page.goto(f"{base}/admin#/posts/{post1['id']}/edit", wait_until="domcontentloaded")
                    expect(title_inp).to_have_value("Alpha Post v2")
                    api_json(
                        ctx,
                        "PUT",
                        base,
                        f"/api/admin/content-types/post/entries/{post1['id']}/composite",
                        {
                            "expected_version": p_latest["version"],
                            "expected_schema_token": post_token,
                            "title": "Server Edited Elsewhere",
                            "slug": "alpha-post",
                            "publication_status": "published",
                            "values": {"body": p_latest["values"].get("body", "<p>Body</p>")},
                            "term_ids": p_latest["term_ids"],
                        },
                        csrf,
                    )
                    title_inp.fill("Local Preserved Edit")
                    page.get_by_test_id("publish-box-primary-action").click()
                    expect(page.get_by_test_id("single-edit-conflict-badge")).to_be_visible()
                    expect(title_inp).to_have_value("Local Preserved Edit")
                    page.get_by_test_id("single-edit-discard-btn").click()
                    confirm_dialog(page, "confirm-dialog", "Discard")
                    checks.append("cuj1_header_discard_tinymce_shortcut_publishbox_builder_prompt_412")

                    # ----------------------------------------------------------
                    # CUJ-2: Preview-first EntrySeoPanel & unified indexing select
                    # ----------------------------------------------------------
                    page.reload(wait_until="domcontentloaded")
                    seo_ws = page.get_by_test_id("entry-seo-workspace")
                    expect(seo_ws).to_be_visible(timeout=20000)
                    page.locator("#seo-title").fill("Custom SERP Title")
                    page.locator("#seo-description").fill("Custom SERP snippet preview text")
                    expect(page.get_by_test_id("entry-seo-serp-preview")).to_contain_text("Custom SERP Title")
                    page.get_by_test_id("entry-seo-indexing-select").select_option("noindex")
                    with page.expect_response(lambda r: f"/entries/{post1['id']}/composite" in r.url and r.request.method == "PUT") as seo_save:
                        page.get_by_test_id("publish-box-primary-action").click()
                    assert seo_save.value.status == 200
                    expect(page.get_by_text("Saved successfully.", exact=True)).to_be_visible(timeout=10000)
                    page.get_by_test_id("entry-seo-tab-proposals").click()
                    expect(page.get_by_test_id("seo-proposals-empty")).to_be_visible()
                    page.get_by_test_id("entry-seo-tab-appearance").click()

                    # Verify desktop preview box sits to right of inputs, mobile sits above inputs
                    desktop_preview = page.get_by_test_id("entry-seo-serp-preview").bounding_box()
                    desktop_input = page.locator("#seo-title").bounding_box()
                    assert desktop_preview and desktop_input and desktop_preview["x"] > desktop_input["x"], (desktop_preview, desktop_input)

                    page.set_viewport_size({"width": 390, "height": 844})
                    assert_zero_overflow(page, "single-edit-seo-390")
                    mobile_preview = page.get_by_test_id("entry-seo-serp-preview").bounding_box()
                    mobile_input = page.locator("#seo-title").bounding_box()
                    assert mobile_preview and mobile_input and mobile_preview["y"] < mobile_input["y"], (mobile_preview, mobile_input)
                    page.set_viewport_size({"width": 768, "height": 1024})
                    assert_zero_overflow(page, "single-edit-768")
                    page.set_viewport_size({"width": 1440, "height": 900})
                    checks.append("cuj2_seo_preview_first_indexing_responsive")

                    # ----------------------------------------------------------
                    # CUJ-3: Quick Edit checklist search, hierarchical Parent cycle guard,
                    #        & Bulk Duplicate
                    # ----------------------------------------------------------
                    page.goto(f"{base}/admin#/posts", wait_until="domcontentloaded")
                    expect(page.get_by_test_id("entry-table")).to_be_visible()
                    page.get_by_test_id(f"entry-quick-edit-btn-{post1['id']}").click()
                    expect(page.get_by_test_id("quick-edit-taxonomy-checklists")).to_be_visible()
                    tag_search = page.get_by_placeholder("Filter terms...")
                    tag_search.fill("Tag09")
                    expect(page.get_by_test_id(f"quick-edit-term-{tags[8]['id']}")).to_be_visible()
                    expect(page.get_by_test_id(f"quick-edit-term-{tags[0]['id']}")).to_have_count(0)
                    page.get_by_test_id(f"quick-edit-term-{tags[8]['id']}").check()
                    page.get_by_test_id("quick-edit-save-btn").click()
                    expect(page.get_by_test_id("quick-edit-saved-notice")).to_be_visible()

                    # Bulk Duplicate selected post (draft_publish creates draft immediately without extra prompt)
                    page.get_by_label(f"Select item #{post1['id']}").check()
                    page.get_by_test_id("bulk-duplicate-btn").click()
                    expect(page.get_by_test_id("bulk-duplicate-result")).to_contain_text("Duplicated 1")

                    # Immediate CPT Bulk Duplicate requires confirm dialog warning of public visibility
                    page.goto(f"{base}/admin#/cpt/faq_item", wait_until="domcontentloaded")
                    faq_cb = page.locator("tbody input[type='checkbox']").first
                    expect(faq_cb).to_be_visible()
                    faq_cb.check()
                    page.get_by_test_id("bulk-duplicate-btn").click()
                    confirm_dialog(page, "confirm-dialog", "publicly visible")
                    expect(page.get_by_test_id("bulk-duplicate-result")).to_contain_text("Duplicated 1")

                    # Doc Quick Edit hierarchical Parent excludes self & descendants + edits Menu order
                    page.goto(f"{base}/admin#/cpt/doc_page", wait_until="domcontentloaded")
                    page.get_by_test_id(f"entry-quick-edit-btn-{root_pg['id']}").click()
                    parent_sel = page.get_by_test_id("quick-edit-parent")
                    expect(parent_sel).to_be_visible()
                    expect(parent_sel.locator(f'option[value="{peer_pg["id"]}"]')).to_be_attached(timeout=10000)
                    opt_values = parent_sel.locator("option").evaluate_all("els => els.map(e => e.value)")
                    assert str(root_pg["id"]) not in opt_values
                    assert str(child_pg["id"]) not in opt_values
                    assert str(grand_pg["id"]) not in opt_values
                    assert str(peer_pg["id"]) in opt_values
                    page.get_by_test_id("quick-edit-menu-order").fill("7")
                    page.get_by_test_id("quick-edit-save-btn").click()
                    expect(page.get_by_test_id("quick-edit-saved-notice")).to_be_visible()
                    checks.append("cuj3_quick_edit_checklists_parent_cycle_and_bulk_duplicate")

                    # ----------------------------------------------------------
                    # CUJ-4: Humanized Revisions + Confirm Restore + Technical diff toggle
                    # ----------------------------------------------------------
                    page.goto(f"{base}/admin#/posts/{post1['id']}/edit", wait_until="domcontentloaded")
                    page.get_by_test_id("publish-box-open-revisions").click()
                    rev_modal = page.get_by_test_id("revision-history-modal")
                    expect(rev_modal).to_be_visible()
                    diff_view = page.get_by_test_id("revision-diff-view")
                    expect(diff_view).to_be_visible()
                    diff_text = diff_view.inner_text()
                    assert "<!-- od:" not in diff_text, diff_text
                    page.get_by_test_id("revision-technical-diff-toggle").click()
                    expect(page.get_by_test_id("revision-technical-diff-toggle")).to_have_attribute("aria-pressed", "true")
                    page.get_by_test_id("revision-item-1").click()
                    page.get_by_test_id("revision-restore-btn").click()
                    confirm_dialog(page, "confirm-dialog", "Restore revision")
                    expect(rev_modal).to_be_hidden()
                    expect(title_inp).to_have_value("Alpha Post")
                    checks.append("cuj4_humanized_revisions_and_restore_confirm")

                    # ----------------------------------------------------------
                    # CUJ-5: Taxonomy <details> disclosure, Cancel edits, mobile scroll & zero overflow
                    # ----------------------------------------------------------
                    page.goto(f"{base}/admin#/posts/tags", wait_until="domcontentloaded")
                    tag_adv = page.get_by_test_id("term-advanced-disclosure")
                    expect(tag_adv).not_to_have_attribute("open", "")
                    page.locator("#term-name").fill("DraftTag")
                    page.get_by_test_id("term-cancel-edits-btn").click()
                    confirm_dialog(page, "confirm-dialog", "Discard")
                    expect(page.locator("#term-name")).to_have_value("")

                    page.goto(f"{base}/admin#/posts/categories", wait_until="domcontentloaded")
                    cat_adv = page.get_by_test_id("term-advanced-disclosure")
                    expect(cat_adv).to_have_attribute("open", "")
                    page.locator("#term-seo-title").fill("Keep Disclosure Open")
                    expect(cat_adv).to_have_attribute("open", "")
                    page.get_by_test_id("term-cancel-edits-btn").click()
                    confirm_dialog(page, "confirm-dialog", "Discard")

                    page.set_viewport_size({"width": 390, "height": 844})
                    assert_zero_overflow(page, "taxonomy-390")
                    page.get_by_role("button", name=re.compile(r"Open editor for Guides")).click()
                    expect(page.locator("#term-name")).to_have_value("Guides")
                    expect(page.locator("#term-name")).to_be_focused()
                    assert_zero_overflow(page, "taxonomy-edit-390")
                    page.set_viewport_size({"width": 375, "height": 812})
                    assert_zero_overflow(page, "taxonomy-edit-375")
                    page.get_by_test_id("term-cancel-edits-btn").click()
                    expect(page).to_have_url(re.compile(r"#/posts/categories$"))
                    checks.append("cuj5_taxonomy_disclosure_cancel_mobile_focus")

                    unexpected_http = [x for x in failed_urls if x[0] != 412 and "/seo/analyze" not in x[1]]
                    assert not unexpected_http, f"Unexpected HTTP errors: {unexpected_http}"
                    assert not console_errors, f"Console errors: {console_errors}"
                    assert not page_errors, f"Page errors: {page_errors}"
                    (artifact_dir / "summary.json").write_text(json.dumps({"status": "PASS", "checks": checks}, indent=2))
                    print("PASS: single_edit_and_terms_flow_e2e:", checks, flush=True)
                finally:
                    stop_playwright_safely(pw, browser)
        finally:
            stop_server(proc)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, required=True)
    parser.add_argument("--artifacts", type=pathlib.Path, required=True)
    args = parser.parse_args()
    try:
        run(args.binary, args.artifacts)
    except Exception:
        traceback.print_exc()
        raise SystemExit(1)


if __name__ == "__main__":
    main()
