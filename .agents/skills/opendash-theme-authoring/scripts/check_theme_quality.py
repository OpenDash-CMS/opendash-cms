#!/usr/bin/env python3
"""Static quality & contract validator for OpenDash Theme V1 folders and .zip archives (Python 3.11+ stdlib).

Catches common AI theme-generation pitfalls before or alongside `opendash check theme`:
- Unknown or missing `theme.json` (`ThemeManifest`) keys
- `theme_id` and block slug `<= 64` kebab-case rule + max `256` custom `blocks/`
- Valid block leaf structure (`block.json`, `render.html`, `<helper>.html` partials only)
- Bidirectional `functions` (`<= 2 MiB`) in `theme.json` <-> `functions.js` + Boa non-ES-module check
- `blocks/*/block.json` (`BlockSchema`) keys, `<theme_id>/<slug>` ID, reserved field keys, loop compatibility
- `<!-- od:layout {"key":"main"} -->` container placement and balanced HTML/MiniJinja invariants
- `template-part/*.html` no `<!doctype>`/`<html>` + `"blocks"` part format check
- `templates/plugins/<plugin_id>/*.html` package ID, subpath safety, no `od:layout`, and zero CDN check
- `patterns/*.json` naming, schema, and all 22 `ThemePattern`-disallowed `core/*` blocks
- Asset path grammar (`valid_theme_asset_path`), unauthorized external CDN asset loads, package ceilings (`64 MiB` ZIP, `4096` files, `128 MiB`, `100x` ratio), case-folding collisions, `icons/*.svg` (`128 KiB`, max `1024`),
  `.gltf`/`.json`/`.webmanifest`/`.map` JSON syntax, SVG XSS sanitization, and binary polyglot rejection

Usage:
  python3 check_theme_quality.py <theme_dir_or_zip> [--opendash-bin <path>] [--json]
  python3 check_theme_quality.py --self-test
"""

from __future__ import annotations

import argparse
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
from urllib.parse import urlsplit
import zipfile

MANIFEST_KEYS = {
    "manifest_version",
    "theme_id",
    "name",
    "version",
    "default_locale",
    "text_domain",
    "templates",
    "parts",
    "part_formats",
    "part_editor",
    "page_layouts",
    "patterns",
    "assets",
    "styles",
    "scripts",
    "options",
    "menus",
    "sample",
    "declarations",
    "field_groups",
    "admin_extensions",
    "description",
    "author",
    "homepage",
    "license",
    "tags",
    "screenshot",
    "core_tailwind",
    "tailwind",
    "recent_posts_limit",
    "functions",
    "design_tokens",
    "block_field_sets",
}

BLOCK_SCHEMA_KEYS = {
    "schema_version",
    "id",
    "title",
    "category",
    "icon",
    "render",
    "supports_children",
    "allowed_parents",
    "allowed_children",
    "allowed_contexts",
    "default_children",
    "presets",
    "fields",
}

BLOCK_CATEGORIES = {
    "layout",
    "media",
    "interactive",
    "content",
    "marketing",
    "template",
    "plugin",
}

RESERVED_BLOCK_FIELD_KEYS = {
    "children_html",
    "children_meta",
    "parent_ctx",
    "site_options",
}

DISALLOWED_LOOP_FIELD_TYPES = {
    "repeater",
    "richtext",
    "gallery",
    "entry_ref",
    "term_ref",
}

FIELD_SET_DIRECTIVE_KEYS = {
    "use_field_set",
    "flatten",
    "key",
    "label",
    "open_by_default",
    "pick",
    "omit",
    "defaults",
    "conditions",
    "field_conditions",
    "field_css_vars",
}

# Exact 20 core/* field sets: (all_keys, loop_disallowed_keys, scoped_disallowed_keys)
CORE_FIELD_SETS_META: dict[str, tuple[set[str], set[str], set[str]]] = {
    "core/entry_query": (
        {"query_mode", "include_ids", "type_key", "taxonomy_key", "term_ids", "include_descendants", "exclude_ids", "exclude_current", "sort", "limit", "offset"},
        {"include_ids", "type_key", "taxonomy_key", "term_ids", "exclude_ids"},
        set(),
    ),
    "core/product_query": (
        {"query_mode", "include_ids", "category_ids", "tag_ids", "exclude_ids", "on_sale_only", "in_stock_only", "sort", "limit", "offset"},
        {"include_ids", "category_ids", "tag_ids", "exclude_ids"},
        set(),
    ),
    "core/term_query": (
        {"query_mode", "taxonomy_key", "include_ids", "parent_only", "hide_empty", "limit"},
        {"taxonomy_key", "include_ids"},
        set(),
    ),
    "core/product_target": (
        {"source_mode", "product_id"},
        {"product_id"},
        set(),
    ),
    "core/grid_layout": ({"columns", "gap"}, set(), {"columns", "gap"}),
    "core/carousel_controls": (
        {"slides_per_view", "gap", "show_arrows", "show_dots", "loop", "autoplay_seconds"},
        set(),
        {"slides_per_view", "gap"},
    ),
    "core/flex_alignment": (
        {"direction", "wrap", "justify", "align", "gap"},
        set(),
        {"direction", "gap"},
    ),
    "core/box_spacing": ({"padding", "margin"}, set(), {"padding", "margin"}),
    "core/box_surface": (
        {"surface", "tone", "bg_color", "radius", "hover_effect"},
        set(),
        {"bg_color"},
    ),
    "core/background_media": (
        {"bg_color", "bg_gradient", "bg_image", "bg_video", "bg_overlay", "bg_focal_x", "bg_focal_y", "text_scheme"},
        set(),
        set(),
    ),
    "core/motion_reveal": ({"reveal", "reveal_delay"}, set(), set()),
    "core/section_header": (
        {"eyebrow", "heading", "heading_tag", "description", "align", "cta"},
        set(),
        set(),
    ),
    "core/typography_style": (
        {"size", "weight", "font_family", "align", "color", "max_lines"},
        set(),
        {"size", "align"},
    ),
    "core/cta_button": (
        {"link", "variant", "size", "radius", "icon", "icon_pos"},
        set(),
        set(),
    ),
    "core/media_frame": ({"aspect_ratio", "object_fit", "radius"}, set(), set()),
    "core/product_card_display": (
        {"aspect_ratio", "show_category", "show_rating", "show_badges", "show_quick_add", "card_surface"},
        set(),
        set(),
    ),
    "core/entry_card_display": (
        {"show_image", "aspect_ratio", "show_taxonomy", "show_date", "show_author", "show_reading_time", "show_excerpt", "excerpt_lines", "readmore_label"},
        set(),
        set(),
    ),
    "core/taxonomy_filter_bar": (
        {"show_taxonomy_filter", "filter_taxonomy", "filter_all_label", "filter_all_url", "filter_hide_empty"},
        {"filter_taxonomy"},
        set(),
    ),
    "core/pagination_controls": (
        {"pagination_mode", "prev_label", "next_label", "align", "appearance"},
        set(),
        {"align"},
    ),
    "core/empty_fallback": ({"hide_if_empty", "empty_message"}, set(), set()),
}

PATTERN_KEYS = {
    "schema_version",
    "blocks",
    "title",
    "category",
    "description",
    "preview_asset",
}

# Core blocks rejected by BuilderContextTarget::ThemePattern (core/template-part & core/html are allowed)
PATTERN_DISALLOWED_CORE_BLOCKS = {
    "core/list",
    "core/contact-form",
    "core/archive-description",
    "core/archive-featured-image",
    "core/archive-loop",
    "core/archive-pagination",
    "core/archive-title",
    "core/entry-content",
    "core/entry-excerpt",
    "core/entry-featured-image",
    "core/entry-field",
    "core/entry-meta",
    "core/entry-nav",
    "core/entry-related",
    "core/entry-terms",
    "core/entry-title",
    "core/breadcrumbs",
    "core/language-switcher",
    "core/menu",
    "core/pattern-ref",
    "core/search-results",
    "core/site-brand",
    "core/toc",
    "core/related-products",
    "core/product-reviews",
}

COMMERCE_OVERRIDE_SLUGS = {
    "shop.html",
    "taxonomy-product.html",
    "cart.html",
    "checkout.html",
    "order-received.html",
    "order-lookup.html",
    "account.html",
    "account-orders.html",
    "download-claim.html",
}

BUILTIN_CORE_BLOCKS = {
    "core/accordion",
    "core/accordion-item",
    "core/archive-description",
    "core/archive-featured-image",
    "core/archive-loop",
    "core/archive-pagination",
    "core/archive-title",
    "core/badge",
    "core/banner",
    "core/breadcrumbs",
    "core/button",
    "core/card",
    "core/cart-badge",
    "core/column",
    "core/contact-form",
    "core/countdown",
    "core/divider",
    "core/embed",
    "core/entry-content",
    "core/entry-excerpt",
    "core/entry-featured-image",
    "core/entry-field",
    "core/entry-meta",
    "core/entry-nav",
    "core/entry-related",
    "core/entry-terms",
    "core/entry-title",
    "core/feature-list",
    "core/gallery",
    "core/heading",
    "core/html",
    "core/icon",
    "core/image",
    "core/language-switcher",
    "core/list",
    "core/logo-strip",
    "core/loop-item",
    "core/menu",
    "core/mini-cart",
    "core/pattern-ref",
    "core/popup",
    "core/pricing-card",
    "core/product-buy-box",
    "core/product-categories",
    "core/product-gallery",
    "core/product-list",
    "core/product-reviews",
    "core/product-search",
    "core/related-products",
    "core/row",
    "core/search-form",
    "core/search-results",
    "core/section",
    "core/site-brand",
    "core/slide",
    "core/slider",
    "core/social-follow",
    "core/social-share",
    "core/spacer",
    "core/spec-list",
    "core/stack",
    "core/stats",
    "core/tab-panel",
    "core/tabs",
    "core/template-part",
    "core/testimonial",
    "core/text",
    "core/toc",
    "core/video",
}

