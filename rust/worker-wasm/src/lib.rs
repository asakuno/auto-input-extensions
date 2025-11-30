//! Service Worker WASM Module
//!
//! This module provides the WASM interface for the Service Worker.
//! It handles storage encryption/decryption, authentication, and data persistence.

use qa_form_filler_core::crypto::{AuthError, CryptoError, CryptoService, EncryptedData};
use qa_form_filler_core::models::{AppStorage, DataSet, FieldValue, FieldValueType, SiteMapping};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

thread_local! {
    static CRYPTO_SERVICE: RefCell<CryptoService> = RefCell::new(CryptoService::new());
    static ENCRYPTION_KEY_STORED: RefCell<bool> = RefCell::new(false);
    static APP_STORAGE: RefCell<AppStorage> = RefCell::new(AppStorage::default());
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

// ============================================================================
// Dataset Persistence Functions (Task 11.3)
// ============================================================================

/// FillData structure for form filling
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FillData {
    pub dataset: DataSet,
    pub site_mapping: SiteMapping,
    pub field_mappings: Vec<FillFieldData>,
}

/// Individual field data for filling
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FillFieldData {
    pub field_value_id: String,
    pub field_label: String,
    pub value: FieldValueType,
    pub selector: qa_form_filler_core::models::FieldSelector,
}

/// Dataset operation result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetOperationResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dataset_id: Option<String>,
}

impl DatasetOperationResult {
    fn success_with_id(dataset_id: String) -> Self {
        Self {
            success: true,
            error_type: None,
            message: None,
            dataset_id: Some(dataset_id),
        }
    }

    fn success() -> Self {
        Self {
            success: true,
            error_type: None,
            message: None,
            dataset_id: None,
        }
    }

    fn error(error_type: &str, message: &str) -> Self {
        Self {
            success: false,
            error_type: Some(error_type.to_string()),
            message: Some(message.to_string()),
            dataset_id: None,
        }
    }
}

/// Load storage data from JSON
///
/// This function should be called at startup to load persisted data
///
/// # Arguments
/// * `storage_json` - JSON string of the AppStorage data (may be encrypted)
///
/// # Returns
/// * JSON object with success status
#[wasm_bindgen]
pub fn load_storage(storage_json: &str) -> String {
    // First, try to restore from encrypted storage
    let decrypted = restore_from_storage(storage_json);

    // Check if decryption returned an error
    if let Ok(error_check) = serde_json::from_str::<serde_json::Value>(&decrypted) {
        if error_check.get("error_type").is_some() {
            // Pass through the error
            return decrypted;
        }
    }

    // Parse the decrypted data as AppStorage
    match serde_json::from_str::<AppStorage>(&decrypted) {
        Ok(storage) => {
            APP_STORAGE.with(|s| {
                *s.borrow_mut() = storage;
            });
            serde_json::json!({ "success": true }).to_string()
        }
        Err(e) => {
            let result = DatasetOperationResult::error(
                "parse_error",
                &format!("Failed to parse storage data: {}", e),
            );
            serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":false,"error_type":"parse_error"}"#.to_string())
        }
    }
}

