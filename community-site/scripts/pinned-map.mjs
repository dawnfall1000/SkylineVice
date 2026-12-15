import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const hex = n => '0x' + n.toString(16).toUpperCase().padStart(8, '0');
const sha = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a';

export function attachLocations(root, entries, build, refresh) {
  if (build?.sha256 !== sha) throw Error('Pinned ELF identity mismatch');
  const file = join(root, 'data/pinned-map.json');
  const vaOf = e => Number(e.locate?.addresses?.[build.id]?.va);
  const mapped = entries.filter(e => Number.isSafeInteger(vaOf(e)));
  if (refresh) {
    const input = JSON.stringify(mapped.map(e => ({va: vaOf(e), kind: e.kind})).sort((a,b) => a.va-b.va));
    const run = name => JSON.parse(execFileSync('py', ['-3.12', '-B', join(root, 'scripts', 'pinned-' + name + '.py')],
      { input, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 }));
    const snapshot = {sha, locations: run('locations'), refs: run('refs'), redirects: run('redirects')};
    writeFileSync(file, JSON.stringify(snapshot).replaceAll('],[', '],\n[') + '\n');
  }
  const snap = JSON.parse(readFileSync(file, 'utf8'));
  if (snap.sha !== sha) throw Error('Stale location snapshot');
  const index = rows => new Map(rows.map(([va,...rest]) => [va,rest]));
  const locations = index(snap.locations), refs = index(snap.refs), redirects = index(snap.redirects);
  const names = new Map(mapped.map(e => [vaOf(e), e.name]));
  const label = va => names.has(va) ? names.get(va) + ' (' + hex(va) + ')' : hex(va);
  for (const e of mapped) {
    const va = vaOf(e), location = locations.get(va);
    if (!location) {
      if (e.file.startsWith('imported/')) throw Error('Missing pinned location for ' + e.id);
      continue;
    }
    const [segment,base,offset,length,digest] = location;
    if (!Number.isInteger(segment) || segment < 0 || !Number.isInteger(base) || base > va ||
        !Number.isInteger(length) || length < 1 || length > 16 ||
        (offset === null ? digest !== null : !Number.isInteger(offset) || offset < 0 || !/^[a-f0-9]{64}$/.test(digest)))
      throw Error('Invalid ELF location for ' + e.id);
    const anchors = e.locate.anchors ??= [];
    const redirect = redirects.get(va);
    if (redirect) {
      const [kind, target] = redirect;
      const steps = [`Open the original instruction at ${hex(va)}.`, kind === 'jump'
        ? `Follow the unconditional jump to ${label(target)}.`
        : `Inspect the indirect jump through the pointer at ${label(target)}. Its runtime destination depends on the loaded pointer.`];
      anchors.push({type: 'redirect', steps});
    }
    if (anchors.length) continue;
    const steps = [`Open PT_LOAD at program header index ${segment} in the pinned ELF. Add ${hex(va-base)} to its virtual base ${hex(base)}.`];
    if (offset === null) steps.push('This location is zero-filled at load time. Inspect it in mapped memory.');
    else steps.push(`Hash ${length} bytes at file offset ${hex(offset)} with SHA-256.`);
    const ref = refs.get(va);
    if (ref) {
      const [kind, source] = ref;
      const action = {'data-reference':'Find the data reference from', pointer:'Inspect the pointer at',
        caller:'Follow the call or tail jump from', container:'Open the containing function at'}[kind];
      if (!action) throw Error('Invalid reference kind for ' + e.id);
      steps.push(action + ' ' + label(source) + '.');
    }
    anchors.push({type: offset === null ? 'mapped-data' : 'pinned-elf', steps, expect: digest ?? undefined});
  }
  for (const e of entries) if (e.file.startsWith('imported/') && !e.locate?.anchors?.length)
    throw Error('Unanchored import ' + e.id);
  console.log(`${locations.size} pinned locations, ${refs.size} references, ${redirects.size} redirects`);
}
