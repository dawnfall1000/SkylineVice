// Use the full static AGC census, including callers without a public name.
// The function dump supplies sorted, half-open ELF VA ranges.
export function importAnchors(tsv, funcs) {
  const [header, ...lines] = tsv.split(/\r?\n/);
  if (!/^site\timport(?:\t|$)/.test(header)) throw Error('Expected the AGC callsite census');
  const seen = new Set();
  const sites = lines.filter(Boolean).map((line) => {
    const [addr, label] = line.split('\t');
    const match = /^([a-zA-Z0-9_]+)( \(tail\))?$/.exec(label ?? '');
    if (!/^[\da-fA-F]{8}$/.test(addr) || !match) throw Error(`Invalid AGC site: ${line}`);
    const va = parseInt(addr, 16);
    if (seen.has(va)) throw Error(`Duplicate AGC site: ${addr}`);
    seen.add(va);
    // Calls and tail jumps reference the same import.
    return { va, name: match[1], tail: Boolean(match[2]) };
  }).sort((a, b) => a.va - b.va);

  const callers = new Map();
  const incomplete = new Set();
  const ambiguous = new Set();
  let next = 0;
  let active = [];
  for (const site of sites) {
    while (next < funcs.length && funcs[next][0] <= site.va) active.push(funcs[next++]);
    active = active.filter(([, end]) => end > site.va);
    if (active.length !== 1) {
      // An unresolved call may invalidate a count or make a signature non-unique.
      incomplete.add(site.name);
      for (const [start] of active) ambiguous.add(start);
      continue;
    }
    const start = active[0][0];
    if (!callers.has(start)) callers.set(start, new Map());
    const imports = callers.get(start);
    if (!imports.has(site.name)) imports.set(site.name, []);
    imports.get(site.name).push(site);
  }

  const byImport = new Map();
  for (const [start, imports] of callers) {
    for (const name of imports.keys()) {
      if (!byImport.has(name)) byImport.set(name, []);
      byImport.get(name).push(start);
    }
  }

  const result = new Map();
  function add(va, steps) {
    result.set(va, { va, type: 'import-call', steps });
  }
  for (const [start, imports] of callers) {
    if (ambiguous.has(start)) continue;
    const names = [...imports.keys()].filter((name) => !incomplete.has(name))
      .sort((a, b) => byImport.get(a).length - byImport.get(b).length);
    if (!names.length) continue;
    let candidates = byImport.get(names[0]);
    const counts = [];
    for (const name of names) {
      const count = imports.get(name).length;
      counts.push(`${name} × ${count}`);
      candidates = candidates.filter((va) => callers.get(va).get(name)?.length === count);
      if (candidates.length === 1) break;
    }
    if (candidates.length !== 1) continue;
    const steps = [
      `Group references to ${names[0]} by containing function in the original PS5 executable. Include tail jumps.`,
      `Select the sole function with these exact reference counts in the AGC census (${counts.join(', ')}).`,
    ];
    add(start, steps);
    for (const [name, refs] of imports) {
      if (refs.length !== 1 || incomplete.has(name)) continue;
      const [{ va, tail }] = refs;
      if (va === start) continue; // One address, one anchor for an entry thunk.
      add(va, [...steps, `Locate the only reference to ${name} in this function, a ${tail ? 'tail jump' : 'call'}.`]);
    }
  }
  return [...result.values()].sort((a, b) => a.va - b.va);
}
