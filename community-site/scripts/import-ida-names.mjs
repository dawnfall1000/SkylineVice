// Bulk import of the analyst name list into entries.
//   node scripts/import-ida-names.mjs [--names <IDA-Names file>] [--rmap <rmap modules dir>]
// Writes data/entries/imported/<module>.yaml and data/tables/generated-labels.yaml.
// Rerunnable: it only ever replaces those two outputs. Hand-written entries in
// data/entries/*.yaml win; an address they already cover is not imported again.
import { readFileSync, readdirSync, writeFileSync, mkdirSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse, stringify } from 'yaml';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const arg = (flag, fallback) => { const i = process.argv.indexOf(flag); return i > 0 ? process.argv[i + 1] : fallback; };
const namesPath = arg('--names', join(root, '..', '_decomp-text', 'ps5-retail', 'names.tsv'));
const rmap = arg('--rmap', join(root, '..', 'target', 'rmap', 'modules'));

const BUILD = 'ps5-1.00';
const TEXT_END = 0x08f692dc; // end of .text including import stubs, for this build
const hex = (n) => '0x' + n.toString(16).toUpperCase().padStart(8, '0');
const lines = (p) => readFileSync(p, 'utf8').split(/\r?\n/).filter(Boolean);

// Promote mechanical labels with concrete anchor evidence to searchable entries.
const proof = JSON.parse(readFileSync(join(root, 'data/anchors.json'), 'utf8'));
const located = new Set([...proof.hooks, ...proof.anchors].map(a => a.va));
const GENERATED = [
  { rule: 'agc-shader-blob', re: /^agc_(header|code|sample|query)_/, description: 'Embedded shader headers and code blobs, named from the registration tables.' },
  { rule: 'import-call-site', re: /^(call|tail_jump|plt|reference)_/, description: 'Call sites of platform imports, named after the import.' },
  { rule: 'slot-descriptor-read', re: /^f_table_slot_descriptor_read_/, description: 'Reads of the descriptor slot table.' },
  { rule: 'jump-table', re: /^(jpt|def)_/, description: 'Switch jump tables and their default targets.' },
];

// ---- inputs ----
const source = lines(namesPath);
const canonical = source[0] === 'va\tname\tkind';
const names = canonical ? source.slice(1).map((line, i) => {
  const [addr, name, kind, extra] = line.split('\t');
  if (!/^[0-9A-Fa-f]{8}$/.test(addr) || !name || !['code', 'function', 'data'].includes(kind) || extra !== undefined)
    throw Error(`Invalid canonical label on line ${i + 2}`);
  return { va: parseInt(addr, 16), name, kind };
}) : source.map((l) => l.match(/^(0x[0-9A-Fa-f]{8})\s+(\S+)$/)).filter(Boolean).map((m) => ({ va: parseInt(m[1]), name: m[2] }));
if (!names.length) throw Error('Empty name import');
const funcs = lines(join(rmap, 'dump', 'funcs.tsv')).map((l) => l.split('\t')).map((c) => [parseInt(c[0], 16), parseInt(c[1], 16)]).sort((a, b) => a[0] - b[0]);
const ranges = lines(join(rmap, 'ranges.tsv')).slice(1).map((l) => l.split('\t')).map((c) => [parseInt(c[0], 16), parseInt(c[1], 16), c[2]]);
const { libraries, modules } = parse(readFileSync(join(root, 'data/modules.yaml'), 'utf8'));
const moduleIds = new Set(modules.map((m) => m.id));

function containing(table, va) {
  let lo = 0, hi = table.length - 1, hit = -1;
  while (lo <= hi) { const mid = (lo + hi) >> 1; if (table[mid][0] <= va) { hit = mid; lo = mid + 1; } else hi = mid - 1; }
  return hit >= 0 && va < table[hit][1] ? table[hit] : null;
}

// ---- hand-written entries take precedence ----
const curatedVa = new Map();
const usedNames = new Set();
const usedIds = new Set();
for (const f of readdirSync(join(root, 'data/entries')).filter((f) => f.endsWith('.yaml'))) {
  for (const e of parse(readFileSync(join(root, 'data/entries', f), 'utf8'))) {
    usedNames.add(e.name); usedIds.add(e.id);
    const va = e.locate?.addresses?.[BUILD]?.va;
    if (va) curatedVa.set(parseInt(va), e.id);
  }
}

// ---- naming ----
// Public names drop the "Retail" marker: every name here is from the retail build.
function publicName(name) {
  const s = name.replace(/^([gk])_retail([A-Z])/, (_, p, c) => `${p}_${c.toLowerCase()}`).replace(/Retail/g, '');
  return /^[A-Za-z]/.test(s) ? s : name;
}
const kebab = (s) => s.replace(/([a-z0-9])([A-Z])/g, '$1-$2').replace(/([A-Z]+)([A-Z][a-z])/g, '$1-$2').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '');
const PREFIX = { function: 'fn', site: 'site', data: 'data', vtable: 'vt', table: 'tbl' };
const MODULE_MAP = { 'unknown-renderer': 'renderer-unsplit' };

// Renderer cuts can occur at instructions without a canonical label.
const named = new Set(names.map(n => n.va));
const renderer = JSON.parse(readFileSync(join(root, 'data/renderer.json'), 'utf8'));
const installed = new Set(proof.hooks.map(h => h.va));
for (const [site, caller, target, , status] of Object.values(renderer.groups).flat()) {
  const addr = {'site-arm':site, 'caller-entry-cut':caller, 'callee-entry-cut':target}[status];
  if (!addr) continue;
  const va = parseInt(addr, 16);
  if (!installed.has(va)) throw Error('Missing installed hook at ' + addr);
  if (named.has(va)) continue;
  const atSite = status === 'site-arm';
  const label = atSite ? 'Call_' + renderer.names[target] : renderer.names[addr];
  names.push({va, name: label + '_' + addr, kind: atSite ? 'code' : 'function'});
  named.add(va);
}

