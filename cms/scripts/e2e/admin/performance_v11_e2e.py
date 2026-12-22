"""Performance V1.1 on a disposable site and isolated browser profiles."""
import argparse
import re
import secrets
import sys
import tempfile
import time
from pathlib import Path
from urllib.request import urlopen

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from _env import setup_paths

setup_paths()
from playwright.sync_api import expect, sync_playwright
from e2e_helpers import admin_login, free_port, set_cms_locale
from full_page_cache_benchmark import server, setup, stats, clear, create
from media_performance_benchmark import fixture, activate, THEMES
from performance_v11_benchmark import configure

P = "/api/admin/settings/performance"


def wait_job(api, previous=None):
    for _ in range(80):
        result = api.json("GET", P + "/warm")
        if result["state"] == "done" and result["id"] != previous:
            return result
        time.sleep(.2)
    raise AssertionError(result)


def validate_cache(api):
    # Initial sitemap generation shares the SQLite observer.
    time.sleep(2)
    clear(api)
    before = stats(api)
    api.json("POST", P + "/warm", {}, expected=(202,))
    job = wait_job(api)
    print("manual", job, flush=True)
    assert job["results"][0]["outcome"] == "created"
    status = api.json("GET", P + "/guest-status?path=/")
    assert status["state"] == "cached", status
    for key in ("hits", "misses", "bypasses"):
        assert stats(api)[key] == before[key]
    html = urlopen(api.base + "/").read()
    assert b"od-admin-bar" not in html and stats(api)["hits"] > before["hits"]
    path = P + "/v11/cache"
    api.update(path, {"change": {"ttl_seconds": 60, "max_mib": 32},
                      "options": {"warm": True, "scope": "home_updated"}})
    draft = create(api, "post", "warm-target", "draft")
    time.sleep(.8)
    assert api.json("GET", P + "/warm")["id"] == job["id"]
    key = "/api/admin/content-types/post/entries/" + str(draft["id"])
    api.json("POST", key + "/publication", {"status": "published"},
             headers={"If-Match": '"v%d"' % draft["version"]})
    auto = wait_job(api, job["id"])
    print("auto", auto, flush=True)
    assert auto["total"] == 2 and all(r["outcome"] == "created" for r in auto["results"])
    api.update(path, {"change": {"ttl_seconds": 60, "max_mib": 32},
                      "options": {"warm": False, "scope": "home"}})
    print("PASS anonymous HIT, counters, draft, publish", flush=True)


def inventory_edges(page, base):
    # Keep the reader, parser and UI real. Only the HTML and metadata are synthetic.
    paths = [f"/uploads/sample{i}.jpg" for i in range(3)]
    html = ''.join(f'<img loading="lazy" src="{paths[i % 3]}">' for i in range(99))
    html += '<video src="/uploads/clip.mp4" poster="/uploads/end.jpg"></video>'
    html += '<script>window.executed = true</script>'
    info = {path: dict(bytes=299999+i, filename=f"sample{i}.jpg", mime="image/jpeg",
                       width=10, height=10) for i, path in enumerate(paths)}
    info[paths[2]]["variant"] = dict(bytes=17476, width=768, height=448, format="webp")
    def inspect(name):
        page.get_by_label("Page URL", exact=True).fill(base + "/" + name)
        page.get_by_role("button", name="Analyze page").press("Enter")
    url = base + P + "/media-info"
    page.route(base + "/inventory", lambda route: route.fulfill(content_type="text/html", body=html))
    page.route(url, lambda route: route.fulfill(json=info))
    downloads = []
    page.on("request", lambda r: downloads.append(r.url) if "/uploads/sample" in r.url else None)
    page.route("**/guest-status?*", lambda route: route.fulfill(status=503, json={}), times=1)
    inspect("inventory")
    expect(page.locator("h3").filter(has_text="100/101")).to_be_visible()
    page.get_by_role("button", name="View files").click()
    expect(page.locator("details").filter(has_text="sample2.jpg")).to_have_count(33)
    expect(page.locator("details").filter(has_text=re.compile(r"sample[01].jpg"))).to_have_count(0)
    expect(page.get_by_test_id("guest-snapshot")).to_contain_text("Unavailable")
    assert not downloads, downloads
    expect(page.get_by_text("WEBP · 768 px").first).to_be_visible()
    page.get_by_label("Filter media").select_option("unknown")
    expect(page.locator("details").filter(has_text="clip.mp4")).to_have_count(1)
    assert not page.evaluate("window.executed")
    assert not downloads, downloads
    page.unroute(url)
    page.route(url, lambda route: route.fulfill(status=503, json={}))
    inspect("inventory")
    expect(page.get_by_text("Media details unavailable.", exact=True)).to_be_visible()
    page.unroute(url)
    page.route(base + "/oversize", lambda route: route.fulfill(content_type="text/html", body="x"*2097153))
    page.route(base + "/redirect", lambda route: route.fulfill(status=302, headers={"Location": base+"/inventory"}))
    for name in ("oversize", "redirect"):
        inspect(name)
        expect(page.get_by_text("Could not read this page.", exact=False)).to_be_visible()
    print("PASS keyboard, 100/101, 300 KB boundaries, inert script, metadata failure, 2 MiB cap, redirect")


