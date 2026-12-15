"""Run with Playwright and an already built binary. Each case owns a new site."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import copy
import json
import shutil
from contextlib import contextmanager
from skills_repo import package_source
from theme_kit_acceptance import BRIEFS, api, clean_env, inspect_zip, install_kit, require, session, sha
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import zipfile
from jsonschema import Draft202012Validator
from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, stop_server
from remote_website_builder_e2e import launch_e2e_server, bearer_req, mcp_call
from studio_template_regions_e2e import activate, document, save, open_studio

CMS = Path(__file__).resolve().parents[3]


def mint(binary, site, preset, *extra):
    result = subprocess.run([binary, "--site", site, "token", "create", "--name", preset,
                             "--user", "admin", "--preset", preset, "--expires-days", "1",
                             "--json", *extra], capture_output=True, check=True, env=clean_env(), timeout=45)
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


def studio(ctx, page, base, csrf, slug, node_id, original, replacement, selector, activate_first):
    if activate_first:
        activate(ctx, base, csrf, {"theme_id": slug})
    snap = document(ctx, base, "index")
    require(not snap.get("override_id"), "unexpected override before edit")
    ast = copy.deepcopy(snap["document"])

    def exact(doc):
        matches = [n for n in nodes(doc["blocks"]) if n["id"] == node_id]
        require(len(matches) == 1, "missing or ambiguous node")
        return matches[0]

    block = exact(ast)
    require(block["props"]["heading"] == original, "unexpected original heading")
    page.goto(base + "/")
    expect(page.locator(selector)).to_contain_text(original)
    block["props"]["heading"] = replacement
    saved = save(ctx, base, csrf, snap, ast)
    reopened = document(ctx, base, "index")["document"]
    assert reopened == saved["ast_json"]
    require(exact(reopened)["props"]["heading"] == replacement, "edit lost on reopen")
    assert [(n["id"], n["block_id"]) for n in nodes(reopened["blocks"])] == [
        (n["id"], n["block_id"]) for n in nodes(ast["blocks"])]
    frame = open_studio(page, base, "index")
    expect(frame.locator(selector)).to_contain_text(replacement, timeout=20000)
    public = ctx.new_page()
    try:
        require(public.goto(base + "/").status == 200, "public home unavailable")
        expect(public.locator(selector)).to_contain_text(replacement)
        expect(public.locator(selector)).not_to_contain_text(original)
    finally:
        public.close()


@contextmanager
def site_context(browser, binary, root, case):
    site = root / "site"
    site.mkdir(parents=True)
    process, base = launch_e2e_server(binary, site)
    try:
        ctx = browser.new_context()
        try:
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
            yield site, base, ctx, csrf, page, token, password
        finally:
            ctx.close()
    finally:
        stop_server(process)
        require(process.poll() is not None, "owned server still running")


def seed(base, token, recipe):
    for dry in ("true", "false"):
        api(base, token, "/api/v1/blueprint/apply?mode=upsert&dry_run=" + dry, recipe["blueprint"])


def visual(skills, root, base, token, slug, recipe):
    detail = recipe["blueprint"]["menus"][0]["items"][1]["url"]
    qa = skills / "opendash-theme-qa/scripts/visual_qa_runner.py"
    result = subprocess.run([sys.executable, "-I", qa, "--base-url", base, "--preview-theme", slug,
                             "--locale", "", "--routes", f"/,/inquiry,{detail},/remote-missing:404",
                             "--out-dir", root / "qa"], env={**clean_env(), "OPENDASH_TOKEN": token},
                            cwd=root, capture_output=True, text=True, timeout=240)
    if result.returncode:
        if result.stdout.strip().startswith("{"):
            failed = [(r["route"], r["viewport"], r["failures"]) for r in
                      json.loads(result.stdout).get("results", []) if not r["ok"]]
            if failed:
                raise AssertionError(str(failed).replace(token, "[redacted]")[:650])
        raise AssertionError(result.stderr[-500:].replace(token, "[redacted]"))
    report = json.loads(result.stdout)
    assert report["ok"] and report["surface_checks"] == 16


def run(browser, skills, binary, root, transport, case, agent=False):
    recipe = json.loads((skills / f"opendash-theme-authoring/examples/{case}/recipe.json").read_text())
    slug = recipe["new_slug"]
    archive = root / "candidate.zip"
    node, heading, _ = BRIEFS[case]
    if not agent:
        node, heading = "highlights", recipe["heading"]
    selector = "." + node if agent else ".remote-highlights"
    print("START", transport, case, "agent" if agent else "script", flush=True)
    with site_context(browser, binary, root / "original", case) as state:
        site, base, ctx, csrf, page, token, password = state
        before = api(base, token, "/api/v1/themes")["selection"]
        if agent:
            seed(base, token, recipe)
            with tempfile.TemporaryDirectory(dir="/tmp", prefix="od-client-") as tmp:
                client = Path(tmp)
                shutil.copytree(skills, client / "skills")
                session(client, base, token, transport, case)
        else:
            if transport == "rest" and case == "service":
                anonymous = browser.new_context()
                try:
                    parity(anonymous, base, binary, site, token)
                finally:
                    anonymous.close()
            cwd = root / "empty"
            cwd.mkdir()
            client = skills / "opendash-theme-authoring/examples/remote_theme_client.py"
            subprocess.run([sys.executable, "-I", client, base, transport, case], cwd=cwd,
                           env={"OPENDASH_TOKEN": token}, check=True, timeout=120)
        prefix = "/api/v1/themes/" + slug
        require(api(base, token, prefix + "/validate", {})["valid"], "invalid candidate")
        search = api(base, token, prefix + "/preview", {"route": "/?s=test"})
        require(search["status"] == 200, "search preview failed")
        visual(skills, root, base, token, slug, recipe)
        require(api(base, token, "/api/v1/themes")["selection"] == before, "premature activation")
        folder = site / "themes" / slug
        require(folder.is_dir() and not folder.is_symlink(), "candidate folder unavailable")
        subprocess.run([binary, "pack", "theme", folder, "--out", archive], check=True,
                       cwd=root, env=clean_env(), timeout=60, capture_output=True)
        digest = inspect_zip(archive, (token.encode(), password.encode()), theme=True)
        with zipfile.ZipFile(archive) as z:
            for file in folder.rglob("*"):
                if file.is_file() and file.suffix != ".mo":
                    require(z.read(file.relative_to(folder).as_posix()) == file.read_bytes(),
                            "packaged file mismatch")
        studio(ctx, page, base, csrf, slug, node, heading, "First verified edit", selector, True)
        print("PASS preview 16 surfaces and original edit", digest, flush=True)
    with site_context(browser, binary, root / "clean", case) as state:
        site, base, ctx, csrf, page, token, password = state
        require(sha(archive) == digest, "candidate changed")
        result = ctx.request.post(base + "/api/admin/themes", data=archive.read_bytes(),
                                  headers={"Origin": base, "X-CSRF-Token": csrf,
                                           "Content-Type": "application/zip"})
        require(result.status == 201, f"installation HTTP {result.status}")
        activate(ctx, base, csrf, {"theme_id": slug, "revision_id": result.json().get("revision_id")})
        require(page.goto(base + "/").status == 200, "empty home failed")
        with zipfile.ZipFile(archive) as bundle:
            for name in bundle.namelist():
                if name.startswith("assets/") and not name.endswith("/"):
                    require((site / "themes" / slug / name).read_bytes() == bundle.read(name),
                            "installed asset mismatch")
        expect(page.locator(selector)).to_contain_text(heading)
        seed(base, token, recipe)
        studio(ctx, page, base, csrf, slug, node, heading, "Clean verified edit", selector, False)
        print("PASS clean install, independent seed, edit and render", transport, case, node, flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=CMS / "target/debug/opendash")
    parser.add_argument("--case", choices=("service", "shop"))
    parser.add_argument("--transport", choices=("rest", "mcp"))
    parser.add_argument("--agents", action="store_true", help="Wait for independent client sessions")
    parser.add_argument("--skills-repo", type=Path, help="Reviewed OpenDash Skills checkout")
    parser.add_argument("--kit", type=Path, help="Reuse an operator-built kit ZIP")
    parser.add_argument("--sha256", help="Expected digest of the operator-built kit")
    args = parser.parse_args()
    if not __debug__:
        parser.error("Enable Python assertions")
    try:
        packer = package_source(args.skills_repo, args.kit, args.sha256)
    except (ValueError, OSError) as error:
        parser.error(str(error))
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        root = Path(tmp).resolve()
        bundle = args.kit or root / "kit.zip"
        if not args.kit:
            subprocess.run([sys.executable, packer,
                            "--out", bundle], check=True)
        skills = install_kit(bundle, root / "installed", args.sha256 or sha(bundle))
        print("KIT", sha(bundle), "BINARY", sha(args.binary), flush=True)
        cases = [(t, c) for c in ("service", "shop") for t in ("rest", "mcp")
                 if (not args.case or c == args.case) and (not args.transport or t == args.transport)
                 and (not args.agents or (t, c) in (("rest", "service"), ("mcp", "shop")))]
        require(cases, "no matching acceptance case")
        browser = pw.chromium.launch(channel="chrome", headless=True)
        try:
            for transport, case in cases:
                with tempfile.TemporaryDirectory(dir=tmp) as directory:
                    run(browser, skills, args.binary.resolve(), Path(directory).resolve(), transport, case, args.agents)
        finally:
            browser.close()


if __name__ == "__main__":
    main()
