"""Native Admin-only theme editor localization; source files remain literal."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import json
from e2e_helpers import api_json


def theme_editor_checks(ctx, page, base, csrf, locale, checks):
    prefix = "/api/admin/themes/opendash-starter"
    before = api_json(ctx, "GET", base, prefix + "/files/theme.json")
    manifest = json.loads(before["content"])
    manifest["theme_id"] = "authored-collision"
    response = ctx.request.put(base + prefix + "/files/theme.json", data={"content":json.dumps(manifest)},
        headers={"Origin":base, "X-CSRF-Token":csrf, "If-Match":before["etag"]})
    assert response.status == 422, response.text()
    body = response.json()
    assert body["code"] == "theme_validation_error"
    assert response.headers["x-opendash-error-code"] == "theme_validation_error"
    expected = ("The theme_id in theme.json cannot be changed." if locale == "en"
                else "Không được thay đổi theme_id trong theme.json.")
    assert body["error"] == expected, body
    diagnostic = body["diagnostics"][0]
    assert diagnostic["message"] == expected
    assert diagnostic["file"] == "theme.json" and diagnostic["code"] == "theme_id_immutable"
    after = api_json(ctx, "GET", base, prefix + "/files/theme.json")
    assert before == after, "Rejected save must preserve raw source and ETag"

    # Unknown root HTML is an upstream-supported host warning, not authored UI prose.
    path = prefix + "/files/i18n-note.html"
    authored = '<p>Save — Tóm tắt — {{ authored_value }}</p>'
    saved = api_json(ctx, "PUT", base, path, {"content":authored}, csrf,
                     {"If-None-Match":"*"}, expected=201)
    assert saved["warnings"] == saved["display_warnings"] == []
    reloaded = api_json(ctx, "POST", base, prefix + "/reload", None, csrf)
    raw_warning = "Unrecognized root HTML file 'i18n-note.html' was ignored at runtime."
    display_warning = (raw_warning if locale == "en" else
        "Tệp HTML gốc 'i18n-note.html' không được nhận diện và bị bỏ qua khi chạy.")
    assert raw_warning in reloaded["warnings"], reloaded
    assert display_warning in reloaded["display_warnings"], reloaded
    reread = api_json(ctx, "GET", base, path)
    assert reread["content"] == authored
    api_json(ctx, "DELETE", base, path, None, csrf, {"If-Match":reread["etag"]})
    page.goto(base + "/admin/#/appearance/themes/editor/opendash-starter", wait_until="networkidle")
    page.get_by_test_id("theme-code-editor-page").wait_for(state="visible")
    page.get_by_test_id("theme-editor-save-btn").wait_for(state="visible")
    checks.append(f"{locale}-theme-editor-diagnostics-warning-display-raw-source-etag")
