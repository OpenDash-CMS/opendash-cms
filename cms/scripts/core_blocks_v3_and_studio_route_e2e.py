#!/usr/bin/env python3
"""Chrome Playwright E2E for Wave 3: archive-loop filter pills, entry-field formats, countdown/form props, and /studio route."""
from __future__ import annotations

import argparse
import json
import os
import pathlib
import platform
import shutil
import subprocess
import sys
import tempfile
import threading
import zipfile

from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, launch_server, stop_server

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
EXE_NAME = "opendash.exe" if platform.system() == "Windows" else "opendash"
QA_RUNNER = REPO_ROOT / ".agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py"


def resolve_default_binary() -> pathlib.Path:
    cands: list[pathlib.Path] = []
    if cargo_target := os.environ.get("CARGO_TARGET_DIR"):
        cands.append(pathlib.Path(cargo_target) / "debug" / EXE_NAME)
    for parent in (REPO_ROOT.parent, REPO_ROOT.parent.parent):
        cands.extend(p / "debug" / EXE_NAME for p in sorted(parent.glob(".cargo-target-*")))
    cands.append(REPO_ROOT / "cms/target/debug" / EXE_NAME)
    return next((c for c in cands if c.is_file()), cands[-1])


def _sibling(subpath: str) -> pathlib.Path:
    for p in (REPO_ROOT.parent, REPO_ROOT.parent.parent):
        if (cand := p / subpath).exists():
            return cand
    return REPO_ROOT.parent / subpath


def close_pw(pw, browser=None) -> None:
    done = threading.Event()
    def _close() -> None:
        for fn in (lambda: browser and browser.close(), pw.stop):
            try:
                fn()
            except Exception:
                pass
        done.set()
    threading.Thread(target=_close, daemon=True).start()
    if done.wait(timeout=3.0):
        return
    pid = getattr(getattr(getattr(getattr(pw, "_impl_obj", None), "_connection", None), "_transport", None), "_proc", None)
    if getattr(pid, "pid", None) is not None and os.name == "nt":
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid.pid)], capture_output=True, check=False)