LEGACY_CORE_BLOCK_ALIASES = {
    "core/product-grid": "core/product-list",
}

MAX_THEME_ZIP_BYTES = 64 * 1024 * 1024
MAX_ZIP_EXPANSION_RATIO = 100
MAX_THEME_FILES = 4096
MAX_THEME_DECODED_BYTES = 128 * 1024 * 1024
MAX_THEME_TEMPLATE_TEXT_BYTES = 2 * 1024 * 1024
MAX_THEME_ASSET_CODE_BYTES = 8 * 1024 * 1024
MAX_ACTIVE_ASSET_BYTES = 512 * 1024
MAX_THEME_BINARY_BYTES = 16 * 1024 * 1024
MAX_FUNCTIONS_JS_BYTES = 2 * 1024 * 1024
MAX_CUSTOM_THEME_ICONS = 1024
MAX_CUSTOM_ICON_SVG_BYTES = 128 * 1024

CODE_ASSET_EXTS = {"css", "js", "mjs", "json", "map", "gltf"}
ACTIVE_ASSET_EXTS = {"svg", "webmanifest"}
BINARY_ASSET_EXTS = {
    "png",
    "jpg",
    "jpeg",
    "webp",
    "gif",
    "avif",
    "ico",
    "woff2",
    "woff",
    "ttf",
    "otf",
    "mp4",
    "webm",
    "mp3",
    "wav",
    "ogg",
    "glb",
    "pdf",
}

ALLOWED_ASSET_EXTS = CODE_ASSET_EXTS | ACTIVE_ASSET_EXTS | BINARY_ASSET_EXTS | {"txt"}

IGNORED_DEV_DIRS = {
    "node_modules",
    "src",
    "dist",
    "target",
    ".git",
    ".vscode",
    ".idea",
    ".next",
    ".nuxt",
    ".cache",
}
PROTECTED_CONTRACT_PREFIXES = (
    "assets/",
    "blocks/",
    "template-part/",
    "page-layouts/",
    "patterns/",
    "languages/",
    "icons/",
    "templates/",
)
IGNORED_ROOT_BUILD_FILES = {
    "package.json",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lockb",
    "bun.lock",
    "tsconfig.json",
    "jsconfig.json",
    ".ds_store",
    "thumbs.db",
}
IGNORED_ROOT_BUILD_PREFIXES = (
    "tailwind.config.",
    "postcss.config.",
    "vite.config.",
    "webpack.config.",
    "eslint.config.",
    "prettier.config.",
    "build",
)
IGNORED_ROOT_EXTENSIONS = {
    "mjs",
    "ts",
    "mts",
    "cts",
    "cjs",
    "sh",
    "py",
    "rb",
    "php",
    "yml",
    "yaml",
    "toml",
    "lock",
    "log",
    "map",
    "swp",
    "swo",
    "bak",
}

VOID_HTML_TAGS = {
    "area",
    "base",
    "br",
    "col",
    "embed",
    "hr",
    "img",
    "input",
    "link",
    "meta",
    "param",
    "source",
    "track",
    "wbr",
}

PACKAGE_ID_RE = re.compile(r"^[a-z0-9][a-z0-9_-]{1,62}$")
CANONICAL_PACKAGE_ID_RE = re.compile(r"^[a-z0-9][a-z0-9-]{1,62}[a-z0-9]$")
KEBAB_64_RE = re.compile(r"^[a-z0-9][a-z0-9-]{1,63}$")
SNAKE_KEY_RE = re.compile(r"^[a-z0-9][a-z0-9_]*$")
BLOCK_HELPER_STEM_RE = re.compile(r"^[a-z0-9_-]+$")
CUSTOM_ICON_NAME_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,63}$")
LOWER_SAFE_SEG_RE = re.compile(r"^[a-z0-9_-]+$")
LOWER_SAFE_FILE_RE = re.compile(r"^[a-z0-9_.-]+$")
ASSET_DIR_SEG_RE = re.compile(r"^[A-Za-z0-9_-]+$")
ASSET_FILE_SEG_RE = re.compile(r"^[A-Za-z0-9_.-]+$")
CSS_EXTERNAL_URL_RE = re.compile(
    r"""(?:@import\s+(?:url\()?|\burl\()\s*['"]?(https?://[^'")\s]+)""",
    re.I,
)
JS_STRING_OR_COMMENT_RE = re.compile(
    r"""//[^\n]*|/\*[\s\S]*?\*/|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`"""
)
JS_MODULE_SYNTAX_RE = re.compile(r"(?m)^\s*(?:export\b|import\s+[\w*{])")
SVG_EVENT_ATTR_RE = re.compile(r"\son[a-z]+\s*=", re.I)
HTML_POLYGLOT_PREFIXES = (b"<!doctype", b"<html", b"<script", b"<iframe", b"<body")
CORE_BLOCK_COMMENT_RE = re.compile(r"<!--\s*/?od:(core/[a-z0-9-]+)(?=[\s{/]|-->)")
STYLE_TAG_RE = re.compile(r"<style\b[^>]*>([\s\S]*?)</style>", re.I)
PLURAL_DESIGN_TOKEN_RE = re.compile(r"--od-(colors|fonts|radii|spacings|shadows)-[a-z0-9_-]+")


def is_ignored_theme_entry(rel_posix: str, is_dir: bool = False) -> bool:
    norm = rel_posix.strip("/")
    if not norm:
        return False
    name = norm.rsplit("/", 1)[-1]
    name_lower = name.lower()
    if not is_dir and name_lower in {".ds_store", "thumbs.db", "desktop.ini"}:
        return True
    top = norm.split("/", 1)[0]
    if any(norm.startswith(prefix) for prefix in PROTECTED_CONTRACT_PREFIXES):
        return False
    if top.startswith(".") or name.startswith("."):
        return True
    if top in IGNORED_DEV_DIRS and (is_dir or "/" in norm):
        return True
    if is_dir or "/" in norm:
        return False
    if (
        name_lower in {"readme.md", "changelog.md", "license", "license.md", "license.txt"}
        or name_lower.endswith(".md")
        or name_lower.endswith(".txt")
        or name_lower in IGNORED_ROOT_BUILD_FILES
    ):
        return True
    if (
        name_lower != "functions.js"
        and any(name_lower.startswith(p) for p in IGNORED_ROOT_BUILD_PREFIXES)
        and name_lower.endswith((".js", ".mjs", ".cjs", ".ts"))
    ):
        return True
    if "." in name_lower and name_lower.rsplit(".", 1)[1] in IGNORED_ROOT_EXTENSIONS:
        return True
    return False


def check_case_folding_collisions(rel_paths: list[str]) -> list[str]:
    seen_lower: dict[str, str] = {}
    errs: list[str] = []
    for rel in rel_paths:
        if is_ignored_theme_entry(rel, is_dir=False):
            continue
        low = rel.lower()
        if low in seen_lower:
            errs.append(f"{rel}: path collides with '{seen_lower[low]}' under ASCII case-folding")
        else:
            seen_lower[low] = rel
    return errs


def _valid_canonical_package_id(value: str) -> bool:
    return (
        3 <= len(value) <= 64
        and value not in {"core", "legacy"}
        and bool(CANONICAL_PACKAGE_ID_RE.fullmatch(value))
    )


def _valid_safe_lower_rel_path(rel_posix: str) -> bool:
    if not rel_posix or rel_posix.startswith("/") or ".." in rel_posix:
        return False
    parts = rel_posix.split("/")
    for seg in parts[:-1]:
        if not seg or seg.startswith(".") or not LOWER_SAFE_SEG_RE.fullmatch(seg):
            return False
    leaf = parts[-1]
    return bool(leaf) and not leaf.startswith(".") and ".." not in leaf and bool(LOWER_SAFE_FILE_RE.fullmatch(leaf))


def _valid_custom_icon_name(stem: str) -> bool:
    return bool(CUSTOM_ICON_NAME_RE.fullmatch(stem)) and not stem.endswith("-") and "--" not in stem


def _is_valid_block_helper_html(leaf: str) -> bool:
    if not leaf.endswith(".html") or leaf == "render.html" or "/" in leaf:
        return False
    stem = leaf[: -len(".html")]
    return bool(stem) and not stem.startswith(".") and bool(BLOCK_HELPER_STEM_RE.fullmatch(stem))


