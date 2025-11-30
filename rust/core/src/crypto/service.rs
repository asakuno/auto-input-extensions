//! Crypto Service - Main interface for cryptographic operations
//!
//! This module provides a unified interface for:
//! - Encrypting and decrypting data with a master password
//! - Managing authentication state and lockouts
//! - Password reset functionality

use super::{
    decrypt, derive_key, encrypt, hash_password, verify_password, AuthError, CryptoError,
    EncryptedData, LockoutManager,
};

/// Result of a password reset operation
#[derive(Debug, Clone)]
pub struct ResetResult {
    /// Whether the reset was successful
    pub success: bool,
    /// Warning message (if any)
    pub warning: Option<String>,
}

/// Main cryptographic service
///
/// Manages encryption/decryption with master password authentication,
/// including lockout handling and password reset.
#[derive(Debug)]
pub struct CryptoService {
    /// Current encryption key (derived from master password)
    key: Option<Vec<u8>>,
    /// Salt used for key derivation
    salt: Option<Vec<u8>>,
    /// Master password hash for verification
    password_hash: Option<String>,
    /// Lockout manager for failed attempts
    lockout: LockoutManager,
    /// Whether encryption is enabled
    encryption_enabled: bool,
}

impl Default for CryptoService {
    fn default() -> Self {
        Self::new()
    }
}

impl CryptoService {
    /// Create a new CryptoService instance
    pub fn new() -> Self {
        Self {
            key: None,
            salt: None,
            password_hash: None,
            lockout: LockoutManager::new(),
            encryption_enabled: false,
        }
    }

    /// Create a CryptoService with encryption disabled
    pub fn new_disabled() -> Self {
        Self {
            key: None,
            salt: None,
            password_hash: None,
            lockout: LockoutManager::new(),
            encryption_enabled: false,
        }
    }

    /// Initialize encryption with a new master password
    ///
    /// This sets up encryption for the first time or when changing password.
    ///
    /// # Arguments
    /// * `password` - The master password to use
    ///
    /// # Returns
    /// * `Ok((hash, salt))` - The password hash and salt to store
    pub fn setup_encryption(
        &mut self,
        password: &str,
    ) -> Result<(String, Vec<u8>), CryptoError> {
        // Generate new salt and derive key
        let (key, salt) = super::derive_key_with_new_salt(password)?;

        // Hash password for verification
        let password_hash = hash_password(password)?;

        // Store in service
        self.key = Some(key);
        self.salt = Some(salt.clone());
        self.password_hash = Some(password_hash.clone());
        self.encryption_enabled = true;
        self.lockout.reset();

        Ok((password_hash, salt))
    }

    /// Load encryption state from stored values
    ///
    /// Used when restoring state from storage.
    ///
    /// # Arguments
    /// * `password_hash` - The stored password hash
    /// * `salt` - The stored salt for key derivation
    pub fn load_encryption_state(&mut self, password_hash: String, salt: Vec<u8>) {
        self.password_hash = Some(password_hash);
        self.salt = Some(salt);
        self.encryption_enabled = true;
        // Key is not loaded until unlock
        self.key = None;
    }

    /// Check if encryption is enabled
    pub fn is_encryption_enabled(&self) -> bool {
        self.encryption_enabled
    }

    /// Check if the service is unlocked (has valid key)
    pub fn is_unlocked(&self) -> bool {
        self.key.is_some()
    }

    /// Check if currently locked out due to failed attempts
    pub fn is_locked_out(&self) -> bool {
        self.lockout.is_locked_out()
    }

    /// Get remaining lockout seconds
    pub fn get_lockout_remaining_seconds(&self) -> u64 {
        self.lockout.get_remaining_lockout_seconds()
    }

    /// Get remaining authentication attempts before lockout
    pub fn get_remaining_attempts(&self) -> u32 {
        self.lockout.get_remaining_attempts()
    }

