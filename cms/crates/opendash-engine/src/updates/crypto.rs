//! Offline Ed25519 signing and fail-closed verification for `UpdatesV1` feeds.

use std::fmt;

use opendash_core::updates::{
    MAX_FEED_LIFETIME_SECS, MAX_UPDATE_INDEX_BYTES, MAX_UPDATE_SIG_BYTES,
    OFFICIAL_UPDATES_DEFAULT_URL, UPDATES_SCHEMA_VERSION, UPDATES_SIGNING_DOMAIN,
    UpdatesIndexSignatureV1, UpdatesIndexV1, valid_update_key_id, validate_updates_index,
};
use ring::{
    rand::SystemRandom,
    signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey},
};
use url::Url;

pub const OFFICIAL_UPDATE_PUBKEYS: &[(&str, Option<[u8; 32]>)] = &[
    (
        "opendash-2026-primary",
        Some([
            0x5e, 0x96, 0xf3, 0x60, 0x42, 0xc1, 0xfa, 0xbd, 0xe5, 0x4f, 0xc6, 0x51, 0x72, 0x3c,
            0x69, 0xdb, 0x0e, 0x8a, 0x9a, 0xa1, 0x73, 0x2c, 0x2f, 0xcd, 0x4c, 0xf8, 0x32, 0xb8,
            0xb9, 0x0c, 0x44, 0x4d,
        ]),
    ),
    ("opendash-2026-next", None),
];

pub const REVOKED_UPDATE_KEY_IDS: &[&str] = &[];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdatesVerifyError {
    InvalidTestKeyConfig,
    InvalidSignature(String),
    KeyRevoked(String),
    UnknownKey(String),
    StaleFeed,
    RollbackDetected,
    InvalidFeedPayload(String),
}

impl fmt::Display for UpdatesVerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTestKeyConfig => {
                f.write_str("Invalid updates test public key configuration.")
            }
            Self::InvalidSignature(msg) => write!(f, "Invalid update feed signature: {msg}"),
            Self::KeyRevoked(id) => write!(f, "Update signing key has been revoked: {id}"),
            Self::UnknownKey(id) => write!(f, "Unknown update signing key: {id}"),
            Self::StaleFeed => f.write_str("Update feed has expired."),
            Self::RollbackDetected => f.write_str("Update feed sequence rollback detected."),
            Self::InvalidFeedPayload(msg) => write!(f, "Invalid update feed payload: {msg}"),
        }
    }
}

pub fn encode_hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn decode_pubkey_hex(raw: &str) -> Result<[u8; 32], UpdatesVerifyError> {
    let trimmed = raw.trim();
    if trimmed.len() != 64 {
        return Err(UpdatesVerifyError::InvalidTestKeyConfig);
    }
    let mut out = [0u8; 32];
    for (idx, chunk) in trimmed.as_bytes().chunks_exact(2).enumerate() {
        let s = std::str::from_utf8(chunk).map_err(|_| UpdatesVerifyError::InvalidTestKeyConfig)?;
        out[idx] =
            u8::from_str_radix(s, 16).map_err(|_| UpdatesVerifyError::InvalidTestKeyConfig)?;
    }
    if out == [0u8; 32] {
        return Err(UpdatesVerifyError::InvalidTestKeyConfig);
    }
    Ok(out)
}

pub fn keygen_ed25519() -> Result<(Vec<u8>, [u8; 32], String), String> {
    let rng = SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng)
        .map_err(|_| "Failed to generate Ed25519 keypair.".to_owned())?;
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref())
        .map_err(|_| "Generated Ed25519 PKCS#8 keypair could not be parsed.".to_owned())?;
    let pub_slice = pair.public_key().as_ref();
    let pub_arr: [u8; 32] = pub_slice
        .try_into()
        .map_err(|_| "Unexpected Ed25519 public key length.".to_owned())?;
    if pub_arr == [0u8; 32] {
        return Err("Refusing all-zero Ed25519 public key.".to_owned());
    }
    let hex = encode_hex_lower(&pub_arr);
    Ok((pkcs8.as_ref().to_vec(), pub_arr, hex))
}

