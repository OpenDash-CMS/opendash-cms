"""Measure isolated Smart and poster pairs on a disposable local site."""
import argparse
import json
import secrets
import tempfile
from pathlib import Path
from urllib.parse import urljoin

from playwright.sync_api import sync_playwright
from full_page_cache_benchmark import clear, free_port, home, server, setup, stats
from media_performance_benchmark import activate, fixture, OBSERVE, THEMES
from performance_v11_benchmark import featured_post


def measure(browser, api, width, feature):
    smart = feature == "smart"
    ctx = browser.new_context(
        viewport=dict(width=width, height=844 if width == 390 else 900),
        is_mobile=width == 390 and browser.browser_type.name != "firefox",
    )
    try:
        page = ctx.new_page()
        # Playwright routing disables the browser cache and adds no-cache
        # request headers. That deliberately bypasses OpenDash FPC.
        if not smart:
            page.route("https://**/*", lambda r: r.abort())
        chrome = browser.browser_type.name == "chromium"
        if chrome:
            page.add_init_script(OBSERVE)
            session = ctx.new_cdp_session(page)
            session.send("Performance.enable")
            if smart:
                session.send("Network.enable")
                session.send("Network.setBlockedURLs", {"urls": ["https://*"]})
        urls = []
        page.on("request", lambda r: urls.append(r.url.split("?")[0]))
        old = stats(api)
        response = page.goto(api.base + ("/" if smart else "/media-case"))
        assert response.status == 200
        page.wait_for_timeout(1600 if smart else 950)
        row = dict(engine=browser.browser_type.name, version=browser.version, width=width,
                   feature=feature, cpu=None)
        if chrome:
            row.update(page.evaluate("metrics"))
            row["cpu"] = next(x["value"] for x in session.send("Performance.getMetrics")["metrics"]
                              if x["name"] == "TaskDuration")
        if smart:
            row.update(page.evaluate("""() => {
                const imgs=performance.getEntriesByType('resource').filter(r=>r.initiatorType==='img');
                const el=document.querySelector('img[alt="Featured cover"]');
                return {images:imgs.length,bytes:imgs.reduce((s,i)=>s+i.encodedBodySize,0),
                    high:document.querySelectorAll('img[fetchpriority=high]').length,
                    featured:el?.fetchPriority, loading:el?.loading,
                    downloads:imgs.filter(i=>i.name===el?.currentSrc).length};
            }"""))
            counts = stats(api)
            for name in ("hits", "misses", "bypasses"):
                row[name] = counts[name] - old[name]
        else:
            video = page.locator("video[controls]").last
            target = video.get_attribute("data-od-poster") or video.get_attribute("poster")
            assert target
            url = urljoin(api.base, target).split("?")[0]
            row["data"] = url.startswith("data:")
            row["before"] = 0 if row["data"] else urls.count(url)
            video.scroll_into_view_if_needed()
            page.wait_for_timeout(650)
            row["after"] = 0 if row["data"] else urls.count(url)
        return row
    finally:
        ctx.close()


def pairs(browser, api, feature, width, out):
    tab = "images" if feature == "smart" else "videos"
    path = "/api/admin/settings/performance/v11/" + tab
    completed = 0
    for attempt in range(10):
        pair = []
        for enabled in ((False, True) if attempt % 2 == 0 else (True, False)):
            current = api.json("GET", path)
            api.update(path, {"change": current["settings"], "options": {feature: enabled}})
            clear(api)
            row = measure(browser, api, width, feature)
            row.update(enabled=enabled, attempt=attempt)
            pair.append(row)
        valid = all(row.get("misses", 1) == 1 and row.get("hits", 0) == 0 for row in pair)
        for row in pair:
            print(json.dumps(dict(row, valid=valid)), file=out, flush=True)
        if valid:
            completed += 1
            if completed == 5:
                break
    assert completed == 5
    print(browser.browser_type.name, feature, width, completed, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for key in ("binary", "package", "output"):
        parser.add_argument("--" + key, type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw, args.output.open("w") as out:
        with server(args.binary.resolve(), Path(tmp).resolve(), free_port(), True, updates_disabled=True) as (api, _):
            setup(api, secrets.token_hex(20) + "Aa1!")
            fixture(api, args.package, "performance.mp4")
            featured_post(api, args.package)
            activate(api, THEMES[0])
            home(api)
            for engine in (pw.chromium, pw.firefox, pw.webkit):
                browser = engine.launch(headless=True, **({"channel": "chrome"} if engine == pw.chromium else {}))
                for width in (1440, 390):
                    if engine == pw.chromium:
                        pairs(browser, api, "smart", width, out)
                    pairs(browser, api, "poster", width, out)
                browser.close()