def zip_dir(src_dir: pathlib.Path, out_zip: pathlib.Path, *, wrapper: str = "") -> None:
    with zipfile.ZipFile(out_zip, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for path in sorted(src_dir.rglob("*")):
            if path.is_file():
                zf.write(path, f"{wrapper}/{path.relative_to(src_dir).as_posix()}" if wrapper else path.relative_to(src_dir).as_posix())


def create_fallback_packages(work: pathlib.Path) -> tuple[pathlib.Path, pathlib.Path]:
    tdir = work / "demo-dental"
    (tdir / "template-part").mkdir(parents=True, exist_ok=True)
    manifest = {
        "manifest_version": 1, "theme_id": "demo-dental", "name": "Demo Dental", "version": "1.0.0",
        "core_tailwind": True, "tailwind": "none",
        "templates": [
            {"kind": "index", "file": "index.html"}, {"kind": "page", "file": "page.html"}, {"kind": "single", "file": "single.html"},
            {"kind": "archive", "content_type": "treatment", "file": "archive-treatment.html"},
            {"kind": "taxonomy", "file": "taxonomy.html"}, {"kind": "taxonomy", "taxonomy": "treatment_category", "file": "taxonomy.html"},
        ],
        "declarations": {
            "taxonomy_definitions": [{"key": "treatment_category", "label": "Treatment Categories", "hierarchical": False, "public": True, "rewrite_base": "treatment-category"}],
            "content_types": [{"key": "treatment", "label": "Treatments", "singular_label": "Treatment", "taxonomies": ["treatment_category"], "rewrite_base": "treatments", "settings": {"public": True, "has_archive": True, "publication": "draft_publish"}}],
            "field_groups": [{"local_key": "treatment_details", "title": "Details", "location": [[{"param": "content_type", "op": "eq", "value": "treatment"}]], "fields": [{"key": "fee_range", "label": "Fee", "type": "text", "acl": {"min_view_role": "editor", "min_edit_role": "editor", "public_exposure": "public"}}]}],
        },
        "parts": {"header": "template-part/header.html", "footer": "template-part/footer.html"}, "part_formats": {"header": "blocks", "footer": "blocks"},
    }
    (tdir / "theme.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    (tdir / "template-part/header.html").write_text('<!-- od:core/section {"id":"hdr","props":{"tag":"header"}} --><!-- od:core/site-brand {"id":"br"} /--><!-- /od:core/section -->', encoding="utf-8")
    (tdir / "template-part/footer.html").write_text('<!-- od:core/section {"id":"ftr","props":{"tag":"footer"}} --><!-- od:core/text {"id":"ft","props":{"content":"<p>Footer</p>"}} /--><!-- /od:core/section -->', encoding="utf-8")
    shell = '{{ od_part("header") }}<main id="main-content" class="max-w-6xl mx-auto p-6">{{ od_content() }}</main>{{ od_part("footer") }}'
    for name in ("index.html", "page.html", "single.html", "archive-treatment.html", "taxonomy.html"):
        body = shell if name in ("page.html", "single.html") else shell.replace("{{ od_content() }}", '<h1 class="text-2xl font-bold">Treatments</h1>')
        (tdir / name).write_text(f'<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">{{{{ od_head() }}}}</head><body>{body}{{{{ od_footer() }}}}</body></html>', encoding="utf-8")
    theme_zip = work / "demo-dental.zip"
    zip_dir(tdir, theme_zip)

    bdir = work / "demo-bp"
    bdir.mkdir(parents=True, exist_ok=True)
    bp = {
        "blueprint_version": 1,
        "site": {"title": "Demo Dental", "tagline": "Calm Care", "content_language": "en", "cms_locale": "en"},
        "contact_forms": [{"slug": "appointment-request", "title": "Booking", "status": "active", "schema": {"version": 1, "fields": [{"key": "preferred_studio", "label": "Studio", "kind": "select", "required": True, "options": ["District 1", "Thao Dien"]}]}}],
        "terms": [{"taxonomy": "treatment_category", "slug": "preventive", "name": "Preventive"}, {"taxonomy": "treatment_category", "slug": "restorative", "name": "Restorative"}],
        "entries": [
            {"content_type": "page", "slug": "home", "title": "Home", "status": "published", "content": "<h1>Demo Dental Home</h1>"},
            {"content_type": "treatment", "slug": "routine-clean", "title": "Routine Clean", "status": "published", "terms": [{"taxonomy": "treatment_category", "slug": "preventive"}], "fields": {"fee_range": "$75"}},
            {"content_type": "treatment", "slug": "digital-xrays", "title": "Digital X-Rays", "status": "published", "terms": [{"taxonomy": "treatment_category", "slug": "restorative"}], "fields": {}},
        ],
        "reading": {"home_page_slug": "home"},
    }
    (bdir / "blueprint.json").write_text(json.dumps(bp, indent=2), encoding="utf-8")
    bp_zip = work / "demo-bp.zip"
    zip_dir(bdir, bp_zip, wrapper="demo-bp")
    return theme_zip, bp_zip


def save_override(ctx, base: str, csrf: str, target: dict, canonical_key: str, doc: dict) -> None:
    snap = api_json(ctx, "GET", base, f"/api/admin/studio/template-document?target={canonical_key}")
    prev = api_json(ctx, "POST", base, "/api/admin/studio/preview", {"target": target, "document": doc}, csrf)
    payload = {"target": target, "document": doc, "source_token": snap["source_token"], "region_key": snap["region_key"]}
    if prev.get("candidate_token"):
        payload["candidate_token"] = prev["candidate_token"]
    api_json(ctx, "PUT", base, "/api/admin/template-overrides", payload, csrf)


def archive_doc() -> dict:
    return {
        "schema_version": 1,
        "blocks": [{"id": "s-tr", "block_id": "core/section", "children": [{"id": "r-tr", "block_id": "core/row", "children": [{"id": "c-tr", "block_id": "core/column", "children": [
            {"id": "at-tr", "block_id": "core/archive-title", "props": {"tag": "h1"}},
            {"id": "al-tr", "block_id": "core/archive-loop", "props": {"show_taxonomy_filter": True, "filter_taxonomy": "treatment_category", "filter_all_label": "All Care", "filter_all_url": "/treatments", "filter_hide_empty": True}, "children": [
                {"id": "li-tr", "block_id": "core/loop-item", "children": [
                    {"id": "et-tr", "block_id": "core/entry-title", "props": {"tag": "h2", "link_to_entry": True}},
                    {"id": "ef-tr", "block_id": "core/entry-field", "props": {"field_key": "fee_range", "label_mode": "hide", "display_format": "badge", "badge_tone": "success", "prefix": "Fee: ", "suffix": " /visit", "fallback": "Custom quote"}},
                ]}
            ]},
        ]}]}]}],
    }


def run_suite(args: argparse.Namespace) -> dict:
    use_real = (not args.fallback_fixture) and args.theme_dir.is_dir() and args.blueprint_dir.is_dir()
    with tempfile.TemporaryDirectory(prefix="wave3-e2e-") as tmpdir:
        tmp = pathlib.Path(tmpdir).resolve()
        site, work = tmp / "site", tmp / "pkg"
        site.mkdir(mode=0o700)
        work.mkdir()
        bp_zip = work / "bp.zip"
        if use_real:
            tmeta = json.loads((args.theme_dir / "theme.json").read_text(encoding="utf-8"))
            shutil.copytree(args.theme_dir, site / "themes" / tmeta["theme_id"])
            zip_dir(args.blueprint_dir, bp_zip, wrapper=args.blueprint_dir.name)
            theme_zip = None
        else:
            theme_zip, bp_zip = create_fallback_packages(work)

        server, base = launch_server(args.binary, site)
        console_errors: list[str] = []
        page_errors: list[str] = []
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel="chrome", headless=True)
                try:
                    ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                    page = ctx.new_page()
                    page.on("pageerror", lambda e: page_errors.append(str(e)))
                    page.on("console", lambda m: console_errors.append(f"{m.type}: {m.text}") if m.type == "error" else None)
                    page.add_init_script("document.addEventListener('securitypolicyviolation', e => { window.__odCspV = (window.__odCspV || []); window.__odCspV.push(e.violatedDirective); });")

                    pw_admin = "Wave3-Admin-Pass-123!"
                    api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": pw_admin}, expected=201)
                    csrf = admin_login(ctx, base, "admin", pw_admin, cms_locale="en")
                    page.goto(f"{base}/admin/", wait_until="networkidle")

                    if theme_zip is not None:
                        page.goto(f"{base}/admin/#/appearance/themes/install", wait_until="networkidle")
                        page.locator('input[type="checkbox"]').first.check()
                        page.get_by_test_id("themes-upload").set_input_files(str(theme_zip))
                        expect(page.get_by_text("Quản lý giao diện hoặc nhập demo blueprint").or_(page.get_by_text("Manage themes or import a demo blueprint"))).to_be_visible(timeout=20000)
                        ver_sel = api_json(ctx, "GET", base, "/api/admin/themes")["active"]["selection_version"]
                        api_json(ctx, "PUT", base, "/api/admin/themes/active", {"theme_id": "demo-dental"}, csrf, {"If-Match": f'"theme-selection-{ver_sel}"'})

                    page.goto(f"{base}/admin/#/appearance/themes", wait_until="networkidle")
                    page.get_by_test_id("blueprint-file-input").set_input_files(str(bp_zip))
                    expect(page.get_by_test_id("blueprint-dry-run-summary")).to_be_visible(timeout=20000)
                    page.get_by_test_id("blueprint-apply-button").click()
                    expect(page.get_by_test_id("blueprint-apply-success")).to_be_visible(timeout=30000)

                    doc = archive_doc()
                    save_override(ctx, base, csrf, {"kind": "archive", "content_type": "treatment"}, "archive:type:treatment", doc)
                    save_override(ctx, base, csrf, {"kind": "taxonomy", "taxonomy": "treatment_category"}, "taxonomy:key:treatment_category", doc)

                    forms = api_json(ctx, "GET", base, "/api/admin/contact/forms")
                    items = forms if isinstance(forms, list) else forms.get("items", [])
                    form_id = str(next(f["id"] for f in items if f.get("status") == "active"))
                    spage = api_json(ctx, "POST", base, "/api/admin/content-types/page/entries", {"slug": "studio", "title": "Dental Studio Space", "values": {}}, csrf, expected=201)
                    pid, ver = spage["id"], spage["version"]
                    api_json(ctx, "PUT", base, f"/api/admin/entries/page/{pid}/builder", {
                        "document": {"schema_version": 1, "blocks": [{"id": "ps1", "block_id": "core/section", "children": [{"id": "pr1", "block_id": "core/row", "children": [{"id": "pc1", "block_id": "core/column", "children": [
                            {"id": "ph1", "block_id": "core/heading", "props": {"level": "h1", "text": "Welcome to Our Studio"}},
                            {"id": "pcd1", "block_id": "core/countdown", "props": {"target_datetime": "2030-01-01T00:00:00Z", "days_label": "D", "hours_label": "H", "minutes_label": "M", "seconds_label": "S"}},
                            {"id": "pcf1", "block_id": "core/contact-form", "props": {"form_id": form_id, "select_placeholder": "Choose service option"}},
                        ]}]}]}]}
                    }, csrf, {"If-Match": f'"v{ver}"'})
                    ver2 = api_json(ctx, "GET", base, f"/api/admin/content-types/page/entries/{pid}")["version"]
                    api_json(ctx, "POST", base, f"/api/admin/content-types/page/entries/{pid}/publication", {"status": "published"}, csrf, {"If-Match": f'"v{ver2}"'})

                    slash = ctx.request.get(f"{base}/studio/", max_redirects=0)
                    assert slash.status == 301 and slash.headers.get("location", "").endswith("/studio")

                    for vp in ({"width": 1440, "height": 900}, {"width": 390, "height": 844}):
                        page.set_viewport_size(vp)
                        page.goto(f"{base}/studio", wait_until="networkidle")
                        expect(page.locator("h1")).to_contain_text("Welcome to Our Studio")
                        expect(page.locator("[data-od-countdown]")).to_contain_text("D")
                        assert page.locator("select option[value='']", has_text="Choose service option").count() >= 1
                        assert page.evaluate("() => document.documentElement.scrollWidth - window.innerWidth") <= 1

                        page.goto(f"{base}/treatments", wait_until="networkidle")
                        nav = page.locator("nav.od-archive-filters")
                        expect(nav).to_be_visible()
                        expect(nav.locator('a[aria-current="page"]')).to_contain_text("All Care")
                        assert page.locator(".od-entry-field", has_text="Fee:").count() >= 1
                        assert page.locator(".od-entry-field", has_text="Custom quote").count() >= 1
                        assert page.evaluate("() => document.documentElement.scrollWidth - window.innerWidth") <= 1

                    term = page.locator("nav.od-archive-filters a.od-filter-pill").nth(1)
                    href, name = term.get_attribute("href") or "", term.inner_text().strip()
                    term.click()
                    page.wait_for_url(f"**{href}", timeout=15000)
                    expect(page.locator('nav.od-archive-filters a[aria-current="page"]')).to_contain_text(name)
                    page.locator("nav.od-archive-filters a.od-filter-pill", has_text="All Care").click()
                    page.wait_for_url("**/treatments", timeout=15000)

                    page.set_viewport_size({"width": 1440, "height": 900})
                    page.goto(f"{base}/admin/#/studio/templates/archive%3Atype%3Atreatment", wait_until="networkidle")
                    page.wait_for_function("() => (document.querySelector('iframe#canvas')?.getAttribute('srcdoc') || '').includes('od-archive-filters')", timeout=20000)
                    srcdoc = page.locator("iframe#canvas").get_attribute("srcdoc") or ""
                    assert "od-archive-filters" in srcdoc and "#preview-term-" in srcdoc
                    assert page.evaluate("() => document.documentElement.scrollWidth - window.innerWidth") <= 1

                    csp_v = page.evaluate("() => window.__odCspV || []")
                    assert not page_errors and not csp_v and not console_errors, (page_errors, csp_v, console_errors)
                finally:
                    close_pw(pw, browser)

            qa_report = None
            if args.visual_qa:
                qa_out = tmp / "qa"
                res = subprocess.run([sys.executable, str(QA_RUNNER), "--base-url", base, "--routes", "/,/treatments,/studio", "--out-dir", str(qa_out)], capture_output=True, text=True, check=False)
                assert res.returncode == 0, f"visual_qa_runner failed: {res.stdout}\n{res.stderr}"
                qa_report = "passed"
            return {"ok": True, "mode": "aura-dental" if use_real else "fallback-fixture", "form_id": form_id, "visual_qa": qa_report}
        finally:
            stop_server(server)


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--binary", type=pathlib.Path, default=resolve_default_binary())
    p.add_argument("--theme-dir", type=pathlib.Path, default=_sibling("opendash-themes/themes/aura-dental"))
    p.add_argument("--blueprint-dir", type=pathlib.Path, default=_sibling("opendash-themes/blueprints/aura-dental"))
    p.add_argument("--fallback-fixture", action="store_true")
    p.add_argument("--visual-qa", action="store_true")
    args = p.parse_args()
    print(json.dumps(run_suite(args)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