pub fn sign_updates_index_bytes(
    raw_index_bytes: &[u8],
    pkcs8_bytes: &[u8],
    key_id: &str,
    validation_base_url: Option<&Url>,
) -> Result<(Vec<u8>, UpdatesIndexV1), String> {
    if !valid_update_key_id(key_id) {
        return Err("Invalid key_id (allowed: [a-z0-9._-], 1..=64 chars).".to_owned());
    }
    if REVOKED_UPDATE_KEY_IDS.contains(&key_id) {
        return Err(format!("Signing key '{key_id}' is revoked."));
    }
    if raw_index_bytes.is_empty() || raw_index_bytes.len() > MAX_UPDATE_INDEX_BYTES {
        return Err(format!(
            "Update index must be non-empty and <= {MAX_UPDATE_INDEX_BYTES} bytes."
        ));
    }
    let index: UpdatesIndexV1 = serde_json::from_slice(raw_index_bytes)
        .map_err(|err| format!("Index file is not valid UpdatesIndexV1 JSON: {err}"))?;
    let default_base = Url::parse(OFFICIAL_UPDATES_DEFAULT_URL).expect("valid default updates URL");
    let base = validation_base_url.unwrap_or(&default_base);
    validate_updates_index(&index, base).map_err(|err| err.to_string())?;
    let generated = index
        .generated_at
        .parse::<jiff::Timestamp>()
        .map_err(|err| format!("Invalid generated_at RFC3339 timestamp: {err}"))?;
    let expires = index
        .expires_at
        .parse::<jiff::Timestamp>()
        .map_err(|err| format!("Invalid expires_at RFC3339 timestamp: {err}"))?;
    let lifetime = expires.as_second() - generated.as_second();
    if lifetime <= 0 || lifetime > MAX_FEED_LIFETIME_SECS {
        return Err(format!(
            "expires_at must be after generated_at and within {MAX_FEED_LIFETIME_SECS} seconds."
        ));
    }

    Ok((
        sign_payload(
            raw_index_bytes,
            pkcs8_bytes,
            key_id,
            UPDATES_SIGNING_DOMAIN,
            UPDATES_SCHEMA_VERSION,
        )?,
        index,
    ))
}
pub(super) fn sign_payload(
    raw_index_bytes: &[u8],
    pkcs8_bytes: &[u8],
    key_id: &str,
    domain: &[u8],
    schema_version: u8,
) -> Result<Vec<u8>, String> {
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8_bytes)
        .map_err(|_| "Invalid Ed25519 PKCS#8 private key file.".to_owned())?;
    let mut payload = Vec::with_capacity(domain.len() + raw_index_bytes.len());
    payload.extend_from_slice(domain);
    payload.extend_from_slice(raw_index_bytes);
    let sig = pair.sign(&payload);
    UnparsedPublicKey::new(&ED25519, pair.public_key().as_ref())
        .verify(&payload, sig.as_ref())
        .map_err(|_| "Self-verification of generated Ed25519 signature failed.".to_owned())?;

    let sig_doc = UpdatesIndexSignatureV1 {
        schema_version,
        key_id: key_id.to_owned(),
        algorithm: "ed25519".to_owned(),
        signature_base64: crate::storage::plugin_db::encode_base64(sig.as_ref()),
    };
    let encoded = serde_json::to_vec_pretty(&sig_doc)
        .map_err(|err| format!("Failed to serialize signature JSON: {err}"))?;
    Ok(encoded)
}

pub fn verify_signed_updates_index_now(
    raw_index_bytes: &[u8],
    raw_sig_bytes: &[u8],
    base_url: &Url,
    allow_loopback: bool,
    test_pubkey_env: Option<&str>,
    min_sequence: u64,
) -> Result<(UpdatesIndexV1, String), UpdatesVerifyError> {
    verify_signed_updates_index(
        raw_index_bytes,
        raw_sig_bytes,
        base_url,
        allow_loopback,
        test_pubkey_env,
        jiff::Timestamp::now(),
        min_sequence,
    )
}

