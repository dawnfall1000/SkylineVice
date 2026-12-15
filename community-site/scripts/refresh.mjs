// Local maintainer command. Public builds need only the committed data.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { parse } from 'yaml';
import { importAnchors } from './import-anchors.mjs';
import { resolve, join } from 'node:path';

const dir = resolve(process.argv[2] ?? '../target/community-coverage');
const baseline = resolve('../target/ps5-boot-current/retail.exe');
const stage = resolve('../target/stage/retail.exe');
const digest = file => createHash('sha256').update(readFileSync(file)).digest('hex');
execFileSync('py', ['-3.12', '-B', '../tools/census/boundary_coverage.py', baseline, stage, dir],
  { stdio: ['ignore', 'ignore', 'inherit'] });
const receipt = JSON.parse(readFileSync(join(dir, 'boundary.json'), 'utf8'));
if (digest(stage) !== receipt.staged_sha256 || digest(baseline) !== receipt.baseline_sha256)
  throw Error('PE changed during census');
const curated = readdirSync('data/entries').filter(f => f.endsWith('.yaml'))
  .flatMap(f => parse(readFileSync(join('data/entries', f), 'utf8')))
  .filter(e => ['function', 'site'].includes(e.kind))
  .map(e => Number(e.locate.addresses['ps5-1.00']?.va)).filter(Number.isInteger);
const hooks = join(dir, 'hooks.json');
execFileSync('py', ['-3.12', '-B', 'scripts/hook-anchors.py', baseline, stage, dir, hooks, JSON.stringify(curated)]);
const evidence = JSON.parse(readFileSync(hooks, 'utf8'));
const funcs = readFileSync('../target/rmap/modules/dump/funcs.tsv', 'utf8').trim().split(/\r?\n/)
  .map(l => l.split('\t').slice(0, 2).map(s => parseInt(s, 16))).sort((a,b) => a[0]-b[0]);
evidence.anchors = [
  ...JSON.parse(execFileSync('py', ['-3.12', '-B', 'scripts/stock-anchors.py'], { encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 })),
  ...JSON.parse(execFileSync('py', ['-3.12', '-B', 'scripts/scheduler-anchors.py'], { encoding: 'utf8' })),
  ...importAnchors(readFileSync('../target/rdecomp/agc-callsites.tsv', 'utf8'), funcs),
];
writeFileSync('data/anchors.json', JSON.stringify(evidence, null, 2) + '\n');
for (const [script, ...args] of [['import-renderer', dir], ['import-ida-names'], ['build-data', '--check', '--refresh-anchors']])
  execFileSync(process.execPath, [`scripts/${script}.mjs`, ...args], { stdio: 'inherit' });