def _check_svg_xss(rel: str, src: str, max_bytes: int, errors: list[str]) -> None:
    if "\0" in src:
        errors.append(f"{rel}: SVG asset cannot contain NUL bytes")
        return
    raw_len = len(src.encode("utf-8"))
    if raw_len > max_bytes or not src.strip():
        errors.append(f"{rel}: SVG asset is empty or exceeds {max_bytes} byte limit ({raw_len} bytes)")
        return
    low = src.lower()
    for forbidden in ("<script", "</script", "<foreignobject", "javascript:", "vbscript:"):
        if forbidden in low:
            errors.append(f"{rel}: SVG asset contains forbidden active markup ({forbidden})")
    if SVG_EVENT_ATTR_RE.search(low):
        errors.append(f"{rel}: SVG asset cannot contain inline on* event handler attributes")


def valid_theme_asset_path(rel_posix: str) -> bool:
    if not rel_posix.startswith("assets/"):
        return False
    sub = rel_posix[len("assets/") :]
    if not sub or len(sub) > 240 or not sub.isascii():
        return False
    parts = sub.split("/")
    for seg in parts[:-1]:
        if not seg or not ASSET_DIR_SEG_RE.fullmatch(seg):
            return False
    leaf = parts[-1]
    if not leaf or leaf.startswith(".") or ".." in leaf or not ASSET_FILE_SEG_RE.fullmatch(leaf):
        return False
    if "." not in leaf:
        return False
    stem, ext = leaf.rsplit(".", 1)
    return bool(stem) and ext.lower() in ALLOWED_ASSET_EXTS


class _LayoutAndAssetHTMLValidator(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=False)
        self.stack: list[str] = []
        self.main_open_count = 0
        self.main_unclosed = False
        self.layout_opens: list[tuple[int, str, list[str]]] = []
        self.layout_closes: list[tuple[int, list[str]]] = []
        self.external_loads: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        t = tag.lower()
        attr_map = {k.lower(): (v or "") for k, v in attrs}
        if t == "script":
            src = attr_map.get("src", "").strip()
            if src.startswith(("http://", "https://")):
                self.external_loads.append(f"<script src='{urlsplit(src).netloc}'>")
        elif t == "link":
            rel = attr_map.get("rel", "").lower()
            href = attr_map.get("href", "").strip()
            if href.startswith(("http://", "https://")) and any(
                k in rel for k in ("stylesheet", "preconnect", "preload", "font")
            ):
                self.external_loads.append(f"<link rel='{rel}' href='{urlsplit(href).netloc}'>")
        elif t == "img":
            src = attr_map.get("src", "").strip()
            if src.startswith(("http://", "https://")):
                self.external_loads.append(f"<img src='{urlsplit(src).netloc}'>")

        if t == "main":
            self.main_open_count += 1
        if t not in VOID_HTML_TAGS:
            self.stack.append(t)

    def handle_endtag(self, tag: str) -> None:
        t = tag.lower()
        if t in VOID_HTML_TAGS:
            return
        if t in self.stack:
            while self.stack:
                popped = self.stack.pop()
                if popped == t:
                    break

    def handle_comment(self, data: str) -> None:
        stripped = data.strip()
        line = self.getpos()[0]
        if stripped.startswith("od:layout"):
            payload = stripped[len("od:layout") :].strip()
            self.layout_opens.append((line, payload, list(self.stack)))
        elif stripped == "/od:layout":
            self.layout_closes.append((line, list(self.stack)))


RAWTEXT_HTML_TAGS = {"script", "style", "textarea", "title"}


def _check_plural_design_tokens(rel: str, css_text: str, warnings: list[str] | None) -> None:
    if warnings is None:
        return
    found: list[str] = []
    for m in PLURAL_DESIGN_TOKEN_RE.finditer(css_text):
        tok = m.group(0)
        if tok not in found:
            found.append(tok)
    if found:
        warnings.append(
            f"{rel}: plural design token CSS variable {found[0]} detected; OpenDash compiles singular '--od-{{color,font,radius,spacing,shadow}}-*' variables"
        )


def _check_html_layout_and_cdns(
    rel: str, text: str, errors: list[str], warnings: list[str] | None = None
) -> None:
    parser = _LayoutAndAssetHTMLValidator()
    parser.feed(text)
    for ext in parser.external_loads:
        errors.append(f"{rel}: external runtime resource load detected ({ext}); self-host under assets/ instead")

    seen_bad_core: set[str] = set()
    seen_legacy_core: set[str] = set()
    for m in CORE_BLOCK_COMMENT_RE.finditer(text):
        bid = m.group(1)
        canonical = LEGACY_CORE_BLOCK_ALIASES.get(bid)
        if canonical:
            if warnings is not None and bid not in seen_legacy_core:
                seen_legacy_core.add(bid)
                warnings.append(
                    f"{rel}: legacy core block '{bid}' is deprecated; migrate to '{canonical}'"
                )
            continue
        if bid not in BUILTIN_CORE_BLOCKS and bid not in seen_bad_core:
            seen_bad_core.add(bid)
            errors.append(f"{rel}: unknown core block '{bid}' in serialized <!-- od:... --> markup")

    for style_match in STYLE_TAG_RE.finditer(text):
        _check_plural_design_tokens(rel, style_match.group(1), warnings)

    if not parser.layout_opens and not parser.layout_closes:
        return

    if len(parser.layout_opens) != 1 or len(parser.layout_closes) != 1:
        errors.append(
            f"{rel}: expected exactly 1 <!-- od:layout {{\"key\":\"main\"}} --> and 1 <!-- /od:layout -->"
        )
        return

    line, payload, open_stack = parser.layout_opens[0]
    _, close_stack = parser.layout_closes[0]
    try:
        parsed = json.loads(payload)
    except json.JSONDecodeError:
        errors.append(f"{rel}:{line}: invalid JSON in <!-- od:layout {payload} -->")
        return

    if parsed != {"key": "main"}:
        errors.append(f"{rel}:{line}: <!-- od:layout --> only permits {{\"key\":\"main\"}}, got {parsed}")
    if any(t in RAWTEXT_HTML_TAGS for t in open_stack):
        errors.append(
            f"{rel}:{line}: <!-- od:layout {{\"key\":\"main\"}} --> cannot sit inside rawtext element {open_stack}"
        )
    if open_stack != close_stack:
        errors.append(
            f"{rel}:{line}: <!-- od:layout --> open/close markers cross unbalanced HTML tags ({open_stack} vs {close_stack})"
        )

    # Guard against split MiniJinja control blocks crossing open/close markers (PR #690 allows full block wrapping!)
    idx_open = text.find("<!-- od:layout")
    idx_close = text.find("<!-- /od:layout -->")
    if idx_open >= 0 and idx_close > idx_open:
        inner = text[idx_open:idx_close]
        delta_if = len(re.findall(r"\{%-?\s*if\b", inner)) - len(re.findall(r"\{%-?\s*endif\b", inner))
        delta_for = len(re.findall(r"\{%-?\s*for\b", inner)) - len(re.findall(r"\{%-?\s*endfor\b", inner))
        if delta_if != 0 or delta_for != 0:
            errors.append(
                f"{rel}:{line}: <!-- od:layout --> splits an unbalanced MiniJinja control block across open/close markers"
            )


def _retained_theme_set_fields(
    rel: str,
    raw_fields: list[object],
    pick: object,
    omit: object,
    errors: list[str],
) -> list[object]:
    if pick is not None and omit is not None:
        errors.append(f"{rel}: 'pick' and 'omit' on use_field_set are mutually exclusive")
        return raw_fields
    if pick is not None:
        if not isinstance(pick, list) or len(pick) == 0 or not all(isinstance(k, str) for k in pick):
            errors.append(f"{rel}: 'pick' must be a non-empty list of field keys")
            return raw_fields
        pick_set = set(pick)
        return [
            f
            for f in raw_fields
            if not isinstance(f, dict)
            or f.get("use_field_set") is not None
            or f.get("type") in {"tab", "accordion", "message"}
            or f.get("key") in pick_set
        ]
    if omit is not None:
        if not isinstance(omit, list) or not all(isinstance(k, str) for k in omit):
            errors.append(f"{rel}: 'omit' must be a list of field keys")
            return raw_fields
        omit_set = set(omit)
        return [
            f
            for f in raw_fields
            if not isinstance(f, dict) or f.get("key") not in omit_set
        ]
    return raw_fields


