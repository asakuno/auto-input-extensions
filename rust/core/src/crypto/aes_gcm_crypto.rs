//! AES-256-GCM encryption and decryption functions
//!
//! This module provides secure encryption using AES-256-GCM algorithm.
//! Each encryption generates a unique nonce and salt for maximum security.

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use rand::RngCore;

use super::{CryptoError, EncryptedData};

/// AES-256 key size in bytes
pub const KEY_SIZE: usize = 32;
/// AES-GCM nonce size in bytes
pub const NONCE_SIZE: usize = 12;
/// Salt size for key derivation in bytes
pub const SALT_SIZE: usize = 32;

/// Generate a cryptographically secure random nonce (12 bytes)
pub fn generate_nonce() -> Vec<u8> {
    let mut nonce = vec![0u8; NONCE_SIZE];
    rand::thread_rng().fill_bytes(&mut nonce);
    nonce
}

/// Generate a cryptographically secure random salt (32 bytes)
pub fn generate_salt() -> Vec<u8> {
    let mut salt = vec![0u8; SALT_SIZE];
    rand::thread_rng().fill_bytes(&mut salt);
    salt
}

/// Encrypt plaintext data using AES-256-GCM
///
/// # Arguments
/// * `plaintext` - The data to encrypt
/// * `key` - The 32-byte encryption key
///
/// # Returns
/// * `Ok(EncryptedData)` - The encrypted data with nonce and salt
/// * `Err(CryptoError)` - If encryption fails
pub fn encrypt(plaintext: &[u8], key: &[u8]) -> Result<EncryptedData, CryptoError> {
    // Validate key size
    if key.len() != KEY_SIZE {
        return Err(CryptoError::InvalidKey);
    }

    // Generate unique nonce and salt for this encryption
    let nonce_bytes = generate_nonce();
    let salt = generate_salt();

    // Create cipher instance
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;

    let nonce = Nonce::from_slice(&nonce_bytes);

    // Encrypt the plaintext
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;

    Ok(EncryptedData {
        ciphertext,
        nonce: nonce_bytes,
        salt,
    })
}

/// Encrypt plaintext data using AES-256-GCM with provided nonce and salt
///
/// This function is useful for deterministic encryption in tests.
///
/// # Arguments
/// * `plaintext` - The data to encrypt
/// * `key` - The 32-byte encryption key
/// * `nonce` - The 12-byte nonce
/// * `salt` - The 32-byte salt
///
/// # Returns
/// * `Ok(EncryptedData)` - The encrypted data
/// * `Err(CryptoError)` - If encryption fails
pub fn encrypt_with_nonce(
    plaintext: &[u8],
    key: &[u8],
    nonce_bytes: &[u8],
    salt: &[u8],
) -> Result<EncryptedData, CryptoError> {
    // Validate sizes
    if key.len() != KEY_SIZE {
        return Err(CryptoError::InvalidKey);
    }
    if nonce_bytes.len() != NONCE_SIZE {
        return Err(CryptoError::InvalidData);
    }
    if salt.len() != SALT_SIZE {
        return Err(CryptoError::InvalidData);
    }

    // Create cipher instance
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;

    let nonce = Nonce::from_slice(nonce_bytes);

    // Encrypt the plaintext
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;

    Ok(EncryptedData {
        ciphertext,
        nonce: nonce_bytes.to_vec(),
        salt: salt.to_vec(),
    })
}

