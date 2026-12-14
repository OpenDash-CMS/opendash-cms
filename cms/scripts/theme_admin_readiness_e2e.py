"""Exercise the Admin with an isolated site. Never touch a supplied site."""
import argparse
import json
from pathlib import Path
import secrets
import tempfile
from playwright.sync_api import sync_playwright, expect
from studio_template_regions_e2e import fixture_theme, launch_studio_server
from e2e_helpers import api_json, admin_login, stop_server
from commerce_transactions_e2e import ROUTES
from theme_portability_e2e import blueprint, post


def exercise(ctx, base, root):
    password = secrets.token_hex(18) + "Aa3!"
    api_json(ctx, "POST", base, "/auth/setup", dict(username="admin", password=password), expected=201)
    csrf = admin_login(ctx, base, "admin", password, cms_locale="en")
    headers = {"Origin": base, "X-CSRF-Token": csrf}
    api_json(ctx, "POST", base, "/api/admin/commerce/toggle", {"enabled": True}, csrf)
    slug = "readiness-test"
    package = root / "synthetic.zip"
    package.write_bytes(fixture_theme(slug))
    page = ctx.new_page()
    page.set_default_timeout(30000)
    btn = page.get_by_test_id
    page.goto(base + "/admin/#/appearance/themes/install", wait_until="networkidle")
    btn("themes-upload").set_input_files(str(package))
    btn("themes-upload-submit").click()
    btn("quality-"+slug).click()
    expect(btn("audit-counts")).to_be_visible()
    page.keyboard.press("Escape")
    page.get_by_role("button", name="Activate installed theme").click()
    btn("starter-"+slug).click()
    data = blueprint(entries=[post("intro-sample", status="draft")])
    source = root / "starter.json"
    source.write_text(json.dumps(data))
    btn("starter-file").set_input_files(str(source))
    btn("starter-submit").click()
    expect(btn("starter-preview")).to_be_visible()
    btn("starter-submit").click()
    expect(btn("starter-dialog")).to_contain_text("Sample content added")
    page.keyboard.press("Escape")
    print("PASS ZIP, inactive check, activation, starter preview and apply", flush=True)

    def audit(payload):
        return ctx.request.post(base+"/api/v1/themes/"+slug+"/audit", headers=headers, data=payload)

    path = base+"/api/v1/themes/"+slug+"/starter"
    assert ctx.request.post(path, headers=headers, data=dict(blueprint=data)).status == 409
    legacy = audit({}).json()
    assert legacy["editability"]["version"] == 1
    assert audit({"inventory_page": {"cursor": "bad"}}).status == 400
    blocks = [dict(id=f"demo-{n}", block_id="core/heading",
                   props=dict(text="Demo")) for n in range(100)]
    entries = [post(f"demo-{n}", builder_blocks=blocks) for n in range(6)]
    api_json(ctx, "POST", base, "/api/admin/blueprint/apply?dry_run=false", blueprint(entries=entries), csrf)
    first = audit({"inventory_page": {}}).json()["editability"]
    assert first["version"] == 2 and first["scanned"]["blocks"] >= 600
    cursor = first["next_cursor"]
    second = audit({"inventory_page": {"cursor":cursor}}).json()["editability"]
    assert second["snapshot"] == first["snapshot"] and second["start"] == len(first["rows"])
    page.set_viewport_size({"width":390,"height":844})
    page.goto(base+"/admin/#/appearance/themes",wait_until="networkidle")
    btn("quality-"+slug).click()
    n = first["scanned"]["blocks"]
    expect(btn("audit-counts")).to_contain_text(f"{n}/{n}")
    page.keyboard.press("Escape")
    print("PASS V1, V2 pagination and mobile Admin",flush=True)

    page.set_viewport_size({"width":1440,"height":900})
    page.goto(base+"/admin/#/studio/templates",wait_until="networkidle")
    btn("studio-commerce-layouts").click()
    btn("layout-create-cart").click()
    btn("layout-back").click()
    btn("confirm-dialog-confirm").click()
    expect(btn("layout-create-cart")).to_be_enabled()
    for route in ROUTES:
        btn("layout-create-"+route).click()
        expect(btn("layout-save")).to_be_enabled()
        btn("layout-save").click()
        btn("confirm-dialog-confirm").click()
        expect(btn("layout-status")).to_contain_text("Saved ")
        btn("layout-back").click()
        btn("layout-open-"+route).click()
        expect(btn("layout-diagram")).to_be_visible()
        btn("layout-back").click()
        print("PASS default",route,flush=True)
    assert audit({"inventory_page":{"cursor":cursor}}).status==409


if __name__ == "__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--binary",required=True,type=Path)
    args=parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="theme-ready-") as tmp, sync_playwright() as pw:
        root=Path(tmp).resolve()
        proc,base=launch_studio_server(args.binary.resolve(),root,root/"server.log")
        try:
            browser=pw.chromium.launch()
            exercise(browser.new_context(viewport={"width":1440,"height":900}),base,root)
            browser.close()
        finally:
            stop_server(proc)
