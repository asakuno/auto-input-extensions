#!/usr/bin/env node
/**
 * Icon Generator for QA Form Filler
 *
 * This script generates PNG icons from SVG using the canvas library.
 *
 * Prerequisites:
 *   npm install canvas
 *
 * Usage:
 *   node scripts/generate-icons.js
 *
 * Alternative method (if canvas is not available):
 *   - Use online SVG to PNG converter
 *   - Use ImageMagick: convert -background none -resize 128x128 icon.svg icon128.png
 *   - Use rsvg-convert: rsvg-convert -w 128 -h 128 icon.svg > icon128.png
 */

const fs = require('fs');
const path = require('path');

// Icon sizes required for Chrome extension
const SIZES = [16, 32, 48, 128];

// Paths
const ICONS_DIR = path.join(__dirname, '..', 'extension', 'icons');
const SVG_PATH = path.join(ICONS_DIR, 'icon.svg');

async function generateIcons() {
  try {
    // Try to use canvas library
    const { createCanvas } = require('canvas');

    console.log('Using canvas library to generate PNG icons...');

    for (const size of SIZES) {
      const canvas = createCanvas(size, size);
      const ctx = canvas.getContext('2d');

      // Clear canvas
      ctx.clearRect(0, 0, size, size);

      // Draw a simple placeholder icon
      // Background gradient
      const gradient = ctx.createLinearGradient(0, 0, size, size);
      gradient.addColorStop(0, '#667eea');
      gradient.addColorStop(1, '#764ba2');

      // Rounded rectangle background
      const radius = size * 0.15;
      const padding = size * 0.0625;
      ctx.beginPath();
      ctx.roundRect(padding, padding, size - padding * 2, size - padding * 2, radius);
      ctx.fillStyle = gradient;
      ctx.fill();

      // Form rectangle (white)
      const formX = size * 0.22;
      const formY = size * 0.25;
      const formW = size * 0.56;
      const formH = size * 0.5;
      ctx.beginPath();
      ctx.roundRect(formX, formY, formW, formH, size * 0.03);
      ctx.fillStyle = 'rgba(255, 255, 255, 0.95)';
      ctx.fill();

      // Form fields
      const fieldColors = ['rgba(102, 126, 234, 0.7)', 'rgba(102, 126, 234, 0.5)', 'rgba(102, 126, 234, 0.3)'];
      const fieldWidths = [0.375, 0.4375, 0.3125];
      for (let i = 0; i < 3; i++) {
        const fieldX = size * 0.28;
        const fieldY = formY + size * 0.08 + i * size * 0.125;
        const fieldW = size * fieldWidths[i];
        const fieldH = size * 0.0625;
        ctx.beginPath();
        ctx.roundRect(fieldX, fieldY, fieldW, fieldH, size * 0.015);
        ctx.fillStyle = fieldColors[i];
        ctx.fill();
      }

      // Checkmark circle
      const checkX = size * 0.7;
      const checkY = size * 0.64;
      const checkR = size * 0.125;
      ctx.beginPath();
      ctx.arc(checkX, checkY, checkR, 0, Math.PI * 2);
      ctx.fillStyle = '#10b981';
      ctx.fill();

      // Checkmark
      ctx.strokeStyle = 'white';
      ctx.lineWidth = size * 0.023;
      ctx.lineCap = 'round';
      ctx.lineJoin = 'round';
      ctx.beginPath();
      ctx.moveTo(checkX - checkR * 0.5, checkY);
      ctx.lineTo(checkX - checkR * 0.125, checkY + checkR * 0.375);
      ctx.lineTo(checkX + checkR * 0.5, checkY - checkR * 0.375);
      ctx.stroke();

      // Save as PNG
      const outputPath = path.join(ICONS_DIR, `icon${size}.png`);
      const buffer = canvas.toBuffer('image/png');
      fs.writeFileSync(outputPath, buffer);
      console.log(`  Created: icon${size}.png`);
    }

    console.log('Icon generation complete!');

  } catch (error) {
    if (error.code === 'MODULE_NOT_FOUND') {
      console.log('Canvas library not found. Generating placeholder icons...');
      generatePlaceholderIcons();
    } else {
      console.error('Error generating icons:', error.message);
      console.log('\nFalling back to placeholder icons...');
      generatePlaceholderIcons();
    }
  }
}

function generatePlaceholderIcons() {
  // Generate simple colored PNG placeholders using raw buffer
  // This creates minimal valid PNG files without external dependencies

  console.log('Creating placeholder PNG icons...');
  console.log('Note: For production icons, use one of these methods:');
  console.log('  - npm install canvas && node scripts/generate-icons.js');
  console.log('  - convert -background none icon.svg icon128.png (ImageMagick)');
  console.log('  - Use online SVG to PNG converter');
  console.log('');

  for (const size of SIZES) {
    // Create a minimal 1x1 PNG and note that proper icons are needed
    const outputPath = path.join(ICONS_DIR, `icon${size}.png`);

    // Minimal PNG header for a 1x1 purple pixel
    // This is just a placeholder - real icons should be generated from SVG
    const pngData = Buffer.from([
      0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, // PNG signature
      0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, // IHDR chunk
      0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, // 1x1 dimensions
      0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xDE, // bit depth, color type, etc.
      0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, // IDAT chunk
      0x08, 0xD7, 0x63, 0x60, 0x60, 0x60, 0x00, 0x00, // compressed data
      0x00, 0x04, 0x00, 0x01, 0x27, 0x34, 0x27, 0x0A,
      0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, // IEND chunk
      0xAE, 0x42, 0x60, 0x82
    ]);

    fs.writeFileSync(outputPath, pngData);
    console.log(`  Created placeholder: icon${size}.png (replace with proper ${size}x${size} icon)`);
  }

  console.log('');
  console.log('IMPORTANT: Placeholder icons created. For production:');
  console.log('  1. Install canvas: npm install canvas');
  console.log('  2. Run: node scripts/generate-icons.js');
  console.log('  Or manually convert icon.svg to PNG at each required size.');
}

// Run the generator
generateIcons().catch(console.error);
