'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const nodeCrypto = require('node:crypto');
const ECU = require('../js/lib.js');
const { sha256 } = ECU;

const enc = (s) => new TextEncoder().encode(s);

test('sha256: empty input', () => {
  assert.equal(sha256.init().digestHex(), 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855');
  assert.equal(sha256.hashHex(new Uint8Array(0)), 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855');
});

test('sha256: "abc"', () => {
  const st = sha256.init();
  sha256.update(st, enc('abc'));
  assert.equal(sha256.digestHex(st), 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
});

test('sha256: 448-bit NIST vector (padding spills into a second block)', () => {
  assert.equal(
    sha256.hashStringHex('abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq'),
    '248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1'
  );
});

test('sha256: 1,000,000 x "a" fed in 1000-byte chunks', () => {
  const st = sha256.init();
  const chunk = new Uint8Array(1000).fill(0x61);
  for (let i = 0; i < 1000; i++) st.update(chunk);
  assert.equal(st.digestHex(), 'cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0');
});

test('sha256: 1,000,000 x "a" in one call and in awkward chunk sizes', () => {
  const all = new Uint8Array(1000000).fill(0x61);
  const want = 'cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0';
  assert.equal(sha256.hashHex(all), want);
  for (const size of [1, 7, 63, 64, 65, 4093, 65536]) {
    const st = sha256.init();
    for (let off = 0; off < all.length; off += size) st.update(all.subarray(off, off + size));
    assert.equal(st.digestHex(), want, 'chunk size ' + size);
  }
});

test('sha256: matches node:crypto for every length 0..200 and random chunking', () => {
  for (let len = 0; len <= 200; len++) {
    const data = nodeCrypto.randomBytes(len);
    const want = nodeCrypto.createHash('sha256').update(data).digest('hex');
    const st = sha256.init();
    let off = 0;
    while (off < len) {
      const n = 1 + Math.floor(Math.random() * 70);
      st.update(new Uint8Array(data.buffer, data.byteOffset + off, Math.min(n, len - off)));
      off += n;
    }
    assert.equal(st.digestHex(), want, 'length ' + len);
  }
});

test('sha256: large random buffer matches node:crypto (all byte values, high bits set)', () => {
  const data = nodeCrypto.randomBytes(3 * 1024 * 1024 + 17);
  const want = nodeCrypto.createHash('sha256').update(data).digest('hex');
  assert.equal(sha256.hashHex(data), want);
});

test('sha256: UTF-8 strings', () => {
  const s = 'Héllo, Ωorld — 鷲';
  assert.equal(sha256.hashStringHex(s), nodeCrypto.createHash('sha256').update(s, 'utf8').digest('hex'));
});

test('sha256: digestHex is idempotent, update after digest throws, reset reuses', () => {
  const st = sha256.init().update(enc('abc'));
  const a = st.digestHex();
  assert.equal(st.digestHex(), a);
  assert.throws(() => st.update(enc('x')), /digest already taken/);
  st.reset().update(enc('abc'));
  assert.equal(st.digestHex(), a);
});

test('sha256: accepts ArrayBuffer and typed-array views, rejects other input', () => {
  const want = 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad';
  assert.equal(sha256.init().update(enc('abc').buffer).digestHex(), want);
  const padded = new Uint8Array([9, 9, 0x61, 0x62, 0x63, 9]);
  assert.equal(sha256.init().update(padded.subarray(2, 5)).digestHex(), want);
  assert.throws(() => sha256.init().update('abc'), TypeError);
});

test('digest.normalize: bare, prefixed, sha256sum and Get-FileHash formats', () => {
  const h = 'BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD';
  const l = h.toLowerCase();
  assert.equal(ECU.digest.normalize(h), l);
  assert.equal(ECU.digest.normalize('  ' + l + '\n'), l);
  assert.equal(ECU.digest.normalize('sha256:' + l), l);
  assert.equal(ECU.digest.normalize(l + ' *abc.txt'), l);
  assert.equal(ECU.digest.normalize('Algorithm       Hash\n---------       ----\nSHA256          ' + h + '       C:\\x\\abc.txt'), l);
  assert.equal(ECU.digest.normalize('ba7816bf 8f01cfea 414140de 5dae2223 b00361a3 96177a9c b410ff61 f20015ad'), l);
  assert.equal(ECU.digest.normalize('not a hash'), '');
  assert.equal(ECU.digest.normalize(l.slice(1)), '');
  assert.equal(ECU.digest.normalize(l + '0'), '');
});

test('digest.compare: empty / invalid / match / mismatch', () => {
  const l = 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad';
  assert.equal(ECU.digest.compare(l, ''), 'empty');
  assert.equal(ECU.digest.compare(l, '   '), 'empty');
  assert.equal(ECU.digest.compare(l, 'xyz'), 'invalid');
  assert.equal(ECU.digest.compare(l, l.toUpperCase()), 'match');
  assert.equal(ECU.digest.compare(l, 'a' + l.slice(1)), 'mismatch');
});
