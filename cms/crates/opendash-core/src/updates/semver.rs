//! Strict SemVer 2.0.0 parser, precedence ordering, and conservative
//! auto-update / compatibility decision rules.

use std::{cmp::Ordering, fmt};

use super::UpdatesCoreError;

#[derive(Debug, Clone, Eq)]
pub struct SemverVersion {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
    pub build: Option<String>,
}

impl SemverVersion {
    pub fn parse(raw: &str) -> Result<Self, UpdatesCoreError> {
        let trimmed = raw.trim();
        if !crate::id::validate_semver(trimmed) {
            return Err(UpdatesCoreError::InvalidSemver(raw.to_owned()));
        }
        let mut build_split = trimmed.splitn(2, '+');
        let main_and_pre = build_split.next().unwrap_or("");
        let build = build_split.next().map(ToOwned::to_owned);

        let mut pre_split = main_and_pre.splitn(2, '-');
        let nums_part = pre_split.next().unwrap_or("");
        let pre = pre_split.next().map(ToOwned::to_owned);

        let mut nums = nums_part.split('.');
        let major = nums
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or_else(|| UpdatesCoreError::InvalidSemver(raw.to_owned()))?;
        let minor = nums
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or_else(|| UpdatesCoreError::InvalidSemver(raw.to_owned()))?;
        let patch = nums
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or_else(|| UpdatesCoreError::InvalidSemver(raw.to_owned()))?;

        Ok(Self {
            major,
            minor,
            patch,
            pre,
            build,
        })
    }
}

impl fmt::Display for SemverVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(pre) = &self.pre {
            write!(f, "-{pre}")?;
        }
        if let Some(build) = &self.build {
            write!(f, "+{build}")?;
        }
        Ok(())
    }
}

fn compare_pre_identifiers(a: &str, b: &str) -> Ordering {
    let a_num = a.bytes().all(|c| c.is_ascii_digit());
    let b_num = b.bytes().all(|c| c.is_ascii_digit());
    match (a_num, b_num) {
        (true, true) => {
            // SemVer guarantees valid numeric pre-release identifiers have no leading zeroes.
            a.len().cmp(&b.len()).then_with(|| a.cmp(b))
        }
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => a.cmp(b),
    }
}

fn compare_prerelease(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(sa), Some(sb)) => {
            let mut ia = sa.split('.');
            let mut ib = sb.split('.');
            loop {
                match (ia.next(), ib.next()) {
                    (None, None) => return Ordering::Equal,
                    (None, Some(_)) => return Ordering::Less,
                    (Some(_), None) => return Ordering::Greater,
                    (Some(pa), Some(pb)) => {
                        let ord = compare_pre_identifiers(pa, pb);
                        if ord != Ordering::Equal {
                            return ord;
                        }
                    }
                }
            }
        }
    }
}

impl Ord for SemverVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| compare_prerelease(self.pre.as_deref(), other.pre.as_deref()))
    }
}

impl PartialOrd for SemverVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for SemverVersion {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

pub fn cms_satisfies_min_version_strict(
    current_cms: &str,
    min_required: Option<&str>,
) -> Result<bool, UpdatesCoreError> {
    let current = SemverVersion::parse(current_cms)?;
    let Some(min_raw) = min_required else {
        return Ok(true);
    };
    let required = SemverVersion::parse(min_raw)?;
    Ok(current >= required)
}

pub fn is_auto_update_eligible(current: &str, candidate: &str) -> Result<bool, UpdatesCoreError> {
    let cur = SemverVersion::parse(current)?;
    let cand = SemverVersion::parse(candidate)?;
    if cand <= cur || cand.pre.is_some() {
        return Ok(false);
    }
    if cur.major >= 1 {
        Ok(cand.major == cur.major)
    } else {
        Ok(cand.major == 0 && cand.minor == cur.minor && cand.patch > cur.patch)
    }
}

pub fn requires_major_upgrade_confirm(
    current: &str,
    candidate: &str,
) -> Result<bool, UpdatesCoreError> {
    let cur = SemverVersion::parse(current)?;
    let cand = SemverVersion::parse(candidate)?;
    if cand <= cur {
        return Ok(false);
    }
    Ok(cand.major > cur.major
        || (cur.major == 0 && cand.minor > cur.minor)
        || cand.pre.is_some())
}
