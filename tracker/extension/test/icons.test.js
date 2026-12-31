import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { inflateSync } from 'node:zlib';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const extension = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const source = resolve(extension, 'src');
const canonicalSvg = resolve(extension, '../crates/server/static/parallax-icon.svg');
const PNG_SIGNATURE = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);

function crc32(bytes) {
  let crc = 0xffffffff;
  for (const byte of bytes) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) crc = (crc >>> 1) ^ ((crc & 1) ? 0xedb88320 : 0);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function paeth(left, up, upperLeft) {
  const estimate = left + up - upperLeft;
  const leftDistance = Math.abs(estimate - left);
  const upDistance = Math.abs(estimate - up);
  const upperLeftDistance = Math.abs(estimate - upperLeft);
  if (leftDistance <= upDistance && leftDistance <= upperLeftDistance) return left;
  return upDistance <= upperLeftDistance ? up : upperLeft;
}

function decodePng(bytes) {
  assert.ok(bytes.subarray(0, 8).equals(PNG_SIGNATURE), 'PNG signature is valid');
  let offset = 8;
  let header;
  let ended = false;
  const imageData = [];
  const chunks = [];
  while (offset < bytes.length) {
    assert.ok(offset + 12 <= bytes.length, 'PNG chunk header and CRC are present');
    const length = bytes.readUInt32BE(offset);
    const type = bytes.toString('ascii', offset + 4, offset + 8);
    const end = offset + 12 + length;
    assert.ok(end <= bytes.length, `${type} chunk is complete`);
    const data = bytes.subarray(offset + 8, offset + 8 + length);
    const crcBytes = bytes.subarray(offset + 4, offset + 8 + length);
    assert.equal(bytes.readUInt32BE(offset + 8 + length), crc32(crcBytes), `${type} CRC is valid`);
    chunks.push(type);
    if (type === 'IHDR') header = data;
    if (type === 'IDAT') imageData.push(data);
    if (type === 'IEND') {
      ended = true;
      assert.equal(length, 0, 'IEND has no payload');
      assert.equal(end, bytes.length, 'IEND ends the PNG');
    }
    offset = end;
  }
  assert.ok(ended, 'PNG has an IEND chunk');
  assert.equal(chunks[0], 'IHDR', 'IHDR is the first chunk');
  assert.ok(header && header.length === 13, 'IHDR has the expected length');

  const width = header.readUInt32BE(0);
  const height = header.readUInt32BE(4);
  assert.equal(header[8], 8, 'PNG uses eight bits per channel');
  assert.equal(header[9], 6, 'PNG uses RGBA pixels');
  assert.equal(header[10], 0, 'PNG compression method is valid');
  assert.equal(header[11], 0, 'PNG filter method is valid');
  assert.equal(header[12], 0, 'PNG is not interlaced');

  const rowBytes = width * 4;
  const filtered = inflateSync(Buffer.concat(imageData));
  assert.equal(filtered.length, height * (rowBytes + 1), 'inflated image has complete scanlines');
  const pixels = Buffer.alloc(height * rowBytes);
  let cursor = 0;
  for (let y = 0; y < height; y += 1) {
    const filter = filtered[cursor++];
    const row = pixels.subarray(y * rowBytes, (y + 1) * rowBytes);
    const previous = y ? pixels.subarray((y - 1) * rowBytes, y * rowBytes) : null;
    for (let x = 0; x < rowBytes; x += 1) {
      const left = x >= 4 ? row[x - 4] : 0;
      const up = previous ? previous[x] : 0;
      const upperLeft = previous && x >= 4 ? previous[x - 4] : 0;
      const raw = filtered[cursor++];
      const predictor = filter === 0 ? 0
        : filter === 1 ? left
          : filter === 2 ? up
            : filter === 3 ? Math.floor((left + up) / 2)
              : filter === 4 ? paeth(left, up, upperLeft)
                : NaN;
      assert.ok(Number.isInteger(predictor), `PNG filter ${filter} is valid`);
      row[x] = (raw + predictor) & 0xff;
    }
  }
  return { width, height, pixels };
}

function merge(base, extra) {
  const result = structuredClone(base);
  for (const [key, value] of Object.entries(extra)) {
    if (value && typeof value === 'object' && !Array.isArray(value) && result[key] && typeof result[key] === 'object') {
      result[key] = merge(result[key], value);
    } else {
      result[key] = value;
    }
  }
  return result;
}

