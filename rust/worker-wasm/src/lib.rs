//! Service Worker WASM Module
//!
//! This module provides the WASM interface for the Service Worker.
//! It handles storage encryption/decryption, authentication, and data persistence.

use qa_form_filler_core::crypto::{AuthError, CryptoError, CryptoService, EncryptedData};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

thread_local! {
    static CRYPTO_SERVICE: RefCell<CryptoService> = RefCell::new(CryptoService::new());
    static ENCRYPTION_KEY_STORED: RefCell<bool> = RefCell::new(false);
}

#[wasm_bindgen(start)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

/// Initialize the WASM module
#[wasm_bindgen]
pub fn init() -> Result<(), JsValue> {
    Ok(())
}

/// Get the module version
#[wasm_bindgen]
pub fn get_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

// ============================================================================
// Storage Encryption/Decryption (Task 11.1)
// ============================================================================

/// Encrypted storage data structure for serialization
#[derive(Debug, Clone, Serialize, Deserialize)]
struct EncryptedStorageData {
    /// Base64 encoded ciphertext
    ciphertext: String,
    /// Base64 encoded nonce
    nonce: String,
    /// Base64 encoded salt
    salt: String,
}

impl EncryptedStorageData {
    fn from_encrypted_data(data: &EncryptedData) -> Self {
        use base64::{engine::general_purpose::STANDARD, Engine};
        Self {
            ciphertext: STANDARD.encode(&data.ciphertext),
            nonce: STANDARD.encode(&data.nonce),
            salt: STANDARD.encode(&data.salt),
        }
    }

    fn to_encrypted_data(&self) -> Result<EncryptedData, CryptoError> {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let ciphertext = STANDARD
            .decode(&self.ciphertext)
            .map_err(|_| CryptoError::InvalidData)?;
        let nonce = STANDARD
            .decode(&self.nonce)
            .map_err(|_| CryptoError::InvalidData)?;
        let salt = STANDARD
            .decode(&self.salt)
            .map_err(|_| CryptoError::InvalidData)?;

        Ok(EncryptedData {
            ciphertext,
            nonce,
            salt,
        })
    }
}

/// Storage error types returned to JavaScript
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageErrorResult {
    pub error_type: String,
    pub message: String,
}

impl StorageErrorResult {
    fn from_crypto_error(e: &CryptoError) -> Self {
        let (error_type, message) = match e {
            CryptoError::EncryptionFailed(msg) => ("encryption_failed", msg.clone()),
            CryptoError::DecryptionFailed(msg) => ("decryption_failed", msg.clone()),
            CryptoError::InvalidKey => ("invalid_key", "Invalid encryption key".to_string()),
            CryptoError::InvalidData => ("invalid_data", "Invalid encrypted data".to_string()),
            CryptoError::InvalidPassword => ("invalid_password", "Invalid password".to_string()),
        };
        Self {
            error_type: error_type.to_string(),
            message,
        }
    }
}

/// Prepare data for storage by encrypting it
///
/// # Arguments
/// * `data_json` - JSON string of the data to encrypt
///
/// # Returns
/// * JSON string of encrypted data (EncryptedStorageData) on success
/// * JSON string with error details on failure
#[wasm_bindgen]
pub fn prepare_for_storage(data_json: &str) -> String {
    CRYPTO_SERVICE.with(|service| {
        let service = service.borrow();

        // Check if encryption is enabled and service is unlocked
        if !service.is_encryption_enabled() {
            // Return data as-is when encryption is disabled
            return data_json.to_string();
        }

        if !service.is_unlocked() {
            let error = StorageErrorResult {
                error_type: "not_unlocked".to_string(),
                message: "Service is locked. Please unlock first.".to_string(),
            };
            return serde_json::to_string(&error).unwrap_or_else(|_| {
                r#"{"error_type":"serialization_error","message":"Failed to serialize error"}"#
                    .to_string()
            });
        }

        // Encrypt the data
        let plaintext = data_json.as_bytes();
        match service.encrypt(plaintext) {
            Ok(encrypted) => {
                let storage_data = EncryptedStorageData::from_encrypted_data(&encrypted);
                serde_json::to_string(&storage_data).unwrap_or_else(|_| {
                    r#"{"error_type":"serialization_error","message":"Failed to serialize encrypted data"}"#.to_string()
                })
            }
            Err(e) => {
                let error = StorageErrorResult::from_crypto_error(&e);
                serde_json::to_string(&error).unwrap_or_else(|_| {
                    r#"{"error_type":"serialization_error","message":"Failed to serialize error"}"#
                        .to_string()
                })
            }
        }
    })
}

