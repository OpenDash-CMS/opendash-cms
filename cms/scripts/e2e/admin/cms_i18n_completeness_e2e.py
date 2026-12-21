#!/usr/bin/env python3
"""Native candidate + Chrome verification on an explicitly isolated disposable site."""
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
import os
import pathlib
import secrets
import sqlite3
import subprocess
import time
import traceback
import urllib.request
from playwright.sync_api import expect
from e2e_helpers import admin_login, api_json, free_port, launch_chrome_or_chromium, managed_playwright, set_cms_locale, stop_playwright_safely, stop_server
from cms_i18n_package_checks import package_checks
from cms_i18n_theme_editor_checks import theme_editor_checks

ROOT = pathlib.Path(__file__).resolve().parents[4]


def without_display(value):
    if isinstance(value, dict):
        return {k: without_display(v) for k, v in value.items() if k != "display_i18n"}
    if isinstance(value, list):
        return [without_display(v) for v in value]
    return value


def overlays(value):
    if isinstance(value, dict):
        if "display_i18n" in value:
            yield value["display_i18n"]
        for k, child in value.items():
            if k != "display_i18n":
                yield from overlays(child)
    elif isinstance(value, list):
        for child in value:
            yield from overlays(child)


def run(args, report):
    root, output = args.site_root.resolve(), args.output.resolve()
    assert root != ROOT and ROOT not in root.parents, "Use a disposable site outside source"
    assert not root.exists() or not any(root.iterdir()), "Site root must be empty"
    root.mkdir(parents=True, exist_ok=True)
    output.parent.mkdir(parents=True, exist_ok=True)
    port = args.port or free_port()
    assert port not in (18964, 8080), "Reserved demo ports are forbidden"
    base = f"http://127.0.0.1:{port}"
    env = dict(os.environ, OPENDASH_SITE_ROOT=str(root), OPENDASH_DB_PATH=str(root / "database/opendash.sqlite"), OPENDASH_PORT=str(port), OPENDASH_HOST="127.0.0.1")
    env.pop("OPENDASH_PUBLIC_ORIGIN", None)
    report.update(binary_sha256=hashlib.sha256(args.binary.read_bytes()).hexdigest(),
                  sha=subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                  dirty=bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT)),
                  admin_sha256=hashlib.sha256((ROOT / "cms/admin/dist/index.html").read_bytes()).hexdigest())
    with (output.parent / "server.log").open("wb") as log:
        server = subprocess.Popen([str(args.binary.resolve())], env=env, stdout=log, stderr=log)
    try:
        deadline = time.monotonic() + 120
        while True:
            if server.poll() is not None:
                raise AssertionError(f"Native candidate exited during startup: {server.returncode}")
            try:
                with urllib.request.urlopen(base + "/api/health", timeout=1) as health:
                    if health.status == 200:
                        break
            except (OSError, TimeoutError):
                pass
            if time.monotonic() >= deadline:
                raise AssertionError("Native startup exceeded 120 seconds")
            time.sleep(0.2)
        with managed_playwright() as pw:
            browser = launch_chrome_or_chromium(pw)
            try:
                ctx = browser.new_context(viewport={"width": 1440, "height": 1000})
                password = secrets.token_urlsafe(24)
                api_json(ctx, "POST", base, "/auth/setup", {"username": "i18n_admin", "password": password}, expected=201)
                csrf = admin_login(ctx, base, "i18n_admin", password, cms_locale="en")
                page = ctx.new_page()
                errors = []
                report["page_errors"] = errors
                page.on("pageerror", lambda e: errors.append(str(e)))
                # Both content locales are real enabled locales, independent from Admin language.
                locales = api_json(ctx, "GET", base, "/api/admin/locales")
                if not locales["multilingual_enabled"]:
                    locales = api_json(ctx, "PUT", base, "/api/admin/locales/multilingual", {"enabled":True}, csrf, {"If-Match":f'"v{locales["version"]}"'})
                if not any(item["code"] == "en" for item in locales["items"]):
                    locales = api_json(ctx, "POST", base, "/api/admin/locales", {"code":"en", "label":"English", "direction":"ltr"}, csrf, {"If-Match":f'"v{locales["version"]}"'}, expected=201)
                endpoints = ["/api/admin/builder/blocks", "/api/admin/content-types/post/effective-editor-config", "/api/admin/content-types/page/effective-editor-config", "/api/admin/taxonomy/definitions"]
                english = {p: api_json(ctx, "GET", base, p) for p in endpoints}
                # Terminal ledger fixtures exercise display adapters without launching jobs.
                job_cases = [
                    ("backup", "cancelled", "cancelled_by_admin", "Tác vụ đã bị hủy bởi Admin."),
                    ("backup", "interrupted", "server_restarted", "Tác vụ bị gián đoạn do máy chủ khởi động lại."),
                    ("search_reindex", "failed", "search_reindex_failed", "Không tìm thấy tác vụ vận hành."),
                    ("backup", "failed", "opaque_fixture", "Tác vụ đã bị hủy bởi Admin."),
                ]
                with sqlite3.connect(root / "database/opendash.sqlite") as db:
                    for i, (kind, state, code, message) in enumerate(job_cases, 1):
                        db.execute("INSERT INTO operation_jobs(id,kind,state,error_code,error_message) VALUES(?,?,?,?,?)",
                                   (format(i, '064x'), kind, state, code, message))
                    job_rows = db.execute("SELECT * FROM operation_jobs ORDER BY id").fetchall()
                post = english[endpoints[1]]
                assert list(overlays(post)), "Generated Core metadata needs a display sidecar"
                entry = api_json(ctx, "POST", base, "/api/admin/content-types/post/entries/composite", {
                    "expected_schema_token": post["schema_token"], "title": "Bài viết tiếng Việt — Save", "slug": "i18n-vi-content", "locale": "vi",
                    "values": {"body": "<p>Nội dung tiếng Việt được giữ nguyên.</p>"}}, csrf, expected=201)["entry"]
                entry_path = f'/api/admin/content-types/post/entries/{entry["id"]}'
                saved_entry = api_json(ctx, "GET", base, entry_path)
                report["checks"].append("en-ui-vi-content-created-without-translation")
                en_entry = api_json(ctx, "POST", base, "/api/admin/content-types/post/entries/composite", {
                    "expected_schema_token": post["schema_token"], "title": "English authored article — Save", "slug": "i18n-en-content", "locale": "en",
                    "values": {"body": "<p>English author content stays unchanged.</p>"}}, csrf, expected=201)["entry"]
                en_path = f'/api/admin/content-types/post/entries/{en_entry["id"]}'
                saved_english_entry = api_json(ctx, "GET", base, en_path)

                # Explicit user ownership collision: schema words must never become gettext identity.
                post_type = next(t for t in api_json(ctx, "GET", base, "/api/admin/content-types") if t["descriptor"]["key"] == "post")
                descriptor = post_type.get("descriptor", post_type)
                api_json(ctx, "POST", base, "/api/admin/content-types", {
                    "key": "i18n_owned", "label": "Save", "singular_label": "Tóm tắt", "settings": descriptor["settings"]}, csrf, expected=201)
                user_type = next(t for t in api_json(ctx, "GET", base, "/api/admin/content-types") if t["descriptor"]["key"] == "i18n_owned")
                assert not list(overlays(user_type)), "User descriptor must stay literal"
                routes = ["/dashboard", "/posts", "/pages", "/cpt/i18n_owned", "/media", "/contact", "/contact/inbox",
                          "/content-structure/content-types", "/content-structure/field-groups", "/content-structure/taxonomies", "/content-structure/options-pages",
                          "/taxonomy/category/terms", "/taxonomy/tag/terms", "/appearance/themes", "/appearance/themes?tab=overrides", "/studio", "/studio/menus", "/patterns",
                          "/settings/seo", "/tools/redirects", "/tools/activity", "/tools/backup", "/tools/search", "/tools/media-reconcile", "/settings/performance", "/system/overview", "/system/updates",
                          "/users", "/users/profile", "/plugins", "/plugins/install", "/settings/general", "/settings/reading", "/settings/permalinks", "/settings/multilingual", "/settings/smtp", "/settings/api"]
                for locale in ("en", "vi"):
                    set_cms_locale(ctx, base, csrf, locale)
                    current = {p: api_json(ctx, "GET", base, p) for p in endpoints}
                    for i, (_, state, code, message) in enumerate(job_cases, 1):
                        job = api_json(ctx, "GET", base, "/api/admin/operations/jobs/" + format(i, '064x'))
                        assert (job["state"], job["error_code"], job["error_message"], job["version"]) == (state, code, message, 1)
                        assert job["display_locale"] == locale
                        translated = job["error_message_display"]
                        assert (translated == message) if locale == "vi" or code == "opaque_fixture" else (translated != message)
                    last_job = api_json(ctx, "GET", base, "/api/admin/tools/search/status")["last_job"]
                    assert last_job["id"] == format(3, '064x') and last_job["display_locale"] == locale
                    with sqlite3.connect(root / "database/opendash.sqlite") as db:
                        assert db.execute("SELECT * FROM operation_jobs ORDER BY id").fetchall() == job_rows
                    for p in endpoints:
                        assert without_display(current[p]) == without_display(english[p]), p
                        assert all(v["locale"] == locale for v in overlays(current[p])), p
                    assert len(list(overlays(current[endpoints[3]]))) == 2, "Both untouched Core taxonomy descriptors need views"
                    labels = {text for v in overlays(current[endpoints[1]]) for text in v["labels"].values()}
                    assert ("SEO settings" if locale == "en" else "Cài đặt SEO") in labels, labels
                    assert api_json(ctx, "GET", base, entry_path) == saved_entry
                    assert api_json(ctx, "GET", base, en_path) == saved_english_entry
                    assert without_display(next(t for t in api_json(ctx, "GET", base, "/api/admin/content-types") if t["descriptor"]["key"] == "i18n_owned")) == without_display(user_type)
                    # Real token rejection: preserve host code/status while changing display locale.
                    invalid = ctx.request.get(base + "/api/admin/builder/blocks", headers={"Authorization": "Bearer odpat_invalid_fixture"})
                    assert invalid.status == 401, (invalid.status, invalid.text())
                    assert invalid.headers.get("x-opendash-error-code") == "auth.unauthorized", invalid.headers
                    report.setdefault("token_errors", {})[locale] = {"status": invalid.status, "code": invalid.headers.get("x-opendash-error-code"), "message": invalid.text()}
                    page.reload(wait_until="networkidle")
                    for route in routes:
                        report["current_route"] = {"locale":locale,"route":route}
                        page.goto(base + "/admin/#" + route, wait_until="networkidle")
                        expect(page.locator("html")).to_have_attribute("lang", "en-US" if locale == "en" else "vi-VN")
                        assert page.url.endswith("#" + route), (route, page.url)
                        assert page.locator("main").inner_text().strip(), route
                        if route == "/content-structure/field-groups": expect(page.get_by_test_id("field-groups-list-page")).to_be_visible()
                        if route == "/content-structure/options-pages": expect(page.get_by_test_id("options-pages-list-page")).to_be_visible()
                        if route == "/settings/multilingual":
                            page.get_by_test_id("multilingual-tabs-packs").click()
                            expect(page.get_by_test_id("language-packs-section")).to_be_visible()
                    selected = entry if locale == "en" else en_entry
                    page.goto(base + f'/admin/#/posts/{selected["id"]}/edit', wait_until="networkidle")
                    expect(page.locator("#entry-title-input")).to_have_value(selected["title"])
                    # TinyMCE has real bundled localized UI, without remote language files.
                    page.wait_for_function("() => Boolean(window.tinymce && tinymce.get().some(e => e.initialized))")
                    assert page.evaluate("() => tinymce.get().filter(e => e.initialized).every(e => e.options.get('language') === document.documentElement.lang.slice(0,2))")
                    page.screenshot(path=str(output.parent / f"editor-{locale}.png"), full_page=True)
                    report["checks"].append(f"{locale}-metadata-raw-equality-author-collisions-token-and-admin-routes")
                assert report["token_errors"]["en"]["message"] != report["token_errors"]["vi"]["message"]
                for locale in ("en", "vi"):
                    set_cms_locale(ctx, base, csrf, locale)
                    theme_editor_checks(ctx, page, base, csrf, locale, report["checks"])
                # Editor permission stays narrower than Admin; content/UI locales remain independent.
                api_json(ctx, "POST", base, "/api/admin/users", {"username": "i18n_editor", "password": password, "role": "editor"}, csrf, expected=201)
                editor = browser.new_context()
                admin_login(editor, base, "i18n_editor", password)
                denied = editor.request.get(base + "/api/admin/users")
                assert denied.status == 403
                assert api_json(editor, "GET", base, entry_path)["title"] == saved_entry["title"]
                report["checks"].append("editor-rbac-and-authored-content-preserved")
                # Mount the production provider/editors without navigating away on locale refresh.
                fixture = output.parent / "i18n-browser-fixture.js"
                subprocess.run(["node", str(ROOT / "cms/admin/scripts/build-i18n-completeness-fixture.mjs"), str(fixture)], cwd=ROOT, check=True)
                page.route("**/__i18n_fixture", lambda route: route.fulfill(content_type="text/html", body='<!doctype html><html><head><meta charset="utf-8"></head><body><div id="root"></div><script src="/__i18n_fixture.js"></script></body></html>'))
                page.route("**/__i18n_fixture.js", lambda route: route.fulfill(content_type="application/javascript", path=str(fixture)))
                set_cms_locale(ctx, base, csrf, "en")
                page.goto(base + "/__i18n_fixture")
                try:
                    page.wait_for_function("() => Boolean(window.tinymce && tinymce.get().filter(e=>e.initialized).length === 2)")
                except BaseException:
                    report["fixture_dom"] = page.locator("body").inner_text()[:6000]
                    report["fixture_editors"] = page.evaluate("() => window.tinymce ? tinymce.get().map(e=>({id:e.id,initialized:e.initialized})) : null")
                    page.screenshot(path=str(output.parent / "fixture-failure.png"))
                    raise
                plain = page.locator("#plain").frame_locator("iframe").locator("body")
                plain.fill("Unsaved plain tiếng Việt")
                mixed = page.locator("#mixed").frame_locator("iframe")
                mixed.locator("[data-od-slot]").filter(has_text="Mixed initial").fill("Unsaved mixed text")
                before_pending = page.locator("#mixed-value").inner_text()
                page.evaluate("""() => { const e = tinymce.get().find(e=>e.options.get('editable_root') !== false); const text=e.getBody().querySelector('p').firstChild; const range=e.getDoc().createRange(); range.setStart(text,8); range.setEnd(text,13); e.selection.setRng(range); }""")
                source = page.locator('#mixed select')
                source.select_option(index=1)
                source_text = page.locator("#mixed textarea:visible")
                source_text.fill("<p>Pending source without Apply</p>")
                set_cms_locale(ctx, base, csrf, "vi")
                page.locator("#refresh").click()
                expect(page.locator("#locale")).to_have_text("vi")
                page.wait_for_function("() => tinymce.get().filter(e=>e.initialized).length === 2 && tinymce.get().every(e=>e.options.get('language') === 'vi')")
                expect(page.locator("#plain-value")).to_contain_text("Unsaved plain tiếng Việt")
                assert page.evaluate("() => tinymce.get().find(e=>e.options.get('editable_root') !== false).selection.getContent({format:'text'})") == "plain"
                expect(source_text).to_have_value("<p>Pending source without Apply</p>")
                assert page.locator("#mixed-value").inner_text() == before_pending, "Locale refresh implicitly applied source HTML"
                expect(mixed.locator("[data-od-slot]").filter(has_text="Unsaved mixed text")).to_have_count(1)
                # Real TinyMCE link dialog uses bundled VI translations.
                page.evaluate("() => tinymce.get().find(e=>e.options.get('editable_root') !== false).execCommand('mceLink')")
                expect(page.locator(".tox-dialog")).to_be_visible()
                assert "Insert/Edit Link" not in page.locator(".tox-dialog__title").inner_text()
                page.keyboard.press("Escape")
                # An external replacement must win if it races with locale recreation.
                set_cms_locale(ctx, base, csrf, "en")
                page.locator("#refresh").click()
                page.locator("#replace").click()
                expect(page.locator("#locale")).to_have_text("en")
                page.wait_for_function("() => tinymce.get().filter(e=>e.initialized).length === 2 && tinymce.get().every(e=>e.options.get('language') === 'en')")
                expect(plain).to_contain_text("Authoritative replacement")
                page.locator("#new-authority").click()
                expect(plain).to_contain_text("New actor value")
                assert api_json(ctx, "GET", base, entry_path) == saved_entry, "Fixture refresh wrote a saved entry"
                report["checks"].append("live-locale-tinymce-pending-source-draft-and-authority-replacement")
                package_checks(ctx, base, csrf, ROOT, report["checks"])
                assert api_json(ctx, "GET", base, entry_path) == saved_entry, "Package lifecycle rewrote an authored entry"
                assert not errors, errors
                report["page_errors"] = errors
            finally:
                stop_playwright_safely(pw, browser)
    finally:
        stop_server(server)
        report["server_stopped"] = server.poll() is not None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=pathlib.Path)
    parser.add_argument("--site-root", required=True, type=pathlib.Path)
    parser.add_argument("--port", required=True, type=int, help="0 selects a dynamic port")
    parser.add_argument("--output", required=True, type=pathlib.Path)
    args = parser.parse_args()
    report = {"checks": [], "result": "FAIL"}
    try:
        run(args, report)
        report["result"] = "PASS"
    except BaseException:
        report["failure"] = traceback.format_exc()
        raise
    finally:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()
