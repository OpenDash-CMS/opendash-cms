#!/usr/bin/env python3
"""Disposable Starter E2E and alternating release benchmark. Never opens the live site."""
from __future__ import annotations

import argparse
import concurrent.futures
import contextlib
import hashlib
import http.client
from http.cookiejar import DefaultCookiePolicy
import json
import math
import os
import pathlib
import random
import secrets
import subprocess
import tempfile
import time
from urllib.parse import urlsplit

from e2e_helpers import StdlibAPI, free_port, stop_server


@contextlib.contextmanager
def server(binary, site, port, enabled, *flags, public_origin=None, updates_disabled=False):
    base = f"http://127.0.0.1:{port}"
    env = {k: v for k, v in os.environ.items() if not k.startswith("OPENDASH_")}
    env.update(OPENDASH_SITE_ROOT=str(site), OPENDASH_DB_PATH=str(site / "database/opendash.sqlite"),
               OPENDASH_PORT=str(port), OPENDASH_PUBLIC_ORIGIN=public_origin or base, OPENDASH_FULL_PAGE_CACHE=str(int(enabled)))
    if updates_disabled:
        env["OPENDASH_UPDATES_DISABLED"] = "1"
    if "--dev" in flags:
        env.pop("OPENDASH_PUBLIC_ORIGIN")
    with (site / "server.log").open("ab") as log:
        proc = subprocess.Popen([str(binary), "--site", str(site), *flags], cwd=site, env=env, stdout=log, stderr=log)
        try:
            api = StdlibAPI(base)
            for _ in range(600):
                if proc.poll() is not None:
                    raise RuntimeError("Startup failed: " + (site / "server.log").read_text()[-450:])
                try:
                    api.json("GET", "/api/health")
                    break
                except OSError:
                    time.sleep(.1)
            else:
                raise TimeoutError("Could not start disposable site")
            yield api, proc
        finally:
            stop_server(proc)


def stats(api):
    return api.json("GET", "/api/admin/system/diagnostics")["full_page_cache"]


def clear(api):
    return api.json("POST", "/api/admin/system/cache-clear")["full_page_cache"]


def home(api, entry=None):
    api.update("/api/admin/settings/reading", {"homepage_page_id": entry, "posts_page_id": None})


def create(api, kind, slug, status="published", body=None):
    path = f"/api/admin/content-types/{kind}"
    schema = api.json("GET", path + "/entry-table")["schema_token"]
    locale = api.json("GET", "/api/admin/settings/public")["content_language"]
    return api.json("POST", path + "/entries/composite", {
        "expected_schema_token": schema, "title": "Article " + slug, "slug": slug, "locale": locale,
        "publication_status": status, "values": {"body": body or "<p>OpenDash " + slug + "</p>"}
    })["entry"]


def setup(api, password):
    api.json("POST", "/auth/setup", {"username": "admin", "password": password})
    api.login("admin", password)
    path = "/api/admin/settings/public"
    old = api.json("GET", path)
    api.update(path, dict(public_origin=api.base, content_language=old["content_language"], indexing_enabled=True))
    home(api)
    page = create(api, "page", "cache-page")
    for i in range(12):
        create(api, "post", f"cache-post-{i}")
    return page["id"]


def read(conn, path, headers=None, method="GET", code=200):
    start = time.perf_counter()
    conn.request(method, path, headers=headers or {})
    response = conn.getresponse()
    ms = (time.perf_counter() - start) * 1000
    data = response.read()
    if response.status != code:
        raise AssertionError((path, response.status, response.getheader("Location"), data[:100]))
    return data, {k.lower(): v for k, v in response.getheaders() if k.lower() not in ("date", "connection")}, ms


