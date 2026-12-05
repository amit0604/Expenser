use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};

/// Hash a password with Argon2id and a fresh 16-byte random salt. The returned
/// value is a PHC string that embeds the parameters and salt.
pub fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
}

/// Constant-time verification provided by the `argon2` crate.
pub fn verify_password(password: &str, hash: &str) -> Result<bool, argon2::password_hash::Error> {
    let parsed = PasswordHash::new(hash)?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_not_the_password_and_verifies() {
        let password = "correct horse battery staple";
        let hash = hash_password(password).expect("hashing should succeed");

        assert_ne!(hash, password);
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password(password, &hash).expect("verification should parse"));
        assert!(!verify_password("wrong password", &hash).expect("verification should parse"));
    }

    #[test]
    fn every_hash_uses_a_fresh_salt() {
        let first = hash_password("correct horse battery staple").expect("hash one");
        let second = hash_password("correct horse battery staple").expect("hash two");
        assert_ne!(first, second);
    }
}
