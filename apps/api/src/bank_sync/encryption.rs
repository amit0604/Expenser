//! AES-256-GCM encryption for bank tokens and TOTP secrets.
//!
//! ## On-disk format
//!
//! - **v1 (current):** `v1.` + Base64Url(`key_id` ‖ `nonce[12]` ‖ ciphertext‖tag)
//!   authenticated with purpose-bound AAD so blobs cannot be swapped across
//!   users/households/purposes.
//! - **legacy:** Base64Url(`nonce[12]` ‖ ciphertext‖tag) with no AAD — still
//!   decryptable so existing rows survive upgrade; new writes always use v1.
//!
//! ## Key ring
//!
//! - `BANK_TOKEN_KEY` — current 32-byte key (hex, fail-closed)
//! - `BANK_TOKEN_KEY_ID` — optional u8 id for the current key (default `1`)
//! - `BANK_TOKEN_KEY_PREV` / `BANK_TOKEN_KEY_PREV_ID` — optional previous key
//!   for rotation (decrypt-only)

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::rand_core::RngCore,
    aead::{Aead, OsRng, Payload},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use uuid::Uuid;

use crate::error::ApiError;

const V1_PREFIX: &str = "v1.";
const V1_VERSION_MARKER: u8 = 1;

// ---------------------------------------------------------------------------
// AAD
// ---------------------------------------------------------------------------

/// Additional authenticated data bound into the GCM tag.
#[derive(Debug, Clone, Copy)]
pub struct Aad<'a> {
    pub purpose: &'a str,
    pub user_id: Option<Uuid>,
    pub household_id: Option<Uuid>,
}

impl<'a> Aad<'a> {
    pub fn bank_token(user_id: Uuid, household_id: Uuid) -> Self {
        Self {
            purpose: "bank_token",
            user_id: Some(user_id),
            household_id: Some(household_id),
        }
    }

    pub fn totp_secret(user_id: Uuid) -> Self {
        Self {
            purpose: "totp_secret",
            user_id: Some(user_id),
            household_id: None,
        }
    }

