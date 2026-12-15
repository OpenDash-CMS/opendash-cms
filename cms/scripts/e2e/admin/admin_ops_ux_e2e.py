#!/usr/bin/env python3
"""Gói 4 acceptance in Chrome against a disposable native site."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
from contextlib import contextmanager
import csv
import io
import json
import pathlib
import sqlite3
import tempfile
import traceback
from playwright.sync_api import expect, sync_playwright
from admin_ops_ux_journeys import seed_plugin, extra_http, settings_and_users, restore_from_artifact, plugin_workspace_and_uninstall, missing_files_and_health, smtp_save_before_test, custom_language_tags
from e2e_helpers import admin_login, api_json, launch_server, stop_server


@contextmanager
def capture_failure(page, artifacts):
    try:
        yield
    except Exception:
        traceback.print_exc()
        (artifacts / "failure-url.txt").write_text(page.url)
        (artifacts / "failure-dom.txt").write_text(page.locator("body").inner_text())
        page.screenshot(path=str(artifacts / "failure.png"), full_page=True)
        raise


def run(binary, artifacts):
    artifacts.mkdir(parents=True, exist_ok=True)
    checks = {}
    with tempfile.TemporaryDirectory(prefix="opendash-admin-ops-") as directory:
        root = pathlib.Path(directory)
        seed_plugin(root)
        process, base = launch_server(binary, root)
        try:
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch(channel="chrome", headless=True)
                ctx = browser.new_context(viewport={"width": 1440, "height": 1000})
                api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Admin-Ops-Password-123!"}, expected=201)
                csrf = admin_login(ctx, base, "admin", "Admin-Ops-Password-123!", cms_locale="en")
                form = api_json(ctx, "POST", base, "/api/admin/contact/forms", {"slug": "ops-contact", "title": "=Ops Contact", "status": "active", "schema": {"version": 1, "fields": [{"key": "message", "label": "Message", "kind": "textarea", "required": True}], "reply_to_field": None}}, csrf, expected=201)
                with sqlite3.connect(root / "database/opendash.sqlite") as db:
                    objects=db.execute("SELECT COUNT(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'").fetchone()[0]
                    assert objects<=1024, objects
                    (artifacts/"site-metadata.json").write_text(json.dumps({"schema_objects":objects,"migration":68}))
                    checks["schema_object_budget"]="PASS"
                    for i in range(55):
                        db.execute("INSERT INTO contact_submissions(form_id,form_version,schema_snapshot_json,values_json,reply_to_email) VALUES (?,1,?,?,?)", (form["id"], json.dumps(form["schema"]), json.dumps({"message": "=SUM(1,2)" if i == 0 else f"Message {i}"}), "reply@example.com"))
                response = ctx.request.get(base + "/api/admin/contact/submissions?limit=20")
                assert response.status == 200 and response.headers["x-total-count"] == "55"
                first = response.json()[0]["id"]
                api_json(ctx, "PATCH", base, f"/api/admin/contact/submissions/{first}", {"triage_status": "read"}, csrf)
                bad = ctx.request.patch(base + f"/api/admin/contact/submissions/{first}", headers={"X-CSRF-Token": csrf,"Origin":base}, data={"triage_status":"delete"})
                assert bad.status == 400
                response = ctx.request.get(base + "/api/admin/contact/submissions?triage_status=unread")
                assert response.headers["x-total-count"] == "54"
                export = ctx.request.get(base + "/api/admin/contact/submissions/export.csv")
                assert export.status == 200 and "private, no-store" in export.headers["cache-control"]
                assert len(export.text().splitlines()) == 56
                exported_rows=list(csv.reader(io.StringIO(export.text().lstrip("\ufeff"))))
                assert exported_rows[1][1]=="\'=Ops Contact", exported_rows[1]
                checks["contact_count_triage_and_whole_export"] = "PASS"
                term = api_json(ctx, "POST", base, "/api/admin/taxonomy/terms", {"kind":"category","name":"Ops Archive","slug":"ops-archive","parent_id":None}, csrf, expected=201)
                terms = api_json(ctx, "GET", base, "/api/admin/taxonomy/terms?kind=category")
                listed = next(t for t in terms["items"] if t["id"] == term["id"])
                assert listed["public_url"].startswith("/")
                assert ctx.request.get(base + listed["public_url"]).status == 200
                checks["canonical_term_archive_url"] = "PASS"
                user, entry = extra_http(ctx, base, csrf, root, checks)
                page = ctx.new_page()
                errors = []
                page.on("pageerror", lambda e: errors.append(str(e)))
                with capture_failure(page, artifacts):
                    page.goto(base + "/admin/#/contact/inbox")
                    expect(page.get_by_test_id("contact-inbox-total")).to_contain_text("55")
                    page.get_by_label("Search messages").fill("Message 53")
                    expect(page.get_by_test_id("contact-inbox-total")).to_contain_text("1")
                    with page.expect_response(lambda r: "/api/admin/contact/submissions/" in r.url and r.request.method=="PATCH") as read_mark:
                        page.get_by_test_id("contact-open-message").first.click()
                    assert read_mark.value.status==200
                    opened_id=int(read_mark.value.url.rsplit("/",1)[1])
                    assert api_json(ctx,"GET",base,f"/api/admin/contact/submissions/{opened_id}")["triage_status"]=="read"
                    expect(page.get_by_test_id("contact-reply-link")).to_have_attribute("href", "mailto:reply@example.com")
                    checks["inbox_search_read_reply"] = "PASS"
                    page.screenshot(path=str(artifacts / "inbox.png"), full_page=True)
                    custom_language_tags(page, ctx, base, checks)
                    smtp_save_before_test(page, ctx, base, checks)
                    settings_and_users(page, base, checks, artifacts)
                    plugin_workspace_and_uninstall(ctx, page, base, csrf, root, entry, checks, artifacts)
                    restore_from_artifact(ctx, page, base, csrf, checks, artifacts)
                    missing_files_and_health(ctx, page, base, csrf, root, checks, artifacts)
                    assert not errors, errors
                    checks["zero_javascript_page_errors"] = "PASS"
                    (artifacts / "summary.json").write_text(json.dumps(checks, ensure_ascii=False, indent=2))
                browser.close()
        except Exception:
            (artifacts / "partial-summary.json").write_text(json.dumps(checks, ensure_ascii=False, indent=2))
            raise
        finally:
            stop_server(process)
    print(json.dumps(checks, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, default=pathlib.Path("cms/target/debug/opendash"))
    parser.add_argument("--artifact-dir", type=pathlib.Path, default=pathlib.Path("/private/tmp/admin-ops-ux-e2e"))
    args = parser.parse_args()
    run(args.binary.resolve(), args.artifact_dir.resolve())
