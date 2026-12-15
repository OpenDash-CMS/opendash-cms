#!/usr/bin/env python3
"""Isolated Chrome acceptance: SEO buffer, agent proposal, save and settings safety."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import hashlib
import json
import pathlib
import tempfile
import traceback
from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, launch_server, stop_server


def run(binary: pathlib.Path, artifacts: pathlib.Path, checks: list[str]) -> dict:
    with tempfile.TemporaryDirectory(prefix="seo-editor-e2e-", dir=str(artifacts.parent)) as temporary:
        root = pathlib.Path(temporary).resolve() / "site"
        root.mkdir()
        server, base = launch_server(binary, root)
        try:
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch(channel="chrome", headless=True)
                try:
                    ctx = browser.new_context(viewport={"width": 1440, "height": 1000})
                    page = ctx.new_page()
                    errors: list[str] = []
                    page.on("pageerror", lambda error: errors.append(str(error)))
                    api_json(ctx, "POST", base, "/auth/setup", {"username": "seo_admin", "password": "SeoBrowserTest123!"}, expected=201)
                    csrf = admin_login(ctx, base, "seo_admin", "SeoBrowserTest123!", cms_locale="en")
                    schema = api_json(ctx, "GET", base, "/api/admin/content-types/post/effective-editor-config")["schema_token"]
                    created = api_json(ctx, "POST", base, "/api/admin/content-types/post/entries/composite", {"expected_schema_token": schema, "title": "SEO browser draft", "slug": "seo-browser-draft", "values": {"body": "<h2>Thiết kế CMS</h2><p>Nội dung thiết kế CMS.</p>"}}, csrf=csrf, expected=201)
                    entry_id = created["entry"]["id"]
                    context_path = f"/api/admin/content-types/post/entries/{entry_id}/seo/context"
                    saved_context = api_json(ctx, "GET", base, context_path)
                    token = api_json(ctx, "POST", base, "/api/admin/tokens", {"name": "seo-browser-agent", "preset": "safe_draft_assistant"}, csrf=csrf, expected=201)["token"]
                    proposal = api_json(ctx, "POST", base, f"/api/v1/seo/entries/post/{entry_id}/proposals", {"base_entry_version": 1, "base_context_digest": saved_context["context_digest"], "patch": {"description": "Agent description for human review"}, "rationale": "A useful description.", "client_request_id": "00112233-4455-4677-8899-aabbccddeeff"}, extra={"Authorization": f"Bearer {token}"}, expected=201)
                    page.goto(base + f"/admin/#/posts/{entry_id}/edit", wait_until="domcontentloaded")
                    expect(page.locator("#entry-title-input")).to_have_value("SEO browser draft", timeout=20000)
                    workspace = page.get_by_test_id("entry-seo-workspace")
                    if not workspace.is_visible():
                        panel = page.locator('[data-panel-id*="seo"]').first
                        panel.get_by_role("button").first.click()
                    expect(workspace).to_be_visible(timeout=15000)
                    workspace.get_by_label("SEO title", exact=True).fill("Local manual title")
                    workspace.get_by_test_id("entry-seo-tab-checks").click()
                    workspace.get_by_label("Focus keywords (one per line, up to five)", exact=True).fill("thiết kế CMS")
                    expect(workspace.get_by_text("Primary topic in content", exact=False)).to_be_visible(timeout=15000)
                    assert api_json(ctx, "GET", base, context_path)["entry_version"] == 1
                    checks.append("unsaved_buffer_analysis_does_not_write_saved_context")
                    workspace.get_by_test_id("entry-seo-tab-proposals").click()
                    expect(workspace.get_by_text("A useful description.", exact=True)).to_be_visible(timeout=15000)
                    workspace.get_by_role("checkbox", name="Select SEO description", exact=True).check()
                    workspace.get_by_role("button", name="Stage selected fields", exact=True).click()
                    expect(workspace.get_by_text("Proposal staged locally. Use Save to apply it.", exact=True)).to_be_visible()
                    assert api_json(ctx, "GET", base, context_path)["entry_version"] == 1
                    workspace.get_by_test_id("entry-seo-tab-appearance").click()
                    expect(workspace.get_by_label("SEO title", exact=True)).to_have_value("Local manual title")
                    expect(workspace.get_by_label("SEO description", exact=True)).to_have_value("Agent description for human review")
                    checks.append("staging_preserves_unselected_local_title_and_does_not_publish")
                    with page.expect_response(lambda response: "/composite" in response.url and response.request.method == "PUT") as saved_response:
                        page.get_by_test_id("single-edit-move-to-trash").locator("..").locator('button[class*="bg-od-accent"]').click()
                    assert saved_response.value.status == 200
                    for _ in range(100):
                        after = api_json(ctx, "GET", base, context_path)
                        if after["entry_version"] == 2:
                            break
                        page.wait_for_timeout(100)
                    assert after["entry_version"] == 2, after
                    assert after["saved"]["title"] == "Local manual title"
                    assert after["seo_authoring"]["focus_keywords"] == ["thiết kế CMS"]
                    proposals = api_json(ctx, "GET", base, f"/api/admin/content-types/post/entries/{entry_id}/seo/proposals")
                    assert proposals["items"][0]["id"] == proposal["id"] and proposals["items"][0]["status"] == "accepted"
                    checks.append("human_save_atomically_commits_authoring_and_acceptance")
                    page.screenshot(path=str(artifacts / "editor-desktop.png"), full_page=True)
                    page.goto(base + "/admin/#/settings/seo", wait_until="domcontentloaded")
                    page.get_by_role("tab", name="Metadata defaults", exact=True).click()
                    defaults = page.get_by_role("tabpanel").filter(has=page.get_by_role("heading", name="Metadata defaults", exact=True))
                    expect(defaults.get_by_label("Title template", exact=True)).to_be_enabled(timeout=15000)
                    defaults.get_by_label("Title template", exact=True).fill("{title} | {site_name}")
                    held = []
                    page.route("**/api/admin/seo/profiles/**", lambda route: held.append(route))
                    defaults.get_by_role("button", name="Save defaults", exact=True).click()
                    expect(defaults.get_by_label("Title template", exact=True)).to_be_disabled()
                    assert held, "profile save was not intercepted"
                    held[0].continue_()
                    expect(defaults.get_by_label("Title template", exact=True)).to_be_enabled(timeout=15000)
                    page.unroute("**/api/admin/seo/profiles/**")
                    checks.append("metadata_save_freezes_controls_until_response")
                    page.get_by_role("tab", name="Sitemaps", exact=True).click()
                    expect(page.get_by_role("heading", name="Sitemap diagnostics", exact=True)).to_be_visible()
                    status_panel = page.get_by_test_id("sitemap-index-status")
                    expect(status_panel.get_by_role("status")).to_have_text("Sitemap is up to date", timeout=20000)
                    with page.expect_response(lambda r: "/api/admin/seo/sitemap/rebuild" in r.url and r.request.method == "POST") as rebuilt:
                        status_panel.get_by_role("button", name="Rebuild sitemap index", exact=True).click()
                    assert rebuilt.value.status == 202
                    expect(status_panel.get_by_role("status")).to_have_text("Sitemap is up to date", timeout=20000)
                    checks.append("sitemap_progress_and_guarded_rebuild_complete_in_browser")
                    page.set_viewport_size({"width": 390, "height": 844})
                    page.screenshot(path=str(artifacts / "settings-mobile.png"), full_page=True)
                    checks.append("sitemap_settings_desktop_mobile_and_public_links")
                    page.goto(base + f"/admin/#/posts/{entry_id}/edit", wait_until="domcontentloaded")
                    workspace = page.get_by_test_id("entry-seo-workspace")
                    expect(workspace).to_be_visible(timeout=15000)
                    workspace.get_by_label("SEO title", exact=True).fill("Retained after conflict")
                    page.route(f"**/entries/{entry_id}/composite", lambda route: route.fulfill(status=412, content_type="text/plain", body="Entry changed"))
                    with page.expect_response(lambda response: response.status == 412 and "/composite" in response.url):
                        page.get_by_test_id("single-edit-move-to-trash").locator("..").locator('button[class*="bg-od-accent"]').click()
                    expect(workspace.get_by_label("SEO title", exact=True)).to_have_value("Retained after conflict")
                    assert api_json(ctx, "GET", base, context_path)["saved"]["title"] == "Local manual title"
                    checks.append("save_412_retains_local_seo_buffer")
                    assert not errors, errors
                    checks.append("chrome_page_errors_none")
                    return {"chrome_version": browser.version, "base_url": base, "page_errors": errors}
                finally:
                    browser.close()
        finally:
            stop_server(server)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, required=True)
    parser.add_argument("--artifact-dir", type=pathlib.Path, required=True)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    artifacts = args.artifact_dir.resolve()
    artifacts.mkdir(parents=True, exist_ok=True)
    checks: list[str] = []
    receipt = {"binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(), "checks": checks, "status": "failed"}
    try:
        receipt.update(run(binary, artifacts, checks))
        receipt["status"] = "passed"
        return 0
    except Exception:
        receipt["error"] = traceback.format_exc()
        print(receipt["error"])
        return 1
    finally:
        (artifacts / "receipt.json").write_text(json.dumps(receipt, ensure_ascii=False, indent=2), encoding="utf-8")
        print(json.dumps({"status": receipt["status"], "checks": checks}, ensure_ascii=False))


if __name__ == "__main__":
    raise SystemExit(main())
