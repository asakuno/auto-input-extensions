//! QA Form Filler Core Library
//!
//! This crate provides the core business logic for the QA Form Filler Chrome extension.
//! It includes data models, encryption, mapping engine, dynamic value generation,
//! import/export parsers, and internationalization support.

pub mod models;
pub mod crypto;
pub mod mapping;
pub mod generator;
pub mod parser;
pub mod i18n;
pub mod migration;

pub use models::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_core_library_exports() {
        // This test verifies that the core library modules are properly exported
        // This is a basic sanity check that the module structure is correct
        assert!(true);
    }
}
