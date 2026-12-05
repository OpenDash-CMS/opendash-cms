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
  python3 visual_qa_runner.py --self-test
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import sys
import unittest
from urllib.parse import urlsplit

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


def run_browser_qa(
    base_url: str,
    routes: list[tuple[str, int]],
    viewports: list[tuple[int, int]],
    *,
    out_dir: Path | None = None,
    canary: str | None = None,
    require_h1: bool = True,
    allowed_external_hosts: set[str] | None = None,
) -> dict[str, object]:
    from playwright.sync_api import sync_playwright

    base = base_url.rstrip("/")
    if out_dir is not None:
        out_dir.mkdir(parents=True, exist_ok=True)

    checks: list[dict[str, object]] = []
    all_ok = True

    with sync_playwright() as pw:
        try:
            browser = pw.chromium.launch(channel="chrome", headless=True)
        except Exception:
            browser = pw.chromium.launch(headless=True)

        try:
            for width, height in viewports:
                ctx = browser.new_context(viewport={"width": width, "height": height})
                page = ctx.new_page()
                page_errors: list[str] = []
                console_errors: list[str] = []
                bad_responses: list[str] = []

                page.on("pageerror", lambda err: page_errors.append(str(err)))
                page.on(
                    "console",
                    lambda msg: console_errors.append(msg.text)
                    if msg.type == "error" and not msg.location.get("url", "").endswith("/favicon.ico")
                    else None,
                )
                page.on(
                    "response",
                    lambda r: bad_responses.append(f"{r.status} {r.url}")
                    if r.status >= 400 and not r.url.endswith("/favicon.ico") and r.url != base + current_path[0]
                    else None,
                )
                page.add_init_script(
                    "document.addEventListener('securitypolicyviolation', "
                    "e => (window.__od_csp ||= []).push(e.violatedDirective));"
                )

                current_path = ["/"]
                for route_path, expected_status in routes:
                    current_path[0] = route_path
                    page_errors.clear()
                    console_errors.clear()
                    bad_responses.clear()

                    resp = page.goto(base + route_path, wait_until="networkidle")
                    status = resp.status if resp is not None else 0
                    page.evaluate("document.fonts ? document.fonts.ready : Promise.resolve()")
                    html = page.content()

                    dom_probe = page.evaluate(
                        """() => ({
                            overflow_px: document.documentElement.scrollWidth - document.documentElement.clientWidth,
                            has_visible_h1: Array.from(document.querySelectorAll('main h1')).some(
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
            browser.close()

    return {
        "ok": all_ok,
        "base_url": base,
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
    parser.add_argument("--no-require-h1", action="store_true", help="Do not require visible `main h1` on 200 routes.")
    parser.add_argument("--allow-external-host", action="append", default=[], help="Allowlisted external hostname.")
    parser.add_argument("--self-test", action="store_true", help="Run stdlib unit tests without launching a browser.")
    args = parser.parse_args(argv)

    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(_SelfTests)
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if result.wasSuccessful() else 1

    if not args.base_url:
        parser.error("--base-url <url> or --self-test is required.")

    report = run_browser_qa(
        args.base_url,
        parse_routes(args.routes),
        parse_viewports(args.viewports),
        out_dir=Path(args.out_dir) if args.out_dir else None,
        canary=args.canary,
        require_h1=not args.no_require_h1,
        allowed_external_hosts=set(args.allow_external_host),
    )
    print(json.dumps(report, indent=2, ensure_ascii=False))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
