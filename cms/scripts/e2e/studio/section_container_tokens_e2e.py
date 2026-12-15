#!/usr/bin/env python3
"""Chrome Playwright E2E verifying token-first core/section containers, .od-container,
per-side [data-od-spacing] longhands, live design_tokens overrides (Public/Commerce/Studio),
and edge-to-edge bleed across desktop, tablet, and mobile viewports."""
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
import urllib.error
import urllib.request

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import admin_login, api_json, launch_server, stop_server  # noqa: E402

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
THEME_DIR = REPO_ROOT / "cms" / "crates" / "opendash-server" / "src" / "builtin_themes" / "opendash-storefront"
BLUEPRINT_FILE = REPO_ROOT / "cms" / "fixtures" / "storefront-demo" / "blueprint.json"
EXE_NAME = "opendash.exe" if platform.system() == "Windows" else "opendash"
VIEWPORTS = [(1440, 900), (768, 1024), (390, 844)]


def resolve_default_binary() -> pathlib.Path:
    cands: list[pathlib.Path] = []
    if cargo_target := os.environ.get("CARGO_TARGET_DIR"):
        cands.append(pathlib.Path(cargo_target) / "debug" / EXE_NAME)
    cands.append(REPO_ROOT / "cms" / "target" / "debug" / EXE_NAME)
    for parent in (REPO_ROOT.parent, REPO_ROOT.parent.parent):
        cands.extend(p / "debug" / EXE_NAME for p in sorted(parent.glob(".cargo-target-*")))
    existing = [c for c in cands if c.is_file()]
    return max(existing, key=lambda c: c.stat().st_mtime) if existing else cands[0]


def bearer_json(
    method: str, base: str, path: str, token: str, data: dict | None = None, headers: dict[str, str] | None = None
) -> tuple[dict, dict[str, str]]:
    hdrs = {"Authorization": f"Bearer {token}"}
    if headers:
        hdrs.update(headers)
    body = None
    if data is not None:
        hdrs["Content-Type"] = "application/json"
        body = json.dumps(data).encode("utf-8")
    req = urllib.request.Request(base + path, data=body, headers=hdrs, method=method)
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            raw = resp.read()
            return (json.loads(raw.decode("utf-8")) if raw else {}), {k.lower(): v for k, v in resp.headers.items()}
    except urllib.error.HTTPError as exc:
        raise AssertionError(f"{method} {path} -> HTTP {exc.code}: {exc.read().decode('utf-8', 'replace')}") from exc


def measure_surface(target) -> dict:
    return target.evaluate(
        """() => {
          const rectBox = (el) => {
            if (!el) return null;
            const r = el.getBoundingClientRect();
            const cs = getComputedStyle(el);
            return {
              left: r.left, right: r.right, width: r.width, height: r.height,
              padL: parseFloat(cs.paddingLeft) || 0, padR: parseFloat(cs.paddingRight) || 0,
              padT: parseFloat(cs.paddingTop) || 0, maxW: cs.maxWidth,
            };
          };
          const mainEl = document.querySelector('main#main-content');
          const headerSec = document.querySelector('header.od-section');
          const footerSec = document.querySelector('footer.od-section');
          const boxedInners = [...document.querySelectorAll('main .od-section-boxed > .od-section-inner')].map(el => ({
            id: el.parentElement?.getAttribute('data-node-id') || '',
            ...rectBox(el),
          }));
          const overflow = document.documentElement.scrollWidth - window.innerWidth;
          return {
            vw: window.innerWidth,
            overflow,
            headerInner: rectBox(document.querySelector('header.od-section > .od-section-inner')),
            headerOuter: rectBox(headerSec),
            footerInner: rectBox(document.querySelector('footer.od-section > .od-section-inner')),
            footerOuter: rectBox(footerSec),
            mainContainer: mainEl && mainEl.classList.contains('od-container') ? rectBox(mainEl) : null,
            boxedInners,
            byNode: (id) => {
              const sec = document.querySelector(`[data-node-id="${id}"]`);
              return sec ? { outer: rectBox(sec), inner: rectBox(sec.querySelector(':scope > .od-section-inner')) } : null;
            },
            secBoxed: (() => {
              const s = document.querySelector('[data-node-id="sec-boxed"]');
              return s ? { outer: rectBox(s), inner: rectBox(s.querySelector(':scope > .od-section-inner')) } : null;
            })(),
            secZeroLr: (() => {
              const s = document.querySelector('[data-node-id="sec-zero-lr"]');
              return s ? { outer: rectBox(s), inner: rectBox(s.querySelector(':scope > .od-section-inner')) } : null;
            })(),
            secFull: (() => {
              const s = document.querySelector('[data-node-id="sec-full"]');
              return s ? { outer: rectBox(s), inner: rectBox(s.querySelector(':scope > .od-section-inner')) } : null;
            })(),
            secBleed: (() => {
              const s = document.querySelector('[data-node-id="sec-bleed"]');
              return s ? { outer: rectBox(s), inner: rectBox(s.querySelector(':scope > .od-section-inner')) } : null;
            })(),
          };
        }"""
    )


