mod cron;
pub mod file_editor;
mod jobs;
mod packages_and_lifecycle;
pub(crate) mod public_assets;
mod settings_and_actions;
mod types;

pub use crate::storage::plugin_projections::maybe_spawn_projection_recompute;
pub use cron::{global_cron_guard, router as cron_router};
pub(crate) use file_editor::{list_plugins_enriched, toggle_plugin_state};
pub use jobs::router as jobs_router;
pub use packages_and_lifecycle::*;
pub use settings_and_actions::*;
pub use types::*;

#[cfg(test)]
#[path = "tests/declarative_ui_tests.rs"]
mod declarative_ui_tests;
