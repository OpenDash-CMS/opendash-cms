mod service;
mod types;

pub use service::*;
pub use types::*;

/// Verifies an HMAC-SHA256 signature in constant time using `ring::hmac`.
pub fn verify_hmac_sha256(secret: &[u8], payload: &[u8], signature: &[u8]) -> bool {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret);
    ring::hmac::verify(&key, payload, signature).is_ok()
}

#[cfg(test)]
#[path = "tests/tests.rs"]
mod tests;
