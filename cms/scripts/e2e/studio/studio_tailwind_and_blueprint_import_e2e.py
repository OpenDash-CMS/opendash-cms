#!/usr/bin/env python3
"""Chrome Playwright E2E for Wave 2: Studio parent Tailwind compiler & Admin Blueprint import."""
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
import tempfile
import threading
import zipfile

from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, api_json, launch_server, make_png, stop_server

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
EXE_NAME = "opendash.exe" if platform.system() == "Windows" else "opendash"
DEFAULT_BIN = REPO_ROOT / "cms/target/debug" / EXE_NAME
def _resolve_default_sibling(subpath: str) -> pathlib.Path:
    for parent in (REPO_ROOT.parent, REPO_ROOT.parent.parent):
        candidate = parent / subpath
        if candidate.exists():
            return candidate
    return REPO_ROOT.parent / subpath


DEFAULT_THEME_DIR = _resolve_default_sibling("opendash-themes/themes/aura-dental")
DEFAULT_BLUEPRINT_DIR = _resolve_default_sibling("opendash-themes/blueprints/aura-dental")


def close_playwright_safely(pw, browser=None, timeout_sec: float = 3.0) -> None:
    done = threading.Event()

    def _close() -> None:
        try:
            if browser is not None:
                browser.close()
        except Exception:
            pass
        try:
            pw.stop()
        except Exception:
            pass
        finally:
            done.set()

    threading.Thread(target=_close, daemon=True).start()
    if done.wait(timeout=timeout_sec):
        return
    pid = getattr(getattr(getattr(getattr(pw, "_impl_obj", None), "_connection", None), "_transport", None), "_proc", None)
    pid = getattr(pid, "pid", None)
    if pid is not None and os.name == "nt":
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True, check=False)
    done.wait(timeout=2.0)


