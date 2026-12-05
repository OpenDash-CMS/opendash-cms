#!/usr/bin/env python3
"""Deterministic Stitch HTML export analyzer (Python 3.11+ stdlib only).

Extracts design tokens, inline tailwind.config, external CDN dependencies,
placeholder links, hotlinked images, unbacked forms, headings, and landmarks
from one HTML file or a directory of Stitch HTML exports so agents avoid dumping
thousands of raw prototype lines into context.

Usage:
  python3 audit_stitch_html.py --html <file-or-dir> [--json]
  python3 audit_stitch_html.py --self-test
"""

from __future__ import annotations

import argparse
from collections import Counter
import hashlib
from html.parser import HTMLParser
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
from urllib.parse import urlsplit

HEX_COLOR_RE = re.compile(r"#(?:[0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})\b")
FUNC_COLOR_RE = re.compile(r"\b(?:rgb|rgba|hsl|hsla|oklch)\([^)\n]{1,64}\)")
FONT_FAMILY_RE = re.compile(r"font-family\s*:\s*([^;}{]+)", re.I)
GOOGLE_FONT_FAMILY_RE = re.compile(r"[?&]family=([^&#\"']+)")
TAILWIND_CONFIG_RE = re.compile(r"tailwind\.config\s*=\s*(\{[\s\S]*?\})\s*;?", re.M)
FAKE_METRIC_RE = re.compile(
    r"\b(?:\d[\d,.]*\s*[kKmM]?\+?\s*(?:views|likes|subscribers|stars|downloads)|100\s*/\s*100|lighthouse)\b",
    re.I,
)
CDN_HOST_HINTS = (
    "cdn.tailwindcss.com",
    "fonts.googleapis.com",
    "fonts.gstatic.com",
    "unpkg.com",
    "jsdelivr.net",
    "cdnjs.cloudflare.com",
)
LANDMARK_TAGS = {"header", "nav", "main", "section", "article", "aside", "footer", "form"}
HEADING_TAGS = {"h1", "h2", "h3"}
GENERIC_FONTS = {
    "serif",
    "sans-serif",
    "monospace",
    "system-ui",
    "ui-sans-serif",
    "ui-serif",
    "ui-monospace",
    "cursive",
    "fantasy",
    "inherit",
    "initial",
}


def _clean_font_names(raw_value: str) -> list[str]:
    names: list[str] = []
    for item in raw_value.split(","):
        cleaned = item.strip().strip("\"'").strip()
        if not cleaned or cleaned.lower() in GENERIC_FONTS or cleaned.startswith("var("):
            continue
        names.append(" ".join(cleaned.split()))
    return names


def _is_external_url(url: str) -> bool:
    parsed = urlsplit(url.strip())
    return parsed.scheme in {"http", "https"} and bool(parsed.netloc)


