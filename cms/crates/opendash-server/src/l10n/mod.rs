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

/// Returns the compiled Core `vi.mo` binary catalog bundled by `opendash-embedded-assets`.
pub const fn embedded_vi_mo() -> &'static [u8] {
    opendash_embedded_assets::embedded_vi_mo()
}

#[cfg(test)]
mod completeness_tests;
#[cfg(test)]
mod metadata_benchmark_tests;
#[cfg(test)]
mod tests;
