#!/usr/bin/env python3
"""Disposable native API checks and isolated built-Admin host for browser acceptance.

Run with --binary PATH --dist cms/admin/dist --artifacts PATH --serve.
Browser acceptance is performed against the printed localhost URL, never the demo.
The accounts below exist only in the automatically removed temporary test site.
"""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import argparse
import functools
import http.client
import http.cookiejar
import http.server
import json
import pathlib
import tempfile
import urllib.error
import urllib.parse
import urllib.request

from e2e_helpers import launch_server, make_png, stop_server


def run(binary: pathlib.Path, dist: pathlib.Path, artifacts: pathlib.Path, serve: bool):
    artifacts.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="opendash-media-usability-") as directory:
        proc, base = launch_server(binary, pathlib.Path(directory))
        try:
            client = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))

            def request(method, path, data=None, csrf=None, headers=None, expected=200):
                hdr = {"Origin": base, **(headers or {})}
                if csrf:
                    hdr["X-CSRF-Token"] = csrf
                if data is not None and not isinstance(data, bytes):
                    data = json.dumps(data).encode()
                    hdr["Content-Type"] = "application/json"
                req = urllib.request.Request(base + path, data=data, headers=hdr, method=method)
                try:
                    response = client.open(req, timeout=30)
                except urllib.error.HTTPError as error:
                    response = error
                body = response.read()
                assert response.status == expected, (path, response.status, body[:200])
                request.last_headers = response.headers
                if not body:
                    return None
                try:
                    return json.loads(body)
                except json.JSONDecodeError:
                    return body.decode()

            password = "Media-Disposable-123!"
            request("POST", "/auth/setup", {"username": "admin", "password": password}, expected=201)
            csrf = request("POST", "/auth/login", {"username": "admin", "password": password})["csrf_token"]
            settings = request("GET", "/api/admin/settings/general")
            etag = request.last_headers["ETag"]
            settings = {key: settings[key] for key in ("site_title", "tagline", "timezone")}
            settings.update(cms_locale="en")
            request("PUT", "/api/admin/settings/general", settings, csrf, {"If-Match": etag})
            assets = []
            for i in range(38):
                assets.append(request("POST", "/api/admin/media", make_png(i + 1, 320, 210), csrf,
                                      {"Content-Type": "image/png", "X-File-Name": f"image-{i:02}.png"}, 201))
            schema = request("GET", "/api/admin/content-types/post/entry-table")["schema_token"]
            request("POST", "/api/admin/content-types/post/entries/composite", {
                "expected_schema_token": schema, "title": "Pinned test image", "slug": "pinned-test-image",
                "locale": "vi", "publication_status": "draft",
                "values": {"body": f'<img src="/media/{assets[0]["id"]}/file" data-od-media-id="{assets[0]["id"]}" alt="test">'},
            }, csrf, expected=201)
            batch = [{"id": asset["id"], "expected_generation": asset["generation"],
                      "expected_version": asset["version"] + (1 if i == 1 else 0)} for i, asset in enumerate(assets[:3])]
            result = request("POST", "/api/admin/media/bulk-delete", {"items": batch}, csrf)
            assert result["deleted"] == [assets[2]["id"]], result
            assert [item["id"] for item in result["pinned"]] == [assets[0]["id"]], result
            assert result["conflicts"] == [assets[1]["id"]], result
            page1 = request("GET", "/api/admin/media?limit=36&sort=name")
            page2 = request("GET", "/api/admin/media?limit=36&offset=36&sort=name")
            assert len(page1) == 36 and len(page2) == 1
            request("POST", "/api/admin/users", {"username": "editor", "password": password, "role": "editor"}, csrf, expected=201)
            editor_csrf = request("POST", "/auth/login", {"username": "editor", "password": password})["csrf_token"]
            request("POST", "/api/admin/media/bulk-delete", {"items": batch}, editor_csrf, expected=403)
            report = {"native_mixed_bulk_delete": "PASS", "native_page_boundary_36_plus_1": "PASS", "editor_delete_forbidden": "PASS",
                      "binary": str(binary), "dist": str(dist), "browser_acceptance": "manual; record separately"}
            (artifacts / "native-api-results.json").write_text(json.dumps(report, indent=2))
            print(json.dumps(report), flush=True)
            if not serve:
                return
            upstream = urllib.parse.urlsplit(base)

            class Handler(http.server.SimpleHTTPRequestHandler):
                def log_message(self, *_args):
                    pass

                def proxy(self):
                    connection = http.client.HTTPConnection(upstream.hostname, upstream.port, timeout=40)
                    headers = {key: value for key, value in self.headers.items() if key.lower() not in {"host", "connection", "origin", "referer"}}
                    headers["Origin"] = base
                    headers["Referer"] = base + "/admin/"
                    length = int(self.headers.get("Content-Length", "0"))
                    body = self.rfile.read(length) if length else None
                    connection.request(self.command, self.path, body=body, headers=headers)
                    response = connection.getresponse()
                    payload = response.read()
                    self.send_response(response.status)
                    for key, value in response.getheaders():
                        if key.lower() not in {"transfer-encoding", "connection", "content-length"}:
                            self.send_header(key, value)
                    self.send_header("Content-Length", str(len(payload)))
                    self.end_headers()
                    self.wfile.write(payload)
                    connection.close()

                def do_GET(self):
                    if self.path.startswith(("/api/", "/auth/", "/media/")):
                        return self.proxy()
                    if self.path.split("?")[0] in {"/", "/admin", "/admin/"}:
                        self.path = "/index.html"
                    return super().do_GET()

                do_POST = proxy
                do_PUT = proxy
                do_PATCH = proxy
                do_DELETE = proxy

            with http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Handler, directory=str(dist))) as server:
                url = f"http://localhost:{server.server_port}/admin/#/media"
                (artifacts / "fixture.json").write_text(json.dumps({"url": url, "root": directory, "assets": assets}, indent=2))
                print(f"BROWSER_URL={url}", flush=True)
                server.serve_forever()
        finally:
            stop_server(proc)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, required=True)
    parser.add_argument("--dist", type=pathlib.Path, required=True)
    parser.add_argument("--artifacts", type=pathlib.Path, required=True)
    parser.add_argument("--serve", action="store_true")
    args = parser.parse_args()
    run(args.binary.resolve(), args.dist.resolve(), args.artifacts.resolve(), args.serve)
