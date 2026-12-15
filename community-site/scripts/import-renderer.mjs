import { createHash } from 'node:crypto';
import { readFileSync, statSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';

if (!process.argv[2]) throw Error('Pass the PS5 1.00 boundary report directory');
const dir = resolve(process.argv[2]);
const report = JSON.parse(readFileSync(join(dir, 'boundary.json'), 'utf8'));
const path = join(dir, 'edges.tsv');
const edges = readFileSync(path, 'utf8');
const inventory = readFileSync(new URL('../../docs/engine/renderer-boundary/boundary_edges.tsv', import.meta.url), 'utf8').replaceAll('\r\n', '\n');
const hash = text => createHash('sha256').update(text).digest('hex');
if (hash(edges) !== report.report_sha256['edges.tsv'] || hash(inventory) !== report.inventory_sha256)
  throw Error('Report and boundary inventory must match');

const rows = text => text.trimEnd().split(/\r?\n/).slice(1).map(line => line.split('\t'));
const names = {};
const sites = new Map();
for (const [caller, from, , site, kind, target, to, group] of rows(inventory)) {
  if (sites.has(site)) throw Error('Duplicate site ' + site);
  sites.set(site, { caller, target, kind, group });
  names[caller] = from;
  names[target] = to;
}
const groups = {};
// Inventory labels predate some canonical renames. Keep the original edge identities.
for (const [va, label, kind] of rows(readFileSync(new URL('../../_decomp-text/ps5-retail/names.tsv', import.meta.url), 'utf8'))) {
  if (kind === 'function' && Object.hasOwn(names, va)) names[va] = label;
}
const counts = {};
for (const [caller, site, target, kind, status] of rows(edges)) {
  const match = sites.get(site);
  if (!match || match.caller !== caller || match.target !== target || match.kind !== kind)
    throw Error('Unknown or mismatched edge ' + site);
  sites.delete(site);
  (groups[match.group] ??= []).push([site, caller, target, kind, status]);
  counts[status] = (counts[status] ?? 0) + 1;
}
if (sites.size || !Object.keys(counts).length || Object.keys({...counts, ...report.statuses}).some(k => counts[k] !== report.statuses[k]))
  throw Error('Incomplete boundary scan');
const snapshot = {
  build: 'ps5-1.00', scan: basename(dir), date: statSync(path).mtime.toISOString().slice(0, 10),
  staged: report.staged_sha256, names, groups,
};
writeFileSync(new URL('../data/renderer.json', import.meta.url), JSON.stringify(snapshot) + '\n');
console.log(snapshot.scan, counts);
