# OpenDash Embedded Assets (`opendash-embedded-assets`)

Leaf workspace crate isolating static Admin UI embedding (`cms/admin/dist/` via `rust-embed`, with forwarded feature `debug-embed = ["rust-embed/debug-embed"]`), build-time GNU Gettext compilation (`cms/l10n/vi.po` → `$OUT_DIR/vi.mo`, `opendash-starter-vi.po` → `$OUT_DIR/opendash-starter-vi.mo`), built-in 59 core block schemas/templates, built-in `opendash-starter` theme + Tailwind/Blocks assets, `error_codes.json`, and `opendash.pot`.

Keeping `build.rs`, `rust-embed`, and static `include_*` macros in this leaf crate prevents asset, translation, block, or Starter edits from triggering downstream recompiles in core crates before linking.