def _walk_fields_for_block_rules(
    rel: str,
    fields: list[object],
    is_loop_target: bool,
    errors: list[str],
    theme_id: str = "",
    theme_sets: dict[str, object] | None = None,
    in_repeater: bool = False,
    visited_sets: frozenset[str] = frozenset(),
) -> None:
    for item in fields:
        if not isinstance(item, dict):
            continue
        use_set = item.get("use_field_set")
        if use_set is not None:
            if not isinstance(use_set, str) or "/" not in use_set:
                errors.append(f"{rel}: 'use_field_set' must use '<owner>/<set_key>' format")
                continue
            unknown_dir = sorted(set(item.keys()) - FIELD_SET_DIRECTIVE_KEYS)
            if unknown_dir:
                errors.append(f"{rel}: unknown use_field_set directive keys {unknown_dir} on '{use_set}'")
            owner, set_key = use_set.split("/", 1)
            if not (owner == "core" or (theme_id and owner == theme_id)) or not SNAKE_KEY_RE.fullmatch(set_key):
                errors.append(f"{rel}: invalid 'use_field_set' reference '{use_set}'")
                continue
            flatten = bool(item.get("flatten", False))
            skey = item.get("key")
            if flatten:
                if skey is not None:
                    errors.append(f"{rel}: flattened use_field_set '{use_set}' forbids 'key'")
                if in_repeater and item.get("label") is not None:
                    errors.append(f"{rel}: flattened use_field_set '{use_set}' with 'label' is forbidden inside repeater")
            else:
                if not isinstance(skey, str) or not SNAKE_KEY_RE.fullmatch(skey):
                    errors.append(f"{rel}: scoped use_field_set '{use_set}' requires a valid snake_case 'key'")
                elif skey in RESERVED_BLOCK_FIELD_KEYS or skey.startswith("od_fs_"):
                    errors.append(f"{rel}: scoped use_field_set key '{skey}' is reserved")
                for forbidden in ("field_css_vars", "field_conditions", "open_by_default"):
                    if item.get(forbidden) is not None:
                        errors.append(f"{rel}: scoped use_field_set '{use_set}' forbids '{forbidden}' when flatten=false")
            pick = item.get("pick")
            omit = item.get("omit")
            if owner == "core":
                meta = CORE_FIELD_SETS_META.get(use_set)
                if meta is None:
                    errors.append(f"{rel}: unknown core field set '{use_set}'")
                    continue
                all_keys, loop_disallowed, scoped_disallowed = meta
                if pick is not None and omit is not None:
                    errors.append(f"{rel}: 'pick' and 'omit' on '{use_set}' are mutually exclusive")
                    retained = set(all_keys)
                elif pick is not None:
                    if not isinstance(pick, list) or not pick or not all(isinstance(k, str) for k in pick):
                        errors.append(f"{rel}: 'pick' on '{use_set}' must be a non-empty list of keys")
                        retained = set(all_keys)
                    else:
                        bad_k = sorted(set(pick) - all_keys)
                        if bad_k:
                            errors.append(f"{rel}: unknown pick keys {bad_k} on '{use_set}'")
                        retained = all_keys & set(pick)
                elif omit is not None:
                    if not isinstance(omit, list) or not all(isinstance(k, str) for k in omit):
                        errors.append(f"{rel}: 'omit' on '{use_set}' must be a list of keys")
                        retained = set(all_keys)
                    else:
                        bad_k = sorted(set(omit) - all_keys)
                        if bad_k:
                            errors.append(f"{rel}: unknown omit keys {bad_k} on '{use_set}'")
                        retained = all_keys - set(omit)
                else:
                    retained = set(all_keys)
                if not flatten and (retained & scoped_disallowed):
                    bad_scoped = sorted(retained & scoped_disallowed)
                    errors.append(
                        f"{rel}: scoped use_field_set '{use_set}' retains responsive/css_var fields {bad_scoped} which require flatten=true"
                    )
                if is_loop_target and (retained & loop_disallowed):
                    errors.append(f"{rel}: loop_item-compatible block cannot use field set '{use_set}'")
            elif owner != "core" and isinstance(theme_sets, dict):
                if use_set in visited_sets:
                    errors.append(f"{rel}: cyclic use_field_set reference '{use_set}'")
                    continue
                t_decl = theme_sets.get(set_key)
                if isinstance(t_decl, dict) and isinstance(t_decl.get("fields"), list):
                    sub_fields = _retained_theme_set_fields(rel, t_decl["fields"], pick, omit, errors)
                    if not flatten:
                        for rf in sub_fields:
                            if isinstance(rf, dict) and (rf.get("responsive") or rf.get("css_var") is not None):
                                errors.append(
                                    f"{rel}: scoped use_field_set '{use_set}' retains responsive/css_var field '{rf.get('key')}' requiring flatten=true"
                                )
                    _walk_fields_for_block_rules(
                        rel,
                        sub_fields,
                        is_loop_target,
                        errors,
                        theme_id,
                        theme_sets,
                        in_repeater,
                        visited_sets | {use_set},
                    )
            continue
        key = item.get("key")
        ftype = item.get("type")
        if isinstance(key, str) and (key in RESERVED_BLOCK_FIELD_KEYS or key.startswith("od_fs_")):
            errors.append(f"{rel}: field key '{key}' is reserved by OpenDash template engine")
        if is_loop_target:
            if ftype in DISALLOWED_LOOP_FIELD_TYPES or item.get("options_source") is not None:
                errors.append(
                    f"{rel}: loop_item-compatible block cannot use field '{key}' of type '{ftype}' or options_source"
                )
        sub = item.get("fields")
        if isinstance(sub, list):
            _walk_fields_for_block_rules(
                rel,
                sub,
                is_loop_target,
                errors,
                theme_id,
                theme_sets,
                in_repeater or ftype == "repeater",
                visited_sets,
            )


def _walk_pattern_blocks(
    rel: str, nodes: object, errors: list[str], warnings: list[str] | None = None
) -> None:
    if not isinstance(nodes, list):
        errors.append(f"{rel}: 'blocks' must be an array")
        return
    for node in nodes:
        if not isinstance(node, dict):
            errors.append(f"{rel}: block node must be an object")
            continue
        bid = node.get("block_id")
        if isinstance(bid, str):
            canonical = LEGACY_CORE_BLOCK_ALIASES.get(bid)
            if canonical:
                if warnings is not None:
                    warnings.append(
                        f"{rel}: legacy core block '{bid}' is deprecated; migrate to '{canonical}'"
                    )
            elif bid.startswith("core/") and bid not in BUILTIN_CORE_BLOCKS:
                errors.append(f"{rel}: unknown core block '{bid}'")
            elif bid in PATTERN_DISALLOWED_CORE_BLOCKS:
                errors.append(
                    f"{rel}: block '{bid}' is disallowed in ThemePattern context (place on page/template instead)"
                )
        children = node.get("children")
        if isinstance(children, list):
            _walk_pattern_blocks(rel, children, errors, warnings)


def _extract_bounded_theme_zip(zip_path: Path, dest_dir: Path) -> list[str]:
    """Safely extract a bounded theme .zip archive into dest_dir, matching Rust ZIP guards."""
    errors: list[str] = []
    if zip_path.stat().st_size > MAX_THEME_ZIP_BYTES:
        return [f"Theme ZIP exceeds {MAX_THEME_ZIP_BYTES} byte (64 MiB) limit"]
    try:
        zf_ctx = zipfile.ZipFile(zip_path, "r")
    except (zipfile.BadZipFile, OSError) as exc:
        return [f"Invalid ZIP archive: {exc}"]

    with zf_ctx as zf:
        infos = zf.infolist()
        raw_names = [i.filename for i in infos]
        if len(raw_names) != len(set(raw_names)):
            return ["ZIP contains duplicate entry names"]
        seen_lower: dict[str, str] = {}
        regular_files = 0
        total_decoded = 0
        for info in infos:
            mode = (info.external_attr >> 16) & 0o170000
            if mode == 0o120000:
                errors.append(f"{info.filename}: ZIP symlink entry is forbidden")
                continue
            raw = info.filename
            is_dir = info.is_dir()
            norm = raw.rstrip("/") if is_dir else raw
            if not norm or norm.startswith("/") or "\\" in norm or "\x00" in norm:
                errors.append(f"{info.filename!r}: unsafe path in ZIP")
                continue
            if any(seg in {"", ".", ".."} for seg in norm.split("/")):
                errors.append(f"{info.filename!r}: unsafe path segment in ZIP")
                continue
            if is_dir:
                if info.file_size != 0:
                    errors.append(f"{norm}: ZIP directory entry must be empty")
                continue
            if mode not in (0, 0o100000):
                errors.append(f"{norm}: ZIP entry must be a regular file")
                continue
            regular_files += 1
            if regular_files > MAX_THEME_FILES:
                return errors + [f"Theme ZIP contains more than {MAX_THEME_FILES} files"]
            low = norm.lower()
            if low in seen_lower:
                errors.append(f"{norm}: path collides with '{seen_lower[low]}' under case-folding")
                continue
            seen_lower[low] = norm

            remaining = MAX_THEME_DECODED_BYTES - total_decoded
            with zf.open(info, "r") as src:
                data = src.read(remaining + 1)
            csize = info.compress_size
            if (csize == 0 and len(data) > 0) or (csize > 0 and len(data) > csize * MAX_ZIP_EXPANSION_RATIO):
                return errors + [f"{norm}: ZIP entry exceeds max {MAX_ZIP_EXPANSION_RATIO}x expansion ratio"]
            total_decoded += len(data)
            if total_decoded > MAX_THEME_DECODED_BYTES:
                return errors + [f"Theme decoded size ({total_decoded} bytes) exceeds 128 MiB limit"]

            out_path = dest_dir / norm
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_bytes(data)
    return errors


