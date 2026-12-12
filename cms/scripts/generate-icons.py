"""Regenerate the two offline registries. No network or npm packages needed."""

import hashlib
import json
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[1]


def unique(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("duplicate catalog key")
    return result


def output(path, content):
    if "--check" in sys.argv:
        if not path.exists() or path.read_text() != content:
            raise SystemExit(
                f"Regenerate {path} with python3 cms/scripts/generate-icons.py"
            )
    else:
        path.write_text(content)


items = json.loads((root / "icons/catalog.json").read_text(), object_pairs_hook=unique)
manifest = json.loads((root / "icons/sources.json").read_text())
legacy = {}
metadata = {}
rust = []
ts = []
for name, item in items.items():
    svg = item["paths"]
    if not re.fullmatch("[a-z0-9]+(-[a-z0-9]+)*", name) or len(name) > 64:
        raise ValueError(name)
    if item["source"] == "legacy":
        legacy[name] = svg
    elif item["source"] != "lucide":
        raise ValueError(name)
    for locale in ("vi", "en"):
        if not item["label"][locale].strip():
            raise ValueError(name)
    nodes = ET.fromstring("<svg>" + svg + "</svg>")
    if not len(nodes) or any(x in svg for x in ("'", "#", "!", "?", "&", "\\")):
        raise ValueError(name)
    for node in nodes:
        if (
            node.tag not in "path circle rect line polyline polygon ellipse".split()
            or len(node)
        ):
            raise ValueError(name)
        for key, val in node.attrib.items():
            if key == "fill" and val == "currentColor":
                continue
            if (
                key not in "d x y x1 y1 x2 y2 r rx ry cx cy width height points".split()
                or not re.fullmatch("[MmLlHhVvCcSsQqTtAaZzEe0-9., +%-]+", val)
            ):
                raise ValueError((name, key, val))
    rust.append(f'    ("{name}", r#"{svg}"#),')
    ts.append(f"  {{ name: '{name}', paths: '{svg}' }},")
    metadata[name] = {k: item[k] for k in ("label", "category", "keywords")}
if (
    len(items) < 200
    or hashlib.sha256(json.dumps(legacy, sort_keys=True).encode()).hexdigest()
    != manifest["legacy_sha256"]
):
    raise ValueError("Missing icons or legacy geometry changed")
rs = root / "crates/opendash-core/src/icons.rs"
s = rs.read_text()
start = s.index("pub const CORE_ICONS:")
end = s.index("pub fn lookup_core_icon_paths")
pre = s[:start].removesuffix("#[rustfmt::skip]\n")
output(
    rs,
    pre
    + "#[rustfmt::skip]\npub const CORE_ICONS: &[(&str, &str)] = &[\n"
    + "\n".join(rust)
    + "\n];\n"
    + s[end:],
)
admin = root / "admin/src/fields/icons.ts"
s = admin.read_text()
output(
    admin,
    s[: s.index("/** Curated")]
    + """/** Curated registry generated from cms/icons/catalog.json. See LICENSE-Lucide.txt. */
export const CORE_ICONS: readonly CoreIconDef[] = [
"""
    + "\n".join(ts)
    + "\n"
    + s[s.index("] as const;\n\nexport const CORE_ICON_MAP") :],
)
output(
    root / "icons/metadata.json",
    json.dumps(metadata, ensure_ascii=False, separators=(",", ":")) + "\n",
)
print(f"Verified {len(items)} icons, including {len(legacy)} original paths")
