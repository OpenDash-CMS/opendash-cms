//! Wire types for the offline migration command. No executable SQL in a plan.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub type Counts = BTreeMap<String, i64>;
pub type SourceProfile = i64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MigrationPlan {
    pub version: u32,
    pub source_profile: SourceProfile,
    pub source_digest: String,
    pub manifest_digest: String,
    pub executable_digest: String,
    pub target_checksum: String,
    pub mapping_digest: String,
    pub bytes: u64,
    pub files: usize,
    pub limits: [u64; 5],
    pub counts: Counts,
    pub excluded: Counts,
    pub transformations: BTreeMap<String, String>,
    pub status: String,
}
#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct VerifyReceipt {
    pub version: u32,
    pub job: String,
    pub plan_sha256: String,
    pub candidate_digest: String,
    pub verified: bool,
}
#[derive(Serialize)]
pub struct Diagnostic<'a> {
    pub code: &'a str,
    pub domain: &'a str,
    pub severity: &'a str,
    pub remediation: &'a str,
}
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Disposition {
    Copy,
    New,
    Derive,
    Expire,
    Sequence,
    Sanitize,
    DraftFirst,
    Registrations,
}
