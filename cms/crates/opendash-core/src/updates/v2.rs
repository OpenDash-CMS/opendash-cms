//! A separate wire format. V1 still requires an expiry on every decode.
use super::{
    CoreReleaseChannelV1, OfficialPackageReleaseV1, UpdatesCoreError, validation::validate_contents,
};
use serde::{Deserialize, Serialize};
use url::Url;
pub const UPDATES_V2_URL: &str = "https://opendashcms.com/updates/v2/";
pub const UPDATES_V2_DOMAIN: &[u8] = b"opendash-updates-v2\0";
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FeedVersion {
    V1,
    V2,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdatesIndexV2 {
    pub schema_version: u8,
    pub sequence: u64,
    pub generated_at: String,
    pub core: CoreReleaseChannelV1,
    pub packages: Vec<OfficialPackageReleaseV1>,
}
pub fn package_path(pkg: &OfficialPackageReleaseV1) -> String {
    format!(
        "packages/{}s/{}-{}.zip",
        pkg.kind.as_str(),
        pkg.package_id,
        pkg.version
    )
}
impl UpdatesIndexV2 {
    pub fn validate(&self, base: &Url) -> Result<(), UpdatesCoreError> {
        if self.schema_version != 2 {
            return Err(UpdatesCoreError::InvalidSchemaVersion(self.schema_version));
        }
        if self.sequence == 0 {
            return Err(UpdatesCoreError::InvalidSequence);
        }
        if !self.generated_at.ends_with('Z') || self.generated_at.as_bytes().get(10) != Some(&b'T')
        {
            return Err(UpdatesCoreError::MissingTimestamp);
        }
        validate_contents(&self.core, &self.packages, base)?;
        for p in &self.packages {
            if p.download_url != package_path(p) {
                return Err(UpdatesCoreError::UnsafeUpdateUrl);
            }
            if p.known_version_digests
                .get(&p.version)
                .is_some_and(|v| v != &p.content_digest)
            {
                return Err(UpdatesCoreError::InvalidSha256);
            }
        }
        Ok(())
    }
}
