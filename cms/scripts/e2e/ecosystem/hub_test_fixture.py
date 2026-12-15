"""Self-contained Hub Test Theme fixture generator for Core Hub, Cloud Library, and i18n checks."""
from __future__ import annotations

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import io
import json
import struct
import zipfile

THEME_ID = "hub-test-theme"


def compile_mo(entries: dict[str, str]) -> bytes:
    """Compile a minimal GNU gettext .mo binary catalog using stdlib only."""
    items = sorted({"": "Content-Type: text/plain; charset=UTF-8\n", **entries}.items())
    count = len(items)
    orig_tab_off = 28
    trans_tab_off = orig_tab_off + count * 8
    data_off = trans_tab_off + count * 8
    orig_blobs, trans_blobs = bytearray(), bytearray()
    orig_meta, trans_meta = [], []
    for k, v in items:
        kb = k.encode("utf-8")
        vb = v.encode("utf-8")
        orig_meta.append((len(kb), data_off + len(orig_blobs)))
        orig_blobs.extend(kb + b"\x00")
    trans_start = data_off + len(orig_blobs)
    for k, v in items:
        vb = v.encode("utf-8")
        trans_meta.append((len(vb), trans_start + len(trans_blobs)))
        trans_blobs.extend(vb + b"\x00")
    header = struct.pack("<IIIIIII", 0x950412DE, 0, count, orig_tab_off, trans_tab_off, 0, 0)
    table = b"".join(struct.pack("<II", length, off) for length, off in orig_meta + trans_meta)
    return header + table + bytes(orig_blobs) + bytes(trans_blobs)


def _pub_field(key: str, label: str, ftype: str, **extra) -> dict:
    return {
        "key": key,
        "label": label,
        "type": ftype,
        "acl": {"min_view_role": "editor", "min_edit_role": "editor", "public_exposure": "public"},
        **extra,
    }


def _priv_field(key: str, label: str, ftype: str, **extra) -> dict:
    return {
        "key": key,
        "label": label,
        "type": ftype,
        "acl": {"min_view_role": "editor", "min_edit_role": "admin", "public_exposure": "private"},
        **extra,
    }


def _github_fields() -> list[dict]:
    return [
        _pub_field("source_repo_url", "Source Repository Link", "link"),
        _pub_field("repo_subpath", "Repository Subpath", "text", max_chars=160),
        _pub_field("git_ref", "Git Tag / Ref", "text", max_chars=128),
        _pub_field("release_zip_url", "GitHub Release ZIP URL", "url"),
        _priv_field("synced_source_key", "Synced Source Key", "text", max_chars=64),
        _priv_field("failed_source_key", "Failed Source Key", "text", max_chars=64),
        _priv_field(
            "sync_status",
            "GitHub Sync Status",
            "select",
            allow_null=True,
            default="idle",
            options=[
                {"value": "idle", "label": "Idle"},
                {"value": "syncing", "label": "Syncing"},
                {"value": "synced", "label": "Synced"},
                {"value": "error", "label": "Error"},
            ],
        ),
        _priv_field("last_sync_error", "Last Sync Error", "textarea", max_chars=512),
        _priv_field("last_synced_at", "Last Synced At", "text", max_chars=48),
    ]


