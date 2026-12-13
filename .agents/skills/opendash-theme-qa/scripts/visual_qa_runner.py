#!/usr/bin/env python3
"""Multi-viewport Playwright QA runner for OpenDash themes (stdlib `--self-test` compatible).

Audits each route across 4 default viewports (1440x900, 1024x768, 390x844, 320x568):
- HTTP status matching expected status (default 200)
- Visible `main h1` check (configurable)
- All `<img>` elements complete with `naturalWidth > 0`
- Zero horizontal overflow (`documentElement.scrollWidth - clientWidth <= 0`)
- Zero JS page errors, `console.error`, and CSP `securitypolicyviolation` events
- Zero unexpected external HTTP(S) resource requests
- Optional draft canary leak check + full-page screenshot capture

Usage:
  python3 visual_qa_runner.py --base-url http://127.0.0.1:18800 --routes /,/blog [--out-dir ./qa-shots]
  OPENDASH_TOKEN=od_pat_... python3 visual_qa_runner.py --base-url http://127.0.0.1:18800 --preview-theme my-theme --routes /,/missing-404:404
  python3 visual_qa_runner.py --self-test
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import threading
import unittest
import urllib.error
from urllib.parse import unquote, urlsplit
import urllib.request

DEFAULT_VIEWPORTS = "1440x900,1024x768,390x844,320x568"
VIEWPORT_TOKEN_RE = re.compile(r"^(\d{3,5})x(\d{3,5})$")


def parse_viewports(spec: str) -> list[tuple[int, int]]:
    out: list[tuple[int, int]] = []
    for raw in spec.split(","):
        tok = raw.strip().lower()
        if not tok:
            continue
        m = VIEWPORT_TOKEN_RE.fullmatch(tok)
        if not m:
            raise ValueError(f"Invalid viewport token '{raw}' (expected WIDTHxHEIGHT, e.g. 1440x900)")
        w, h = int(m.group(1)), int(m.group(2))
        if w < 240 or h < 240:
            raise ValueError(f"Viewport too small: {w}x{h}")
        out.append((w, h))
    if not out:
        raise ValueError("At least one viewport is required")
    return out


def parse_routes(spec: str) -> list[tuple[str, int]]:
    """Parse comma-separated routes (`/` or `/missing:404` for explicit expected status)."""
    routes: list[tuple[str, int]] = []
    for raw in spec.split(","):
        item = raw.strip()
        if not item:
            continue
        if ":" in item and not item.startswith(("http://", "https://")):
            path, status_str = item.rsplit(":", 1)
            if status_str.isdigit():
                routes.append((path if path.startswith("/") else "/" + path, int(status_str)))
                continue
        routes.append((item if item.startswith("/") else "/" + item, 200))
    if not routes:
        raise ValueError("At least one route is required")
    return routes


def evaluate_surface_metrics(
    metrics: dict[str, object],
    *,
    expected_status: int = 200,
    require_h1: bool = True,
    allowed_external_hosts: set[str] | None = None,
) -> list[str]:
    allowed = {h.lower() for h in (allowed_external_hosts or set())}
    failures: list[str] = []

    status = metrics.get("status")
    if status != expected_status:
        failures.append(f"HTTP status {status} != expected {expected_status}")
    if require_h1 and expected_status == 200 and not metrics.get("has_visible_h1", False):
        failures.append("No visible `main h1` heading found")
    overflow = int(metrics.get("overflow_px", 0))  # type: ignore[arg-type]
    if overflow > 0:
        failures.append(f"Horizontal overflow of {overflow}px")
    broken_imgs = metrics.get("broken_images") or []
    if broken_imgs:
        failures.append(f"Broken images: {broken_imgs}")
    if metrics.get("canary_leaked"):
        failures.append("Unpublished draft canary token leaked in HTML")
    for key, label in (
        ("csp_violations", "CSP violations"),
        ("page_errors", "JS page errors"),
        ("console_errors", "Console errors"),
        ("bad_responses", "Failed subresource responses"),
    ):
        vals = metrics.get(key) or []
        if vals:
            failures.append(f"{label}: {vals}")

    ext_urls = metrics.get("external_urls") or []
    disallowed_ext = [
        u for u in ext_urls if isinstance(u, str) and urlsplit(u).netloc.lower() not in allowed
    ]
    if disallowed_ext:
        failures.append(f"Unexpected external requests: {disallowed_ext}")

    return failures


def slugify_route(route: str) -> str:
    cleaned = re.sub(r"[^a-zA-Z0-9_-]+", "_", route.strip("/"))
    return cleaned or "home"


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def resolve_preview_token(cli_token: str | None) -> tuple[str | None, str | None]:
    env_tok = os.environ.get("OPENDASH_TOKEN", "").strip()
    if env_tok:
        return env_tok, None
    cli = (cli_token or "").strip()
    if cli:
        return cli, "Warning: passing --token via CLI args can expose secrets in process listings; prefer OPENDASH_TOKEN."
    return None, None


def normalized_route_target(url_or_route: str) -> tuple[str, str]:
    parsed = urlsplit(url_or_route)
    path = parsed.path or "/"
    return path, parsed.query


def is_expected_document_error_response(
    response_url: str,
    status: int,
    base_url: str,
    route_path: str,
    expected_status: int,
) -> bool:
    if status < 400:
        return True
    parsed_resp = urlsplit(response_url)
    if parsed_resp.path.endswith("/favicon.ico"):
        return True
    if expected_status >= 400 and status == expected_status:
        base_parts = urlsplit(base_url.rstrip("/"))
        same_origin = (parsed_resp.scheme.lower(), parsed_resp.netloc.lower()) == (
            base_parts.scheme.lower(),
            base_parts.netloc.lower(),
        )
        if same_origin and normalized_route_target(response_url) == normalized_route_target(route_path):
            return True
    return False


def is_expected_document_console_error(
    msg_text: str,
    msg_url: str,
    base_url: str,
    route_path: str,
    expected_status: int,
) -> bool:
    if msg_url.endswith("/favicon.ico"):
        return True
    if (
        expected_status >= 400
        and f"status of {expected_status}" in msg_text
        and (
            not msg_url
            or is_expected_document_error_response(
                msg_url, expected_status, base_url, route_path, expected_status
            )
        )
    ):
        return True
    return False


def match_preview_theme_asset_rel(url_path: str, theme_slug: str) -> str | None:
    slug = theme_slug.strip()
    if not slug:
        return None
    patterns = (
        re.compile(rf"^/themes/{re.escape(slug)}/assets/(.+)$"),
        re.compile(rf"^/theme/package/{slug.encode('utf-8').hex()}/assets/(.+)$"),
    )
    for pat in patterns:
        m = pat.match(url_path)
        if not m:
            continue
        rel = unquote(m.group(1)).lstrip("/")
        if not rel or "\\" in rel or ".." in rel.split("/"):
            return None
        return rel
    return None


def _api_fetch_preview_route(
    base: str, preview_theme: str, token: str, route_target: str, locale: str
) -> tuple[int, dict[str, str], bytes]:
    req = urllib.request.Request(
        f"{base}/api/v1/themes/{preview_theme}/preview",
        data=json.dumps({"route": route_target, "locale": locale}).encode("utf-8"),
        headers={
            "Authorization": f"Bearer {token}",
            "Content-Type": "application/json",
            "Accept": "application/json",
        },
        method="POST",
    )
    try:
        with urllib.request.build_opener(NoRedirect()).open(req, timeout=25) as resp:
            payload = json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as err:
        raw = err.read()
        return err.code, {"content-type": "text/plain; charset=utf-8"}, raw

    status = int(payload.get("status", 200))
    headers: dict[str, str] = {}
    for k, v in (payload.get("headers") or {}).items():
        lk = str(k).lower()
        if lk in {"content-length", "transfer-encoding", "connection", "content-encoding"}:
            continue
        headers[lk] = str(v)
    if "content-type" not in headers:
        headers["content-type"] = str(payload.get("content_type") or "text/html; charset=utf-8")
    body = str(payload.get("html") or "").encode("utf-8")
    return status, headers, body


def _api_fetch_preview_asset(
    base: str, preview_theme: str, token: str, asset_rel: str
) -> tuple[int, dict[str, str], bytes]:
    req = urllib.request.Request(
        f"{base}/api/v1/themes/{preview_theme}/assets/{asset_rel}",
        headers={"Authorization": f"Bearer {token}"},
        method="GET",
    )
    try:
        with urllib.request.build_opener(NoRedirect()).open(req, timeout=20) as resp:
            headers = {
                k.lower(): v
                for k, v in resp.headers.items()
                if k.lower() not in {"content-length", "transfer-encoding", "connection", "content-encoding"}
            }
            return resp.status, headers, resp.read()
    except urllib.error.HTTPError as err:
        return err.code, {"content-type": "text/plain; charset=utf-8"}, err.read()


def _trigger_lazy_media_and_reset_scroll(page: Any, viewport_height: int) -> None:
    """Instant-scroll through long pages to trigger `loading=\"lazy\"` media before resetting to `(0, 0)`."""
    step_px = max(120, int(viewport_height * 0.75))
    total_height = int(
        page.evaluate(
            "Math.max(document.body ? document.body.scrollHeight : 0, document.documentElement.scrollHeight || 0)"
        )
        or viewport_height
    )
    if total_height > viewport_height:
        y = step_px
        steps = 0
        while y < total_height and steps < 80:
            page.evaluate(
                "(top) => window.scrollTo({ top, left: 0, behavior: 'instant' })",
                y,
            )
            page.wait_for_timeout(35)
            y += step_px
            steps += 1
        page.evaluate(
            "(top) => window.scrollTo({ top, left: 0, behavior: 'instant' })",
            total_height,
        )
        page.wait_for_timeout(50)

    page.evaluate(
        """async () => {
            const imgs = Array.from(document.images || []);
            await Promise.race([
                Promise.all(imgs.map(img => {
                    if (img.complete && img.naturalWidth > 0) return Promise.resolve();
                    if (typeof img.decode === 'function') {
                        return img.decode().catch(() => {});
                    }
                    return new Promise(res => {
                        img.addEventListener('load', res, { once: true });
                        img.addEventListener('error', res, { once: true });
                    });
                })),
                new Promise(res => setTimeout(res, 3000))
            ]);
            if (document.fonts && document.fonts.ready) {
                await document.fonts.ready;
            }
        }"""
    )
    page.evaluate(
        """() => new Promise(res => {
            window.scrollTo({ top: 0, left: 0, behavior: 'instant' });
            requestAnimationFrame(() => requestAnimationFrame(res));
        })"""
    )


def _shutdown_playwright_cleanly(
    pw: object, browser: object | None, *, timeout_sec: float = 3.0
) -> None:
    """Close Chromium and stop Playwright with a bounded timeout to avoid Windows pipe hangs."""
    done = threading.Event()

    def _close() -> None:
        try:
            if browser is not None:
                browser.close()  # type: ignore[attr-defined]
        except Exception:  # noqa: BLE001
            pass
        try:
            pw.stop()  # type: ignore[attr-defined]
        except Exception:  # noqa: BLE001
            pass
        finally:
            done.set()

    thread = threading.Thread(target=_close, daemon=True)
    thread.start()
    if done.wait(timeout=timeout_sec):
        return

    impl = getattr(pw, "_impl_obj", None)
    conn = getattr(impl, "_connection", None)
    transport = getattr(conn, "_transport", None)
    drv_proc = getattr(transport, "_proc", None)
    pid = getattr(drv_proc, "pid", None)
    if pid is not None:
        try:
            if os.name == "nt":
                subprocess.run(
                    ["taskkill", "/F", "/T", "/PID", str(pid)],
                    capture_output=True,
                    check=False,
                )
            else:
                drv_proc.kill()
        except Exception:  # noqa: BLE001
            pass
    done.wait(timeout=2.0)


def run_browser_qa(
    base_url: str,
    routes: list[tuple[str, int]],
    viewports: list[tuple[int, int]],
    *,
    out_dir: Path | None = None,
    canary: str | None = None,
    require_h1: bool = True,
    allowed_external_hosts: set[str] | None = None,
    preview_theme: str | None = None,
    locale: str = "en",
    token: str | None = None,
) -> dict[str, object]:
    from playwright.sync_api import sync_playwright

    base = base_url.rstrip("/")
    base_parts = urlsplit(base)
    if preview_theme and not token:
        raise ValueError("--preview-theme requires a token via OPENDASH_TOKEN env var (or --token)")
    if out_dir is not None:
        out_dir.mkdir(parents=True, exist_ok=True)

    checks: list[dict[str, object]] = []
    all_ok = True

    pw = sync_playwright().start()
    browser = None
    try:
        try:
            browser = pw.chromium.launch(channel="chrome", headless=True, timeout=8000)
        except Exception:
            browser = pw.chromium.launch(headless=True, timeout=15000)

        for width, height in viewports:
            ctx = browser.new_context(viewport={"width": width, "height": height})
            if preview_theme and token:
                def _handle_preview_route(route) -> None:
                    req = route.request
                    req_parts = urlsplit(req.url)
                    same_origin = (req_parts.scheme.lower(), req_parts.netloc.lower()) == (
                        base_parts.scheme.lower(),
                        base_parts.netloc.lower(),
                    )
                    if not same_origin:
                        route.continue_()
                        return
                    rel_target = (req_parts.path or "/") + (f"?{req_parts.query}" if req_parts.query else "")
                    if (req.is_navigation_request() or req.resource_type == "document") and not rel_target.startswith("/api/"):
                        st, hdrs, body = _api_fetch_preview_route(
                            base, preview_theme, token, rel_target, locale
                        )
                        route.fulfill(status=st, headers=hdrs, body=body)
                        return
                    asset_rel = match_preview_theme_asset_rel(req_parts.path, preview_theme)
                    if asset_rel is not None:
                        st, hdrs, body = _api_fetch_preview_asset(base, preview_theme, token, asset_rel)
                        route.fulfill(status=st, headers=hdrs, body=body)
                        return
                    route.continue_()

                ctx.route("**/*", _handle_preview_route)

            page = ctx.new_page()
            page_errors: list[str] = []
            console_errors: list[str] = []
            bad_responses: list[str] = []
            current_path = ["/"]
            current_expected = [200]

            page.on("pageerror", lambda err: page_errors.append(str(err)))
            page.on(
                "console",
                lambda msg: console_errors.append(msg.text)
                if msg.type == "error"
                and not is_expected_document_console_error(
                    msg.text,
                    msg.location.get("url", ""),
                    base,
                    current_path[0],
                    current_expected[0],
                )
                else None,
            )
            page.on(
                "response",
                lambda r: bad_responses.append(f"{r.status} {r.url}")
                if not is_expected_document_error_response(
                    r.url, r.status, base, current_path[0], current_expected[0]
                )
                else None,
            )
            page.add_init_script(
                "document.addEventListener('securitypolicyviolation', "
                "e => (window.__od_csp ||= []).push(e.violatedDirective));"
            )

            for route_path, expected_status in routes:
                current_path[0] = route_path
                current_expected[0] = expected_status
                page_errors.clear()
                console_errors.clear()
                bad_responses.clear()

                resp = page.goto(base + route_path, wait_until="networkidle")
                status = resp.status if resp is not None else 0
                page.evaluate("document.fonts ? document.fonts.ready : Promise.resolve()")
                _trigger_lazy_media_and_reset_scroll(page, height)
                html = page.content()

                dom_probe = page.evaluate(
                    """() => ({
                        overflow_px: document.documentElement.scrollWidth - document.documentElement.clientWidth,
                        has_visible_h1: Array.from(
                            document.querySelectorAll('main h1, article h1, header h1, section h1, [role="main"] h1')
                        ).some(
                            el => el.offsetParent !== null && el.textContent.trim().length > 0
                        ),
                        broken_images: Array.from(document.images)
                            .filter(i => !i.complete || i.naturalWidth === 0)
                            .map(i => i.currentSrc || i.src),
                        csp_violations: window.__od_csp || [],
                        external_urls: performance.getEntriesByType('resource')
                            .map(e => e.name)
                            .filter(u => !u.startsWith(location.origin) && !u.startsWith('data:') && !u.startsWith('blob:'))
                    })"""
                )

                metrics: dict[str, object] = {
                    "route": route_path,
                    "viewport": f"{width}x{height}",
                    "status": status,
                    "expected_status": expected_status,
                    "overflow_px": dom_probe["overflow_px"],
                    "has_visible_h1": dom_probe["has_visible_h1"],
                    "broken_images": dom_probe["broken_images"],
                    "csp_violations": dom_probe["csp_violations"],
                    "external_urls": dom_probe["external_urls"],
                    "page_errors": list(page_errors),
                    "console_errors": list(console_errors),
                    "bad_responses": list(bad_responses),
                    "canary_leaked": bool(canary and canary in html),
                }
                failures = evaluate_surface_metrics(
                    metrics,
                    expected_status=expected_status,
                    require_h1=require_h1,
                    allowed_external_hosts=allowed_external_hosts,
                )
                metrics["ok"] = len(failures) == 0
                metrics["failures"] = failures
                if failures:
                    all_ok = False

                if out_dir is not None:
                    shot = out_dir / f"{slugify_route(route_path)}-{width}x{height}.png"
                    page.screenshot(path=str(shot), full_page=True)
                    metrics["screenshot"] = str(shot)

                checks.append(metrics)
            ctx.close()
    finally:
        _shutdown_playwright_cleanly(pw, browser)

    return {
        "ok": all_ok,
        "base_url": base,
        "preview_theme": preview_theme,
        "locale": locale if preview_theme else None,
        "surface_checks": len(checks),
        "results": checks,
    }


class _SelfTests(unittest.TestCase):
    def test_parsers_and_surface_evaluation(self) -> None:
        vps = parse_viewports(DEFAULT_VIEWPORTS)
        self.assertEqual(vps, [(1440, 900), (1024, 768), (390, 844), (320, 568)])
        routes = parse_routes("/,/blog,/missing-page:404")
        self.assertEqual(routes, [("/", 200), ("/blog", 200), ("/missing-page", 404)])

        clean = {
            "status": 200,
            "has_visible_h1": True,
            "overflow_px": 0,
            "broken_images": [],
            "csp_violations": [],
            "page_errors": [],
            "console_errors": [],
            "bad_responses": [],
            "external_urls": [],
            "canary_leaked": False,
        }
        self.assertEqual(evaluate_surface_metrics(clean), [])

        dirty = {
            **clean,
            "overflow_px": 18,
            "external_urls": ["https://fonts.googleapis.com/css2?family=Inter"],
            "canary_leaked": True,
        }
        failures = evaluate_surface_metrics(dirty)
        self.assertEqual(len(failures), 3)
        self.assertTrue(any("18px" in f for f in failures))
        self.assertTrue(any("fonts.googleapis.com" in f for f in failures))
        self.assertTrue(any("canary" in f for f in failures))

    def test_preview_helpers_and_404_normalization(self) -> None:
        self.assertEqual(
            match_preview_theme_asset_rel("/themes/demo/assets/fonts/inter.woff2", "demo"),
            "fonts/inter.woff2",
        )
        self.assertEqual(
            match_preview_theme_asset_rel("/themes/demo/assets/style.css", "demo"),
            "style.css",
        )
        package = "/theme/package/64656d6f/assets/"
        self.assertEqual(match_preview_theme_asset_rel(package + "style.css", "demo"), "style.css")
        self.assertIsNone(match_preview_theme_asset_rel(package + "style.css", "other"))
        self.assertIsNone(match_preview_theme_asset_rel(package + "%2e%2e/secret", "demo"))
        self.assertIsNone(match_preview_theme_asset_rel("/themes/other/assets/style.css", "demo"))
        self.assertIsNone(match_preview_theme_asset_rel("/theme/folder-demo-abc123def456/assets/style.css", "demo"))
        self.assertIsNone(match_preview_theme_asset_rel("/themes/demo/assets/../secret.txt", "demo"))

        self.assertTrue(
            is_expected_document_error_response(
                "http://127.0.0.1:8080/missing?a=1", 404, "http://127.0.0.1:8080", "/missing?a=1", 404
            )
        )
        self.assertFalse(
            is_expected_document_error_response(
                "http://127.0.0.1:8080/assets/missing.css", 404, "http://127.0.0.1:8080", "/missing", 404
            )
        )
        self.assertTrue(
            is_expected_document_console_error(
                "Failed to load resource: the server responded with a status of 404 (Not Found)",
                "http://127.0.0.1:8080/missing",
                "http://127.0.0.1:8080",
                "/missing",
                404,
            )
        )
        self.assertFalse(
            is_expected_document_console_error(
                "Failed to load resource: the server responded with a status of 404 (Not Found)",
                "http://127.0.0.1:8080/assets/missing.css",
                "http://127.0.0.1:8080",
                "/missing",
                404,
            )
        )

        prev_env = os.environ.pop("OPENDASH_TOKEN", None)
        try:
            tok, warn = resolve_preview_token("od_pat_secret_123")
            self.assertEqual(tok, "od_pat_secret_123")
            self.assertIsNotNone(warn)
            self.assertNotIn("od_pat_secret_123", warn or "")
            os.environ["OPENDASH_TOKEN"] = "od_pat_env_456"
            tok2, warn2 = resolve_preview_token("od_pat_secret_123")
            self.assertEqual(tok2, "od_pat_env_456")
            self.assertIsNone(warn2)
        finally:
            if prev_env is None:
                os.environ.pop("OPENDASH_TOKEN", None)
            else:
                os.environ["OPENDASH_TOKEN"] = prev_env

    def test_lazy_media_scroll_uses_instant_behavior_and_resets_to_top(self) -> None:
        class _FakePage:
            def __init__(self, scroll_height: int) -> None:
                self.scroll_height = scroll_height
                self.calls: list[tuple[str, object]] = []
                self.waits: list[int] = []

            def evaluate(self, script: str, arg: object = None) -> object:
                self.calls.append((script, arg))
                if "scrollHeight" in script:
                    return self.scroll_height
                return None

            def wait_for_timeout(self, ms: int) -> None:
                self.waits.append(ms)

        long_page = _FakePage(2200)
        _trigger_lazy_media_and_reset_scroll(long_page, 800)
        scroll_args = [arg for script, arg in long_page.calls if "window.scrollTo" in script and arg is not None]
        self.assertEqual(scroll_args, [600, 1200, 1800, 2200])
        self.assertTrue(all("behavior: 'instant'" in script for script, _ in long_page.calls if "window.scrollTo" in script))
        self.assertIn("top: 0, left: 0, behavior: 'instant'", long_page.calls[-1][0])

        short_page = _FakePage(600)
        _trigger_lazy_media_and_reset_scroll(short_page, 800)
        self.assertEqual(short_page.waits, [])
        self.assertIn("top: 0, left: 0, behavior: 'instant'", short_page.calls[-1][0])

    def test_shutdown_playwright_cleanly_is_bounded_when_close_blocks(self) -> None:
        release = threading.Event()
        killed: list[str] = []

        class _HangingProc:
            pid = None

            def kill(self) -> None:
                killed.append("killed")
                release.set()

        class _FakeTransport:
            _proc = _HangingProc()

        class _FakeConn:
            _transport = _FakeTransport()

        class _FakeImpl:
            _connection = _FakeConn()

        class _FakeBrowser:
            def close(self) -> None:
                release.wait(timeout=5.0)

        class _FakePw:
            _impl_obj = _FakeImpl()

            def stop(self) -> None:
                release.wait(timeout=5.0)

        # Avoid invoking Windows taskkill by overriding os.name lookup via pid=None check fallback
        fake_proc = _FakePw._impl_obj._connection._transport._proc
        fake_proc.pid = 999999
        import time as _time
        started = _time.monotonic()
        orig_run = subprocess.run
        try:
            subprocess.run = lambda *a, **kw: fake_proc.kill()  # type: ignore[assignment]
            _shutdown_playwright_cleanly(_FakePw(), _FakeBrowser(), timeout_sec=0.05)
        finally:
            subprocess.run = orig_run
        elapsed = _time.monotonic() - started
        self.assertLess(elapsed, 0.5)
        if os.name == "nt":
            self.assertEqual(killed, ["killed"])


def main(argv: list[str] | None = None) -> int:
    for _stream in (sys.stdout, sys.stderr):
        if hasattr(_stream, "reconfigure"):
            _stream.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="Run multi-viewport Playwright QA on an OpenDash theme.")
    parser.add_argument("--base-url", help="Running OpenDash base URL (e.g. http://127.0.0.1:18800).")
    parser.add_argument("--routes", default="/", help="Comma-separated routes (use /404-path:404 for 404 checks).")
    parser.add_argument("--viewports", default=DEFAULT_VIEWPORTS, help="Comma-separated WIDTHxHEIGHT list.")
    parser.add_argument("--out-dir", help="Optional directory to save full-page PNG screenshots.")
    parser.add_argument("--canary", help="Optional unpublished draft token that must never appear in public HTML.")
    parser.add_argument("--no-require-h1", action="store_true", help="Do not require visible `h1` on 200 routes.")
    parser.add_argument("--allow-external-host", action="append", default=[], help="Allowlisted external hostname.")
    parser.add_argument("--preview-theme", help="Folder theme slug to preview without activating it.")
    parser.add_argument("--locale", default="en", help="Locale for --preview-theme renders (default: en).")
    parser.add_argument("--token", help="Bearer PAT fallback if OPENDASH_TOKEN env var is unset.")
    parser.add_argument("--self-test", action="store_true", help="Run stdlib unit tests without launching a browser.")
    args = parser.parse_args(argv)

    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(_SelfTests)
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if result.wasSuccessful() else 1

    if not args.base_url:
        parser.error("--base-url <url> or --self-test is required.")

    tok, warn = resolve_preview_token(args.token)
    os.environ.pop("OPENDASH_TOKEN", None)
    if warn:
        print(warn, file=sys.stderr)
    if args.preview_theme and not tok:
        parser.error("--preview-theme requires OPENDASH_TOKEN env var or --token.")

    report = run_browser_qa(
        args.base_url,
        parse_routes(args.routes),
        parse_viewports(args.viewports),
        out_dir=Path(args.out_dir) if args.out_dir else None,
        canary=args.canary,
        require_h1=not args.no_require_h1,
        allowed_external_hosts=set(args.allow_external_host),
        preview_theme=args.preview_theme,
        locale=args.locale,
        token=tok,
    )
    print(json.dumps(report, indent=2, ensure_ascii=False))
    sys.stdout.flush()
    sys.stderr.flush()
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
