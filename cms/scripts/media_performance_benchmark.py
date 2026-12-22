"""Compare identical disposable sites under Chrome. No external player traffic."""

import argparse
import json
import secrets
import tempfile
import zipfile
from pathlib import Path
from urllib.request import urlopen
from playwright.sync_api import sync_playwright
from full_page_cache_benchmark import (
    server,
    setup,
    create,
    stats,
    free_port,
    clear,
)


def activate(api, theme):
    version = api.json("GET", "/api/admin/themes")["active"]["selection_version"]
    api.json(
        "PUT",
        "/api/admin/themes/active",
        {"theme_id": theme},
        headers={"If-Match": f'"theme-selection-{version}"'},
    )


def fixture(api, package, clip="video-avc-aac.mp4"):
    api.json(
        "POST",
        "/api/admin/themes",
        package.read_bytes(),
        content_type="application/zip",
    )

    def upload(name, data, mime):
        return api.json(
            "POST",
            "/api/admin/media" + ("/video" if mime == "video/mp4" else ""),
            data,
            headers={"X-File-Name": name},
            content_type=mime,
        )["id"]

    with zipfile.ZipFile(package) as z:
        files = sorted(
            (f for f in z.namelist() if f.endswith(".jpg")),
            key=lambda f: -z.getinfo(f).file_size,
        )
        ids = [
            upload(f"bench{i}.jpg", z.read(f), "image/jpeg")
            for i, f in enumerate(files[:9])
        ]
    video = upload(
        "bench.mp4",
        (
            Path(__file__).resolve().parents[1] / "fixtures/m7" / clip
        ).read_bytes(),
        "video/mp4",
    )

    def block(kind, id, children=None, **props):
        return dict(
            id="bench-" + id,
            block_id="core/" + kind,
            props=props,
            children=children or [],
        )

    def section(i, children, **kw):
        return block(
            "section",
            f"s{i}",
            [
                block(
                    "row",
                    f"r{i}",
                    [block("column", f"c{i}", children)],
                    columns=1,
                    gap=0,
                )
            ],
            **kw,
        )

    def image(i):
        return block("image", f"img{i}", image=ids[i], alt=f"Bench {i}")

    top = section(
        1,
        [
            image(0),
            block("embed", "player", url="https://player.vimeo.com/video/123456789"),
        ]
        + [block("spacer", f"pad{i}", height=240) for i in range(20)],
    )
    far = section(
        2,
        [
            block("gallery", "gallery", images=ids[1:6]),
            block(
                "slider",
                "slider",
                [block("slide", f"slide{i}", [image(i)]) for i in (6, 7)],
            ),
            block("video", "movie", video=video, controls=True, poster=ids[8]),
        ],
        bg_video=video,
    )
    page = create(api, "page", "media-case", "draft")
    path = f"/api/admin/content-types/page/entries/{page['id']}"
    builder = f"/api/admin/entries/page/{page['id']}/builder"
    doc = dict(schema_version=1, blocks=[top, far])

    def version():
        return {"If-Match": '"v%d"' % api.json("GET", path)["version"]}

    api.json("PUT", builder, doc, headers=version())
    api.json("POST", path + "/publication", {"status": "published"}, headers=version())
    return page["id"]


THEMES = ["opendash-starter", "opendash-storefront", "gom-lang-moc"]
OBSERVE = """
window.metrics={cls:0,lcp:0};
let start=-1,last=-1,total=0;
new PerformanceObserver(list=>{for(const e of list.getEntries()){
 if(e.hadRecentInput)continue;
 if(start<0||e.startTime-last>1000||e.startTime-start>5000){start=e.startTime;total=0}
 last=e.startTime;total+=e.value;metrics.cls=Math.max(metrics.cls,total)
}}).observe({type:'layout-shift',buffered:true});
new PerformanceObserver(list=>{for(const e of list.getEntries()){metrics.lcp=e.startTime;metrics.element=e.element?.tagName||null}}).observe({type:'largest-contentful-paint',buffered:true})
"""