    /// Unlock with master password
    ///
    /// # Arguments
    /// * `password` - The master password
    ///
    /// # Returns
    /// * `Ok(())` - If password is correct
    /// * `Err(AuthError)` - If password is wrong or locked out
    pub fn unlock(&mut self, password: &str) -> Result<(), AuthError> {
        // Check if expired and reset if needed
        self.lockout.check_and_reset_expired();

        // Check lockout status
        if self.lockout.is_locked_out() {
            return Err(AuthError::LockedOut {
                remaining_seconds: self.lockout.get_remaining_lockout_seconds(),
            });
        }

        // Check if encryption is set up
        let password_hash = match &self.password_hash {
            Some(h) => h.clone(),
            None => {
                // No password set, record failure
                self.lockout.record_failure();
                return Err(AuthError::InvalidPassword);
            }
        };

        let salt = match &self.salt {
            Some(s) => s.clone(),
            None => {
                self.lockout.record_failure();
                return Err(AuthError::InvalidPassword);
            }
        };

        // Verify password
        if !verify_password(password, &password_hash) {
            let locked = self.lockout.record_failure();
            if locked {
                return Err(AuthError::LockedOut {
                    remaining_seconds: self.lockout.get_remaining_lockout_seconds(),
                });
            }
            return Err(AuthError::InvalidPassword);
        }

        // Password correct, derive key
        let key = derive_key(password, &salt).map_err(|_| AuthError::InvalidPassword)?;

        self.key = Some(key);
        self.lockout.record_success();

        Ok(())
    }

    /// Lock the service (clear encryption key from memory)
    pub fn lock(&mut self) {
        // Securely clear the key
        if let Some(ref mut key) = self.key {
            // Zero out the key before dropping
            for byte in key.iter_mut() {
                *byte = 0;
            }
        }
        self.key = None;
    }

    /// Encrypt data
    ///
    /// # Arguments
    /// * `plaintext` - Data to encrypt
    ///
    /// # Returns
    /// * `Ok(EncryptedData)` - If encryption succeeds
    /// * `Err(CryptoError)` - If not unlocked or encryption fails
    pub fn encrypt(&self, plaintext: &[u8]) -> Result<EncryptedData, CryptoError> {
        if !self.encryption_enabled {
            return Err(CryptoError::EncryptionFailed(
                "Encryption not enabled".to_string(),
            ));
        }

        let key = self
            .key
            .as_ref()
            .ok_or_else(|| CryptoError::EncryptionFailed("Not unlocked".to_string()))?;

        encrypt(plaintext, key)
    }

    /// Decrypt data
    ///
    /// # Arguments
    /// * `encrypted` - Data to decrypt
    ///
    /// # Returns
    /// * `Ok(Vec<u8>)` - If decryption succeeds
    /// * `Err(CryptoError)` - If not unlocked or decryption fails
    pub fn decrypt(&self, encrypted: &EncryptedData) -> Result<Vec<u8>, CryptoError> {
        if !self.encryption_enabled {
            return Err(CryptoError::DecryptionFailed(
                "Encryption not enabled".to_string(),
            ));
        }

        let key = self
            .key
            .as_ref()
            .ok_or_else(|| CryptoError::DecryptionFailed("Not unlocked".to_string()))?;

        decrypt(encrypted, key)
    }

    /// Change master password
    ///
    /// Requires current password verification first.
    ///
    /// # Arguments
    /// * `current_password` - Current master password for verification
    /// * `new_password` - New master password
    ///
    /// # Returns
    /// * `Ok((hash, salt))` - New password hash and salt to store
    pub fn change_password(
        &mut self,
        current_password: &str,
        new_password: &str,
    ) -> Result<(String, Vec<u8>), AuthError> {
        // Verify current password
        let password_hash = match &self.password_hash {
            Some(h) => h.clone(),
            None => return Err(AuthError::InvalidPassword),
        };

        if !verify_password(current_password, &password_hash) {
            return Err(AuthError::InvalidPassword);
        }

        // Set up new password
        let result = self
            .setup_encryption(new_password)
            .map_err(|_| AuthError::InvalidPassword)?;

        Ok(result)
    }

    /// Reset password (deletes all data)
    ///
    /// This is a destructive operation that clears all encryption state.
    /// Used when user forgets their password.
    ///
    /// # Returns
    /// * `ResetResult` - Result of the reset operation
    pub fn reset_password(&mut self) -> ResetResult {
        // Clear encryption key securely
        self.lock();

        // Clear all encryption state
        self.salt = None;
        self.password_hash = None;
        self.encryption_enabled = false;

        // Reset lockout
        self.lockout.reset();

        ResetResult {
            success: true,
            warning: Some(
                "All encrypted data has been deleted. You will need to recreate your data."
                    .to_string(),
            ),
        }
    }

