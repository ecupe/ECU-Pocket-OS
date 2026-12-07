'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { notes } = require('../js/lib.js');

test('slugify matches the CLI rules', () => {
  assert.equal(notes.slugify('Proxmox: VLAN setup!'), 'proxmox-vlan-setup');
  assert.equal(notes.slugify('Configuración Ñandú'), 'configuración-ñandú');
  assert.equal(notes.slugify('   '), 'note');
  assert.equal(notes.slugify('CON'), 'note-con');
  assert.equal(Array.from(notes.slugify('x'.repeat(100))).length, 60);
});

test('ids: letters, digits and dashes only', () => {
  assert.equal(notes.validId('home-lab-2'), true);
  for (const bad of ['', '../x', 'a/b', '-x', 'a.b', 'a b', 5]) assert.equal(notes.validId(bad), false, String(bad));
});

test('parseExport reads a CLI export and sanitises hostile ids', () => {
  const doc = JSON.stringify({ format: 'ecu-notes', version: 1, notes: [
    { id: 'home-lab', title: 'Home lab', modified: 1, body: '# Home lab\n\npve\n' },
    { id: '../../evil', title: 'Evil note', body: 'x' },
    { id: 'home-lab', title: 'Dup', body: '# Dup\n' },
    { id: 'big', title: 'Big', body: 'x'.repeat(1024 * 1024 + 1) },
    { id: 'nobody' }
  ] });
  const r = notes.parseExport(doc);
  assert.equal(r.ok, true);
  assert.deepEqual(r.notes.map((n) => n.id), ['home-lab', 'evil-note', 'home-lab-2']);
  assert.equal(r.skipped, 2);
  assert.equal(r.notes[0].title, 'Home lab');
});

test('parseExport rejects other files', () => {
  assert.equal(notes.parseExport('not json').ok, false);
  assert.equal(notes.parseExport('{"format":"other","version":1,"notes":[]}').ok, false);
  assert.equal(notes.parseExport('{"format":"ecu-notes","version":99,"notes":[]}').ok, false);
  assert.equal(notes.parseExport('{"format":"ecu-notes","version":1}').ok, false);
});

test('create + serialize round-trips through parseExport', () => {
  let list = notes.create([], 'Home lab', 'pve at .10', 1700000000);
  list = notes.create(list, 'Home lab', '', 1700000001);
  assert.deepEqual(list.map((n) => n.id), ['home-lab', 'home-lab-2']);
  assert.equal(list[0].body, '# Home lab\n\npve at .10\n', 'same layout as `ecu notes new`');
  const back = notes.parseExport(notes.serialize(list));
  assert.equal(back.ok, true);
  assert.deepEqual(back.notes.map((n) => n.body), list.map((n) => n.body));
  assert.throws(() => notes.create([], '  ', ''));
});

test('search is case-insensitive over title and body', () => {
  const list = notes.create(notes.create([], 'Servers', 'Proxmox on 10'), 'Other', 'nothing');
  assert.equal(notes.search(list, 'PROXMOX').length, 1);
  assert.equal(notes.search(list, 'other').length, 1);
  assert.equal(notes.search(list, '').length, 2);
});

test('ids that are Object.prototype names round-trip unchanged', () => {
  const doc = JSON.stringify({ format: 'ecu-notes', version: 1, notes: [
    { id: 'constructor', title: 'C', body: '# C\n' }, { id: 'tostring', title: 'T', body: '# T\n' }] });
  assert.deepEqual(notes.parseExport(doc).notes.map((n) => n.id), ['constructor', 'tostring']);
  assert.equal(notes.create([], 'constructor', '')[0].id, 'constructor');
});

test('reserved Windows device names are not valid ids', () => {
  for (const bad of ['con', 'NUL', 'com1', 'lpt9', 'com¹']) assert.equal(notes.validId(bad), false, bad);
  assert.equal(notes.validId('console'), true);
});

