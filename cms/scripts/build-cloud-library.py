#!/usr/bin/env python3
"""Validates and packages Cloud Template Library (`CloudLibraryV1`) static bundles."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import shutil
import sys
import tempfile
from pathlib import Path
from typing import Any

SCHEMA_VERSION = 1
MAX_ITEMS = 1000
MAX_ASSETS = 24
MAX_MEDIA_BYTES = 8 * 1024 * 1024
ALLOWED_MIMES = {"image/webp", "image/png", "image/jpeg"}
MEDIA_PROP_KEYS = {"image", "images", "bg_image", "avatar", "logo", "logo_inverse", "poster", "media", "media_id"}

FORBIDDEN_CLOUD_BLOCKS = frozenset({
    "core/pattern-ref",
    "core/contact-form",
    "core/template-part",
    "core/entry-title",
    "core/entry-featured-image",
    "core/entry-meta",
    "core/entry-excerpt",
    "core/entry-terms",
    "core/entry-field",
    "core/entry-content",
    "core/entry-author-box",
    "core/entry-prev-next",
    "core/entry-related",
    "core/archive-loop",
    "core/archive-title",
    "core/archive-pagination",
    "core/taxonomy-filter",
    "core/search-results",
    "core/search-title",
    "core/menu",
    "core/site-brand",
    "core/video",
    "core/html",
    "core/toc",
    "core/breadcrumbs",
    "core/language-switcher",
    "core/archive-description",
    "core/archive-featured-image",
    "core/entry-nav",
    "core/search-form",
})

KEBAB_RE = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")
BLOCK_ID_RE = re.compile(r"^[a-z0-9-]+/[a-z0-9-]+$")
ASSET_KEY_RE = re.compile(r"^[a-z0-9_-]{1,48}$")
SHA256_RE = re.compile(r"^[0-9a-f]{64}$")


def valid_slug(value: Any, max_len: int = 64) -> bool:
    return isinstance(value, str) and 1 <= len(value) <= max_len and bool(KEBAB_RE.match(value))


def walk_blocks(blocks: list[dict[str, Any]]) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    for node in blocks:
        if not isinstance(node, dict):
            raise ValueError("Block node must be an object.")
        out.append(node)
        children = node.get("children", [])
        if children is not None:
            if not isinstance(children, list):
                raise ValueError("Block children must be a list.")
            out.extend(walk_blocks(children))
    return out


def scan_props(val: Any, prop_key: str, declared: set[str], used: set[str], block_id: str) -> None:
    if isinstance(val, str):
        if val.startswith("$media:"):
            key = val[len("$media:") :]
            if not ASSET_KEY_RE.match(key):
                raise ValueError(f"Invalid asset placeholder key '{key}' in {block_id}.")
            if key not in declared:
                raise ValueError(f"Placeholder '$media:{key}' in {block_id} missing from assets[].")
            used.add(key)
        elif prop_key in MEDIA_PROP_KEYS and SHA256_RE.match(val):
            raise ValueError(f"Leaked local 64-hex media_id '{val}' in {block_id}.{prop_key}.")
    elif isinstance(val, list):
        for item in val:
            scan_props(item, prop_key, declared, used, block_id)
    elif isinstance(val, dict):
        for k, v in val.items():
            scan_props(v, k, declared, used, block_id)


def safe_rel_path(source_dir: Path, rel: str) -> Path:
    if not isinstance(rel, str) or not rel or rel.startswith("/") or "\\" in rel or ".." in rel.split("/"):
        raise ValueError(f"Unsafe relative asset/preview path: {rel!r}")
    candidate = (source_dir / rel).resolve()
    root = source_dir.resolve()
    if root not in candidate.parents:
        raise ValueError(f"Path escapes source directory: {rel!r}")
    if not candidate.is_file():
        raise ValueError(f"Referenced file does not exist: {rel}")
    return candidate


def validate_and_build(source_dir: Path, output_dir: Path | None = None) -> dict[str, Any]:
    cats = json.loads((source_dir / "categories.json").read_text(encoding="utf-8"))
    cols = json.loads((source_dir / "collections.json").read_text(encoding="utf-8"))
    if not isinstance(cats, list) or not isinstance(cols, list):
        raise ValueError("categories.json and collections.json must be JSON arrays.")

    cat_keys = {c["key"] for c in cats if valid_slug(c.get("key"), 48)}
    col_keys = {c["key"] for c in cols if valid_slug(c.get("key"), 48)}
    if len(cat_keys) != len(cats) or len(col_keys) != len(cols):
        raise ValueError("Duplicate or invalid key in categories/collections.")

    items_dir = source_dir / "items"
    item_files = sorted(items_dir.glob("*.json"))
    if not item_files:
        raise ValueError(f"No template packages found in {items_dir}.")
    if len(item_files) > MAX_ITEMS:
        raise ValueError(f"Exceeded max items ({MAX_ITEMS}).")

    seen_slugs: set[str] = set()
    index_items: list[dict[str, Any]] = []
    copy_files: dict[str, Path] = {}
    built_items: dict[str, bytes] = {}
    generated_at = "2026-12-06T00:00:00Z"

    for item_path in item_files:
        raw = json.loads(item_path.read_text(encoding="utf-8"))
        if raw.get("schema_version") != SCHEMA_VERSION:
            raise ValueError(f"{item_path.name}: invalid schema_version.")
        slug = raw.get("slug")
        if not valid_slug(slug, 64) or item_path.stem != slug or slug in seen_slugs:
            raise ValueError(f"{item_path.name}: invalid or duplicate slug.")
        seen_slugs.add(slug)

        kind = raw.get("kind")
        if kind not in ("section", "page"):
            raise ValueError(f"{slug}: kind must be 'section' or 'page'.")
        category = raw.get("category")
        if category not in cat_keys:
            raise ValueError(f"{slug}: unknown category '{category}'.")
        collection = raw.get("collection")
        if collection is not None and collection not in col_keys:
            raise ValueError(f"{slug}: unknown collection '{collection}'.")

        doc = raw.get("document")
        if not isinstance(doc, dict) or doc.get("schema_version") != 1:
            raise ValueError(f"{slug}: document must declare schema_version 1.")
        blocks = doc.get("blocks")
        if not isinstance(blocks, list) or not blocks:
            raise ValueError(f"{slug}: document must contain blocks.")

        assets = raw.get("assets", [])
        if len(assets) > MAX_ASSETS:
            raise ValueError(f"{slug}: too many assets.")

        declared_keys: set[str] = set()
        for asset in assets:
            key = asset.get("key")
            if not isinstance(key, str) or not ASSET_KEY_RE.match(key) or key in declared_keys:
                raise ValueError(f"{slug}: invalid or duplicate asset key '{key}'.")
            declared_keys.add(key)
            mime = asset.get("mime_type")
            if mime not in ALLOWED_MIMES:
                raise ValueError(f"{slug}: unsupported mime_type '{mime}'.")
            asset_file = safe_rel_path(source_dir, asset["url"])
            asset_bytes = asset_file.read_bytes()
            if not (0 < len(asset_bytes) <= MAX_MEDIA_BYTES):
                raise ValueError(f"{slug}: asset '{asset['url']}' out of size bounds.")
            actual_sha = hashlib.sha256(asset_bytes).hexdigest()
            if asset.get("sha256") != actual_sha:
                raise ValueError(f"{slug}: sha256 mismatch for asset '{asset['url']}'.")
            copy_files[asset["url"]] = asset_file

        used_keys: set[str] = set()
        all_nodes = walk_blocks(blocks)
        required_blocks: set[str] = set()
        for node in all_nodes:
            block_id = node.get("block_id")
            if not isinstance(block_id, str) or not BLOCK_ID_RE.match(block_id) or not block_id.startswith("core/"):
                raise ValueError(f"{slug}: non-core block '{block_id}' is not portable.")
            if block_id in FORBIDDEN_CLOUD_BLOCKS or (block_id == "core/list" and kind != "page"):
                raise ValueError(f"{slug}: forbidden block '{block_id}' for kind='{kind}'.")
            required_blocks.add(block_id)
            props = node.get("props") or {}
            if not isinstance(props, dict):
                raise ValueError(f"{slug}: props in {block_id} must be object.")
            for k, v in props.items():
                scan_props(v, k, declared_keys, used_keys, block_id)

        missing_unused = declared_keys - used_keys
        if missing_unused:
            raise ValueError(f"{slug}: unused declared assets {sorted(missing_unused)}.")

        preview_rel = raw.get("preview_url")
        if preview_rel:
            copy_files[preview_rel] = safe_rel_path(source_dir, preview_rel)
        mobile_rel = raw.get("mobile_preview_url")
        if mobile_rel:
            copy_files[mobile_rel] = safe_rel_path(source_dir, mobile_rel)

        package_payload = {
            "schema_version": SCHEMA_VERSION,
            "slug": slug,
            "title": raw["title"],
            "kind": kind,
            "category": category,
            "collection": collection,
            "description": raw.get("description"),
            "min_cms_version": raw.get("min_cms_version"),
            "assets": assets,
            "document": doc,
        }
        pkg_bytes = (json.dumps(package_payload, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        built_items[f"items/{slug}.json"] = pkg_bytes

        updated_at = raw.get("updated_at")
        if isinstance(updated_at, str) and updated_at > generated_at:
            generated_at = updated_at

        index_items.append({
            "slug": slug,
            "title": raw["title"],
            "kind": kind,
            "category": category,
            "collection": collection,
            "tags": raw.get("tags", []),
            "description": raw.get("description"),
            "preview_url": preview_rel,
            "mobile_preview_url": mobile_rel,
            "item_url": f"items/{slug}.json",
            "block_count": len(all_nodes),
            "required_blocks": sorted(required_blocks),
            "min_cms_version": raw.get("min_cms_version"),
            "content_sha256": hashlib.sha256(pkg_bytes).hexdigest(),
            "updated_at": updated_at,
        })

    index_obj = {
        "schema_version": SCHEMA_VERSION,
        "generated_at": generated_at,
        "categories": cats,
        "collections": cols,
        "items": index_items,
    }

    if output_dir is not None:
        output_dir.mkdir(parents=True, exist_ok=True)
        (output_dir / "index.json").write_text(
            json.dumps(index_obj, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
        for rel, content in built_items.items():
            dest = output_dir / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(content)
        for rel, src in copy_files.items():
            dest = output_dir / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dest)

    return index_obj


def run_self_test() -> None:
    with tempfile.TemporaryDirectory(prefix="opendash-cloud-build-test-") as tmp:
        root = Path(tmp)
        src = root / "src"
        out = root / "out"
        (src / "items").mkdir(parents=True)
        (src / "assets").mkdir(parents=True)
        (src / "categories.json").write_text(json.dumps([{"key": "hero", "label": "Hero"}]))
        (src / "collections.json").write_text(json.dumps([{"key": "core", "label": "Core"}]))
        img_bytes = b"\x89PNG\r\n\x1a\n" + b"0" * 32
        img_path = src / "assets" / "hero.png"
        img_path.write_bytes(img_bytes)
        img_sha = hashlib.sha256(img_bytes).hexdigest()

        good_pkg = {
            "schema_version": 1,
            "slug": "hero-ok",
            "title": "Hero OK",
            "kind": "section",
            "category": "hero",
            "collection": "core",
            "assets": [{"key": "hero", "url": "assets/hero.png", "sha256": img_sha, "mime_type": "image/png"}],
            "document": {
                "schema_version": 1,
                "blocks": [{
                    "id": "s1",
                    "block_id": "core/section",
                    "children": [{"id": "i1", "block_id": "core/image", "props": {"image": "$media:hero"}}],
                }],
            },
        }
        (src / "items" / "hero-ok.json").write_text(json.dumps(good_pkg))
        idx = validate_and_build(src, out)
        assert len(idx["items"]) == 1 and idx["items"][0]["block_count"] == 2
        assert (out / "index.json").is_file() and (out / "items" / "hero-ok.json").is_file()

        for label, mutator in [
            ("forbidden-pattern-ref", lambda p: p["document"]["blocks"].append({"id": "b", "block_id": "core/pattern-ref"})),
            ("leaked-hex-id", lambda p: p["document"]["blocks"][0]["children"][0]["props"].update({"image": "a" * 64})),
            ("missing-placeholder", lambda p: p["document"]["blocks"][0]["children"][0]["props"].update({"image": "$media:missing"})),
            ("list-in-section", lambda p: p["document"]["blocks"].append({"id": "l", "block_id": "core/list"})),
            ("toc-forbidden", lambda p: p["document"]["blocks"].append({"id": "t", "block_id": "core/toc"})),
        ]:
            bad_src = root / f"bad-{label}"
            shutil.copytree(src, bad_src)
            pkg = json.loads((bad_src / "items" / "hero-ok.json").read_text())
            mutator(pkg)
            (bad_src / "items" / "hero-ok.json").write_text(json.dumps(pkg))
            try:
                validate_and_build(bad_src, None)
            except ValueError:
                continue
            raise AssertionError(f"Expected validation failure for {label}")
    print("PASS build-cloud-library.py self-test")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-dir", type=Path, default=None, help="Path to CloudLibraryV1 source directory.")
    parser.add_argument("--output-dir", type=Path, default=None)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()

    if args.self_test:
        run_self_test()
        return 0
    if args.source_dir is None:
        parser.error("--source-dir is required unless --self-test is passed.")
    out = args.output_dir
    if args.check and out is None:
        with tempfile.TemporaryDirectory(prefix="opendash-cloud-check-") as tmp:
            idx = validate_and_build(args.source_dir, Path(tmp))
            print(f"PASS check cloud-library: {len(idx['items'])} templates validated")
            return 0
    idx = validate_and_build(args.source_dir, out)
    print(f"Built cloud-library: {len(idx['items'])} templates")
    return 0


if __name__ == "__main__":
    sys.exit(main())
