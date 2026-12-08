#!/usr/bin/env python3
"""Captures real OpenDash CMS desktop & mobile .webp previews for a CloudLibraryV1 source directory."""

from __future__ import annotations

import argparse
import base64
import json
import os
import pathlib
import subprocess
import sys
import tempfile

from playwright.sync_api import sync_playwright

from e2e_helpers import admin_login, api_json, free_port, stop_server, wait_for_health

ROOT = pathlib.Path(__file__).resolve().parents[2]
CMS = ROOT / "cms"
DEFAULT_SRC = CMS / "cloud-library"
DEFAULT_BINARY = CMS / "target" / "debug" / "opendash"
BUILD_CLI = CMS / "scripts" / "build-cloud-library.py"
RESERVED_PORTS = {18766, 18964}

CAPTURE_CSS = """
header, footer, .od-site-header, .od-site-footer, #opendash-admin-bar, [data-admin-bar] {
  display: none !important;
}
[data-od-reveal] {
  opacity: 1 !important;
  transform: none !important;
  transition: none !important;
}
body {
  margin: 0 !important;
  overflow-x: hidden !important;
}
"""

PNG_TO_WEBP_JS = r"""
({ b64, width, maxSrcHeight, quality }) => new Promise((resolve, reject) => {
  const img = new Image();
  img.onload = () => {
    const sw = img.naturalWidth;
    const sh = Math.min(img.naturalHeight, maxSrcHeight || img.naturalHeight);
    const dh = Math.max(1, Math.round(sh * (width / sw)));
    const c = document.createElement('canvas');
    c.width = width;
    c.height = dh;
    const ctx = c.getContext('2d');
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(img, 0, 0, sw, sh, 0, 0, width, dh);
    resolve(c.toDataURL('image/webp', quality ?? 0.84));
  };
  img.onerror = () => reject(new Error('Failed to decode PNG screenshot'));
  img.src = 'data:image/png;base64,' + b64;
})
"""


def encode_webp(conv_page, png_bytes: bytes, width: int, max_src_height: int, quality: float) -> bytes:
    b64 = base64.b64encode(png_bytes).decode("ascii")
    data_url = conv_page.evaluate(
        PNG_TO_WEBP_JS,
        {"b64": b64, "width": width, "maxSrcHeight": max_src_height, "quality": quality},
    )
    prefix = "data:image/webp;base64,"
    assert data_url.startswith(prefix), "Unexpected WebP conversion output"
    raw = base64.b64decode(data_url[len(prefix):])
    assert raw[:4] == b"RIFF" and raw[8:12] == b"WEBP", "Invalid RIFF/WEBP header"
    return raw


def launch_cms(binary: pathlib.Path, site_root: pathlib.Path, port: int, log_path: pathlib.Path) -> subprocess.Popen:
    resolved_root = site_root.resolve()
    env = os.environ.copy()
    env["OPENDASH_SITE_ROOT"] = str(resolved_root)
    env["OPENDASH_DB_PATH"] = str(resolved_root / "database/opendash.sqlite")
    env["OPENDASH_PORT"] = str(port)
    env["OPENDASH_CLOUD_LIBRARY_URL"] = f"http://127.0.0.1:{port}/cloud-library/v1/"
    env["OPENDASH_CLOUD_LIBRARY_ALLOW_LOOPBACK"] = "1"
    env.pop("OPENDASH_PUBLIC_ORIGIN", None)
    log_file = log_path.open("wb")
    try:
        return subprocess.Popen([str(binary)], env=env, stdout=log_file, stderr=subprocess.STDOUT)
    finally:
        log_file.close()


def prepare_render(page, frame_short: bool) -> None:
    page.add_style_tag(content=CAPTURE_CSS)
    page.evaluate(
        """() => {
            document.querySelectorAll('img[loading="lazy"]').forEach(img => {
                img.loading = 'eager';
                img.scrollIntoView({ behavior: 'instant', block: 'center' });
            });
            window.scrollTo(0, 0);
        }"""
    )
    page.wait_for_function(
        """() => Array.from(document.images).every(img => img.complete)""",
        timeout=15000,
    )
    page.evaluate("() => document.fonts.ready")
    if frame_short:
        page.evaluate(
            """() => {
                const main = document.querySelector('main') || document.body;
                if (main.scrollHeight < 360) {
                    document.documentElement.style.minHeight = '420px';
                    document.body.style.minHeight = '420px';
                    document.body.style.display = 'flex';
                    document.body.style.flexDirection = 'column';
                    document.body.style.justifyContent = 'center';
                    document.body.style.background = '#f8fafc';
                }
            }"""
        )