pub fn verify_signed_updates_index(
    raw_index_bytes: &[u8],
    raw_sig_bytes: &[u8],
    base_url: &Url,
    allow_loopback: bool,
    test_pubkey_env: Option<&str>,
    now: jiff::Timestamp,
    min_sequence: u64,
) -> Result<(UpdatesIndexV1, String), UpdatesVerifyError> {
    let key_id = verify_payload(
        raw_index_bytes,
        raw_sig_bytes,
        base_url,
        allow_loopback,
        test_pubkey_env,
        UPDATES_SIGNING_DOMAIN,
        UPDATES_SCHEMA_VERSION,
    )?;
    let index: UpdatesIndexV1 = serde_json::from_slice(raw_index_bytes).map_err(|err| {
        UpdatesVerifyError::InvalidFeedPayload(format!("Malformed index JSON: {err}"))
    })?;
    let generated = index
        .generated_at
        .parse::<jiff::Timestamp>()
        .map_err(|err| {
            UpdatesVerifyError::InvalidFeedPayload(format!("Invalid generated_at timestamp: {err}"))
        })?;
    let expires = index.expires_at.parse::<jiff::Timestamp>().map_err(|err| {
        UpdatesVerifyError::InvalidFeedPayload(format!("Invalid expires_at timestamp: {err}"))
    })?;
    let lifetime = expires.as_second() - generated.as_second();
    if lifetime <= 0 || lifetime > MAX_FEED_LIFETIME_SECS {
        return Err(UpdatesVerifyError::InvalidFeedPayload(
            "Feed validity window is invalid or exceeds 30 days.".into(),
        ));
    }
    if now >= expires {
        return Err(UpdatesVerifyError::StaleFeed);
    }
    if index.sequence < min_sequence {
        return Err(UpdatesVerifyError::RollbackDetected);
    }
    validate_updates_index(&index, base_url)
        .map_err(|err| UpdatesVerifyError::InvalidFeedPayload(err.to_string()))?;

    Ok((index, key_id))
}
pub(super) fn verify_payload(
    raw_index_bytes: &[u8],
    raw_sig_bytes: &[u8],
    base_url: &Url,
    allow_loopback: bool,
    test_pubkey_env: Option<&str>,
    domain: &[u8],
    version: u8,
) -> Result<String, UpdatesVerifyError> {
    if raw_index_bytes.is_empty() || raw_index_bytes.len() > MAX_UPDATE_INDEX_BYTES {
        return Err(UpdatesVerifyError::InvalidFeedPayload(
            "Update index size is out of bounds.".into(),
        ));
    }
    if raw_sig_bytes.is_empty() || raw_sig_bytes.len() > MAX_UPDATE_SIG_BYTES {
        return Err(UpdatesVerifyError::InvalidSignature(
            "Update signature size is out of bounds.".into(),
        ));
    }

    // Fail-closed test key loading: honored ONLY on validated loopback URLs when
    // OPENDASH_UPDATES_ALLOW_LOOPBACK=1 is set; otherwise completely ignored.
    let loopback_host =
        allow_loopback && crate::cloud_library::transport::is_loopback_host(base_url);
    let test_key = if loopback_host {
        match test_pubkey_env.map(str::trim).filter(|v| !v.is_empty()) {
            Some(hex) => Some(decode_pubkey_hex(hex)?),
            None => None,
        }
    } else {
        None
    };

    let sig: UpdatesIndexSignatureV1 = serde_json::from_slice(raw_sig_bytes).map_err(|err| {
        UpdatesVerifyError::InvalidSignature(format!("Malformed signature JSON: {err}"))
    })?;
    if sig.schema_version != version {
        return Err(UpdatesVerifyError::InvalidSignature(
            "Unsupported signature schema_version.".into(),
        ));
    }
    if sig.algorithm != "ed25519" {
        return Err(UpdatesVerifyError::InvalidSignature(
            "Unsupported signature algorithm.".into(),
        ));
    }
    if !valid_update_key_id(&sig.key_id) {
        return Err(UpdatesVerifyError::InvalidSignature(
            "Invalid signing key_id.".into(),
        ));
    }
    if REVOKED_UPDATE_KEY_IDS.contains(&sig.key_id.as_str()) {
        return Err(UpdatesVerifyError::KeyRevoked(sig.key_id));
    }

    let trusted_pubkey = if let Some(test_pk) = test_key {
        test_pk
    } else {
        let Some((_, Some(pk))) = OFFICIAL_UPDATE_PUBKEYS
            .iter()
            .find(|(id, pk)| *id == sig.key_id && pk.is_some())
        else {
            return Err(UpdatesVerifyError::UnknownKey(sig.key_id));
        };
        if *pk == [0u8; 32] {
            return Err(UpdatesVerifyError::InvalidSignature(
                "Zero public key rejected.".into(),
            ));
        }
        *pk
    };

    let sig_bytes = crate::media::decode_base64_bounded(&sig.signature_base64, 64)
        .map_err(|_| UpdatesVerifyError::InvalidSignature("Invalid Base64 signature.".into()))?;
    if sig_bytes.len() != 64 {
        return Err(UpdatesVerifyError::InvalidSignature(
            "Ed25519 signature must be 64 bytes.".into(),
        ));
    }

    let mut signed_payload = Vec::with_capacity(domain.len() + raw_index_bytes.len());
    signed_payload.extend_from_slice(domain);
    signed_payload.extend_from_slice(raw_index_bytes);
    UnparsedPublicKey::new(&ED25519, &trusted_pubkey)
        .verify(&signed_payload, &sig_bytes)
        .map_err(|_| {
            UpdatesVerifyError::InvalidSignature("Ed25519 signature verification failed.".into())
        })?;

    Ok(sig.key_id)
}
#[cfg(test)]
mod tests {
    use super::*;

