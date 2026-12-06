mod replace;
pub use replace::*;
// Per-operation media locations; no global in-memory media library or static uploads mount.
use super::*;
use opendash_core::package_storage::MediaLocation;

#[cfg(test)]
mod tests;

impl MediaStore {
    pub fn with_location(&self, location: Option<MediaLocation>) -> Self {
        Self {
            root: self.root.clone(),
            read_gate: self.read_gate.clone(),
            location,
        }
    }
    pub fn for_asset(&self, asset: &MediaAsset) -> ApiResult<Self> {
        let location = asset
            .original_relative_path
            .as_ref()
            .map(|path| {
                MediaLocation::new(path.clone(), asset.thumbnail_relative_path.clone())
                    .map_err(ApiError::internal)
            })
            .transpose()?;
        Ok(self.with_location(location))
    }
    pub fn stored_variant_relative_path(
        &self,
        id: &str,
        version: i64,
        spec: MediaVariantSpec,
        format: MediaVariantFormat,
    ) -> ApiResult<String> {
        match &self.location {
            Some(location) => location
                .variant(spec.as_str(), format.extension())
                .map_err(ApiError::bad_request),
            None => Self::variant_relative_path(id, version, spec, format),
        }
    }
}
