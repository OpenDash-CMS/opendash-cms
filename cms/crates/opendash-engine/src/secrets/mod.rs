mod service;
mod types;

pub use service::*;
pub use types::*;

/// Best-effort volatile wipe of temporary plaintext secret buffers before drop.
pub(crate) fn wipe_bytes(buf: &mut [u8]) {
    for b in buf {
        // SAFETY: `b` is a valid, aligned mutable reference within `buf`.
        unsafe { std::ptr::write_volatile(b, 0u8) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

/// Verifies an HMAC-SHA256 signature in constant time using `ring::hmac`.
pub fn verify_hmac_sha256(secret: &[u8], payload: &[u8], signature: &[u8]) -> bool {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret);
    ring::hmac::verify(&key, payload, signature).is_ok()
}

#[cfg(test)]
#[path = "tests/tests.rs"]
mod tests;