/// Restore data from encrypted storage
///
/// # Arguments
/// * `encrypted_json` - JSON string of encrypted data (EncryptedStorageData)
///
/// # Returns
/// * Decrypted JSON string on success
/// * JSON string with error details on failure
#[wasm_bindgen]
pub fn restore_from_storage(encrypted_json: &str) -> String {
    CRYPTO_SERVICE.with(|service| {
        let service = service.borrow();

        // Check if encryption is enabled
        if !service.is_encryption_enabled() {
            // Return data as-is when encryption is disabled
            return encrypted_json.to_string();
        }

        if !service.is_unlocked() {
            let error = StorageErrorResult {
                error_type: "not_unlocked".to_string(),
                message: "Service is locked. Please unlock first.".to_string(),
            };
            return serde_json::to_string(&error).unwrap_or_else(|_| {
                r#"{"error_type":"serialization_error","message":"Failed to serialize error"}"#
                    .to_string()
            });
        }

        // Parse the encrypted storage data
        let storage_data: EncryptedStorageData = match serde_json::from_str(encrypted_json) {
            Ok(data) => data,
            Err(_) => {
                let error = StorageErrorResult {
                    error_type: "parse_error".to_string(),
                    message: "Failed to parse encrypted data".to_string(),
                };
                return serde_json::to_string(&error).unwrap_or_else(|_| {
                    r#"{"error_type":"serialization_error","message":"Failed to serialize error"}"#
                        .to_string()
                });
            }
        };

        // Convert to EncryptedData
        let encrypted_data = match storage_data.to_encrypted_data() {
            Ok(data) => data,
            Err(e) => {
                let error = StorageErrorResult::from_crypto_error(&e);
                return serde_json::to_string(&error).unwrap_or_else(|_| {
                    r#"{"error_type":"serialization_error","message":"Failed to serialize error"}"#
                        .to_string()
                });
            }
        };

        // Decrypt the data
        match service.decrypt(&encrypted_data) {
            Ok(decrypted) => {
                String::from_utf8(decrypted).unwrap_or_else(|_| {
                    r#"{"error_type":"decode_error","message":"Failed to decode decrypted data as UTF-8"}"#.to_string()
                })
            }
            Err(e) => {
                let error = StorageErrorResult::from_crypto_error(&e);
                serde_json::to_string(&error).unwrap_or_else(|_| {
                    r#"{"error_type":"serialization_error","message":"Failed to serialize error"}"#
                        .to_string()
                })
            }
        }
    })
}

/// Check if encryption key is stored in WASM memory
#[wasm_bindgen]
pub fn has_encryption_key() -> bool {
    CRYPTO_SERVICE.with(|service| service.borrow().is_unlocked())
}