def build_hub_test_manifest() -> dict:
    tax = [
        {"key": k, "label": lbl, "hierarchical": False, "public": True, "rewrite_base": rb}
        for k, lbl, rb in [
            ("template_category", "Template Categories", "template-category"),
            ("template_collection", "Template Collections", "template-collection"),
            ("theme_category", "Theme Categories", "theme-category"),
            ("plugin_category", "Plugin Categories", "plugin-category"),
        ]
    ]
    cpts = [
        ("cloud_template", "Templates", "templates", ["template_category", "template_collection"]),
        ("theme_package", "Themes", "theme-catalog", ["theme_category"]),
        ("plugin_package", "Plugins", "plugins", ["plugin_category"]),
        ("core_release", "Core Releases", "releases", []),
    ]
    content_types = [
        {
            "key": key,
            "label": label,
            "singular_label": label.rstrip("s"),
            "taxonomies": taxes,
            "rewrite_base": rb,
            "settings": {
                "public": True,
                "has_archive": True,
                "publication": "draft_publish",
                "hierarchical": False,
                "archive_per_page": 24,
                "default_sort": "menu_order_asc",
                "menu_icon": "sparkles",
                "show_in_menu": True,
                "supports": ["editor", "builder", "featured_image", "excerpt", "menu_order"],
            },
        }
        for key, label, rb, taxes in cpts
    ]
    pkg_fields = [
        _pub_field("package_id", "Package ID", "text", max_chars=64),
        _pub_field("latest_version", "Latest Version", "text", max_chars=32),
        _pub_field("min_cms_version", "Minimum CMS Version", "text", max_chars=32),
        _pub_field("security_advisory", "Security Advisory", "boolean", default=False),
        _pub_field("changelog_summary", "Changelog Summary", "textarea", max_chars=600),
        _pub_field("zip_sha256", "Vault ZIP SHA-256", "text", max_chars=64),
        _pub_field("zip_size_bytes", "Vault ZIP Size (bytes)", "number"),
        _pub_field("content_digest", "Canonical Content Digest", "text", max_chars=80),
        _pub_field(
            "release_history",
            "Previous Releases",
            "repeater",
            max_items=32,
            fields=[
                {"key": "version", "label": "Version", "type": "text", "max_chars": 32},
                {"key": "content_digest", "label": "Content Digest", "type": "text", "max_chars": 80},
                {"key": "zip_sha256", "label": "ZIP SHA-256", "type": "text", "max_chars": 64},
                {"key": "released_at", "label": "Released At", "type": "text", "max_chars": 48},
                {"key": "changelog", "label": "Changelog", "type": "textarea", "max_chars": 400},
            ],
        ),
        *_github_fields(),
    ]
    field_groups = [
        {
            "local_key": "template_meta",
            "title": "Cloud Template Metadata",
            "default_region": "sidebar",
            "location": [[{"param": "content_type", "op": "eq", "value": "cloud_template"}]],
            "fields": [
                _pub_field(
                    "template_kind",
                    "Template Kind",
                    "select",
                    allow_null=False,
                    default="section",
                    options=[{"value": "section", "label": "Section"}, {"value": "page", "label": "Full Page"}],
                ),
                _pub_field("min_cms_version", "Minimum CMS Version", "text", max_chars=32),
                _pub_field("mobile_preview", "Mobile Preview Image", "media", media_kind="image"),
                _pub_field("tags_csv", "Tags", "text", max_chars=240),
                *_github_fields(),
            ],
        },
        {
            "local_key": "theme_package_meta",
            "title": "Theme Package Release Metadata",
            "default_region": "sidebar",
            "location": [[{"param": "content_type", "op": "eq", "value": "theme_package"}]],
            "fields": [*pkg_fields, _pub_field("live_demo_url", "Live Demo Link", "link")],
        },
        {
            "local_key": "plugin_package_meta",
            "title": "Plugin Package Release Metadata",
            "default_region": "sidebar",
            "location": [[{"param": "content_type", "op": "eq", "value": "plugin_package"}]],
            "fields": [
                *pkg_fields,
                _pub_field(
                    "runtime_kind",
                    "Plugin Runtime",
                    "select",
                    allow_null=True,
                    options=[{"value": "wasm", "label": "WebAssembly"}, {"value": "js", "label": "JavaScript"}],
                ),
                _pub_field("permissions_summary", "Permissions Summary", "text", max_chars=240),
            ],
        },
        {
            "local_key": "core_release_meta",
            "title": "Core Release Metadata",
            "default_region": "sidebar",
            "location": [[{"param": "content_type", "op": "eq", "value": "core_release"}]],
            "fields": [
                _pub_field("release_version", "Release Version", "text", max_chars=32),
                _pub_field("security_advisory", "Security Advisory", "boolean", default=False),
                _pub_field("release_url", "Release Notes URL", "url"),
            ],
        },
    ]
    return {
        "manifest_version": 1,
        "theme_id": THEME_ID,
        "name": "Hub Test Theme",
        "version": "1.0.0",
        "default_locale": "en",
        "text_domain": THEME_ID,
        "core_tailwind": True,
        "templates": [
            {"kind": "index", "file": "index.html"},
            {"kind": "page", "file": "page.html"},
            {"kind": "single", "file": "single.html"},
            {"kind": "archive", "file": "archive.html"},
            {"kind": "not_found", "file": "404.html"},
            {"kind": "archive", "content_type": "cloud_template", "file": "archive-template.html"},
            {"kind": "single", "content_type": "cloud_template", "file": "single.html"},
        ],
        "parts": {"header": "template-part/header.html", "footer": "template-part/footer.html"},
        "part_formats": {"header": "blocks", "footer": "blocks"},
        "part_editor": {
            "header": {"label": "Header", "group": "primary", "data_context": "site", "preview_target": "index"},
            "footer": {"label": "Footer", "group": "primary", "data_context": "site", "preview_target": "index"},
        },
        "page_layouts": [
            {"key": "default", "label": "Default", "file": "page-layouts/default.html"},
            {"key": "full_width", "label": "Full Width", "file": "page-layouts/full-width.html"},
            {"key": "landing", "label": "Landing", "file": "page-layouts/landing.html"},
        ],
        "patterns": [
            {"key": "home_landing", "title": "Home Landing", "category": "landing", "file": "patterns/home-landing.json"},
            {"key": "templates_cloud_library", "title": "Cloud Library", "category": "showcase", "file": "patterns/templates-cloud-library.json"},
            {"key": "download_self_host", "title": "Download Self Host", "category": "download", "file": "patterns/download-self-host.json"},
        ],
        "design_tokens": {"colors": {"primary": "#091426", "surface": "#f7f9fb", "accent": "#2563eb"}},
        "assets": ["assets/cloud-gallery.mjs"],
        "scripts": [
            {
                "handle": "hub-test-gallery",
                "src": "assets/cloud-gallery.mjs",
                "location": "footer",
                "strategy": "defer",
                "module": True,
                "conditions": ["all"]
            }
        ],
        "declarations": {"taxonomy_definitions": tax, "content_types": content_types, "field_groups": field_groups},
    }


