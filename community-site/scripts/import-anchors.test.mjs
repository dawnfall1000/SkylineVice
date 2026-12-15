import assert from 'node:assert/strict';
import test from 'node:test';
import { importAnchors } from './import-anchors.mjs';

const funcs = [[0x10, 0x20], [0x20, 0x30], [0x40, 0x50]];
const census = (...rows) => ['site\timport\tmodule\tpatched_today', ...rows.map(([va, name]) =>
  `${va.toString(16).padStart(8, '0')}\t${name}\tgrcore\t`), ''].join('\r\n');

test('locates both the function and the exact tail jump', () => {
  const anchors = importAnchors(census([0x21, 'sceAgcA (tail)']), funcs);
  assert.deepEqual(anchors.map((a) => a.va), [0x20, 0x21]);
  assert.equal(anchors[0].type, 'import-call');
  assert.match(anchors[1].steps.at(-1), /tail jump/);
});

test('calls and tail jumps to the same import do not distinguish two callers', () => {
  assert.deepEqual(importAnchors(census([0x11, 'A'], [0x21, 'A (tail)']), funcs), []);
});

test('combines imports across the census and never selects a repeated site by ordinal', () => {
  const rows = census([0x41, 'B'], [0x11, 'A'], [0x12, 'A'], [0x13, 'B'], [0x21, 'A'], [0x22, 'A']);
  const anchors = importAnchors(rows, funcs);
  assert.deepEqual(anchors.map((a) => a.va), [0x10, 0x13]);
  assert.match(anchors[0].steps[1], /A × 2, B × 1/);
});

test('unmapped or overlapping sites cannot make an import look unique', () => {
  assert.deepEqual(importAnchors(census([0x11, 'A'], [0x30, 'A']), funcs), []);
  assert.deepEqual(importAnchors(census([0x11, 'A'], [0x42, 'A']), [...funcs, [0x41, 0x48]]), []);
});

test('a reference at a function boundary belongs to its new entry exactly once', () => {
  assert.deepEqual(importAnchors(census([0x20, 'A']), funcs).map((a) => a.va), [0x20]);
});

test('a corrupt or duplicated site cannot silently distort the counts', () => {
  assert.throws(() => importAnchors(census([0x11, 'A'], [0x11, 'A']), funcs), /Duplicate/);
  assert.throws(() => importAnchors(census([0x11, '']), funcs), /Invalid/);
});
