#!/usr/bin/env python3
"""Chrome Playwright E2E for Wave 3: archive-loop filter pills, entry-field formats, countdown/form props, and /studio route."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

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

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
EXE_NAME = "opendash.exe" if platform.system() == "Windows" else "opendash"



def resolve_default_binary() -> pathlib.Path:
    cands: list[pathlib.Path] = []
    if cargo_target := os.environ.get("CARGO_TARGET_DIR"):
        cands.append(pathlib.Path(cargo_target) / "debug" / EXE_NAME)
    cands.append(REPO_ROOT / "cms/target/debug" / EXE_NAME)
    for parent in (REPO_ROOT.parent, REPO_ROOT.parent.parent):
        cands.extend(p / "debug" / EXE_NAME for p in sorted(parent.glob(".cargo-target-*")))
    existing = [c for c in cands if c.is_file()]
    return max(existing, key=lambda c: c.stat().st_mtime) if existing else cands[0]


def _sibling(subpath: str) -> pathlib.Path:
    for p in (REPO_ROOT.parent, REPO_ROOT.parent.parent, REPO_ROOT.parent.parent / "repos"):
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
            "content_types": [{"key": "treatment", "label": "Treatments", "singular_label": "Treatment", "taxonomies": ["treatment_category"], "rewrite_base": "treatments", "settings": {"public": True, "has_archive": True, "publication": "draft_publish", "supports": ["editor", "featured_image", "excerpt"]}}],
            "field_groups": [{"local_key": "treatment_details", "title": "Details", "location": [[{"param": "content_type", "op": "eq", "value": "treatment"}]], "fields": [{"key": "fee_range", "label": "Fee", "type": "text", "acl": {"min_view_role": "editor", "min_edit_role": "editor", "public_exposure": "public"}}]}],
        },
        "parts": {"header": "template-part/header.html", "footer": "template-part/footer.html"}, "part_formats": {"header": "blocks", "footer": "blocks"},
    }
    (tdir / "theme.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    (tdir / "template-part/header.html").write_text('<!-- od:core/site-brand {"id":"hdr-brand"} /-->', encoding="utf-8")
    (tdir / "template-part/footer.html").write_text('<!-- od:core/text {"id":"ftr-text","props":{"content":"<p>Footer</p>"}} /-->', encoding="utf-8")
    hdr, ftr = '{{ od_part("header") }}<main id="main-content" class="max-w-6xl mx-auto p-6">', '</main>{{ od_part("footer") }}'
    arch_main = '<!-- od:layout {"key":"main"} --><!-- od:core/section {"id":"sec-arch"} --><!-- od:core/row {"id":"row-arch"} --><!-- od:core/column {"id":"col-arch"} --><!-- od:core/archive-title {"id":"arch-title","props":{"tag":"h1"}} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section --><!-- /od:layout -->'
    bodies = {
        "index.html": "{{ od_content() }}",
        "page.html": "<h1>{{ entry.title }}</h1>{{ od_content() }}",
        "single.html": "<h1>{{ entry.title }}</h1>{{ od_content() }}",
        "archive-treatment.html": arch_main,
        "taxonomy.html": arch_main,
    }
    for name, inner in bodies.items():
        (tdir / name).write_text(f'<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">{{{{ od_head() }}}}</head><body>{hdr}{inner}{ftr}{{{{ od_footer() }}}}</body></html>', encoding="utf-8")
    theme_zip, bp_zip = work / "demo-dental.zip", work / "demo-bp.zip"
    zip_dir(tdir, theme_zip)
    bdir = work / "demo-bp"
    bdir.mkdir(parents=True, exist_ok=True)
    bp = {
        "blueprint_version": 1, "site": {"title": "Demo Dental", "tagline": "Calm Care", "content_language": "en", "cms_locale": "en"},
        "contact_forms": [{"slug": "appointment-request", "title": "Booking", "status": "active", "schema": {"version": 1, "fields": [{"key": "preferred_studio", "label": "Studio", "kind": "select", "required": True, "options": ["District 1", "Thao Dien"]}]}}],
        "terms": [{"taxonomy": "treatment_category", "slug": "preventive", "name": "Preventive"}, {"taxonomy": "treatment_category", "slug": "restorative", "name": "Restorative"}],
        "entries": [
            {"content_type": "page", "slug": "home", "title": "Home", "status": "published", "fields": {"body": "<p>Demo Dental Overview</p>"}},
            {"content_type": "treatment", "slug": "routine-clean", "title": "Routine Clean", "status": "published", "terms": [{"taxonomy": "treatment_category", "slug": "preventive"}], "fields": {"fee_range": "$75"}},
            {"content_type": "treatment", "slug": "digital-xrays", "title": "Digital X-Rays", "status": "published", "terms": [{"taxonomy": "treatment_category", "slug": "restorative"}], "fields": {}},
        ],
        "reading": {"home_page_slug": "home"},
    }
    (bdir / "blueprint.json").write_text(json.dumps(bp, indent=2), encoding="utf-8")
    zip_dir(bdir, bp_zip, wrapper="demo-bp")
    return theme_zip, bp_zip


def save_override(ctx, base: str, csrf: str, target: dict, canonical_key: str, doc: dict) -> str:
    snap = api_json(ctx, "GET", base, f"/api/admin/studio/template-document?target={canonical_key}")
    prev = api_json(ctx, "POST", base, "/api/admin/studio/preview", {"target": target, "document": doc}, csrf)
    payload = {"target": target, "document": doc, "source_token": snap["source_token"], "region_key": snap["region_key"]}
    if prev.get("candidate_token"):
        payload["candidate_token"] = prev["candidate_token"]
    res = ctx.request.fetch(base + "/api/admin/template-overrides", method="PUT", headers={"Content-Type": "application/json", "Origin": base, "X-CSRF-Token": csrf}, data=json.dumps(payload))
    assert res.status in (200, 201), (res.status, res.text()[:260])
    return prev["html"]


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
    if args.visual_qa:
        from skills_repo import QA, checkout
        qa_runner = checkout(args.skills_repo) / QA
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
        console_errors, bad_urls, page_errors = [], [], []
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel="chrome", headless=True)
                try:
                    ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                    page = ctx.new_page()
                    page.on("pageerror", lambda e: page_errors.append(str(e)))
                    page.on("response", lambda r: bad_urls.append(f"{r.status} {r.url}") if r.status >= 400 and not r.url.endswith("/favicon.ico") else None)
                    page.on("console", lambda m: console_errors.append(f"{m.type}: {m.text}") if m.type == "error" and not (m.location or {}).get("url", "").endswith("/favicon.ico") else None)
                    page.add_init_script("document.addEventListener('securitypolicyviolation', e => { window.__odCspV = (window.__odCspV || []); window.__odCspV.push(e.violatedDirective); });")

                    pw_admin = "Wave3-Admin-Pass-123!"
                    api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": pw_admin}, expected=201)
                    csrf = admin_login(ctx, base, "admin", pw_admin, cms_locale="en")
                    page.goto(f"{base}/admin/", wait_until="networkidle")

                    if theme_zip is not None:
                        page.goto(f"{base}/admin/#/appearance/themes/install", wait_until="networkidle")
                        page.locator('input[type="checkbox"]').first.check()
                        page.get_by_test_id("themes-upload").set_input_files(str(theme_zip))
                        page.get_by_test_id("themes-upload-submit").click()
                        expect(page.get_by_text("Đã cài đặt và kích hoạt giao diện.").or_(page.get_by_text("Theme installed and activated."))).to_be_visible(timeout=20000)

                    page.goto(f"{base}/admin/#/appearance/themes", wait_until="networkidle")
                    page.get_by_test_id("themes-workspace-tabs-import").click()
                    expect(page.get_by_test_id("blueprint-import-section")).to_be_visible(timeout=15000)
                    page.get_by_test_id("blueprint-mode-select").select_option("create_only")
                    page.get_by_test_id("blueprint-file-input").set_input_files(str(bp_zip))
                    expect(page.get_by_test_id("blueprint-dry-run-summary")).to_be_visible(timeout=20000)
                    page.get_by_test_id("blueprint-apply-button").click()
                    expect(page.get_by_test_id("blueprint-apply-success")).to_be_visible(timeout=30000)
                    console_errors.clear(); bad_urls.clear()

                    if use_real:
                        tr_empty = api_json(ctx, "POST", base, "/api/admin/content-types/treatment/entries", {"slug": "initial-consult", "title": "Initial Consult", "values": {}}, csrf, expected=201)
                        api_json(ctx, "POST", base, f"/api/admin/content-types/treatment/entries/{tr_empty['id']}/publication", {"status": "published"}, csrf, {"If-Match": f'"v{tr_empty["version"]}"'})

                    doc = archive_doc()
                    if not use_real:
                        import copy
                        assert not api_json(ctx, "GET", base, "/api/admin/commerce/settings")["enabled"]
                        for i in range(5):
                            entry = api_json(ctx, "POST", base, "/api/admin/content-types/treatment/entries",
                                {"slug": f"probe-{i}", "title": "LongTitle" * 10 + str(i), "values": {}}, csrf, expected=201)
                            api_json(ctx, "POST", base, f"/api/admin/content-types/treatment/entries/{entry['id']}/publication",
                                     {"status": "published"}, csrf, {"If-Match": f'"v{entry["version"]}"'})
                        items = doc["blocks"][0]["children"][0]["children"][0]["children"]
                        loop = items[-1]
                        for tag, cols, gap in [("scalar", 4, 0), ("extreme", dict(desktop=6,tablet=6,mobile=6), 64)]:
                            clone = copy.deepcopy(loop)
                            clone["id"] = "grid-" + tag
                            clone["props"] = {"columns": cols, "gap": gap}
                            if tag == "scalar":
                                clone["props"]["padding"] = dict(top=14, bottom=14, left=14, right=14)
                            for child in [clone["children"][0], *clone["children"][0]["children"]]:
                                child["id"] += "-" + tag
                            items.append(clone)
                        loop["props"].update(columns=dict(desktop=4, tablet=2, mobile=1), gap=dict(desktop=24,tablet=16,mobile=0))
                    preview = save_override(ctx, base, csrf, {"kind": "archive", "content_type": "treatment"}, "archive:type:treatment", doc)
                    if not use_real:
                        from theme_layout_e2e import measure_grid_documents
                        saved = api_json(ctx, "GET", base, "/api/admin/studio/template-document?target=archive:type:treatment")
                        assert saved["document"]["blocks"][0]["children"][0]["children"][0]["children"][1]["props"]["gap"]["mobile"] == 0
                        measure_grid_documents(ctx, base, "/treatments", preview, [
                            ('.od-archive-loop-wrap .od-archive-loop', (4,2,1), (24,16,0)),
                            ('[data-od-node-scope$="-grid-scalar"].od-archive-loop', (4,2,1), (0,0,0)),
                            ('[data-od-node-scope$="-grid-extreme"].od-archive-loop', (6,6,6), (64,64,64)),
                        ])
                    save_override(ctx, base, csrf, {"kind": "taxonomy", "taxonomy": "treatment_category"}, "taxonomy:key:treatment_category", archive_doc())

                    forms = api_json(ctx, "GET", base, "/api/admin/contact/forms")
                    items = forms if isinstance(forms, list) else forms.get("items", [])
                    form_id = str(next(f["id"] for f in items if f.get("status") == "active"))
                    spage = api_json(ctx, "POST", base, "/api/admin/content-types/page/entries", {"slug": "studio", "title": "Dental Studio Space", "values": {}}, csrf, expected=201)
                    pid, ver = spage["id"], spage["version"]
                    api_json(ctx, "PUT", base, f"/api/admin/entries/page/{pid}/builder", {
                        "schema_version": 1, "blocks": [{"id": "ps1", "block_id": "core/section", "children": [{"id": "pr1", "block_id": "core/row", "children": [{"id": "pc1", "block_id": "core/column", "children": [
                            {"id": "ph1", "block_id": "core/heading", "props": {"level": "h2", "text": "Welcome to Our Studio"}},
                            {"id": "pcd1", "block_id": "core/countdown", "props": {"target_datetime": "2030-01-01T00:00:00Z", "days_label": "D", "hours_label": "H", "minutes_label": "M", "seconds_label": "S"}},
                            {"id": "pcf1", "block_id": "core/contact-form", "props": {"form_id": form_id, "select_placeholder": "Choose service option"}},
                        ]}]}]}]
                    }, csrf, {"If-Match": f'"v{ver}"'})
                    ver2 = api_json(ctx, "GET", base, f"/api/admin/content-types/page/entries/{pid}")["version"]
                    api_json(ctx, "POST", base, f"/api/admin/content-types/page/entries/{pid}/publication", {"status": "published"}, csrf, {"If-Match": f'"v{ver2}"'})

                    slash = ctx.request.get(f"{base}/studio/", max_redirects=0)
                    assert slash.status == 301 and slash.headers.get("location", "").endswith("/studio")

                    for vp in ({"width": 1440, "height": 900}, {"width": 390, "height": 844}):
                        page.set_viewport_size(vp)
                        page.goto(f"{base}/studio", wait_until="networkidle")
                        expect(page.get_by_role("heading", name="Welcome to Our Studio")).to_be_visible()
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
                    assert "od-archive-filters" in srcdoc and ("/treatment-category/" in srcdoc or "#preview-term-" in srcdoc)
                    assert page.evaluate("() => document.documentElement.scrollWidth - window.innerWidth") <= 1

                    csp_v = page.evaluate("() => window.__odCspV || []")
                    assert not page_errors and not csp_v and not console_errors, (page_errors, csp_v, console_errors, bad_urls)
                finally:
                    close_pw(pw, browser)

            qa_report = None
            if args.visual_qa:
                qa_out = tmp / "qa"
                res = subprocess.run([sys.executable, str(qa_runner), "--base-url", base, "--routes", "/,/treatments,/studio", "--out-dir", str(qa_out)], capture_output=True, text=True, check=False)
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
    p.add_argument("--skills-repo", type=pathlib.Path, help="Required with --visual-qa")
    p.add_argument("--visual-qa", action="store_true")
    print(json.dumps(run_suite(p.parse_args())))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
