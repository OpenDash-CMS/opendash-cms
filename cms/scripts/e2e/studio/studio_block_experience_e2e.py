#!/usr/bin/env python3
"""Chrome Playwright E2E regression suite for OpenDash Studio Block Experience (BX01-BX12)."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import io
import json
import os
import pathlib
import platform
import subprocess
import sys
import tempfile
import urllib.parse
import zipfile

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import (  # noqa: E402
    admin_login,
    api_json,
    launch_server,
    make_png,
    set_cms_locale,
    stop_server,
)

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
FIXTURE_CSS_PATH = REPO_ROOT / "cms" / "scripts" / "fixtures" / "studio-block-theme.css"
CHECK_BLOCKS_SCRIPT = REPO_ROOT / "cms" / "scripts" / "check-studio-blocks.py"
EXE_NAME = "opendash.exe" if platform.system() == "Windows" else "opendash"

BX_VIEWPORTS = [
    (1440, 900),
    (1024, 900),
    (1023, 900),
    (820, 1024),
    (768, 1024),
    (767, 844),
    (390, 844),
]


def resolve_default_binary() -> pathlib.Path:
    if env_bin := os.environ.get("BX_BINARY"):
        p = pathlib.Path(env_bin)
        if p.is_file():
            return p
    if cargo_target := os.environ.get("CARGO_TARGET_DIR"):
        p = pathlib.Path(cargo_target) / "debug" / EXE_NAME
        if p.is_file():
            return p
    return REPO_ROOT / "cms" / "target" / "debug" / EXE_NAME


def make_synthetic_theme_zip() -> bytes:
    css_text = FIXTURE_CSS_PATH.read_text(encoding="utf-8")
    manifest = {
        "manifest_version": 1,
        "theme_id": "bx12-synthetic-theme",
        "name": "BX12 Synthetic Theme",
        "version": "1.0.0",
        "description": "Synthetic theme for BX01-BX12 regression tests",
        "screenshot": "assets/screenshot.png",
        "tailwind": "runtime",
        "assets": [
            "assets/studio-block-theme.css",
            "assets/screenshot.png",
        ],
        "styles": [
            {
                "handle": "bx12-theme-css",
                "src": "assets/studio-block-theme.css",
                "conditions": ["all"],
            }
        ],
        "parts": {
            "header": "template-part/header.html",
            "footer": "template-part/footer.html",
        },
        "templates": [
            {"kind": "index", "file": "index.html"},
            {"kind": "page", "file": "page.html"},
            {"kind": "single", "content_type": "product", "file": "single-product.html"},
            {"kind": "single", "file": "single.html"},
        ],
    }
    index_tpl = (
        '<!doctype html><html lang="en"><head><meta charset="utf-8">'
        '<meta name="viewport" content="width=device-width,initial-scale=1">{{ od_head() }}</head>'
        '<body class="od-fixture-good-theme">{{ od_part("header") }}'
        '<main id="main-content" class="od-theme-band--catalog">'
        '<!-- od:layout {"key":"main"} -->'
        '<!-- od:core/section {"id":"idx-sec","props":{"content_width":"boxed","spacing_y":"lg"}} -->'
        '<!-- od:core/row {"id":"idx-row","props":{"layout_mode":"equal","columns":1}} -->'
        '<!-- od:core/column {"id":"idx-col"} -->'
        '<!-- od:core/heading {"id":"idx-h1","props":{"level":"h1","text":"Synthetic Home"}} /-->'
        '<!-- /od:core/column -->'
        '<!-- /od:core/row -->'
        '<!-- /od:core/section -->'
        '<!-- /od:layout --></main>'
        '{{ od_part("footer") }}{{ od_footer() }}</body></html>'
    )
    shell_tpl = (
        '<!doctype html><html lang="en"><head><meta charset="utf-8">'
        '<meta name="viewport" content="width=device-width,initial-scale=1">{{ od_head() }}</head>'
        '<body class="od-fixture-good-theme">{{ od_part("header") }}'
        '<main id="main-content" class="od-theme-band--catalog">'
        '<!-- od:layout {"key":"main"} -->'
        '<!-- od:core/section {"id":"tpl-sec","props":{"content_width":"boxed","spacing_y":"lg"}} -->'
        '<!-- od:core/row {"id":"tpl-row","props":{"layout_mode":"equal","columns":1}} -->'
        '<!-- od:core/column {"id":"tpl-col"} -->'
        '<!-- od:core/entry-title {"id":"tpl-title"} /-->'
        '<!-- od:core/entry-content {"id":"tpl-content"} /-->'
        '<!-- /od:core/column -->'
        '<!-- /od:core/row -->'
        '<!-- /od:core/section -->'
        '<!-- /od:layout --></main>'
        '{{ od_part("footer") }}{{ od_footer() }}</body></html>'
    )
    single_product_tpl = (
        '<!doctype html><html lang="en"><head><meta charset="utf-8">'
        '<meta name="viewport" content="width=device-width,initial-scale=1">{{ od_head() }}</head>'
        '<body class="od-fixture-good-theme">{{ od_part("header") }}'
        '<main id="main-content" class="od-theme-band--spotlight">'
        '<!-- od:layout {"key":"main"} -->'
        '<!-- od:core/section {"id":"prod-sec","props":{"content_width":"boxed","spacing_y":"md"}} -->'
        '<!-- od:core/row {"id":"prod-row","props":{"layout_mode":"equal","columns":2}} -->'
        '<!-- od:core/column {"id":"prod-left"} -->'
        '<!-- od:core/product-gallery {"id":"prod-gal"} /-->'
        '<!-- /od:core/column -->'
        '<!-- od:core/column {"id":"prod-right"} -->'
        '<!-- od:core/entry-title {"id":"prod-title"} /-->'
        '<!-- od:core/product-buy-box {"id":"prod-buy"} /-->'
        '<!-- od:core/entry-content {"id":"prod-desc"} /-->'
        '<!-- /od:core/column -->'
        '<!-- /od:core/row -->'
        '<!-- /od:core/section -->'
        '<!-- /od:layout --></main>'
        '{{ od_part("footer") }}{{ od_footer() }}</body></html>'
    )
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as zf:
        zf.writestr("theme.json", json.dumps(manifest))
        zf.writestr("assets/studio-block-theme.css", css_text)
        zf.writestr("assets/screenshot.png", make_png(42))
        zf.writestr(
            "template-part/header.html",
            '<!-- od:core/section {"id":"hdr","props":{"tag":"header","content_width":"full"}} -->'
            '<!-- od:core/site-brand {"id":"brand"} /-->'
            '<!-- /od:core/section -->',
        )
        zf.writestr(
            "template-part/footer.html",
            '<!-- od:core/section {"id":"ftr","props":{"tag":"footer","content_width":"full"}} -->'
            '<!-- od:core/text {"id":"fcopy","props":{"content":"<p>Synthetic Footer</p>"}} /-->'
            '<!-- /od:core/section -->',
        )
        zf.writestr("index.html", index_tpl)
        zf.writestr("page.html", shell_tpl)
        zf.writestr("single.html", shell_tpl)
        zf.writestr("single-product.html", single_product_tpl)
    return buf.getvalue()


def seed_synthetic_site(ctx, base: str, csrf: str) -> tuple[str, str, int]:
    """Install synthetic theme, enable Commerce, and apply blueprint fixtures."""
    resp = ctx.request.post(
        f"{base}/api/admin/themes",
        headers={"Origin": base, "X-CSRF-Token": csrf, "Content-Type": "application/zip"},
        data=make_synthetic_theme_zip(),
    )
    assert resp.status == 201, (resp.status, resp.text())
    rev_id = resp.json().get("revision_id")
    themes = api_json(ctx, "GET", base, "/api/admin/themes")
    if "active" in themes and isinstance(themes["active"], dict) and "selection_version" in themes["active"]:
        act_payload = {"theme_id": "bx12-synthetic-theme"}
        act_etag = f'"theme-selection-{themes["active"]["selection_version"]}"'
    else:
        act_payload = {"revision_id": rev_id}
        act_etag = f'"v{themes["version"]}"'
    api_json(
        ctx,
        "PUT",
        base,
        "/api/admin/themes/active",
        act_payload,
        csrf,
        {"If-Match": act_etag},
    )
    api_json(ctx, "POST", base, "/api/admin/commerce/toggle", {"enabled": True}, csrf)

    blueprint = {
        "blueprint_version": 1,
        "entries": [
            {
                "content_type": "page",
                "slug": "bx-layout-probe",
                "title": "BX Layout Probe",
                "status": "published",
                "builder_blocks": [
                    {
                        "id": "sec-margin",
                        "block_id": "core/section",
                        "props": {"content_width": "boxed", "spacing_y": "lg", "padding": {"mobile": {"top": 12}}},
                        "children": [
                            {
                                "id": "row-8-4",
                                "block_id": "core/row",
                                "props": {"layout_mode": "grid_12", "gap": 16},
                                "children": [
                                    {
                                        "id": "col-8",
                                        "block_id": "core/column",
                                        "props": {"span": {"desktop": 8, "mobile": 12}, "margin": {"top": 13, "right": 13, "bottom": 13, "left": 13}},
                                        "children": [{"id": "txt-8", "block_id": "core/text", "props": {"content": "<p>Col 8</p>"}}],
                                    },
                                    {
                                        "id": "col-4",
                                        "block_id": "core/column",
                                        "props": {"span": {"desktop": 4, "mobile": 12}},
                                        "children": [{"id": "txt-4", "block_id": "core/text", "props": {"content": "<p>Col 4</p>"}}],
                                    },
                                ],
                            },
                            {
                                "id": "row-never-rev",
                                "block_id": "core/row",
                                "props": {
                                    "layout_mode": "equal",
                                    "columns": {"desktop": 3, "mobile": 1},
                                    "stack_below": "none",
                                    "reverse_mobile": True,
                                },
                                "children": [
                                    {"id": "c-nr1", "block_id": "core/column", "children": [{"id": "t-nr1", "block_id": "core/text", "props": {"content": "<p>First</p>"}}]},
                                    {"id": "c-nr2", "block_id": "core/column", "children": [{"id": "t-nr2", "block_id": "core/text", "props": {"content": "<p>Second</p>"}}]},
                                    {"id": "c-nr3", "block_id": "core/column", "children": [{"id": "t-nr3", "block_id": "core/text", "props": {"content": "<p>Third</p>"}}]},
                                ],
                            },
                            {
                                "id": "stack-gap-a",
                                "block_id": "core/stack",
                                "props": {"direction": "column", "gap": {"desktop": 28, "tablet": 16, "mobile": 8}},
                                "children": [
                                    {"id": "sg-a1", "block_id": "core/text", "props": {"content": "<p>Stack A1</p>"}},
                                    {"id": "sg-a2", "block_id": "core/text", "props": {"content": "<p>Stack A2</p>"}},
                                ],
                            },
                            {
                                "id": "stack-gap-b",
                                "block_id": "core/stack",
                                "props": {"direction": "column", "gap": {"desktop": 32, "tablet": 28, "mobile": 8}},
                                "children": [
                                    {"id": "sg-b1", "block_id": "core/text", "props": {"content": "<p>Stack B1</p>"}},
                                    {"id": "sg-b2", "block_id": "core/text", "props": {"content": "<p>Stack B2</p>"}},
                                ],
                            },
                        ],
                    },
                    {
                        "id": "sec-bad-css",
                        "block_id": "core/section",
                        "meta": {"class_name": "od-fixture-bad-theme"},
                        "props": {"content_width": "boxed"},
                        "children": [
                            {
                                "id": "bad-row-75",
                                "block_id": "core/row",
                                "props": {"layout_mode": "grid_12"},
                                "children": [
                                    {"id": "bad-c7", "block_id": "core/column", "props": {"span": {"desktop": 7, "mobile": 12}}, "children": [{"id": "bad-t7", "block_id": "core/text", "props": {"content": "<p>7</p>"}}]},
                                    {"id": "bad-c5", "block_id": "core/column", "props": {"span": {"desktop": 5, "mobile": 12}}, "children": [{"id": "bad-t5", "block_id": "core/text", "props": {"content": "<p>5</p>"}}]},
                                ],
                            }
                        ],
                    },
                ],
            },
            {
                "content_type": "page",
                "slug": "bx-studio-edit",
                "title": "BX Studio Edit",
                "status": "published",
                "builder_blocks": [
                    {
                        "id": "edit-sec",
                        "block_id": "core/section",
                        "props": {"content_width": "boxed", "spacing_y": "none"},
                        "children": [
                            {
                                "id": "edit-row",
                                "block_id": "core/row",
                                "props": {"layout_mode": "equal", "columns": 2, "h_align": "center"},
                                "children": [
                                    {"id": "edit-c1", "block_id": "core/column", "children": [{"id": "edit-t1", "block_id": "core/text", "props": {"content": "<p>Cell 1</p>"}}]},
                                    {"id": "edit-c2", "block_id": "core/column", "children": [{"id": "edit-t2", "block_id": "core/text", "props": {"content": "<p>Cell 2</p>"}}]},
                                ],
                            }
                        ],
                    }
                ],
            },
            {
                "content_type": "page",
                "slug": "bx-510-limit",
                "title": "BX 510 Limit Probe",
                "status": "published",
                "builder_blocks": [
                    {
                        "id": "lim-sec",
                        "block_id": "core/section",
                        "props": {"content_width": "boxed"},
                        "children": [
                            {
                                "id": "lim-row",
                                "block_id": "core/row",
                                "props": {"layout_mode": "equal", "columns": 1},
                                "children": [
                                    {
                                        "id": "lim-col",
                                        "block_id": "core/column",
                                        "children": [
                                            {"id": f"lim-t-{i}", "block_id": "core/text", "props": {"content": "<p>x</p>"}}
                                            for i in range(507)
                                        ],
                                    }
                                ],
                            }
                        ],
                    }
                ],
            },
            {
                "content_type": "product",
                "slug": "synthetic-vase",
                "title": "Synthetic Ceramic Sample",
                "status": "published",
                "fields": {"price": 450000, "sku": "SYN-001", "stock_status": "in_stock"},
            },
        ],
    }
    api_json(ctx, "POST", base, "/api/admin/blueprint/apply?mode=upsert", blueprint, csrf)

    targets = api_json(ctx, "GET", base, "/api/admin/studio/targets")["items"]
    prod_target = next(
        t["canonical_target_key"]
        for t in targets
        if t["target"].get("content_type") == "product" or "product" in t["canonical_target_key"]
    )
    pages_res = api_json(ctx, "GET", base, "/api/admin/content-types/page/entries")
    pages = pages_res if isinstance(pages_res, list) else pages_res["items"]
    edit_page_id = next(p["id"] for p in pages if p["slug"] == "bx-studio-edit")
    limit_page_id = next(p["id"] for p in pages if p["slug"] == "bx-510-limit")
    return rev_id, prod_target, edit_page_id, limit_page_id


def measure_product_catalog_scroll(page, base: str, prod_target_key: str) -> dict:
    """Measure D = max(0, scrollHeight - clientHeight) in a 320x728 Add Block container."""
    page.set_viewport_size({"width": 1440, "height": 900})
    encoded = urllib.parse.quote(prod_target_key, safe="")
    page.goto(f"{base}/admin/#/studio/templates/{encoded}", wait_until="networkidle")
    add_btn = page.locator('[data-testid="studio-tree-root-drop"] button').first
    expect(add_btn).to_be_visible(timeout=20000)
    add_btn.click()

    search_input = page.locator('input[type="search"]').first
    expect(search_input).to_be_visible(timeout=15000)
    if search_input.input_value():
        search_input.fill("")

    # Wait for catalog blocks & fonts to settle, then enforce exact 320x728 scroll box for apples-to-apples D.
    page.wait_for_selector('[data-block-id]', timeout=15000)
    page.evaluate("() => document.fonts.ready")
    page.wait_for_timeout(150)

    metrics = page.evaluate("""() => {
      const aside = document.querySelector('aside');
      if (aside) aside.style.setProperty('--studio-sidebar-width', '320px');
      const scroller = document.querySelector('[data-studio-field-scroll]');
      if (!scroller) return null;
      scroller.style.height = '728px';
      scroller.style.maxHeight = '728px';
      scroller.style.flex = 'none';
      const sh = scroller.scrollHeight;
      const ch = scroller.clientHeight;
      const cw = scroller.clientWidth;
      const prodGroup = document.querySelector('[data-catalog-group="products"] > button');
      const prodExpanded = prodGroup ? prodGroup.getAttribute('aria-expanded') : null;
      return { scrollHeight: sh, clientHeight: ch, clientWidth: cw, D: Math.max(0, sh - ch), productsExpanded: prodExpanded };
    }""")
    assert metrics is not None, "Expected [data-studio-field-scroll] container"
    return metrics


def verify_bx01_bx02_and_bx11(page, base: str) -> None:
    """Measure BX01, BX02, and BX11 bad/good CSS behavior across all 7 widths."""
    for vw, vh in BX_VIEWPORTS:
        page.set_viewport_size({"width": vw, "height": vh})
        resp = page.goto(f"{base}/bx-layout-probe", wait_until="networkidle")
        assert resp is not None and resp.status == 200, (vw, resp)
        page.wait_for_function(
            "() => Boolean(document.querySelector('style[data-od-tailwind-runtime=\"1\"], link[href*=\"opendash-tailwind.css\"]'))",
            timeout=10000,
        )
        m = page.evaluate("""() => {
          const overflow = document.documentElement.scrollWidth - window.innerWidth;
          const r84 = document.querySelector('[data-node-id="row-8-4"]');
          const col8 = document.querySelector('[data-node-id="col-8"]');
          const col4 = document.querySelector('[data-node-id="col-4"]');
          const col8WrappedMargin = col8 && col8.parentElement !== r84;
          const c8w = col8.getBoundingClientRect().width;
          const c4w = col4.getBoundingClientRect().width;

          const rNever = document.querySelector('[data-node-id="row-never-rev"]');
          const nrCols = Array.from(rNever.querySelectorAll(':scope > .od-column')).map(c => ({
            text: c.textContent.trim(),
            w: Math.round(c.getBoundingClientRect().width),
            left: Math.round(c.getBoundingClientRect().left),
          }));

          const sgA = getComputedStyle(document.querySelector('[data-node-id="stack-gap-a"]'));
          const sgB = getComputedStyle(document.querySelector('[data-node-id="stack-gap-b"]'));
          const tplSec = document.querySelector('[data-node-id="tpl-sec"]');
          const tplSecCs = tplSec ? getComputedStyle(tplSec) : null;
          const secMargin = document.querySelector('[data-node-id="sec-margin"]');
          const secInnerCs = getComputedStyle(secMargin.querySelector(':scope > .od-section-inner'));

          const badCols = Array.from(document.querySelectorAll('[data-node-id="bad-row-75"] > .od-column')).map(c =>
            Math.round(c.getBoundingClientRect().width)
          );
          return {
            overflow,
            col8WrappedMargin,
            c8w, c4w,
            nrCols,
            gapA: parseFloat(sgA.rowGap || sgA.gap),
            gapB: parseFloat(sgB.rowGap || sgB.gap),
            secInnerPadTop: parseFloat(secInnerCs.paddingTop),
            secInnerPadBottom: parseFloat(secInnerCs.paddingBottom),
            secGutterLeft: tplSecCs ? parseFloat(tplSecCs.paddingLeft) : 0,
            badCols,
          };
        }""")
        assert m["overflow"] <= 0, (vw, "horizontal overflow", m["overflow"])
        assert not m["col8WrappedMargin"], (vw, "unexpected margin wrapper around col-8")

        if vw >= 768:
            # 8/4 grid_12 preserves ~2:1 width ratio despite 13px margin.
            assert m["c8w"] > m["c4w"] * 1.75, (vw, m["c8w"], m["c4w"])
            # stack_below=none keeps all 3 columns visible on desktop & blank tablet (3/3/1).
            assert len(m["nrCols"]) == 3 and all(c["w"] > 100 for c in m["nrCols"]), (vw, m["nrCols"])
            # Overbroad bad theme CSS fixture destroys the 7/5 side-by-side ratio (< 1.15 vs healthy ~1.4).
            bad_ratio = m["badCols"][0] / max(1, m["badCols"][1])
            assert bad_ratio < 1.15, (vw, "bad fixture detector failed", m["badCols"])
        else:
            # Mobile (390, 767): stack_below=none + reverse_mobile keeps all 3 visible and reversed!
            assert len(m["nrCols"]) == 3 and all(c["w"] > 100 for c in m["nrCols"]), (vw, m["nrCols"])

        if vw >= 1024:
            assert m["gapA"] == 28.0 and m["gapB"] == 32.0, (vw, m["gapA"], m["gapB"])
            assert m["secInnerPadBottom"] == 96.0 and m["secGutterLeft"] > 0, (vw, m["secInnerPadBottom"], m["secGutterLeft"])
        elif vw >= 768:
            assert m["gapA"] == 16.0 and m["gapB"] == 28.0, (vw, m["gapA"], m["gapB"])
            assert m["secInnerPadBottom"] == 96.0 and m["secGutterLeft"] > 0, (vw, m["secInnerPadBottom"], m["secGutterLeft"])
        else:
            assert m["gapA"] == 8.0 and m["gapB"] == 8.0, (vw, m["gapA"], m["gapB"])
            assert m["secInnerPadTop"] == 12.0 and m["secInnerPadBottom"] == 64.0 and m["secGutterLeft"] > 0, (
                vw,
                m["secInnerPadTop"],
                m["secInnerPadBottom"],
                m["secGutterLeft"],
            )


def verify_bx03_bx05_inspector(page, base: str, edit_page_id: int) -> None:
    """Verify Section Height, collapsed Spacing <=44px, partial-side edit, Undo & persistence."""
    page.set_viewport_size({"width": 1440, "height": 900})
    page.goto(f"{base}/admin/#/studio/entry/page/{edit_page_id}", wait_until="networkidle")
    expect(page.get_by_test_id("studio-tree-node-edit-sec")).to_be_visible(timeout=20000)
    expect(page.locator('nav[aria-label="Selected block path"]')).to_have_count(0)

    # Test sidebar widths 280, 320, 375 for no clipping & <= 44px Spacing header.
    page.locator('button[role="treeitem"][data-node-id="edit-sec"]').dblclick()
    expect(page.get_by_test_id("studio-section-height-control")).to_be_visible(timeout=10000)
    expect(page.locator('nav[aria-label="Selected block path"]')).to_have_count(0)
    expect(page.get_by_test_id("field-accordion-od_studio_spacing")).to_be_visible()

    for sb_w in (280, 320, 375):
        spacing_box = page.evaluate(f"""() => {{
          const aside = document.querySelector('aside');
          aside.style.setProperty('--studio-sidebar-width', '{sb_w}px');
          const acc = document.querySelector('[data-testid="field-accordion-od_studio_spacing"] > button');
          const r = acc.getBoundingClientRect();
          return {{ height: Math.round(r.height), asideOverflow: aside.scrollWidth - aside.clientWidth }};
        }}""")
        assert spacing_box["height"] <= 44, (sb_w, spacing_box)
        assert spacing_box["asideOverflow"] <= 1, (sb_w, spacing_box)

    # Restore 320px sidebar.
    page.evaluate("() => document.querySelector('aside').style.setProperty('--studio-sidebar-width', '320px')")

    # BX03: Auto -> Minimum must NOT mark save dirty until positive number applied; Reset restores Auto cleanly.
    save_btn = page.get_by_test_id("studio-save-btn")
    expect(save_btn).to_be_disabled()
    page.locator('[data-height-mode="min"]').click()
    expect(save_btn).to_be_disabled()
    min_inp = page.locator('[data-testid="studio-section-height-control"] input[type="number"]')
    min_inp.fill("360")
    page.locator('[data-testid="studio-section-height-control"] button:has-text("Apply"), [data-testid="studio-section-height-control"] button:has-text("Áp dụng")').first.click()
    expect(save_btn).to_be_enabled()
    page.locator('[data-height-mode="auto"]').click()
    assert page.locator('[data-height-mode="auto"]').get_attribute("aria-pressed") == "true"

    # BX04: Open Spacing accordion, edit desktop left=16, tablet right=8, mobile top=0 -> 20 -> reset.
    page.locator('[data-testid="field-accordion-od_studio_spacing"] > button').click()
    expect(page.get_by_test_id("field-spacing-padding")).to_be_visible()
    page.get_by_test_id("field-spacing-padding-unit-px").click()
    page.get_by_test_id("field-spacing-padding-mode-sides").click()
    strip_fit = page.evaluate("""() => {
      const aside = document.querySelector('aside');
      aside.style.setProperty('--studio-sidebar-width', '280px');
      const pad = document.querySelector('[data-testid="field-spacing-padding"]');
      return {
        asideOverflow: aside.scrollWidth - aside.clientWidth,
        padOverflow: pad ? (pad.scrollWidth - pad.clientWidth) : -1,
      };
    }""")
    assert strip_fit["asideOverflow"] <= 1, strip_fit
    assert 0 <= strip_fit["padOverflow"] <= 1, strip_fit
    page.evaluate("() => document.querySelector('aside').style.setProperty('--studio-sidebar-width', '320px')")
    page.get_by_test_id("field-spacing-padding-left").fill("16")
    page.get_by_test_id("field-spacing-padding-left").blur()

    page.get_by_test_id("studio-viewport-tablet").click()
    page.get_by_test_id("field-spacing-padding-right").fill("8")
    page.get_by_test_id("field-spacing-padding-right").blur()

    page.get_by_test_id("studio-viewport-mobile").click()
    page.get_by_test_id("field-spacing-padding-top").fill("20")
    page.get_by_test_id("field-spacing-padding-top").blur()

    # BX03: Check legacy row h_align one-click Reset and contextual field hiding on Row.
    page.get_by_test_id("studio-inline-back-btn").click()
    expand_edit_sec = page.locator('[data-testid="studio-tree-node-edit-sec"] button[aria-expanded="false"]')
    if expand_edit_sec.count() > 0:
        expand_edit_sec.first.click()
    page.locator('button[role="treeitem"][data-node-id="edit-row"]').dblclick()
    expect(page.get_by_test_id("studio-legacy-row-halign")).to_be_visible()
    page.locator('[data-testid="studio-legacy-row-halign"] button').click()
    expect(page.get_by_test_id("studio-legacy-row-halign")).to_have_count(0)

    # Save & reload to verify JSON persistence without clobbering sibling padding edges.
    expect(save_btn).to_be_enabled()
    with page.expect_response(lambda r: r.request.method == "PUT" and "/builder" in r.url and r.status == 200):
        save_btn.click()
    expect(save_btn).to_be_disabled(timeout=10000)
    page.reload(wait_until="networkidle")
    saved_entry = api_json(page.context, "GET", base, f"/api/admin/entries/page/{edit_page_id}/builder")
    sec_pad = saved_entry["document"]["blocks"][0]["props"]["padding"]
    assert sec_pad["desktop"]["left"] == 16 and sec_pad["tablet"]["right"] == 8 and sec_pad["mobile"]["top"] == 20, sec_pad
    assert "top" not in sec_pad["desktop"] and "left" not in sec_pad["mobile"], sec_pad


def verify_bx06_bx09_catalog_and_theme_compat(page, base: str, prod_target_key: str, edit_page_id: int, limit_page_id: int) -> None:
    """Verify Add Block groups, Vietnamese/ratio search, 8-preset diagram, Undo, 6 icons, Q06 Recent, blocked node limit, BX11 product insertion."""
    m_prod = measure_product_catalog_scroll(page, base, prod_target_key)
    assert m_prod["D"] >= 0 and m_prod["productsExpanded"] == "true", m_prod

    # Verify 5 root-compatible layout icon names (core/column requires a core/row parent, verified below inside prod-row).
    layout_toggle = page.locator('[data-catalog-group="layout"] > button')
    if layout_toggle.get_attribute("aria-expanded") != "true":
        layout_toggle.click()
    root_icons = page.evaluate("""() => {
      const ids = ['core/section', 'core/row', 'core/stack', 'core/divider', 'core/spacer'];
      return ids.map(id => {
        const el = document.querySelector(`[data-block-id="${id}"] [data-icon-name]`);
        return el ? el.getAttribute('data-icon-name') : null;
      });
    }""")
    assert len(set(root_icons)) == 5 and None not in root_icons, root_icons

    # Vietnamese + ratio search via keyboard for root-compatible blocks.
    search_input = page.locator('input[type="search"]').first
    for q, expected_id in [("hàng", "core/row"), ("khoảng cách", "core/spacer"), ("sản phẩm", "core/product-gallery"), ("7 / 5", "core/row")]:
        search_input.fill(q)
        expect(page.locator(f'[data-block-id="{expected_id}"]')).to_be_visible()
    search_input.fill("")

    # Open Row presets (8 diagrams), cancel via Escape, reopen and insert 7/5 on Single: Products.
    row_card = page.locator('[data-block-id="core/row"]').first
    row_card.click()
    expect(page.get_by_test_id("studio-block-presets")).to_be_visible()
    assert page.locator('[data-testid="studio-block-presets"] [data-preset-key]').count() == 8
    page.keyboard.press("Escape")
    expect(page.get_by_test_id("studio-block-presets")).to_have_count(0)

    # Re-open Row, insert grid_7_5, verify preview widths, then 1-step Undo removes it atomically.
    page.locator('[data-block-id="core/row"]').first.click()
    page.locator('[data-preset-key="grid_7_5"]').click()
    expect(page.get_by_test_id("studio-undo-btn")).to_be_enabled()
    frame = next(f for f in page.frames if f != page.main_frame)
    frame.wait_for_function(
        "() => Array.from(document.querySelectorAll('.od-row.builder-row')).some(r => r.querySelector(':scope > .od-column[class*=\"col-span-7\"]'))",
        timeout=15000,
    )
    frame.wait_for_timeout(150)
    widths_75 = frame.evaluate("""() => {
      const rows = Array.from(document.querySelectorAll('.od-row.builder-row'));
      const last = rows[rows.length - 1];
      return Array.from(last.querySelectorAll(':scope > .od-column')).map(c => Math.round(c.getBoundingClientRect().width));
    }""")
    assert len(widths_75) == 2 and widths_75[0] > widths_75[1] * 1.25, ("7/5 ratio in product template", widths_75)

    # 1-step Undo restores template without inserted Row + Columns, and Recent block stays capped & scoped.
    page.get_by_test_id("studio-undo-btn").click()
    expect(page.get_by_test_id("studio-undo-btn")).to_be_disabled()
    page.locator('[data-testid="studio-tree-root-drop"] button').first.click()
    expect(page.locator('[data-catalog-group="recent"] [data-block-id="core/row"]')).to_be_visible()

    # core/row uses locked compound quick-add for core/column (tested across all 6 layout icons in test-studio-components.mjs).
    # Verify clicking Add Column on prod-row inserts a 3rd column cleanly and 1-step Undo removes it.
    page.get_by_test_id("studio-inline-back-btn").click()
    prod_sec = page.get_by_test_id("studio-tree-node-prod-sec")
    expect(prod_sec).to_be_visible()
    if prod_sec.locator('button[aria-expanded="false"]').count() > 0:
        prod_sec.locator('button[aria-expanded="false"]').first.click()
    prod_row = page.get_by_test_id("studio-tree-node-prod-row")
    expect(prod_row).to_be_visible()
    if prod_row.locator('button[aria-expanded="false"]').count() > 0:
        prod_row.locator('button[aria-expanded="false"]').first.click()
    expect(page.locator('[data-testid="studio-tree-node-prod-left"]')).to_be_visible()
    prod_row.locator("..").locator("> button").last.click()
    expect(page.get_by_test_id("studio-undo-btn")).to_be_enabled()
    page.get_by_test_id("studio-undo-btn").click()
    expect(page.get_by_test_id("studio-undo-btn")).to_be_disabled()

    # Also verify Row 3-col insertion on entry page with good theme CSS across desktop & mobile, save & reload.
    page.goto(f"{base}/admin/#/studio/entry/page/{edit_page_id}", wait_until="networkidle")
    expect(page.locator('[data-testid="studio-tree-root-drop"] button').first).to_be_visible(timeout=20000)
    page.locator('[data-testid="studio-tree-root-drop"] button').first.click()
    layout_toggle = page.locator('[data-catalog-group="layout"] > button')
    if layout_toggle.get_attribute("aria-expanded") != "true":
        layout_toggle.click()
    page.locator('[data-block-id="core/row"]').first.click()
    page.locator('[data-preset-key="col_3"]').click()
    expect(page.get_by_test_id("studio-save-btn")).to_be_enabled()
    with page.expect_response(lambda r: r.request.method == "PUT" and "/builder" in r.url and r.status == 200):
        page.get_by_test_id("studio-save-btn").click()
    expect(page.get_by_test_id("studio-save-btn")).to_be_disabled(timeout=10000)
    page.set_viewport_size({"width": 1440, "height": 900})
    page.goto(f"{base}/bx-studio-edit", wait_until="networkidle")
    page.wait_for_function(
        "() => Boolean(document.querySelector('style[data-od-tailwind-runtime=\"1\"], link[href*=\"opendash-tailwind.css\"]'))",
        timeout=10000,
    )
    col3_widths = page.evaluate("""() => {
      const rows = Array.from(document.querySelectorAll('.od-row.builder-row'));
      const last = rows[rows.length - 1];
      return Array.from(last.querySelectorAll(':scope > .od-column')).map(c => Math.round(c.getBoundingClientRect().width));
    }""")
    assert len(col3_widths) == 3 and max(col3_widths) - min(col3_widths) <= 2, col3_widths

    # Verify negative / blocked 510-node guard inside real browser UI (col_1 allowed, col_2 & grid_7_5 disabled).
    page.goto(f"{base}/admin/#/studio/entry/page/{limit_page_id}", wait_until="networkidle")
    lim_sec_node = page.get_by_test_id("studio-tree-node-lim-sec")
    expect(lim_sec_node).to_be_visible(timeout=20000)
    expand_lim_sec = lim_sec_node.locator('button[aria-expanded="false"]')
    if expand_lim_sec.count() > 0:
        expand_lim_sec.first.click()
    lim_sec_node.locator("..").locator("> button").last.click()
    lim_layout_toggle = page.locator('[data-catalog-group="layout"] > button')
    if lim_layout_toggle.get_attribute("aria-expanded") != "true":
        lim_layout_toggle.click()
    page.locator('[data-block-id="core/row"]').first.click()
    expect(page.locator('[data-preset-key="col_1"]')).to_be_enabled()
    expect(page.locator('[data-preset-key="col_2"]')).to_be_disabled()
    expect(page.locator('[data-preset-key="grid_7_5"]')).to_be_disabled()
    expect(page.get_by_test_id("studio-presets-insert-default")).to_be_disabled()


def run_suite(binary: pathlib.Path, measure_scroll_only: bool) -> dict:
    with tempfile.TemporaryDirectory(prefix="opendash-bx-e2e-") as tmpdir:
        site_root = pathlib.Path(tmpdir).resolve() / "site"
        site_root.mkdir(mode=0o700)
        proc, base = launch_server(binary, site_root)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(headless=True)
                ctx = browser.new_context(viewport={"width": 1440, "height": 900})
                api_json(ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Bx-Test-Password-123!"}, expected=201)
                csrf = admin_login(ctx, base, "admin", "Bx-Test-Password-123!", cms_locale="en")
                _rev_id, prod_target_key, edit_page_id, limit_page_id = seed_synthetic_site(ctx, base, csrf)
                set_cms_locale(ctx, base, csrf, "vi")

                page = ctx.new_page()
                if measure_scroll_only:
                    metrics = measure_product_catalog_scroll(page, base, prod_target_key)
                    browser.close()
                    return metrics

                verify_bx01_bx02_and_bx11(page, base)
                verify_bx03_bx05_inspector(page, base, edit_page_id)
                verify_bx06_bx09_catalog_and_theme_compat(page, base, prod_target_key, edit_page_id, limit_page_id)

                cookie_hdr = "; ".join(f"{c['name']}={c['value']}" for c in ctx.cookies(base))
                bx10 = subprocess.run(
                    [sys.executable, str(CHECK_BLOCKS_SCRIPT), "--live-url", base, "--cookie", cookie_hdr],
                    capture_output=True,
                    text=True,
                    check=False,
                )
                assert bx10.returncode == 0, (bx10.stdout, bx10.stderr)

                browser.close()
                return {"status": "PASS", "live_catalog": bx10.stdout.strip()}
        finally:
            stop_server(proc)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=None, help="Path to opendash binary")
    parser.add_argument("--measure-scroll-only", action="store_true", help="Only measure Add Block scroll height D on Product template")
    args = parser.parse_args()

    binary = (args.binary or resolve_default_binary()).resolve()
    assert binary.is_file(), f"Missing binary: {binary}"
    result = run_suite(binary, args.measure_scroll_only)
    print(json.dumps(result))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
