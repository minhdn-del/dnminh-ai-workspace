#!/usr/bin/env node
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '..');
const source = path.join(root, 'src-tauri/resources/lightsession-safe.js');
const output = path.join(root, 'extensions/dnminh-chat-muot/engine.js');
if (process.argv.includes('--check')) {
  if (!fs.existsSync(output) || !fs.readFileSync(source).equals(fs.readFileSync(output))) {
    console.error('Engine tiện ích chưa khớp engine trong app. Chạy node scripts/build-smooth-chat-extension.cjs');
    process.exitCode = 1;
  } else console.log('Engine tiện ích khớp engine trong app.');
} else {
  fs.mkdirSync(path.dirname(output), { recursive: true });
  fs.copyFileSync(source, output);
  console.log('Đã đồng bộ engine cho extensions/dnminh-chat-muot.');
}