def smoke(api, page_id, enabled, check_admin=False):
    conn = http.client.HTTPConnection(urlsplit(api.base).netloc, timeout=30)
    signatures = []
    for path in ["/", "/cache-page", "/cache-post-0", "/"]:
        if len(signatures) == 3:
            home(api, page_id)
        before = clear(api)
        assert before["entries"] == before["payload_bytes"] == 0
        cold = read(conn, path)
        # A background commit while rendering legitimately rejects a candidate.
        # Verify every response, require a real hit and account for all attempts.
        for _ in range(4):
            warm = read(conn, path)
            assert cold[:2] == warm[:2], (path, cold[1], warm[1])
        assert b'id="od-admin-bar"' not in cold[0] and cold[1]["cache-control"] == "no-store"
        signatures.append(hashlib.sha256(cold[0]).hexdigest())
        after = stats(api)
        print("smoke", enabled, path, len(warm[0]), after, flush=True)
        assert after["enabled"] == enabled
        if enabled:
            assert after["hits"] > before["hits"] and after["misses"] > before["misses"]
            assert sum(after[k]-before[k] for k in ("hits", "misses", "bypasses")) == 5
            assert after["bypasses"]-before["bypasses"] == after["bypass_by_reason"]["dynamic"]-before["bypass_by_reason"]["dynamic"]
        else:
            assert not after["entries"]
    home(api)
    clear(api)
    read(conn, "/")
    before = stats(api)
    for header in [{"Cookie": "visitor=a"}, {"Cookie": "visitor=b"}, {"Authorization": "Bearer ignored"},
                   {"Cache-Control": "no-cache"}, {"Range": "bytes=0-9"}]:
        read(conn, "/", header)
    read(conn, "/", method="HEAD")
    read(conn, "/?page=1")
    read(conn, "/cache-missing", code=404)
    admin_html = api.json("GET", "/")
    assert b'id="od-admin-bar"' in admin_html
    after = stats(api)
    assert after["hits"] == before["hits"] and after["bypasses"] >= before["bypasses"] + 9
    assert sum(after["bypass_by_reason"].values()) == after["bypasses"]
    assert b'id="od-admin-bar"' not in read(conn, "/")[0]
    if enabled:
        draft = create(api, "post", "not-public", "draft")
        assert b"not-public" not in read(conn, "/")[0]
        read(conn, "/not-public", code=404)
        path = f'/api/admin/content-types/post/entries/{draft["id"]}/publication'
        api.json("POST", path, {"status": "published"}, headers={"If-Match": f'"v{draft["version"]}"'})
        assert b"not-public" in read(conn, "/")[0]
        read(conn, "/not-public")
        entry = api.json("GET", path.removesuffix("/publication"))
        api.json("POST", path, {"status": "draft"}, headers={"If-Match": f'"v{entry["version"]}"'})
        read(conn, "/not-public", code=404)
        assert b"not-public" not in read(conn, "/")[0]
        clear(api)
        read(conn, "/")
        mutations(api, conn)
        toggle = "/api/admin/commerce/toggle"
        api.json("POST", toggle, {"enabled": True})
        old = stats(api)
        read(conn, "/")
        read(conn, "/")
        new = stats(api)
        assert new["hits"] == old["hits"] and new["bypass_by_reason"]["commerce"] == old["bypass_by_reason"]["commerce"] + 2
        api.json("POST", toggle, {"enabled": False})
        for _ in range(5):
            assert b"Cache navigation" in read(conn, "/")[0]
        restored = stats(api)
        print("Commerce off", restored, flush=True)
        assert restored["entries"] > 0 and restored["hits"] > new["hits"]
        if check_admin:
            browser_check(api)
    conn.close()
    return signatures


def mutations(api, conn):
    menu = api.json("POST", "/api/admin/menus", {"menu_key": "cache_main", "title": "Cache navigation"})["menu"]
    api.json("PUT", f'/api/admin/menus/{menu["id"]}', {
        "title": menu["title"], "items": [{"client_key": "sample", "position": 0, "label": "Cache navigation",
        "target_kind": "external", "external_url": "https://example.org/article"}]
    }, headers={"If-Match": f'"v{menu["version"]}"'})
    read(conn, "/")
    assert b"Cache navigation" not in read(conn, "/")[0]
    api.update("/api/admin/menu-slots/opendash-starter", {"assignments": {"primary": menu["id"]}})
    assert b"Cache navigation" in read(conn, "/")[0]
    api.update("/api/themes/opendash-starter/options", {"values": {
        "contact_cta": {"url": "/cache-page", "label": "Updated contact label"}}})
    assert b"Updated contact label" in read(conn, "/")[0]
    page = create(api, "page", "studio-page", "draft")
    path = f'/api/admin/content-types/page/entries/{page["id"]}'
    builder = f'/api/admin/entries/page/{page["id"]}/builder'
    for step in ("initial", "updated"):
        text = {"id": "copy", "block_id": "core/text", "props": {"content": f"<p>Studio {step}</p>"}}
        column = {"id": "col", "block_id": "core/column", "children": [text]}
        row = {"id": "row", "block_id": "core/row", "props": {"columns": 1, "gap": 0}, "children": [column]}
        doc = {"schema_version": 1, "blocks": [{"id": "section", "block_id": "core/section", "children": [row]}]}
        current = api.json("GET", path)
        api.json("PUT", builder, doc, headers={"If-Match": f'"v{current["version"]}"'})
        if step == "initial":
            current = api.json("GET", path)
            api.json("POST", path + "/publication", {"status": "published"},
                     headers={"If-Match": f'"v{current["version"]}"'})
            home(api, page["id"])
        assert f"Studio {step}".encode() in read(conn, "/")[0]
        read(conn, "/")
    home(api)