def sample(browser, api, width, run, path="/media-case", settle_ms=5000):
    import base64

    ctx = browser.new_context(
        viewport=dict(width=width, height=844 if width == 390 else 900),
        is_mobile=width == 390,
    )
    try:
        page = ctx.new_page()
        page.add_init_script(OBSERVE)
        session = ctx.new_cdp_session(page)
        session.send("Network.enable")
        session.send("Performance.enable")
        session.send(
            "Network.emulateNetworkConditions",
            dict(
                offline=False,
                latency=80,
                downloadThroughput=1250000,
                uploadThroughput=1250000,
            ),
        )
        session.send("Emulation.setCPUThrottlingRate", dict(rate=4))
        # Deterministic stand-in, no contact with Vimeo.
        session.send("Fetch.enable", dict(patterns=[{"urlPattern": "https://*"}]))

        def stub(e):
            session.send(
                "Fetch.fulfillRequest",
                dict(
                    requestId=e["requestId"],
                    responseCode=200,
                    responseHeaders=[dict(name="Content-Type", value="text/html")],
                    body=base64.b64encode(b"<p>Player</p>").decode(),
                ),
            )

        session.on("Fetch.requestPaused", stub)
        sizes = {}
        urls = []

        def finished(e):
            sizes[e["requestId"]] = e["encodedDataLength"]

        session.on("Network.loadingFinished", finished)
        session.on(
            "Network.requestWillBeSent", lambda e: urls.append(e["request"]["url"])
        )
        old = stats(api)
        response = page.goto(api.base + path, wait_until="commit")
        assert response.status == 200
        page.wait_for_timeout(max(0, settle_ms - page.evaluate("performance.now()")))
        result = page.evaluate("""()=>({...metrics,ttfb:performance.getEntriesByType('navigation')[0].responseStart,
        high:document.querySelectorAll('img[fetchpriority="high"]').length,
        deferredPoster:document.querySelectorAll('video[data-od-poster]').length,
        hero:document.querySelector('img[alt="Bench 0"]')?.getAttribute('loading'),players:document.querySelectorAll('[data-od-player]').length,
        videos:document.querySelectorAll('video').length,bg:!!document.querySelector('video[data-od-bg-policy][src]')})""")
        result.update(
            http=response.status,
            cpu=next(m["value"] for m in session.send("Performance.getMetrics")["metrics"] if m["name"]=="TaskDuration"),
            run=run,
            width=width,
            encoded=sum(sizes.values()),
            requests=len(urls),
            external=sum(u.startswith("https:") for u in urls),
            html=len(response.body()),
        )
        new = stats(api)
        result.update({k: new[k] - old[k] for k in ("hits", "misses", "bypasses")})
        result["reasons"] = {
            k: v - old["bypass_by_reason"].get(k, 0)
            for k, v in new["bypass_by_reason"].items()
            if v > old["bypass_by_reason"].get(k, 0)
        }
        if run == 0 and result["players"]:
            page.locator("[data-od-player]").first.click(timeout=5000)
            page.wait_for_selector(
                'iframe[src*="vimeo"]', state="attached", timeout=5000
            )
            page.locator("video[controls]").last.scroll_into_view_if_needed(
                timeout=5000
            )
            page.wait_for_timeout(800)
            result["scroll"] = page.evaluate(
                """()=>({background:!!document.querySelector('video[data-od-bg-policy][src]'),preload:document.querySelector('video[controls]').preload})"""
            )
        return result
    finally:
        ctx.close()


def measure(browser, api, version, on, out, smoke=False):
    for theme in THEMES:
        activate(api, theme)
        for width in (1440, 390):
            for run in range(0 if smoke else -1, 1 if smoke else 7):
                clear(api)
                row = sample(browser, api, width, run)
                row.update(theme=theme, version=version, enabled=on)
                if run >= 0:
                    print(json.dumps(row), file=out, flush=True)
                if run == 0:
                    print(row, flush=True)


