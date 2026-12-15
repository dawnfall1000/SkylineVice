// Local maintainer command. Public builds need only the committed data.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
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
for (const [script, ...args] of [['import-renderer', dir], ['import-ida-names'], ['build-data', '--check']])
  execFileSync(process.execPath, [`scripts/${script}.mjs`, ...args], { stdio: 'inherit' });