    fn encode(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(96);
        out.extend_from_slice(self.purpose.as_bytes());
        out.push(b'|');
        match self.user_id {
            Some(id) => out.extend_from_slice(id.as_bytes()),
            None => out.extend_from_slice(b"-"),
        }
        out.push(b'|');
        match self.household_id {
            Some(id) => out.extend_from_slice(id.as_bytes()),
            None => out.extend_from_slice(b"-"),
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Key ring
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct KeyRing {
    current_id: u8,
    current: [u8; 32],
    previous: Option<(u8, [u8; 32])>,
}

impl KeyRing {
    pub fn from_current(key: [u8; 32]) -> Self {
        Self {
            current_id: 1,
            current: key,
            previous: None,
        }
    }

    pub fn current_id(&self) -> u8 {
        self.current_id
    }

    fn key_for_id(&self, id: u8) -> Option<&[u8; 32]> {
        if id == self.current_id {
            return Some(&self.current);
        }
        self.previous
            .as_ref()
            .filter(|(prev_id, _)| *prev_id == id)
            .map(|(_, key)| key)
    }

    /// Encrypt with the current key id and v1 framing + AAD.
    pub fn encrypt(&self, plaintext: &[u8], aad: Aad<'_>) -> Result<String, ApiError> {
        encrypt_v1(&self.current, self.current_id, plaintext, aad)
    }

    /// Decrypt v1 (AAD-bound) or legacy (no AAD) blobs.
    pub fn decrypt(&self, blob: &str, aad: Aad<'_>) -> Result<Vec<u8>, ApiError> {
        if let Some(rest) = blob.strip_prefix(V1_PREFIX) {
            return decrypt_v1(self, rest, aad);
        }
        decrypt_legacy(self, blob)
    }
}

impl From<[u8; 32]> for KeyRing {
    fn from(key: [u8; 32]) -> Self {
        Self::from_current(key)
    }
}

// ---------------------------------------------------------------------------
// Key loading
// ---------------------------------------------------------------------------

/// Parse the hex-encoded 32-byte key from an environment variable.
pub fn load_key_from_env(var: &str) -> Result<[u8; 32], String> {
    let hex = std::env::var(var).map_err(|_| format!("env var `{var}` not set"))?;
    parse_key_hex(&hex, var)
}

fn parse_key_hex(hex: &str, label: &str) -> Result<[u8; 32], String> {
    if hex.len() != 64 {
        return Err(format!(
            "`{label}` must be 64 hex chars (32 bytes), got {}",
            hex.len()
        ));
    }
    let mut key = [0u8; 32];
    for (i, chunk) in hex.as_bytes().chunks(2).enumerate() {
        let s = std::str::from_utf8(chunk).map_err(|e| e.to_string())?;
        key[i] = u8::from_str_radix(s, 16).map_err(|e| e.to_string())?;
    }
    if key == [0u8; 32] {
        return Err(format!("`{label}` must not be an all-zero key"));
    }
    Ok(key)
}

fn load_key_id(var: &str, default: u8) -> Result<u8, String> {
    match std::env::var(var) {
        Err(_) => Ok(default),
        Ok(raw) => {
            let id: u8 = raw
                .parse()
                .map_err(|_| format!("`{var}` must be an integer 1..=255"))?;
            if id == 0 {
                return Err(format!("`{var}` must be 1..=255"));
            }
            Ok(id)
        }
    }
}

/// Load the encrypt/decrypt key ring from the environment (fail closed).
pub fn load_key_ring_from_env() -> Result<KeyRing, String> {
    let current = load_key_from_env("BANK_TOKEN_KEY")?;
    let current_id = load_key_id("BANK_TOKEN_KEY_ID", 1)?;

    let previous = match std::env::var("BANK_TOKEN_KEY_PREV") {
        Err(_) => None,
        Ok(hex) if hex.trim().is_empty() => None,
        Ok(hex) => {
            let prev = parse_key_hex(&hex, "BANK_TOKEN_KEY_PREV")?;
            let prev_id = load_key_id("BANK_TOKEN_KEY_PREV_ID", current_id.wrapping_sub(1).max(1))?;
            if prev_id == current_id {
                return Err("BANK_TOKEN_KEY_PREV_ID must differ from BANK_TOKEN_KEY_ID".to_owned());
            }
            if prev == current {
                return Err("BANK_TOKEN_KEY_PREV must differ from BANK_TOKEN_KEY".to_owned());
            }
            Some((prev_id, prev))
        }
    };

    Ok(KeyRing {
        current_id,
        current,
        previous,
    })
}

// ---------------------------------------------------------------------------
// Encrypt / decrypt primitives
// ---------------------------------------------------------------------------

fn encrypt_v1(
    key: &[u8; 32],
    key_id: u8,
    plaintext: &[u8],
    aad: Aad<'_>,
) -> Result<String, ApiError> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| ApiError::internal())?;
    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let aad_bytes = aad.encode();
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad: &aad_bytes,
            },
        )
        .map_err(|_| ApiError::internal())?;

    let mut blob = Vec::with_capacity(1 + 1 + 12 + ciphertext.len());
    blob.push(V1_VERSION_MARKER);
    blob.push(key_id);
    blob.extend_from_slice(&nonce_bytes);
    blob.extend_from_slice(&ciphertext);
    Ok(format!("{V1_PREFIX}{}", URL_SAFE_NO_PAD.encode(blob)))
}

fn decrypt_v1(ring: &KeyRing, body: &str, aad: Aad<'_>) -> Result<Vec<u8>, ApiError> {
    let raw = URL_SAFE_NO_PAD
        .decode(body)
        .map_err(|_| ApiError::bad_request("invalid_token", "Malformed token blob."))?;
    // version + key_id + nonce
    if raw.len() < 1 + 1 + 12 {
        return Err(ApiError::bad_request(
            "invalid_token",
            "Token blob too short.",
        ));
    }
    if raw[0] != V1_VERSION_MARKER {
        return Err(ApiError::bad_request(
            "invalid_token",
            "Unsupported ciphertext version.",
        ));
    }
    let key_id = raw[1];
    let key = ring.key_for_id(key_id).ok_or_else(|| {
        ApiError::bad_request("decrypt_failed", "Token key version is not available.")
    })?;
    let nonce_bytes = &raw[2..14];
    let ciphertext = &raw[14..];
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| ApiError::internal())?;
    let nonce = Nonce::from_slice(nonce_bytes);
    let aad_bytes = aad.encode();
    cipher
        .decrypt(
            nonce,
            Payload {
                msg: ciphertext,
                aad: &aad_bytes,
            },
        )
        .map_err(|_| ApiError::bad_request("decrypt_failed", "Token decryption failed."))
}

