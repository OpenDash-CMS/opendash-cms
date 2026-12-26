//! Protocol is selected by configuration, never by the untrusted payload.
use super::crypto::{self, UpdatesVerifyError as Error};
use jiff::Timestamp;
use opendash_core::updates::{
    MAX_UPDATE_INDEX_BYTES, UPDATES_V2_DOMAIN, UPDATES_V2_URL, UpdatesIndexV2, valid_update_key_id,
};
use url::Url;
fn decode(raw: &[u8], base: &Url, now: Timestamp) -> Result<UpdatesIndexV2, String> {
    let i: UpdatesIndexV2 = serde_json::from_slice(raw).map_err(|_| "Invalid V2 JSON")?;
    i.validate(base).map_err(|e| e.to_string())?;
    let t = i
        .generated_at
        .parse::<Timestamp>()
        .map_err(|_| "Invalid generated_at")?;
    if t.as_nanosecond() > now.as_nanosecond() + 300_000_000_000 {
        return Err("Future generated_at".into());
    }
    Ok(i)
}
pub fn sign(
    raw: &[u8],
    key: &[u8],
    id: &str,
    base: Option<&Url>,
) -> Result<(Vec<u8>, UpdatesIndexV2), String> {
    if raw.is_empty()
        || raw.len() > MAX_UPDATE_INDEX_BYTES
        || !valid_update_key_id(id)
        || crypto::REVOKED_UPDATE_KEY_IDS.contains(&id)
    {
        return Err("Invalid key ID or payload size".into());
    }
    let default = Url::parse(UPDATES_V2_URL).unwrap();
    let index = decode(raw, base.unwrap_or(&default), Timestamp::now())?;
    Ok((
        crypto::sign_payload(raw, key, id, UPDATES_V2_DOMAIN, 2)?,
        index,
    ))
}
pub fn verify(
    raw: &[u8],
    sig: &[u8],
    base: &Url,
    allow_loopback: bool,
    test_key: Option<&str>,
    now: Timestamp,
    min_sequence: u64,
) -> Result<(UpdatesIndexV2, String), Error> {
    let id = crypto::verify_payload(
        raw,
        sig,
        base,
        allow_loopback,
        test_key,
        UPDATES_V2_DOMAIN,
        2,
    )?;
    let doc: serde_json::Value = serde_json::from_slice(sig)
        .map_err(|_| Error::InvalidSignature("Invalid envelope".into()))?;
    if doc.as_object().is_none_or(|o| o.len() != 4) {
        return Err(Error::InvalidSignature("Unexpected signature field".into()));
    }
    let index = decode(raw, base, now).map_err(Error::InvalidFeedPayload)?;
    if index.sequence < min_sequence {
        return Err(Error::RollbackDetected);
    }
    Ok((index, id))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_only() {
        let (key, _, hex) = crypto::keygen_ed25519().unwrap();
        let url = Url::parse("http://127.0.0.1/updates/v2/").unwrap();
        let raw=br#"{"schema_version":2,"sequence":1,"generated_at":"2020-01-01T00:00:00Z","core":{"latest_version":"0.7.1","release_url":"https://example.org/release"},"packages":[]}"#;
        let (sig, _) = sign(raw, &key, "test", Some(&url)).unwrap();
        let now = Timestamp::now();
        assert!(verify(raw, &sig, &url, true, Some(&hex), now, 0).is_ok());
        assert!(verify(raw, &sig, &url, true, Some(&hex), now, 1).is_ok());
        assert!(matches!(
            verify(raw, &sig, &url, true, Some(&hex), now, 2),
            Err(Error::RollbackDetected)
        ));
        assert!(verify(raw, &sig, &url, false, Some(&hex), now, 0).is_err());
        assert!(
            verify(
                raw,
                &sig,
                &Url::parse(UPDATES_V2_URL).unwrap(),
                true,
                Some(&hex),
                now,
                0
            )
            .is_err()
        );
        assert!(
            crypto::verify_signed_updates_index(raw, &sig, &url, true, Some(&hex), now, 0).is_err()
        );
        let mut d: serde_json::Value = serde_json::from_slice(raw).unwrap();
        d["expires_at"] = serde_json::Value::Null;
        assert!(sign(&serde_json::to_vec(&d).unwrap(), &key, "test", None).is_err());
        for (sec, ok) in [(300, true), (301, false)] {
            assert_eq!(
                decode(raw, &url, Timestamp::from_second(1577836800 - sec).unwrap()).is_ok(),
                ok
            )
        }
    }
}
