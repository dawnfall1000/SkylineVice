import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

// An orange tile describes a reviewed block or retained function. It must
// never turn into an installed hook just because it has a documented owner.
export function attachCoverage(root, renderer, entries, checkFiles) {
  const index = new Map(), functions = new Map(), seen = new Set();
  for (const e of entries) {
    const va = e.locate?.addresses?.[renderer.build]?.va?.slice(2);
    if (e.kind === 'function') functions.set(va, e);
    if (e.use?.implementation) index.set(va, e);
  }
  const dir = join(root, 'data/coverage');
  for (const file of readdirSync(dir).filter(f => f.endsWith('.json')).sort()) {
    for (const {va, role, inputs, outputs, source} of JSON.parse(readFileSync(join(dir, file), 'utf8'))) {
      const e = functions.get(va.slice(2));
      if (!/^0x[0-9A-F]{8}$/.test(va) || !e || seen.has(va) || e.use?.implementation)
        throw Error(file + ' missing, conflicting or duplicate coverage function ' + va);
      if (typeof source !== 'string' || !source || /^(\/|[a-z]:)|\\|(^|\/)\.\.(\/|$)/i.test(source) ||
          checkFiles && !statSync(join(root, '..', source), {throwIfNoEntry:false})?.isFile())
        throw Error(file + ' invalid source for ' + va + ' ' + source);
      seen.add(va);
      e.use = {...e.use, role, inputs, outputs, coverageSource: source, contractFile: 'data/coverage/' + file};
    }
  }
  const owners = {};
  const calls = new Map();
  let rules = 0;
  for (const rows of Object.values(renderer.groups)) {
    for (const [site, caller, target, , status] of rows) {
      if (status === 'UNCOVERED') continue;
      let owner;
      switch (status) {
        case 'site-arm': owner = index.get(site); break;
        case 'caller-entry-cut': owner = index.get(caller); break;
        case 'callee-entry-cut': owner = index.get(target); break;
        case 'caller-block-cut': owner = functions.get(caller); rules++; break;
        case 'callee-covered-inside':
        case 'callee-stock-guard':
        case 'callee-stock-ok': owner = functions.get(target); rules++; break;
        default: throw Error('Unknown coverage rule ' + status);
      }
      if (!owner || owners[site]) throw Error('Missing or ambiguous coverage owner at ' + site + ' (' + status + ')');
      const original = functions.get(target);
      if (!original) throw Error(site + ' missing target ' + target);
      for (const entry of new Set([owner, original])) {
        for (const field of ['role', 'inputs', 'outputs']) {
          const value = entry.use?.[field];
          if (typeof value !== 'string' || !value.trim() || /^(unknown|todo|tbd|n\/a)$/i.test(value.trim()))
            throw Error(site + ' missing ' + field + ' for ' + entry.id);
        }
      }
      if (!calls.has(caller)) calls.set(caller, new Map());
      const group = calls.get(caller);
      const key = owner.id + '/' + original.id;
      if (!group.has(key)) group.set(key, {owner:owner.id, target:original.id, sites:[]});
      group.get(key).sites.push('0x' + site);
      owners[site] = owner.id;
    }
  }
  // Give unnamed callers a pinned page without inventing their ABI or
  // shadowing future imports. Document the individual operations inside.
  for (const [va, group] of calls) {
    let e = functions.get(va);
    if (!e) {
      e = {id:'fn.renderer-caller-' + va.toLowerCase(), kind:'function',
        name:renderer.names[va], module:'renderer-unsplit', library:{id:null,source:'none'},
        locate:{addresses:{[renderer.build]:{va:'0x' + va}}}, evidence:{level:'unreviewed'},
        file:'../renderer.json'};
      entries.push(e);
    }
    e.rendererCalls = [...group.values()];
  }
  console.log(Object.keys(owners).length + ' covered sites documented including ' + rules + ' rule sites');
  return owners;
}