fn decrypt_legacy(ring: &KeyRing, blob: &str) -> Result<Vec<u8>, ApiError> {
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
    let nonce = Nonce::from_slice(nonce_bytes);

    let mut candidates = vec![&ring.current];
    if let Some((_, prev)) = ring.previous.as_ref() {
        candidates.push(prev);
    }

    for key in candidates {
        let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| ApiError::internal())?;
        if let Ok(plain) = cipher.decrypt(nonce, ciphertext) {
            return Ok(plain);
        }
    }

    Err(ApiError::bad_request(
        "decrypt_failed",
        "Token decryption failed.",
    ))
}

/// Backward-compatible helpers used by older call sites / tests.
pub fn encrypt(key: &[u8; 32], plaintext: &[u8]) -> Result<String, ApiError> {
    KeyRing::from_current(*key).encrypt(
        plaintext,
        Aad {
            purpose: "legacy_test",
            user_id: None,
            household_id: None,
        },
    )
}

pub fn decrypt(key: &[u8; 32], blob: &str) -> Result<Vec<u8>, ApiError> {
    KeyRing::from_current(*key).decrypt(
        blob,
        Aad {
            purpose: "legacy_test",
            user_id: None,
            household_id: None,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_key(fill: u8) -> [u8; 32] {
        [fill; 32]
    }

    #[test]
    fn v1_round_trip_binds_aad() {
        let ring = KeyRing::from_current(sample_key(7));
        let user = Uuid::new_v4();
        let household = Uuid::new_v4();
        let aad = Aad::bank_token(user, household);
        let blob = ring.encrypt(b"secret-token", aad).expect("encrypt");
        assert!(blob.starts_with(V1_PREFIX));
        let plain = ring.decrypt(&blob, aad).expect("decrypt");
        assert_eq!(plain, b"secret-token");
    }

    #[test]
    fn wrong_aad_fails() {
        let ring = KeyRing::from_current(sample_key(7));
        let user = Uuid::new_v4();
        let household = Uuid::new_v4();
        let blob = ring
            .encrypt(b"secret-token", Aad::bank_token(user, household))
            .expect("encrypt");
        let err = ring
            .decrypt(&blob, Aad::bank_token(Uuid::new_v4(), household))
            .expect_err("aad mismatch");
        let _ = err;
    }

    #[test]
    fn purpose_mismatch_fails() {
        let ring = KeyRing::from_current(sample_key(3));
        let user = Uuid::new_v4();
        let blob = ring
            .encrypt(b"totp", Aad::totp_secret(user))
            .expect("encrypt");
        assert!(
            ring.decrypt(&blob, Aad::bank_token(user, Uuid::new_v4()))
                .is_err()
        );
    }

    #[test]
    fn previous_key_decrypts_v1() {
        let old = sample_key(9);
        let new = sample_key(11);
        let old_ring = KeyRing {
            current_id: 1,
            current: old,
            previous: None,
        };
        let user = Uuid::new_v4();
        let aad = Aad::totp_secret(user);
        let blob = old_ring.encrypt(b"rotated", aad).expect("encrypt");

        let rotated = KeyRing {
            current_id: 2,
            current: new,
            previous: Some((1, old)),
        };
        let plain = rotated.decrypt(&blob, aad).expect("decrypt with prev");
        assert_eq!(plain, b"rotated");
    }

    #[test]
    fn legacy_blob_still_decrypts() {
        // Build a pre-v1 blob manually (nonce ‖ ct, no AAD).
        let key = sample_key(5);
        let cipher = Aes256Gcm::new_from_slice(&key).unwrap();
        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ct = cipher.encrypt(nonce, b"legacy".as_ref()).unwrap();
        let mut raw = Vec::new();
        raw.extend_from_slice(&nonce_bytes);
        raw.extend_from_slice(&ct);
        let blob = URL_SAFE_NO_PAD.encode(raw);

        let ring = KeyRing::from_current(key);
        let plain = ring
            .decrypt(
                &blob,
                Aad {
                    purpose: "ignored_for_legacy",
                    user_id: None,
                    household_id: None,
                },
            )
            .expect("legacy decrypt");
        assert_eq!(plain, b"legacy");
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

    #[test]
    fn encrypt_helper_round_trip() {
        let key = sample_key(7);
        let blob = encrypt(&key, b"secret-token").expect("encrypt");
        let plain = decrypt(&key, &blob).expect("decrypt");
        assert_eq!(plain, b"secret-token");
    }
}
