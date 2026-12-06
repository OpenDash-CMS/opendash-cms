use rust_embed::RustEmbed;
use std::borrow::Cow;

#[derive(RustEmbed)]
#[folder = "../../admin/dist/"]
struct AdminAssets;

const EMBEDDED_VI_MO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vi.mo"));

/// Reads a static Admin asset from `cms/admin/dist/` via `rust-embed`.
pub fn get_admin_asset(path: &str) -> Option<Cow<'static, [u8]>> {
    AdminAssets::get(path).map(|file| file.data)
}

/// Returns the compiled GNU Gettext `vi.mo` binary catalog built from `cms/l10n/vi.po`.
pub const fn embedded_vi_mo() -> &'static [u8] {
    EMBEDDED_VI_MO
}
