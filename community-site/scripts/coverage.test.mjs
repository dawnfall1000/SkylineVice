import assert from 'node:assert/strict';
import test from 'node:test';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { attachCoverage } from './coverage.mjs';

test('documentation follows the exact entry, site, retained target or caller block', t => {
  const root = mkdtempSync(join(tmpdir(), 'coverage-'));
  t.after(() => rmSync(root, {recursive: true, force: true}));
  const dir = join(root, 'data/coverage');
  mkdirSync(dir, {recursive:true});
  const use = {role:'Move bytes', inputs:'Source range', outputs:'Updated destination'};
  const entry = (id, va, hook) => ({
    id, kind: id === 'site' ? 'site' : 'function', locate:{addresses:{test:{va:'0x' + va}}},
    use: hook ? {...use, implementation:'owner.rs'} : undefined,
  });
  const entries = [entry('caller','00000001',true), entry('target','00000002',true),
    entry('site','00000003',true), entry('block','00000004'), entry('retained','00000005')];
  const save = inputs => writeFileSync(join(dir,'a.json'), JSON.stringify(
    ['0x00000004','0x00000005'].map(va => ({...use, inputs, va, source:'rules.tsv'}))));
  const rows = ['caller-entry-cut','callee-entry-cut','site-arm','caller-block-cut',
    'callee-covered-inside','callee-stock-ok','callee-stock-guard','UNCOVERED'].map((status,i) =>
    [String(i+1).padStart(8,'0'), i < 3 ? '00000001' : '00000004', i < 3 ? '00000002' : '00000005', 'call', status]);
  const check = () => attachCoverage(root, {build:'test',groups:{group:rows}}, entries, false);
  save(use.inputs);
  assert.deepEqual(Object.values(check()), ['caller','target','site','block','retained','retained','retained']);
  assert.equal(entries[3].use.implementation, undefined);
  assert.deepEqual(entries[3].rendererCalls[1].sites, ['0x00000005','0x00000006','0x00000007']);
  entries[1].use.role = null;
  assert.throws(check, /missing role for target/);
  entries[1].use.role = use.role;
  save(' ');
  assert.throws(check, /missing inputs/);
  save(use.inputs);
  entries[2].use.outputs = null;
  assert.throws(check, /missing outputs/);
  entries[2].use.outputs = use.outputs;
  rows[7][4] = 'unrecognized';
  assert.throws(check, /Unknown coverage rule/);
});
