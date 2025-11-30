//! Password hashing and key derivation using Argon2id
//!
//! This module provides secure password hashing and key derivation
//! using the Argon2id algorithm.

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2, Params,
};

use super::{CryptoError, KEY_SIZE, SALT_SIZE};

/// Argon2id parameters as specified in requirements:
/// - Memory: 64MB (65536 KiB)
/// - Iterations: 3
/// - Parallelism: 4
const ARGON2_MEMORY_COST: u32 = 65536; // 64 MiB
const ARGON2_TIME_COST: u32 = 3;
const ARGON2_PARALLELISM: u32 = 4;

/// Create Argon2id hasher with configured parameters
fn create_argon2() -> Argon2<'static> {
    let params = Params::new(
        ARGON2_MEMORY_COST,
        ARGON2_TIME_COST,
        ARGON2_PARALLELISM,
        Some(KEY_SIZE),
    )
    .expect("Invalid Argon2 parameters");

    Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params)
}

/// Hash a password using Argon2id
///
/// # Arguments
/// * `password` - The password to hash
///
/// # Returns
/// * `String` - The password hash in PHC string format
pub fn hash_password(password: &str) -> Result<String, CryptoError> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = create_argon2();

    let password_hash = argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;

    Ok(password_hash.to_string())
}

/// Verify a password against a stored hash
///
/// # Arguments
/// * `password` - The password to verify
/// * `hash` - The stored password hash in PHC string format
///
/// # Returns
/// * `bool` - True if the password matches, false otherwise
pub fn verify_password(password: &str, hash: &str) -> bool {
    let parsed_hash = match PasswordHash::new(hash) {
        Ok(h) => h,
        Err(_) => return false,
    };

    let argon2 = create_argon2();
    argon2
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok()
}

/// Derive an encryption key from a password using Argon2id
///
/// # Arguments
/// * `password` - The password to derive the key from
/// * `salt` - The 32-byte salt for key derivation
///
/// # Returns
/// * `Vec<u8>` - The derived 32-byte encryption key
pub fn derive_key(password: &str, salt: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if salt.len() != SALT_SIZE {
        return Err(CryptoError::InvalidData);
    }

    let params = Params::new(
        ARGON2_MEMORY_COST,
        ARGON2_TIME_COST,
        ARGON2_PARALLELISM,
        Some(KEY_SIZE),
    )
    .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;

    let argon2 = Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);

    let mut output_key = vec![0u8; KEY_SIZE];
    argon2
        .hash_password_into(password.as_bytes(), salt, &mut output_key)
        .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;

    Ok(output_key)
}

