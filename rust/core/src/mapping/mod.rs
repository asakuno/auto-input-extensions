//! Mapping engine for field matching
//!
//! This module provides:
//! - Auto-mapping suggestions between detected form fields and dataset fields
//! - URL pattern matching for site mappings
//! - Selector query generation for DOM element lookup

mod matcher;

pub use matcher::MappingService;
