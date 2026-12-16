import raw from './generated/data.json';

export type LibrarySource = 'link-slot' | 'paired' | 'name' | 'none';
export type EvidenceLevel = 'observed' | 'static' | 'inferred' | 'unreviewed';
export type GroupKind = 'lib' | 'mod';

export interface Build { id: string; label: string; sha256: string | null }
export interface Library { id: string; name: string; description: string; identify?: string; slots?: Record<string, [string, string]> }
export interface Module { id: string; name: string; description: string }
export interface Call { to: string; kind: 'call' | 'reaches'; note: string | null }
export interface Anchor { type: string; steps: string[]; expect?: string }
export interface Entry {
  rendererCalls?: {owner:string; target:string; sites:string[]}[];
  id: string;
  name: string;
  aliases: string[];
  kind: string;
  library: { id: string | null; source: LibrarySource };
  module: string;
  /** For a named site inside a function: that function's address, and its entry if it has one. */
  parent: { va: string; id: string | null } | null;
  /** The name reads like a note about a project hook rather than the engine. */
  hook: boolean;
  /** One AnyKyty reference snapshot. A call may appear in both scopes. */
  importTrace?: { siteCalls: number; producerCalls: number; sites: number };
  anchors: Anchor[];
  addresses: Record<string, { va: string; related: { label: string; va: string }[] }>;
  use: { coverageSource: string | null; implementation: string | null; contractFile: string | null; role: string | null; inputs: string | null; outputs: string | null; gates: string[]; notes: string | null };
  calls: Call[];
  evidence: { level: EvidenceLevel; limits: string | null };
  topics: string[];
  source: string;
}
export interface SiteData { coverageOwners: Record<string,string>; builds: Build[]; libraries: Library[]; modules: Module[]; entries: Entry[]; slotMismatches: { id: string; msg: string }[] }

export const data = raw as unknown as SiteData;

export const UNASSIGNED = 'unassigned';
export const entryById = new Map(data.entries.map((e) => [e.id, e]));
export const libById = new Map(data.libraries.map((l) => [l.id, l]));
export const modById = new Map(data.modules.map((m) => [m.id, m]));

/** Reverse edges: who calls each entry. */
export const callersOf = new Map<string, { from: Entry; call: Call }[]>();
for (const e of data.entries) for (const c of e.calls) callersOf.set(c.to, [...(callersOf.get(c.to) ?? []), { from: e, call: c }]);

export const SOURCE_TEXT: Record<LibrarySource, string> = {
  'link-slot': "address is inside the library's link slot",
  paired: 'paired to the library through shared vtables and private data',
  name: 'from the analyst name only',
  none: 'not assigned',
};
export const EVIDENCE_TEXT: Record<EvidenceLevel, string> = { observed: 'observed in a boot', static: 'static only', inferred: 'inferred', unreviewed: 'imported, not reviewed' };

export const groupKey = (e: Entry, kind: GroupKind) => (kind === 'lib' ? e.library.id ?? UNASSIGNED : e.module);
export function groupName(kind: GroupKind, id: string) {
  if (kind === 'lib') return id === UNASSIGNED ? 'Unassigned' : libById.get(id)?.name ?? id;
  return modById.get(id)?.name ?? id;
}
export function groupDescription(kind: GroupKind, id: string) {
  if (kind === 'lib') return id === UNASSIGNED ? 'No link slot and no reliable pairing yet. These are open work items.' : libById.get(id)?.description ?? '';
  return modById.get(id)?.description ?? '';
}
export const membersOf = (kind: GroupKind, id: string) => data.entries.filter((e) => groupKey(e, kind) === id);
export const callNote = (c: Call) => c.note ?? (c.kind === 'reaches' ? 'reaches, hops not yet named' : 'static call');
export const isDraft = (e: Entry) => e.anchors.length === 0;
/** Installation on the pinned build is independent of name, role review and runtime evidence. */
export const hasVerifiedHook = (e: Entry) => e.anchors.some((a) => a.type === 'installed-hook');
export function importTraceLabels(e: Entry) {
  const trace = e.importTrace;
  const labels: string[] = [];
  if (!trace) return labels;
  const calls = (n: number) => `${n.toLocaleString('en-US')} import call${n === 1 ? '' : 's'}`;
  if (trace.siteCalls > 0) labels.push(`${calls(trace.siteCalls)} at this site`);
  if (trace.producerCalls > 0) labels.push(`${calls(trace.producerCalls)} from ${trace.sites.toLocaleString('en-US')} site${trace.sites === 1 ? '' : 's'} in this function`);
  return labels;
}