    /// Get the warning message for password reset
    ///
    /// This provides the i18n key for the warning message.
    pub fn get_reset_warning_key() -> &'static str {
        "error.auth.reset_warning"
    }

    /// Check if data can be encrypted/decrypted
    pub fn can_process_data(&self) -> bool {
        self.encryption_enabled && self.key.is_some()
    }

    /// Get current salt (for storing alongside encrypted data)
    pub fn get_salt(&self) -> Option<&[u8]> {
        self.salt.as_deref()
    }

    /// Get password hash (for storing in settings)
    pub fn get_password_hash(&self) -> Option<&str> {
        self.password_hash.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crypto_service_new() {
        let service = CryptoService::new();

        assert!(!service.is_encryption_enabled());
        assert!(!service.is_unlocked());
        assert!(!service.is_locked_out());
    }

    #[test]
    fn test_crypto_service_default() {
        let service = CryptoService::default();

        assert!(!service.is_encryption_enabled());
        assert!(!service.is_unlocked());
    }

    #[test]
    fn test_setup_encryption() {
        let mut service = CryptoService::new();
        let password = "test_password";

        let result = service.setup_encryption(password);
        assert!(result.is_ok());

        let (hash, salt) = result.unwrap();
        assert!(!hash.is_empty());
        assert_eq!(salt.len(), 32);

        assert!(service.is_encryption_enabled());
        assert!(service.is_unlocked());
    }

    #[test]
    fn test_lock_unlock_cycle() {
        let mut service = CryptoService::new();
        let password = "test_password";

        // Setup encryption
        service.setup_encryption(password).unwrap();
        assert!(service.is_unlocked());

        // Lock
        service.lock();
        assert!(!service.is_unlocked());
        assert!(service.is_encryption_enabled());

        // Unlock with correct password
        let result = service.unlock(password);
        assert!(result.is_ok());
        assert!(service.is_unlocked());
    }

    #[test]
    fn test_unlock_wrong_password() {
        let mut service = CryptoService::new();
        let password = "correct_password";

        service.setup_encryption(password).unwrap();
        service.lock();

        let result = service.unlock("wrong_password");
        assert!(matches!(result, Err(AuthError::InvalidPassword)));
        assert!(!service.is_unlocked());
    }

    #[test]
    fn test_lockout_after_failures() {
        let mut service = CryptoService::new();
        let password = "correct_password";

        service.setup_encryption(password).unwrap();
        service.lock();

        // Try wrong password 3 times
        for _ in 0..2 {
            let result = service.unlock("wrong");
            assert!(matches!(result, Err(AuthError::InvalidPassword)));
        }

        // Third attempt should trigger lockout
        let result = service.unlock("wrong");
        assert!(matches!(result, Err(AuthError::LockedOut { .. })));

        // Now even correct password should fail
        let result = service.unlock(password);
        assert!(matches!(result, Err(AuthError::LockedOut { .. })));
    }

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let mut service = CryptoService::new();
        let password = "test_password";

        service.setup_encryption(password).unwrap();

        let plaintext = b"Hello, encrypted world!";

        let encrypted = service.encrypt(plaintext).unwrap();
        let decrypted = service.decrypt(&encrypted).unwrap();

        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_encrypt_when_locked() {
        let mut service = CryptoService::new();
        let password = "test_password";

        service.setup_encryption(password).unwrap();
        service.lock();

        let result = service.encrypt(b"test");
        assert!(matches!(result, Err(CryptoError::EncryptionFailed(_))));
    }

    #[test]
    fn test_decrypt_when_locked() {
        let mut service = CryptoService::new();
        let password = "test_password";

        service.setup_encryption(password).unwrap();

        let encrypted = service.encrypt(b"test").unwrap();
        service.lock();

        let result = service.decrypt(&encrypted);
        assert!(matches!(result, Err(CryptoError::DecryptionFailed(_))));
    }

    #[test]
    fn test_change_password() {
        let mut service = CryptoService::new();
        let old_password = "old_password";
        let new_password = "new_password";

        service.setup_encryption(old_password).unwrap();

        // Change password
        let result = service.change_password(old_password, new_password);
        assert!(result.is_ok());

        // Lock and try to unlock with new password
        service.lock();
        assert!(service.unlock(new_password).is_ok());

        // Old password should not work
        service.lock();
        assert!(service.unlock(old_password).is_err());
    }

    #[test]
    fn test_change_password_wrong_current() {
        let mut service = CryptoService::new();
        let password = "correct_password";

        service.setup_encryption(password).unwrap();

        let result = service.change_password("wrong_password", "new_password");
        assert!(matches!(result, Err(AuthError::InvalidPassword)));
    }

    #[test]
    fn test_reset_password() {
        let mut service = CryptoService::new();
        let password = "test_password";

        service.setup_encryption(password).unwrap();
        assert!(service.is_encryption_enabled());

        // Reset
        let result = service.reset_password();
        assert!(result.success);
        assert!(result.warning.is_some());

        // Should be cleared
        assert!(!service.is_encryption_enabled());
        assert!(!service.is_unlocked());
        assert!(service.get_salt().is_none());
        assert!(service.get_password_hash().is_none());
    }

    #[test]
    fn test_reset_clears_lockout() {
        let mut service = CryptoService::new();
        let password = "test_password";

        service.setup_encryption(password).unwrap();
        service.lock();

        // Trigger lockout
        for _ in 0..3 {
            let _ = service.unlock("wrong");
        }
        assert!(service.is_locked_out());

        // Reset should clear lockout
        service.reset_password();
        assert!(!service.is_locked_out());
    }

    #[test]
    fn test_load_encryption_state() {
        let mut service1 = CryptoService::new();
        let password = "test_password";

        let (hash, salt) = service1.setup_encryption(password).unwrap();

        // Create new service and load state
        let mut service2 = CryptoService::new();
        service2.load_encryption_state(hash.clone(), salt.clone());

        assert!(service2.is_encryption_enabled());
        assert!(!service2.is_unlocked()); // Not unlocked until password is provided

        // Unlock with password
        assert!(service2.unlock(password).is_ok());
        assert!(service2.is_unlocked());
    }

    #[test]
    fn test_can_process_data() {
        let mut service = CryptoService::new();

        assert!(!service.can_process_data());

        service.setup_encryption("password").unwrap();
        assert!(service.can_process_data());

        service.lock();
        assert!(!service.can_process_data());
    }

    #[test]
    fn test_get_reset_warning_key() {
        let key = CryptoService::get_reset_warning_key();
        assert_eq!(key, "error.auth.reset_warning");
    }

    #[test]
    fn test_new_disabled() {
        let service = CryptoService::new_disabled();

        assert!(!service.is_encryption_enabled());
        assert!(!service.is_unlocked());
    }

    #[test]
    fn test_get_remaining_attempts() {
        let mut service = CryptoService::new();
        service.setup_encryption("password").unwrap();
        service.lock();

        assert_eq!(service.get_remaining_attempts(), 3);

        let _ = service.unlock("wrong");
        assert_eq!(service.get_remaining_attempts(), 2);
    }

    #[test]
    fn test_encrypt_without_encryption_enabled() {
        let service = CryptoService::new();

        let result = service.encrypt(b"test");
        assert!(matches!(result, Err(CryptoError::EncryptionFailed(_))));
    }

    #[test]
    fn test_decrypt_without_encryption_enabled() {
        let service = CryptoService::new();

        let encrypted = EncryptedData {
            ciphertext: vec![1, 2, 3],
            nonce: vec![0u8; 12],
            salt: vec![0u8; 32],
        };

        let result = service.decrypt(&encrypted);
        assert!(matches!(result, Err(CryptoError::DecryptionFailed(_))));
    }

    #[test]
    fn test_unlock_no_password_set() {
        let mut service = CryptoService::new();

        let result = service.unlock("any_password");
        assert!(matches!(result, Err(AuthError::InvalidPassword)));
    }

    #[test]
    fn test_data_roundtrip_after_relock() {
        let mut service = CryptoService::new();
        let password = "test_password";

        service.setup_encryption(password).unwrap();

        let plaintext = b"Sensitive data";
        let encrypted = service.encrypt(plaintext).unwrap();

        // Lock and unlock
        service.lock();
        service.unlock(password).unwrap();

        // Should still decrypt
        let decrypted = service.decrypt(&encrypted).unwrap();
        assert_eq!(decrypted, plaintext);
    }
}