/// Get the current storage data as JSON (for persistence)
///
/// # Returns
/// * JSON string of the AppStorage data (encrypted if encryption is enabled)
#[wasm_bindgen]
pub fn get_storage_json() -> String {
    APP_STORAGE.with(|storage| {
        let storage = storage.borrow();
        let json = serde_json::to_string(&*storage)
            .unwrap_or_else(|_| r#"{"version":"1.0","datasets":[]}"#.to_string());
        prepare_for_storage(&json)
    })
}

/// Save a dataset to storage
///
/// Creates a new dataset or updates an existing one (if ID exists)
///
/// # Arguments
/// * `dataset_json` - JSON string of the DataSet to save
///
/// # Returns
/// * JSON object with success status and dataset_id
#[wasm_bindgen]
pub fn save_dataset(dataset_json: &str) -> String {
    // Parse the dataset
    let dataset: DataSet = match serde_json::from_str(dataset_json) {
        Ok(d) => d,
        Err(e) => {
            let result = DatasetOperationResult::error(
                "parse_error",
                &format!("Failed to parse dataset: {}", e),
            );
            return serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":false,"error_type":"parse_error"}"#.to_string());
        }
    };

    let dataset_id = dataset.id.clone();

    APP_STORAGE.with(|storage| {
        let mut storage = storage.borrow_mut();

        // Check if dataset with this ID exists
        if let Some(pos) = storage.datasets.iter().position(|d| d.id == dataset.id) {
            // Update existing
            storage.datasets[pos] = dataset;
        } else {
            // Add new
            storage.datasets.push(dataset);
        }
    });

    let result = DatasetOperationResult::success_with_id(dataset_id);
    serde_json::to_string(&result)
        .unwrap_or_else(|_| r#"{"success":true}"#.to_string())
}

/// Delete a dataset from storage
///
/// # Arguments
/// * `dataset_id` - The ID of the dataset to delete
///
/// # Returns
/// * JSON object with success status
#[wasm_bindgen]
pub fn delete_dataset(dataset_id: &str) -> String {
    APP_STORAGE.with(|storage| {
        let mut storage = storage.borrow_mut();

        // Find and remove the dataset
        if let Some(pos) = storage.datasets.iter().position(|d| d.id == dataset_id) {
            storage.datasets.remove(pos);

            // Also remove any site mappings that reference this dataset
            storage
                .site_mappings
                .retain(|m| m.dataset_id != dataset_id);

            let result = DatasetOperationResult::success();
            serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":true}"#.to_string())
        } else {
            let result = DatasetOperationResult::error(
                "not_found",
                &format!("Dataset with ID '{}' not found", dataset_id),
            );
            serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":false,"error_type":"not_found"}"#.to_string())
        }
    })
}

/// Get a dataset by ID
///
/// # Arguments
/// * `dataset_id` - The ID of the dataset to retrieve
///
/// # Returns
/// * JSON string of the DataSet or error
#[wasm_bindgen]
pub fn get_dataset(dataset_id: &str) -> String {
    APP_STORAGE.with(|storage| {
        let storage = storage.borrow();

        if let Some(dataset) = storage.datasets.iter().find(|d| d.id == dataset_id) {
            serde_json::to_string(dataset).unwrap_or_else(|_| {
                r#"{"error_type":"serialization_error","message":"Failed to serialize dataset"}"#
                    .to_string()
            })
        } else {
            let result = DatasetOperationResult::error(
                "not_found",
                &format!("Dataset with ID '{}' not found", dataset_id),
            );
            serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":false,"error_type":"not_found"}"#.to_string())
        }
    })
}

/// Get all datasets
///
/// # Returns
/// * JSON array of all DataSets
#[wasm_bindgen]
pub fn get_all_datasets() -> String {
    APP_STORAGE.with(|storage| {
        let storage = storage.borrow();
        serde_json::to_string(&storage.datasets)
            .unwrap_or_else(|_| "[]".to_string())
    })
}

/// Get fill data for form filling
///
/// Combines dataset and mapping information needed for filling a form
///
/// # Arguments
/// * `dataset_id` - The ID of the dataset to use
/// * `mapping_id` - The ID of the site mapping to use
///
/// # Returns
/// * JSON string of FillData or error
#[wasm_bindgen]
pub fn get_fill_data(dataset_id: &str, mapping_id: &str) -> String {
    APP_STORAGE.with(|storage| {
        let storage = storage.borrow();

        // Find the dataset
        let dataset = match storage.datasets.iter().find(|d| d.id == dataset_id) {
            Some(d) => d.clone(),
            None => {
                let result = DatasetOperationResult::error(
                    "dataset_not_found",
                    &format!("Dataset with ID '{}' not found", dataset_id),
                );
                return serde_json::to_string(&result).unwrap_or_else(|_| {
                    r#"{"success":false,"error_type":"dataset_not_found"}"#.to_string()
                });
            }
        };

        // Find the site mapping
        let site_mapping = match storage.site_mappings.iter().find(|m| m.id == mapping_id) {
            Some(m) => m.clone(),
            None => {
                let result = DatasetOperationResult::error(
                    "mapping_not_found",
                    &format!("Site mapping with ID '{}' not found", mapping_id),
                );
                return serde_json::to_string(&result).unwrap_or_else(|_| {
                    r#"{"success":false,"error_type":"mapping_not_found"}"#.to_string()
                });
            }
        };

        // Verify dataset ID matches
        if site_mapping.dataset_id != dataset_id {
            let result = DatasetOperationResult::error(
                "dataset_mismatch",
                "Site mapping does not reference the specified dataset",
            );
            return serde_json::to_string(&result).unwrap_or_else(|_| {
                r#"{"success":false,"error_type":"dataset_mismatch"}"#.to_string()
            });
        }

        // Build field mappings with full data
        let field_mappings: Vec<FillFieldData> = site_mapping
            .mappings
            .iter()
            .filter_map(|fm| {
                dataset
                    .fields
                    .iter()
                    .find(|f| f.id == fm.field_value_id)
                    .map(|field| FillFieldData {
                        field_value_id: field.id.clone(),
                        field_label: field.label.clone(),
                        value: field.value.clone(),
                        selector: fm.selector.clone(),
                    })
            })
            .collect();

        let fill_data = FillData {
            dataset,
            site_mapping,
            field_mappings,
        };

        serde_json::to_string(&fill_data).unwrap_or_else(|_| {
            r#"{"error_type":"serialization_error","message":"Failed to serialize fill data"}"#
                .to_string()
        })
    })
}

/// Save a site mapping to storage
///
/// # Arguments
/// * `mapping_json` - JSON string of the SiteMapping to save
///
/// # Returns
/// * JSON object with success status
#[wasm_bindgen]
pub fn save_site_mapping(mapping_json: &str) -> String {
    // Parse the mapping
    let mapping: SiteMapping = match serde_json::from_str(mapping_json) {
        Ok(m) => m,
        Err(e) => {
            let result = DatasetOperationResult::error(
                "parse_error",
                &format!("Failed to parse site mapping: {}", e),
            );
            return serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":false,"error_type":"parse_error"}"#.to_string());
        }
    };

    let mapping_id = mapping.id.clone();

    APP_STORAGE.with(|storage| {
        let mut storage = storage.borrow_mut();

        // Check if mapping with this ID exists
        if let Some(pos) = storage.site_mappings.iter().position(|m| m.id == mapping.id) {
            // Update existing
            storage.site_mappings[pos] = mapping;
        } else {
            // Add new
            storage.site_mappings.push(mapping);
        }
    });

    let result = DatasetOperationResult::success_with_id(mapping_id);
    serde_json::to_string(&result)
        .unwrap_or_else(|_| r#"{"success":true}"#.to_string())
}

/// Delete a site mapping from storage
///
/// # Arguments
/// * `mapping_id` - The ID of the site mapping to delete
///
/// # Returns
/// * JSON object with success status
#[wasm_bindgen]
pub fn delete_site_mapping(mapping_id: &str) -> String {
    APP_STORAGE.with(|storage| {
        let mut storage = storage.borrow_mut();

        if let Some(pos) = storage.site_mappings.iter().position(|m| m.id == mapping_id) {
            storage.site_mappings.remove(pos);
            let result = DatasetOperationResult::success();
            serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":true}"#.to_string())
        } else {
            let result = DatasetOperationResult::error(
                "not_found",
                &format!("Site mapping with ID '{}' not found", mapping_id),
            );
            serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":false,"error_type":"not_found"}"#.to_string())
        }
    })
}

/// Clear all storage data (for testing or reset)
#[wasm_bindgen]
pub fn clear_storage() {
    APP_STORAGE.with(|storage| {
        *storage.borrow_mut() = AppStorage::default();
    });
}

// ============================================================================
// Sequence State Management Functions (Task 11.4)
// ============================================================================

/// Sequence update entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SequenceUpdate {
    pub field_id: String,
    pub new_value: i64,
}

/// Update sequence states
///
/// # Arguments
/// * `updates_json` - JSON array of SequenceUpdate objects
///
/// # Returns
/// * JSON object with success status
#[wasm_bindgen]
pub fn update_sequence_states(updates_json: &str) -> String {
    // Parse the updates
    let updates: Vec<SequenceUpdate> = match serde_json::from_str(updates_json) {
        Ok(u) => u,
        Err(e) => {
            let result = DatasetOperationResult::error(
                "parse_error",
                &format!("Failed to parse sequence updates: {}", e),
            );
            return serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":false,"error_type":"parse_error"}"#.to_string());
        }
    };

    APP_STORAGE.with(|storage| {
        let mut storage = storage.borrow_mut();
        for update in updates {
            storage
                .sequence_states
                .insert(update.field_id, update.new_value);
        }
    });

    let result = DatasetOperationResult::success();
    serde_json::to_string(&result).unwrap_or_else(|_| r#"{"success":true}"#.to_string())
}

/// Reset a sequence to its start value
///
/// # Arguments
/// * `field_id` - The ID of the field with the sequence
/// * `start_value` - The value to reset to
///
/// # Returns
/// * JSON object with success status
#[wasm_bindgen]
pub fn reset_sequence(field_id: &str, start_value: i64) -> String {
    APP_STORAGE.with(|storage| {
        let mut storage = storage.borrow_mut();
        storage
            .sequence_states
            .insert(field_id.to_string(), start_value);
    });

    let result = DatasetOperationResult::success();
    serde_json::to_string(&result).unwrap_or_else(|_| r#"{"success":true}"#.to_string())
}

/// Get the current sequence state for a field
///
/// # Arguments
/// * `field_id` - The ID of the field
///
/// # Returns
/// * JSON with value if exists, or null
#[wasm_bindgen]
pub fn get_sequence_state(field_id: &str) -> String {
    APP_STORAGE.with(|storage| {
        let storage = storage.borrow();
        match storage.sequence_states.get(field_id) {
            Some(value) => serde_json::json!({ "value": value }).to_string(),
            None => serde_json::json!({ "value": null }).to_string(),
        }
    })
}

/// Get all sequence states
///
/// # Returns
/// * JSON object with all sequence states
#[wasm_bindgen]
pub fn get_all_sequence_states() -> String {
    APP_STORAGE.with(|storage| {
        let storage = storage.borrow();
        serde_json::to_string(&storage.sequence_states).unwrap_or_else(|_| "{}".to_string())
    })
}

/// Persist sequence states (called when storage is saved)
/// This is automatically handled by get_storage_json
#[wasm_bindgen]
pub fn persist_sequence_states() -> String {
    // Sequence states are already part of AppStorage and will be persisted
    // when get_storage_json is called. This function exists for API completeness.
    let result = DatasetOperationResult::success();
    serde_json::to_string(&result).unwrap_or_else(|_| r#"{"success":true}"#.to_string())
}

// ============================================================================
// History Management Functions (Task 11.5)
// ============================================================================

use qa_form_filler_core::models::FillHistory;

/// Add a history entry
///
/// # Arguments
/// * `entry_json` - JSON string of the FillHistory entry
///
/// # Returns
/// * JSON object with success status
#[wasm_bindgen]
pub fn add_history_entry(entry_json: &str) -> String {
    // Parse the entry
    let entry: FillHistory = match serde_json::from_str(entry_json) {
        Ok(e) => e,
        Err(e) => {
            let result = DatasetOperationResult::error(
                "parse_error",
                &format!("Failed to parse history entry: {}", e),
            );
            return serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":false,"error_type":"parse_error"}"#.to_string());
        }
    };

    APP_STORAGE.with(|storage| {
        let mut storage = storage.borrow_mut();
        let max_count = storage.settings.history_max_count as usize;

        // Add the entry
        storage.history.push(entry);

        // Enforce limit (remove oldest entries from the beginning)
        while storage.history.len() > max_count {
            storage.history.remove(0);
        }
    });

    let result = DatasetOperationResult::success();
    serde_json::to_string(&result).unwrap_or_else(|_| r#"{"success":true}"#.to_string())
}

/// Get history with pagination
///
/// # Arguments
/// * `limit` - Maximum number of entries to return
/// * `offset` - Number of entries to skip
///
/// # Returns
/// * JSON array of FillHistory entries (newest first)
#[wasm_bindgen]
pub fn get_history(limit: u32, offset: u32) -> String {
    APP_STORAGE.with(|storage| {
        let storage = storage.borrow();
        let entries: Vec<&FillHistory> = storage
            .history
            .iter()
            .rev() // Newest first
            .skip(offset as usize)
            .take(limit as usize)
            .collect();

        serde_json::to_string(&entries).unwrap_or_else(|_| "[]".to_string())
    })
}

/// Get total history count
///
/// # Returns
/// * Number of history entries
#[wasm_bindgen]
pub fn get_history_count() -> u32 {
    APP_STORAGE.with(|storage| storage.borrow().history.len() as u32)
}

/// Clear all history
///
/// # Returns
/// * JSON object with success status
#[wasm_bindgen]
pub fn clear_history() -> String {
    APP_STORAGE.with(|storage| {
        storage.borrow_mut().history.clear();
    });

    let result = DatasetOperationResult::success();
    serde_json::to_string(&result).unwrap_or_else(|_| r#"{"success":true}"#.to_string())
}

/// Delete a specific history entry
///
/// # Arguments
/// * `history_id` - The ID of the history entry to delete
///
/// # Returns
/// * JSON object with success status
#[wasm_bindgen]
pub fn delete_history_entry(history_id: &str) -> String {
    APP_STORAGE.with(|storage| {
        let mut storage = storage.borrow_mut();

        if let Some(pos) = storage.history.iter().position(|h| h.id == history_id) {
            storage.history.remove(pos);
            let result = DatasetOperationResult::success();
            serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":true}"#.to_string())
        } else {
            let result = DatasetOperationResult::error(
                "not_found",
                &format!("History entry with ID '{}' not found", history_id),
            );
            serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":false,"error_type":"not_found"}"#.to_string())
        }
    })
}

/// Get a specific history entry by ID
///
/// # Arguments
/// * `history_id` - The ID of the history entry
///
/// # Returns
/// * JSON string of the FillHistory or error
#[wasm_bindgen]
pub fn get_history_entry(history_id: &str) -> String {
    APP_STORAGE.with(|storage| {
        let storage = storage.borrow();

        if let Some(entry) = storage.history.iter().find(|h| h.id == history_id) {
            serde_json::to_string(entry).unwrap_or_else(|_| {
                r#"{"error_type":"serialization_error","message":"Failed to serialize history entry"}"#
                    .to_string()
            })
        } else {
            let result = DatasetOperationResult::error(
                "not_found",
                &format!("History entry with ID '{}' not found", history_id),
            );
            serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":false,"error_type":"not_found"}"#.to_string())
        }
    })
}

// ============================================================================
// Preset Templates Functions (Task 11.6)
// ============================================================================

use qa_form_filler_core::models::FieldType;

/// Get preset templates
///
/// Returns predefined templates for common form types
///
/// # Returns
/// * JSON array of DataSet templates
#[wasm_bindgen]
pub fn get_preset_templates() -> String {
    let templates = create_preset_templates();
    serde_json::to_string(&templates).unwrap_or_else(|_| "[]".to_string())
}

/// Initialize storage with preset templates
///
/// Should be called on first launch to populate templates
///
/// # Returns
/// * JSON object with success status
#[wasm_bindgen]
pub fn initialize_with_presets() -> String {
    APP_STORAGE.with(|storage| {
        let mut storage = storage.borrow_mut();

        // Only initialize if templates are empty
        if storage.templates.is_empty() {
            storage.templates = create_preset_templates();
        }
    });

    let result = DatasetOperationResult::success();
    serde_json::to_string(&result).unwrap_or_else(|_| r#"{"success":true}"#.to_string())
}

/// Check if presets have been initialized
#[wasm_bindgen]
pub fn has_preset_templates() -> bool {
    APP_STORAGE.with(|storage| !storage.borrow().templates.is_empty())
}

/// Get all templates from storage
#[wasm_bindgen]
pub fn get_all_templates() -> String {
    APP_STORAGE.with(|storage| {
        let storage = storage.borrow();
        serde_json::to_string(&storage.templates).unwrap_or_else(|_| "[]".to_string())
    })
}

fn create_preset_templates() -> Vec<DataSet> {
    vec![
        create_user_registration_template(),
        create_login_template(),
        create_contact_form_template(),
    ]
}

fn create_user_registration_template() -> DataSet {
    use qa_form_filler_core::models::DynamicRule;

    DataSet {
        id: "preset-user-registration".to_string(),
        name: "ユーザー登録フォーム".to_string(),
        description: Some("一般的なユーザー登録フォーム用のテンプレート".to_string()),
        fields: vec![
            FieldValue {
                id: "preset-reg-username".to_string(),
                label: "ユーザー名".to_string(),
                value: FieldValueType::Static {
                    value: "testuser".to_string(),
                },
                field_type: FieldType::Text,
            },
            FieldValue {
                id: "preset-reg-email".to_string(),
                label: "メールアドレス".to_string(),
                value: FieldValueType::Dynamic {
                    rule: DynamicRule::Sequence {
                        prefix: "test+".to_string(),
                        suffix: "@example.com".to_string(),
                        start: 1,
                        increment: 1,
                        current: 1,
                    },
                },
                field_type: FieldType::Email,
            },
            FieldValue {
                id: "preset-reg-password".to_string(),
                label: "パスワード".to_string(),
                value: FieldValueType::Static {
                    value: "Password123!".to_string(),
                },
                field_type: FieldType::Password,
            },
            FieldValue {
                id: "preset-reg-password-confirm".to_string(),
                label: "パスワード（確認）".to_string(),
                value: FieldValueType::Static {
                    value: "Password123!".to_string(),
                },
                field_type: FieldType::Password,
            },
            FieldValue {
                id: "preset-reg-name".to_string(),
                label: "氏名".to_string(),
                value: FieldValueType::Static {
                    value: "テスト太郎".to_string(),
                },
                field_type: FieldType::Text,
            },
            FieldValue {
                id: "preset-reg-phone".to_string(),
                label: "電話番号".to_string(),
                value: FieldValueType::Static {
                    value: "090-1234-5678".to_string(),
                },
                field_type: FieldType::Tel,
            },
        ],
        tags: vec!["プリセット".to_string(), "登録".to_string()],
        is_template: true,
        created_at: "2025-01-01T00:00:00Z".to_string(),
        updated_at: "2025-01-01T00:00:00Z".to_string(),
    }
}

fn create_login_template() -> DataSet {
    DataSet {
        id: "preset-login".to_string(),
        name: "ログインフォーム".to_string(),
        description: Some("一般的なログインフォーム用のテンプレート".to_string()),
        fields: vec![
            FieldValue {
                id: "preset-login-email".to_string(),
                label: "メールアドレス".to_string(),
                value: FieldValueType::Static {
                    value: "test@example.com".to_string(),
                },
                field_type: FieldType::Email,
            },
            FieldValue {
                id: "preset-login-password".to_string(),
                label: "パスワード".to_string(),
                value: FieldValueType::Static {
                    value: "Password123!".to_string(),
                },
                field_type: FieldType::Password,
            },
        ],
        tags: vec!["プリセット".to_string(), "ログイン".to_string()],
        is_template: true,
        created_at: "2025-01-01T00:00:00Z".to_string(),
        updated_at: "2025-01-01T00:00:00Z".to_string(),
    }
}

fn create_contact_form_template() -> DataSet {
    DataSet {
        id: "preset-contact".to_string(),
        name: "お問い合わせフォーム".to_string(),
        description: Some("一般的なお問い合わせフォーム用のテンプレート".to_string()),
        fields: vec![
            FieldValue {
                id: "preset-contact-name".to_string(),
                label: "お名前".to_string(),
                value: FieldValueType::Static {
                    value: "テスト太郎".to_string(),
                },
                field_type: FieldType::Text,
            },
            FieldValue {
                id: "preset-contact-email".to_string(),
                label: "メールアドレス".to_string(),
                value: FieldValueType::Static {
                    value: "test@example.com".to_string(),
                },
                field_type: FieldType::Email,
            },
            FieldValue {
                id: "preset-contact-subject".to_string(),
                label: "件名".to_string(),
                value: FieldValueType::Static {
                    value: "お問い合わせ".to_string(),
                },
                field_type: FieldType::Text,
            },
            FieldValue {
                id: "preset-contact-message".to_string(),
                label: "お問い合わせ内容".to_string(),
                value: FieldValueType::Static {
                    value: "テスト用のお問い合わせ内容です。".to_string(),
                },
                field_type: FieldType::Textarea,
            },
        ],
        tags: vec!["プリセット".to_string(), "問い合わせ".to_string()],
        is_template: true,
        created_at: "2025-01-01T00:00:00Z".to_string(),
        updated_at: "2025-01-01T00:00:00Z".to_string(),
    }
}

// ============================================================================
// Migration Functions (Task 11.7)
// ============================================================================

use qa_form_filler_core::migration::{MigrationError, MigrationService, CURRENT_VERSION};

/// Migration result structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationResult {
    pub success: bool,
    pub migrated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl MigrationResult {
    fn success_no_migration() -> Self {
        Self {
            success: true,
            migrated: false,
            from_version: None,
            to_version: None,
            data: None,
            error_type: None,
            message: None,
        }
    }

    fn success_migrated(from: String, to: String, data: String) -> Self {
        Self {
            success: true,
            migrated: true,
            from_version: Some(from),
            to_version: Some(to),
            data: Some(data),
            error_type: None,
            message: None,
        }
    }

    fn error(error_type: &str, message: &str) -> Self {
        Self {
            success: false,
            migrated: false,
            from_version: None,
            to_version: None,
            data: None,
            error_type: Some(error_type.to_string()),
            message: Some(message.to_string()),
        }
    }

    fn from_migration_error(err: &MigrationError) -> Self {
        match err {
            MigrationError::UnsupportedVersion { version } => Self::error(
                "unsupported_version",
                &format!("Version {} is not supported for migration", version),
            ),
            MigrationError::MigrationFailed { from, to, reason } => Self::error(
                "migration_failed",
                &format!("Migration from {} to {} failed: {}", from, to, reason),
            ),
            MigrationError::DataCorrupted { reason } => {
                Self::error("data_corrupted", &format!("Data is corrupted: {}", reason))
            }
        }
    }
}

/// Migrate storage data if needed
///
/// Checks the version of the stored data and applies necessary migrations
/// to bring it up to the current schema version.
///
/// # Arguments
/// * `stored_json` - JSON string of the stored data
///
/// # Returns
/// * JSON object with migration result:
///   - success: bool
///   - migrated: bool (true if migration was performed)
///   - from_version: string (original version, if migrated)
///   - to_version: string (new version, if migrated)
///   - data: string (migrated data JSON, if migrated)
///   - error_type: string (error type, if failed)
///   - message: string (error message, if failed)
#[wasm_bindgen]
pub fn migrate_storage_if_needed(stored_json: &str) -> String {
    // Parse the input JSON
    let data: serde_json::Value = match serde_json::from_str(stored_json) {
        Ok(d) => d,
        Err(e) => {
            let result = MigrationResult::error("parse_error", &format!("Invalid JSON: {}", e));
            return serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":false,"error_type":"parse_error"}"#.to_string());
        }
    };

    // Extract original version
    let original_version = data
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();

    // Create migration service and run migration
    let service = MigrationService::new();

    match service.migrate_if_needed(data) {
        Ok(migrated_data) => {
            let new_version = migrated_data
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or(CURRENT_VERSION)
                .to_string();

            // Check if migration actually happened
            if original_version == new_version || original_version == "unknown" {
                let result = MigrationResult::success_no_migration();
                serde_json::to_string(&result)
                    .unwrap_or_else(|_| r#"{"success":true,"migrated":false}"#.to_string())
            } else {
                let data_json = serde_json::to_string(&migrated_data).unwrap_or_default();
                let result =
                    MigrationResult::success_migrated(original_version, new_version, data_json);
                serde_json::to_string(&result).unwrap_or_else(|_| {
                    r#"{"success":true,"migrated":true}"#.to_string()
                })
            }
        }
        Err(e) => {
            let result = MigrationResult::from_migration_error(&e);
            serde_json::to_string(&result)
                .unwrap_or_else(|_| r#"{"success":false,"error_type":"migration_error"}"#.to_string())
        }
    }
}

/// Get the current schema version
///
/// # Returns
/// * The current version string
#[wasm_bindgen]
pub fn get_schema_version() -> String {
    CURRENT_VERSION.to_string()
}

/// Check if migration is needed for stored data
///
/// # Arguments
/// * `stored_version` - Version string from stored data
///
/// # Returns
/// * true if migration is needed, false otherwise
#[wasm_bindgen]
pub fn needs_migration(stored_version: &str) -> bool {
    let service = MigrationService::new();
    service.needs_migration(stored_version)
}

/// Get the migration path from a version
///
/// # Arguments
/// * `from_version` - The starting version
///
/// # Returns
/// * JSON array of [from, to] version pairs
#[wasm_bindgen]
pub fn get_migration_path(from_version: &str) -> String {
    let service = MigrationService::new();
    let path = service.get_migration_path(from_version);
    serde_json::to_string(&path).unwrap_or_else(|_| "[]".to_string())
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

    // =========================================================================
    // Task 11.3 Tests - Dataset Persistence Functions
    // =========================================================================

    use qa_form_filler_core::models::{FieldMapping, FieldSelector, FieldType};

    fn reset_test_state() {
        clear_storage();
        CRYPTO_SERVICE.with(|service| {
            let mut service = service.borrow_mut();
            service.reset_password();
        });
    }

    fn create_test_dataset(name: &str) -> DataSet {
        DataSet {
            id: format!("dataset-{}", name),
            name: name.to_string(),
            description: Some(format!("Test dataset: {}", name)),
            fields: vec![
                FieldValue {
                    id: format!("field-{}-email", name),
                    label: "Email".to_string(),
                    value: FieldValueType::Static {
                        value: "test@example.com".to_string(),
                    },
                    field_type: FieldType::Email,
                },
                FieldValue {
                    id: format!("field-{}-password", name),
                    label: "Password".to_string(),
                    value: FieldValueType::Static {
                        value: "password123".to_string(),
                    },
                    field_type: FieldType::Password,
                },
            ],
            tags: vec!["test".to_string()],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        }
    }

    fn create_test_site_mapping(dataset_id: &str, field_ids: &[&str]) -> SiteMapping {
        SiteMapping {
            id: format!("mapping-for-{}", dataset_id),
            url_pattern: "https://example.com/*".to_string(),
            dataset_id: dataset_id.to_string(),
            mappings: field_ids
                .iter()
                .map(|id| FieldMapping {
                    field_value_id: id.to_string(),
                    selector: FieldSelector::Css {
                        value: format!("#{}", id),
                    },
                })
                .collect(),
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn test_save_dataset_new() {
        reset_test_state();

        let dataset = create_test_dataset("test1");
        let dataset_json = serde_json::to_string(&dataset).unwrap();

        let result = save_dataset(&dataset_json);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);
        assert_eq!(parsed["dataset_id"], "dataset-test1");

        // Verify it was saved
        let all = get_all_datasets();
        let datasets: Vec<DataSet> = serde_json::from_str(&all).unwrap();
        assert_eq!(datasets.len(), 1);
        assert_eq!(datasets[0].name, "test1");
    }

    #[test]
    fn test_save_dataset_update_existing() {
        reset_test_state();

        // Save initial dataset
        let mut dataset = create_test_dataset("test1");
        let dataset_json = serde_json::to_string(&dataset).unwrap();
        let _ = save_dataset(&dataset_json);

        // Update the dataset
        dataset.name = "Updated Name".to_string();
        let updated_json = serde_json::to_string(&dataset).unwrap();
        let result = save_dataset(&updated_json);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);

        // Verify only one dataset exists and name is updated
        let all = get_all_datasets();
        let datasets: Vec<DataSet> = serde_json::from_str(&all).unwrap();
        assert_eq!(datasets.len(), 1);
        assert_eq!(datasets[0].name, "Updated Name");
    }

    #[test]
    fn test_save_dataset_invalid_json() {
        reset_test_state();

        let result = save_dataset("not valid json");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "parse_error");
    }

    #[test]
    fn test_delete_dataset_existing() {
        reset_test_state();

        // Save a dataset
        let dataset = create_test_dataset("test1");
        let dataset_json = serde_json::to_string(&dataset).unwrap();
        let _ = save_dataset(&dataset_json);

        // Verify it exists
        let all_before = get_all_datasets();
        let datasets_before: Vec<DataSet> = serde_json::from_str(&all_before).unwrap();
        assert_eq!(datasets_before.len(), 1);

        // Delete it
        let result = delete_dataset("dataset-test1");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(parsed["success"], true);

        // Verify it's gone
        let all_after = get_all_datasets();
        let datasets_after: Vec<DataSet> = serde_json::from_str(&all_after).unwrap();
        assert_eq!(datasets_after.len(), 0);
    }

    #[test]
    fn test_delete_dataset_not_found() {
        reset_test_state();

        let result = delete_dataset("nonexistent-id");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "not_found");
    }

    #[test]
    fn test_delete_dataset_removes_associated_mappings() {
        reset_test_state();

        // Save a dataset
        let dataset = create_test_dataset("test1");
        let dataset_json = serde_json::to_string(&dataset).unwrap();
        let _ = save_dataset(&dataset_json);

        // Save a site mapping that references the dataset
        let mapping = create_test_site_mapping("dataset-test1", &["field-test1-email"]);
        let mapping_json = serde_json::to_string(&mapping).unwrap();
        let _ = save_site_mapping(&mapping_json);

        // Verify mapping exists
        APP_STORAGE.with(|storage| {
            let storage = storage.borrow();
            assert_eq!(storage.site_mappings.len(), 1);
        });

        // Delete the dataset
        let _ = delete_dataset("dataset-test1");

        // Verify mapping was also deleted
        APP_STORAGE.with(|storage| {
            let storage = storage.borrow();
            assert_eq!(storage.site_mappings.len(), 0);
        });
    }

    #[test]
    fn test_get_dataset_existing() {
        reset_test_state();

        // Save a dataset
        let dataset = create_test_dataset("test1");
        let dataset_json = serde_json::to_string(&dataset).unwrap();
        let _ = save_dataset(&dataset_json);

        // Get it back
        let result = get_dataset("dataset-test1");
        let retrieved: DataSet = serde_json::from_str(&result).unwrap();

        assert_eq!(retrieved.id, "dataset-test1");
        assert_eq!(retrieved.name, "test1");
        assert_eq!(retrieved.fields.len(), 2);
    }

    #[test]
    fn test_get_dataset_not_found() {
        reset_test_state();

        let result = get_dataset("nonexistent-id");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "not_found");
    }

    #[test]
    fn test_get_all_datasets_empty() {
        reset_test_state();

        let result = get_all_datasets();
        let datasets: Vec<DataSet> = serde_json::from_str(&result).unwrap();

        assert_eq!(datasets.len(), 0);
    }

    #[test]
    fn test_get_all_datasets_multiple() {
        reset_test_state();

        // Save multiple datasets
        for i in 1..=3 {
            let dataset = create_test_dataset(&format!("test{}", i));
            let dataset_json = serde_json::to_string(&dataset).unwrap();
            let _ = save_dataset(&dataset_json);
        }

        let result = get_all_datasets();
        let datasets: Vec<DataSet> = serde_json::from_str(&result).unwrap();

        assert_eq!(datasets.len(), 3);
    }

    #[test]
    fn test_get_fill_data_success() {
        reset_test_state();

        // Save a dataset
        let dataset = create_test_dataset("test1");
        let dataset_json = serde_json::to_string(&dataset).unwrap();
        let _ = save_dataset(&dataset_json);

        // Save a site mapping
        let mapping =
            create_test_site_mapping("dataset-test1", &["field-test1-email", "field-test1-password"]);
        let mapping_json = serde_json::to_string(&mapping).unwrap();
        let _ = save_site_mapping(&mapping_json);

        // Get fill data
        let result = get_fill_data("dataset-test1", "mapping-for-dataset-test1");
        let fill_data: FillData = serde_json::from_str(&result).unwrap();

        assert_eq!(fill_data.dataset.id, "dataset-test1");
        assert_eq!(fill_data.site_mapping.id, "mapping-for-dataset-test1");
        assert_eq!(fill_data.field_mappings.len(), 2);

        // Verify field data
        let email_field = fill_data
            .field_mappings
            .iter()
            .find(|f| f.field_label == "Email")
            .unwrap();
        assert_eq!(email_field.field_value_id, "field-test1-email");
    }

    #[test]
    fn test_get_fill_data_dataset_not_found() {
        reset_test_state();

        let result = get_fill_data("nonexistent-dataset", "any-mapping");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "dataset_not_found");
    }

    #[test]
    fn test_get_fill_data_mapping_not_found() {
        reset_test_state();

        // Save a dataset
        let dataset = create_test_dataset("test1");
        let dataset_json = serde_json::to_string(&dataset).unwrap();
        let _ = save_dataset(&dataset_json);

        let result = get_fill_data("dataset-test1", "nonexistent-mapping");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "mapping_not_found");
    }

    #[test]
    fn test_get_fill_data_dataset_mismatch() {
        reset_test_state();

        // Save two datasets
        let dataset1 = create_test_dataset("test1");
        let dataset1_json = serde_json::to_string(&dataset1).unwrap();
        let _ = save_dataset(&dataset1_json);

        let dataset2 = create_test_dataset("test2");
        let dataset2_json = serde_json::to_string(&dataset2).unwrap();
        let _ = save_dataset(&dataset2_json);

        // Save a mapping for dataset1
        let mapping = create_test_site_mapping("dataset-test1", &["field-test1-email"]);
        let mapping_json = serde_json::to_string(&mapping).unwrap();
        let _ = save_site_mapping(&mapping_json);

        // Try to get fill data with dataset2 but mapping for dataset1
        let result = get_fill_data("dataset-test2", "mapping-for-dataset-test1");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "dataset_mismatch");
    }

    #[test]
    fn test_save_site_mapping_new() {
        reset_test_state();

        let mapping = create_test_site_mapping("dataset-test1", &["field-1"]);
        let mapping_json = serde_json::to_string(&mapping).unwrap();

        let result = save_site_mapping(&mapping_json);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);
        assert_eq!(parsed["dataset_id"], "mapping-for-dataset-test1");

        // Verify it was saved
        APP_STORAGE.with(|storage| {
            let storage = storage.borrow();
            assert_eq!(storage.site_mappings.len(), 1);
            assert_eq!(storage.site_mappings[0].url_pattern, "https://example.com/*");
        });
    }

    #[test]
    fn test_save_site_mapping_update_existing() {
        reset_test_state();

        // Save initial mapping
        let mut mapping = create_test_site_mapping("dataset-test1", &["field-1"]);
        let mapping_json = serde_json::to_string(&mapping).unwrap();
        let _ = save_site_mapping(&mapping_json);

        // Update the mapping
        mapping.url_pattern = "https://updated.example.com/*".to_string();
        let updated_json = serde_json::to_string(&mapping).unwrap();
        let result = save_site_mapping(&updated_json);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);

        // Verify only one mapping exists and URL is updated
        APP_STORAGE.with(|storage| {
            let storage = storage.borrow();
            assert_eq!(storage.site_mappings.len(), 1);
            assert_eq!(
                storage.site_mappings[0].url_pattern,
                "https://updated.example.com/*"
            );
        });
    }

    #[test]
    fn test_save_site_mapping_invalid_json() {
        reset_test_state();

        let result = save_site_mapping("not valid json");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "parse_error");
    }

    #[test]
    fn test_delete_site_mapping_existing() {
        reset_test_state();

        // Save a mapping
        let mapping = create_test_site_mapping("dataset-test1", &["field-1"]);
        let mapping_json = serde_json::to_string(&mapping).unwrap();
        let _ = save_site_mapping(&mapping_json);

        // Verify it exists
        APP_STORAGE.with(|storage| {
            let storage = storage.borrow();
            assert_eq!(storage.site_mappings.len(), 1);
        });

        // Delete it
        let result = delete_site_mapping("mapping-for-dataset-test1");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(parsed["success"], true);

        // Verify it's gone
        APP_STORAGE.with(|storage| {
            let storage = storage.borrow();
            assert_eq!(storage.site_mappings.len(), 0);
        });
    }

    #[test]
    fn test_delete_site_mapping_not_found() {
        reset_test_state();

        let result = delete_site_mapping("nonexistent-id");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "not_found");
    }

    #[test]
    fn test_load_storage_success() {
        reset_test_state();

        // Create storage with some data
        let storage = AppStorage {
            version: "1.0".to_string(),
            datasets: vec![create_test_dataset("loaded")],
            site_mappings: vec![],
            templates: vec![],
            history: vec![],
            settings: qa_form_filler_core::models::AppSettings::default(),
            sequence_states: std::collections::HashMap::new(),
        };
        let storage_json = serde_json::to_string(&storage).unwrap();

        // Load it
        let result = load_storage(&storage_json);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);

        // Verify data was loaded
        let all = get_all_datasets();
        let datasets: Vec<DataSet> = serde_json::from_str(&all).unwrap();
        assert_eq!(datasets.len(), 1);
        assert_eq!(datasets[0].name, "loaded");
    }

    #[test]
    fn test_load_storage_invalid_json() {
        reset_test_state();

        let result = load_storage("not valid json");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "parse_error");
    }

    #[test]
    fn test_get_storage_json() {
        reset_test_state();

        // Save some data
        let dataset = create_test_dataset("test1");
        let dataset_json = serde_json::to_string(&dataset).unwrap();
        let _ = save_dataset(&dataset_json);

        // Get storage JSON
        let storage_json = get_storage_json();
        let storage: AppStorage = serde_json::from_str(&storage_json).unwrap();

        assert_eq!(storage.version, "1.0");
        assert_eq!(storage.datasets.len(), 1);
        assert_eq!(storage.datasets[0].name, "test1");
    }

    #[test]
    fn test_clear_storage() {
        reset_test_state();

        // Save some data
        let dataset = create_test_dataset("test1");
        let dataset_json = serde_json::to_string(&dataset).unwrap();
        let _ = save_dataset(&dataset_json);

        // Verify data exists
        let all_before = get_all_datasets();
        let datasets_before: Vec<DataSet> = serde_json::from_str(&all_before).unwrap();
        assert_eq!(datasets_before.len(), 1);

        // Clear storage
        clear_storage();

        // Verify data is gone
        let all_after = get_all_datasets();
        let datasets_after: Vec<DataSet> = serde_json::from_str(&all_after).unwrap();
        assert_eq!(datasets_after.len(), 0);
    }

    #[test]
    fn test_dataset_operation_result_success_with_id() {
        let result = DatasetOperationResult::success_with_id("test-id".to_string());
        assert!(result.success);
        assert!(result.error_type.is_none());
        assert!(result.message.is_none());
        assert_eq!(result.dataset_id, Some("test-id".to_string()));
    }

    #[test]
    fn test_dataset_operation_result_error() {
        let result = DatasetOperationResult::error("test_error", "Test message");
        assert!(!result.success);
        assert_eq!(result.error_type, Some("test_error".to_string()));
        assert_eq!(result.message, Some("Test message".to_string()));
        assert!(result.dataset_id.is_none());
    }

    #[test]
    fn test_fill_data_serialization() {
        let dataset = create_test_dataset("test1");
        let mapping =
            create_test_site_mapping("dataset-test1", &["field-test1-email"]);
        let fill_field = FillFieldData {
            field_value_id: "field-test1-email".to_string(),
            field_label: "Email".to_string(),
            value: FieldValueType::Static {
                value: "test@example.com".to_string(),
            },
            selector: FieldSelector::Css {
                value: "#email".to_string(),
            },
        };

        let fill_data = FillData {
            dataset,
            site_mapping: mapping,
            field_mappings: vec![fill_field],
        };

        // Test serialization roundtrip
        let json = serde_json::to_string(&fill_data).unwrap();
        let deserialized: FillData = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.dataset.id, "dataset-test1");
        assert_eq!(deserialized.field_mappings.len(), 1);
        assert_eq!(deserialized.field_mappings[0].field_label, "Email");
    }

    #[test]
    fn test_crud_multiple_datasets() {
        reset_test_state();

        // Create multiple datasets
        for i in 1..=5 {
            let dataset = create_test_dataset(&format!("test{}", i));
            let dataset_json = serde_json::to_string(&dataset).unwrap();
            let result = save_dataset(&dataset_json);
            let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
            assert_eq!(parsed["success"], true);
        }

        // Verify all saved
        let all = get_all_datasets();
        let datasets: Vec<DataSet> = serde_json::from_str(&all).unwrap();
        assert_eq!(datasets.len(), 5);

        // Delete some
        let _ = delete_dataset("dataset-test2");
        let _ = delete_dataset("dataset-test4");

        // Verify remaining
        let all_after = get_all_datasets();
        let datasets_after: Vec<DataSet> = serde_json::from_str(&all_after).unwrap();
        assert_eq!(datasets_after.len(), 3);

        // Verify correct ones remain
        let ids: Vec<&str> = datasets_after.iter().map(|d| d.id.as_str()).collect();
        assert!(ids.contains(&"dataset-test1"));
        assert!(!ids.contains(&"dataset-test2"));
        assert!(ids.contains(&"dataset-test3"));
        assert!(!ids.contains(&"dataset-test4"));
        assert!(ids.contains(&"dataset-test5"));
    }

    // =========================================================================
    // Task 11.4 Tests - Sequence State Management
    // =========================================================================

    #[test]
    fn test_update_sequence_states() {
        reset_test_state();

        let updates = vec![
            SequenceUpdate {
                field_id: "field-1".to_string(),
                new_value: 5,
            },
            SequenceUpdate {
                field_id: "field-2".to_string(),
                new_value: 10,
            },
        ];
        let updates_json = serde_json::to_string(&updates).unwrap();

        let result = update_sequence_states(&updates_json);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);

        // Verify states were updated
        let state1 = get_sequence_state("field-1");
        let parsed1: serde_json::Value = serde_json::from_str(&state1).unwrap();
        assert_eq!(parsed1["value"], 5);

        let state2 = get_sequence_state("field-2");
        let parsed2: serde_json::Value = serde_json::from_str(&state2).unwrap();
        assert_eq!(parsed2["value"], 10);
    }

    #[test]
    fn test_update_sequence_states_invalid_json() {
        reset_test_state();

        let result = update_sequence_states("not valid json");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "parse_error");
    }

    #[test]
    fn test_reset_sequence() {
        reset_test_state();

        // Set initial value
        let updates = vec![SequenceUpdate {
            field_id: "field-1".to_string(),
            new_value: 100,
        }];
        let _ = update_sequence_states(&serde_json::to_string(&updates).unwrap());

        // Reset to start value
        let result = reset_sequence("field-1", 1);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);

        // Verify reset
        let state = get_sequence_state("field-1");
        let state_parsed: serde_json::Value = serde_json::from_str(&state).unwrap();
        assert_eq!(state_parsed["value"], 1);
    }

    #[test]
    fn test_get_sequence_state_not_found() {
        reset_test_state();

        let state = get_sequence_state("nonexistent");
        let parsed: serde_json::Value = serde_json::from_str(&state).unwrap();

        assert!(parsed["value"].is_null());
    }

    #[test]
    fn test_get_all_sequence_states() {
        reset_test_state();

        let updates = vec![
            SequenceUpdate {
                field_id: "field-1".to_string(),
                new_value: 5,
            },
            SequenceUpdate {
                field_id: "field-2".to_string(),
                new_value: 10,
            },
        ];
        let _ = update_sequence_states(&serde_json::to_string(&updates).unwrap());

        let all = get_all_sequence_states();
        let parsed: std::collections::HashMap<String, i64> = serde_json::from_str(&all).unwrap();

        assert_eq!(parsed.get("field-1"), Some(&5));
        assert_eq!(parsed.get("field-2"), Some(&10));
    }

    #[test]
    fn test_persist_sequence_states() {
        reset_test_state();

        let result = persist_sequence_states();
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);
    }

    #[test]
    fn test_sequence_states_in_storage() {
        reset_test_state();

        // Add some sequence states
        let updates = vec![SequenceUpdate {
            field_id: "field-1".to_string(),
            new_value: 42,
        }];
        let _ = update_sequence_states(&serde_json::to_string(&updates).unwrap());

        // Get storage JSON and verify sequence states are included
        let storage_json = get_storage_json();
        let storage: AppStorage = serde_json::from_str(&storage_json).unwrap();

        assert_eq!(storage.sequence_states.get("field-1"), Some(&42));
    }

    // =========================================================================
    // Task 11.5 Tests - History Management
    // =========================================================================

    fn create_test_history_entry(id: &str) -> FillHistory {
        FillHistory {
            id: id.to_string(),
            url: "https://example.com/form".to_string(),
            dataset_id: "dataset-1".to_string(),
            dataset_name: "Test Dataset".to_string(),
            filled_values: vec![],
            success_count: 1,
            skip_count: 0,
            executed_at: "2025-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn test_add_history_entry() {
        reset_test_state();

        let entry = create_test_history_entry("history-1");
        let entry_json = serde_json::to_string(&entry).unwrap();

        let result = add_history_entry(&entry_json);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);
        assert_eq!(get_history_count(), 1);
    }

    #[test]
    fn test_add_history_entry_invalid_json() {
        reset_test_state();

        let result = add_history_entry("not valid json");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "parse_error");
    }

    #[test]
    fn test_add_history_enforces_limit() {
        reset_test_state();

        // Set a low limit
        APP_STORAGE.with(|storage| {
            storage.borrow_mut().settings.history_max_count = 3;
        });

        // Add 5 entries
        for i in 1..=5 {
            let entry = create_test_history_entry(&format!("history-{}", i));
            let entry_json = serde_json::to_string(&entry).unwrap();
            let _ = add_history_entry(&entry_json);
        }

        // Should only have 3 entries (newest)
        assert_eq!(get_history_count(), 3);

        // Verify oldest entries were removed
        let history = get_history(10, 0);
        let entries: Vec<FillHistory> = serde_json::from_str(&history).unwrap();
        let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();

        assert!(!ids.contains(&"history-1"));
        assert!(!ids.contains(&"history-2"));
        assert!(ids.contains(&"history-3"));
        assert!(ids.contains(&"history-4"));
        assert!(ids.contains(&"history-5"));
    }

    #[test]
    fn test_get_history_pagination() {
        reset_test_state();

        // Add 10 entries
        for i in 1..=10 {
            let entry = create_test_history_entry(&format!("history-{}", i));
            let entry_json = serde_json::to_string(&entry).unwrap();
            let _ = add_history_entry(&entry_json);
        }

        // Get first page (newest first)
        let page1 = get_history(3, 0);
        let entries1: Vec<FillHistory> = serde_json::from_str(&page1).unwrap();
        assert_eq!(entries1.len(), 3);
        assert_eq!(entries1[0].id, "history-10"); // Newest first
        assert_eq!(entries1[1].id, "history-9");
        assert_eq!(entries1[2].id, "history-8");

        // Get second page
        let page2 = get_history(3, 3);
        let entries2: Vec<FillHistory> = serde_json::from_str(&page2).unwrap();
        assert_eq!(entries2.len(), 3);
        assert_eq!(entries2[0].id, "history-7");
        assert_eq!(entries2[1].id, "history-6");
        assert_eq!(entries2[2].id, "history-5");
    }

    #[test]
    fn test_get_history_count() {
        reset_test_state();

        assert_eq!(get_history_count(), 0);

        for i in 1..=5 {
            let entry = create_test_history_entry(&format!("history-{}", i));
            let entry_json = serde_json::to_string(&entry).unwrap();
            let _ = add_history_entry(&entry_json);
        }

        assert_eq!(get_history_count(), 5);
    }

    #[test]
    fn test_clear_history() {
        reset_test_state();

        // Add some entries
        for i in 1..=3 {
            let entry = create_test_history_entry(&format!("history-{}", i));
            let entry_json = serde_json::to_string(&entry).unwrap();
            let _ = add_history_entry(&entry_json);
        }

        assert_eq!(get_history_count(), 3);

        // Clear history
        let result = clear_history();
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);
        assert_eq!(get_history_count(), 0);
    }

    #[test]
    fn test_delete_history_entry() {
        reset_test_state();

        // Add entries
        for i in 1..=3 {
            let entry = create_test_history_entry(&format!("history-{}", i));
            let entry_json = serde_json::to_string(&entry).unwrap();
            let _ = add_history_entry(&entry_json);
        }

        assert_eq!(get_history_count(), 3);

        // Delete one
        let result = delete_history_entry("history-2");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);
        assert_eq!(get_history_count(), 2);

        // Verify it's gone
        let history = get_history(10, 0);
        let entries: Vec<FillHistory> = serde_json::from_str(&history).unwrap();
        let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
        assert!(!ids.contains(&"history-2"));
    }

    #[test]
    fn test_delete_history_entry_not_found() {
        reset_test_state();

        let result = delete_history_entry("nonexistent");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "not_found");
    }

    #[test]
    fn test_get_history_entry() {
        reset_test_state();

        let entry = create_test_history_entry("history-1");
        let entry_json = serde_json::to_string(&entry).unwrap();
        let _ = add_history_entry(&entry_json);

        let result = get_history_entry("history-1");
        let retrieved: FillHistory = serde_json::from_str(&result).unwrap();

        assert_eq!(retrieved.id, "history-1");
        assert_eq!(retrieved.url, "https://example.com/form");
    }

    #[test]
    fn test_get_history_entry_not_found() {
        reset_test_state();

        let result = get_history_entry("nonexistent");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "not_found");
    }

    // =========================================================================
    // Task 11.6 Tests - Preset Templates
    // =========================================================================

    #[test]
    fn test_get_preset_templates() {
        let templates_json = get_preset_templates();
        let templates: Vec<DataSet> = serde_json::from_str(&templates_json).unwrap();

        assert_eq!(templates.len(), 3);

        // Verify template names
        let names: Vec<&str> = templates.iter().map(|t| t.name.as_str()).collect();
        assert!(names.contains(&"ユーザー登録フォーム"));
        assert!(names.contains(&"ログインフォーム"));
        assert!(names.contains(&"お問い合わせフォーム"));
    }

    #[test]
    fn test_preset_templates_have_is_template_true() {
        let templates_json = get_preset_templates();
        let templates: Vec<DataSet> = serde_json::from_str(&templates_json).unwrap();

        for template in templates {
            assert!(template.is_template, "Template {} should have is_template=true", template.name);
        }
    }

    #[test]
    fn test_user_registration_template_fields() {
        let templates_json = get_preset_templates();
        let templates: Vec<DataSet> = serde_json::from_str(&templates_json).unwrap();

        let reg_template = templates
            .iter()
            .find(|t| t.id == "preset-user-registration")
            .expect("User registration template not found");

        assert_eq!(reg_template.fields.len(), 6);

        // Verify has email with sequence
        let email_field = reg_template
            .fields
            .iter()
            .find(|f| f.label == "メールアドレス")
            .expect("Email field not found");
        assert!(matches!(email_field.value, FieldValueType::Dynamic { .. }));
    }

    #[test]
    fn test_login_template_fields() {
        let templates_json = get_preset_templates();
        let templates: Vec<DataSet> = serde_json::from_str(&templates_json).unwrap();

        let login_template = templates
            .iter()
            .find(|t| t.id == "preset-login")
            .expect("Login template not found");

        assert_eq!(login_template.fields.len(), 2);

        // Verify has email and password
        let labels: Vec<&str> = login_template.fields.iter().map(|f| f.label.as_str()).collect();
        assert!(labels.contains(&"メールアドレス"));
        assert!(labels.contains(&"パスワード"));
    }

    #[test]
    fn test_contact_template_fields() {
        let templates_json = get_preset_templates();
        let templates: Vec<DataSet> = serde_json::from_str(&templates_json).unwrap();

        let contact_template = templates
            .iter()
            .find(|t| t.id == "preset-contact")
            .expect("Contact template not found");

        assert_eq!(contact_template.fields.len(), 4);

        // Verify has textarea for message
        let message_field = contact_template
            .fields
            .iter()
            .find(|f| f.label == "お問い合わせ内容")
            .expect("Message field not found");
        assert_eq!(message_field.field_type, FieldType::Textarea);
    }

    #[test]
    fn test_initialize_with_presets() {
        reset_test_state();

        assert!(!has_preset_templates());

        let result = initialize_with_presets();
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);
        assert!(has_preset_templates());

        // Verify templates were added
        let templates_json = get_all_templates();
        let templates: Vec<DataSet> = serde_json::from_str(&templates_json).unwrap();
        assert_eq!(templates.len(), 3);
    }

    #[test]
    fn test_initialize_with_presets_only_once() {
        reset_test_state();

        // First initialization
        let _ = initialize_with_presets();
        assert!(has_preset_templates());

        // Manually add a custom template
        APP_STORAGE.with(|storage| {
            let mut storage = storage.borrow_mut();
            storage.templates.push(DataSet::new("Custom".to_string()));
        });

        // Second initialization should not overwrite
        let _ = initialize_with_presets();

        let templates_json = get_all_templates();
        let templates: Vec<DataSet> = serde_json::from_str(&templates_json).unwrap();
        // Should still have 4 templates (3 presets + 1 custom)
        assert_eq!(templates.len(), 4);
    }

    #[test]
    fn test_has_preset_templates() {
        reset_test_state();

        assert!(!has_preset_templates());

        let _ = initialize_with_presets();

        assert!(has_preset_templates());
    }

    #[test]
    fn test_get_all_templates_empty() {
        reset_test_state();

        let templates_json = get_all_templates();
        let templates: Vec<DataSet> = serde_json::from_str(&templates_json).unwrap();

        assert!(templates.is_empty());
    }

    #[test]
    fn test_preset_templates_have_tags() {
        let templates_json = get_preset_templates();
        let templates: Vec<DataSet> = serde_json::from_str(&templates_json).unwrap();

        for template in templates {
            assert!(template.tags.contains(&"プリセット".to_string()),
                "Template {} should have 'プリセット' tag", template.name);
        }
    }

    // =========================================================================
    // Task 11.7 Tests - Migration Functions
    // =========================================================================

    #[test]
    fn test_get_schema_version() {
        let version = get_schema_version();
        assert!(!version.is_empty());
        assert_eq!(version, "1.0");
    }

    #[test]
    fn test_needs_migration_current_version() {
        assert!(!needs_migration("1.0"));
    }

    #[test]
    fn test_needs_migration_newer_version() {
        assert!(!needs_migration("2.0"));
    }

    #[test]
    fn test_needs_migration_unsupported_version() {
        // 0.5 is older than minimum supported version
        assert!(!needs_migration("0.5"));
    }

    #[test]
    fn test_get_migration_path_current_version() {
        let path = get_migration_path("1.0");
        let parsed: Vec<(String, String)> = serde_json::from_str(&path).unwrap();
        assert!(parsed.is_empty());
    }

    #[test]
    fn test_get_migration_path_newer_version() {
        let path = get_migration_path("2.0");
        let parsed: Vec<(String, String)> = serde_json::from_str(&path).unwrap();
        assert!(parsed.is_empty());
    }

    #[test]
    fn test_migrate_storage_if_needed_current_version() {
        let data = serde_json::json!({
            "version": "1.0",
            "datasets": [],
            "site_mappings": [],
            "templates": [],
            "history": [],
            "settings": {},
            "sequence_states": {}
        });
        let data_json = serde_json::to_string(&data).unwrap();

        let result = migrate_storage_if_needed(&data_json);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);
        assert_eq!(parsed["migrated"], false);
    }

    #[test]
    fn test_migrate_storage_if_needed_invalid_json() {
        let result = migrate_storage_if_needed("not valid json");
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "parse_error");
    }

    #[test]
    fn test_migrate_storage_if_needed_unsupported_version() {
        let data = serde_json::json!({
            "version": "0.5",
            "data": {}
        });
        let data_json = serde_json::to_string(&data).unwrap();

        let result = migrate_storage_if_needed(&data_json);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "unsupported_version");
    }

    #[test]
    fn test_migrate_storage_if_needed_missing_version() {
        let data = serde_json::json!({
            "datasets": []
        });
        let data_json = serde_json::to_string(&data).unwrap();

        let result = migrate_storage_if_needed(&data_json);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error_type"], "data_corrupted");
    }

    #[test]
    fn test_migration_result_success_no_migration() {
        let result = MigrationResult::success_no_migration();
        assert!(result.success);
        assert!(!result.migrated);
        assert!(result.from_version.is_none());
        assert!(result.to_version.is_none());
        assert!(result.data.is_none());
        assert!(result.error_type.is_none());
    }

    #[test]
    fn test_migration_result_success_migrated() {
        let result = MigrationResult::success_migrated(
            "0.9".to_string(),
            "1.0".to_string(),
            r#"{"version":"1.0"}"#.to_string(),
        );
        assert!(result.success);
        assert!(result.migrated);
        assert_eq!(result.from_version, Some("0.9".to_string()));
        assert_eq!(result.to_version, Some("1.0".to_string()));
        assert!(result.data.is_some());
        assert!(result.error_type.is_none());
    }

    #[test]
    fn test_migration_result_error() {
        let result = MigrationResult::error("test_error", "Test message");
        assert!(!result.success);
        assert!(!result.migrated);
        assert!(result.from_version.is_none());
        assert!(result.to_version.is_none());
        assert!(result.data.is_none());
        assert_eq!(result.error_type, Some("test_error".to_string()));
        assert_eq!(result.message, Some("Test message".to_string()));
    }

    #[test]
    fn test_migration_result_from_unsupported_version_error() {
        let err = MigrationError::UnsupportedVersion {
            version: "0.5".to_string(),
        };
        let result = MigrationResult::from_migration_error(&err);

        assert!(!result.success);
        assert_eq!(result.error_type, Some("unsupported_version".to_string()));
        assert!(result.message.as_ref().unwrap().contains("0.5"));
    }

    #[test]
    fn test_migration_result_from_migration_failed_error() {
        let err = MigrationError::MigrationFailed {
            from: "0.9".to_string(),
            to: "1.0".to_string(),
            reason: "test failure".to_string(),
        };
        let result = MigrationResult::from_migration_error(&err);

        assert!(!result.success);
        assert_eq!(result.error_type, Some("migration_failed".to_string()));
        assert!(result.message.as_ref().unwrap().contains("0.9"));
        assert!(result.message.as_ref().unwrap().contains("1.0"));
    }

    #[test]
    fn test_migration_result_from_data_corrupted_error() {
        let err = MigrationError::DataCorrupted {
            reason: "missing field".to_string(),
        };
        let result = MigrationResult::from_migration_error(&err);

        assert!(!result.success);
        assert_eq!(result.error_type, Some("data_corrupted".to_string()));
        assert!(result.message.as_ref().unwrap().contains("missing field"));
    }

    #[test]
    fn test_migrate_storage_preserves_data() {
        // Create complete valid storage data
        let data = serde_json::json!({
            "version": "1.0",
            "datasets": [{
                "id": "test-dataset",
                "name": "Test",
                "description": null,
                "fields": [],
                "tags": [],
                "is_template": false,
                "created_at": "2025-01-01T00:00:00Z",
                "updated_at": "2025-01-01T00:00:00Z"
            }],
            "site_mappings": [],
            "templates": [],
            "history": [],
            "settings": {
                "encryption_enabled": false,
                "auto_detect_fields": true,
                "default_delay_ms": 0,
                "language": "ja",
                "history_max_count": 100,
                "show_hidden_fields": false,
                "onboarding_completed": false
            },
            "sequence_states": {}
        });
        let data_json = serde_json::to_string(&data).unwrap();

        let result = migrate_storage_if_needed(&data_json);
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["success"], true);
        assert_eq!(parsed["migrated"], false);
    }

    #[test]
    fn test_migration_result_serialization() {
        let result = MigrationResult::success_migrated(
            "0.9".to_string(),
            "1.0".to_string(),
            r#"{"version":"1.0"}"#.to_string(),
        );

        let json = serde_json::to_string(&result).unwrap();
        let deserialized: MigrationResult = serde_json::from_str(&json).unwrap();

        assert_eq!(result.success, deserialized.success);
        assert_eq!(result.migrated, deserialized.migrated);
        assert_eq!(result.from_version, deserialized.from_version);
        assert_eq!(result.to_version, deserialized.to_version);
    }
}
