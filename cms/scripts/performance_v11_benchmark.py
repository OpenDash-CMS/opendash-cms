"""Compare V1.1 and V1.1.1 with identical public pages. Never uses a live site."""
import argparse
import json
import secrets
import tempfile
from pathlib import Path
import zipfile

from playwright.sync_api import sync_playwright
from full_page_cache_benchmark import clear, free_port, home, server, setup
from media_performance_benchmark import activate, fixture, sample, THEMES


def featured_post(api, package):
    with zipfile.ZipFile(package) as archive:
        data = archive.read("assets/alt.jpg")
    image = api.json("POST", "/api/admin/media", data,
                     headers={"X-File-Name": "home-cover.jpg"}, content_type="image/jpeg")
    root = "/api/admin/content-types/post"
    api.json("POST", root + "/entries/composite", {
        "expected_schema_token": api.json("GET", root + "/entry-table")["schema_token"],
        "title": "Featured cover", "slug": "featured-cover", "publication_status": "published",
        "locale": api.json("GET", "/api/admin/settings/public")["content_language"],
        "values": {"featured_image": image["id"], "body": "<p>Featured</p>"},
    })


def configure(api):
    path = "/api/admin/settings/performance/v11/videos"
    current = api.json("GET", path)
    api.update(path, {"change": current["settings"], "options": {"poster": True}})


def measure(browser, api, version, out, runs, page_id):
    for theme in THEMES:
        activate(api, theme)
        # This package's index fails the document-envelope check on V1.
        # Use the same published static homepage on both binaries.
        home(api, page_id if theme == "gom-lang-moc" else None)
        for width in (1440, 390):
            for path in ("/media-case", "/"):
                for run in range(runs):
                    clear(api)
                    for mode in ("cold", "warm"):
                        row = sample(browser, api, width, run + 1, path, settle_ms=4000)
                        row.update(theme=theme, version=version, mode=mode, path=path, browser=browser.version)
                        print(json.dumps(row), file=out, flush=True)
                print(version, theme, width, path, flush=True)


def main():
    parser = argparse.ArgumentParser()
    for key in ("before", "after", "package", "output"):
        parser.add_argument("--" + key, type=Path, required=True)
    parser.add_argument("--runs", type=int, default=5)
    args = parser.parse_args()
    password = secrets.token_hex(20) + "Aa1!"
    port = free_port()
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw, args.output.open("w") as out:
        site = Path(tmp).resolve()
        browser = pw.chromium.launch(channel="chrome", headless=True)
        for version in ("before", "after"):
            with server(getattr(args, version).resolve(), site, port, True, updates_disabled=True) as (api, _):
                if version == "before":
                    page_id = setup(api, password)
                    fixture(api, args.package, "performance.mp4")
                    featured_post(api, args.package)
                else:
                    api.login("admin", password)
                configure(api)
                measure(browser, api, version, out, args.runs, page_id)
        browser.close()


if __name__ == "__main__":
    main()