/** Named sites inside each function. */
export const childrenOf = new Map<string, Entry[]>();
for (const e of data.entries) if (e.parent?.id) childrenOf.set(e.parent.id, [...(childrenOf.get(e.parent.id) ?? []), e]);

/** Browse filters, including open work and verified installations. */
export const TODO: Record<string, { label: string; test: (e: Entry) => boolean }> = {
  'verified-hook': { label: 'Hook verified on pinned build', test: hasVerifiedHook },
  'traced-imports': { label: 'AnyKyty import trace', test: (e) => !!e.importTrace && (e.importTrace.siteCalls > 0 || e.importTrace.producerCalls > 0) },
  redirects: { label: 'Direct jumps and indirect slots', test: (e) => e.anchors.some(a => a.type === 'redirect') },
  unreviewed: { label: 'Imported, not reviewed', test: (e) => e.evidence.level === 'unreviewed' },
  'no-anchor': { label: 'No anchor, address only', test: isDraft },
  'no-role': { label: 'No description', test: (e) => !e.use.role },
  'no-library': { label: 'No library assigned', test: (e) => e.library.source === 'none' },
  'library-by-name': { label: 'Library assigned by name only', test: (e) => e.library.source === 'name' },
  'hook-name': { label: 'Name may describe a project hook', test: (e) => e.hook },
};

// ---- exports a contributor applies to their own database ----
function download(filename: string, text: string) {
  const url = URL.createObjectURL(new Blob([text], { type: 'text/plain' }));
  const a = Object.assign(document.createElement('a'), { href: url, download: filename });
  a.click();
  URL.revokeObjectURL(url);
}
const rows = (entries: Entry[], build: string) => entries.filter((e) => e.addresses[build]).map((e) => ({ va: e.addresses[build].va, name: e.name, role: e.use.role, fn: e.kind === 'function' }));
const header = (build: string, n: number) =>
  `# Engine Map names for ${build}: ${n} entr${n === 1 ? 'y' : 'ies'}.\n# Addresses are ELF virtual addresses. Set BASE if your database is rebased.\nBASE = 0\n`;

const pyRow = (x: { va: string; name: string; role: string | null; fn: boolean }) => `    (${x.va}, ${JSON.stringify(x.name)}, ${x.role ? JSON.stringify(x.role) : 'None'}, ${x.fn ? 'True' : 'False'}),`;

export function downloadIdaScript(label: string, entries: Entry[], build: string) {
  const r = rows(entries, build);
  const body = r.map(pyRow).join('\n');
  download(`engine-map-${label}-${build}-ida.py`, `${header(build, r.length)}import idc\nNAMES = [\n${body}\n]\nfor va, name, role, is_func in NAMES:\n    idc.set_name(BASE + va, name, idc.SN_NOWARN)\n    if role and is_func:\n        idc.set_func_cmt(BASE + va, role, 1)\n    elif role:\n        idc.set_cmt(BASE + va, role, 1)\n`);
}
export function downloadGhidraScript(label: string, entries: Entry[], build: string) {
  const r = rows(entries, build);
  const body = r.map(pyRow).join('\n');
  download(`engine-map-${label}-${build}-ghidra.py`, `${header(build, r.length)}# Run from Ghidra's Script Manager (Python).\nfrom ghidra.program.model.symbol import SourceType\nNAMES = [\n${body}\n]\nfor va, name, role, is_func in NAMES:\n    addr = toAddr(BASE + va)\n    createLabel(addr, name, True, SourceType.USER_DEFINED)\n    if role:\n        setPlateComment(addr, role)\n`);
}
export function downloadJson(label: string, value: unknown) {
  download(`engine-map-${label}.json`, JSON.stringify(value, null, 2));
}
