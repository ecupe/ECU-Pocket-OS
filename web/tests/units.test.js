'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { units, formatBytes } = require('../js/lib.js');

const conv = (cat, a, b, v) => units.format(units.convert(cat, a, b, v));

test('data: SI uses powers of 1000', () => {
  assert.equal(conv('data', 'kB', 'B', 1), '1000');
  assert.equal(conv('data', 'GB', 'MB', 1), '1000');
  assert.equal(conv('data', 'TB', 'GB', 2.5), '2500');
  assert.equal(conv('data', 'PB', 'B', 1), '1000000000000000');
});

test('data: IEC uses powers of 1024', () => {
  assert.equal(conv('data', 'KiB', 'B', 1), '1024');
  assert.equal(conv('data', 'GiB', 'MiB', 1), '1024');
  assert.equal(conv('data', 'GiB', 'B', 1), '1073741824');
  assert.equal(conv('data', 'PiB', 'B', 1), '1125899906842624');
});

test('data: SI <-> IEC and bits', () => {
  assert.equal(conv('data', 'GB', 'GiB', 1), '0.931322574615479');
  assert.equal(conv('data', 'GiB', 'GB', 1), '1.073741824');
  assert.equal(conv('data', 'B', 'bit', 1), '8');
  assert.equal(conv('data', 'MB', 'bit', 1), '8000000');
  assert.equal(conv('data', 'TB', 'TiB', 2), '1.81898940354586');
});

test('length: metric and imperial', () => {
  assert.equal(conv('length', 'km', 'm', 1), '1000');
  assert.equal(conv('length', 'in', 'cm', 1), '2.54');
  assert.equal(conv('length', 'ft', 'in', 1), '12');
  assert.equal(conv('length', 'mi', 'ft', 1), '5280');
  assert.equal(conv('length', 'yd', 'ft', 1), '3');
  assert.equal(conv('length', 'nmi', 'm', 1), '1852');
  assert.equal(conv('length', 'mi', 'km', 1), '1.609344');
});

test('time', () => {
  assert.equal(conv('time', 'h', 'min', 1), '60');
  assert.equal(conv('time', 'd', 'h', 1), '24');
  assert.equal(conv('time', 'wk', 'd', 1), '7');
  assert.equal(conv('time', 'ms', 's', 1500), '1.5');
  assert.equal(conv('time', 'us', 'ns', 1), '1000');
  assert.equal(conv('time', 'yr', 'd', 1), '365.25');
});

test('temperature: known points', () => {
  assert.equal(conv('temperature', 'C', 'F', 100), '212');
  assert.equal(conv('temperature', 'C', 'F', 0), '32');
  assert.equal(conv('temperature', 'F', 'C', 32), '0');
  assert.equal(conv('temperature', 'F', 'C', -40), '-40');
  assert.equal(conv('temperature', 'C', 'K', 0), '273.15');
  assert.equal(conv('temperature', 'K', 'C', 0), '-273.15');
  assert.equal(conv('temperature', 'K', 'F', 300), '80.33');
  assert.equal(conv('temperature', 'C', 'R', 0), '491.67');
});

test('temperature: below absolute zero is detected', () => {
  assert.equal(units.belowAbsoluteZero('C', -273.15), false);
  assert.equal(units.belowAbsoluteZero('C', -300), true);
  assert.equal(units.belowAbsoluteZero('F', -459.67), false);
  assert.equal(units.belowAbsoluteZero('K', -1), true);
});

test('round trips are stable for every unit pair in every category', () => {
  for (const [name, cat] of Object.entries(units.categories)) {
    for (const a of cat.units) for (const b of cat.units) {
      const there = units.convert(name, a.id, b.id, 123.456);
      const back = units.convert(name, b.id, a.id, there);
      assert.ok(Math.abs(back - 123.456) < 1e-9 * Math.max(1, Math.abs(there)), `${name} ${a.id}->${b.id}`);
    }
  }
});

test('convertAll returns every unit of the category', () => {
  const all = units.convertAll('data', 'MiB', 1);
  assert.equal(all.length, units.categories.data.units.length);
  assert.equal(all.find((r) => r.id === 'KiB').value, 1024);
});

test('unknown category or unit throws', () => {
  assert.throws(() => units.convert('mass', 'kg', 'g', 1), RangeError);
  assert.throws(() => units.convert('length', 'm', 'parsec', 1), RangeError);
});

test('parseNumber accepts plain numbers and rejects junk', () => {
  assert.equal(units.parseNumber('12'), 12);
  assert.equal(units.parseNumber(' -3.5 '), -3.5);
  assert.equal(units.parseNumber('.5'), 0.5);
  assert.equal(units.parseNumber('1e3'), 1000);
  assert.equal(units.parseNumber('1_000'), 1000);
  for (const bad of ['', ' ', 'abc', '1,5', '0x10', '1e', '--1', 'Infinity', 'NaN', '1e999']) {
    assert.ok(Number.isNaN(units.parseNumber(bad)), JSON.stringify(bad));
  }
});

test('format hides float noise, keeps safe integers exact, uses exponents at extremes', () => {
  assert.equal(units.format(0.1 + 0.2), '0.3');
  assert.equal(units.format(0), '0');
  assert.equal(units.format(-0), '0');
  assert.equal(units.format(1125899906842624), '1125899906842624');
  assert.equal(units.format(1e20), '1e20');
  assert.equal(units.format(1.5e-9), '1.5e-9');
  assert.equal(units.format(NaN), 'NaN');
});

test('formatBytes uses IEC units', () => {
  assert.equal(formatBytes(0), '0 B');
  assert.equal(formatBytes(1023), '1023 B');
  assert.equal(formatBytes(1024), '1.00 KiB');
  assert.equal(formatBytes(1536), '1.50 KiB');
  assert.equal(formatBytes(5 * 1024 * 1024), '5.00 MiB');
  assert.equal(formatBytes(-1), 'unknown');
});
