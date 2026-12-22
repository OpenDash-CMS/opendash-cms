mod commerce_permalinks;
mod commerce_settings;
mod extension_settings;
mod general;
mod general_bootstrap;
mod locales;
pub mod media_performance;
pub mod performance;
mod public_site;
mod reading;
mod runtime_policies;
mod theme_options;

pub use commerce_permalinks::*;
pub use commerce_settings::*;
pub use extension_settings::*;
pub use general::*;
pub use general_bootstrap::*;
pub use locales::*;
pub use public_site::*;
pub use reading::*;
pub use runtime_policies::*;
pub use theme_options::*;

#[cfg(test)]
#[path = "tests/general_and_options_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/extension_settings_tests.rs"]
mod plugin_settings_s02_tests;

pub mod performance_v11;
#[cfg(test)]
#[path = "tests/s05_policy_tests.rs"]
mod s05_policy_tests;