// ---- classify ----
const tables = GENERATED.map((g) => ({ rule: g.rule, description: g.description, rows: [] }));
const stats = { total: names.length, generated: 0, curated: 0, renamed: 0, nameCollisions: 0, byKind: {}, linkSlot: 0 };
const out = [];
for (const { va, name, kind: canonicalKind } of names) {
  const gi = GENERATED.findIndex((g) => g.re.test(name));
  if (gi >= 0 && !located.has(va)) { tables[gi].rows.push([hex(va), name]); stats.generated++; continue; }
  if (curatedVa.has(va)) { stats.curated++; continue; }

  let kind, parentVa = null, moduleId = 'unclassified';
  if (canonicalKind ? canonicalKind !== 'data' : va < TEXT_END) {
    const fn = containing(funcs, va);
    kind = (canonicalKind ? canonicalKind === 'function' : fn && fn[0] === va) ? 'function' : 'site';
    if (kind === 'site' && fn && fn[0] !== va) parentVa = fn[0];
    const label = containing(ranges, va)?.[2] ?? 'unclassified';
    moduleId = MODULE_MAP[label] ?? label;
    if (!moduleIds.has(moduleId)) throw new Error(`range label '${label}' is not defined in data/modules.yaml`);
  } else {
    kind = /^vtbl_|Vtable$/.test(name) ? 'vtable' : /(Table|Map)$/.test(name) ? 'table' : 'data';
  }

  let pub = publicName(name);
  if (pub !== name) stats.renamed++;
  if (usedNames.has(pub)) { pub = `${pub}_${hex(va).slice(2)}`; stats.nameCollisions++; }
  usedNames.add(pub);
  let id = `${PREFIX[kind]}.${kebab(pub)}`;
  if (usedIds.has(id)) id = `${id}-${hex(va).slice(2).toLowerCase()}`;
  usedIds.add(id);

  const lib = libraries.find((l) => l.slots?.[BUILD] && va >= parseInt(l.slots[BUILD][0]) && va < parseInt(l.slots[BUILD][1]));
  if (lib) stats.linkSlot++;
  stats.byKind[kind] = (stats.byKind[kind] ?? 0) + 1;
  out.push({ va, parentVa, moduleId, entry: {
    id, name: pub, ...(pub !== name ? { aliases: [name] } : {}), kind,
    library: lib ? { id: lib.id, source: 'link-slot' } : { id: null, source: 'none' },
    module: moduleId,
  } });
}

// A named site inside a function points at that function; if the function has an entry, link it.
const idByVa = new Map([...curatedVa, ...out.map((o) => [o.va, o.entry.id])]);
const files = new Map();
for (const o of out) {
  if (o.parentVa !== null) o.entry.parent = { va: hex(o.parentVa), id: idByVa.get(o.parentVa) ?? null };
  o.entry.locate = { addresses: { [BUILD]: { va: hex(o.va) } } };
  o.entry.evidence = { level: 'unreviewed' };
  if (!files.has(o.moduleId)) files.set(o.moduleId, []);
  files.get(o.moduleId).push(o.entry);
}

// ---- call graph: every static call or tail jump between two functions that both have an entry ----
// calls.tsv rows are: caller function start, callee address, c (call) or j (jump), number of sites.
const fnId = new Map([...curatedVa, ...out.filter((o) => o.entry.kind === 'function').map((o) => [o.va, o.entry.id])]);
const callEdges = [];
for (const l of lines(join(rmap, 'dump', 'calls.tsv'))) {
  const [a, b, type, n] = l.split('\t');
  const from = fnId.get(parseInt(a, 16)), to = fnId.get(parseInt(b, 16));
  if (from && to && from !== to) callEdges.push(`- [${from}, ${to}, ${type}, ${n}]`);
}
mkdirSync(join(root, 'data/edges'), { recursive: true });
writeFileSync(join(root, 'data/edges/static-calls.yaml'), '# Generated by scripts/import-ida-names.mjs from the disassembler\'s call graph for ' + BUILD + '.\n# Rows are [caller entry, callee entry, c = call or j = tail jump, number of sites].\n' + callEdges.join('\n') + '\n');
stats.callEdges = callEdges.length;

// ---- write ----
const importedDir = join(root, 'data/entries/imported');
rmSync(importedDir, { recursive: true, force: true });
mkdirSync(importedDir, { recursive: true });
const banner = '# Generated by scripts/import-ida-names.mjs. Move an entry to a hand-written file before editing it;\n# a rerun of the import replaces this file.\n';
for (const [moduleId, entries] of files) writeFileSync(join(importedDir, `${moduleId}.yaml`), banner + stringify(entries, { lineWidth: 0 }));
mkdirSync(join(root, 'data/tables'), { recursive: true });
writeFileSync(join(root, 'data/tables/generated-labels.yaml'), '# Generated by scripts/import-ida-names.mjs. Rows are [ELF VA, label] for ' + BUILD + '.\n' + stringify(tables.map((t) => ({ ...t, count: t.rows.length })), { lineWidth: 0, flowCollectionPadding: false }));

console.log(JSON.stringify({ ...stats, imported: out.length, sitesWithParentEntry: out.filter((o) => o.entry.parent?.id).length, sitesWithoutFunction: out.filter((o) => o.entry.kind === 'site' && !o.entry.parent).length, files: files.size, tables: Object.fromEntries(tables.map((t) => [t.rule, t.rows.length])) }, null, 1));
