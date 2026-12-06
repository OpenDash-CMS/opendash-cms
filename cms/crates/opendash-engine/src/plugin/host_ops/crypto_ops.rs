use argon2::{
    Argon2,
    password_hash::{
        PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
        rand_core::{OsRng, RngCore},
    },
};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use super::*;
use crate::storage::plugin_db::encode_base64;

const MAX_CRYPTO_INPUT_BYTES: usize = 4 * 1024 * 1024;
const MAX_PASSWORD_BYTES: usize = 4096;
const MAX_RANDOM_BYTES: usize = 1024;

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn encode_output(bytes: &[u8], encoding: Option<&str>) -> Result<String, &'static str> {
    match encoding.unwrap_or("hex") {
        "hex" => Ok(hex_lower(bytes)),
        "base64" => Ok(encode_base64(bytes)),
        _ => Err("Unsupported crypto output encoding (expected 'hex' or 'base64')."),
    }
}

fn hmac_sha256_bytes(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK_LEN: usize = 64;
    let mut key_block = [0u8; BLOCK_LEN];
    if key.len() > BLOCK_LEN {
        let hashed = Sha256::digest(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut inner_pad = [0x36u8; BLOCK_LEN];
    let mut outer_pad = [0x5cu8; BLOCK_LEN];
    for i in 0..BLOCK_LEN {
        inner_pad[i] ^= key_block[i];
        outer_pad[i] ^= key_block[i];
    }

    let mut inner = Sha256::new();
    inner.update(inner_pad);
    inner.update(data);
    let inner_digest = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(outer_pad);
    outer.update(inner_digest);
    outer.finalize().into()
}

pub(super) fn handle_crypto_sha256(data: &str, encoding: Option<&str>) -> HostOperationResponse {
    if data.len() > MAX_CRYPTO_INPUT_BYTES {
        return HostOperationResponse::err("Input exceeds 4 MiB limit for sha256.");
    }
    let digest = Sha256::digest(data.as_bytes());
    match encode_output(&digest, encoding) {
        Ok(val) => HostOperationResponse::ok_data(json!({ "digest": val })),
        Err(msg) => HostOperationResponse::err(msg),
    }
}

pub(super) fn handle_crypto_hmac_sha256(
    key: &str,
    data: &str,
    encoding: Option<&str>,
) -> HostOperationResponse {
    if key.len() > MAX_CRYPTO_INPUT_BYTES || data.len() > MAX_CRYPTO_INPUT_BYTES {
        return HostOperationResponse::err("Input exceeds 4 MiB limit for hmacSha256.");
    }
    let mac = hmac_sha256_bytes(key.as_bytes(), data.as_bytes());
    match encode_output(&mac, encoding) {
        Ok(val) => HostOperationResponse::ok_data(json!({ "digest": val })),
        Err(msg) => HostOperationResponse::err(msg),
    }
}

pub(super) fn handle_crypto_random_bytes(
    length: usize,
    encoding: Option<&str>,
) -> HostOperationResponse {
    if length == 0 || length > MAX_RANDOM_BYTES {
        return HostOperationResponse::err("randomBytes length must be between 1 and 1024.");
    }
    let mut buf = vec![0u8; length];
    if OsRng.try_fill_bytes(&mut buf).is_err() {
        return HostOperationResponse::err("Could not generate cryptographic random bytes.");
    }
    match encode_output(&buf, encoding) {
        Ok(val) => HostOperationResponse::ok_data(json!({ "bytes": val })),
        Err(msg) => HostOperationResponse::err(msg),
    }
}

pub(super) fn handle_crypto_timing_safe_equal(a: &str, b: &str) -> HostOperationResponse {
    if a.len() > MAX_CRYPTO_INPUT_BYTES || b.len() > MAX_CRYPTO_INPUT_BYTES {
        return HostOperationResponse::err("Input exceeds 4 MiB limit for timingSafeEqual.");
    }
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let eq = ab.len() == bb.len() && bool::from(ab.ct_eq(bb));
    HostOperationResponse::ok_data(json!({ "equal": eq }))
}

pub(super) fn handle_crypto_hash_password(
    ctx: &HostContext,
    password: &str,
) -> HostOperationResponse {
    if ctx.execution_mode == HookExecutionMode::FilterContactBeforeSubmit {
        return HostOperationResponse::err(
            "Password hashing is forbidden in filter:contact/before_submit.",
        );
    }
    if password.is_empty() || password.len() > MAX_PASSWORD_BYTES {
        return HostOperationResponse::err("Password must be 1..=4096 bytes.");
    }
    let salt = SaltString::generate(&mut OsRng);
    match Argon2::default().hash_password(password.as_bytes(), &salt) {
        Ok(hash) => HostOperationResponse::ok_data(json!({ "hash": hash.to_string() })),
        Err(_) => HostOperationResponse::err("Could not hash password."),
    }
}

pub(super) fn handle_crypto_verify_password(
    ctx: &HostContext,
    password: &str,
    hash: &str,
) -> HostOperationResponse {
    if ctx.execution_mode == HookExecutionMode::FilterContactBeforeSubmit {
        return HostOperationResponse::err(
            "Password verification is forbidden in filter:contact/before_submit.",
        );
    }
    if password.is_empty() || password.len() > MAX_PASSWORD_BYTES || hash.len() > MAX_PASSWORD_BYTES
    {
        return HostOperationResponse::err("Password or hash exceeds allowed length.");
    }
    let valid = PasswordHash::new(hash).ok().is_some_and(|parsed| {
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    });
    HostOperationResponse::ok_data(json!({ "valid": valid }))
}
