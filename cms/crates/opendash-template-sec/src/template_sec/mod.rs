mod block_validator;
mod cache;
mod composition;
pub mod css_trust;
mod filters;
mod image_nonces;
mod nonces;
mod policy;
mod theme_validator;

static TEMPLATE_RNG: std::sync::OnceLock<ring::rand::SystemRandom> = std::sync::OnceLock::new();

pub(crate) fn fill_random_bytes(buf: &mut [u8], err: &'static str) -> Result<(), &'static str> {
    use ring::rand::SecureRandom;
    TEMPLATE_RNG
        .get_or_init(ring::rand::SystemRandom::new)
        .fill(buf)
        .map_err(|_| err)
}

pub use block_validator::*;
pub use cache::*;
pub use composition::*;
pub use css_trust::validate_trusted_css_breakout_only;
pub use filters::*;
pub use image_nonces::*;
pub use nonces::*;
pub use policy::*;
pub use theme_validator::*;

#[cfg(test)]
#[path = "tests/composition_tests/mod.rs"]
mod composition_tests;
#[cfg(test)]
#[path = "tests/s02_trusted_engine_tests.rs"]
mod s02_trusted_engine_tests;
#[cfg(test)]
#[path = "tests/search_form_template_tests.rs"]
mod search_form_template_tests;
#[cfg(test)]
#[path = "tests/spec1_s01_tests.rs"]
mod spec1_s01_tests;
#[cfg(test)]
#[path = "tests/trusted_theme_markup_tests.rs"]
mod trusted_theme_markup_tests;
