mod auto_discover;
mod diagnostics;
mod source_graph;
pub(crate) use auto_discover::*;
pub use diagnostics::*;
pub(crate) use source_graph::*;
mod source_validation;
pub(crate) use source_validation::*;
mod source_cache;
use source_cache::*;
mod layout_regions;
mod part_sources;
pub use layout_regions::*;
pub use part_sources::*;
mod package;
mod resolver;
mod types;

pub use package::*;
pub use resolver::*;
pub use types::*;

#[cfg(test)]
#[path = "tests/s03_package_block_tests.rs"]
mod s03_package_block_tests;
#[cfg(test)]
#[path = "tests/tests/mod.rs"]
mod tests;