def assert_close(a: float, b: float, label: str, tol: float = 0.6) -> None:
    assert abs(a - b) <= tol, f"{label}: {a} != {b} (delta={abs(a - b):.3f} > {tol})"


def verify_starter_site(binary: pathlib.Path, pw, browser) -> dict[str, str]:
    with tempfile.TemporaryDirectory(prefix="od-sec-tok-a-") as tmp:
        site_a = pathlib.Path(tmp).resolve() / "site-a"
        site_a.mkdir(mode=0o700)
        proc, base = launch_server(binary, site_a)
        try:
            ctx = browser.new_context(viewport={"width": 1440, "height": 900})
            page = ctx.new_page()
            errs: list[str] = []
            csp: list[str] = []
            page.on("pageerror", lambda e: errs.append(str(e)))
            page.on("console", lambda m: errs.append(f"console.{m.type}: {m.text}") if m.type == "error" else None)
            page.add_init_script("document.addEventListener('securitypolicyviolation', e => { window.__csp = (window.__csp || []); window.__csp.push(e.violatedDirective); });")

            api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Tokens-Pass-123!"}, expected=201)
            csrf = admin_login(ctx, base, "admin", "Tokens-Pass-123!", cms_locale="en")
            bp = {
                "blueprint_version": 1,
                "entries": [
                    {
                        "content_type": "page",
                        "slug": "container-probe",
                        "title": "Container Probe",
                        "status": "published",
                        "page_layout_key": "full_width",
                        "builder_blocks": [
                            {
                                "id": "sec-boxed",
                                "block_id": "core/section",
                                "props": {"tag": "section", "content_width": "boxed", "padding": {"top": 14, "bottom": 14}},
                                "children": [{"id": "txt-1", "block_id": "core/text", "props": {"content": "<p>Boxed Vertical Only</p>"}, "children": []}],
                            },
                            {
                                "id": "sec-zero-lr",
                                "block_id": "core/section",
                                "props": {"tag": "section", "content_width": "boxed", "padding": {"top": 14, "right": 0, "bottom": 14, "left": 0}},
                                "children": [{"id": "txt-2", "block_id": "core/text", "props": {"content": "<p>Zero Left/Right Inner</p>"}, "children": []}],
                            },
                            {
                                "id": "sec-full",
                                "block_id": "core/section",
                                "props": {"tag": "section", "content_width": "full"},
                                "children": [{"id": "txt-3", "block_id": "core/text", "props": {"content": "<p>Full Width Section</p>"}, "children": []}],
                            },
                            {
                                "id": "sec-bleed",
                                "block_id": "core/section",
                                "props": {"tag": "section", "content_width": "boxed", "bleed": True},
                                "children": [{"id": "txt-4", "block_id": "core/text", "props": {"content": "<p>Bleed Section</p>"}, "children": []}],
                            },
                        ],
                    }
                ],
            }
            api_json(ctx, "POST", base, "/api/admin/blueprint/apply?mode=upsert", bp, csrf)

            for vw, vh in VIEWPORTS:
                page.set_viewport_size({"width": vw, "height": vh})
                page.goto(f"{base}/", wait_until="networkidle")
                m_home = measure_surface(page)
                assert m_home["overflow"] <= 1, ("home overflow", vw, m_home)
                assert m_home["headerInner"] and m_home["footerInner"] and m_home["mainContainer"]
                mc = m_home["mainContainer"]
                assert_close(m_home["headerInner"]["left"], mc["left"] + mc["padL"], f"starter / left@{vw}")
                assert_close(m_home["headerInner"]["right"], mc["right"] - mc["padR"], f"starter / right@{vw}")
                assert_close(m_home["footerInner"]["left"], mc["left"] + mc["padL"], f"starter / footer left@{vw}")

                page.goto(f"{base}/container-probe", wait_until="networkidle")
                m_probe = measure_surface(page)
                assert m_probe["overflow"] <= 1, ("probe overflow", vw, m_probe)
                hi, fi = m_probe["headerInner"], m_probe["footerInner"]
                sb, sz = m_probe["secBoxed"], m_probe["secZeroLr"]
                sf, sbl = m_probe["secFull"], m_probe["secBleed"]
                assert sb and sz and sf and sbl, m_probe
                assert_close(hi["left"], fi["left"], f"probe header-footer left@{vw}")
                assert_close(hi["left"], sb["inner"]["left"], f"probe sec-boxed left@{vw}")
                assert_close(hi["left"], sz["inner"]["left"], f"probe sec-zero-lr left@{vw}")
                assert_close(hi["right"], sz["inner"]["right"], f"probe sec-zero-lr right@{vw}")
                assert_close(sb["inner"]["padT"], 14.0, f"probe partial padT@{vw}")
                assert_close(sb["inner"]["padL"], 0.0, f"probe partial padL@{vw}")
                assert sb["outer"]["padL"] >= 15.5, f"missing viewport gutter on sec-boxed@{vw}: {sb}"
                assert sf["inner"]["left"] <= 0.6 and sf["inner"]["right"] >= vw - 0.6, f"full not edge-to-edge@{vw}: {sf}"
                assert sbl["inner"]["left"] <= 0.6 and sbl["inner"]["right"] >= vw - 0.6, f"bleed not edge-to-edge@{vw}: {sbl}"
                csp.extend(page.evaluate("() => window.__csp || []"))

            assert not errs and not csp, (errs, csp)
            return {"starter_od_container_and_bleed_parity": "PASS"}
        finally:
            stop_server(proc)