def _html_shell(body: str) -> str:
    return (
        '<!doctype html><html lang="{{ locale.language_tag }}"><head>'
        '<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">'
        "{{ od_head() }}</head><body>{{ od_part(\"header\") }}"
        f"<main>{body}</main>"
        "{{ od_part(\"footer\") }}{{ od_footer() }}</body></html>"
    )


def build_hub_test_theme_files() -> dict[str, bytes]:
    """Return a complete in-memory file map for hub-test-theme (4 Hub CPTs, Cloud gallery, Download release block, vi .mo)."""
    gallery_block = {
        "schema_version": 1,
        "id": f"{THEME_ID}/cloud-library-gallery",
        "title": "Cloud Template Library Gallery",
        "category": "interactive",
        "icon": "layout",
        "render": "render.html",
        "fields": [
            {"type": "text", "key": "title", "label": "Title", "max_chars": 120, "default": "Cloud Template Library"},
            {"type": "textarea", "key": "subtitle", "label": "Description", "max_chars": 240, "default": "Cloud catalog templates."},
            {"type": "text", "key": "catalog_url", "label": "Catalog URL", "max_chars": 240, "default": "/cloud-library/v1/index.json"},
        ],
    }
    gallery_render = """<section data-cloud-gallery data-cloud-catalog-url="{{ catalog_url | default('/cloud-library/v1/index.json') }}">
  <h1>{{ title }}</h1><p>{{ subtitle }}</p>
  <div style="display:flex;flex-wrap:wrap;gap:8px;max-width:100%;">
    <button type="button" data-cloud-kind="all">All</button>
    <button type="button" data-cloud-kind="section">Sections</button>
    <button type="button" data-cloud-kind="page">Full Pages</button>
    <input type="search" data-cloud-search style="max-width:100%;" />
    <select data-cloud-category style="max-width:100%;"><option value="all">All categories</option></select>
    <select data-cloud-collection style="max-width:100%;"><option value="all">All collections</option></select>
  </div>
  <p data-cloud-status></p>
  <div data-cloud-grid style="display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,260px),1fr));gap:16px;"></div>
  <dialog data-cloud-dialog style="max-width:calc(100vw - 24px);">
    <button type="button" data-cloud-vp="desktop">Desktop</button>
    <button type="button" data-cloud-vp="mobile">Mobile</button>
    <button type="button" data-cloud-dialog-close>Close</button>
    <div data-cloud-dialog-frame></div>
  </dialog>
</section>"""
    dl_block = {
        "schema_version": 1,
        "id": f"{THEME_ID}/os-download-grid",
        "title": "OS Download Grid",
        "category": "marketing",
        "icon": "download",
        "render": "render.html",
        "fields": [{"type": "text", "key": "title", "label": "Title", "max_chars": 120, "default": "Download OpenDash CMS"}],
    }
    dl_render = """<section><h1>{{ title }}</h1>{% set rels = od_query("core_release", limit=1, sort="id_desc") %}{% if rels %}{% set r = rels[0] %}<div><strong>v{{ r.fields.release_version }}</strong>{% if r.fields.security_advisory %}<span>{{ __("Security Advisory", "hub-test-theme") }}</span>{% endif %}<span>{{ r.title }}</span></div>{% endif %}</section>"""
    gallery_js = """(() => {
  const roots = document.querySelectorAll('[data-cloud-gallery]');
  for (const root of roots) {
    const url = root.dataset.cloudCatalogUrl || '/cloud-library/v1/index.json';
    const grid = root.querySelector('[data-cloud-grid]');
    const status = root.querySelector('[data-cloud-status]');
    const search = root.querySelector('[data-cloud-search]');
    const cat = root.querySelector('[data-cloud-category]');
    const col = root.querySelector('[data-cloud-collection]');
    const dialog = root.querySelector('[data-cloud-dialog]');
    const frame = root.querySelector('[data-cloud-dialog-frame]');
    const closeBtn = root.querySelector('[data-cloud-dialog-close]');
    const vpBtns = Array.from(root.querySelectorAll('[data-cloud-vp]'));
    let items = [], kind = 'all', vp = 'desktop', active = null;
    const resolveUrl = (raw) => {
      if (typeof raw !== 'string' || !raw.trim()) return '';
      if (raw.startsWith('/') || raw.startsWith('https://') || raw.startsWith('http://')) return raw;
      try {
        return new URL(raw, new URL(url, window.location.origin)).pathname;
      } catch {
        return raw;
      }
    };
    const renderPreview = () => {
      if (!frame || !active) return;
      frame.replaceChildren();
      const img = document.createElement('img');
      img.src = resolveUrl(vp === 'mobile' && active.mobile_preview_url ? active.mobile_preview_url : (active.preview_url || ''));
      img.alt = active.title || active.slug || '';
      img.style.maxWidth = '100%';
      frame.appendChild(img);
    };
    const render = () => {
      const q = (search?.value || '').trim().toLowerCase();
      const c = cat?.value || 'all', cl = col?.value || 'all';
      const rows = items.filter(i => (kind === 'all' || i.kind === kind) && (c === 'all' || i.category === c) && (cl === 'all' || i.collection === cl) && (!q || `${i.title} ${i.description || ''}`.toLowerCase().includes(q)));
      grid.replaceChildren();
      status.hidden = rows.length > 0;
      rows.forEach((item, idx) => {
        const card = document.createElement('article');
        card.dataset.cloudCard = item.slug;
        card.style.minWidth = '0';
        if (item.preview_url) {
          const img = document.createElement('img');
          img.src = resolveUrl(item.preview_url);
          img.alt = item.title || item.slug;
          img.style.maxWidth = '100%';
          img.style.height = 'auto';
          if (idx >= 6) img.loading = 'lazy';
          card.appendChild(img);
        }
        const h3 = document.createElement('h3');
        h3.textContent = item.title || item.slug;
        card.appendChild(h3);
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.dataset.cloudPreview = item.slug;
        btn.textContent = 'Preview';
        btn.addEventListener('click', () => { active = item; vp = 'desktop'; renderPreview(); dialog?.showModal?.(); });
        card.appendChild(btn);
        grid.appendChild(card);
      });
    };
    root.querySelectorAll('[data-cloud-kind]').forEach(b => b.addEventListener('click', () => { kind = b.dataset.cloudKind || 'all'; render(); }));
    search?.addEventListener('input', render);
    cat?.addEventListener('change', render);
    col?.addEventListener('change', render);
    closeBtn?.addEventListener('click', () => dialog?.close?.());
    vpBtns.forEach(b => b.addEventListener('click', () => { vp = b.dataset.cloudVp === 'mobile' ? 'mobile' : 'desktop'; renderPreview(); }));
    fetch(url).then(r => r.json()).then(d => {
      items = Array.isArray(d?.items) ? d.items : [];
      for (const c of Array.isArray(d?.categories) ? d.categories : []) {
        const o = document.createElement('option'); o.value = c.key; o.textContent = c.label || c.key; cat?.appendChild(o);
      }
      for (const c of Array.isArray(d?.collections) ? d.collections : []) {
        const o = document.createElement('option'); o.value = c.key; o.textContent = c.label || c.key; col?.appendChild(o);
      }
      render();
    }).catch(() => {});
  }
})();
"""
    wrap_layout = lambda inner: f'<!-- od:layout {{"key":"main"}} -->{inner}<!-- /od:layout -->'
    single_layout = wrap_layout(
        '<!-- od:core/section {"id":"sec-single","props":{}} --><!-- od:core/row {"id":"row-single","props":{}} -->'
        '<!-- od:core/column {"id":"col-single","props":{}} --><!-- od:core/entry-title {"id":"ent-title","props":{"tag":"h1"}} /-->'
        '<!-- od:core/entry-content {"id":"ent-content","props":{"prose_style":"none"}} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    )
    archive_tpl = wrap_layout(
        f'<!-- od:core/section {{"id":"sec-gallery","props":{{}}}} --><!-- od:core/row {{"id":"row-gallery","props":{{}}}} -->'
        f'<!-- od:core/column {{"id":"col-gallery","props":{{}}}} --><!-- od:{THEME_ID}/cloud-library-gallery {{"id":"blk-gallery","props":{{"title":"Cloud Template Library","catalog_url":"/cloud-library/v1/index.json"}}}} /-->'
        f'<!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    )
    layout_html = _html_shell('<!-- od:layout {"key":"main"} --><!-- od:core/entry-content {"id":"lay-content","props":{}} /--><!-- /od:layout -->')
    header_html = '<!-- od:core/section {"id":"sec-header","props":{}} --><!-- od:core/row {"id":"row-header","props":{}} --><!-- od:core/column {"id":"col-header","props":{}} --><!-- od:core/text {"id":"blk-header-text","props":{"content":"<p>OpenDash Hub</p>"}} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    footer_html = '<!-- od:core/section {"id":"sec-footer","props":{}} --><!-- od:core/row {"id":"row-footer","props":{}} --><!-- od:core/column {"id":"col-footer","props":{}} --><!-- od:core/text {"id":"blk-footer-text","props":{"content":"<p>OpenDash Hub</p>"}} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->'
    pat_home = {"schema_version": 1, "blocks": [{"id": "pat-home-sec", "block_id": "core/section", "props": {"tag": "section"}, "children": [{"id": "pat-home-row", "block_id": "core/row", "props": {"columns": 1}, "children": [{"id": "pat-home-col", "block_id": "core/column", "props": {"span": 12}, "children": [{"id": "pat-home-h1", "block_id": "core/heading", "props": {"level": "h1", "text": "OpenDash Hub Test Home"}}]}]}]}]}
    pat_cloud = {"schema_version": 1, "blocks": [{"id": "pat-cloud-sec", "block_id": "core/section", "props": {"tag": "section"}, "children": [{"id": "pat-cloud-row", "block_id": "core/row", "props": {"columns": 1}, "children": [{"id": "pat-cloud-col", "block_id": "core/column", "props": {"span": 12}, "children": [{"id": "pat-cloud-blk", "block_id": f"{THEME_ID}/cloud-library-gallery", "props": {"title": "Cloud Template Library", "catalog_url": "/cloud-library/v1/index.json"}}]}]}]}]}
    pat_dl = {"schema_version": 1, "blocks": [{"id": "pat-dl-sec", "block_id": "core/section", "props": {"tag": "section"}, "children": [{"id": "pat-dl-row", "block_id": "core/row", "props": {"columns": 1}, "children": [{"id": "pat-dl-col", "block_id": "core/column", "props": {"span": 12}, "children": [{"id": "pat-dl-blk", "block_id": f"{THEME_ID}/os-download-grid", "props": {"title": "Download OpenDash CMS"}}]}]}]}]}
    vi_translations = {"Title": "Tiêu đề Hub", "Description": "Mô tả Hub", "Security Advisory": "Cảnh báo bảo mật"}
    po_text = 'msgid ""\nmsgstr ""\n"Content-Type: text/plain; charset=UTF-8\\n"\n"Language: vi\\n"\n\n' + "\n".join(
        f'msgid {json.dumps(k)}\nmsgstr {json.dumps(v)}\n' for k, v in vi_translations.items()
    )
    return {
        "theme.json": json.dumps(build_hub_test_manifest(), indent=2).encode("utf-8"),
        "index.html": _html_shell(wrap_layout('<!-- od:core/section {"id":"sec-index","props":{}} --><!-- od:core/row {"id":"row-index","props":{}} --><!-- od:core/column {"id":"col-index","props":{}} --><!-- od:core/heading {"id":"hd-index","props":{"level":"h1","text":"Home"}} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->')).encode("utf-8"),
        "page.html": _html_shell(single_layout).encode("utf-8"),
        "single.html": _html_shell(single_layout).encode("utf-8"),
        "archive.html": _html_shell(wrap_layout('<!-- od:core/section {"id":"sec-archive","props":{}} --><!-- od:core/row {"id":"row-archive","props":{}} --><!-- od:core/column {"id":"col-archive","props":{}} --><!-- od:core/heading {"id":"hd-archive","props":{"level":"h1","text":"Archive"}} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->')).encode("utf-8"),
        "404.html": _html_shell(wrap_layout('<!-- od:core/section {"id":"sec-notfound","props":{}} --><!-- od:core/row {"id":"row-notfound","props":{}} --><!-- od:core/column {"id":"col-notfound","props":{}} --><!-- od:core/heading {"id":"hd-notfound","props":{"level":"h1","text":"Not Found"}} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->')).encode("utf-8"),
        "archive-template.html": _html_shell(archive_tpl).encode("utf-8"),
        "template-part/header.html": header_html.encode("utf-8"),
        "template-part/footer.html": footer_html.encode("utf-8"),
        "page-layouts/default.html": layout_html.encode("utf-8"),
        "page-layouts/full-width.html": layout_html.encode("utf-8"),
        "page-layouts/landing.html": layout_html.encode("utf-8"),
        "blocks/cloud-library-gallery/block.json": json.dumps(gallery_block, indent=2).encode("utf-8"),
        "blocks/cloud-library-gallery/render.html": gallery_render.encode("utf-8"),
        "blocks/os-download-grid/block.json": json.dumps(dl_block, indent=2).encode("utf-8"),
        "blocks/os-download-grid/render.html": dl_render.encode("utf-8"),
        "assets/cloud-gallery.mjs": gallery_js.encode("utf-8"),
        "patterns/home-landing.json": json.dumps(pat_home, indent=2).encode("utf-8"),
        "patterns/templates-cloud-library.json": json.dumps(pat_cloud, indent=2).encode("utf-8"),
        "patterns/download-self-host.json": json.dumps(pat_dl, indent=2).encode("utf-8"),
        f"languages/{THEME_ID}-vi.po": po_text.encode("utf-8"),
        f"languages/{THEME_ID}-vi.mo": compile_mo(vi_translations),
    }


def build_hub_test_theme_zip() -> bytes:
    """Package hub-test-theme as a deterministically zipped Theme Format V1 byte payload."""
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zf:
        for rel, data in sorted(build_hub_test_theme_files().items()):
            zf.writestr(rel, data)
    return out.getvalue()


def get_hub_test_pattern(rel_path: str) -> dict:
    """Return a parsed BuilderDocument pattern from the in-memory hub-test-theme."""
    raw = build_hub_test_theme_files()[rel_path]
    return json.loads(raw.decode("utf-8"))
