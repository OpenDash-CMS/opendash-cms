#!/usr/bin/env python3
"""Chrome Playwright E2E for Package 4 (Custom Hooks Bus, Multipart Media, Taxonomy/Query, Jobs)."""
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
import pathlib
import shutil
import sys
import tempfile
import time

from playwright.sync_api import expect, sync_playwright

from e2e_helpers import admin_login, api_json, launch_server, make_png, stop_server  # noqa: E402

REPO_ROOT = pathlib.Path(__file__).resolve().parents[4]
DEFAULT_BINARY = REPO_ROOT / "cms" / "target" / "debug" / "opendash"


def run_suite(binary: pathlib.Path) -> dict:
    assert binary.exists(), f"Missing binary at {binary}"
    tmpdir = pathlib.Path(tempfile.mkdtemp(prefix="od-plugin-p4-e2e-")).resolve()
    proc = None
    checks: dict[str, str] = {}
    try:
        site_root = tmpdir / "site"
        site_root.mkdir(parents=True, exist_ok=True)
        png_path = tmpdir / "p4-dot.png"
        png_path.write_bytes(make_png(77, 4, 4))

        proc, base = launch_server(binary, site_root)
        assert not base.endswith(":18964"), "Refusing reserved port"

        with sync_playwright() as pw:
            browser = pw.chromium.launch(headless=True)
            admin_ctx = browser.new_context(viewport={"width": 1440, "height": 900})
            page = admin_ctx.new_page()
            page_errors: list[str] = []
            console_errors: list[str] = []
            page.on("pageerror", lambda err: page_errors.append(str(err)))
            page.on("console", lambda msg: console_errors.append(msg.text) if msg.type == "error" else None)

            api_json(admin_ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Plugin-Admin-123!"}, expected=201)
            csrf = admin_login(admin_ctx, base, "admin", "Plugin-Admin-123!", cms_locale="en")

            # Seed CPT + Taxonomy + Field Group for E2E content list filtering
            api_json(admin_ctx, "POST", base, "/api/admin/content-types", {"key": "item", "label": "Item", "settings": {"public": True, "has_archive": True, "publication": "draft_publish", "supports": ["editor"]}}, csrf=csrf, expected=201)
            api_json(admin_ctx, "POST", base, "/api/admin/taxonomy/definitions", {"key": "item_cat", "label": "Item Cat", "hierarchical": True, "public": True}, csrf=csrf, expected=201)
            api_json(admin_ctx, "PUT", base, "/api/admin/taxonomy/eligibility/item", {"taxonomies": ["item_cat"], "expected_version": 1}, csrf=csrf, extra={"If-Match": '"v1"'}, expected=200)
            api_json(
                admin_ctx, "POST", base, "/api/admin/content-field-groups",
                {
                    "local_key": "item_fields",
                    "title": "Item Fields",
                    "target_types": ["item"],
                    "fields": [{"key": "tag_code", "label": "Tag Code", "type": "text"}],
                },
                csrf=csrf, expected=201,
            )

            # Subscriber plugin for custom filter
            api_json(admin_ctx, "POST", base, "/api/admin/plugins/create", {"slug": "p4-e2e-sub", "name": "P4 E2E Sub"}, csrf=csrf, expected=201)
            sub_manifest = json.dumps({
                "id": "p4-e2e-sub", "version": "1.0.0", "api_version": 1, "manifest_schema": 4,
                "min_host_version": "0.1.1", "name": "P4 E2E Sub", "entrypoint": "plugin.js",
                "filters": [{"event": "filter:demo/badge", "priority": 5}],
            })
            sub_js = 'od.addFilter("filter:demo/badge", (value) => String(value) + "-sub");'
            api_json(admin_ctx, "POST", base, "/api/admin/plugins/p4-e2e-sub/files/batch", {"files": [{"path": "manifest.json", "content": sub_manifest}, {"path": "plugin.js", "content": sub_js}]}, csrf=csrf)
            api_json(admin_ctx, "POST", base, "/api/admin/plugins/p4-e2e-sub/enable", None, csrf=csrf)

            # Main P4 demo plugin
            api_json(admin_ctx, "POST", base, "/api/admin/plugins/create", {"slug": "p4-e2e-app", "name": "P4 E2E App"}, csrf=csrf, expected=201)
            app_manifest = json.dumps({
                "id": "p4-e2e-app", "version": "1.0.0", "api_version": 1, "manifest_schema": 4,
                "min_host_version": "0.1.1", "name": "P4 E2E App", "entrypoint": "plugin.js",
                "permissions": {
                    "sqlite": ["kv_read", "kv_write"],
                    "custom_hooks_emit": ["filter:demo/*"],
                    "media_write": True,
                    "media_read": True,
                    "taxonomy_write": True,
                    "content_read": ["item"],
                    "jobs_enqueue": True,
                },
                "routes": [
                    {"id": "demo-ui", "method": "GET", "path": "/demo", "access": "public", "mount": "scoped", "capabilities": ["custom_hooks", "content_read"]},
                    {"id": "upload", "method": "POST", "path": "/upload", "access": "public", "mount": "scoped", "accepts_multipart": True, "capabilities": ["media_write"]},
                ],
                "actions": [
                    {"id": "seed-tax", "title": "Seed Taxonomy", "required_role": "admin", "capabilities": ["taxonomy_write"]},
                    {"id": "enqueue-fail", "title": "Enqueue Fail", "required_role": "admin", "capabilities": ["jobs", "kv_read", "kv_write"]},
                ],
            })
            app_js = """
od.addAction("seed-tax", () => od.taxonomy.create({ kind: "item_cat", name: "Featured E2E" }));
od.addRoute("demo-ui", () => {
  const badge = od.applyFilters("filter:demo/badge", "p4");
  const list = od.content.list("item", { taxonomy_key: "item_cat", term_slug: "featured-e2e", field_filters: { tag_code: "T1" }, sort: "title_asc" });
  return {
    content_type: "text/html",
    layout: "standalone",
    title: "P4 Browser E2E",
    body: `<main style="padding:16px;font-family:sans-serif">
      <div id="filter-out">${od.escapeHtml(String(badge))}</div>
      <div id="list-count">${list.items.length}:${list.items.map(i => od.escapeHtml(i.slug)).join(",")}</div>
      <form id="up-form">
        <input id="file-input" type="file" name="image" accept="image/png" />
        <input type="hidden" name="alt" value="P4 E2E Dot" />
        <button id="up-btn" type="submit">Upload</button>
      </form>
      <div id="up-status">idle</div>
      <div id="up-meta"></div>
      <script>
        document.getElementById("up-form").addEventListener("submit", async (e) => {
          e.preventDefault();
          const fd = new FormData(e.target);
          const r = await fetch("/api/public/p/p4-e2e-app/upload", { method: "POST", body: fd });
          const j = await r.json();
          document.getElementById("up-status").textContent = j.media ? ("ok:" + j.media.alt) : ("err:" + r.status);
          if (j.media) {
            const box = document.getElementById("up-meta");
            box.dataset.mediaId = j.media.id;
            box.textContent = j.media.id + ":" + j.media.width + "x" + j.media.height;
          }
        });
      </script>
    </main>`,
  };
});
od.addRoute("upload", (env) => {
  const f = (env.payload.files || [])[0];
  const alt = (env.payload.form && env.payload.form.alt) || "";
  const media = od.media.upload({ upload_token: f.upload_token, filename: f.filename, alt_text: alt });
  return { json: { media } };
});
od.addAction("enqueue-fail", (env) => {
  if (env.payload && env.payload.allow_pass) {
    od.kv.set("allow_e2e_pass", true);
    return { ok: true };
  }
  od.kv.set("allow_e2e_pass", false);
  return od.jobs.enqueue("e2e_job", { check: 1 }, { max_attempts: 1 });
});
od.onJob("e2e_job", () => {
  if (od.kv.get("allow_e2e_pass") !== true) {
    throw new Error("first-try fail");
  }
  return { done: true };
});
"""
            api_json(admin_ctx, "POST", base, "/api/admin/plugins/p4-e2e-app/files/batch", {"files": [{"path": "manifest.json", "content": app_manifest}, {"path": "plugin.js", "content": app_js}]}, csrf=csrf)
            api_json(admin_ctx, "POST", base, "/api/admin/plugins/p4-e2e-app/enable", None, csrf=csrf)

            term_id = api_json(admin_ctx, "POST", base, "/api/admin/plugins/p4-e2e-app/actions/seed-tax", {}, csrf=csrf)["data"]["id"]
            sch = api_json(admin_ctx, "GET", base, "/api/admin/content-types/item/effective-editor-config")["schema_token"]
            entry = api_json(admin_ctx, "POST", base, "/api/admin/content-types/item/entries/composite", {"expected_schema_token": sch, "title": "Widget E2E", "slug": "widget-e2e", "values": {"tag_code": "T1"}, "term_ids": [term_id]}, csrf=csrf, expected=201)
            ent = entry["entry"]
            api_json(admin_ctx, "POST", base, f"/api/admin/content-types/item/entries/{ent['id']}/publication", {"status": "published"}, csrf=csrf, extra={"If-Match": f'"v{ent["version"]}"'})

            # Browser test: custom filter + QueryBuilder list + real FormData multipart upload
            pub_ctx = browser.new_context(viewport={"width": 1280, "height": 800})
            pub_page = pub_ctx.new_page()
            pub_page.on("pageerror", lambda err: page_errors.append(str(err)))
            pub_page.on("console", lambda msg: console_errors.append(msg.text) if msg.type == "error" else None)
            pub_page.goto(f"{base}/p/p4-e2e-app/demo", wait_until="domcontentloaded")
            expect(pub_page.locator("#filter-out")).to_have_text("p4-sub", timeout=15000)
            expect(pub_page.locator("#list-count")).to_have_text("1:widget-e2e", timeout=15000)
            pub_page.locator("#file-input").set_input_files(str(png_path))
            pub_page.locator("#up-btn").click()
            expect(pub_page.locator("#up-status")).to_have_text("ok:P4 E2E Dot", timeout=15000)
            expect(pub_page.locator("#up-meta")).to_contain_text(":4x4", timeout=15000)
            uploaded_id = pub_page.locator("#up-meta").get_attribute("data-media-id")
            assert uploaded_id, "missing uploaded media id"
            assert admin_ctx.request.get(f"{base}/api/admin/media/{uploaded_id}/file").status == 200
            assert pub_ctx.request.get(f"{base}/media/{uploaded_id}/file").status == 404
            checks["browser_custom_filter_query_multipart_upload"] = "PASS"

            # Jobs enqueue -> failed -> retry -> succeeded
            job_id = api_json(admin_ctx, "POST", base, "/api/admin/plugins/p4-e2e-app/actions/enqueue-fail", {}, csrf=csrf)["data"]["job"]["id"]
            for _ in range(50):
                jobs = api_json(admin_ctx, "GET", base, "/api/admin/plugins/p4-e2e-app/jobs?status=failed")["items"]
                if any(j["id"] == job_id for j in jobs):
                    break
                time.sleep(0.1)
            else:
                raise AssertionError("E2E job did not enter failed state")
            api_json(admin_ctx, "POST", base, "/api/admin/plugins/p4-e2e-app/actions/enqueue-fail", {"allow_pass": True}, csrf=csrf)
            retried = api_json(admin_ctx, "POST", base, f"/api/admin/plugins/p4-e2e-app/jobs/{job_id}/retry", None, csrf=csrf)
            assert retried["job"]["attempts"] == 0
            for _ in range(50):
                jobs = api_json(admin_ctx, "GET", base, "/api/admin/plugins/p4-e2e-app/jobs?status=succeeded")["items"]
                if any(j["id"] == job_id for j in jobs):
                    break
                time.sleep(0.1)
            else:
                raise AssertionError("Retried E2E job did not succeed")
            checks["plugin_jobs_fail_and_admin_retry"] = "PASS"

            assert not page_errors and not console_errors, (page_errors, console_errors)
            checks["zero_browser_errors"] = "PASS"
            pub_ctx.close()
            admin_ctx.close()
            browser.close()
    finally:
        if proc is not None:
            stop_server(proc)
        shutil.rmtree(tmpdir, ignore_errors=True)
    return checks


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BINARY)
    args = parser.parse_args()
    print(json.dumps(run_suite(args.binary), indent=2))


if __name__ == "__main__":
    main()
