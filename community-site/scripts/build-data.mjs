// Reads data/*.yaml, validates it, and writes src/generated/data.json.
// `--check` validates only. Exits 1 on any error, so CI can gate pull requests on it.
import { existsSync, readFileSync, readdirSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'yaml';
import { attachCoverage } from './coverage.mjs';
import { loadContracts } from './contracts.mjs';
import { attachLocations } from './pinned-map.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const load = (p) => parse(readFileSync(join(root, p), 'utf8'));

const KINDS = ['function', 'site', 'data', 'vtable', 'table'];
const LEVELS = ['observed', 'static', 'inferred', 'unreviewed'];
const SOURCES = ['link-slot', 'paired', 'name', 'none'];
const EDGE_KINDS = ['call', 'reaches'];
const VA = /^0x[0-9A-F]{8}$/;
// Names that read like notes about our own hooks rather than the engine. A hint for reviewers, not an error.
const HOOK_NAME = /^(Guard|Stop|Observe|Resume|Rejoin)|Native|Stock|Live/;

const errors = [];
const slotMismatches = [];
const err = (where, msg) => errors.push(`${where}: ${msg}`);

const builds = load('data/builds.yaml');
const { libraries, modules } = load('data/modules.yaml');
const buildIds = new Set(builds.map((b) => b.id));
const libById = new Map(libraries.map((l) => [l.id, l]));
const modIds = new Set(modules.map((m) => m.id));

for (const lib of libraries) {
  for (const [build, slot] of Object.entries(lib.slots ?? {})) {
    if (!buildIds.has(build)) err(`library ${lib.id}`, `unknown build '${build}'`);
    if (!Array.isArray(slot) || slot.length !== 2 || !slot.every((v) => VA.test(v))) err(`library ${lib.id}`, `slot for ${build} must be two 0xXXXXXXXX addresses`);
    else if (parseInt(slot[0]) >= parseInt(slot[1])) err(`library ${lib.id}`, `slot for ${build} is empty or reversed`);
  }
}

// Hand-written files sit in data/entries; the bulk import sits in data/entries/imported.
const entryFiles = readdirSync(join(root, 'data/entries'), { recursive: true }).map((f) => String(f).replaceAll('\\', '/')).filter((f) => f.endsWith('.yaml')).sort();
const entries = [];
for (const file of entryFiles) {
  const rows = load(`data/entries/${file}`);
  if (!Array.isArray(rows)) { err(file, 'must be a list of entries'); continue; }
  for (const row of rows) entries.push({ ...row, file });
}

const proof = JSON.parse(readFileSync(join(root, 'data/anchors.json'), 'utf8'));
const renderer = JSON.parse(readFileSync(join(root, 'data/renderer.json'), 'utf8'));
if (proof.staged_sha256 !== renderer.staged || renderer.build !== 'ps5-1.00')
  throw Error('Hook and renderer snapshots disagree. Run npm run refresh.');
const hooks = new Map(proof.hooks.map(h => [h.va, h]));
if (hooks.size !== proof.hooks.length) throw Error('Duplicate installed hook address');
const byAddress = new Map();
for (const {va, ...anchor} of proof.anchors) {
  if (!['constant', 'import-call', 'stock-window'].includes(anchor.type)) throw Error('Unknown automatic anchor');
  if (!byAddress.has(va)) byAddress.set(va, []);
  byAddress.get(va).push(anchor);
}
// A standalone public build only has the checked-in site snapshot.
const contracts = loadContracts(root, existsSync(join(root, '..', 'Cargo.toml')));
const missingContracts = [];
let verified = 0;
for (const e of entries) {
  if (!['function', 'site'].includes(e.kind)) continue;
  const va = Number(e.locate?.addresses?.[renderer.build]?.va);
  if (!Number.isInteger(va)) continue;
  const anchors = [...(e.locate.anchors ?? [])];
  const hook = hooks.get(va);
  if (hook) {
    if (!['call', 'jump'].includes(hook.kind) || !Number.isSafeInteger(hook.target) || hook.target <= 0)
      throw Error('Invalid installed hook at ' + e.id);
    const rva = v => '0x' + v.toString(16).padStart(8, '0').toUpperCase();
    anchors.unshift({type: 'installed-hook', steps: [
      `Compare the baseline and staged PE at RVA ${rva(va + 0x10000)}.`,
      `Follow the installed ${hook.kind} to .svtext at RVA ${rva(hook.target)}.`,
    ], expect: `Staged PE SHA-256 ${proof.staged_sha256}`});
    const contract = contracts.get(va);
    if (contract?.implementation) {
      const originalRole = e.use?.role;
      e.use = {...e.use, ...contract};
      if (originalRole && originalRole !== contract.role)
        e.use.notes = [originalRole, e.use.notes].filter(Boolean).join(' ');
      contracts.delete(va);
    } else missingContracts.push(rva(va));
    verified++;
    hooks.delete(va);
  } else if (contracts.has(va) && !contracts.get(va).implementation) {
    e.use = {...contracts.get(va), ...e.use};
    contracts.delete(va);
  }
  for (const a of byAddress.get(va) ?? []) if (!anchors.some(existing => existing.type === a.type)) anchors.push(a);
  e.locate.anchors = anchors;
}
if (hooks.size) throw Error(`${hooks.size} installed hooks missing from the Engine Map. Run npm run refresh.`);
console.log(`${verified - missingContracts.length}/${verified} installed hooks documented, ${contracts.size} inactive contracts`);
if (missingContracts.length) {
  console.warn('Missing hook contracts ' + missingContracts.join(' '));
  throw Error('Incomplete installed hook documentation');
}
console.log(`${verified} entries with verified installed hooks`);
const coverageOwners = attachCoverage(root, renderer, entries, existsSync(join(root, "..", "Cargo.toml")));
attachLocations(root, entries, builds.find(b => b.id === renderer.build), process.argv.includes('--refresh-anchors'));
const trace = JSON.parse(readFileSync(join(root, 'data/import-coverage.json'), 'utf8'));
if (trace.sha256 !== builds.find(b => b.id === renderer.build)?.sha256) throw Error('Import trace ELF mismatch');
const siteCounts = new Map(), producerCounts = new Map();
for (const [site, owner, count] of trace.calls) {
  if (![site,owner,count].every(Number.isSafeInteger) || owner < 0 || site < owner ||
      site > 0xffffffff || count <= 0 || siteCounts.has(site)) throw Error('Invalid import count at ' + site);
  siteCounts.set(site, count);
  const prior = producerCounts.get(owner) ?? {sites: 0, producerCalls: 0};
  producerCounts.set(owner, {sites: prior.sites + 1, producerCalls: prior.producerCalls + count});
}
for (const entry of entries) {
  const va = Number(entry.locate?.addresses?.[renderer.build]?.va);
  const siteCalls = siteCounts.get(va) ?? 0;
  const owner = entry.kind === 'function' && producerCounts.get(va);
  if (siteCalls || owner) entry.importTrace = {siteCalls, sites: owner?.sites ?? 0, producerCalls: owner?.producerCalls ?? 0};
}
console.log(`${siteCounts.size} decoded call sites, ${entries.filter(e => e.importTrace).length} entries with observed import traffic`);
const ids = new Set();
const names = new Set();
for (const e of entries) {
  const at = `${e.file} ${e.id ?? '(no id)'}`;
  if (!e.id || !/^[a-z0-9]+(\.[a-z0-9-]+)+$/.test(e.id)) err(at, 'id must look like group.kebab-name');
  if (ids.has(e.id)) err(at, 'duplicate id');
  ids.add(e.id);
  if (!e.name) err(at, 'name is required');
  if (names.has(e.name)) err(at, `duplicate name '${e.name}'`);
  names.add(e.name);
  if (!KINDS.includes(e.kind)) err(at, `kind must be one of ${KINDS.join(', ')}`);
  // A reviewed entry must say what the site does; only unreviewed imports may leave it out.
  if (!e.use?.role && e.evidence?.level !== 'unreviewed') err(at, 'use.role is required once an entry is reviewed');
  if (e.parent && !VA.test(e.parent.va ?? '')) err(at, 'parent.va must be 0xXXXXXXXX');
  if (!LEVELS.includes(e.evidence?.level)) err(at, `evidence.level must be one of ${LEVELS.join(', ')}`);
  if (!modIds.has(e.module)) err(at, `unknown module '${e.module}'`);

  const lib = e.library ?? {};
  if (!SOURCES.includes(lib.source)) err(at, `library.source must be one of ${SOURCES.join(', ')}`);
  if ((lib.id == null) !== (lib.source === 'none')) err(at, "library.id must be null exactly when library.source is 'none'");
  if (lib.id != null && !libById.has(lib.id)) err(at, `unknown library '${lib.id}'`);

  const addresses = e.locate?.addresses ?? {};
  if (!Object.keys(addresses).length) err(at, 'locate.addresses needs at least one build');
  for (const [build, a] of Object.entries(addresses)) {
    if (!buildIds.has(build)) err(at, `unknown build '${build}'`);
    if (!VA.test(a?.va ?? '')) { err(at, `va for ${build} must be 0xXXXXXXXX (upper case)`); continue; }
    for (const r of a.related ?? []) if (!r.label || !VA.test(r.va ?? '')) err(at, `related site for ${build} needs a label and a 0xXXXXXXXX va`);
    // The address check that needs no human: link-slot claims must be inside the slot,
    // and an address inside some slot should not be filed elsewhere without a reason.
    const va = parseInt(a.va);
    const inside = libraries.find((l) => l.slots?.[build] && va >= parseInt(l.slots[build][0]) && va < parseInt(l.slots[build][1]));
    if (inside && ['renderer-rules.yaml','../renderer.json'].includes(e.file) && lib.source === 'none')
      Object.assign(lib, {id:inside.id, source:'link-slot'});
    if (lib.source === 'link-slot' && inside?.id !== lib.id) err(at, `claims link-slot of '${lib.id}' but ${a.va} is ${inside ? `inside '${inside.id}'` : 'in no slot'} for ${build}`);
    if (lib.source !== 'link-slot' && inside && inside.id !== lib.id) slotMismatches.push({ id: e.id, msg: `${a.va} is inside the link slot of '${inside.id}' but the entry is filed under '${lib.id ?? 'no library'}'` });
  }

  const anchors = e.locate?.anchors ?? [];
  for (const a of anchors) if (!a.type || !Array.isArray(a.steps) || !a.steps.length) err(at, 'each anchor needs a type and at least one step');
}
for (const e of entries) {
  if (e.parent?.id && !ids.has(e.parent.id)) err(`${e.file} ${e.id}`, `parent is unknown entry '${e.parent.id}'`);
  for (const c of e.calls ?? []) {
    if (!ids.has(c.to)) err(`${e.file} ${e.id}`, `calls unknown entry '${c.to}'`);
    if (!EDGE_KINDS.includes(c.kind)) err(`${e.file} ${e.id}`, `call kind must be one of ${EDGE_KINDS.join(', ')}`);
  }
}

// Call edges generated from the disassembler's call graph. A hand-written edge to the same callee wins.
const byId = new Map(entries.map((e) => [e.id, e]));
let autoEdges = 0;
for (const [from, to, type, n] of existsSync(join(root, 'data/edges/static-calls.yaml')) ? load('data/edges/static-calls.yaml') ?? [] : []) {
  const e = byId.get(from);
  if (!e || !byId.has(to)) { err('data/edges/static-calls.yaml', `edge ${from} -> ${to} names an unknown entry; rerun the import`); continue; }
  e.calls ??= [];
  if (e.calls.some((c) => c.to === to)) continue;
  e.calls.push({ to, kind: 'call', note: type === 'j' ? 'tail jump' : `${n} call site${n > 1 ? 's' : ''}` });
  autoEdges++;
}

if (errors.length) {
  console.error(`${errors.length} error(s):\n` + errors.slice(0, 50).map((e) => '  ' + e).join('\n') + (errors.length > 50 ? `\n  ... and ${errors.length - 50} more` : ''));
  process.exit(1);
}

const out = {
  coverageOwners, builds,
  libraries,
  modules,
  slotMismatches,
  entries: entries.map((e) => ({
    id: e.id,
    name: e.name,
    aliases: e.aliases ?? [],
    kind: e.kind,
    library: { id: e.library.id ?? null, source: e.library.source },
    module: e.module,
    parent: e.parent ? { va: e.parent.va, id: e.parent.id ?? null } : null,
    hook: HOOK_NAME.test(e.name),
    anchors: e.locate.anchors ?? [],
    importTrace: e.importTrace,
    addresses: Object.fromEntries(Object.entries(e.locate.addresses).map(([b, a]) => [b, { va: a.va, related: a.related ?? [] }])),
    use: { coverageSource: e.use?.coverageSource ?? null, implementation: e.use?.implementation ?? null, contractFile: e.use?.contractFile ?? null, role: e.use?.role ?? null, inputs: e.use?.inputs ?? null, outputs: e.use?.outputs ?? null, gates: e.use?.gates ?? [], notes: e.use?.notes ?? null },
    calls: (e.calls ?? []).map((c) => ({ to: c.to, kind: c.kind, note: c.note ?? null })),
    evidence: { level: e.evidence.level, limits: e.evidence.limits ?? null },
    topics: e.topics ?? [],
    rendererCalls: e.rendererCalls,
    source: e.file === '../renderer.json' ? 'data/renderer.json' : `data/entries/${e.file}`,
  })),
};

const count = (f) => out.entries.filter(f).length;
console.log(`${out.entries.length} entries (${count((e) => e.evidence.level !== 'unreviewed')} reviewed), ${libraries.length} libraries, ${modules.length} modules, 0 errors`);
console.log(`open work: ${count((e) => !e.anchors.length)} without anchor, ${count((e) => !e.use.role)} without description, ${count((e) => e.library.source === 'none')} without library, ${count((e) => e.hook)} hook-flavoured names, ${slotMismatches.length} slot mismatches`);
console.log(`call edges: ${out.entries.reduce((s, e) => s + e.calls.length, 0)} (${autoEdges} from the static call graph)`);
if (!process.argv.includes('--check')) {
  mkdirSync(join(root, 'src/generated'), { recursive: true });
  writeFileSync(join(root, 'src/generated/data.json'), JSON.stringify(out));
}