class _StitchHTMLInspector(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.title: str = ""
        self._in_title = False
        self._in_script = False
        self._in_style = False
        self._active_heading: str | None = None
        self._buf: list[str] = []

        self.scripts: list[str] = []
        self.styles: list[str] = []
        self.inline_styles: list[str] = []
        self.external_resources: list[dict[str, str]] = []
        self.cdn_dependencies: list[str] = []
        self.placeholder_links: list[dict[str, str]] = []
        self.external_images: list[dict[str, str]] = []
        self.missing_alt_count: int = 0
        self.forms: list[dict[str, str]] = []
        self.landmarks: Counter[str] = Counter()
        self.headings: list[dict[str, str]] = []
        self.prototype_routes: list[str] = []
        self.text_chunks: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        tag_l = tag.lower()
        attr_map = {k.lower(): (v or "") for k, v in attrs}

        if tag_l in LANDMARK_TAGS:
            self.landmarks[tag_l] += 1
        if "style" in attr_map and attr_map["style"].strip():
            self.inline_styles.append(attr_map["style"].strip())
        if "data-path" in attr_map:
            self.prototype_routes.append(attr_map["data-path"])

        if tag_l == "title":
            self._in_title = True
            self._buf.clear()
        elif tag_l in HEADING_TAGS:
            self._active_heading = tag_l
            self._buf.clear()
        elif tag_l == "script":
            src = attr_map.get("src", "").strip()
            if src:
                self._record_resource("script", src)
            else:
                self._in_script = True
                self._buf.clear()
        elif tag_l == "style":
            self._in_style = True
            self._buf.clear()
        elif tag_l == "link":
            href = attr_map.get("href", "").strip()
            rel = attr_map.get("rel", "").strip()
            if href:
                self._record_resource(f"link:{rel or 'unknown'}", href)
        elif tag_l == "a":
            href = attr_map.get("href", "").strip()
            if href in {"", "#"} or href.lower().startswith("javascript:"):
                self.placeholder_links.append(
                    {"href": href or "(empty)", "class": attr_map.get("class", "")[:80]}
                )
        elif tag_l == "img":
            src = attr_map.get("src", "").strip()
            if not attr_map.get("alt", "").strip():
                self.missing_alt_count += 1
            if _is_external_url(src):
                self.external_images.append({"src": src, "alt": attr_map.get("alt", "")[:80]})
        elif tag_l == "form":
            self.forms.append(
                {
                    "action": attr_map.get("action", "").strip(),
                    "method": attr_map.get("method", "get").strip().lower(),
                }
            )

    def handle_endtag(self, tag: str) -> None:
        tag_l = tag.lower()
        if tag_l == "title" and self._in_title:
            self._in_title = False
            self.title = " ".join("".join(self._buf).split())
            self._buf.clear()
        elif self._active_heading == tag_l:
            text = " ".join("".join(self._buf).split())
            if text:
                self.headings.append({"level": tag_l, "text": text[:160]})
            self._active_heading = None
            self._buf.clear()
        elif tag_l == "script" and self._in_script:
            self._in_script = False
            self.scripts.append("".join(self._buf))
            self._buf.clear()
        elif tag_l == "style" and self._in_style:
            self._in_style = False
            self.styles.append("".join(self._buf))
            self._buf.clear()

    def handle_data(self, data: str) -> None:
        if self._in_title or self._active_heading or self._in_script or self._in_style:
            self._buf.append(data)
        else:
            cleaned = " ".join(data.split())
            if cleaned:
                self.text_chunks.append(cleaned)

    def _record_resource(self, kind: str, url: str) -> None:
        if not _is_external_url(url):
            return
        # Never echo query tokens on signed download URLs; retain scheme://host/path + safe font family query.
        parsed = urlsplit(url)
        safe_url = f"{parsed.scheme}://{parsed.netloc}{parsed.path}"
        if "fonts.googleapis.com" in parsed.netloc:
            fams = GOOGLE_FONT_FAMILY_RE.findall(url)
            if fams:
                safe_url += "?family=" + ",".join(fams)
        self.external_resources.append({"kind": kind, "url": safe_url})
        if any(host in parsed.netloc.lower() for host in CDN_HOST_HINTS):
            self.cdn_dependencies.append(safe_url)


def analyze_html_bytes(raw: bytes, label: str) -> dict[str, object]:
    text = raw.decode("utf-8", errors="replace")
    sha256 = hashlib.sha256(raw).hexdigest()
    inspector = _StitchHTMLInspector()
    inspector.feed(text)

    style_blob = "\n".join([*inspector.styles, *inspector.inline_styles, *inspector.scripts])
    hex_counts = Counter(m.group(0).lower() for m in HEX_COLOR_RE.finditer(style_blob))
    func_colors = sorted({m.group(0) for m in FUNC_COLOR_RE.finditer(style_blob)})[:25]

    fonts: set[str] = set()
    for m in FONT_FAMILY_RE.finditer(style_blob):
        fonts.update(_clean_font_names(m.group(1)))
    for res in inspector.external_resources:
        for fam in GOOGLE_FONT_FAMILY_RE.findall(res["url"]):
            for group in fam.split(","):
                for part in group.split("|"):
                    cleaned = part.split(":")[0].replace("+", " ").strip()
                    if cleaned:
                        fonts.add(cleaned)

    tw_configs = [
        " ".join(m.group(1).split())[:600] for m in TAILWIND_CONFIG_RE.finditer("\n".join(inspector.scripts))
    ]
    visible_text = " ".join(inspector.text_chunks)
    fake_metrics = sorted({m.group(0).strip() for m in FAKE_METRIC_RE.finditer(visible_text)})
    unbacked_forms = [
        f for f in inspector.forms if f["action"] in {"", "#"} or f["action"].startswith("javascript:")
    ]

    return {
        "file": label,
        "bytes": len(raw),
        "html_sha256": sha256,
        "title": inspector.title,
        "landmarks": dict(inspector.landmarks),
        "headings": inspector.headings[:40],
        "top_hex_colors": [{"hex": c, "count": n} for c, n in hex_counts.most_common(20)],
        "functional_colors": func_colors,
        "detected_fonts": sorted(f for f in fonts if f),
        "tailwind_configs": tw_configs,
        "sanitization_flags": {
            "cdn_dependencies": sorted(set(inspector.cdn_dependencies)),
            "external_resource_count": len(inspector.external_resources),
            "placeholder_link_count": len(inspector.placeholder_links),
            "external_image_count": len(inspector.external_images),
            "missing_alt_image_count": inspector.missing_alt_count,
            "unbacked_form_count": len(unbacked_forms),
            "prototype_data_paths": sorted(set(inspector.prototype_routes)),
            "suspect_hardcoded_metrics": fake_metrics,
        },
    }


def audit_target(target: Path) -> dict[str, object]:
    if target.is_file():
        html_files = [target]
        base = target.parent
    elif target.is_dir():
        html_files = sorted(
            p for p in target.rglob("*") if p.is_file() and p.suffix.lower() in {".html", ".htm"}
        )
        base = target
    else:
        raise FileNotFoundError(f"Path not found: {target}")

    screens = [
        analyze_html_bytes(p.read_bytes(), p.relative_to(base).as_posix() if p != target else p.name)
        for p in html_files
    ]
    shared_hex = Counter()
    shared_fonts: set[str] = set()
    all_cdns: set[str] = set()
    for sc in screens:
        for entry in sc["top_hex_colors"]:  # type: ignore[index]
            shared_hex[entry["hex"]] += entry["count"]
        shared_fonts.update(sc["detected_fonts"])  # type: ignore[arg-type]
        all_cdns.update(sc["sanitization_flags"]["cdn_dependencies"])  # type: ignore[index]

    return {
        "screen_count": len(screens),
        "shared_palette": [{"hex": c, "count": n} for c, n in shared_hex.most_common(20)],
        "shared_fonts": sorted(shared_fonts),
        "unique_cdn_dependencies": sorted(all_cdns),
        "screens": screens,
    }


class _SelfTests(unittest.TestCase):
    def test_detects_tokens_cdns_tailwind_and_prototype_hazards(self) -> None:
        sample = b"""<!doctype html>
        <html>
        <head>
          <title>Stitch Sample Home</title>
          <script src="https://cdn.tailwindcss.com?plugins=forms"></script>
          <link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Space+Grotesk:wght@700&family=Inter:wght@400">
          <script>
            tailwind.config = { theme: { extend: { colors: { primary: '#091426', surface: '#f7f9fb' } } } };
          </script>
          <style>body { font-family: 'Inter', sans-serif; color: #191c1e; background: rgb(247, 249, 251); }</style>
        </head>
        <body>
          <header><nav><a href="#" data-path="/docs">Docs</a></nav></header>
          <main>
            <section>
              <h1>Modern Rust CMS</h1>
              <p>Trusted by 1,840+ subscribers with 100/100 Lighthouse score.</p>
              <img src="https://lh3.googleusercontent.com/sample.png?token=secret123">
              <form action="#"><input type="email"></form>
            </section>
          </main>
          <footer>Footer</footer>
        </body>
        </html>"""
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "home.html"
            p.write_bytes(sample)
            report = audit_target(Path(tmp))

        self.assertEqual(report["screen_count"], 1)
        self.assertIn("Space Grotesk", report["shared_fonts"])
        self.assertIn("Inter", report["shared_fonts"])
        screen = report["screens"][0]
        self.assertEqual(screen["title"], "Stitch Sample Home")
        self.assertEqual(screen["headings"][0], {"level": "h1", "text": "Modern Rust CMS"})
        flags = screen["sanitization_flags"]
        self.assertEqual(flags["placeholder_link_count"], 1)
        self.assertEqual(flags["external_image_count"], 1)
        self.assertEqual(flags["missing_alt_image_count"], 1)
        self.assertEqual(flags["unbacked_form_count"], 1)
        self.assertEqual(flags["prototype_data_paths"], ["/docs"])
        self.assertTrue(any("cdn.tailwindcss.com" in u for u in flags["cdn_dependencies"]))
        self.assertTrue(len(screen["tailwind_configs"]) == 1)
        self.assertTrue(len(flags["suspect_hardcoded_metrics"]) >= 1)
        # Ensure query secrets on external resources are never echoed into report JSON.
        serialized = json.dumps(report)
        self.assertNotIn("secret123", serialized)

    def test_windows_cp1252_stdout_utf8_no_crash(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            html_file = Path(tmp) / "vi.html"
            html_file.write_text("<h1>Thiết kế Tiếng Việt — 1440×900</h1>", encoding="utf-8")
            env = {**os.environ, "PYTHONUTF8": "0", "PYTHONIOENCODING": "cp1252"}
            proc = subprocess.run(
                [sys.executable, str(Path(__file__).resolve()), "--html", str(html_file)],
                env=env,
                capture_output=True,
                check=False,
            )
            self.assertEqual(proc.returncode, 0, proc.stderr.decode("utf-8", errors="replace"))
            out = proc.stdout.decode("utf-8", errors="replace")
            self.assertIn("Thiết kế Tiếng Việt", out)


def main(argv: list[str] | None = None) -> int:
    for _stream in (sys.stdout, sys.stderr):
        if hasattr(_stream, "reconfigure"):
            _stream.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="Analyze Stitch HTML exports for OpenDash theme conversion.")
    parser.add_argument("--html", help="Path to an exported Stitch HTML file or directory.")
    parser.add_argument("--json", action="store_true", help="Emit JSON output (default format).")
    parser.add_argument("--self-test", action="store_true", help="Run built-in unit tests.")
    args = parser.parse_args(argv)

    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(_SelfTests)
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if result.wasSuccessful() else 1

    if not args.html:
        parser.error("--html <file-or-dir> or --self-test is required.")

    report = audit_target(Path(args.html))
    print(json.dumps(report, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