/// Setup encryption with a new master password
///
/// # Arguments
/// * `password` - The master password to use
///
/// # Returns
/// * JSON object with "hash" and "salt" on success
/// * JSON object with error details on failure
#[wasm_bindgen]
pub fn setup_encryption(password: &str) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine};

    CRYPTO_SERVICE.with(|service| {
        let mut service = service.borrow_mut();
        match service.setup_encryption(password) {
            Ok((hash, salt)) => {
                let result = serde_json::json!({
                    "success": true,
                    "hash": hash,
                    "salt": STANDARD.encode(&salt)
                });
                serde_json::to_string(&result).unwrap_or_else(|_| {
                    r#"{"success":false,"error_type":"serialization_error"}"#.to_string()
                })
            }
            Err(e) => {
                let error = StorageErrorResult::from_crypto_error(&e);
                let result = serde_json::json!({
                    "success": false,
                    "error_type": error.error_type,
                    "message": error.message
                });
                serde_json::to_string(&result).unwrap_or_else(|_| {
                    r#"{"success":false,"error_type":"serialization_error"}"#.to_string()
                })
            }
        }
    })
}

/// Load encryption state from stored values
///
/// # Arguments
/// * `password_hash` - The stored password hash
/// * `salt_base64` - The stored salt (base64 encoded)
#[wasm_bindgen]
pub fn load_encryption_state(password_hash: &str, salt_base64: &str) -> bool {
    use base64::{engine::general_purpose::STANDARD, Engine};

    CRYPTO_SERVICE.with(|service| {
        let mut service = service.borrow_mut();
        match STANDARD.decode(salt_base64) {
            Ok(salt) => {
                service.load_encryption_state(password_hash.to_string(), salt);
                true
            }
            Err(_) => false,
        }
    })
}

/// Check if encryption is enabled
#[wasm_bindgen]
pub fn is_encryption_enabled() -> bool {
    CRYPTO_SERVICE.with(|service| service.borrow().is_encryption_enabled())
}

// ============================================================================
// Authentication Functions (Task 11.2)
// ============================================================================

/// Authentication result returned to JavaScript
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_seconds: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_attempts: Option<u32>,
}

impl AuthResult {
    fn success() -> Self {
        Self {
            success: true,
            error_type: None,
            message: None,
            remaining_seconds: None,
            remaining_attempts: None,
        }
    }

    fn from_auth_error(e: &AuthError, remaining_attempts: u32) -> Self {
        match e {
            AuthError::InvalidPassword => Self {
                success: false,
                error_type: Some("invalid_password".to_string()),
                message: Some("Invalid password".to_string()),
                remaining_seconds: None,
                remaining_attempts: Some(remaining_attempts),
            },
            AuthError::LockedOut { remaining_seconds } => Self {
                success: false,
                error_type: Some("locked_out".to_string()),
                message: Some(format!(
                    "Too many failed attempts. Try again in {} seconds.",
                    remaining_seconds
                )),
                remaining_seconds: Some(*remaining_seconds),
                remaining_attempts: Some(0),
            },
        }
    }
}

/// Unlock the encryption service with the master password
///
/// # Arguments
/// * `password` - The master password
///
/// # Returns
/// * JSON object with success status or error details
#[wasm_bindgen]
pub fn unlock(password: &str) -> String {
    CRYPTO_SERVICE.with(|service| {
        let mut service = service.borrow_mut();
        match service.unlock(password) {
            Ok(()) => {
                let result = AuthResult::success();
                serde_json::to_string(&result).unwrap_or_else(|_| {
                    r#"{"success":true}"#.to_string()
                })
            }
            Err(e) => {
                let remaining_attempts = service.get_remaining_attempts();
                let result = AuthResult::from_auth_error(&e, remaining_attempts);
                serde_json::to_string(&result).unwrap_or_else(|_| {
                    r#"{"success":false,"error_type":"serialization_error"}"#.to_string()
                })
            }
        }
    })
}

/// Lock the encryption service (clear encryption key from memory)
#[wasm_bindgen]
pub fn lock() {
    CRYPTO_SERVICE.with(|service| {
        service.borrow_mut().lock();
    })
}

/// Check if the encryption service is unlocked
#[wasm_bindgen]
pub fn is_unlocked() -> bool {
    CRYPTO_SERVICE.with(|service| service.borrow().is_unlocked())
}