    fn sample_index_bytes(sequence: u64, expires_at: &str) -> Vec<u8> {
        let json = serde_json::json!({
            "schema_version": 1,
            "sequence": sequence,
            "generated_at": "2026-12-06T00:00:00Z",
            "expires_at": expires_at,
            "core": {
                "latest_version": "0.2.0",
                "released_at": "2026-12-06T00:00:00Z",
                "security_advisory": false,
                "release_url": "https://github.com/OpenDash-CMS/opendash-cms/releases/tag/v0.2.0",
                "changelog_highlights": ["Official Update Center"]
            },
            "packages": []
        });
        serde_json::to_vec(&json).unwrap()
    }

    #[test]
    fn ed25519_verify_rejects_tamper_expired_rollback_and_bad_test_key() {
        let (pkcs8, _pub_arr, pub_hex) = keygen_ed25519().unwrap();
        let raw_idx = sample_index_bytes(5, "2026-12-13T00:00:00Z");
        let (sig_bytes, _) =
            sign_updates_index_bytes(&raw_idx, &pkcs8, "ci-test-key", None).unwrap();
        let base = Url::parse("http://127.0.0.1:19999/updates/v1/").unwrap();
        let now = "2026-12-07T00:00:00Z".parse::<jiff::Timestamp>().unwrap();

        let (verified, key_id) =
            verify_signed_updates_index(&raw_idx, &sig_bytes, &base, true, Some(&pub_hex), now, 5)
                .unwrap();
        assert_eq!(verified.sequence, 5);
        assert_eq!(key_id, "ci-test-key");

        // Tampered payload rejected.
        let mut tampered = raw_idx.clone();
        tampered[0] = b' ';
        assert!(matches!(
            verify_signed_updates_index(&tampered, &sig_bytes, &base, true, Some(&pub_hex), now, 1),
            Err(UpdatesVerifyError::InvalidSignature(_))
        ));

        // Expired feed rejected.
        let after_exp = "2026-12-14T00:00:00Z".parse::<jiff::Timestamp>().unwrap();
        assert_eq!(
            verify_signed_updates_index(
                &raw_idx,
                &sig_bytes,
                &base,
                true,
                Some(&pub_hex),
                after_exp,
                1
            ),
            Err(UpdatesVerifyError::StaleFeed)
        );

        // Sequence rollback rejected.
        assert_eq!(
            verify_signed_updates_index(&raw_idx, &sig_bytes, &base, true, Some(&pub_hex), now, 6),
            Err(UpdatesVerifyError::RollbackDetected)
        );

        // Malformed / zero test key fails closed instead of falling back.
        assert_eq!(
            verify_signed_updates_index(&raw_idx, &sig_bytes, &base, true, Some("badhex"), now, 1),
            Err(UpdatesVerifyError::InvalidTestKeyConfig)
        );
        assert_eq!(
            verify_signed_updates_index(
                &raw_idx,
                &sig_bytes,
                &base,
                true,
                Some(&"0".repeat(64)),
                now,
                1
            ),
            Err(UpdatesVerifyError::InvalidTestKeyConfig)
        );

        // Non-loopback host completely ignores test pubkey env!
        let https_base = Url::parse("https://opendashcms.com/updates/v1/").unwrap();
        assert!(matches!(
            verify_signed_updates_index(
                &raw_idx,
                &sig_bytes,
                &https_base,
                true,
                Some(&pub_hex),
                now,
                1
            ),
            Err(UpdatesVerifyError::UnknownKey(_))
        ));
    }

    #[test]
    fn official_primary_pubkey_matches_enrolled_hex() {
        let enrolled = OFFICIAL_UPDATE_PUBKEYS
            .iter()
            .find_map(|(id, pk)| (*id == "opendash-2026-primary").then_some(*pk))
            .flatten()
            .expect("opendash-2026-primary key must be enrolled");
        assert_ne!(enrolled, [0u8; 32]);
        assert_eq!(
            encode_hex_lower(&enrolled),
            "5e96f36042c1fabde54fc651723c69db0e8a9aa1732c2fcd4cf832b8b90c444d"
        );
    }
}