function hex(rgb) {
  return `#${rgb.toString(16).padStart(6, '0')}`;
}

function colorCount(image, color) {
  let count = 0;
  for (let i = 0; i < image.pixels.length; i += 4) {
    if (image.pixels[i + 3] === 255 && hex((image.pixels[i] << 16) | (image.pixels[i + 1] << 8) | image.pixels[i + 2]) === color) count += 1;
  }
  return count;
}

function luminance(r, g, b) {
  const linear = (value) => {
    const channel = value / 255;
    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
}

function contrastPixelCount(image, background) {
  const backgroundLuminance = luminance(...background);
  let count = 0;
  for (let i = 0; i < image.pixels.length; i += 4) {
    const alpha = image.pixels[i + 3] / 255;
    if (!alpha) continue;
    const rgb = [0, 1, 2].map((channel) => Math.round(image.pixels[i + channel] * alpha + background[channel] * (1 - alpha)));
    const pixelLuminance = luminance(...rgb);
    const lighter = Math.max(pixelLuminance, backgroundLuminance);
    const darker = Math.min(pixelLuminance, backgroundLuminance);
    if ((lighter + 0.05) / (darker + 0.05) >= 3) count += 1;
  }
  return count;
}

const baseManifest = JSON.parse(readFileSync(resolve(extension, 'manifest.json'), 'utf8'));
const variants = [
  ['manifest.json', baseManifest],
  ['manifest.chrome.json', merge(baseManifest, JSON.parse(readFileSync(resolve(extension, 'manifest.chrome.json'), 'utf8')))],
  ['manifest.firefox.json', merge(baseManifest, JSON.parse(readFileSync(resolve(extension, 'manifest.firefox.json'), 'utf8')))],
];
const svg = readFileSync(canonicalSvg, 'utf8');
const canonicalBackground = svg.match(/<rect\b[^>]*\bfill="(#[0-9a-f]{6})"/i)?.[1].toLowerCase();
assert.ok(canonicalBackground, 'canonical SVG declares its background color');

test('all extension manifests reference valid current mark PNGs at their declared sizes', () => {
  for (const [manifestName, manifest] of variants) {
    assert.equal(manifest.manifest_version, 3, `${manifestName} is Manifest V3`);
    for (const [size, file] of Object.entries(manifest.icons)) {
      const image = decodePng(readFileSync(resolve(source, file)));
      assert.equal(image.width, Number(size), `${manifestName} ${file} width matches`);
      assert.equal(image.height, Number(size), `${manifestName} ${file} height matches`);
      assert.ok(colorCount(image, canonicalBackground) > 0, `${manifestName} ${file} uses the SVG background ${canonicalBackground}`);
      assert.equal(colorCount(image, '#3a33a3'), 0, `${manifestName} ${file} is not the blue placeholder`);
      assert.ok(colorCount(image, '#eef0f4') > 0, `${manifestName} ${file} contains the back square`);
      assert.ok(colorCount(image, '#ef8d4e') > 0, `${manifestName} ${file} contains the orange front square`);
      assert.ok(colorCount(image, '#f8cba9') > 0, `${manifestName} ${file} contains their overlap`);
    }
    for (const [size, file] of Object.entries(manifest.action.default_icon)) {
      const image = decodePng(readFileSync(resolve(source, file)));
      assert.equal(image.width, Number(size), `${manifestName} toolbar ${file} width matches`);
      assert.equal(image.height, Number(size), `${manifestName} toolbar ${file} height matches`);
    }
  }

  const popup = readFileSync(resolve(source, 'popup.html'), 'utf8');
  assert.match(popup, /<img\s+src="icons\/icon-32\.png"/, 'popup header uses the current 32px icon');
});

test('toolbar marks stay visible against light and dark browser toolbars', () => {
  for (const size of ['16', '32']) {
    const file = baseManifest.action.default_icon[size];
    const image = decodePng(readFileSync(resolve(source, file)));
    const minimumVisiblePixels = Math.ceil(image.width * image.height * 0.03);
    assert.ok(contrastPixelCount(image, [248, 249, 250]) >= minimumVisiblePixels, `${file} is visible on a light toolbar`);
    assert.ok(contrastPixelCount(image, [32, 33, 36]) >= minimumVisiblePixels, `${file} is visible on a dark toolbar`);
  }
});