/// Decrypt ciphertext data using AES-256-GCM
///
/// # Arguments
/// * `encrypted` - The encrypted data containing ciphertext, nonce, and salt
/// * `key` - The 32-byte decryption key
///
/// # Returns
/// * `Ok(Vec<u8>)` - The decrypted plaintext
/// * `Err(CryptoError)` - If decryption fails
pub fn decrypt(encrypted: &EncryptedData, key: &[u8]) -> Result<Vec<u8>, CryptoError> {
    // Validate key size
    if key.len() != KEY_SIZE {
        return Err(CryptoError::InvalidKey);
    }

    // Validate encrypted data structure
    encrypted.validate()?;

    // Create cipher instance
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| CryptoError::DecryptionFailed(e.to_string()))?;

    let nonce = Nonce::from_slice(&encrypted.nonce);

    // Decrypt the ciphertext
    cipher
        .decrypt(nonce, encrypted.ciphertext.as_ref())
        .map_err(|_| CryptoError::DecryptionFailed("Invalid ciphertext or key".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test key for testing purposes only
    fn test_key() -> Vec<u8> {
        vec![
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
            0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c,
            0x1d, 0x1e, 0x1f, 0x20,
        ]
    }

    #[test]
    fn test_generate_nonce_length() {
        let nonce = generate_nonce();
        assert_eq!(nonce.len(), NONCE_SIZE);
    }

    #[test]
    fn test_generate_nonce_uniqueness() {
        let nonce1 = generate_nonce();
        let nonce2 = generate_nonce();
        assert_ne!(nonce1, nonce2, "Generated nonces should be unique");
    }

    #[test]
    fn test_generate_salt_length() {
        let salt = generate_salt();
        assert_eq!(salt.len(), SALT_SIZE);
    }

    #[test]
    fn test_generate_salt_uniqueness() {
        let salt1 = generate_salt();
        let salt2 = generate_salt();
        assert_ne!(salt1, salt2, "Generated salts should be unique");
    }

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let key = test_key();
        let plaintext = b"Hello, World! This is a test message.";

        // Encrypt
        let encrypted = encrypt(plaintext, &key).expect("Encryption should succeed");

        // Verify encrypted data structure
        assert_eq!(encrypted.nonce.len(), NONCE_SIZE);
        assert_eq!(encrypted.salt.len(), SALT_SIZE);
        assert!(!encrypted.ciphertext.is_empty());

        // Decrypt
        let decrypted = decrypt(&encrypted, &key).expect("Decryption should succeed");

        // Verify roundtrip
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_encrypt_decrypt_empty_plaintext() {
        let key = test_key();
        let plaintext = b"";

        // Encrypt
        let encrypted = encrypt(plaintext, &key).expect("Encryption should succeed");

        // Decrypt
        let decrypted = decrypt(&encrypted, &key).expect("Decryption should succeed");

        // Verify roundtrip
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_encrypt_decrypt_large_data() {
        let key = test_key();
        let plaintext = vec![0xAB; 10000]; // 10KB of data

        // Encrypt
        let encrypted = encrypt(&plaintext, &key).expect("Encryption should succeed");

        // Decrypt
        let decrypted = decrypt(&encrypted, &key).expect("Decryption should succeed");

        // Verify roundtrip
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_encrypt_invalid_key_length() {
        let short_key = vec![0u8; 16]; // 16 bytes instead of 32
        let plaintext = b"Test";

        let result = encrypt(plaintext, &short_key);
        assert!(matches!(result, Err(CryptoError::InvalidKey)));
    }

    #[test]
    fn test_decrypt_invalid_key_length() {
        let key = test_key();
        let short_key = vec![0u8; 16]; // 16 bytes instead of 32
        let plaintext = b"Test";

        let encrypted = encrypt(plaintext, &key).expect("Encryption should succeed");
        let result = decrypt(&encrypted, &short_key);
        assert!(matches!(result, Err(CryptoError::InvalidKey)));
    }

    #[test]
    fn test_decrypt_wrong_key() {
        let key = test_key();
        let wrong_key = vec![0xFFu8; KEY_SIZE];
        let plaintext = b"Test message";

        let encrypted = encrypt(plaintext, &key).expect("Encryption should succeed");
        let result = decrypt(&encrypted, &wrong_key);

        assert!(matches!(result, Err(CryptoError::DecryptionFailed(_))));
    }

    #[test]
    fn test_decrypt_tampered_ciphertext() {
        let key = test_key();
        let plaintext = b"Test message";

        let mut encrypted = encrypt(plaintext, &key).expect("Encryption should succeed");

        // Tamper with the ciphertext
        if !encrypted.ciphertext.is_empty() {
            encrypted.ciphertext[0] ^= 0xFF;
        }

        let result = decrypt(&encrypted, &key);
        assert!(matches!(result, Err(CryptoError::DecryptionFailed(_))));
    }

    #[test]
    fn test_decrypt_tampered_nonce() {
        let key = test_key();
        let plaintext = b"Test message";

        let mut encrypted = encrypt(plaintext, &key).expect("Encryption should succeed");

        // Tamper with the nonce
        encrypted.nonce[0] ^= 0xFF;

        let result = decrypt(&encrypted, &key);
        assert!(matches!(result, Err(CryptoError::DecryptionFailed(_))));
    }

    #[test]
    fn test_encrypt_with_nonce_deterministic() {
        let key = test_key();
        let plaintext = b"Test message";
        let nonce = vec![0x01u8; NONCE_SIZE];
        let salt = vec![0x02u8; SALT_SIZE];

        let encrypted1 =
            encrypt_with_nonce(plaintext, &key, &nonce, &salt).expect("Encryption should succeed");

        let encrypted2 =
            encrypt_with_nonce(plaintext, &key, &nonce, &salt).expect("Encryption should succeed");

        // Same nonce and key should produce same ciphertext
        assert_eq!(encrypted1.ciphertext, encrypted2.ciphertext);
    }

    #[test]
    fn test_encrypt_with_nonce_invalid_nonce_size() {
        let key = test_key();
        let plaintext = b"Test";
        let nonce = vec![0u8; 10]; // Wrong size
        let salt = vec![0u8; SALT_SIZE];

        let result = encrypt_with_nonce(plaintext, &key, &nonce, &salt);
        assert!(matches!(result, Err(CryptoError::InvalidData)));
    }

    #[test]
    fn test_encrypt_with_nonce_invalid_salt_size() {
        let key = test_key();
        let plaintext = b"Test";
        let nonce = vec![0u8; NONCE_SIZE];
        let salt = vec![0u8; 16]; // Wrong size

        let result = encrypt_with_nonce(plaintext, &key, &nonce, &salt);
        assert!(matches!(result, Err(CryptoError::InvalidData)));
    }

    #[test]
    fn test_encrypt_produces_unique_ciphertext() {
        let key = test_key();
        let plaintext = b"Same message";

        // Encrypt the same message twice
        let encrypted1 = encrypt(plaintext, &key).expect("Encryption should succeed");
        let encrypted2 = encrypt(plaintext, &key).expect("Encryption should succeed");

        // Ciphertext should be different due to unique nonce
        assert_ne!(
            encrypted1.ciphertext, encrypted2.ciphertext,
            "Same plaintext should produce different ciphertext with different nonces"
        );
    }

    #[test]
    fn test_encrypt_decrypt_utf8_content() {
        let key = test_key();
        let plaintext = "日本語テスト 🎉 Special chars: äöü".as_bytes();

        let encrypted = encrypt(plaintext, &key).expect("Encryption should succeed");
        let decrypted = decrypt(&encrypted, &key).expect("Decryption should succeed");

        assert_eq!(decrypted, plaintext);
        assert_eq!(
            String::from_utf8(decrypted).unwrap(),
            "日本語テスト 🎉 Special chars: äöü"
        );
    }

    #[test]
    fn test_encrypt_decrypt_json_content() {
        let key = test_key();
        let json_content = r#"{"name":"test","value":123,"nested":{"array":[1,2,3]}}"#;
        let plaintext = json_content.as_bytes();

        let encrypted = encrypt(plaintext, &key).expect("Encryption should succeed");
        let decrypted = decrypt(&encrypted, &key).expect("Decryption should succeed");

        assert_eq!(String::from_utf8(decrypted).unwrap(), json_content);
    }
}
