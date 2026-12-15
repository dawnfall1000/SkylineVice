import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { loadContracts } from './contracts.mjs';

test('contracts use unique numeric VAs and repository source files', t => {
  const parent = mkdtempSync(join(tmpdir(), 'map-contract-'));
  t.after(() => rmSync(parent, {recursive:true, force:true}));
  const root = join(parent, 'site');
  const dir = join(root, 'data/contracts');
  mkdirSync(dir, {recursive:true});
  writeFileSync(join(parent, 'handler.rs'), '');
  const row = {va:'0x000010AB',role:'Select a view',inputs:'View index',outputs:'Selected view',source:'handler.rs'};
  const write = rows => writeFileSync(join(dir,'a.json'), JSON.stringify(rows));
  write([row]);
  assert.equal(loadContracts(root).get(0x10ab).implementation, row.source);
  write([{...row, kind:'site'}]);
  const site = loadContracts(root).get(0x10ab);
  assert.equal(site.implementation, undefined);
  assert.equal(site.inputs, row.inputs);
  write([{...row, kind:'typo'}]);
  assert.throws(() => loadContracts(root), /invalid contract kind/);
  write([row, {...row, va:row.va.toLowerCase()}]);
  assert.throws(() => loadContracts(root), /duplicate/);
  for (const field of ['role','inputs','outputs','source']) {
    write([{...row,[field]:' '}]);
    assert.throws(() => loadContracts(root), /missing/);
  }
  for (const source of ['missing.rs', '../handler.rs', '/handler.rs']) {
    write([{...row,source}]);
    assert.throws(() => loadContracts(root), /invalid source/);
  }
});
