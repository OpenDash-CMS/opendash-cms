"""Isolated native package/override checks; called only by the i18n E2E runner."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import base64
import io
import json
import pathlib
import subprocess
import zipfile
from e2e_helpers import api_json, set_cms_locale
from hub_test_fixture import THEME_ID as HUB_TEST_THEME_ID, build_hub_test_theme_files


def package_checks(ctx, base, csrf, root: pathlib.Path, checks):
    def api(method, path, data=None, extra=None, expected=200):
        return api_json(ctx, method, base, path, data, csrf, extra, expected)

    def items():
        return api("GET", "/api/admin/builder/blocks")["items"]

    def pointer(value, path):
        for part in path.split('/')[1:]:
            part = part.replace('~1', '/').replace('~0', '~')
            value = value[int(part)] if isinstance(value, list) else value[part]
        return value

    def update(data):
        snapshot = api("GET", "/api/admin/themes")
        package = next(p for p in snapshot["items"] if p["package_id"] == "opendash-starter")
        response = ctx.request.put(base + "/api/admin/themes/package/" + "opendash-starter".encode().hex(),
            data=data, headers={"Origin":base,"X-CSRF-Token":csrf,"Content-Type":"application/zip", "If-Match":f'"pkg-{package["install_generation"]}"'})
        assert response.status == 200, response.text()
        return response.json()

    def activate(theme):
        snapshot = api("GET", "/api/admin/themes")
        return api("PUT", "/api/admin/themes/active", {"theme_id":theme},
                   {"If-Match":f'"theme-selection-{snapshot["active"]["selection_version"]}"'})

    def archive(files):
        out = io.BytesIO()
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
            for name, data in sorted(files.items()):
                z.writestr(name, data)
        return out.getvalue()

    def source_files(directory):
        return {str(p.relative_to(directory)).replace('\\', '/'):p.read_bytes()
                for p in directory.rglob('*') if p.is_file() and p.name not in ('README.md', '.DS_Store')}

    a = "opendash-starter"
    a_endpoint = f"/api/themes/{a}/options?locale=vi"
    assert len(api("GET", a_endpoint)["fields"]) == 10

    # Install another real package with overlapping msgid; inject a text option to verify option preservation.
    b = HUB_TEST_THEME_ID
    bfiles = build_hub_test_theme_files()
    b_manifest = json.loads(bfiles["theme.json"].decode("utf-8"))
    b_manifest["options"] = [
        {
            "key": "notice_label",
            "label": "Notice Label",
            "type": "text",
            "public": True,
            "max_chars": 120,
            "default": "Default Notice",
        }
    ]
    bfiles["theme.json"] = json.dumps(b_manifest, indent=2).encode("utf-8")
    installed = ctx.request.post(base + "/api/admin/themes", data=archive(bfiles),
        headers={"Origin":base,"X-CSRF-Token":csrf,"Content-Type":"application/zip"})
    assert installed.status == 201, installed.text()
    activate(b)
    b_endpoint = f"/api/themes/{b}/options?locale=vi"
    b_options = api("GET", b_endpoint)
    b_field = next(f for f in b_options["fields"] if f["type"] == "text")
    author_values = dict(b_options["values"], **{b_field["key"]: "Authored Save"})
    saved = api("PUT", b_endpoint, {"values": author_values}, {"If-Match": f'"v{b_options["version"]}"'})
    assert saved["values"][b_field["key"]] == "Authored Save"
    original_b_values = saved["values"]
    set_cms_locale(ctx, base, csrf, "vi")
    catalog = items()
    def leaves(block):
        return [(pointer(block, path), text) for path, text in block.get("display_i18n", {}).get("labels", {}).items()]
    core_keys = {raw for block in catalog if block["owner_kind"] == "core" for raw, _ in leaves(block)}
    b_keys = {raw for block in catalog if block.get("owner_id") == b for raw, _ in leaves(block)}
    common = sorted(core_keys & b_keys)
    assert common, "Need a same-msgid/different-domain control"
    msgid = next((key for key in ["Title", "Text", "Description"] if key in common), common[0])
    override = "B-only translation"
    po = 'msgid ""\nmsgstr ""\n"Content-Type: text/plain; charset=UTF-8\\n"\n\nmsgid ' + json.dumps(msgid) + '\nmsgstr ' + json.dumps(override) + '\n'
    api("POST", "/api/admin/l10n/packs/upload", {"scope":"theme","domain":b,"locale":"vi", "filename":"test-vi.po","content_base64":base64.b64encode(po.encode()).decode()})
    overridden = items()
    assert any(text == override for block in overridden if block.get("owner_id") == b for raw, text in leaves(block) if raw == msgid)
    assert all(text != override for block in overridden if block["owner_kind"] == "core" for raw, text in leaves(block) if raw == msgid)
    api("DELETE", f"/api/admin/l10n/packs/theme/{b}/vi")
    assert all(text != override for block in items() for _, text in leaves(block))
    activate(a)
    activate(b)
    assert api("GET", b_endpoint)["values"] == original_b_values
    activate(a)
    checks.append("native-theme-A-B-A-domain-isolation-and-override-upload-delete-preserve-values")

    # The immutable 1.2.0 baseline archive tests compatibility without rewriting it.
    prefix = "cms/crates/opendash-server/src/builtin_themes/opendash-starter/"
    baseline = "b956d3ac822b53a3fc6a8ecdef52253802649124"
    names = subprocess.check_output(["git","ls-tree","-r","--name-only",baseline,prefix],cwd=root,text=True).splitlines()
    old_files = {name[len(prefix):]:subprocess.check_output(["git","show",f"{baseline}:{name}"],cwd=root) for name in names}
    update(archive(old_files))
    set_cms_locale(ctx, base, csrf, "en")
    feature = next(block for block in items() if block["block_id"] == a + "/feature-list")
    assert feature["schema"]["title"] != "Feature List", "Raw historical schema must remain historical"
    assert feature["display_i18n"]["labels"]["/schema/title"] == "Feature List"
    custom = dict(old_files)
    schema = json.loads(custom["blocks/feature-list/block.json"])
    schema["title"] = "Save"
    custom["blocks/feature-list/block.json"] = json.dumps(schema,ensure_ascii=False).encode()
    update(archive(custom))
    feature = next(block for block in items() if block["block_id"] == a + "/feature-list")
    assert feature["schema"]["title"] == "Save" and "display_i18n" not in feature
    # Explicit normal update to 3.0.0 (100% Core Blocks, 10 options); startup never performs this replacement.
    update(archive(source_files(root / prefix)))
    set_cms_locale(ctx, base, csrf, "vi")
    assert not any(block["block_id"].startswith(a + "/") for block in items())
    core_feature = next(block for block in items() if block["block_id"] == "core/feature-list")
    assert core_feature["display_i18n"]["labels"]
    assert len(api("GET", a_endpoint)["fields"]) == 10
    checks.append("native-legacy-exact-near-match-and-explicit-3-0-0-upgrade-options")