def verify_public_routes(api):
    conn = http.client.HTTPConnection(urlsplit(api.base).netloc, timeout=30)
    for _ in range(3):
        read(conn, "/")
    assert stats(api)["hits"]
    api.update("/api/admin/seo/home", dict(title="Updated SEO title", description=None,
                                          og_image_id=None, canonical_url=None, noindex=False))
    assert b"Updated SEO title" in read(conn, "/")[0]
    api.json("POST", "/api/admin/redirects", dict(source_path="/cache-link", target_url="/cache-page",
                                                 status_code=301, enabled=True, note=""))
    assert read(conn, "/cache-link", code=301)[1]["location"].endswith("/cache-page")
    print("SEO redirect PASS")
    loc = "/api/admin/locales"

    def tag():
        return {"If-Match": next(v for k, v in api.request("GET", loc)[1].items() if k.lower() == "etag")}

    api.json("PUT", loc + "/multilingual", {"enabled": True}, headers=tag())
    api.json("POST", loc, {"code": "en", "label": "English"}, headers=tag())
    post_path = "/api/admin/content-types/post"
    schema = api.json("GET", post_path + "/entry-table")["schema_token"]
    api.json("POST", post_path + "/entries/composite", dict(
        expected_schema_token=schema, title="English only", slug="my-post", locale="en",
        publication_status="published", values={"body": "<p>English article</p>"}))
    clear(api)
    for _ in range(4):
        assert b"English article" in read(conn, "/en/my-post")[0]
        assert b"English article" not in read(conn, "/cache-post-0")[0]
    assert stats(api)["entries"] >= 2
    print("Locale isolation PASS", stats(api))
    for theme in ["opendash-storefront", "opendash-starter"]:
        selection = api.json("GET", "/api/admin/themes")["active"]["selection_version"]
        api.json("PUT", "/api/admin/themes/active", {"theme_id": theme},
                 headers={"If-Match": f'"theme-selection-{selection}"'})
        old = stats(api)
        for _ in range(4):
            read(conn, "/")
        new = stats(api)
        if theme == "opendash-storefront":
            assert new["hits"] == old["hits"] and new["entries"] == 0
        else:
            assert new["hits"] > old["hits"]
    print("Theme switch PASS")
    conn.close()


def verify_tunnel(binary, site, port, password):
    """Reproduce the Panel topology using only local connections."""
    site.mkdir()
    public = "https://cache.example.org"
    with server(binary, site, port, True, public_origin=public) as (api, _):
        # Model the TLS terminator for this throwaway admin session only.
        assert api.base == f"http://127.0.0.1:{port}"
        jar = next(h.cookiejar for h in api.opener.handlers if hasattr(h, "cookiejar"))
        jar.set_policy(DefaultCookiePolicy(secure_protocols=("https", "http"),
                                           allowed_domains=("127.0.0.1",)))
        setup(api, password)
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=30)
        try:
            host = {"Host": urlsplit(public).netloc}
            before = clear(api)
            # setup() initially stores the local URL, which must not match.
            read(conn, "/", host)
            assert stats(api)["bypass_by_reason"]["origin"] == before["bypass_by_reason"]["origin"] + 1
            path = "/api/admin/settings/public"
            old = api.json("GET", path)
            api.update(path, dict(public_origin=public, content_language=old["content_language"],
                                  indexing_enabled=True))
            for route in ("/", "/cache-page", "/cache-post-0"):
                before = clear(api)
                cold = read(conn, route, host)
                for _ in range(4):
                    assert read(conn, route, host)[:2] == cold[:2]
                after = stats(api)
                assert after["misses"] > before["misses"] and after["hits"] > before["hits"], after
            read(conn, "/", {"X-Forwarded-Host": host["Host"], "X-Forwarded-Proto": "https"})
            assert stats(api)["bypass_by_reason"]["origin"] == after["bypass_by_reason"]["origin"] + 1
            print("Trusted HTTPS origin behind loopback PASS")
        finally:
            conn.close()


