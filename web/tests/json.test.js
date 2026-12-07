'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { json } = require('../js/lib.js');

const err = (text) => {
  const r = json.validate(text);
  assert.equal(r.ok, false, 'expected invalid: ' + JSON.stringify(text));
  return r.error;
};

test('validate: accepts valid documents', () => {
  for (const ok of ['0', '-0', '1.5e+10', '"x"', 'true', 'false', 'null', '[]', '{}', ' [1, 2 ,3] ',
    '{"a":{"b":[1,{"c":null}]},"d":"\\u00e9\\n\\"\\\\\\/"}', '\ufeff{"bom":true}', '[1E5,-0.0,0.5]']) {
    assert.equal(json.validate(ok).ok, true, ok);
  }
});

test('validate: agrees with JSON.parse on a battery of inputs', () => {
  const samples = ['', ' ', '{', '}', '[', ']', '[1,]', '{"a":1,}', '{a:1}', "{'a':1}", '[01]', '[1.]', '[.5]', '[+1]',
    '[1e]', '"abc', '"a\tb"', '"\\x"', '"\\u12"', 'tru', 'nul', 'True', 'NaN', 'undefined', '[1 2]', '{"a" 1}',
    '{"a":1 "b":2}', '1 2', '[]]', '// c\n1', '{"a":}', '[,1]', '-', '--1', '"\u2028"', '[1,2', '{"a":[1,{"b":2}}]'];
  for (const s of samples) {
    let native = true;
    try { JSON.parse(s); } catch { native = false; }
    assert.equal(json.validate(s).ok, native, JSON.stringify(s));
  }
});

test('errors: line and column are 1-based and point at the offending character', () => {
  let e = err('{"a": 1,\n  "b": ,\n  "c": 3}');
  assert.deepEqual([e.line, e.column], [2, 8]);
  assert.match(e.message, /Unexpected ','/);

  e = err('[1, 2, x]');
  assert.deepEqual([e.line, e.column, e.position], [1, 8, 7]);

  e = err('{\n\t"a": tru\n}');
  assert.equal(e.line, 2);
  assert.equal(e.column, 7);
  assert.match(e.message, /did you mean 'true'/);
});

test('errors: CRLF line endings count as one line break', () => {
  const e = err('{\r\n  "a": 1,\r\n  "b" 2\r\n}');
  assert.deepEqual([e.line, e.column], [3, 7]);
  assert.match(e.message, /':'/);
});

test('errors: trailing commas get a helpful message', () => {
  let e = err('[1, 2,]');
  assert.match(e.message, /Trailing comma/);
  assert.deepEqual([e.line, e.column], [1, 7]);
  e = err('{"a": 1,}');
  assert.match(e.message, /Trailing comma/);
  assert.deepEqual([e.line, e.column], [1, 9]);
});

test('errors: end of input, empty input, trailing garbage', () => {
  let e = err('{"a": [1, 2');
  assert.match(e.message, /end of input/);
  assert.deepEqual([e.line, e.column], [1, 12]);
  e = err('');
  assert.match(e.message, /empty/);
  assert.deepEqual([e.line, e.column], [1, 1]);
  e = err('{"a":1} x');
  assert.match(e.message, /after the end/);
  assert.equal(e.column, 9);
});

test('errors: strings', () => {
  let e = err('{"a": "abc\n}');
  assert.match(e.message, /control character/i);
  assert.deepEqual([e.line, e.column], [1, 11]);
  e = err('["abc');
  assert.match(e.message, /Unterminated string/);
  assert.deepEqual([e.line, e.column], [1, 2]);
  e = err('["a\\qb"]');
  assert.match(e.message, /Invalid escape/);
  e = err('["\\u12G4"]');
  assert.match(e.message, /\\u/);
});

test('errors: numbers', () => {
  assert.match(err('[01]').message, /Leading zeros/);
  assert.match(err('[1.]').message, /decimal point/);
  assert.match(err('[1e+]').message, /exponent/);
  assert.match(err('[-]').message, /Invalid number/);
});

test('errors: nesting limit does not blow the stack', () => {
  const deep = '['.repeat(5000) + ']'.repeat(5000);
  const e = err(deep);
  assert.match(e.message, /too deep/);
  const ok = '['.repeat(900) + ']'.repeat(900);
  assert.equal(json.validate(ok).ok, true);
});

test('format: pretty-prints with 2, 4 and tab indents', () => {
  const src = '{"a":[1,2,{"b":null}],"c":{},"d":[],"e":"x"}';
  const two = json.format(src, 2);
  assert.equal(two.ok, true);
  assert.equal(two.text, JSON.stringify(JSON.parse(src), null, 2));
  assert.equal(json.format(src, 4).text, JSON.stringify(JSON.parse(src), null, 4));
  assert.equal(json.format(src, 'tab').text, JSON.stringify(JSON.parse(src), null, '\t'));
  assert.equal(json.format(src).text, two.text);
});

test('format: output is itself valid and idempotent', () => {
  const src = '  {"k" :  [ 1 ,\n2 , {"z":true} ]  }  ';
  const once = json.format(src, 2).text;
  assert.equal(json.validate(once).ok, true);
  assert.equal(json.format(once, 2).text, once);
});

test('minify: strips whitespace but nothing else', () => {
  const src = '{\n  "a" : [ 1, 2 , 3 ],\n  "s": "keep  these   spaces",\n  "n": null\n}';
  assert.equal(json.minify(src).text, '{"a":[1,2,3],"s":"keep  these   spaces","n":null}');
  assert.equal(json.minify('  [ ]  ').text, '[]');
});

test('format/minify preserve number literals, escapes and key order exactly', () => {
  const src = '{"b":1,"2":9007199254740993,"1":1.0e+2,"a":"\\u00e9\\/","big":123456789012345678901234567890,"neg0":-0.0}';
  const min = json.minify(src).text;
  assert.equal(min, src); // JSON.parse + stringify would reorder "1"/"2", round the big ints and drop escapes
  assert.equal(json.minify(json.format(src, 4).text).text, src);
});

test('format/minify surface the same error object as validate', () => {
  const bad = '{"a": }';
  const v = json.validate(bad).error;
  for (const r of [json.format(bad, 2), json.minify(bad)]) {
    assert.equal(r.ok, false);
    assert.equal(r.text, '');
    assert.deepEqual([r.error.line, r.error.column, r.error.message], [v.line, v.column, v.message]);
  }
});

test('lineColumn and errorContext', () => {
  assert.deepEqual(json.lineColumn('ab\ncd', 0), { line: 1, column: 1 });
  assert.deepEqual(json.lineColumn('ab\ncd', 4), { line: 2, column: 2 });
  assert.deepEqual(json.lineColumn('ab\ncd', 5), { line: 2, column: 3 });
  const text = '{\n  "a": ,\n}';
  const e = json.validate(text).error;
  const ctx = json.errorContext(text, e);
  assert.equal(ctx.text, '  "a": ,');
  assert.equal(ctx.text[ctx.caret], ',');
  const long = '[' + '1,'.repeat(200) + 'x]';
  const le = json.validate(long).error;
  const lc = json.errorContext(long, le);
  assert.ok(lc.text.length <= 95);
  assert.equal(lc.text[lc.caret], 'x');
});
