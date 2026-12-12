"""Run with Playwright and an already built binary. Each case owns a new site."""
import argparse
import copy
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
from jsonschema import Draft202012Validator
from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, stop_server
from remote_website_builder_e2e import launch_e2e_server, bearer_req, mcp_call
from studio_template_regions_e2e import activate, document, save, open_studio

CMS = Path(__file__).resolve().parents[1]


def mint(binary, site, preset, *extra):
    result = subprocess.run([binary, "--site", site, "token", "create", "--name", preset,
                             "--user", "admin", "--preset", preset, "--expires-days", "1",
                             "--json", *extra], capture_output=True, check=True)
    return json.loads(result.stdout)["token"]


def parity(ctx, base, binary, site, token):
    restricted = mint(binary, site, "custom", "--scopes", "mcp:access")
    reader = mint(binary, site, "read_only")

    def get(path, pat=token, status=200):
        resp = bearer_req(ctx, "GET", base, "/api/v1/" + path, pat)
        assert resp.status == status, (path, resp.status)
        return resp.json()

    get("field-types", restricted, 403)
    get("field-types", reader)
    assert bearer_req(ctx, "POST", base, "/api/v1/themes", reader, {"slug": "denied"}).status == 403
    denied = bearer_req(ctx, "POST", base, "/mcp", restricted, {
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "list_field_types", "arguments": {}}})
    assert denied.status == 403
    get("field-types/unknown", status=404)
    get("field-sets/core/BAD", status=400)
    assert mcp_call(ctx, base, token, "get_field_set_schema", {"id": "core/unknown"})[0]
    field_validator = Draft202012Validator(get("schemas/field"))
    for path, tool, param in [("field-types", "field_type", "type"), ("field-sets", "field_set", "id")]:
        listing = get(path)
        assert mcp_call(ctx, base, token, "list_" + tool + "s", {}) == (False, listing)
        for row in listing["items"]:
            key = row["id"]
            detail = get(path + "/" + key)
            assert mcp_call(ctx, base, token, "get_" + tool + "_schema", {param: key}) == (False, detail)
            for spec in detail.get("fields", []):
                field_validator.validate(spec)
            for variant in detail.get("variants", []):
                example = variant.get("example")
                if example:
                    field_validator.validate(example["declaration"])
                    if "stored" in example:
                        Draft202012Validator(variant["input_schema"]).validate(example["input"])
                        Draft202012Validator(variant["value_schema"]).validate(example["stored"])
            if key == "secret":
                assert detail["contexts"] == ["owner_settings"]
                assert "example" not in detail["variants"][0]
    for kind in ("theme", "block", "field", "field-set", "builder", "plugin", "blueprint"):
        expected = json.loads(subprocess.check_output([binary, "schema", kind]))
        assert get("schemas/" + kind) == expected
        reply = bearer_req(ctx, "POST", base, "/mcp", token, {
            "jsonrpc": "2.0", "id": 1, "method": "resources/read",
            "params": {"uri": "opendash://schemas/" + kind}}).json()
        assert json.loads(reply["result"]["contents"][0]["text"]) == expected
    print("PASS scope checks, registry and schema parity", flush=True)


def nodes(items):
    for node in items:
        yield node
        yield from nodes(node.get("children", []))


def studio(ctx, page, base, csrf, slug):
    activate(ctx, base, csrf, {"theme_id": slug})
    snap = document(ctx, base, "index")
    ast = copy.deepcopy(snap["document"])
    block = next(n for n in nodes(ast["blocks"]) if n["id"] == "highlights")
    block["props"]["heading"] = "Changed in Studio"
    saved = save(ctx, base, csrf, snap, ast)
    reopened = document(ctx, base, "index")["document"]
    assert reopened == saved["ast_json"]
    assert [(n["id"], n["block_id"]) for n in nodes(reopened["blocks"])] == [
        (n["id"], n["block_id"]) for n in nodes(ast["blocks"])]
    frame = open_studio(page, base, "index")
    expect(frame.locator(".remote-highlights")).to_contain_text("Changed in Studio", timeout=20000)
    public = ctx.request.get(base + "/")
    assert public.status == 200 and "Changed in Studio" in public.text() and "By appointment" in public.text()


def run(browser, skills, binary, root, transport, case):
    site = root / "site"
    site.mkdir()
    process, base = launch_e2e_server(binary, site)
    try:
        ctx = browser.new_context()
        password = secrets.token_urlsafe(18) + "a1!"
        api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": password}, expected=201)
        csrf = admin_login(ctx, base, "admin", password, cms_locale="en")
        page = ctx.new_page()
        page.goto(base + "/admin/#/settings/commerce")
        status = page.get_by_test_id("commerce-status-badge")
        expect(status).to_have_text("Disabled", timeout=20000)
        if case == "shop":
            page.get_by_test_id("commerce-toggle-btn").click()
            expect(status).to_have_text("Enabled", timeout=15000)
        token = mint(binary, site, "full_stack_developer")
        if transport == "rest" and case == "service":
            anonymous = browser.new_context()
            parity(anonymous, base, binary, site, token)
            anonymous.close()
        cwd = root / "empty"
        cwd.mkdir()
        slug = "demo-" + case
        client = skills / "opendash-theme-authoring/examples/remote_theme_client.py"
        subprocess.run([sys.executable, "-I", client, base, transport, case], cwd=cwd,
                       env={"OPENDASH_TOKEN": token}, check=True, timeout=120)
        qa = skills / "opendash-theme-qa/scripts/visual_qa_runner.py"
        result = subprocess.run([sys.executable, qa, "--base-url", base, "--preview-theme", slug,
                                 "--locale", "", "--routes", "/,/inquiry,/remote-missing:404",
                                 "--out-dir", root / "qa"], env={**os.environ, "OPENDASH_TOKEN": token},
                                capture_output=True, text=True, timeout=200)
        if result.returncode:
            if result.stdout.strip().startswith("{"):
                failed = [(r["route"], r["viewport"], r["failures"]) for r in json.loads(result.stdout).get("results", []) if not r["ok"]]
                if failed:
                    raise AssertionError(str(failed).replace(token, "[redacted]"))
            raise AssertionError(result.stderr[-700:].replace(token, "[redacted]"))
        report = json.loads(result.stdout)
        assert report["ok"] and report["surface_checks"] == 12
        studio(ctx, page, base, csrf, slug)
        print("PASS", transport, case, "12 surfaces and Studio round trip", flush=True)
        ctx.close()
    finally:
        stop_server(process)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=CMS / "target/debug/opendash")
    parser.add_argument("--case", choices=("service", "shop"))
    parser.add_argument("--transport", choices=("rest", "mcp"))
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        kit = Path(tmp).resolve() / "kit"
        subprocess.run([sys.executable, CMS / "packages/opendash-theme-kit/pack-plugin.py",
                        "--out", kit], check=True)
        browser = pw.chromium.launch(channel="chrome", headless=True)
        for case in ([args.case] if args.case else ["service", "shop"]):
            for transport in ([args.transport] if args.transport else ["rest", "mcp"]):
                with tempfile.TemporaryDirectory(dir=tmp) as directory:
                    run(browser, kit / "skills", args.binary.resolve(), Path(directory).resolve(), transport, case)
        browser.close()


if __name__ == "__main__":
    main()