def _append_theme_cli_check(report: dict[str, object], target_path: Path, opendash_bin: Path | None) -> None:
    if opendash_bin is None:
        return
    proc = subprocess.run(
        [str(opendash_bin), "check", "theme", str(target_path)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    cli_result = {"exit_code": proc.returncode, "output": (proc.stdout or proc.stderr).strip()}
    report["cli_check"] = cli_result
    if proc.returncode != 0:
        errs = report.get("errors")
        if isinstance(errs, list):
            errs.append(f"opendash check theme failed: {cli_result['output']}")
        report["ok"] = False


def check_theme_dir(theme_dir: Path, opendash_bin: Path | None = None) -> dict[str, object]:
    if theme_dir.is_file():
        if theme_dir.suffix.lower() != ".zip":
            report: dict[str, object] = {
                "ok": False,
                "theme_id": "",
                "theme_dir": str(theme_dir),
                "errors": [f"{theme_dir.name}: expected a theme directory or .zip archive"],
                "warnings": [],
                "cli_check": None,
            }
            _append_theme_cli_check(report, theme_dir, opendash_bin)
            return report
        with tempfile.TemporaryDirectory() as tmp:
            staged = Path(tmp) / "theme"
            staged.mkdir()
            zip_errors = _extract_bounded_theme_zip(theme_dir, staged)
            if zip_errors:
                report = {
                    "ok": False,
                    "theme_id": "",
                    "theme_dir": str(theme_dir),
                    "errors": zip_errors,
                    "warnings": [],
                    "cli_check": None,
                }
                _append_theme_cli_check(report, theme_dir, opendash_bin)
                return report
            report = _check_theme_dir_contents(staged)
        report["theme_dir"] = str(theme_dir)
        _append_theme_cli_check(report, theme_dir, opendash_bin)
        return report

    report = _check_theme_dir_contents(theme_dir)
    _append_theme_cli_check(report, theme_dir, opendash_bin)
    return report


def _check_theme_dir_contents(theme_dir: Path) -> dict[str, object]:
    errors: list[str] = []
    warnings: list[str] = []

    manifest_path = theme_dir / "theme.json"
    if not manifest_path.is_file():
        return {"ok": False, "theme_dir": str(theme_dir), "errors": ["Missing theme.json"], "warnings": []}

    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except Exception as exc:
        return {"ok": False, "theme_dir": str(theme_dir), "errors": [f"theme.json parse error: {exc}"], "warnings": []}

    if not isinstance(manifest, dict):
        return {"ok": False, "theme_dir": str(theme_dir), "errors": ["theme.json must be a JSON object"], "warnings": []}

    unknown_manifest = sorted(set(manifest.keys()) - MANIFEST_KEYS)
    if unknown_manifest:
        errors.append(f"theme.json: unknown fields rejected by ThemeManifest: {unknown_manifest}")

    if manifest.get("manifest_version") != 1:
        errors.append("theme.json: 'manifest_version' must equal 1")

    theme_id = manifest.get("theme_id")
    if not isinstance(theme_id, str) or not PACKAGE_ID_RE.fullmatch(theme_id):
        errors.append(f"theme.json: invalid 'theme_id' ({theme_id!r})")
        theme_id = ""

    name = manifest.get("name")
    if not isinstance(name, str) or not (1 <= len(name.strip()) <= 128):
        errors.append("theme.json: 'name' must be 1..=128 chars")
    if not isinstance(manifest.get("version"), str) or not manifest["version"].strip():
        errors.append("theme.json: 'version' is required")

    if not (theme_dir / "index.html").is_file():
        errors.append("Missing required fallback root template 'index.html'")
    if not (theme_dir / "404.html").is_file():
        warnings.append("Missing recommended '404.html' template")
    if not (theme_dir / "search.html").is_file():
        warnings.append("Missing recommended 'search.html' template")

    # Package file count, total size, and ASCII case-folding collision checks (ignoring auto-ignored dev/doc files)
    counted_paths: list[str] = []
    total_decoded_bytes = 0
    for fpath in sorted(theme_dir.rglob("*")):
        rel = fpath.relative_to(theme_dir).as_posix()
        is_dir = fpath.is_dir()
        if is_ignored_theme_entry(rel, is_dir=is_dir):
            continue
        parts = rel.split("/")
        if any(
            is_ignored_theme_entry("/".join(parts[: idx + 1]), is_dir=True)
            for idx in range(len(parts) - (0 if is_dir else 1))
        ):
            continue
        if is_dir:
            continue
        counted_paths.append(rel)
        total_decoded_bytes += fpath.stat().st_size
    errors.extend(check_case_folding_collisions(counted_paths))
    if len(counted_paths) > MAX_THEME_FILES:
        errors.append(f"Theme contains {len(counted_paths)} packaged files, exceeding max {MAX_THEME_FILES}")
    if total_decoded_bytes > MAX_THEME_DECODED_BYTES:
        errors.append(f"Theme decoded size ({total_decoded_bytes} bytes) exceeds 128 MiB limit")
    if manifest_path.stat().st_size > MAX_THEME_TEMPLATE_TEXT_BYTES:
        errors.append(f"theme.json exceeds {MAX_THEME_TEMPLATE_TEXT_BYTES} byte (2 MiB) limit")

    # Bidirectional functions.js <-> theme.json "functions"
    has_functions_decl = manifest.get("functions") is not None
    functions_js = theme_dir / "functions.js"
    has_functions_file = functions_js.is_file()
    if has_functions_decl != has_functions_file:
        errors.append(
            f"Bidirectional functions mismatch: theme.json functions={has_functions_decl} vs functions.js exists={has_functions_file}"
        )
    if has_functions_file:
        if functions_js.stat().st_size > MAX_FUNCTIONS_JS_BYTES:
            errors.append(f"functions.js exceeds {MAX_FUNCTIONS_JS_BYTES} byte (2 MiB) limit")
        js_src = functions_js.read_text(encoding="utf-8", errors="replace")
        masked = JS_STRING_OR_COMMENT_RE.sub(lambda m: "\n" * m.group(0).count("\n"), js_src)
        if JS_MODULE_SYNTAX_RE.search(masked):
            errors.append("functions.js: Boa script mode forbids ES module 'export'/'import' syntax; use global `od.*`")

    theme_field_sets = manifest.get("block_field_sets")
    if theme_field_sets is not None:
        if not isinstance(theme_field_sets, dict):
            errors.append("theme.json: 'block_field_sets' must be an object map")
            theme_field_sets = None
        else:
            if len(theme_field_sets) > 64:
                errors.append(f"theme.json: 'block_field_sets' declares {len(theme_field_sets)} sets, exceeding max 64")
            for fkey, fdecl in theme_field_sets.items():
                if not isinstance(fkey, str) or not SNAKE_KEY_RE.fullmatch(fkey):
                    errors.append(f"theme.json: block_field_sets key '{fkey}' must be valid snake_case")
                if not isinstance(fdecl, dict) or not isinstance(fdecl.get("title"), str) or not fdecl["title"].strip() or not isinstance(fdecl.get("fields"), list):
                    errors.append(f"theme.json: block_field_sets['{fkey}'] must define string 'title' and list 'fields'")
                else:
                    _walk_fields_for_block_rules(
                        f"theme.json:block_field_sets.{fkey}", fdecl["fields"], False, errors, str(theme_id), theme_field_sets
                    )

    # Blocks check
    blocks_dir = theme_dir / "blocks"
    block_subdirs = (
        sorted(p for p in blocks_dir.iterdir() if p.is_dir()) if blocks_dir.is_dir() else []
    )
    if blocks_dir.is_dir():
        for entry in sorted(blocks_dir.iterdir()):
            if entry.is_file():
                errors.append(f"blocks/{entry.name}: stray root file inside blocks/ (must live under blocks/<slug>/)")
    if len(block_subdirs) > 256:
        errors.append(f"blocks/: theme declares {len(block_subdirs)} blocks, exceeding max 256")
    if block_subdirs and theme_id and not KEBAB_64_RE.fullmatch(theme_id):
        errors.append(
            f"theme.json: when blocks/ is non-empty, theme_id '{theme_id}' must be <= 64 lowercase kebab-case chars"
        )
    for bdir in block_subdirs:
        if not KEBAB_64_RE.fullmatch(bdir.name):
            errors.append(
                f"blocks/{bdir.name}: block folder slug must be <= 64 lowercase kebab-case chars"
            )
        for bf in sorted(bdir.rglob("*")):
            rel_bf = bf.relative_to(theme_dir).as_posix()
            if bf.is_dir():
                errors.append(f"{rel_bf}: nested subdirectories inside blocks/<slug>/ are disallowed")
                continue
            leaf = bf.name
            if leaf not in {"block.json", "render.html"} and not _is_valid_block_helper_html(leaf):
                errors.append(
                    f"{rel_bf}: invalid file in blocks/{bdir.name}/ (only block.json, render.html, or [a-z0-9_-]+.html helper partials allowed)"
                )
            elif bf.stat().st_size > MAX_THEME_TEMPLATE_TEXT_BYTES:
                errors.append(f"{rel_bf}: exceeds {MAX_THEME_TEMPLATE_TEXT_BYTES} byte (2 MiB) limit")
            elif leaf.endswith(".html") and leaf != "render.html":
                helper_src = bf.read_text(encoding="utf-8", errors="replace")
                _check_html_layout_and_cdns(rel_bf, helper_src, errors, warnings)
                if "<!-- od:layout" in helper_src:
                    errors.append(f"{rel_bf}: block helper partial cannot contain <!-- od:layout -->")
        bjson = bdir / "block.json"
        rel_bjson = bjson.relative_to(theme_dir).as_posix()
        if not bjson.is_file():
            errors.append(f"blocks/{bdir.name}: missing block.json")
            continue
        try:
            bschema = json.loads(bjson.read_text(encoding="utf-8"))
        except Exception as exc:
            errors.append(f"{rel_bjson}: invalid JSON ({exc})")
            continue
        if not isinstance(bschema, dict):
            errors.append(f"{rel_bjson}: block.json must be an object")
            continue
        if "block_id" in bschema or "template" in bschema:
            errors.append(
                f"{rel_bjson}: legacy keys 'block_id'/'template' found; use BlockSchema V1 'schema_version': 1, 'id', and 'render'"
            )
        unknown_b = sorted(set(bschema.keys()) - BLOCK_SCHEMA_KEYS)
        if unknown_b:
            errors.append(f"{rel_bjson}: unknown BlockSchema fields: {unknown_b}")
        if bschema.get("schema_version") != 1:
            errors.append(f"{rel_bjson}: 'schema_version' must equal 1")
        expected_id = f"{theme_id}/{bdir.name}"
        if theme_id and bschema.get("id") != expected_id:
            errors.append(f"{rel_bjson}: 'id' must equal '{expected_id}', got {bschema.get('id')!r}")
        if bschema.get("category") not in BLOCK_CATEGORIES:
            errors.append(f"{rel_bjson}: invalid 'category' ({bschema.get('category')!r})")
        render_rel = bschema.get("render")
        if not isinstance(render_rel, str) or not (bdir / render_rel).is_file():
            errors.append(f"{rel_bjson}: 'render' file {render_rel!r} does not exist in {bdir.name}/")
        ctxs = bschema.get("allowed_contexts")
        is_loop = isinstance(ctxs, list) and "loop_item" in ctxs and "!loop_item" not in ctxs
        if is_loop and bschema.get("supports_children") is True and render_rel == "native":
            errors.append(f"{rel_bjson}: loop_item-compatible native block cannot enable supports_children")
        fields = bschema.get("fields")
        if isinstance(fields, list):
            _walk_fields_for_block_rules(
                rel_bjson,
                fields,
                is_loop,
                errors,
                str(theme_id),
                theme_field_sets if isinstance(theme_field_sets, dict) else None,
            )

    # Root HTML & page-layouts/*.html checks
    html_templates = sorted(theme_dir.glob("*.html"))
    layouts_dir = theme_dir / "page-layouts"
    if layouts_dir.is_dir():
        html_templates.extend(sorted(layouts_dir.glob("*.html")))
    for tpl in html_templates:
        rel = tpl.relative_to(theme_dir).as_posix()
        if tpl.stat().st_size > MAX_THEME_TEMPLATE_TEXT_BYTES:
            errors.append(f"{rel}: template exceeds {MAX_THEME_TEMPLATE_TEXT_BYTES} byte (2 MiB) limit")
        _check_html_layout_and_cdns(rel, tpl.read_text(encoding="utf-8", errors="replace"), errors, warnings)

    # templates/{plugins/<plugin_id>/<rel>.html, commerce/<view>.html} checks (Tier-1 theme overrides)
    templates_dir = theme_dir / "templates"
    if templates_dir.is_dir():
        for tfile in sorted(p for p in templates_dir.rglob("*") if p.is_file()):
            rel = tfile.relative_to(theme_dir).as_posix()
            sub = rel[len("templates/") :]
            if sub.startswith("commerce/"):
                c_inner = sub[len("commerce/") :]
                if c_inner not in COMMERCE_OVERRIDE_SLUGS:
                    errors.append(
                        f"{rel}: commerce override must be one of {sorted(COMMERCE_OVERRIDE_SLUGS)}"
                    )
                    continue
                if tfile.stat().st_size > MAX_THEME_TEMPLATE_TEXT_BYTES:
                    errors.append(f"{rel}: template exceeds {MAX_THEME_TEMPLATE_TEXT_BYTES} byte (2 MiB) limit")
                t_src = tfile.read_text(encoding="utf-8", errors="replace")
                if "<!-- od:layout" in t_src:
                    errors.append(f"{rel}: commerce override templates cannot declare <!-- od:layout -->")
                _check_html_layout_and_cdns(rel, t_src, errors, warnings)
                continue
            if not sub.startswith("plugins/"):
                errors.append(
                    f"{rel}: only templates/plugins/<plugin_id>/<view>.html or templates/commerce/<view>.html overrides are permitted under templates/"
                )
                continue
            rest = sub[len("plugins/") :]
            if "/" not in rest:
                errors.append(f"{rel}: expected templates/plugins/<plugin_id>/<view>.html")
                continue
            pid, inner_rel = rest.split("/", 1)
            if not _valid_canonical_package_id(pid):
                errors.append(f"{rel}: invalid plugin_id '{pid}' in templates/plugins/")
            if not inner_rel.endswith(".html") or not _valid_safe_lower_rel_path(inner_rel):
                errors.append(f"{rel}: plugin template override must use a safe lowercase .html path")
                continue
            if tfile.stat().st_size > MAX_THEME_TEMPLATE_TEXT_BYTES:
                errors.append(f"{rel}: exceeds {MAX_THEME_TEMPLATE_TEXT_BYTES} byte (2 MiB) limit")
            tsrc = tfile.read_text(encoding="utf-8", errors="replace")
            if "<!-- od:layout" in tsrc:
                errors.append(f"{rel}: plugin template overrides cannot contain <!-- od:layout -->")
            _check_html_layout_and_cdns(rel, tsrc, errors, warnings)

    # template-part/*.html checks
    part_formats = manifest.get("part_formats") if isinstance(manifest.get("part_formats"), dict) else {}
    parts_map = manifest.get("parts") if isinstance(manifest.get("parts"), dict) else {}
    file_to_part_key = {v: k for k, v in parts_map.items() if isinstance(v, str)}
    parts_dir = theme_dir / "template-part"
    if parts_dir.is_dir():
        for pfile in sorted(parts_dir.rglob("*.html")):
            rel = pfile.relative_to(theme_dir).as_posix()
            if pfile.stat().st_size > MAX_THEME_TEMPLATE_TEXT_BYTES:
                errors.append(f"{rel}: exceeds {MAX_THEME_TEMPLATE_TEXT_BYTES} byte (2 MiB) limit")
            src = pfile.read_text(encoding="utf-8", errors="replace")
            low = src.lower()
            if "<!doctype" in low or "<html" in low:
                errors.append(f"{rel}: template-part cannot contain <!doctype> or <html>")
            pkey = file_to_part_key.get(rel, pfile.stem)
            if part_formats.get(pkey) == "blocks":
                trimmed = src.strip()
                if trimmed and not (trimmed.startswith("<!-- od:") and trimmed.endswith("-->")):
                    errors.append(f"{rel}: part '{pkey}' declared as 'blocks' must contain only <!-- od:... --> comments")
            _check_html_layout_and_cdns(rel, src, errors, warnings)

    # Blocks render.html CDN checks
    for bdir in block_subdirs:
        rfile = bdir / "render.html"
        if rfile.is_file():
            rel = rfile.relative_to(theme_dir).as_posix()
            _check_html_layout_and_cdns(rel, rfile.read_text(encoding="utf-8", errors="replace"), errors, warnings)

    # Patterns checks
    explicit_pattern_files = {
        p.get("file")
        for p in (manifest.get("patterns") or [])
        if isinstance(p, dict) and isinstance(p.get("file"), str)
    }
    patterns_dir = theme_dir / "patterns"
    if patterns_dir.is_dir():
        for pat in sorted(patterns_dir.glob("*.json")):
            rel = pat.relative_to(theme_dir).as_posix()
            if pat.stat().st_size > MAX_THEME_TEMPLATE_TEXT_BYTES:
                errors.append(f"{rel}: exceeds {MAX_THEME_TEMPLATE_TEXT_BYTES} byte (2 MiB) limit")
            if rel not in explicit_pattern_files and not SNAKE_KEY_RE.fullmatch(pat.stem):
                errors.append(
                    f"{rel}: hyphenated pattern filename is ignored by auto-discovery unless explicitly listed in theme.json patterns[]"
                )
            try:
                pdata = json.loads(pat.read_text(encoding="utf-8"))
            except Exception as exc:
                errors.append(f"{rel}: invalid JSON ({exc})")
                continue
            if not isinstance(pdata, dict):
                errors.append(f"{rel}: pattern root must be a JSON object")
                continue
            unknown_p = sorted(set(pdata.keys()) - PATTERN_KEYS)
            if unknown_p:
                errors.append(f"{rel}: unknown pattern keys rejected by ThemePatternFile: {unknown_p}")
            if pdata.get("schema_version") != 1:
                errors.append(f"{rel}: 'schema_version' must equal 1")
            _walk_pattern_blocks(rel, pdata.get("blocks"), errors, warnings)

    # Custom icons/*.svg checks (max 1024, 128 KiB, safe stem, SVG XSS)
    icons_dir = theme_dir / "icons"
    if icons_dir.is_dir():
        icon_files = sorted(p for p in icons_dir.iterdir() if p.is_file())
        if len(icon_files) > MAX_CUSTOM_THEME_ICONS:
            errors.append(f"icons/: {len(icon_files)} custom SVG icons exceed max {MAX_CUSTOM_THEME_ICONS}")
        for ifile in icon_files:
            rel = ifile.relative_to(theme_dir).as_posix()
            if not ifile.name.endswith(".svg"):
                errors.append(f"{rel}: only .svg files are allowed inside icons/")
                continue
            stem = ifile.name[: -len(".svg")]
            if not _valid_custom_icon_name(stem):
                errors.append(f"{rel}: invalid custom SVG icon name '{stem}'")
            _check_svg_xss(rel, ifile.read_text(encoding="utf-8", errors="replace"), MAX_CUSTOM_ICON_SVG_BYTES, errors)

    # Assets path, per-extension size caps, SVG XSS, JSON (.gltf/.webmanifest/.map), and polyglot checks
    assets_dir = theme_dir / "assets"
    if assets_dir.is_dir():
        for afile in sorted(p for p in assets_dir.rglob("*") if p.is_file()):
            rel = afile.relative_to(theme_dir).as_posix()
            if not valid_theme_asset_path(rel):
                errors.append(f"{rel}: violates valid_theme_asset_path naming or extension allowlist")
                continue
            ext = afile.suffix.lstrip(".").lower()
            raw_bytes = afile.read_bytes()
            if ext in CODE_ASSET_EXTS and len(raw_bytes) > MAX_THEME_ASSET_CODE_BYTES:
                errors.append(f"{rel}: exceeds {MAX_THEME_ASSET_CODE_BYTES} byte (8 MiB) code asset limit")
            elif ext in ACTIVE_ASSET_EXTS and len(raw_bytes) > MAX_ACTIVE_ASSET_BYTES:
                errors.append(f"{rel}: exceeds {MAX_ACTIVE_ASSET_BYTES} byte (512 KiB) SVG/manifest limit")
            elif ext == "txt" and len(raw_bytes) > MAX_THEME_TEMPLATE_TEXT_BYTES:
                errors.append(f"{rel}: exceeds {MAX_THEME_TEMPLATE_TEXT_BYTES} byte (2 MiB) text asset limit")
            elif ext in BINARY_ASSET_EXTS:
                if len(raw_bytes) > MAX_THEME_BINARY_BYTES:
                    errors.append(f"{rel}: exceeds {MAX_THEME_BINARY_BYTES} byte (16 MiB) binary asset limit")
                head = raw_bytes.lstrip()[:32].lower()
                if any(head.startswith(prefix) for prefix in HTML_POLYGLOT_PREFIXES):
                    errors.append(f"{rel}: binary theme asset cannot start with HTML or script markup (polyglot rejected)")
            if ext == "svg":
                try:
                    svg_src = raw_bytes.decode("utf-8")
                except UnicodeDecodeError:
                    errors.append(f"{rel}: SVG asset must be valid UTF-8")
                else:
                    _check_svg_xss(rel, svg_src, MAX_ACTIVE_ASSET_BYTES, errors)
            elif ext in {"gltf", "json", "webmanifest", "map"}:
                try:
                    json.loads(raw_bytes.decode("utf-8"))
                except Exception as exc:
                    errors.append(f"{rel}: invalid JSON asset ({exc})")
            elif ext == "css":
                css_text = raw_bytes.decode("utf-8", errors="replace")
                for m in CSS_EXTERNAL_URL_RE.finditer(css_text):
                    errors.append(f"{rel}: external CSS @import/url load ({urlsplit(m.group(1)).netloc}) is disallowed")
                _check_plural_design_tokens(rel, css_text, warnings)

    return {
        "ok": len(errors) == 0,
        "theme_id": theme_id,
        "theme_dir": str(theme_dir),
        "errors": errors,
        "warnings": warnings,
        "cli_check": None,
    }


class _SelfTests(unittest.TestCase):
    def _write_minimal_valid_theme(self, root: Path) -> None:
        (root / "theme.json").write_text(
            json.dumps(
                {
                    "manifest_version": 1,
                    "theme_id": "acme-theme",
                    "name": "Acme Theme",
                    "version": "1.0.0",
                    "part_formats": {"header": "blocks"},
                    "block_field_sets": {
                        "card_header": {
                            "title": "Card Header",
                            "fields": [{"type": "text", "key": "eyebrow", "label": "Eyebrow"}],
                        }
                    },
                }
            ),
            encoding="utf-8",
        )
        (root / "index.html").write_text(
            "<!doctype html><html><head>{{ od_head() }}</head><body>"
            '<main><!-- od:layout {"key":"main"} --><!-- /od:layout --></main>'
            "{{ od_footer() }}</body></html>",
            encoding="utf-8",
        )
        (root / "404.html").write_text("<!doctype html><html><body><main><h1>404</h1></main></body></html>", encoding="utf-8")
        (root / "search.html").write_text("<!doctype html><html><body><main><h1>Search</h1></main></body></html>", encoding="utf-8")
        (root / "template-part").mkdir()
        (root / "template-part" / "header.html").write_text(
            '<!-- od:core/section {"id":"h1","props":{"tag":"header"}} --><!-- /od:core/section -->',
            encoding="utf-8",
        )

    def test_valid_theme_passes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self._write_minimal_valid_theme(root)
            # PR #690 flexible od:layout inside container, >32-char block slug, & audio/3D/PDF assets are valid
            (root / "index.html").write_text(
                "<!doctype html><html><head>{{ od_head() }}</head><body>"
                '<main><div class="container"><!-- od:layout {"key":"main"} --><!-- /od:layout --></div></main>'
                "{{ od_footer() }}</body></html>",
                encoding="utf-8",
            )
            long_slug = "editorial-feature-hero-card-variant-long-slug"
            bdir = root / "blocks" / long_slug
            bdir.mkdir(parents=True)
            (bdir / "block.json").write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "id": f"acme-theme/{long_slug}",
                        "title": "Long Slug Hero",
                        "category": "marketing",
                        "render": "render.html",
                        "fields": [
                            {"use_field_set": "acme-theme/card_header", "flatten": True},
                            {"use_field_set": "core/box_spacing", "flatten": True},
                        ],
                    }
                ),
                encoding="utf-8",
            )
            (bdir / "render.html").write_text("<div>{% include 'blocks/' ~ slug ~ '/_card.html' ignore missing %}</div>", encoding="utf-8")
            (bdir / "_card.html").write_text("<span>card</span>", encoding="utf-8")
            (root / "README.md").write_text("# Root docs ignored\n", encoding="utf-8")
            tpl_plugin_dir = root / "templates" / "plugins" / "acme-shop"
            tpl_plugin_dir.mkdir(parents=True)
            (tpl_plugin_dir / "cart.html").write_text("<div>{{ od_customer() }}</div>", encoding="utf-8")
            tpl_comm_dir = root / "templates" / "commerce"
            tpl_comm_dir.mkdir(parents=True)
            (tpl_comm_dir / "shop.html").write_text('<section data-od-shop-page="1">Shop</section>', encoding="utf-8")
            p_comm = root / "patterns" / "featured_store.json"
            p_comm.parent.mkdir(parents=True, exist_ok=True)
            p_comm.write_text(
                json.dumps({"schema_version": 1, "blocks": [{"id": "pg1", "block_id": "core/product-list", "props": {}}]}),
                encoding="utf-8",
            )
            (root / "icons").mkdir()
            (root / "icons" / "badge-star.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M0 0h24v24z"/></svg>', encoding="utf-8")
            (root / "assets").mkdir()
            for fname in ("intro.mp3", "scene.glb", "brochure.pdf"):
                (root / "assets" / fname).write_bytes(b"fixture")
            (root / "assets" / "scene.gltf").write_text('{"asset":{"version":"2.0"}}', encoding="utf-8")
            (root / "assets" / "logo.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg"><style>.a{fill:red}</style><rect class="a" width="4" height="4"/></svg>', encoding="utf-8")
            res = check_theme_dir(root)
            self.assertTrue(res["ok"], res)
            p_comm.write_text(
                json.dumps({"schema_version": 1, "blocks": [{"id": "pg-old", "block_id": "core/product-grid", "props": {}}]}),
                encoding="utf-8",
            )
            res_legacy = check_theme_dir(root)
            self.assertTrue(res_legacy["ok"], res_legacy)
            self.assertTrue(
                any("core/product-grid" in w and "core/product-list" in w for w in res_legacy["warnings"]),
                res_legacy["warnings"],
            )
            self.assertEqual(check_case_folding_collisions(["README.md", "readme.md"]), [])
            self.assertEqual(len(check_case_folding_collisions(["assets/Logo.png", "assets/logo.png"])), 1)

    def test_catches_common_stitch_to_theme_mistakes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self._write_minimal_valid_theme(root)
            # 1. Split <div> crossing od:layout open/close + CDN script
            (root / "index.html").write_text(
                '<!doctype html><html><head><script src="https://cdn.tailwindcss.com"></script></head>'
                '<body><main><div><!-- od:layout {"key":"main"} --></div><!-- /od:layout --></main></body></html>',
                encoding="utf-8",
            )
            # 2. Legacy block.json keys + reserved field + stray CSS file inside block folder
            bdir = root / "blocks" / "hero"
            bdir.mkdir(parents=True)
            (bdir / "block.json").write_text(
                json.dumps(
                    {
                        "block_id": "acme-theme/hero",
                        "title": "Hero",
                        "category": "marketing",
                        "template": "render.html",
                        "fields": [{"key": "children_html", "type": "text"}],
                    }
                ),
                encoding="utf-8",
            )
            (bdir / "style.css").write_text(".x{}", encoding="utf-8")
            # 3. Disallowed core/menu inside pattern + undeclared hyphenated pattern
            pdir = root / "patterns"
            pdir.mkdir()
            (pdir / "bad-name.json").write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "blocks": [{"id": "n1", "block_id": "core/menu", "props": {}}],
                    }
                ),
                encoding="utf-8",
            )
            # 4. Unpaired functions.js with ES export
            (root / "functions.js").write_text("export function init() {}", encoding="utf-8")
            # 5. SVG XSS, HTML polyglot JPEG, broken GLTF JSON, unknown core blocks, plural CSS vars, and invalid templates/plugins override
            (root / "assets").mkdir()
            (root / "assets" / "evil.svg").write_text('<svg onload="alert(1)"></svg>', encoding="utf-8")
            (root / "assets" / "fake.jpeg").write_bytes(b" <!doctype html><script>alert(1)</script>")
            (root / "assets" / "bad.gltf").write_text("{broken", encoding="utf-8")
            (root / "assets" / "style.css").write_text(".hero { color: var(--od-colors-primary); }", encoding="utf-8")
            (root / "page-layouts").mkdir()
            (root / "page-layouts" / "bad.html").write_text(
                '<!-- od:core/not-a-real-block {"id":"bad1"} /-->', encoding="utf-8"
            )
            (pdir / "unknown_core.json").write_text(
                json.dumps({"schema_version": 1, "blocks": [{"id": "u1", "block_id": "core/unknown-widget", "props": {}}]}),
                encoding="utf-8",
            )
            (root / "templates" / "plugins" / "core").mkdir(parents=True)
            (root / "templates" / "plugins" / "core" / "Bad.html").write_text('<!-- od:layout {"key":"main"} --><!-- /od:layout -->', encoding="utf-8")
            (root / "templates" / "commerce").mkdir(parents=True)
            (root / "templates" / "commerce" / "bogus.html").write_text("<div/>", encoding="utf-8")
            bad_loop = root / "blocks" / "loop-bad"
            bad_loop.mkdir(parents=True)
            (bad_loop / "block.json").write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "id": "acme-theme/loop-bad",
                        "title": "Loop Bad",
                        "category": "template",
                        "render": "render.html",
                        "allowed_contexts": ["loop_item"],
                        "fields": [{"use_field_set": "core/product_query", "key": "query"}],
                    }
                ),
                encoding="utf-8",
            )
            (bad_loop / "render.html").write_text("<div/>", encoding="utf-8")

            res = check_theme_dir(root)
            self.assertFalse(res["ok"])
            joined = "\n".join(res["errors"])  # type: ignore[arg-type]
            self.assertIn("loop_item-compatible block cannot use field set 'core/product_query'", joined)
            joined_warnings = "\n".join(res["warnings"])  # type: ignore[arg-type]
            self.assertIn("external runtime resource load", joined)
            self.assertIn("unbalanced HTML tags", joined)
            self.assertIn("legacy keys 'block_id'/'template'", joined)
            self.assertIn("children_html", joined)
            self.assertIn("invalid file in blocks/hero", joined)
            self.assertIn("hyphenated pattern filename", joined)
            self.assertIn("core/menu", joined)
            self.assertIn("unknown core block 'core/unknown-widget'", joined)
            self.assertIn("unknown core block 'core/not-a-real-block'", joined)
            self.assertIn("--od-colors-primary", joined_warnings)
            self.assertIn("Bidirectional functions mismatch", joined)
            self.assertIn("forbids ES module", joined)
            self.assertIn("inline on* event handler", joined)
            self.assertIn("polyglot rejected", joined)
            self.assertIn("invalid JSON asset", joined)
            self.assertIn("invalid plugin_id 'core'", joined)
            self.assertIn("safe lowercase .html path", joined)
            self.assertIn("commerce override must be one of", joined)

    def test_zip_archive_valid_and_rejects_malformed_entries(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "src"
            root.mkdir()
            self._write_minimal_valid_theme(root)
            valid_zip = Path(tmp) / "acme-theme.zip"
            with zipfile.ZipFile(valid_zip, "w", compression=zipfile.ZIP_DEFLATED) as zf:
                for p in sorted(root.rglob("*")):
                    if p.is_file():
                        zf.write(p, p.relative_to(root).as_posix())
            ok_res = check_theme_dir(valid_zip)
            self.assertTrue(ok_res["ok"], ok_res)
            self.assertEqual(ok_res["theme_dir"], str(valid_zip))

            dup_zip = Path(tmp) / "dup.zip"
            import warnings as _warnings
            with _warnings.catch_warnings():
                _warnings.simplefilter("ignore", UserWarning)
                with zipfile.ZipFile(dup_zip, "w") as zf:
                    zf.writestr("index.html", "<html/>")
                    zf.writestr("index.html", "<html/>")
            dup_res = check_theme_dir(dup_zip)
            self.assertFalse(dup_res["ok"])
            self.assertIn("duplicate", "\n".join(dup_res["errors"]))  # type: ignore[arg-type]

            trav_zip = Path(tmp) / "trav.zip"
            with zipfile.ZipFile(trav_zip, "w") as zf:
                zf.writestr("../escape.txt", "bad")
            trav_res = check_theme_dir(trav_zip)
            self.assertFalse(trav_res["ok"])
            self.assertIn("unsafe path segment", "\n".join(trav_res["errors"]))  # type: ignore[arg-type]

    def test_wave3_field_set_loop_compatibility_scoped_rules_and_cycle_guard(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self._write_minimal_valid_theme(root)
            manifest = json.loads((root / "theme.json").read_text(encoding="utf-8"))
            manifest["block_field_sets"] = {
                "safe_cta": {"title": "CTA", "fields": [{"use_field_set": "core/cta_button", "flatten": True}]},
            }
            (root / "theme.json").write_text(json.dumps(manifest), encoding="utf-8")

            good_loop = root / "blocks" / "loop-ok"
            good_loop.mkdir(parents=True)
            (good_loop / "block.json").write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "id": "acme-theme/loop-ok",
                        "title": "Loop OK",
                        "category": "template",
                        "render": "render.html",
                        "allowed_contexts": ["loop_item"],
                        "fields": [
                            {"use_field_set": "core/cta_button", "flatten": True},
                            {"use_field_set": "core/background_media", "flatten": True},
                            {"use_field_set": "core/taxonomy_filter_bar", "flatten": True, "omit": ["filter_taxonomy"]},
                        ],
                    }
                ),
                encoding="utf-8",
            )
            (good_loop / "render.html").write_text("<div/>", encoding="utf-8")
            ok_res = check_theme_dir(root)
            self.assertTrue(ok_res["ok"], ok_res)

            # Un-omitted filter_taxonomy in loop_item + scoped box_spacing + cyclic theme set must fail cleanly without recursion
            manifest["block_field_sets"].update(
                {
                    "loop_a": {"title": "A", "fields": [{"use_field_set": "acme-theme/loop_b", "flatten": True}]},
                    "loop_b": {"title": "B", "fields": [{"use_field_set": "acme-theme/loop_a", "flatten": True}]},
                }
            )
            (root / "theme.json").write_text(json.dumps(manifest), encoding="utf-8")
            bad_scoped = root / "blocks" / "bad-scoped"
            bad_scoped.mkdir(parents=True)
            (bad_scoped / "block.json").write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "id": "acme-theme/bad-scoped",
                        "title": "Bad Scoped",
                        "category": "content",
                        "render": "render.html",
                        "allowed_contexts": ["loop_item"],
                        "fields": [
                            {"use_field_set": "core/box_spacing", "key": "spacing"},
                            {"use_field_set": "core/taxonomy_filter_bar", "flatten": True},
                        ],
                    }
                ),
                encoding="utf-8",
            )
            (bad_scoped / "render.html").write_text("<div/>", encoding="utf-8")
            bad_res = check_theme_dir(root)
            self.assertFalse(bad_res["ok"])
            joined = "\n".join(bad_res["errors"])  # type: ignore[arg-type]
            self.assertIn("require flatten=true", joined)
            self.assertIn("core/taxonomy_filter_bar", joined)
            self.assertIn("cyclic use_field_set reference", joined)


def main(argv: list[str] | None = None) -> int:
    for _stream in (sys.stdout, sys.stderr):
        if hasattr(_stream, "reconfigure"):
            _stream.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="Validate an OpenDash Theme V1 folder or .zip archive.")
    parser.add_argument("theme_dir", nargs="?", help="Path to theme directory or .zip archive.")
    parser.add_argument("--opendash-bin", help="Optional path to `opendash` binary to run `check theme`.")
    parser.add_argument("--json", action="store_true", help="Print JSON output.")
    parser.add_argument("--self-test", action="store_true", help="Run built-in unit tests.")
    args = parser.parse_args(argv)

    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(_SelfTests)
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if result.wasSuccessful() else 1

    if not args.theme_dir:
        parser.error("<theme_dir> or --self-test is required.")

    obin = Path(args.opendash_bin) if args.opendash_bin else None
    report = check_theme_dir(Path(args.theme_dir), obin)
    print(json.dumps(report, indent=2, ensure_ascii=False))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
