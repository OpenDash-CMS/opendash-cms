"""T01–T03 probes. Called on the disposable commerce_theme_baseline --context site."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import json
import subprocess

from e2e_helpers import api_json
from remote_website_builder_e2e import mcp_call


def add_layout_cases(blocks):
    def node(name, key, children=(), **props):
        return dict(block_id="core/" + name, id="layout-" + key,
                    props=props, children=list(children))

    def sidebar(key, items):
        return node("row", key, [
            node("column", key+"-left", items[:1], span=4),
            node("column", key+"-right", [
                node("stack", key+"-stack", items[1:], gap=0)
            ], span=8),
        ], layout_mode="grid_12", gap=16, stack_below="md")

    blocks[0]["children"] = [sidebar("card", blocks[0]["children"])]
    blocks[1]["children"] = [node("stack", "legacy", blocks[1]["children"])]
    blocks[2]["children"][0]["children"] = [
        node("stack", "default", blocks[2]["children"][0]["children"], gap=16)
    ]
    blocks.append(sidebar("sidebar", [node("badge", "one", text="A"),
                                      node("badge", "two", text="B")]))
    blocks.append(node("product-list", "scalar", limit=7, columns=4, gap=0))
    blocks.append(node("product-list", "extreme", limit=7,
                       columns=dict(desktop=6, tablet=6, mobile=6), gap=64))
    for d, t, m in [(5, 3, 2), (6, 2, 1)]:
        for layout in ["grid", "row", "slider"]:
            blocks.append(node("product-list", layout + str(d), layout=layout, limit=7,
                               columns=dict(desktop=d, tablet=t, mobile=m),
                               gap=dict(desktop=24, tablet=16, mobile=12)))


def verify_saved_fields(document):
    def walk(nodes):
        for node in nodes:
            yield node
            yield from walk(node.get("children", []))

    props = {node["id"]: node.get("props", {}) for node in walk(document["blocks"])}
    assert "gap" not in props["layout-legacy"]
    assert props["layout-card-stack"]["gap"] == 0
    assert props["layout-default"]["gap"] == 16
    assert props["layout-grid5"]["columns"] == dict(desktop=5, tablet=3, mobile=2)
    assert props["layout-slider6"]["gap"] == dict(desktop=24, tablet=16, mobile=12)
    print("PASS sparse, zero, explicit default and responsive fields after save")


def verify_layout(ctx, base, binary, site, readonly, preview, public, admin, csrf):
    measure_grid_documents(ctx, base, "/block-probe", preview, [
        ('[data-od-node-scope$="-layout-grid5"] .od-product-list-grid', (5, 3, 2), (24, 16, 12)),
        ('[data-od-node-scope$="-layout-scalar"] .od-product-list-grid', (4, 2, 1), (0, 0, 0)),
        ('[data-od-node-scope$="-layout-extreme"] .od-product-list-grid', (6, 6, 6), (64, 64, 64)),
    ])
    for markup in (public, preview):
        for marker in ("od-stack", "od-column", "od-row", "--od-grid-gap-m:12px",
                       'data-cols-tablet="3"', "gap-3 min-w-0"):
            assert marker in markup, marker
    page = ctx.new_page()
    page.goto(base + "/block-probe", wait_until="networkidle")
    for width in (390, 479, 480, 767, 768, 1023, 1024, 1280, 1440):
        page.set_viewport_size(dict(width=width, height=900))
        level = 0 if width >= 1024 else 1 if width >= 768 else 2
        for d, t, m in [(5, 3, 2), (6, 2, 1)]:
            for layout in ("grid", "row", "slider"):
                sel = ".od-cols-grid" if layout == "grid" else ".od-product-"+layout
                track = page.locator(f'{sel}[style*="--od-cols-d:{d}"][style*="--od-grid-gap-m:12px"]')
                data = track.evaluate("""el => {
                    const kids = [...el.children].filter(x => x.getClientRects().length)
                    const gap = parseFloat(getComputedStyle(el).columnGap)
                    const w = kids[0].getBoundingClientRect().width
                    return [gap, kids.length, (el.clientWidth+gap)/(w+gap),
                            el.scrollWidth-el.clientWidth]
                }""")
                cols = (d, t, m)[level]
                scrolling = layout == "slider" or (layout == "row" and level == 2)
                assert data[0] == (24, 16, 12)[level], (width, layout, data)
                assert data[1] == (cols if layout == "row" and level != 2 else 7), data
                assert abs(data[2]-cols) < .05, (width, layout, cols, data)
                assert (data[3] > 1) == scrolling, (width, layout, data)
        for key in ("card", "sidebar"):
            row = page.locator(f'[data-od-node-scope$="-layout-{key}"].od-row')
            sizes = row.evaluate("""el => [...el.children].map(x => x.getBoundingClientRect().width)""")
            assert len(sizes) == 2 and (sizes[1] > sizes[0]*1.8) == (width >= 768), (width, sizes)
        assert page.evaluate("document.documentElement.scrollWidth-innerWidth") <= 1, width
    print("PASS 54 track layouts and native sidebar/card at nine widths")

    token = json.loads(subprocess.check_output([
        binary, "--site", site, "token", "create", "--name", "layout", "--user", "admin",
        "--preset", "custom", "--scopes", "site:read,mcp:access,design:write",
        "--expires-days", "1", "--json"
    ]))["token"]
    endpoint = base + "/api/v1/design-tokens"
    headers = {"Authorization": "Bearer " + token}
    before = ctx.request.get(endpoint, headers=headers).json()
    version = before["version"]

    def put(tokens, credential=token):
        return ctx.request.put(endpoint, data={"tokens": tokens}, headers={
            "Authorization": "Bearer " + credential, "If-Match": f'"v{version}"'
        })

    assert put({}, readonly).status == 403
    assert put({"spacing": {"card-gap": "red"}}).status == 400
    overrides = dict(before["tokens"], colors={"primary": "#123456"},
                     spacing={"card-gap": "12px"}, radii={"input": "9px", "button": "8px", "card": "7px"},
                     fonts={"body": "monospace"}, shadows={"card": "0 1px 5px #333"})
    saved = put(overrides)
    assert saved.ok, saved.text()
    assert put({}).status == 412
    page.reload(wait_until="networkidle")
    card = page.locator("[data-od-product-context]").first
    styles = card.evaluate("""el => {
        const prop = (sel,k) => getComputedStyle(el.querySelector(sel))[k]
        return [prop('form','gap'),prop('input[name=qty]','borderRadius'),
            prop('button[type=submit]','backgroundColor'), prop('.od-stack','gap'),
            getComputedStyle(el).borderRadius,getComputedStyle(el).fontFamily,
            getComputedStyle(el).boxShadow]
    }""")
    assert styles[:6] == ["12px", "9px", "rgb(18, 52, 86)", "0px", "7px", "monospace"], styles
    assert styles[6] != "none", styles
    for theme in ("opendash-starter", "opendash-storefront"):
        active = api_json(admin, "GET", base, "/api/admin/themes")["active"]
        match = '"theme-selection-{}"'.format(active["selection_version"])
        api_json(admin, "PUT", base, "/api/admin/themes/active", {"theme_id": theme},
                 csrf, {"If-Match": match})
        page.reload(wait_until="networkidle")
        button = card.locator("button[type=submit]")
        page.keyboard.press("Tab")
        button.focus()
        assert button.evaluate("""el => {
            const s = getComputedStyle(el)
            return [s.backgroundColor, s.outlineColor, s.borderRadius]
        }""") == ["rgb(18, 52, 86)", "rgb(18, 52, 86)", "8px"], theme
        assert card.evaluate("el => getComputedStyle(el.firstElementChild).gap") == "12px"
    version_after_switch = ctx.request.get(endpoint, headers=headers).json()["version"]
    err, data = mcp_call(ctx, base, token, "update_design_tokens",
                         dict(version=version_after_switch, tokens=before["tokens"]))
    assert not err, data
    assert ctx.request.get(endpoint, headers=headers).json()["tokens"] == before["tokens"]
    page.reload(wait_until="networkidle")
    assert card.evaluate("el => getComputedStyle(el).borderRadius") != "7px"
    page.close()
    print("PASS token permissions, typed gap, version conflict, local zero, styles and MCP reset")


def measure_grid_documents(ctx, base, route, preview, cases):
    """Compare actual public and srcdoc layouts, using the browser's own CSS cascade."""
    import math
    page = ctx.new_page()
    page.goto(base + route, wait_until="networkidle")
    preview_page = ctx.new_page()
    preview_page.route(base + "/grid-preview-fixture", lambda r: r.fulfill(
        content_type="text/html", body='<iframe style="border:0;position:absolute;inset:0;width:100%;height:100%"></iframe>'))
    preview_page.goto(base + "/grid-preview-fixture")
    preview_page.evaluate("""markup => new Promise(resolve => {
        const frame = document.querySelector('iframe');
        frame.onload = () => resolve(true);
        frame.srcdoc = markup;
    })""", preview)
    frame = preview_page.frames[1]
    for root in [page, frame]:
        root.evaluate("document.fonts.ready.then(() => true)")
        assert root.evaluate("document.styleSheets.length > 0")
    for width in (320, 390, 767, 768, 1023, 1024, 1440):
        level = 0 if width >= 1024 else 1 if width >= 768 else 2
        for host, root in [(page, page), (preview_page, frame)]:
            host.set_viewport_size(dict(width=width, height=900))
            for selector, columns, gaps in cases:
                grid = root.locator(selector)
                assert grid.count() == 1, (route, width, selector, grid.count())
                if "grid-scalar" in selector:
                    assert grid.evaluate("el => getComputedStyle(el).paddingLeft") == "14px"
                result = grid.evaluate("""el => {
                    const style = getComputedStyle(el);
                    const children = [...el.children].filter(c => c.getClientRects().length);
                    const first = children[0].getBoundingClientRect();
                    return [el.clientWidth-parseFloat(style.paddingLeft)-parseFloat(style.paddingRight),
                      parseFloat(style.columnGap),parseFloat(style.rowGap),style.gridTemplateColumns.split(' ').length,
                      children.filter(c=>Math.abs(c.getBoundingClientRect().top-first.top)<1).length,
                      el.scrollWidth-el.clientWidth,first.width,children.length]
                }""")
                w, gap, vertical, tracks, row, overflow, first, total = result
                n, g = columns[level], gaps[level]
                expected = max(1, min(n, math.floor((w + g) / (120 + g))))
                detail = (route, root == frame, width, selector, result, expected)
                assert total >= 6 and tracks == expected == row, detail
                assert gap == vertical == g and overflow <= 1 and first > 0, detail
                assert abs(first - (w - g * (tracks - 1)) / tracks) <= 1, detail
    for root in [page, frame]:
        for selector, columns, gaps in cases:
            if gaps[0] != 64:
                continue
            measured = root.locator(selector).evaluate("""el=>{
              const copy=el.cloneNode(true);
              copy.replaceChildren(copy.firstElementChild);
              copy.style.cssText+=';position:absolute;padding:0;max-width:none;box-sizing:content-box';
              el.after(copy);
              const counts=[288,1120].map(w=>{
                copy.style.width=w+'px';
                return getComputedStyle(copy).gridTemplateColumns.split(' ').length;
              });
              copy.remove();
              return counts;
            }""")
            assert measured == [1, 6], (route, measured)
    preview_page.close()
    page.close()
    print('PASS', route, 'public and preview grids at seven widths, sparse and extreme cases')
