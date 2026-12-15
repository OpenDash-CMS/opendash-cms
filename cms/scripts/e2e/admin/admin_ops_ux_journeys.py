"""Gói 4 isolated-site acceptance fixtures and additional journeys."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import csv
import io
import json
import pathlib
import sqlite3
import time
from playwright.sync_api import expect
from e2e_helpers import api_json, confirm_dialog

PLUGIN = "admin-ops-fixture"


def seed_plugin(root):
    folder = root / "plugins" / PLUGIN
    folder.mkdir(parents=True)
    manifest = {"id": PLUGIN, "version": "1.0.0", "api_version": 1, "manifest_schema": 4, "min_host_version": "0.4.0", "name": "Admin Ops Fixture", "entrypoint": "plugin.js", "permissions": {"sqlite": ["kv_read", "kv_write"]},
                "actions": [{"id": "save_quantity", "title": "Save quantity", "required_role": "admin", "capabilities": ["kv_write"]}, {"id": "list_items", "title": "Load records", "required_role": "admin", "capabilities": []}],
                "settings_schema": [{"key": "note", "label": "User note", "type": "text"}, {"key":"secondary","label":"Secondary note","type":"text","default":"Original secondary"}],
                "declarations": {"content_types": [{"key": "ops_record", "label": "Ops Records"}], "field_groups": [{"local_key": "record_fields", "title": "Record Fields", "target_types": ["ops_record"], "fields": [{"key": "note", "label": "Note", "type": "text"}]}]}}
    (folder / "manifest.json").write_text(json.dumps(manifest))
    (folder / "plugin.js").write_text('od.addAction("save_quantity", e => ({quantity:e.payload.quantity,quantity_type:typeof e.payload.quantity}));\nod.addAction("list_items", e => ({items:[{title:"First record",count:7},{title:"Second record",count:9}].slice(e.payload.offset||0,(e.payload.offset||0)+(e.payload.limit||20)),total:2}));\n')


def wait_job(ctx, base, job):
    deadline = time.monotonic() + 120
    while time.monotonic() < deadline:
        current = api_json(ctx, "GET", base, "/api/admin/operations/jobs/" + job["id"])
        if current["state"] in ["succeeded", "failed", "cancelled"]:
            assert current["state"] == "succeeded", current
            return current
        time.sleep(0.2)
    raise AssertionError("Operation did not finish: " + job["id"])


def extra_http(ctx, base, csrf, root, checks):
    user = api_json(ctx, "POST", base, "/api/admin/users", {"username":"ops_editor","password":"Ops-Editor-Password-123!","role":"editor"}, csrf, expected=201)
    users = api_json(ctx, "GET", base, "/api/admin/users?q=ops_&role=editor")
    assert users["total"] == 1 and users["items"][0]["created_at"]
    assert ctx.request.get(base + "/api/admin/users?role=bogus").status == 400
    checks["users_server_filters_and_created_at"] = "PASS"
    editor=ctx.browser.new_context()
    login=api_json(editor,"POST",base,"/auth/login",{"username":"ops_editor","password":"Ops-Editor-Password-123!"})
    for path in ["/api/admin/contact/submissions/export.csv","/api/admin/redirects/404-log/export.csv","/api/admin/users","/api/admin/operations/recovery/status"]:
        assert editor.request.get(base+path).status==403,path
    denied=editor.request.post(base+"/api/admin/contact/submissions/bulk",headers={"Origin":base,"X-CSRF-Token":login["csrf_token"]},data={"ids":[1],"action":"read"})
    assert denied.status==403
    editor.close()
    checks["editor_cannot_access_admin_exports_or_mutations"]="PASS"

    api_json(ctx, "POST", base, f"/api/admin/plugins/{PLUGIN}/enable", {}, csrf)
    settings = api_json(ctx, "GET", base, f"/api/admin/plugins/{PLUGIN}/settings")
    api_json(ctx, "PUT", base, f"/api/admin/plugins/{PLUGIN}/settings", {"values":{"note":"Keep user settings"}}, csrf, {"If-Match":f'"v{settings["version"]}"'})
    # Store a real plugin-provided entry. Schema checks and user values remain authoritative.
    entry = api_json(ctx, "POST", base, "/api/admin/content-types/ops_record/entries", {"title":"Keep user entry","slug":"keep-user-entry","values":{"note":"Keep entered content"}}, csrf, expected=201)
    with sqlite3.connect(root / "database/opendash.sqlite") as db:
        for i in range(60):
            db.execute("INSERT INTO not_found_logs(path,last_referrer) VALUES (?,?)", (f"/ops-missing-{i}", "=SUM(1,2)"))
    export = ctx.request.get(base + "/api/admin/redirects/404-log/export.csv?q=ops-missing")
    assert export.status == 200 and "private, no-store" in export.headers["cache-control"]
    rows = list(csv.reader(io.StringIO(export.text().lstrip("\ufeff"))))
    assert len(rows) == 61 and rows[1][4] == "'=SUM(1,2)", rows[:2]
    checks["whole_404_csv_formula_protection"] = "PASS"
    return user, entry


def settings_and_users(page, base, checks, artifacts):
    page.goto(base + "/admin/#/settings/permalinks")
    preset = page.locator("#permalink-post-preset")
    expect(preset).to_be_visible()
    old_preset = preset.input_value()
    preset.select_option("custom")
    custom = page.locator("#permalink-post-custom")
    old = custom.input_value()
    custom.fill("/ops/%postname%")
    expect(page.get_by_test_id("permalink-live-preview")).to_contain_text("/ops/sample-post")
    custom.fill(old)
    if old_preset != "custom":
        preset.select_option(old_preset)
    checks["permalink_live_preview"] = "PASS"
    page.goto(base + "/admin/#/users")
    page.get_by_label("Search accounts").fill("ops_editor")
    page.get_by_role("button", name="Edit account ops_editor", exact=True).first.click()
    dialog = page.get_by_test_id("user-edit-dialog")
    expect(dialog).to_be_visible()
    expect(dialog).to_have_class(__import__('re').compile("od-modal-dialog"))
    dialog.get_by_role("button", name="Cancel", exact=True).click()
    expect(dialog).not_to_be_visible()
    page.get_by_label("More actions for ops_editor", exact=True).first.click()
    page.get_by_role("menuitem", name="Change password for ops_editor", exact=True).first.click()
    expect(page.get_by_test_id("user-reset-dialog")).to_be_visible()
    page.get_by_test_id("user-reset-dialog").get_by_role("button", name="Cancel", exact=True).click()
    checks["user_filters_and_native_dialogs"] = "PASS"
    page.screenshot(path=str(artifacts / "users.png"), full_page=True)


def restore_from_artifact(ctx, page, base, csrf, checks, artifacts):
    secret = "Admin-Ops-Backup-Passphrase-123!"
    backup = api_json(ctx, "POST", base, "/api/admin/operations/backups", {"passphrase":secret,"confirm_passphrase":secret,"request_id":"b"*64}, csrf, expected=202)
    wait_job(ctx, base, backup)
    page.goto(base + "/admin/#/tools/restore")
    page.get_by_role("tab", name="Restore & safe mode", exact=True).click()
    picker = page.get_by_test_id("restore-server-artifact")
    expect(picker).to_be_visible()
    picker.select_option(backup["id"])
    page.get_by_label("Decryption passphrase", exact=True).fill(secret)
    page.get_by_role("button", name="Restore backup", exact=True).click()
    with page.expect_response(lambda r: r.url.endswith("/api/admin/operations/restores") and r.request.method == "POST") as pending:
        confirm_dialog(page)
    response = pending.value
    assert response.status == 202, response.text()
    payload = response.request.post_data_json
    assert payload["artifact_id"] == backup["id"] and "upload_id" not in payload
    result = wait_job(ctx, base, response.json())
    metadata = json.loads(result["summary_json"])
    assert metadata["artifact_id"] == backup["id"] and metadata["upload_id"] is None
    assert ctx.request.head(base + f'/api/admin/operations/backups/{backup["id"]}/file').status == 200
    checks["server_artifact_restore_preserves_original"] = "PASS"
    recovery = api_json(ctx, "GET", base, "/api/admin/operations/recovery/status")
    assert recovery["app_version"] and isinstance(recovery["safe_mode"], bool)
    checks["admin_recovery_version"] = "PASS"
    page.screenshot(path=str(artifacts / "restore.png"), full_page=True)


def plugin_workspace_and_uninstall(ctx, page, base, csrf, root, entry, checks, artifacts):
    schema = {"schema_version":1,"plugin_id":PLUGIN,"screens":[{"id":"main","title":"Operations","nodes":[
        {"kind":"form","id":"quantity-form","action_id":"save_quantity","children":[{"kind":"field","id":"quantity","label":"Quantity","field_type":"number"},{"kind":"button","id":"save-quantity","label":"Save quantity","action_id":"save_quantity"}]},
        {"kind":"tabs","id":"views","label":"Views","children":[{"kind":"list","id":"summary","label":"Summary","columns":["title"],"rows":[{"title":"Static record"}]},{"kind":"table","id":"records","label":"Records","columns":["title","count"],"data_action":"list_items","page_size":1}]}]}]}
    # Exercise the renderer's extended schema contract with a controlled producer;
    # both actions below still execute against the real native plugin worker.
    page.route(f"**/api/admin/plugins/{PLUGIN}/ui-schema", lambda route: route.fulfill(status=200,json=schema))
    page.goto(base + "/admin/#/plugins")
    page.get_by_role("button",name="Plugin settings: Admin Ops Fixture",exact=True).click()
    page.get_by_label("User note",exact=True).fill("Edited plugin note")
    current=api_json(ctx,"GET",base,f"/api/admin/plugins/{PLUGIN}/settings")
    api_json(ctx,"PUT",base,f"/api/admin/plugins/{PLUGIN}/settings",{"values":{"note":"Concurrent note","secondary":"Concurrent untouched"}},csrf,{"If-Match":f'"v{current["version"]}"'})
    page.get_by_test_id("plugin-settings-form").get_by_role("button",name="Save settings",exact=True).click()
    expect(page.get_by_test_id("plugin-settings-form").get_by_role("alert")).to_contain_text("412")
    page.get_by_role("button",name="Review latest settings and keep changes",exact=True).click()
    expect(page.get_by_label("User note",exact=True)).to_have_value("Edited plugin note")
    expect(page.get_by_label("Secondary note",exact=True)).to_have_value("Concurrent untouched")
    page.get_by_test_id("plugin-settings-form").get_by_role("button",name="Save settings",exact=True).click()
    expect(page.get_by_text("Plugin settings saved.",exact=True)).to_be_visible()
    checks["plugin_settings_412_rebase_retains_dirty_values"]="PASS"
    page.get_by_role("tab", name="Workspace", exact=True).click()
    page.get_by_role("combobox").filter(has=page.locator(f'option[value="{PLUGIN}"]')).select_option(PLUGIN)
    page.get_by_role("spinbutton", name="Quantity", exact=True).fill("7")
    with page.expect_response(lambda r: r.url.endswith("/actions/save_quantity") and r.request.method=="POST") as pending:
        page.get_by_role("button", name="Save quantity", exact=True).click()
    result = pending.value
    assert result.status == 200, result.text()
    assert result.request.post_data_json["quantity"] == 7
    assert result.json()["data"]["quantity_type"] == "number"
    expect(page.get_by_text("Static record", exact=True)).to_be_visible()
    page.get_by_role("tab", name="Records", exact=True).click()
    expect(page.get_by_text("Static record", exact=True)).not_to_be_visible()
    page.get_by_role("button", name="Load data", exact=True).click()
    expect(page.get_by_role("cell",name="First record",exact=True)).to_be_visible()
    page.get_by_role("button", name="Next", exact=True).click()
    expect(page.get_by_role("cell",name="Second record",exact=True)).to_be_visible()
    checks["plugin_workspace_typed_number_tabs_list_table_data_action"] = "PASS"
    page.screenshot(path=str(artifacts / "plugin-workspace.png"),full_page=True)
    disabled = api_json(ctx,"POST",base,f"/api/admin/plugins/{PLUGIN}/disable",{},csrf)
    stale = ctx.request.delete(base + f"/api/admin/plugins/{PLUGIN}",headers={"Origin":base,"X-CSRF-Token":csrf,"If-Match":f'"v{disabled["cas_version"]+1}"'})
    assert stale.status == 412
    page.reload()
    page.get_by_test_id(f"plugin-delete-btn-{PLUGIN}").click()
    with page.expect_response(lambda r: r.url.endswith(f"/api/admin/plugins/{PLUGIN}") and r.request.method=="DELETE") as pending:
        confirm_dialog(page,"confirm-delete-plugin")
    assert pending.value.status == 204
    with sqlite3.connect(root / "database/opendash.sqlite") as db:
        saved = db.execute("SELECT values_json FROM content_entries WHERE id=?",(entry["id"],)).fetchone()
        option = db.execute("SELECT value_json FROM theme_option_values WHERE owner_kind='plugin' AND owner_id=? AND option_key='note'",(PLUGIN,)).fetchone()
        status = db.execute("SELECT provider_status FROM content_types WHERE key='ops_record'").fetchone()
        assert saved and json.loads(saved[0])["note"] == "Keep entered content"
        assert option and json.loads(option[0]) == "Edited plugin note"
        assert status[0] == "provider_inactive"
    checks["plugin_uninstall_preserves_content_options_and_inactivates_provider"] = "PASS"
    page.unroute(f"**/api/admin/plugins/{PLUGIN}/ui-schema")


def missing_files_and_health(ctx, page, base, csrf, root, checks, artifacts):
    from e2e_helpers import make_png
    response=ctx.request.post(base+"/api/admin/media",headers={"Origin":base,"X-CSRF-Token":csrf,"Content-Type":"image/png","X-File-Name":"missing.png"},data=make_png(73))
    assert response.status==201,response.text()
    asset=response.json()
    path=root/"uploads"/"media"/asset["id"][:2]/(asset["id"]+"."+asset["extension"])
    data=path.read_bytes()
    try:
        path.unlink()
        page.goto(base+"/admin/#/tools/media-reconcile")
        page.get_by_role("button",name="Scan & plan",exact=True).click()
        expect(page.get_by_test_id("reconcile-missing-files")).to_contain_text(asset["id"])
        checks["reconcile_lists_actual_missing_files"]="PASS"
        page.screenshot(path=str(artifacts/"missing-files.png"),full_page=True)
    finally:
        path.write_bytes(data)
    attempts=[0]
    def fail_once(route):
        attempts[0]+=1
        if attempts[0]==1:route.fulfill(status=503,json={"error":"Temporarily unavailable"})
        else:route.continue_()
    page.route("**/api/admin/operations/recovery/status",fail_once)
    page.goto(base+"/admin/#/tools/health")
    expect(page.get_by_test_id("system-status-retry")).to_be_enabled()
    # Wait until the first error has rendered before retrying the real endpoint.
    expect(page.get_by_role("alert").first).to_be_visible()
    page.get_by_test_id("system-status-retry").click()
    expect(page.get_by_test_id("system-app-version")).to_be_visible()
    assert attempts[0]>=2
    checks["system_version_and_retry"]="PASS"
    page.unroute("**/api/admin/operations/recovery/status")


def smtp_save_before_test(page, ctx, base, checks):
    calls=[]
    def fake_delivery(route):
        calls.append(route.request.post_data_json)
        route.fulfill(status=200,json={"ok":True})
    page.route("**/api/admin/settings/smtp/test",fake_delivery)
    page.goto(base+"/admin/#/settings/smtp")
    # The preceding journey intentionally leaves an upload draft. Honor the guard.
    page.get_by_role("button",name="Leave page",exact=True).click()
    page.get_by_label("Enable email notifications",exact=True).check()
    page.get_by_label("SMTP host",exact=True).fill("smtp.example.com")
    page.get_by_label("Sender address (From)",exact=True).fill("sender@example.com")
    page.get_by_label("Recipient address",exact=True).fill("saved@example.com")
    page.get_by_label("Test recipient (optional)",exact=True).fill("override@example.com")
    with page.expect_response(lambda r:r.url.endswith("/settings/smtp/test") and r.request.method=="POST"):
        page.get_by_role("button",name="Save & send test",exact=True).click()
    saved=api_json(ctx,"GET",base,"/api/admin/settings/smtp")
    assert saved["recipient_address"]=="saved@example.com" and saved["host"]=="smtp.example.com"
    assert calls==[{"test_recipient":"override@example.com"}]
    page.get_by_role("combobox").filter(has=page.locator('option[value="implicit_tls"]')).select_option("implicit_tls")
    expect(page.get_by_label("Port",exact=True)).to_have_value("465")
    page.get_by_role("combobox").filter(has=page.locator('option[value="implicit_tls"]')).select_option("starttls")
    expect(page.get_by_label("Port",exact=True)).to_have_value("587")
    current=api_json(ctx,"GET",base,"/api/admin/settings/smtp")
    concurrent={k:current[k] for k in ["enabled","provider","provider_config","host","port","tls_mode","username","from_address","recipient_address"]}
    concurrent["username"]="concurrent-user";concurrent["password_update"]={"mode":"keep"}
    csrf=api_json(ctx,"GET",base,"/auth/me")["csrf_token"]
    api_json(ctx,"PUT",base,"/api/admin/settings/smtp",concurrent,csrf,{"If-Match":f'"v{current["version"]}"'})
    page.get_by_label("SMTP host",exact=True).fill("edited.example.com")
    page.get_by_role("combobox").filter(has=page.locator('option[value="replace"]')).select_option("replace")
    page.get_by_label("New password",exact=True).fill("Replacement-SMTP-Secret-123!")
    with page.expect_response(lambda r:r.url.endswith("/settings/smtp") and r.request.method=="PUT") as conflict_response:
        page.get_by_role("button",name="Save & send test",exact=True).click()
    assert conflict_response.value.status==409
    expect(page.get_by_role("alert").first).to_be_visible()
    expect(page.get_by_label("SMTP host",exact=True)).to_have_value("edited.example.com")
    assert len(calls)==1,"Test must not run after failed save"
    page.get_by_role("button",name="Review latest settings and keep changes",exact=True).click()
    expect(page.get_by_label("Username",exact=True)).to_have_value("concurrent-user")
    expect(page.get_by_label("SMTP host",exact=True)).to_have_value("edited.example.com")
    expect(page.get_by_label("New password",exact=True)).to_have_value("Replacement-SMTP-Secret-123!")
    page.get_by_role("button",name="Save email settings",exact=True).click()
    expect(page.get_by_text("Email settings saved.",exact=True)).to_be_visible()
    provider_select=page.get_by_role("combobox").filter(has=page.locator('option[value="resend"]'))
    provider_select.select_option("resend")
    expect(page.get_by_label("SMTP host",exact=True)).not_to_be_visible()
    expect(page.get_by_text("Provider changed. Enter a new credential for the selected provider or clear the saved credential before saving.",exact=True)).to_be_visible()
    cred_select=page.get_by_role("combobox").filter(has=page.locator('option[value="keep"]'))
    expect(cred_select).to_have_value("replace")
    provider_select.select_option("smtp")
    expect(cred_select).to_have_value("keep")
    provider_select.select_option("mailgun")
    page.get_by_label("Mailgun domain",exact=True).fill("mg.example.com")
    page.get_by_role("combobox").filter(has=page.locator('option[value="eu"]')).select_option("eu")
    page.get_by_label("New API key",exact=True).fill("mg-e2e-test-key-987654")
    page.get_by_role("button",name="Save email settings",exact=True).click()
    expect(page.get_by_text("Email settings saved.",exact=True)).to_be_visible()
    page.reload()
    expect(page.get_by_role("combobox").filter(has=page.locator('option[value="mailgun"]'))).to_have_value("mailgun")
    expect(page.get_by_label("Mailgun domain",exact=True)).to_have_value("mg.example.com")
    expect(page.get_by_role("combobox").filter(has=page.locator('option[value="eu"]'))).to_have_value("eu")
    expect(page.get_by_text("API key (configured)",exact=True)).to_be_visible()
    page.unroute("**/api/admin/settings/smtp/test",fake_delivery)
    checks["smtp_save_before_test_override_auto_port_and_conflict_draft"]="PASS"


def custom_language_tags(page, ctx, base, checks):
    page.goto(base+"/admin/#/settings/multilingual")
    enabled=page.get_by_test_id("multilingual-enabled-checkbox")
    expect(enabled).to_be_enabled()
    if not enabled.is_checked():enabled.click()
    expect(enabled).to_be_checked()
    page.get_by_test_id("add-locale-btn").click()
    page.get_by_test_id("new-locale-code").fill("fr-CA")
    page.get_by_test_id("add-locale-form").get_by_role("button",name="Add language",exact=True).click()
    expect(page.get_by_test_id("locale-row-fr-ca")).to_be_visible()
    snap=api_json(ctx,"GET",base,"/api/admin/locales")
    assert any(item["code"]=="fr-ca" for item in snap["items"])
    # The same suggestion control must accept unlisted language-pack tags.
    page.get_by_role("tab",name="Language packs",exact=True).click()
    locale=page.get_by_test_id("l10n-pack-locale")
    locale.fill("ca");expect(locale).to_have_value("ca")
    checks["custom_bcp47_locale_and_pack_selection"]="PASS"