def verify_storefront_and_override(binary: pathlib.Path, pw, browser) -> dict[str, str]:
    with tempfile.TemporaryDirectory(prefix="od-sec-tok-b-") as tmp:
        site_b = pathlib.Path(tmp).resolve() / "site-b"
        site_b.mkdir(mode=0o700)
        proc, base = launch_server(binary, site_b)
        try:
            admin_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
            admin_page = admin_ctx.new_page()
            pub_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
            pub_page = pub_ctx.new_page()
            errs: list[str] = []
            bad_http: list[tuple[int, str]] = []
            expect_doc_404 = {"active": False}

            def on_console(m) -> None:
                if m.type != "error":
                    return
                if expect_doc_404["active"] and "status of 404" in m.text:
                    return
                errs.append(f"console.{m.type}: {m.text}")

            for p in (admin_page, pub_page):
                p.on("pageerror", lambda e: errs.append(str(e)))
                p.on("console", on_console)
                p.on(
                    "response",
                    lambda r: bad_http.append((r.status, r.url))
                    if r.status >= 400 and not (r.status == 404 and r.url.rstrip("/") == f"{base}/nonexistent-404")
                    else None,
                )

            api_json(admin_ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Tokens-Pass-123!"}, expected=201)
            csrf = admin_login(admin_ctx, base, "admin", "Tokens-Pass-123!", cms_locale="en")
            api_json(admin_ctx, "POST", base, "/api/admin/commerce/toggle", {"enabled": True}, csrf)
            bp = json.loads(BLUEPRINT_FILE.read_text(encoding="utf-8"))
            api_json(admin_ctx, "POST", base, "/api/admin/blueprint/apply?mode=upsert", bp, csrf)

            for vw, vh in VIEWPORTS:
                pub_page.set_viewport_size({"width": vw, "height": vh})
                for route in ("/", "/shop", "/product-category/apparel", "/nonexistent-404"):
                    expect_doc_404["active"] = route == "/nonexistent-404"
                    resp = pub_page.goto(f"{base}{route}", wait_until="networkidle")
                    assert resp is not None
                    expected_status = 404 if route == "/nonexistent-404" else 200
                    assert resp.status == expected_status, (route, resp.status)
                    expect_doc_404["active"] = False
                    m = measure_surface(pub_page)
                    assert m["overflow"] <= 1, (route, vw, m["overflow"])
                    hi, fi = m["headerInner"], m["footerInner"]
                    assert hi and fi and m["boxedInners"], (route, vw, m)
                    assert_close(hi["left"], fi["left"], f"{route} hdr-ftr left@{vw}")
                    assert_close(hi["right"], fi["right"], f"{route} hdr-ftr right@{vw}")
                    for item in m["boxedInners"]:
                        assert_close(hi["left"], item["left"], f"{route} #{item['id']} left@{vw}")
                        assert_close(hi["right"], item["right"], f"{route} #{item['id']} right@{vw}")
                    if vw == 390:
                        assert m["headerOuter"]["padL"] >= 19.5, f"mobile gutter missing on {route}: {m['headerOuter']}"

            tok_out = subprocess.check_output(
                [str(binary), "--site", str(site_b), "token", "create", "--name", "e2e-tokens", "--user", "admin", "--preset", "full_stack_developer", "--json"],
                text=True,
            )
            pat = json.loads(tok_out)["token"]
            _cur, rh = bearer_json("GET", base, "/api/v1/design-tokens", pat)
            etag = rh.get("etag") or '"v1"'
            bearer_json(
                "PUT",
                base,
                "/api/v1/design-tokens",
                pat,
                {"tokens": {"spacing": {"container_boxed": "1000px", "container_gutter": "40px"}}},
                headers={"If-Match": etag},
            )

            pub_page.set_viewport_size({"width": 1440, "height": 900})
            for route in ("/", "/shop", "/product-category/apparel"):
                pub_page.goto(f"{base}{route}", wait_until="networkidle")
                m = measure_surface(pub_page)
                assert m["overflow"] <= 1, (route, m["overflow"])
                assert_close(m["headerOuter"]["padL"], 40.0, f"{route} override gutter")
                assert_close(m["headerInner"]["width"], 1000.0, f"{route} override header width")
                assert_close(m["footerInner"]["width"], 1000.0, f"{route} override footer width")
                for item in m["boxedInners"]:
                    assert_close(item["width"], 1000.0, f"{route} #{item['id']} override width")
                    assert_close(item["left"], 220.0, f"{route} #{item['id']} centered left")

            admin_page.goto(f"{base}/admin/#/studio/templates/index", wait_until="networkidle")
            admin_page.wait_for_function(
                "() => (document.querySelector('iframe#canvas')?.getAttribute('srcdoc') || '').includes('id=\"od-theme-tokens\"')",
                timeout=20000,
            )
            studio_frame = next((f for f in admin_page.frames if f != admin_page.main_frame), None)
            assert studio_frame is not None, "Expected Studio preview child iframe"
            studio_frame.wait_for_selector("header.od-section > .od-section-inner", timeout=15000)
            ms = measure_surface(studio_frame)
            assert ms["overflow"] <= 1, ("studio preview overflow", ms)
            assert_close(ms["headerOuter"]["padL"], 40.0, "studio preview override gutter")
            assert_close(ms["headerInner"]["width"], 1000.0, "studio preview header width")
            for item in ms["boxedInners"]:
                assert_close(item["width"], 1000.0, f"studio preview #{item['id']} width")
                assert_close(item["left"], ms["headerInner"]["left"], f"studio preview #{item['id']} aligned")

            assert not errs and not bad_http, (errs, bad_http)
            return {"storefront_public_commerce_and_studio_override": "PASS"}
        finally:
            stop_server(proc)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", type=pathlib.Path, default=resolve_default_binary())
    args = ap.parse_args()
    assert args.binary.is_file(), f"Missing binary: {args.binary}"
    report: dict[str, str] = {}
    with sync_playwright() as pw:
        browser = pw.chromium.launch(headless=True)
        try:
            report.update(verify_starter_site(args.binary, pw, browser))
            report.update(verify_storefront_and_override(args.binary, pw, browser))
        finally:
            browser.close()
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