def check_invalidation(api, package):
    """Use an eligible Starter post, separate from the mixed-content benchmark."""
    activate(api, "opendash-starter")
    with zipfile.ZipFile(package) as z:
        data = z.read("assets/alt.jpg")
    media = api.json(
        "POST",
        "/api/admin/media",
        data,
        headers={"X-File-Name": "cover.jpg"},
        content_type="image/jpeg",
    )
    path = "/api/admin/content-types/post"
    token = api.json("GET", path + "/entry-table")["schema_token"]
    slug = "media-cover-" + secrets.token_hex(4)
    locale = api.json("GET", "/api/admin/settings/public")["content_language"]
    api.json(
        "POST",
        path + "/entries/composite",
        {
            "expected_schema_token": token,
            "title": "Cover",
            "slug": slug,
            "locale": locale,
            "publication_status": "published",
            "values": {"featured_image": media["id"], "body": "<p>Article</p>"},
        },
    )
    url = api.base + "/" + slug
    key = "/api/admin/settings/performance/media/images"
    urlopen(url).read()  # Warm route resolution after publishing the fixture.
    clear(api)

    def pair():
        start = stats(api)
        first = urlopen(url).read()
        middle = stats(api)
        second = urlopen(url).read()
        end = stats(api)
        assert (
            first == second
            and middle["misses"] > start["misses"]
            and end["hits"] > middle["hits"]
        ), (start, middle, end)
        return first

    before = pair()
    original = api.json("GET", key)["settings"]
    try:
        api.update(key, dict(original, responsive=False))
        after = pair()
        assert b"srcset=" in before and b"srcset=" not in after, (
            before.count(b"srcset="),
            after.count(b"srcset="),
        )
    finally:
        api.update(key, original)
    print("PASS Starter MISS HIT save MISS HIT", flush=True)


def check_guards(browser, api):
    url = api.base + "/media-case"
    key = "/api/admin/settings/performance/media/videos"
    original = api.json("GET", key)["settings"]
    try:
        api.update(key, dict(original, mobile=True))
        for mode in ["mobile", "reduced", "no-js", "no-observer"]:
            ctx = browser.new_context(
                viewport={"width": 390 if mode == "mobile" else 1440, "height": 844},
                java_script_enabled=mode != "no-js",
                reduced_motion="reduce" if mode == "reduced" else "no-preference",
            )
            try:
                page = ctx.new_page()
                page.route("https://**", lambda r: r.abort())
                if mode == "no-observer":
                    page.add_init_script("window.IntersectionObserver=undefined")
                page.goto(url, wait_until="networkidle")
                clip = page.locator("video[controls]").first
                assert clip.get_attribute("loading") == "lazy" and clip.get_attribute(
                    "poster"
                )
                assert clip.get_attribute("src")
                clip.scroll_into_view_if_needed()
                page.wait_for_timeout(700)
                bg = page.locator("video[data-od-bg-policy]").first
                assert not bg.get_attribute("src"), mode
                if mode == "no-js":
                    assert page.locator('noscript a[href*="vimeo"]').count()
                if mode == "mobile":
                    page.set_viewport_size({"width": 1100, "height": 844})
                    bg.scroll_into_view_if_needed()
                    page.wait_for_selector(
                        "video[data-od-bg-policy][src]", state="attached", timeout=5000
                    )
                    page.set_viewport_size({"width": 390, "height": 844})
                    page.wait_for_selector(
                        "video[data-od-bg-policy][src]", state="detached", timeout=5000
                    )
                print("PASS", mode, flush=True)
            finally:
                ctx.close()
    finally:
        api.update(key, original)


def main():
    parser = argparse.ArgumentParser()
    for key in ("before", "after", "package", "output"):
        parser.add_argument("--" + key, type=Path, required=True)
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    password = secrets.token_hex(20) + "Aa1!"
    port = free_port()
    with (
        tempfile.TemporaryDirectory() as tmp,
        sync_playwright() as pw,
        args.output.open("w") as out,
    ):
        site = Path(tmp).resolve()
        with server(
            args.before.resolve(), site, port, False, updates_disabled=True
        ) as (api, _):
            setup(api, password)
            fixture(api, args.package)
        browser = pw.chromium.launch(channel="chrome", headless=True)
        for on in (False, True):
            for version in ("before", "after") if not on else ("after", "before"):
                with server(
                    getattr(args, version).resolve(),
                    site,
                    port,
                    on,
                    updates_disabled=True,
                ) as (api, _):
                    api.login("admin", password)
                    measure(browser, api, version, on, out, args.smoke)
        with server(args.after.resolve(), site, port, True, updates_disabled=True) as (
            api,
            _,
        ):
            api.login("admin", password)
            check_invalidation(api, args.package)
            check_guards(browser, api)
        browser.close()


if __name__ == "__main__":
    main()
