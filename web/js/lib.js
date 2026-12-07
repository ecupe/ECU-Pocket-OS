/*!
 * ECU Pocket OS — web/js/lib.js
 * (c) MECU Interactive. All rights reserved. v1.1.0.
 *
 * Pure logic for the offline dashboard. No DOM, no network, no storage.
 * Works as a classic <script> (attaches to the global `ECU` object, so it runs
 * from file:// without ES modules) and under Node (`require('./lib.js')`).
 *
 *   ECU.sha256  - incremental SHA-256 (init / update / digestHex)
 *   ECU.units   - unit conversion (data SI + IEC, length, temperature, time)
 *   ECU.json    - JSON validate / format / minify with line + column errors
 *   ECU.digest  - helpers to normalise and compare pasted checksums
 */
(function (root) {
  'use strict';

  /* ------------------------------------------------------------------ */
  /* SHA-256 (FIPS 180-4), incremental                                   */
  /* ------------------------------------------------------------------ */

  const K = new Int32Array([
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2
  ]);

  const H0 = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19
  ];

  /** Process one 64-byte block of `data` starting at `off`. */
  function compress(h, w, data, off) {
    let i, j;
    for (i = 0, j = off; i < 16; i++, j += 4) {
      w[i] = (data[j] << 24) | (data[j + 1] << 16) | (data[j + 2] << 8) | data[j + 3];
    }
    for (i = 16; i < 64; i++) {
      const a = w[i - 15];
      const b = w[i - 2];
      const s0 = ((a >>> 7) | (a << 25)) ^ ((a >>> 18) | (a << 14)) ^ (a >>> 3);
      const s1 = ((b >>> 17) | (b << 15)) ^ ((b >>> 19) | (b << 13)) ^ (b >>> 10);
      w[i] = (w[i - 16] + s0 + w[i - 7] + s1) | 0;
    }
    let a = h[0], b = h[1], c = h[2], d = h[3], e = h[4], f = h[5], g = h[6], hh = h[7];
    for (i = 0; i < 64; i++) {
      const S1 = ((e >>> 6) | (e << 26)) ^ ((e >>> 11) | (e << 21)) ^ ((e >>> 25) | (e << 7));
      const ch = (e & f) ^ (~e & g);
      const t1 = (hh + S1 + ch + K[i] + w[i]) | 0;
      const S0 = ((a >>> 2) | (a << 30)) ^ ((a >>> 13) | (a << 19)) ^ ((a >>> 22) | (a << 10));
      const maj = (a & b) ^ (a & c) ^ (b & c);
      const t2 = (S0 + maj) | 0;
      hh = g; g = f; f = e; e = (d + t1) | 0;
      d = c; c = b; b = a; a = (t1 + t2) | 0;
    }
    h[0] = (h[0] + a) | 0; h[1] = (h[1] + b) | 0; h[2] = (h[2] + c) | 0; h[3] = (h[3] + d) | 0;
    h[4] = (h[4] + e) | 0; h[5] = (h[5] + f) | 0; h[6] = (h[6] + g) | 0; h[7] = (h[7] + hh) | 0;
  }

  /** Coerce Uint8Array / ArrayBuffer / any typed-array view to a Uint8Array (no copy). */
  function toBytes(data) {
    if (data instanceof Uint8Array) return data;
    if (data instanceof ArrayBuffer) return new Uint8Array(data);
    if (ArrayBuffer.isView(data)) return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
    throw new TypeError('sha256.update expects a Uint8Array');
  }

  function Sha256() {
    this._h = new Int32Array(8);
    this._w = new Int32Array(64);
    this._buf = new Uint8Array(64);
    this.reset();
  }

  /** Start over with a fresh hash state. Returns `this`. */
  Sha256.prototype.reset = function () {
    for (let i = 0; i < 8; i++) this._h[i] = H0[i] | 0;
    this._bufLen = 0;
    this._total = 0; // bytes consumed (exact up to 2^53)
    this._hex = null; // cached digest once finished
    return this;
  };

  /** Feed bytes. May be called any number of times with any chunk size. */
  Sha256.prototype.update = function (data) {
    if (this._hex !== null) throw new Error('sha256: digest already taken; call reset() to reuse');
    const bytes = toBytes(data);
    let pos = 0;
    const len = bytes.length;
    this._total += len;
    if (this._bufLen > 0) {
      const take = Math.min(64 - this._bufLen, len);
      this._buf.set(bytes.subarray(0, take), this._bufLen);
      this._bufLen += take;
      pos = take;
      if (this._bufLen === 64) {
        compress(this._h, this._w, this._buf, 0);
        this._bufLen = 0;
      }
    }
    // Hash whole blocks straight out of the caller's array (no copying).
    for (; pos + 64 <= len; pos += 64) compress(this._h, this._w, bytes, pos);
    if (pos < len) {
      this._buf.set(bytes.subarray(pos), 0);
      this._bufLen = len - pos;
    }
    return this;
  };

  /** Finish and return the 64-character lowercase hex digest. Idempotent. */
  Sha256.prototype.digestHex = function () {
    if (this._hex !== null) return this._hex;
    const buf = this._buf;
    let n = this._bufLen;
    buf[n++] = 0x80;
    if (n > 56) {
      buf.fill(0, n, 64);
      compress(this._h, this._w, buf, 0);
      n = 0;
    }
    buf.fill(0, n, 56);
    // 64-bit big-endian bit length. (total << 3) wraps correctly mod 2^32.
    const hi = Math.floor(this._total / 0x20000000) >>> 0;
    const lo = (this._total << 3) >>> 0;
    buf[56] = hi >>> 24; buf[57] = (hi >>> 16) & 255; buf[58] = (hi >>> 8) & 255; buf[59] = hi & 255;
    buf[60] = lo >>> 24; buf[61] = (lo >>> 16) & 255; buf[62] = (lo >>> 8) & 255; buf[63] = lo & 255;
    compress(this._h, this._w, buf, 0);
    let out = '';
    for (let i = 0; i < 8; i++) out += ('00000000' + (this._h[i] >>> 0).toString(16)).slice(-8);
    this._hex = out;
    return out;
  };

  const sha256 = {
    /** Create a new incremental hasher. */
    init: function () { return new Sha256(); },
    /** Functional style: feed bytes into a hasher made by init(). */
    update: function (state, bytes) { return state.update(bytes); },
    /** Functional style: finish a hasher made by init(). */
    digestHex: function (state) { return state.digestHex(); },
    /** One-shot digest of a byte array. */
    hashHex: function (bytes) { return new Sha256().update(bytes).digestHex(); },
    /** One-shot digest of a string, encoded as UTF-8. */
    hashStringHex: function (str) {
      return new Sha256().update(utf8Encode(str)).digestHex();
    },
    Sha256: Sha256
  };

  function utf8Encode(str) {
    if (typeof TextEncoder !== 'undefined') return new TextEncoder().encode(str);
    const bin = unescape(encodeURIComponent(str)); // very old engines
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }

  /* ------------------------------------------------------------------ */
  /* Checksum text helpers                                               */
  /* ------------------------------------------------------------------ */

  const digest = {
    /**
     * Pull a SHA-256 hex digest out of whatever the user pasted: a bare hash,
     * a hash with spaces or a "sha256:" prefix, a `sha256sum` line
     * ("<hash> *file"), or PowerShell Get-FileHash output.
     * Returns a lowercase 64-char string, or '' when nothing usable is found.
     */
    normalize: function (input) {
      const s = String(input == null ? '' : input).trim();
      if (!s) return '';
      const token = s.match(/(?:^|[^0-9a-fA-F])([0-9a-fA-F]{64})(?![0-9a-fA-F])/);
      if (token) return token[1].toLowerCase();
      // Digest copied with spaces / colons / line breaks between the bytes.
      const squeezed = s.replace(/^sha-?256\s*[:=]?/i, '').replace(/[\s:_-]/g, '');
      return /^[0-9a-fA-F]{64}$/.test(squeezed) ? squeezed.toLowerCase() : '';
    },
    /**
     * Compare a computed digest with pasted text.
     * Returns 'empty' (nothing pasted), 'invalid' (pasted text is not a
     * SHA-256 digest), 'match' or 'mismatch'.
     */
    compare: function (computed, pasted) {
      if (!String(pasted == null ? '' : pasted).trim()) return 'empty';
      const want = digest.normalize(pasted);
      if (!want) return 'invalid';
      return want === String(computed).toLowerCase() ? 'match' : 'mismatch';
    }
  };

  /* ------------------------------------------------------------------ */
  /* Unit conversion                                                     */
  /* ------------------------------------------------------------------ */

  // Linear categories: every unit has `f`, the size of one unit in the base unit.
  const units = (function () {
    const categories = {
      data: {
        label: 'Data size',
        base: 'B',
        defaults: ['GB', 'GiB'],
        units: [
          { id: 'bit', label: 'bit', f: 1 / 8, group: 'Bits' },
          { id: 'B', label: 'B (byte)', f: 1, group: 'SI (powers of 1000)' },
          { id: 'kB', label: 'kB', f: 1e3, group: 'SI (powers of 1000)' },
          { id: 'MB', label: 'MB', f: 1e6, group: 'SI (powers of 1000)' },
          { id: 'GB', label: 'GB', f: 1e9, group: 'SI (powers of 1000)' },
          { id: 'TB', label: 'TB', f: 1e12, group: 'SI (powers of 1000)' },
          { id: 'PB', label: 'PB', f: 1e15, group: 'SI (powers of 1000)' },
          { id: 'KiB', label: 'KiB', f: 1024, group: 'IEC (powers of 1024)' },
          { id: 'MiB', label: 'MiB', f: Math.pow(1024, 2), group: 'IEC (powers of 1024)' },
          { id: 'GiB', label: 'GiB', f: Math.pow(1024, 3), group: 'IEC (powers of 1024)' },
          { id: 'TiB', label: 'TiB', f: Math.pow(1024, 4), group: 'IEC (powers of 1024)' },
          { id: 'PiB', label: 'PiB', f: Math.pow(1024, 5), group: 'IEC (powers of 1024)' }
        ]
      },
      length: {
        label: 'Length',
        base: 'm',
        defaults: ['m', 'ft'],
        units: [
          { id: 'nm', label: 'nm', f: 1e-9, group: 'Metric' },
          { id: 'um', label: 'µm', f: 1e-6, group: 'Metric' },
          { id: 'mm', label: 'mm', f: 1e-3, group: 'Metric' },
          { id: 'cm', label: 'cm', f: 1e-2, group: 'Metric' },
          { id: 'm', label: 'm', f: 1, group: 'Metric' },
          { id: 'km', label: 'km', f: 1e3, group: 'Metric' },
          { id: 'in', label: 'in', f: 0.0254, group: 'Imperial / US' },
          { id: 'ft', label: 'ft', f: 0.3048, group: 'Imperial / US' },
          { id: 'yd', label: 'yd', f: 0.9144, group: 'Imperial / US' },
          { id: 'mi', label: 'mi', f: 1609.344, group: 'Imperial / US' },
          { id: 'nmi', label: 'nmi (nautical)', f: 1852, group: 'Nautical' }
        ]
      },
      time: {
        label: 'Time',
        base: 's',
        defaults: ['h', 'min'],
        units: [
          { id: 'ns', label: 'ns', f: 1e-9 },
          { id: 'us', label: 'µs', f: 1e-6 },
          { id: 'ms', label: 'ms', f: 1e-3 },
          { id: 's', label: 's', f: 1 },
          { id: 'min', label: 'min', f: 60 },
          { id: 'h', label: 'h', f: 3600 },
          { id: 'd', label: 'day', f: 86400 },
          { id: 'wk', label: 'week', f: 604800 },
          { id: 'yr', label: 'year (365.25 d)', f: 31557600 }
        ]
      },
      // Temperature is affine, not linear: each unit maps to/from kelvin.
      temperature: {
        label: 'Temperature',
        base: 'K',
        defaults: ['C', 'F'],
        units: [
          { id: 'C', label: '°C', toBase: function (v) { return v + 273.15; }, fromBase: function (k) { return k - 273.15; } },
          { id: 'F', label: '°F', toBase: function (v) { return (v - 32) * 5 / 9 + 273.15; }, fromBase: function (k) { return (k - 273.15) * 9 / 5 + 32; } },
          { id: 'K', label: 'K', toBase: function (v) { return v; }, fromBase: function (k) { return k; } },
          { id: 'R', label: '°R', toBase: function (v) { return v * 5 / 9; }, fromBase: function (k) { return k * 9 / 5; } }
        ]
      }
    };

    function find(category, id) {
      const cat = categories[category];
      if (!cat) throw new RangeError('Unknown unit category: ' + category);
      for (let i = 0; i < cat.units.length; i++) if (cat.units[i].id === id) return cat.units[i];
      throw new RangeError('Unknown unit "' + id + '" in category ' + category);
    }

    function toBase(u, v) { return u.toBase ? u.toBase(v) : v * u.f; }
    function fromBase(u, v) { return u.fromBase ? u.fromBase(v) : v / u.f; }

    /** Convert `value` between two units of one category. Returns a number. */
    function convert(category, from, to, value) {
      const a = find(category, from);
      const b = find(category, to);
      if (from === to) return value;
      return fromBase(b, toBase(a, value));
    }

    /** Convert `value` into every unit of the category: [{id,label,value}]. */
    function convertAll(category, from, value) {
      return categories[category].units.map(function (u) {
        return { id: u.id, label: u.label, value: convert(category, from, u.id, value) };
      });
    }

    /**
     * Parse user input. Accepts plain decimal / scientific notation
     * ("12", "-3.5", ".5", "1e6"). Returns a finite number or NaN.
     */
    function parseNumber(text) {
      const s = String(text == null ? '' : text).trim().replace(/_/g, '');
      if (!/^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i.test(s)) return NaN;
      const n = Number(s);
      return Number.isFinite(n) ? n : NaN;
    }

    /**
     * Format a number for display: float noise (0.1 + 0.2) is trimmed to 15
     * significant digits, safe integers stay exact, extremes use exponent form.
     */
    function format(n) {
      if (typeof n !== 'number' || !Number.isFinite(n)) return String(n);
      if (n === 0) return '0';
      if (Number.isInteger(n) && Math.abs(n) <= Number.MAX_SAFE_INTEGER) return String(n);
      const abs = Math.abs(n);
      if (abs >= 1e15 || abs < 1e-6) {
        return String(parseFloat(n.toPrecision(12)).toExponential()).replace('e+', 'e');
      }
      return String(parseFloat(n.toPrecision(15)));
    }

    /** True when a temperature in `unit` is below absolute zero. */
    function belowAbsoluteZero(unit, value) {
      return toBase(find('temperature', unit), value) < -1e-9;
    }

    return {
      categories: categories,
      convert: convert,
      convertAll: convertAll,
      parseNumber: parseNumber,
      format: format,
      belowAbsoluteZero: belowAbsoluteZero
    };
  })();

  /* ------------------------------------------------------------------ */
  /* JSON: strict parser with line / column errors                       */
  /* ------------------------------------------------------------------ */
  //
  // JSON.parse error messages differ between Chrome, Firefox and Safari and
  // only some include a position. This small RFC 8259 parser gives the same
  // message, line and column everywhere. It also keeps number literals and
  // key order exactly as written, so Format / Minify never alter your data
  // (JSON.parse + stringify would round big integers and reorder numeric keys).

  const MAX_DEPTH = 1000;

  /** Convert a 0-based string offset to a 1-based {line, column}. */
  function lineColumn(text, pos) {
    let line = 1;
    let lastBreak = -1;
    const end = Math.min(pos, text.length);
    for (let i = 0; i < end; i++) {
      if (text.charCodeAt(i) === 10) { line++; lastBreak = i; }
    }
    return { line: line, column: pos - lastBreak };
  }

  function JsonError(text, pos, message) {
    const lc = lineColumn(text, pos);
    this.message = message;
    this.position = pos;
    this.line = lc.line;
    this.column = lc.column;
  }

  function describeChar(ch) {
    if (ch === undefined) return 'end of input';
    const code = ch.charCodeAt(0);
    if (code < 32 || code === 127) return 'control character U+' + ('0000' + code.toString(16).toUpperCase()).slice(-4);
    return "'" + ch + "'";
  }

  function parseJsonAst(text) {
    let pos = 0;
    const len = text.length;

    function fail(at, msg) { throw new JsonError(text, at, msg); }
    function ws() {
      while (pos < len) {
        const c = text.charCodeAt(pos);
        if (c === 32 || c === 9 || c === 10 || c === 13) pos++; else break;
      }
    }
    function unexpected(expected) {
      if (pos >= len) fail(len, 'Unexpected end of input, expected ' + expected);
      fail(pos, 'Unexpected ' + describeChar(text[pos]) + ', expected ' + expected);
    }

    function parseString() {
      const start = pos;
      pos++; // opening quote
      for (;;) {
        if (pos >= len) fail(start, 'Unterminated string (opening quote is here)');
        const c = text.charCodeAt(pos);
        if (c === 34) { pos++; return { t: 's', raw: text.slice(start, pos) }; }
        if (c < 32) fail(pos, 'Unescaped ' + describeChar(text[pos]) + ' in string (use \\n, \\t, ...)');
        if (c === 92) {
          const e = text[pos + 1];
          if (e === undefined) fail(start, 'Unterminated string (opening quote is here)');
          if ('"\\/bfnrt'.indexOf(e) >= 0) { pos += 2; continue; }
          if (e === 'u') {
            if (!/^[0-9a-fA-F]{4}$/.test(text.substr(pos + 2, 4))) fail(pos, 'Invalid \\u escape, expected 4 hex digits');
            pos += 6; continue;
          }
          fail(pos, 'Invalid escape sequence \\' + e);
        }
        pos++;
      }
    }

    function parseNumber() {
      const start = pos;
      if (text[pos] === '-') pos++;
      if (text[pos] === '0') {
        pos++;
        if (text[pos] >= '0' && text[pos] <= '9') fail(pos, 'Leading zeros are not allowed in numbers');
      } else if (text[pos] >= '1' && text[pos] <= '9') {
        while (text[pos] >= '0' && text[pos] <= '9') pos++;
      } else {
        fail(pos, 'Invalid number: expected a digit' + (pos >= len ? ' (input ended)' : ', found ' + describeChar(text[pos])));
      }
      if (text[pos] === '.') {
        pos++;
        if (!(text[pos] >= '0' && text[pos] <= '9')) fail(pos, 'Invalid number: expected a digit after the decimal point');
        while (text[pos] >= '0' && text[pos] <= '9') pos++;
      }
      if (text[pos] === 'e' || text[pos] === 'E') {
        pos++;
        if (text[pos] === '+' || text[pos] === '-') pos++;
        if (!(text[pos] >= '0' && text[pos] <= '9')) fail(pos, 'Invalid number: expected a digit in the exponent');
        while (text[pos] >= '0' && text[pos] <= '9') pos++;
      }
      return { t: 'n', raw: text.slice(start, pos) };
    }

    function parseValue(depth, afterComma) {
      ws();
      if (pos >= len) fail(len, 'Unexpected end of input, expected a value');
      const c = text[pos];
      if (c === '{') return parseObject(depth + 1);
      if (c === '[') return parseArray(depth + 1);
      if (c === '"') return parseString();
      if (c === '-' || (c >= '0' && c <= '9')) return parseNumber();
      const lit = c === 't' ? 'true' : c === 'f' ? 'false' : c === 'n' ? 'null' : '';
      if (lit) {
        if (text.substr(pos, lit.length) === lit && !/[A-Za-z0-9_]/.test(text[pos + lit.length] || '')) {
          const at = pos; pos += lit.length;
          return { t: 'l', raw: text.slice(at, pos) };
        }
        fail(pos, "Invalid literal, did you mean '" + lit + "'?");
      }
      if (afterComma && (c === ']' || c === '}')) fail(pos, 'Trailing comma: expected a value before ' + describeChar(c));
      fail(pos, 'Unexpected ' + describeChar(c) + ', expected a value');
    }

    function parseObject(depth) {
      if (depth > MAX_DEPTH) fail(pos, 'Nesting is too deep (limit ' + MAX_DEPTH + ')');
      pos++; // {
      const entries = [];
      ws();
      if (text[pos] === '}') { pos++; return { t: 'o', entries: entries }; }
      for (;;) {
        ws();
        if (text[pos] !== '"') {
          if (entries.length && text[pos] === '}') fail(pos, 'Trailing comma: expected a property name before }');
          unexpected('a property name in double quotes');
        }
        const key = parseString();
        ws();
        if (text[pos] !== ':') unexpected("':' after the property name");
        pos++;
        const val = parseValue(depth, false);
        entries.push([key.raw, val]);
        ws();
        if (text[pos] === ',') { pos++; continue; }
        if (text[pos] === '}') { pos++; return { t: 'o', entries: entries }; }
        unexpected("',' or '}'");
      }
    }

    function parseArray(depth) {
      if (depth > MAX_DEPTH) fail(pos, 'Nesting is too deep (limit ' + MAX_DEPTH + ')');
      pos++; // [
      const items = [];
      ws();
      if (text[pos] === ']') { pos++; return { t: 'a', items: items }; }
      let afterComma = false;
      for (;;) {
        items.push(parseValue(depth, afterComma));
        ws();
        if (text[pos] === ',') { pos++; afterComma = true; continue; }
        if (text[pos] === ']') { pos++; return { t: 'a', items: items }; }
        unexpected("',' or ']'");
      }
    }

    if (text.charCodeAt(0) === 0xfeff) pos = 1; // tolerate a UTF-8 byte-order mark
    ws();
    if (pos >= len) fail(0, 'Input is empty');
    const value = parseValue(0, false);
    ws();
    if (pos < len) fail(pos, 'Unexpected ' + describeChar(text[pos]) + ' after the end of the JSON value');
    return value;
  }

  function serialize(node, indent) {
    const pretty = indent !== '' && indent !== null && indent !== undefined;
    const out = [];
    (function walk(n, level) {
      if (n.t === 'o') {
        if (!n.entries.length) { out.push('{}'); return; }
        out.push('{');
        n.entries.forEach(function (e, i) {
          if (i) out.push(',');
          if (pretty) out.push('\n' + repeat(indent, level + 1));
          out.push(e[0], pretty ? ': ' : ':');
          walk(e[1], level + 1);
        });
        if (pretty) out.push('\n' + repeat(indent, level));
        out.push('}');
      } else if (n.t === 'a') {
        if (!n.items.length) { out.push('[]'); return; }
        out.push('[');
        n.items.forEach(function (it, i) {
          if (i) out.push(',');
          if (pretty) out.push('\n' + repeat(indent, level + 1));
          walk(it, level + 1);
        });
        if (pretty) out.push('\n' + repeat(indent, level));
        out.push(']');
      } else {
        out.push(n.raw);
      }
    })(node, 0);
    return out.join('');
  }

  function repeat(s, n) {
    let r = '';
    for (let i = 0; i < n; i++) r += s;
    return r;
  }

  function indentString(indent) {
    if (indent === '\t' || indent === 'tab') return '\t';
    const n = Number(indent);
    if (!Number.isFinite(n) || n < 0) return '  ';
    return repeat(' ', Math.min(Math.floor(n), 8));
  }

  function run(text, indent) {
    try {
      const ast = parseJsonAst(String(text));
      return { ok: true, text: serialize(ast, indent), error: null };
    } catch (e) {
      if (e instanceof JsonError) return { ok: false, text: '', error: e };
      if (e instanceof RangeError) { // stack overflow safety net
        return { ok: false, text: '', error: new JsonError(String(text), 0, 'Document is nested too deeply to process') };
      }
      throw e;
    }
  }

  const json = {
    /** Validate. Returns {ok:true} or {ok:false, error:{message,position,line,column}}. */
    validate: function (text) {
      const r = run(text, '');
      return r.ok ? { ok: true, error: null } : { ok: false, error: r.error };
    },
    /** Pretty-print. `indent` is a number of spaces (0-8) or 'tab'. */
    format: function (text, indent) {
      return run(text, indent === undefined ? '  ' : indentString(indent));
    },
    /** Remove all insignificant whitespace. */
    minify: function (text) { return run(text, ''); },
    lineColumn: lineColumn,
    /**
     * A one-line excerpt of the line holding an error, with a caret offset,
     * for display under the error message: {text, caret}.
     */
    errorContext: function (text, error) {
      const lines = String(text).split('\n');
      let line = (lines[error.line - 1] || '').replace(/\r$/, '');
      let caret = Math.max(0, error.column - 1);
      const width = 90;
      let prefix = '';
      if (line.length > width) {
        const from = Math.max(0, Math.min(caret - 30, line.length - width));
        if (from > 0) prefix = '…';
        line = prefix + line.slice(from, from + width) + (from + width < line.length ? '…' : '');
        caret = caret - from + prefix.length;
      }
      return { text: line.replace(/\t/g, ' '), caret: caret };
    }
  };

  /* ------------------------------------------------------------------ */
  /* Misc                                                                */
  /* ------------------------------------------------------------------ */

  /** Human size for display, IEC (KiB, MiB...) so it matches how files are usually reported. */
  function formatBytes(n) {
    if (!Number.isFinite(n) || n < 0) return 'unknown';
    if (n < 1024) return n + ' B';
    const names = ['KiB', 'MiB', 'GiB', 'TiB', 'PiB'];
    let v = n;
    let i = -1;
    do { v /= 1024; i++; } while (v >= 1024 && i < names.length - 1);
    return (v >= 100 ? v.toFixed(0) : v >= 10 ? v.toFixed(1) : v.toFixed(2)) + ' ' + names[i];
  }

  /* ---------------------------------------------------------------- */
  /* Notes: the same "ecu-notes" export format as `ecu notes export`.   */
  /* Nothing is stored in the browser; notes live on the ECU drive.     */
  /* ---------------------------------------------------------------- */
  const notes = (function () {
    const FORMAT = 'ecu-notes';
    const VERSION = 1;
    const MAX_NOTE = 1024 * 1024; // same 1 MiB limit as the CLI
    const RESERVED = ['con', 'prn', 'aux', 'nul'].concat(
      [1, 2, 3, 4, 5, 6, 7, 8, 9].map(function (n) { return 'com' + n; }),
      [1, 2, 3, 4, 5, 6, 7, 8, 9].map(function (n) { return 'lpt' + n; }));

    /** Same rules as ecu-core's slugify: letters/digits joined by '-', max 60. */
    function slugify(title) {
      let s = '';
      for (const ch of String(title).toLowerCase()) {
        if (/[\p{Alphabetic}\p{N}]/u.test(ch)) s += ch;
        else if (s && s[s.length - 1] !== '-') s += '-';
      }
      s = Array.from(s.replace(/-+$/, '')).slice(0, 60).join('').replace(/-+$/, '');
      if (!s) s = 'note';
      if (RESERVED.indexOf(s) >= 0) s = 'note-' + s;
      return s;
    }

    function validId(id) {
      if (typeof id !== 'string' || !id || Array.from(id).length > 70) return false;
      if (!/^[\p{Alphabetic}\p{N}][\p{Alphabetic}\p{N}-]*$/u.test(id)) return false;
      // Windows device names cannot be file names (same rule as the CLI).
      return !/^(con|prn|aux|nul|(com|lpt)[1-9\u00b9\u00b2\u00b3])$/i.test(id);
    }

    function titleOf(body, id) {
      const first = String(body).split('\n').map(function (l) { return l.trim(); }).find(function (l) { return l; });
      if (!first) return id;
      if (first[0] === '#') return first.replace(/^#+/, '').trim();
      return Array.from(first).slice(0, 80).join('');
    }

    /** Parse an export file. Returns {ok:true, notes, skipped} or {ok:false, error}. */
    function parseExport(text) {
      let doc;
      try { doc = JSON.parse(text); } catch (e) { return { ok: false, error: 'not a JSON file' }; }
      if (!doc || doc.format !== FORMAT) return { ok: false, error: 'not an ECU notes export (format must be "ecu-notes")' };
      if (typeof doc.version !== 'number' || doc.version > VERSION) return { ok: false, error: 'unsupported export version ' + doc.version };
      if (!Array.isArray(doc.notes)) return { ok: false, error: 'export has no notes list' };
      const out = [];
      const seen = new Set(); // not a plain object: ids like 'constructor' must not collide
      let skipped = 0;
      doc.notes.forEach(function (n) {
        if (!n || typeof n.body !== 'string' || n.body.length > MAX_NOTE) { skipped++; return; }
        const title = typeof n.title === 'string' && n.title.trim() ? n.title : titleOf(n.body, 'note');
        let id = validId(n.id) ? n.id : slugify(title);
        let base = id, k = 2;
        while (seen.has(id)) { id = base + '-' + k; k++; }
        seen.add(id);
        out.push({ id: id, title: titleOf(n.body, id) || title, modified: Number(n.modified) || 0, body: n.body });
      });
      return { ok: true, notes: out, skipped: skipped };
    }

    /** Serialize notes to the export format (same shape the CLI writes). */
    function serialize(list) {
      return JSON.stringify({
        format: FORMAT,
        version: VERSION,
        notes: list.map(function (n) { return { id: n.id, title: titleOf(n.body, n.id), modified: n.modified || 0, body: n.body }; })
      }, null, 2);
    }

    /** New note with a unique id; body gets a "# Title" heading like the CLI. */
    function create(list, title, body, nowSecs) {
      const t = String(title).trim();
      if (!t) throw new Error('a note needs a title');
      const base = slugify(t);
      let id = base, k = 2;
      const ids = new Set(list.map(function (n) { return n.id; }));
      while (ids.has(id)) { id = base + '-' + k; k++; }
      const text = String(body || '').trim();
      const note = { id: id, title: t, modified: nowSecs || 0, body: '# ' + t + '\n' + (text ? '\n' + text + '\n' : '') };
      return list.concat([note]);
    }

    /** Case-insensitive filter on title and body. */
    function search(list, query) {
      const q = String(query || '').toLowerCase().trim();
      if (!q) return list.slice();
      return list.filter(function (n) { return n.title.toLowerCase().indexOf(q) >= 0 || n.body.toLowerCase().indexOf(q) >= 0; });
    }

    return { FORMAT: FORMAT, VERSION: VERSION, slugify: slugify, validId: validId, titleOf: titleOf,
      parseExport: parseExport, serialize: serialize, create: create, search: search };
  })();

  const api = { version: '1.1.0', sha256: sha256, digest: digest, units: units, json: json, notes: notes, formatBytes: formatBytes };

  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  if (root) {
    root.ECU = root.ECU || {};
    for (const k in api) root.ECU[k] = api[k];
  }
})(typeof window !== 'undefined' ? window : typeof self !== 'undefined' ? self : undefined);