/// Derive an encryption key from a password, generating a new salt
///
/// # Arguments
/// * `password` - The password to derive the key from
///
/// # Returns
/// * `(Vec<u8>, Vec<u8>)` - A tuple of (derived_key, salt)
pub fn derive_key_with_new_salt(password: &str) -> Result<(Vec<u8>, Vec<u8>), CryptoError> {
    let salt = super::generate_salt();
    let key = derive_key(password, &salt)?;
    Ok((key, salt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_password() {
        let password = "test_password_123";
        let hash = hash_password(password).expect("Hashing should succeed");

        // Hash should be a valid PHC string format
        assert!(hash.starts_with("$argon2id$"));
        assert!(hash.len() > 50);
    }

    #[test]
    fn test_hash_password_uniqueness() {
        let password = "same_password";
        let hash1 = hash_password(password).expect("Hashing should succeed");
        let hash2 = hash_password(password).expect("Hashing should succeed");

        // Same password should produce different hashes due to random salt
        assert_ne!(hash1, hash2);
    }

    #[test]
    fn test_verify_password_correct() {
        let password = "correct_password";
        let hash = hash_password(password).expect("Hashing should succeed");

        assert!(
            verify_password(password, &hash),
            "Correct password should verify"
        );
    }

    #[test]
    fn test_verify_password_incorrect() {
        let password = "correct_password";
        let hash = hash_password(password).expect("Hashing should succeed");

        assert!(
            !verify_password("wrong_password", &hash),
            "Wrong password should not verify"
        );
    }

    #[test]
    fn test_verify_password_invalid_hash() {
        let password = "test_password";

        assert!(
            !verify_password(password, "invalid_hash"),
            "Invalid hash should fail"
        );
    }

    #[test]
    fn test_verify_password_empty_hash() {
        let password = "test_password";

        assert!(!verify_password(password, ""), "Empty hash should fail");
    }

    #[test]
    fn test_derive_key() {
        let password = "test_password";
        let salt = vec![0x01u8; SALT_SIZE];

        let key = derive_key(password, &salt).expect("Key derivation should succeed");

        assert_eq!(key.len(), KEY_SIZE);
    }

    #[test]
    fn test_derive_key_deterministic() {
        let password = "test_password";
        let salt = vec![0x02u8; SALT_SIZE];

        let key1 = derive_key(password, &salt).expect("Key derivation should succeed");
        let key2 = derive_key(password, &salt).expect("Key derivation should succeed");

        // Same password and salt should produce same key
        assert_eq!(key1, key2);
    }

    #[test]
    fn test_derive_key_different_passwords() {
        let salt = vec![0x03u8; SALT_SIZE];

        let key1 = derive_key("password1", &salt).expect("Key derivation should succeed");
        let key2 = derive_key("password2", &salt).expect("Key derivation should succeed");

        // Different passwords should produce different keys
        assert_ne!(key1, key2);
    }

    #[test]
    fn test_derive_key_different_salts() {
        let password = "test_password";
        let salt1 = vec![0x04u8; SALT_SIZE];
        let salt2 = vec![0x05u8; SALT_SIZE];

        let key1 = derive_key(password, &salt1).expect("Key derivation should succeed");
        let key2 = derive_key(password, &salt2).expect("Key derivation should succeed");

        // Different salts should produce different keys
        assert_ne!(key1, key2);
    }

    #[test]
    fn test_derive_key_invalid_salt_size() {
        let password = "test_password";
        let short_salt = vec![0x01u8; 16]; // Wrong size

        let result = derive_key(password, &short_salt);
        assert!(matches!(result, Err(CryptoError::InvalidData)));
    }

    #[test]
    fn test_derive_key_with_new_salt() {
        let password = "test_password";

        let (key1, salt1) =
            derive_key_with_new_salt(password).expect("Key derivation should succeed");
        let (key2, salt2) =
            derive_key_with_new_salt(password).expect("Key derivation should succeed");

        // Keys should be different due to different salts
        assert_ne!(key1, key2);
        assert_ne!(salt1, salt2);

        // Key sizes should be correct
        assert_eq!(key1.len(), KEY_SIZE);
        assert_eq!(key2.len(), KEY_SIZE);
        assert_eq!(salt1.len(), SALT_SIZE);
        assert_eq!(salt2.len(), SALT_SIZE);
    }

    #[test]
    fn test_derive_key_empty_password() {
        let salt = vec![0x01u8; SALT_SIZE];
        let key = derive_key("", &salt).expect("Key derivation should succeed even with empty password");
        assert_eq!(key.len(), KEY_SIZE);
    }

    #[test]
    fn test_derive_key_unicode_password() {
        let password = "日本語パスワード🔐";
        let salt = vec![0x01u8; SALT_SIZE];

        let key = derive_key(password, &salt).expect("Key derivation should succeed with unicode");
        assert_eq!(key.len(), KEY_SIZE);
    }

    #[test]
    fn test_hash_and_verify_unicode_password() {
        let password = "Пароль中文密码🔑";
        let hash = hash_password(password).expect("Hashing should succeed");

        assert!(verify_password(password, &hash));
        assert!(!verify_password("wrong", &hash));
    }

    #[test]
    fn test_hash_and_verify_long_password() {
        let password = "a".repeat(1000); // Very long password
        let hash = hash_password(&password).expect("Hashing should succeed");

        assert!(verify_password(&password, &hash));
        assert!(!verify_password(&"a".repeat(999), &hash));
    }
}