def browser_check(api):
    from playwright.sync_api import sync_playwright
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="chrome", headless=True)
        try:
            ctx = browser.new_context()
            cookies = next(h.cookiejar for h in api.opener.handlers if hasattr(h, "cookiejar"))
            ctx.add_cookies([dict(name=c.name, value=c.value, url=api.base) for c in cookies])
            page = ctx.new_page()
            page.goto(api.base + "/admin/#/settings/performance")
            for width in (1280, 390):
                page.set_viewport_size(dict(width=width, height=860))
                page.get_by_test_id("full-page-cache").wait_for()
                assert page.evaluate("document.documentElement.scrollWidth <= innerWidth + 1")
            with page.expect_response("**/api/admin/system/cache-clear") as response:
                page.get_by_test_id("system-cache-clear").click()
                page.get_by_role("button", name="Confirm", exact=True).click()
            assert response.value.ok and stats(api)["entries"] == 0
        finally:
            browser.close()


def resources(proc):
    raw = subprocess.check_output(["ps", "-p", str(proc.pid), "-o", "time=,rss="], text=True)
    cpu, rss = raw.split()
    seconds = 0
    for component in cpu.split(":"):
        seconds = seconds * 60 + float(component)
    return seconds, int(rss) / 1024


def measure(api, proc, enabled, workers, seconds, run, scenario):
    pages = ["/", "/cache-page"] + [f"/cache-post-{i}" for i in range(12)]
    conn = http.client.HTTPConnection(urlsplit(api.base).netloc, timeout=30)
    for path in pages if scenario == "mixed" else ["/"]:
        read(conn, path)
    conn.close()
    before = stats(api)
    first_cpu, rss = resources(proc)
    start = time.perf_counter()
    end = start + seconds

    def worker(i):
        conn = http.client.HTTPConnection(urlsplit(api.base).netloc, timeout=30)
        samples = []
        rng = random.Random(i)
        next_write = start + 1
        try:
            while time.perf_counter() < end:
                path = "/"
                headers = {}
                if scenario == "bypass":
                    headers["Cookie"] = "visitor=test"
                if scenario == "mixed":
                    path = rng.choice(pages)
                    choice = rng.randrange(5)
                    if choice == 0:
                        headers["Cookie"] = "visitor=test"
                    if choice == 1:
                        path = "/?page=1"
                    if i == 0 and time.perf_counter() > next_write:
                        old = api.json("GET", "/api/admin/settings/general")
                        api.update("/api/admin/settings/general", dict(site_title=old["site_title"],
                                   tagline=f"Benchmark {len(samples)}", timezone=old["timezone"]))
                        next_write += 1
                samples.append(read(conn, path, headers)[2])
            return samples
        finally:
            conn.close()

    with concurrent.futures.ThreadPoolExecutor(workers) as pool:
        samples = sorted(x for values in pool.map(worker, range(workers)) for x in values)
    elapsed = time.perf_counter() - start
    cpu, final_rss = resources(proc)
    after = stats(api)
    n = len(samples)
    result = dict(run=run, enabled=enabled, concurrency=workers, scenario=scenario,
                  requests=n, seconds=round(elapsed, 2), rps=round(n/elapsed, 2),
                  cpu_seconds=round(cpu-first_cpu, 2), rss_mib=round(max(rss, final_rss), 1),
                  **{k: after[k]-before[k] for k in ("hits", "misses", "bypasses")},
                  **{f"p{p}_ms": round(samples[math.ceil(n*p/100)-1], 3) for p in (50, 95)})
    print(json.dumps(result), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=pathlib.Path)
    parser.add_argument("--browser", action="store_true")
    parser.add_argument("--benchmark", action="store_true")
    parser.add_argument("--seconds", type=int, default=60)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    password = secrets.token_hex(16) + "aA!"
    with tempfile.TemporaryDirectory(prefix="opendash-fpc-") as root:
        port = free_port()
        site = pathlib.Path(root).resolve()
        with server(binary, site, port, False) as (api, _):
            page_id = setup(api, password)
            baseline = smoke(api, page_id, False)
        with server(binary, site, port, True) as (api, _):
            api.login("admin", password)
            assert baseline == smoke(api, page_id, True, args.browser)
        # Keep locale, SEO and theme switching on a separate database to preserve the workload.
        secondary = site / "route-checks"
        secondary.mkdir()
        with server(binary, secondary, port, True) as (api, _):
            setup(api, password)
            verify_public_routes(api)
        verify_tunnel(binary, site / "tunnel", port, password)
        print("E2E PASS", flush=True)
        if args.benchmark:
            for run in range(1, args.rounds + 1):
                for enabled in (False, True):
                    with server(binary, site, port, enabled) as (api, proc):
                        api.login("admin", password)
                        for workers in (1, 16):
                            for scenario in ("warm", "bypass", "mixed"):
                                measure(api, proc, enabled, workers, args.seconds, run, scenario)


if __name__ == "__main__":
    main()
