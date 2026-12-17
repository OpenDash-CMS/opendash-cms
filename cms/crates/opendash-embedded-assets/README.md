# OpenDash Embedded Assets (`opendash-embedded-assets`)

Leaf workspace crate isolating static Admin UI embedding (`cms/admin/dist/` via `rust-embed`, with forwarded feature `debug-embed = ["rust-embed/debug-embed"]`), build-time GNU Gettext compilation (`cms/l10n/vi.po` → `$OUT_DIR/vi.mo`, `opendash-starter-vi.po` → `$OUT_DIR/opendash-starter-vi.mo`, `opendash-storefront-{vi,en}.po` → `$OUT_DIR/opendash-storefront-{vi,en}.mo`), built-in 100 core block schemas/templates, pre-installed built-in `opendash-starter` (`v3.0.0`) & `opendash-storefront` (`v1.1.0`) theme packages + Tailwind/Blocks assets, `error_codes.json`, and `opendash.pot`.

Keeping `build.rs`, `rust-embed`, and static `include_*` macros in this leaf crate prevents asset, translation, block, or Starter edits from triggering downstream recompiles in core crates before linking.
