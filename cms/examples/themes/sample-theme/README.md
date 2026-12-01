# Sample Theme (`sample-theme`)

## Overview

Minimal Theme Format V1 reference package (`theme_id: "sample-theme"`, `manifest_version: 1`, `version: "1.1.0"`) illustrating [full HTML roots with editable Studio regions](../../../../docs/designs/studio-editable-theme-parts-and-full-documents.md), C-SEC helpers from [Theme Ergonomics](../../../../docs/designs/theme-ergonomics-and-csec-helpers.md), and guarded write-time plugin projections (`entry.ext["rust-seo-plugin"]`) produced by [rust-seo-plugin](../../plugins/rust-seo-plugin/README.md).

Package layout:
- [theme.json](theme.json): Theme Format V1 manifest declaring templates and explicit static assets.
- [single.html](single.html): Single-entry MiniJinja template compliant with `UndefinedBehavior::Strict` and C-SEC rules.
- [template-part/entry-meta.html](template-part/entry-meta.html): Read-only HTML metadata and optional plugin badge, referenced by a selectable Template Part block.
- `assets/`: Static stylesheet in [assets/app.css](assets/app.css).

## Interface

- **Manifest Contract ([theme.json](theme.json)):**
  - `manifest_version: 1`, `theme_id: "sample-theme"`, `templates: [{ "kind": "single", "file": "single.html" }]`, `assets: ["assets/app.css"]`.
- **Template Context & Helpers ([single.html](single.html)):**
  - Owns the full document and `od_head()`/`od_footer()` integrations. Its `od:layout` main region uses native Breadcrumbs, Entry Title, Entry Content and Related Entries blocks. The stylesheet is enqueued by the manifest.
  - The metadata part reads publication date/reading time and optional plugin badge data safely under strict undefined checking:
    ```jinja
    {% set seo_ext = entry.ext["rust-seo-plugin"] | default({}) %}
    {% if seo_ext.badge | default("") %}
      <span class="sample-badge">{{ seo_ext.badge | default("") }}</span>
    {% endif %}
    ```
- **Offline Validator:** `opendash --check-theme` invokes `[cms/crates/opendash-server/src/theme/:check_theme_path]` via `[cms/crates/opendash-server/src/main.rs:run_check_cli_flag]`.

## Invariants

- **Explicit Asset Declaration (D01):** Only files declared in [theme.json](theme.json) (`theme.json`, `single.html`, `template-part/entry-meta.html`, `assets/app.css`) may appear in an uploadable theme ZIP; exclude `README.md`.
- **`UndefinedBehavior::Strict` Safety:** Optional context keys (`locale`, `entry.ext["rust-seo-plugin"]`, `seo_ext.badge`) are guarded with `| default(...)` prior to nested field access.
- **C-SEC Compliance:** [single.html](single.html) has exactly one native Entry Content slot inside its editable main region; no legacy root fragment or second content consumer is used.

## Side Effects

- None; this directory holds static theme package files validated read-only by `opendash --check-theme` or archived into a ZIP for Admin theme upload.

## Verification

Validate the theme directory offline (`[cms/crates/opendash-server/src/theme/:check_theme_path]`, also covered by `cms/crates/opendash-server/tests/theme/theme_ergonomics.rs`):

```bash
./cms/target/release/opendash --check-theme cms/examples/themes/sample-theme
```

To test an uploadable runtime archive (excluding `README.md`):

```bash
zip -r /tmp/sample-theme.zip theme.json single.html template-part/entry-meta.html assets/app.css
./cms/target/release/opendash --check-theme /tmp/sample-theme.zip
```