def zip_directory(src_dir: pathlib.Path, out_zip: pathlib.Path, *, wrapper: str = "") -> None:
    with zipfile.ZipFile(out_zip, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for path in sorted(src_dir.rglob("*")):
            if path.is_file():
                rel = path.relative_to(src_dir).as_posix()
                arcname = f"{wrapper}/{rel}" if wrapper else rel
                zf.write(path, arcname)
        if wrapper:
            zf.writestr("__MACOSX/._blueprint.json", b"appledouble-noise")


def create_fallback_packages(work: pathlib.Path) -> tuple[pathlib.Path, pathlib.Path, str]:
    tdir = work / "demo-dental"
    (tdir / "template-part").mkdir(parents=True, exist_ok=True)
    manifest = {
        "manifest_version": 1,
        "theme_id": "demo-dental",
        "name": "Demo Dental",
        "version": "1.0.0",
        "core_tailwind": False,
        "tailwind": "runtime",
        "design_tokens": {"colors": {"primary": "#0f766e", "surface": "#faf7f2", "text": "#18181b"}},
        "templates": [
            {"kind": "index", "file": "index.html"},
            {"kind": "page", "file": "page.html"},
            {"kind": "single", "file": "single.html"},
        ],
        "parts": {"header": "template-part/header.html", "footer": "template-part/footer.html"},
        "part_formats": {"header": "blocks", "footer": "blocks"},
    }
    (tdir / "theme.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    tw_style = '<style type="text/tailwindcss">\n@import "tailwindcss";\n@theme { --color-demo-accent: #0f766e; }\n</style>\n'
    (tdir / "template-part/header.html").write_text(
        '<!-- od:core/section {"id":"hdr-sec","props":{"tag":"header","content_width":"boxed"}} --><!-- od:core/heading {"id":"hdr-h","props":{"level":"h2","text":"Demo Dental Studio"}} /--><!-- /od:core/section -->',
        encoding="utf-8",
    )
    (tdir / "template-part/footer.html").write_text(
        '<!-- od:core/section {"id":"ftr-sec","props":{"tag":"footer","content_width":"boxed"}} --><!-- od:core/text {"id":"ftr-t","props":{"content":"<p>Clinic Footer</p>"}} /--><!-- /od:core/section -->',
        encoding="utf-8",
    )
    body = '{{ od_part("header") }}<main id="main-content" class="flex flex-col gap-6 p-6 bg-demo-accent/10"><div class="max-w-5xl mx-auto rounded-xl p-4" data-tw-check="1">{{ od_content() }}</div></main>{{ od_part("footer") }}'
    for name in ("index.html", "page.html", "single.html"):
        (tdir / name).write_text(
            f'<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">{tw_style}{{{{ od_head() }}}}</head><body>{body}{{{{ od_footer() }}}}</body></html>',
            encoding="utf-8",
        )
    theme_zip = work / "demo-dental-theme.zip"
    zip_directory(tdir, theme_zip)

    bdir = work / "bp-pkg"
    (bdir / "seed-media").mkdir(parents=True, exist_ok=True)
    (bdir / "seed-media/hero.png").write_bytes(make_png(seed=19, width=4, height=4))
    blueprint = {
        "blueprint_version": 1,
        "site": {"title": "Demo Dental Studio", "tagline": "Calm Care", "content_language": "en", "cms_locale": "en"},
        "content_types": [{"key": "treatment", "label": "Treatments", "singular_label": "Treatment"}],
        "media": [{"key": "hero", "file": "seed-media/hero.png", "title": "Hero", "alt": "Hero"}],
        "entries": [
            {"content_type": "page", "slug": "home", "title": "Welcome Home", "status": "published"},
            {"content_type": "treatment", "slug": "checkup", "title": "Preventive Checkup", "status": "published"},
        ],
        "reading": {"home_page_slug": "home"},
    }
    (bdir / "blueprint.json").write_text(json.dumps(blueprint, indent=2), encoding="utf-8")
    bp_zip = work / "demo-blueprint.zip"
    zip_directory(bdir, bp_zip, wrapper="demo-bundle")
    return theme_zip, bp_zip, "treatment"


def check_no_overflow(page, label: str) -> None:
    ov = page.evaluate("() => document.documentElement.scrollWidth - window.innerWidth")
    assert ov <= 1, f"Horizontal overflow {ov}px on {label}"


def assert_studio_preview(page, *, sandbox: str, viewport: dict[str, int]) -> None:
    page.set_viewport_size(viewport)
    if viewport["width"] < 768:
        preview_tab = page.locator('div[role="tablist"] button[role="tab"]').nth(1)
        if preview_tab.is_visible():
            preview_tab.click()
    iframe_loc = page.locator("iframe#canvas")
    expect(iframe_loc).to_be_visible(timeout=20000)
    expect(iframe_loc).to_have_attribute("sandbox", sandbox, timeout=15000)
    page.wait_for_function("() => (document.querySelector('iframe#canvas')?.getAttribute('srcdoc') || '').includes('data-od-tailwind-compiled')", timeout=20000)
    srcdoc = iframe_loc.get_attribute("srcdoc") or ""
    assert 'data-od-tailwind-compiled="1"' in srcdoc, "Missing parent-compiled Tailwind style in srcdoc"
    assert 'type="text/tailwindcss"' not in srcdoc, "Raw <style type=text/tailwindcss> leaked into srcdoc"
    idx_tw = srcdoc.find('data-od-tailwind-compiled="1"')
    idx_tok = srcdoc.find('id="od-theme-tokens"')
    if idx_tok != -1:
        assert idx_tw < idx_tok, "Compiled Tailwind CSS must precede theme tokens in <head>"
    if sandbox == "":
        assert "script-src 'none'" in srcdoc
        assert "<script" not in srcdoc.lower(), "Static sandbox='' srcdoc must not contain <script>"
    else:
        frame = next((f for f in page.frames if f != page.main_frame), None)
        assert frame is not None, "Expected child frame in sandbox='allow-scripts'"
        frame_info = frame.evaluate(
            """() => {
              const s = document.querySelector('style[data-od-tailwind-compiled="1"]');
              const el = document.querySelector('main, header, [data-tw-check], .max-w-7xl, .mx-auto');
              const cs = el ? getComputedStyle(el) : null;
              return { len: s ? (s.textContent || '').length : 0, overflow: document.documentElement.scrollWidth - document.documentElement.clientWidth, display: cs ? cs.display : '' };
            }"""
        )
        assert frame_info["len"] > 200, frame_info
        assert frame_info["overflow"] <= 1, frame_info
    check_no_overflow(page, f"studio-{sandbox or 'static'}-{viewport['width']}")


def run_suite(args: argparse.Namespace) -> dict:
    use_real = (not args.fallback_fixture) and args.theme_dir.is_dir() and args.blueprint_dir.is_dir()
    with tempfile.TemporaryDirectory(prefix="wave2-e2e-") as tmpdir:
        tmp = pathlib.Path(tmpdir).resolve()
        site = tmp / "site"
        site.mkdir(mode=0o700)
        work = tmp / "pkg"
        work.mkdir()
        bp_zip = work / "blueprint.zip"
        bad_json = work / "bad.json"
        bad_json.write_text('{"blueprint_version": 2}', encoding="utf-8")

        if use_real:
            theme_meta = json.loads((args.theme_dir / "theme.json").read_text(encoding="utf-8"))
            shutil.copytree(args.theme_dir, site / "themes" / theme_meta["theme_id"])
            zip_directory(args.blueprint_dir, bp_zip, wrapper=args.blueprint_dir.name)
            expected_cpt = "treatment"
            theme_zip = None
        else:
            theme_zip, bp_zip, expected_cpt = create_fallback_packages(work)

        server, base = launch_server(args.binary, site)
        console_issues: list[str] = []
        page_errors: list[str] = []
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel="chrome", headless=True)
                try:
                    ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                    page = ctx.new_page()
                    page.on("pageerror", lambda e: page_errors.append(str(e)))
                    page.on("console", lambda m: console_issues.append(f"{m.type}: {m.text}") if m.type in ("warning", "error") else None)
                    page.add_init_script("document.addEventListener('securitypolicyviolation', e => { window.__odCspV = (window.__odCspV || []); window.__odCspV.push(e.violatedDirective); });")

                    admin_pw = "Wave2-Admin-Pass-123!"
                    api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": admin_pw}, expected=201)
                    admin_login(ctx, base, "admin", admin_pw, cms_locale="vi")
                    page.goto(f"{base}/admin/", wait_until="networkidle")

                    if theme_zip is not None:
                        page.goto(f"{base}/admin/#/appearance/themes/install", wait_until="networkidle")
                        page.locator('input[type="checkbox"]').first.check()
                        page.get_by_test_id("themes-upload").set_input_files(str(theme_zip))
                        page.get_by_test_id("themes-upload-submit").click()
                        expect(page.get_by_text("Quản lý giao diện hoặc nhập demo blueprint").or_(page.get_by_text("Manage themes or import a demo blueprint"))).to_be_visible(timeout=20000)

                    page.goto(f"{base}/admin/#/appearance/themes", wait_until="networkidle")
                    page.get_by_test_id("themes-workspace-tabs-import").click()
                    section = page.get_by_test_id("blueprint-import-section")
                    expect(section).to_be_visible(timeout=15000)
                    page.set_viewport_size({"width": 390, "height": 844})
                    check_no_overflow(page, "themes-mobile-390")
                    page.set_viewport_size({"width": 1440, "height": 900})
                    check_no_overflow(page, "themes-desktop-1440")

                    page.get_by_test_id("blueprint-file-input").set_input_files(str(bad_json))
                    expect(page.get_by_test_id("blueprint-field-errors")).to_be_visible(timeout=15000)

                    page.get_by_test_id("blueprint-mode-select").select_option("create_only")
                    page.get_by_test_id("blueprint-file-input").set_input_files(str(bp_zip))
                    expect(page.get_by_test_id("blueprint-dry-run-summary")).to_be_visible(timeout=20000)
                    page.get_by_test_id("blueprint-apply-button").click()
                    expect(page.get_by_test_id("blueprint-apply-success")).to_be_visible(timeout=30000)
                    expect(page.locator(f'a[href*="{expected_cpt}"]').first).to_be_visible(timeout=15000)

                    # Re-importing the same package in create_only triggers 409, then switching to upsert applies cleanly.
                    page.get_by_test_id("blueprint-file-input").set_input_files(str(bp_zip))
                    expect(page.get_by_test_id("blueprint-import-error")).to_be_visible(timeout=20000)
                    page.get_by_test_id("blueprint-mode-select").select_option("upsert")
                    expect(page.get_by_test_id("blueprint-dry-run-summary")).to_be_visible(timeout=20000)
                    page.get_by_test_id("blueprint-confirm-upsert").check()
                    page.get_by_test_id("blueprint-apply-button").click()
                    expect(page.get_by_test_id("blueprint-apply-success")).to_be_visible(timeout=30000)

                    if theme_zip is not None:
                        expect(page.get_by_test_id("blueprint-open-studio-link")).to_contain_text("Open Studio", timeout=15000)
                        assert api_json(ctx, "GET", base, "/api/i18n/admin")["configured_locale"] == "en"

                    console_issues.clear()
                    # Studio static sandbox="" verification at 1440x900 and 390x844
                    page.get_by_test_id("blueprint-open-studio-link").click()
                    assert_studio_preview(page, sandbox="", viewport={"width": 1440, "height": 900})
                    assert_studio_preview(page, sandbox="", viewport={"width": 390, "height": 844})

                    # Studio interactive sandbox="allow-scripts" verification on header template part
                    page.set_viewport_size({"width": 1440, "height": 900})
                    page.goto(f"{base}/admin/#/studio/templates/part%3Aheader", wait_until="networkidle")
                    assert_studio_preview(page, sandbox="allow-scripts", viewport={"width": 1440, "height": 900})
                    assert_studio_preview(page, sandbox="allow-scripts", viewport={"width": 390, "height": 844})

                    csp_v = page.evaluate("() => window.__odCspV || []")
                    assert not page_errors, f"Page errors: {page_errors}"
                    assert not csp_v, f"CSP violations: {csp_v}"
                    tw_warns = [m for m in console_issues if "tailwind" in m.lower() or "cdn" in m.lower() or "content security policy" in m.lower() or m.startswith("error:")]
                    assert not tw_warns, f"Studio Tailwind/CSP console issues: {tw_warns}"
                    return {"ok": True, "mode": "aura-dental" if use_real else "fallback-fixture", "console_issues": len(console_issues)}
                finally:
                    close_playwright_safely(pw, browser)
        finally:
            stop_server(server)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BIN)
    parser.add_argument("--theme-dir", type=pathlib.Path, default=DEFAULT_THEME_DIR)
    parser.add_argument("--blueprint-dir", type=pathlib.Path, default=DEFAULT_BLUEPRINT_DIR)
    parser.add_argument("--fallback-fixture", action="store_true")
    args = parser.parse_args()
    result = run_suite(args)
    print(json.dumps(result))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
