//! Parameterized media metadata persistence, responsive variants, and referential checks.

mod queries;
mod refs;
mod replace_jobs;
mod types;
mod variants;

pub use queries::*;
pub use refs::*;
pub use replace_jobs::*;
pub use types::*;
pub use variants::*;

mod metadata;
pub use metadata::*;

#[cfg(test)]
mod metadata_tests;