/// Check if currently locked out due to failed authentication attempts
#[wasm_bindgen]
pub fn is_locked_out() -> bool {
    CRYPTO_SERVICE.with(|service| service.borrow().is_locked_out())
}

/// Get remaining lockout seconds
///
/// Returns 0 if not locked out
#[wasm_bindgen]
pub fn get_lockout_remaining_seconds() -> u64 {
    CRYPTO_SERVICE.with(|service| service.borrow().get_lockout_remaining_seconds())
}

/// Get remaining authentication attempts before lockout
#[wasm_bindgen]
pub fn get_remaining_attempts() -> u32 {
    CRYPTO_SERVICE.with(|service| service.borrow().get_remaining_attempts())
}

/// Change the master password
///
/// # Arguments
/// * `current_password` - Current master password for verification
/// * `new_password` - New master password
///
/// # Returns
/// * JSON object with success status, new hash and salt, or error details
#[wasm_bindgen]
pub fn change_password(current_password: &str, new_password: &str) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine};

    CRYPTO_SERVICE.with(|service| {
        let mut service = service.borrow_mut();
        match service.change_password(current_password, new_password) {
            Ok((hash, salt)) => {
                let result = serde_json::json!({
                    "success": true,
                    "hash": hash,
                    "salt": STANDARD.encode(&salt)
                });
                serde_json::to_string(&result).unwrap_or_else(|_| {
                    r#"{"success":false,"error_type":"serialization_error"}"#.to_string()
                })
            }
            Err(e) => {
                let result = AuthResult::from_auth_error(&e, service.get_remaining_attempts());
                serde_json::to_string(&result).unwrap_or_else(|_| {
                    r#"{"success":false,"error_type":"serialization_error"}"#.to_string()
                })
            }
        }
    })
}

