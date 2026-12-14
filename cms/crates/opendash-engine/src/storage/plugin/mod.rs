mod cron;
mod editor_ops;
pub(crate) mod icons;
mod jobs;
mod read;
mod revision_templates;
mod types;
mod uninstall;
mod write;

pub use cron::*;
pub use editor_ops::*;
pub use jobs::*;
pub use read::*;
pub use revision_templates::{install_plugin_revision, install_plugin_revision_with_l10n};
pub use types::*;
pub use uninstall::*;
pub use write::*;

#[cfg(test)]
#[path = "tests/s03_revision_tests.rs"]
mod s03_revision_tests;

mod folder_provenance;
pub use folder_provenance::folder_slug_for_plugin;

#[cfg(test)]
mod uninstall_tests;

pub(crate) fn plugin_package_guard() -> &'static tokio::sync::Mutex<()> {
    static GUARD: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();
    GUARD.get_or_init(|| tokio::sync::Mutex::new(()))
}
