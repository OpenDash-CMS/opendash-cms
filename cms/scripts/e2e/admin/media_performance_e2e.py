"""Anonymous diagnostics, media policy CAS and draft isolation on a disposable site."""

import argparse
import os
from pathlib import Path
import secrets
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from _env import setup_paths

setup_paths()
from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, free_port, set_cms_locale
from full_page_cache_benchmark import server, setup

MEDIA = "/api/admin/settings/performance/media/"


def exercise(ctx, base, csrf):
    url = base + MEDIA + "images"
    headers = {"Origin": base, "X-CSRF-Token": csrf}
    r = ctx.request.get(url)
    assert r.status == 200 and r.headers["cache-control"] == "private, no-store"
    assert r.json()["revision"] == 0 and r.json()["settings"] == r.json()["defaults"]
    data = r.json()["settings"]
    etag = r.headers["etag"]
    for status, tag, value in [
        (428, None, data),
        (400, '"media-videos-0"', data),
        (412, '"media-images-1"', data),
        (400, etag, dict(data, extra=True)),
        (400, etag, dict(data, exclude=["img.foo"])),
        (400, etag, dict(data, lazy=1)),
        (400, etag, dict(data, decode=None)),
        (413, etag, dict(data, exclude=["a" * 16384])),
        (200, etag, data),
    ]:
        h = dict(headers)
        if tag:
            h["If-Match"] = tag
        response = ctx.request.put(url, headers=h, data=value)
        assert (
            response.status == status
            and response.headers["cache-control"] == "private, no-store"
        ), (status, response.status, response.text()[:120])
    page = ctx.new_page()
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.set_default_timeout(12000)
    page.goto(base + "/admin/#/settings/performance?tab=images")
    switch = page.get_by_role("switch", name="Lazy load images", exact=True)
    expect(switch).to_be_enabled(timeout=20000)
    switch.click()
    page.locator("#perf-images").press("ArrowRight")
    expect(page.locator("#perf-videos")).to_have_attribute("aria-selected", "true")
    page.get_by_role("switch").first.click()
    page.locator("#perf-images").click()
    expect(switch).to_have_attribute("aria-checked", "false")
    assert ctx.request.put(
        url, headers=headers | {"If-Match": etag}, data=dict(data, hero=False)
    ).ok
    save = page.get_by_role("button", name="Save settings", exact=True)
    save.click()
    page.get_by_role("button", name="Keep my changes").click()
    save.click()
    expect(page.get_by_text("Settings saved.", exact=True)).to_be_visible()
    assert not ctx.request.get(url).json()["settings"]["lazy"]
    assert ctx.request.get(base + MEDIA + "videos").json()["revision"] == 0
    page.locator("#perf-videos").click()
    page.get_by_role("button", name="Discard", exact=True).click()
    page.locator("#perf-diagnostics").click()
    run = page.get_by_role("button", name="Analyze page")
    field = page.get_by_label("Page URL", exact=True)
    expect(run).to_be_enabled()
    requests = []

    def fixture(route):
        if "/api/admin/settings/performance/guest-status?" in route.request.url:
            return route.continue_()
        requests.append(route.request)
        route.fulfill(
            content_type="text/html; charset=utf-8",
            body="""
        <base href="https://example.org/"><img src="/probe" loading="lazy" data-od-hero="1" data-od-loading-source="explicit">
        <script src="/probe"></script><video src="/probe"></video><iframe src="/probe"></iframe>
        <iframe src="https://player.vimeo.com/video/12"></iframe><x-probe></x-probe>
        <noscript><img src="/probe"></noscript><template><img src="/probe"></template>""",
        )

    page.evaluate(
        "customElements.define('x-probe',class extends HTMLElement{constructor(){super();window.ran=true}})"
    )
    page.route("**/*", fixture)
    for path in (
        "/admin",
        "/API",
        "/%61dmin",
        "/%252f",
        "/%2e%2e/x",
        "/a//b",
        "/x#",
        "/x?",
        "/a%2Fb",
        "/media",
        "/p",
        "/builder",
        "/auth",
        "/uploads",
        "/robots.txt",
        "/themes",
        "/assets",
        "/sitemaps",
    ):
        field.fill(base + path)
        run.click()
        expect(
            page.get_by_text("Enter a public page URL without a query or fragment.")
        ).to_be_visible()
    assert not requests
    field.fill(base + "/demo")
    run.click()
    report = page.get_by_test_id("media-report")
    report.locator("summary").filter(has_text="HTML details").click()
    expect(report).to_contain_text("Review the lazy hero override in Studio.")
    expect(report).to_contain_text("Consider click to play")
    assert not page.evaluate("!!window.ran")
    assert len(requests) == 1, [r.url for r in requests]
    assert (
        not {"cookie", "authorization", "x-csrf-token", "referer"}
        & requests[0].all_headers().keys()
    )
    page.unroute("**/*", fixture)
    for status, mime, body in [
        (200, "text/plain", "hello"),
        (200, "text/html", "x" * (2 * 1024 * 1024 + 1)),
        (302, "text/html", ""),
        (404, "text/html", "missing"),
    ]:
        def reject(route):
            route.fulfill(status=status, content_type=mime, body=body, headers={"Location": base + "/blocked"})
        page.route("**/reject", reject)
        field.fill(base + "/reject")
        with page.expect_request("**/reject"):
            run.click()
        expect(run).to_be_enabled()
        expect(page.get_by_text("Could not read this page.", exact=False)).to_be_visible()
        expect(report).to_have_count(0)
        page.unroute("**/reject", reject)
    field.fill(base + "/")
    run.click()
    expect(report).to_contain_text(base + "/")
    print("PASS API, drafts, 412, diagnostics", flush=True)
    for lang in ["en", "vi"]:
        set_cms_locale(ctx, base, csrf, lang)
        for width in (1440, 390, 320, 720):
            page.set_viewport_size(
                {"width": width, "height": 900 if width == 1440 else 844}
            )
            for tab in ["images", "videos", "diagnostics", "cache"]:
                page.goto(
                    f"{base}/admin/?locale={lang}#/settings/performance?tab={tab}",
                    wait_until="networkidle",
                )
                expect(page.locator("#perf-" + tab)).to_have_attribute(
                    "aria-selected", "true"
                )
                if tab in ["images", "videos"]:
                    expect(page.get_by_role("switch").first).to_be_visible()
                assert page.evaluate(
                    "document.documentElement.scrollWidth<=innerWidth+1"
                ), (width, lang, tab)
                if (out := os.getenv("OD_SYSTEM_SHOTS")) and width in (1440, 390):
                    page.screenshot(
                        path=str(Path(out) / f"{lang}-{tab}-{width}.png"),
                        full_page=False, animations="disabled",
                    )
            print("PASS layout", lang, width, flush=True)
    assert not errors, errors


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    binary = parser.parse_args().binary.resolve(strict=True)
    password = secrets.token_hex(16) + "Aa1!"
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        with server(
            binary, Path(tmp).resolve(), free_port(), True, updates_disabled=True
        ) as (api, _):
            setup(api, password)
            browser = pw.chromium.launch(channel="chrome", headless=True)
            ctx = browser.new_context()
            exercise(
                ctx,
                api.base,
                admin_login(ctx, api.base, "admin", password, cms_locale="en"),
            )
            browser.close()