/// Reset the master password (deletes all encrypted data)
///
/// # Returns
/// * JSON object with success status and warning message
#[wasm_bindgen]
pub fn reset_password() -> String {
    CRYPTO_SERVICE.with(|service| {
        let mut service = service.borrow_mut();
        let reset_result = service.reset_password();
        let result = serde_json::json!({
            "success": reset_result.success,
            "warning": reset_result.warning
        });
        serde_json::to_string(&result).unwrap_or_else(|_| {
            r#"{"success":true,"warning":"All encrypted data has been deleted."}"#.to_string()
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_version() {
        let version = get_version();
        assert!(!version.is_empty());
        assert!(version.starts_with("1."));
    }

    #[test]
    fn test_encrypted_storage_data_roundtrip() {
        let original = EncryptedData {
            ciphertext: vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
            nonce: vec![0u8; 12],
            salt: vec![0u8; 32],
        };

        let storage_data = EncryptedStorageData::from_encrypted_data(&original);
        let recovered = storage_data.to_encrypted_data().unwrap();

        assert_eq!(original.ciphertext, recovered.ciphertext);
        assert_eq!(original.nonce, recovered.nonce);
        assert_eq!(original.salt, recovered.salt);
    }

    #[test]
    fn test_storage_error_result_from_crypto_error() {
        let err = CryptoError::InvalidKey;
        let result = StorageErrorResult::from_crypto_error(&err);
        assert_eq!(result.error_type, "invalid_key");
    }

    #[test]
    fn test_prepare_for_storage_when_encryption_disabled() {
        // When encryption is disabled, data should be returned as-is
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            // Reset to disabled state
            service.reset_password();
        });

        let data_json = r#"{"test": "data"}"#;
        let result = prepare_for_storage(data_json);
        assert_eq!(result, data_json);
    }

    #[test]
    fn test_restore_from_storage_when_encryption_disabled() {
        // When encryption is disabled, data should be returned as-is
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            // Reset to disabled state
            service.reset_password();
        });

        let data_json = r#"{"test": "data"}"#;
        let result = restore_from_storage(data_json);
        assert_eq!(result, data_json);
    }

    #[test]
    fn test_encryption_roundtrip() {
        // Setup encryption
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.setup_encryption("test_password").unwrap();
        });

        let original_data = r#"{"name": "test dataset", "fields": []}"#;

        // Encrypt
        let encrypted = prepare_for_storage(original_data);
        assert_ne!(encrypted, original_data);

        // Should be valid JSON with ciphertext, nonce, salt
        let parsed: EncryptedStorageData = serde_json::from_str(&encrypted).unwrap();
        assert!(!parsed.ciphertext.is_empty());
        assert!(!parsed.nonce.is_empty());
        assert!(!parsed.salt.is_empty());

        // Decrypt
        let decrypted = restore_from_storage(&encrypted);
        assert_eq!(decrypted, original_data);

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_prepare_for_storage_when_locked() {
        // Setup encryption but then lock
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.setup_encryption("test_password").unwrap();
            service.lock();
        });

        let result = prepare_for_storage(r#"{"test": "data"}"#);
        let error: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(error["error_type"], "not_unlocked");

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_restore_from_storage_when_locked() {
        // Setup encryption but then lock
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.setup_encryption("test_password").unwrap();
            service.lock();
        });

        let encrypted_data = r#"{"ciphertext":"dGVzdA==","nonce":"AAAAAAAAAAAAAAAA","salt":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="}"#;
        let result = restore_from_storage(encrypted_data);
        let error: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(error["error_type"], "not_unlocked");

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_restore_from_storage_invalid_json() {
        // Setup encryption and unlock
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.setup_encryption("test_password").unwrap();
        });

        let result = restore_from_storage("not valid json");
        let error: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(error["error_type"], "parse_error");

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_has_encryption_key() {
        // Reset state
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });

        assert!(!has_encryption_key());

        // Setup encryption (this also unlocks)
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.setup_encryption("test_password").unwrap();
        });

        assert!(has_encryption_key());

        // Lock
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.lock();
        });

        assert!(!has_encryption_key());

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_setup_encryption_returns_hash_and_salt() {
        // Reset state first
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });

        let result = setup_encryption("my_secure_password");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);
        assert!(parsed["hash"].is_string());
        assert!(!parsed["hash"].as_str().unwrap().is_empty());
        assert!(parsed["salt"].is_string());
        assert!(!parsed["salt"].as_str().unwrap().is_empty());

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_load_encryption_state() {
        // Reset state first
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });

        // Setup to get valid hash and salt
        let setup_result = setup_encryption("test_password");
        let parsed: serde_json::Value = serde_json::from_str(&setup_result).unwrap();
        let hash = parsed["hash"].as_str().unwrap().to_string();
        let salt = parsed["salt"].as_str().unwrap().to_string();

        // Reset and load state
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });

        let loaded = load_encryption_state(&hash, &salt);
        assert!(loaded);
        assert!(is_encryption_enabled());
        assert!(!has_encryption_key()); // Not unlocked yet

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_load_encryption_state_invalid_salt() {
        let loaded = load_encryption_state("some_hash", "not_valid_base64!!!");
        assert!(!loaded);
    }

    #[test]
    fn test_is_encryption_enabled() {
        // Reset state
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });

        assert!(!is_encryption_enabled());

        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.setup_encryption("test_password").unwrap();
        });

        assert!(is_encryption_enabled());

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    // =========================================================================
    // Task 11.2 Tests - Authentication Functions
    // =========================================================================

    #[test]
    fn test_unlock_success() {
        // Reset and setup encryption
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
            service.setup_encryption("test_password").unwrap();
            service.lock();
        });

        // Unlock with correct password
        let result = unlock("test_password");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);
        assert!(is_unlocked());

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_unlock_wrong_password() {
        // Reset and setup encryption
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
            service.setup_encryption("test_password").unwrap();
            service.lock();
        });

        // Try wrong password
        let result = unlock("wrong_password");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "invalid_password");
        assert!(parsed["remaining_attempts"].is_number());
        assert!(!is_unlocked());

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_lock_function() {
        // Setup and unlock
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
            service.setup_encryption("test_password").unwrap();
        });

        assert!(is_unlocked());

        // Lock
        lock();

        assert!(!is_unlocked());

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_is_unlocked_function() {
        // Reset state
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });

        assert!(!is_unlocked());

        // Setup encryption (auto-unlocks)
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.setup_encryption("test_password").unwrap();
        });

        assert!(is_unlocked());

        // Lock
        lock();
        assert!(!is_unlocked());

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_get_remaining_attempts_function() {
        // Reset state
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
            service.setup_encryption("test_password").unwrap();
            service.lock();
        });

        // Initial attempts should be 3
        assert_eq!(get_remaining_attempts(), 3);

        // Try wrong password - attempts should decrease
        let _ = unlock("wrong");
        assert_eq!(get_remaining_attempts(), 2);

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_lockout_after_multiple_failures() {
        // Reset state
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
            service.setup_encryption("test_password").unwrap();
            service.lock();
        });

        assert!(!is_locked_out());

        // Try wrong password 3 times
        for _ in 0..3 {
            let _ = unlock("wrong");
        }

        // Should be locked out now
        assert!(is_locked_out());
        assert!(get_lockout_remaining_seconds() > 0);

        // Even correct password should fail
        let result = unlock("test_password");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "locked_out");

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_change_password_success() {
        // Reset and setup encryption
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
            service.setup_encryption("old_password").unwrap();
        });

        // Change password
        let result = change_password("old_password", "new_password");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);
        assert!(parsed["hash"].is_string());
        assert!(parsed["salt"].is_string());

        // Lock and verify new password works
        lock();
        let unlock_result = unlock("new_password");
        let unlock_parsed: serde_json::Value = serde_json::from_str(&unlock_result).unwrap();
        assert_eq!(unlock_parsed["success"], true);

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_change_password_wrong_current() {
        // Reset and setup encryption
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
            service.setup_encryption("correct_password").unwrap();
        });

        // Try to change with wrong current password
        let result = change_password("wrong_password", "new_password");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "invalid_password");

        // Cleanup
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    #[test]
    fn test_reset_password_function() {
        // Setup encryption
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.setup_encryption("test_password").unwrap();
        });

        assert!(is_encryption_enabled());

        // Reset password
        let result = reset_password();
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);
        assert!(parsed["warning"].is_string());

        // Should be cleared
        assert!(!is_encryption_enabled());
        assert!(!is_unlocked());
    }

    #[test]
    fn test_reset_password_clears_lockout() {
        // Setup and trigger lockout
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
            service.setup_encryption("test_password").unwrap();
            service.lock();
        });

        // Trigger lockout
        for _ in 0..3 {
            let _ = unlock("wrong");
        }
        assert!(is_locked_out());

        // Reset should clear lockout
        let _ = reset_password();
        assert!(!is_locked_out());
    }

    #[test]
    fn test_auth_result_success() {
        let result = AuthResult::success();
        assert!(result.success);
        assert!(result.error_type.is_none());
        assert!(result.message.is_none());
        assert!(result.remaining_seconds.is_none());
        assert!(result.remaining_attempts.is_none());
    }

    #[test]
    fn test_auth_result_from_invalid_password() {
        let err = AuthError::InvalidPassword;
        let result = AuthResult::from_auth_error(&err, 2);

        assert!(!result.success);
        assert_eq!(result.error_type, Some("invalid_password".to_string()));
        assert_eq!(result.remaining_attempts, Some(2));
    }

    #[test]
    fn test_auth_result_from_locked_out() {
        let err = AuthError::LockedOut {
            remaining_seconds: 300,
        };
        let result = AuthResult::from_auth_error(&err, 0);

        assert!(!result.success);
        assert_eq!(result.error_type, Some("locked_out".to_string()));
        assert_eq!(result.remaining_seconds, Some(300));
        assert_eq!(result.remaining_attempts, Some(0));
    }
}
