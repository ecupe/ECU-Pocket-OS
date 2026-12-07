'use strict';
// Static guards for the offline / privacy rules. These read the shipped files only.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const root = path.join(__dirname, '..');
const read = (p) => fs.readFileSync(path.join(root, p), 'utf8');
const stripHtmlComments = (s) => s.replace(/<!--[\s\S]*?-->/g, '');
const stripBlockComments = (s) => s.replace(/\/\*[\s\S]*?\*\//g, '');

const html = stripHtmlComments(read('index.html'));
const css = stripBlockComments(read('css/ecu.css'));
const js = { 'lib.js': stripBlockComments(read('js/lib.js')), 'app.js': stripBlockComments(read('js/app.js')) };

test('index.html carries a default-src self CSP and no inline script or style', () => {
  assert.match(html, /<meta http-equiv="Content-Security-Policy" content="default-src 'self'[^"]*">/);
  const scripts = html.match(/<script\b[^>]*>/gi) || [];
  assert.ok(scripts.length >= 2);
  for (const tag of scripts) assert.match(tag, /\ssrc="[^"]+"/, 'inline script: ' + tag);
  assert.doesNotMatch(html, /\son[a-z]+\s*=/i, 'inline event handler');
  assert.doesNotMatch(html, /\sstyle\s*=/i, 'inline style attribute');
  assert.doesNotMatch(html, /<style/i);
});

test('scripts are classic (no ES modules) so file:// works', () => {
  assert.doesNotMatch(html, /type\s*=\s*["']module["']/i);
  for (const [name, src] of Object.entries(js)) {
    assert.doesNotMatch(src, /^\s*(import|export)\s/m, name + ' uses import/export');
  }
});

test('no remote URLs in html, css or js', () => {
  const sources = [['index.html', html], ['ecu.css', css], ['lib.js', js['lib.js']], ['app.js', js['app.js']]];
  for (const [name, src] of sources) {
    assert.doesNotMatch(src, /https?:\/\//i, name + ' contains an http(s) URL');
    assert.doesNotMatch(src, /(^|[\s"'(=])\/\/[a-z0-9-]+\.[a-z]{2,}/im, name + ' contains a protocol-relative URL');
    assert.doesNotMatch(src, /@import/i, name + ' uses @import');
  }
});

test('no network or persistent-storage APIs in js', () => {
  const banned = [/\bfetch\s*\(/, /XMLHttpRequest/, /WebSocket/, /EventSource/, /sendBeacon/, /localStorage/,
    /sessionStorage/, /document\s*\.\s*cookie/, /indexedDB/, /serviceWorker/, /importScripts/, /\bimport\s*\(/];
  for (const [name, src] of Object.entries(js)) {
    for (const re of banned) assert.doesNotMatch(src, re, name + ' uses ' + re);
  }
});

test('app.js never builds markup from strings', () => {
  const banned = ['innerHTML', 'outerHTML', 'insertAdjacentHTML', 'document.write'];
  for (const word of banned) assert.ok(!js['app.js'].includes(word), 'app.js uses ' + word);
});

test('every local file referenced by index.html exists', () => {
  const refs = [...html.matchAll(/(?:src|href)="([^"]+)"/g)].map((m) => m[1]).filter((u) => !u.startsWith('#'));
  assert.ok(refs.length >= 3);
  for (const r of refs) assert.ok(fs.existsSync(path.join(root, r)), 'missing ' + r);
});

test('official emblem is shipped locally, used in the header, and the placeholder is gone', () => {
  const png = fs.readFileSync(path.join(root, 'assets', 'mecu-emblem.png'));
  assert.equal(png.subarray(1, 4).toString('latin1'), 'PNG');
  assert.equal(png.readUInt32BE(16), 1091, 'emblem width');
  assert.equal(png.readUInt32BE(20), 584, 'emblem height');
  assert.ok(!fs.existsSync(path.join(root, 'assets', 'eagle-placeholder.svg')), 'placeholder svg still present');
  const app = read('js/app.js');
  assert.ok(app.includes("emblemSrc: 'assets/mecu-emblem.png'"));
  assert.ok(app.includes('MECU Interactive eagle emblem'), 'alt text');
  for (const [name, src] of [['index.html', html], ['app.js', app], ['ecu.css', css]]) {
    assert.ok(!/placeholder\.svg|eagle-placeholder|eagle\.png/i.test(src), name + ' still references the old eagle');
  }
  assert.match(html, /img-src 'self'/);
});
