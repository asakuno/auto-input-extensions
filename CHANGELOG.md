# Changelog

All notable changes to QA Form Filler will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.0] - 2025

### Added

#### Core Features
- **Dataset Management**: Create, edit, delete, and duplicate test data sets
- **Field Management**: Add fields with labels, values, and field types (text, email, password, number, tel, date, select, radio, checkbox, textarea)
- **Tagging**: Organize datasets with tags and filter by tags
- **Sorting**: Sort datasets by name, created date, or updated date

#### Form Detection
- **Automatic Detection**: Detect input, select, and textarea elements on any web page
- **Smart Classification**: Classify field types based on name, id, type, and autocomplete attributes
- **Re-detection**: Manually re-scan the page for dynamically added form elements
- **Hidden Field Support**: Option to show/hide hidden fields

#### Field Mapping
- **Visual Mapping**: Map detected form fields to dataset fields
- **Auto-suggestions**: Automatic mapping suggestions based on field similarity
- **URL-based Storage**: Save mappings per URL/domain for automatic loading on revisit
- **Selector Types**: Support for CSS selector, XPath, and attribute-based selectors

#### Form Filling
- **Bulk Fill**: Fill all mapped fields with one click
- **Framework Support**: Compatible with React, Vue, Angular (proper event dispatching)
- **Progress Display**: Show fill progress and results
- **Delay Option**: Configurable delay between field inputs

#### Dynamic Value Generation
- **Sequence**: Auto-incrementing values with prefix/suffix (e.g., test+1@example.com)
- **Random String**: Configurable length and character sets
- **Random Number**: Min/max range
- **Timestamp**: Customizable date/time format
- **UUID**: Generate UUID v4 values

#### Import/Export
- **JSON Format**: Full data export including dynamic rules
- **CSV Format**: Table format with dynamic rule notation
- **Sensitive Data**: Option to mask password fields on export
- **Duplicate Handling**: Choose to overwrite, skip, or rename on import

#### Security
- **AES-256-GCM Encryption**: Optional encryption for stored data
- **Master Password**: Password protection with Argon2id hashing
- **Lockout**: 5-minute lockout after 3 failed password attempts
- **Password Reset**: Option to reset with data deletion

#### User Interface
- **Popup UI**: Clean interface with dataset list, field detection, and fill controls
- **Settings Panel**: Configure encryption, language, delays, and more
- **Onboarding**: First-launch guide for new users
- **Keyboard Shortcuts**: Ctrl+Shift+F (fill), Ctrl+Shift+M (mapping)

#### Internationalization
- **Japanese**: Full Japanese language support
- **English**: Full English language support
- **Runtime Switch**: Change language without restart

#### Templates
- **Preset Templates**: User registration, login, and contact form templates
- **Custom Templates**: Save any dataset as a template
- **Template Creation**: Create new datasets from templates

#### History
- **Fill History**: Record of all form fill operations
- **Re-fill**: Repeat a previous fill operation
- **Auto-cleanup**: Automatic deletion of old history entries (configurable limit)

### Technical

- Rust/WebAssembly core for high performance and security
- Chrome Extension Manifest V3 compliant
- Local-only storage (no external data transmission)
- Modular WASM architecture (popup, content, worker)

### Performance

- Extension startup: < 200ms
- Field detection: < 500ms
- 100 field fill: < 1 second

---

## [Unreleased]

### Planned for Future Releases
- Cloud sync (Phase 2)
- Team sharing (Phase 2)
- Additional browser support
