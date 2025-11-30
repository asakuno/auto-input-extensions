#!/usr/bin/env node
/**
 * Package Script for QA Form Filler
 *
 * Creates a Chrome Web Store ready .zip package
 *
 * Usage:
 *   node scripts/package.js
 */

const fs = require('fs');
const path = require('path');
const archiver = require('archiver');

const PROJECT_DIR = path.join(__dirname, '..');
const EXTENSION_DIR = path.join(PROJECT_DIR, 'extension');
const DIST_DIR = path.join(PROJECT_DIR, 'dist');

// Required files for validation
const REQUIRED_FILES = [
  'manifest.json',
  'popup/popup.html',
  'popup/popup.js',
  'popup/popup.css',
  'background/service-worker.js',
  'content/content.js',
  'wasm/popup_wasm.js',
  'wasm/popup_wasm_bg.wasm',
  'wasm/content_wasm.js',
  'wasm/content_wasm_bg.wasm',
  'wasm/worker_wasm.js',
  'wasm/worker_wasm_bg.wasm',
  'icons/icon16.png',
  'icons/icon32.png',
  'icons/icon48.png',
  'icons/icon128.png',
  '_locales/ja/messages.json',
  '_locales/en/messages.json'
];

// Files/patterns to exclude from package
const EXCLUDE_PATTERNS = [
  '.DS_Store',
  '*.map',
  '*.test.js',
  '*.spec.js',
  '.git',
  '.gitignore',
  'icon.svg'
];

async function main() {
  console.log('========================================');
  console.log('QA Form Filler - Package Script');
  console.log('========================================');

  // Read version from manifest
  const manifestPath = path.join(EXTENSION_DIR, 'manifest.json');
  const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
  const version = manifest.version;
  console.log(`Version: ${version}`);

  // Validate manifest version
  if (manifest.manifest_version !== 3) {
    console.error(`ERROR: Expected Manifest V3, got V${manifest.manifest_version}`);
    process.exit(1);
  }
  console.log('Manifest V3 confirmed.');

  // Create dist directory
  if (!fs.existsSync(DIST_DIR)) {
    fs.mkdirSync(DIST_DIR, { recursive: true });
  }

  // Verify required files
  console.log('\nVerifying required files...');
  const missingFiles = [];
  for (const file of REQUIRED_FILES) {
    const filePath = path.join(EXTENSION_DIR, file);
    if (!fs.existsSync(filePath)) {
      missingFiles.push(file);
    }
  }

  if (missingFiles.length > 0) {
    console.error('ERROR: Missing required files:');
    for (const file of missingFiles) {
      console.error(`  - ${file}`);
    }
    process.exit(1);
  }
  console.log('All required files present.');

  // Calculate WASM sizes
  console.log('\nWASM file sizes:');
  let totalWasmSize = 0;
  const wasmFiles = ['popup_wasm_bg.wasm', 'content_wasm_bg.wasm', 'worker_wasm_bg.wasm'];
  for (const file of wasmFiles) {
    const wasmPath = path.join(EXTENSION_DIR, 'wasm', file);
    if (fs.existsSync(wasmPath)) {
      const stats = fs.statSync(wasmPath);
      const sizeKB = Math.round(stats.size / 1024);
      console.log(`  ${file}: ${sizeKB}KB`);
      totalWasmSize += stats.size;
    }
  }
  console.log(`  Total: ${Math.round(totalWasmSize / 1024)}KB`);

  // Create zip package
  const packageName = `qa-form-filler-v${version}.zip`;
  const packagePath = path.join(DIST_DIR, packageName);

  // Remove existing package
  if (fs.existsSync(packagePath)) {
    fs.unlinkSync(packagePath);
  }

  console.log(`\nCreating package: ${packagePath}`);

  const output = fs.createWriteStream(packagePath);
  const archive = archiver('zip', {
    zlib: { level: 9 } // Maximum compression
  });

  output.on('close', () => {
    const sizeKB = Math.round(archive.pointer() / 1024);
    console.log('\n========================================');
    console.log('Package created successfully!');
    console.log('========================================');
    console.log(`\nPackage: ${packagePath}`);
    console.log(`Size: ${sizeKB}KB`);
    console.log(`\nReady for Chrome Web Store upload!`);
    console.log('\nNext steps:');
    console.log('  1. Go to https://chrome.google.com/webstore/devconsole');
    console.log(`  2. Upload ${packageName}`);
    console.log('  3. Fill in store listing details');
    console.log('  4. Submit for review');
  });

  archive.on('error', (err) => {
    throw err;
  });

  archive.pipe(output);

  // Add files to archive
  const addDirectory = (dir, prefix = '') => {
    const items = fs.readdirSync(dir);
    for (const item of items) {
      const itemPath = path.join(dir, item);
      const archivePath = prefix ? `${prefix}/${item}` : item;

      // Check exclusion patterns
      const shouldExclude = EXCLUDE_PATTERNS.some(pattern => {
        if (pattern.startsWith('*.')) {
          return item.endsWith(pattern.substring(1));
        }
        return item === pattern;
      });

      if (shouldExclude) {
        continue;
      }

      const stats = fs.statSync(itemPath);
      if (stats.isDirectory()) {
        addDirectory(itemPath, archivePath);
      } else {
        archive.file(itemPath, { name: archivePath });
      }
    }
  };

  addDirectory(EXTENSION_DIR);

  archive.finalize();
}

main().catch((err) => {
  console.error('Error:', err.message);
  process.exit(1);
});
