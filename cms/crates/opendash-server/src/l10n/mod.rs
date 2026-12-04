pub mod error_catalog;
pub mod error_policy;
pub mod extract;
pub mod host_extractors;
pub mod metadata_projection;
pub mod metadata_references;
pub mod metadata_response;
pub mod metadata_sources;
pub mod registry;

pub use registry::{CatalogRegistry, CatalogSnapshot, L10nScope, PreSerializedCatalog};

pub const EMBEDDED_VI_MO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vi.mo"));

#[cfg(test)]
mod completeness_tests;
#[cfg(test)]
mod metadata_benchmark_tests;
#[cfg(test)]
mod tests;