def capture_previews(binary: pathlib.Path, source_dir: pathlib.Path, only_slugs: set[str] | None) -> None:
    if not binary.is_file():
        raise FileNotFoundError(f"Missing opendash binary at {binary}")
    source_dir = source_dir.resolve()
    previews_dir = source_dir / "previews"
    previews_dir.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="opendash-cloud-previews-") as tmp:
        tmp_root = pathlib.Path(tmp).resolve()
        site_root = tmp_root / "site-root"
        feed_dir = site_root / "cloud-library" / "v1"
        site_root.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            [sys.executable, str(BUILD_CLI), "--source-dir", str(source_dir), "--output-dir", str(feed_dir)],
            check=True,
        )
        index_data = json.loads((feed_dir / "index.json").read_text(encoding="utf-8"))
        items = [i for i in index_data["items"] if not only_slugs or i["slug"] in only_slugs]
        if not items:
            raise ValueError("No matching templates found to capture.")

        port = free_port()
        assert port not in RESERVED_PORTS
        base = f"http://127.0.0.1:{port}"
        log_path = tmp_root / "server.log"
        proc = launch_cms(binary, site_root, port, log_path)
        try:
            try:
                wait_for_health(base, proc)
            except Exception as exc:
                tail = log_path.read_text(encoding="utf-8", errors="replace")[-2000:] if log_path.is_file() else ""
                raise RuntimeError(f"Startup failed: {exc}\n{tail}") from exc

            with sync_playwright() as pw:
                try:
                    browser = pw.chromium.launch(channel="chrome", headless=True)
                except Exception:
                    browser = pw.chromium.launch(headless=True)

                api_ctx = browser.new_context()
                api_json(api_ctx, "POST", base, "/auth/setup", {"username": "admin", "password": "Preview-Capture-Password-123!"}, expected=201)
                csrf = admin_login(api_ctx, base, "admin", "Preview-Capture-Password-123!", cms_locale="en")

                conv_page = api_ctx.new_page()
                conv_page.set_content("<!doctype html><html><body></body></html>")

                desk_ctx = browser.new_context(viewport={"width": 1280, "height": 800}, device_scale_factor=1.5)
                desk_page = desk_ctx.new_page()
                mob_ctx = browser.new_context(viewport={"width": 390, "height": 780}, device_scale_factor=2)
                mob_page = mob_ctx.new_page()

                total_bytes = 0
                for idx, item in enumerate(items, 1):
                    slug = item["slug"]
                    kind = item["kind"]
                    imported = api_json(
                        api_ctx,
                        "POST",
                        base,
                        "/api/admin/cloud-library/import",
                        {"slug": slug, "mode": "create_draft_page", "page_layout_key": "canvas"},
                        csrf,
                        expected=201,
                    )
                    entry_id = imported["entry_id"]
                    entry_slug = imported["slug"]
                    entry = api_json(api_ctx, "GET", base, f"/api/admin/content-types/page/entries/{entry_id}")
                    api_json(
                        api_ctx,
                        "POST",
                        base,
                        f"/api/admin/content-types/page/entries/{entry_id}/publication",
                        {"status": "published"},
                        csrf,
                        {"If-Match": f'"v{entry["version"]}"'},
                    )

                    # Desktop preview (full-page 1280w@1.5x -> 800w WebP)
                    resp = desk_page.goto(f"{base}/{entry_slug}", wait_until="networkidle")
                    assert resp is not None and resp.status == 200, (slug, resp.status if resp else None)
                    prepare_render(desk_page, frame_short=(kind == "section"))
                    desk_png = desk_page.screenshot(full_page=True, type="png")
                    desk_max_src_h = 8400 if kind == "page" else 4200
                    desk_webp = encode_webp(conv_page, desk_png, 800, desk_max_src_h, 0.82)
                    desk_path = previews_dir / f"{slug}.webp"
                    desk_path.write_bytes(desk_webp)

                    # Mobile preview (full-page 390w@2x -> 390w WebP)
                    mresp = mob_page.goto(f"{base}/{entry_slug}", wait_until="networkidle")
                    assert mresp is not None and mresp.status == 200, (slug, mresp.status if mresp else None)
                    prepare_render(mob_page, frame_short=(kind == "section"))
                    mob_png = mob_page.screenshot(full_page=True, type="png")
                    mob_max_src_h = 14000 if kind == "page" else 6400
                    mob_webp = encode_webp(conv_page, mob_png, 390, mob_max_src_h, 0.80)
                    mob_path = previews_dir / f"{slug}-mobile.webp"
                    mob_path.write_bytes(mob_webp)

                    total_bytes += len(desk_webp) + len(mob_webp)
                    print(f"[{idx:02d}/{len(items):02d}] {slug}: desktop={len(desk_webp)//1024}KiB mobile={len(mob_webp)//1024}KiB")

                desk_ctx.close()
                mob_ctx.close()
                api_ctx.close()
                browser.close()
        finally:
            stop_server(proc)

    subprocess.run([sys.executable, str(BUILD_CLI), "--source-dir", str(source_dir), "--check"], check=True)
    print(f"Captured {len(items) * 2} WebP previews ({total_bytes / 1024:.1f} KiB total)")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=DEFAULT_BINARY)
    parser.add_argument("--source-dir", type=pathlib.Path, required=True, help="Path to CloudLibraryV1 source directory (e.g. ../opendash-templates).")
    parser.add_argument("--slug", type=str, default=None, help="Optional comma-separated subset of slugs.")
    args = parser.parse_args()
    only = {s.strip() for s in args.slug.split(",") if s.strip()} if args.slug else None
    capture_previews(args.binary, args.source_dir, only)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
