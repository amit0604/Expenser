//! AES-256-GCM encryption for bank provider tokens.
//!
//! The 32-byte key is loaded from the `BANK_TOKEN_KEY` environment variable
//! (hex-encoded, 64 hex chars = 32 bytes).  It must be kept outside PostgreSQL
//! — in a secrets manager or as a Docker/host env var.
//!
//! Format on disk: Base64Url(nonce ++ ciphertext ++ tag)
//! The GCM tag is appended by `aes_gcm::Aes256Gcm::encrypt` automatically.

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::rand_core::RngCore,
    aead::{Aead, OsRng},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

use crate::error::ApiError;

// ---------------------------------------------------------------------------
// Key loading
// ---------------------------------------------------------------------------

/// Parse the hex-encoded 32-byte key from an environment variable.
/// Call once at startup and store in `AppState`.
pub fn load_key_from_env(var: &str) -> Result<[u8; 32], String> {
    let hex = std::env::var(var).map_err(|_| format!("env var `{var}` not set"))?;
    if hex.len() != 64 {
        return Err(format!(
            "env var `{var}` must be 64 hex chars (32 bytes), got {}",
            hex.len()
        ));
    }
    let mut key = [0u8; 32];
    for (i, chunk) in hex.as_bytes().chunks(2).enumerate() {
        let s = std::str::from_utf8(chunk).map_err(|e| e.to_string())?;
        key[i] = u8::from_str_radix(s, 16).map_err(|e| e.to_string())?;
    }
    if key == [0u8; 32] {
        return Err(format!("env var `{var}` must not be an all-zero key"));
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_decrypt_round_trip() {
        let key = [7u8; 32];
        let blob = encrypt(&key, b"secret-token").expect("encrypt");
        let plain = decrypt(&key, &blob).expect("decrypt");
        assert_eq!(plain, b"secret-token");
    }

    #[test]
    fn rejects_all_zero_key_hex() {
        let zero = "0".repeat(64);
        // SAFETY: temporary env for unit test in this process.
        unsafe {
            std::env::set_var("TEST_BANK_TOKEN_KEY_ZERO", &zero);
        }
        let err = load_key_from_env("TEST_BANK_TOKEN_KEY_ZERO").unwrap_err();
        assert!(err.contains("all-zero"));
        unsafe {
            std::env::remove_var("TEST_BANK_TOKEN_KEY_ZERO");
        }
    }
}

// ---------------------------------------------------------------------------
// Encrypt / decrypt
// ---------------------------------------------------------------------------

/// Encrypt plaintext with AES-256-GCM.  Returns `base64url(nonce || ciphertext)`.
pub fn encrypt(key: &[u8; 32], plaintext: &[u8]) -> Result<String, ApiError> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| ApiError::internal())?;
    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|_| ApiError::internal())?;
    let mut blob = Vec::with_capacity(12 + ciphertext.len());
    blob.extend_from_slice(&nonce_bytes);
    blob.extend_from_slice(&ciphertext);
    Ok(URL_SAFE_NO_PAD.encode(&blob))
}

/// Decrypt a blob produced by [`encrypt`].
pub fn decrypt(key: &[u8; 32], blob: &str) -> Result<Vec<u8>, ApiError> {
    let raw = URL_SAFE_NO_PAD
        .decode(blob)
        .map_err(|_| ApiError::bad_request("invalid_token", "Malformed token blob."))?;
    if raw.len() < 12 {
        return Err(ApiError::bad_request(
            "invalid_token",
            "Token blob too short.",
        ));
    }
    let (nonce_bytes, ciphertext) = raw.split_at(12);
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| ApiError::internal())?;
    let nonce = Nonce::from_slice(nonce_bytes);
    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| ApiError::bad_request("decrypt_failed", "Token decryption failed."))
}
