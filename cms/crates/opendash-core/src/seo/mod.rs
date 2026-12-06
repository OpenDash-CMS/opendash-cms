//! Shared, I/O-free SEO authoring contracts.
mod analysis;
mod extract;
mod extract_blocks;
mod policy;
mod templates;
mod types;

pub use analysis::*;
pub use extract::*;
pub use policy::*;
pub use templates::*;
pub use types::*;

#[cfg(test)]
mod tests;
