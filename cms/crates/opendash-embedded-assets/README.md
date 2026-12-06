# OpenDash Embedded Assets (`opendash-embedded-assets`)

Leaf workspace crate isolating static Admin UI embedding (`cms/admin/dist/` via `rust-embed`, with forwarded feature `debug-embed = ["rust-embed/debug-embed"]`) and build-time GNU Gettext compilation (`cms/l10n/vi.po` → `$OUT_DIR/vi.mo`) behind [`get_admin_asset`](src/lib.rs) and [`embedded_vi_mo`](src/lib.rs).

Keeping `build.rs` and `rust-embed` proc-macro expansion in this tiny leaf crate prevents frontend or `vi.po` edits from invalidating incremental codegen for [`opendash-server`](../opendash-server/README.md).
