'use strict';
// WCAG 2.x contrast checks for the three themes against the OLED black page background.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const css = fs.readFileSync(path.join(__dirname, '..', 'css', 'ecu.css'), 'utf8');
const BG = '#000000';

function lum(hex) {
  const n = parseInt(hex.slice(1), 16);
  const weights = [0.2126, 0.7152, 0.0722];
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255]
    .map((v) => { const c = v / 255; return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4); })
    .reduce((sum, c, i) => sum + c * weights[i], 0);
}

function ratio(a, b) {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

// Pull the custom properties out of the `html[data-theme="<name>"] { ... }` block.
function theme(name) {
  const open = css.indexOf('html[data-theme="' + name + '"]');
  assert.ok(open >= 0, 'theme block missing: ' + name);
  const body = css.slice(css.indexOf('{', open) + 1, css.indexOf('}', open));
  const vars = {};
  for (const decl of body.split(';')) {
    const i = decl.indexOf(':');
    if (i < 0) continue;
    const key = decl.slice(0, i).trim().replace(/^--/, '');
    const val = decl.slice(i + 1).trim();
    if (val.startsWith('#') && val.length === 7) vars[key] = val;
  }
  return vars;
}

for (const name of ['phosphor', 'mono', 'neutral']) {
  test('theme ' + name + ': text colours reach WCAG AA (4.5:1) on #000', () => {
    const t = theme(name);
    for (const k of ['text', 'dim', 'accent', 'ok', 'bad']) {
      assert.ok(t[k], '--' + k + ' defined');
      assert.ok(ratio(t[k], BG) >= 4.5, '--' + k + ' ' + t[k] + ' is ' + ratio(t[k], BG).toFixed(2) + ':1');
    }
  });

  test('theme ' + name + ': control borders reach 3:1 and filled buttons have AA ink', () => {
    const t = theme(name);
    assert.ok(ratio(t['line-strong'], BG) >= 3, '--line-strong ' + ratio(t['line-strong'], BG).toFixed(2) + ':1');
    assert.ok(ratio(t['accent-ink'], t.accent) >= 4.5, 'accent-ink on accent');
  });
}

test('themes: page background is true black', () => {
  assert.ok(css.includes('--bg: #000000'));
});

test('themes: exactly the three documented themes exist', () => {
  const found = [...css.matchAll(/html\[data-theme="([a-z]+)"\]/g)].map((m) => m[1]);
  assert.deepEqual([...new Set(found)].sort(), ['mono', 'neutral', 'phosphor']);
});

test('themes: brand emblem token is MECU cream #FCF7EB and readable on black', () => {
  const m = css.match(/--emblem:\s*(#[0-9a-fA-F]{6})/);
  assert.ok(m, '--emblem defined');
  assert.equal(m[1].toLowerCase(), '#fcf7eb');
  assert.ok(ratio(m[1], BG) >= 4.5);
});
