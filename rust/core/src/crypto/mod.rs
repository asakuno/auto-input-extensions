//! Cryptographic functions for data encryption
//!
//! This module provides AES-256-GCM encryption/decryption and
//! Argon2id password hashing functionality.
//!
//! # Main Components
//!
//! - `CryptoService`: Main service for encryption/decryption operations
//! - `EncryptedData`: Encrypted data with nonce and salt
//! - `LockoutManager`: Manages authentication failure lockouts
//!
//! # Security Features
//!
//! - AES-256-GCM encryption
//! - Argon2id password hashing (64MB memory, 3 iterations, 4 parallelism)
//! - 12-byte unique nonce per encryption
//! - 32-byte salt for key derivation
//! - Lockout after 3 failed attempts (5 minutes)

mod aes_gcm_crypto;
mod lockout;
mod password;
mod service;

pub use aes_gcm_crypto::*;
pub use lockout::*;
pub use password::*;
pub use service::*;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Cryptographic error types
#[derive(Error, Debug, Clone, PartialEq)]
pub enum CryptoError {
    #[error("Encryption failed: {0}")]
    EncryptionFailed(String),

    #[error("Decryption failed: {0}")]
    DecryptionFailed(String),

    #[error("Invalid key")]
    InvalidKey,

    #[error("Invalid data")]
    InvalidData,

    #[error("Invalid password")]
    InvalidPassword,
}

/// Encrypted data structure containing ciphertext and cryptographic parameters
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EncryptedData {
    /// The encrypted ciphertext (base64 encoded for serialization)
    pub ciphertext: Vec<u8>,
    /// 12-byte nonce for AES-GCM (unique per encryption)
    pub nonce: Vec<u8>,
    /// 32-byte salt for key derivation
    pub salt: Vec<u8>,
}

impl EncryptedData {
    /// Validate that the encrypted data has correct structure
    pub fn validate(&self) -> Result<(), CryptoError> {
        if self.nonce.len() != 12 {
            return Err(CryptoError::InvalidData);
        }
        if self.salt.len() != 32 {
            return Err(CryptoError::InvalidData);
        }
        if self.ciphertext.is_empty() {
            return Err(CryptoError::InvalidData);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypted_data_validate_valid() {
        let data = EncryptedData {
            ciphertext: vec![1, 2, 3, 4, 5],
            nonce: vec![0u8; 12],
            salt: vec![0u8; 32],
        };
        assert!(data.validate().is_ok());
    }

    #[test]
    fn test_encrypted_data_validate_invalid_nonce() {
        let data = EncryptedData {
            ciphertext: vec![1, 2, 3, 4, 5],
            nonce: vec![0u8; 10], // Wrong size
            salt: vec![0u8; 32],
        };
        assert!(matches!(data.validate(), Err(CryptoError::InvalidData)));
    }

    #[test]
    fn test_encrypted_data_validate_invalid_salt() {
        let data = EncryptedData {
            ciphertext: vec![1, 2, 3, 4, 5],
            nonce: vec![0u8; 12],
            salt: vec![0u8; 16], // Wrong size
        };
        assert!(matches!(data.validate(), Err(CryptoError::InvalidData)));
    }

    #[test]
    fn test_encrypted_data_validate_empty_ciphertext() {
        let data = EncryptedData {
            ciphertext: vec![],
            nonce: vec![0u8; 12],
            salt: vec![0u8; 32],
        };
        assert!(matches!(data.validate(), Err(CryptoError::InvalidData)));
    }
}
