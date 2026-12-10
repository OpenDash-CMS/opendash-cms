use super::*;

mod find_revision_by_id;
pub use find_revision_by_id::*;
mod activate_revision;
pub use activate_revision::*;
mod load_active_theme;
pub use load_active_theme::*;
mod template_selections;
pub use template_selections::*;
mod folder;
pub use folder::*;
mod list;
pub use list::*;
mod package_assets;
pub use package_assets::*;
mod delete;
pub use delete::*;

// Serializes revision publication with ref-counted file cleanup within this process.
pub(super) async fn revision_files_guard() -> tokio::sync::MutexGuard<'static, ()> {
    static GATE: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();
    GATE.get_or_init(|| tokio::sync::Mutex::new(()))
        .lock()
        .await
}