def cache_states(page, base):
    url = base + P + "/v11/cache"
    snapshot = page.request.get(url).json()
    assert snapshot["settings"]["enabled"]
    runtime = snapshot["runtime"]
    for state, reason, label in [
        ("inactive", "unsupported_theme", "original OpenDash Starter"),
        ("inactive", "extension", "Check extension compatibility"),
        ("inactive", "commerce", "Leave caching off"),
        ("warming_up", None, "first eligible guest"),
        ("limited", "capacity", "exceeded cache limits"),
    ]:
        view = dict(snapshot, runtime=dict(runtime, state=state, eligible_hits=0,
                    eligible_misses=0, reasons=[reason] if reason else []))
        page.route(url, lambda route: route.fulfill(json=view), times=1)
        page.get_by_role("button", name="Refresh", exact=True).first.click()
        expect(page.get_by_test_id("performance")).to_contain_text(label)
        if state == "inactive":
            expect(page.get_by_role("button", name="Warm now")).to_be_disabled()
    page.get_by_role("button", name="Open Diagnostics").click()
    expect(page.locator("#perf-diagnostics")).to_have_attribute("aria-selected", "true")
    print("PASS runtime state, blocked warmup and Check page", flush=True)


def admin(browser, api, password):
    ctx = browser.new_context()
    base = api.base + P
    assert ctx.request.get(base + "/warm").status == 401
    csrf = admin_login(ctx, api.base, "admin", password, cms_locale="en")
    headers = {"Origin": api.base, "X-CSRF-Token": csrf}
    assert ctx.request.post(base + "/warm", data={}, headers={"Origin": api.base}).status == 403
    assert ctx.request.post(base + "/media-info", data={"paths": ["https://example.org/a.png"]}, headers=headers).status == 400
    assert ctx.request.get(base + "/guest-status?path=%2Fadmin").status == 400
    images = base + "/v11/images"
    read = ctx.request.get(images)
    assert read.status == 200 and read.headers["cache-control"] == "private, no-store"
    update = {"change": read.json()["settings"], "options": {"smart": False}}
    assert ctx.request.put(images, data=update, headers=headers).status == 428
    tag = {"If-Match": read.headers["etag"]}
    saved = ctx.request.put(images, data=update, headers=headers | tag)
    assert saved.status == 200 and saved.json()["option_revision"] == 1
    assert ctx.request.put(images, data=update, headers=headers | tag).status == 412
    update["options"]["smart"] = True
    assert ctx.request.put(images, data=update, headers=headers | {"If-Match": saved.headers["etag"]}).ok
    print("PASS auth, CSRF, path, metadata guard, stale option revision", flush=True)
    page = ctx.new_page()
    page.set_default_timeout(15000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    for lang in ("en", "vi"):
        set_cms_locale(ctx, api.base, csrf, lang)
        for width in (1440, 390, 320):
            page.set_viewport_size({"width": width, "height": 900 if width == 1440 else 844})
            for tab in ("images", "videos", "cache", "diagnostics"):
                page.goto(f"{api.base}/admin/?locale={lang}#/settings/performance?tab={tab}", wait_until="networkidle")
                expect(page.locator("#perf-" + tab)).to_have_attribute("aria-selected", "true")
                if lang == "en":
                    if tab == "images":
                        expect(page.get_by_role("switch", name="Smart image priority")).to_be_checked()
                    elif tab == "videos":
                        expect(page.get_by_role("switch", name="Defer video posters")).to_be_checked()
                    elif tab == "cache":
                        expect(page.get_by_role("button", name="Warm now")).to_be_enabled()
                        if width == 1440:
                            cache_states(page, api.base)
                    else:
                        page.get_by_label("Page URL", exact=True).fill(api.base + "/media-case")
                        page.get_by_role("button", name="Analyze page").click()
                        expect(page.get_by_role("heading", name="Media inventory")).to_be_visible()
                        page.get_by_label("Filter media").select_option("video")
                        expect(page.locator("details").filter(has_text="bench.mp4").first).to_be_visible()
                        page.get_by_label("Filter media").select_option("all")
                        page.locator("details").filter(has_text="bench0.jpg").first.locator("summary").click()
                        if width == 1440:
                            launch = page.get_by_role("button", name="Open Studio").first
                            expect(launch).to_be_visible()
                            with page.expect_response("**/studio-target") as resolved:
                                launch.click()
                            assert resolved.value.ok, resolved.value.text()
                            expect(page).to_have_url(re.compile(r"#/studio/entry/page/[0-9]+"))
                            expect(page.get_by_role("combobox", name="Image priority").first).to_be_visible(timeout=20000)
                            page.goto(f"{api.base}/admin/?locale=en#/settings/performance?tab=diagnostics", wait_until="networkidle")
                assert page.evaluate("document.documentElement.scrollWidth <= innerWidth+1"), (lang, width, tab)
            print("PASS", lang, width, flush=True)
    set_cms_locale(ctx, api.base, csrf, "en")
    page.goto(api.base + "/media-case")
    bar = page.locator("[data-od-cache]")
    bar.locator("summary").click()
    expect(bar.locator("[role=status]")).not_to_have_text("…")
    epoch = api.json("GET", "/api/admin/system/diagnostics")["cache_epoch"]
    bar.locator("[data-clear]").click()
    page.get_by_role("button", name="Cancel", exact=True).click()
    assert api.json("GET", "/api/admin/system/diagnostics")["cache_epoch"] == epoch
    page.goto(api.base + "/media-case")
    bar.locator("summary").click()
    bar.locator("[data-check]").click()
    expect(page.get_by_role("heading", name="Media inventory")).to_be_visible()
    expect(page.get_by_label("Page URL", exact=True)).to_have_value(api.base + "/media-case")
    inventory_edges(page, api.base)
    assert not errors, errors
    ctx.close()


def posters(browser, api):
    for case in ("near", "no-js", "no-observer", "early", "broken"):
        ctx = browser.new_context(java_script_enabled=case != "no-js")
        try:
            page = ctx.new_page()
            if case == "no-observer":
                page.add_init_script("delete window.IntersectionObserver")
            page.route("https://**/*", lambda r: r.abort())
            requests = []
            page.on("request", lambda r: requests.append(r.url.split("?")[0]))
            page.goto(api.base + "/media-case", wait_until="domcontentloaded")
            video = page.locator("video[controls]").last
            assert video.get_attribute("src")
            if case == "no-js":
                assert page.locator("noscript a[href*='uploads']").count()
            elif case == "no-observer":
                expect(video).to_have_attribute("poster", re.compile(".+"))
            else:
                poster = video.get_attribute("data-od-poster")
                assert poster, video.evaluate("e=>e.outerHTML")
                target = api.base + poster.split("?")[0]
                assert target not in requests
                if case in ("near", "broken"):
                    page.evaluate("window.__odBlocksInit()")
                    if case == "broken":
                        page.route(target + "*", lambda r: r.fulfill(status=404))
                    video.scroll_into_view_if_needed()
                    expect(video).to_have_attribute("poster", poster)
                    page.wait_for_timeout(1200)
                    assert requests.count(target) == 1, (target, requests.count(target))
                    if case == "broken":
                        video.evaluate("v=>{v.muted=true; v.play().catch(()=>{})}")
                        page.wait_for_function("()=>document.querySelector('video[controls]').currentTime>0", timeout=10000)
                else:
                    # Start playback before intersection. Native lazy loading may
                    # wait for visibility before resolving the playback promise.
                    video.evaluate("v=>{v.muted=true; v.play().catch(()=>{})}")
                    video.scroll_into_view_if_needed()
                    page.wait_for_function("()=>document.querySelector('video[controls]').currentTime>0", timeout=10000)
                    page.wait_for_timeout(400)
                    assert target not in requests
            print("PASS poster", browser.browser_type.name, case, flush=True)
        finally:
            ctx.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--package", type=Path, required=True)
    parser.add_argument("--only", choices=["admin", "cache", "poster"])
    args = parser.parse_args()
    password = secrets.token_hex(16) + "Aa1!"
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        with server(args.binary.resolve(), Path(tmp).resolve(), free_port(), True, updates_disabled=True) as (api, _):
            setup(api, password)
            if args.only in (None, "cache"):
                validate_cache(api)
            if args.only != "cache":
                fixture(api, args.package, "performance.mp4")
                if args.only != "poster":
                    for theme in THEMES[1:]:
                        activate(api, theme)
                        snap = api.json("GET", P + "/guest-status?path=/")
                        assert snap["reason"] == "extension" and snap["detail"] == "unsupported_theme", snap
                activate(api, THEMES[0])
                configure(api)
                for engine in (pw.chromium, pw.firefox, pw.webkit):
                    if args.only == "admin" and engine != pw.chromium:
                        continue
                    browser = engine.launch(headless=True, **({"channel":"chrome"} if engine == pw.chromium else {}))
                    if args.only in (None, "admin") and engine == pw.chromium:
                        admin(browser, api, password)
                    if args.only in (None, "poster"):
                        posters(browser, api)
                    browser.close()
