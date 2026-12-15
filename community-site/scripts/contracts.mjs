import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

// Keep reviewed behavior separate from the replaceable IDA import.
export function loadContracts(root, checkFiles = true) {
  const contracts = new Map();
  const dir = join(root, 'data/contracts');
  for (const file of readdirSync(dir).filter(n => n.endsWith('.json')).sort()) {
    const rows = JSON.parse(readFileSync(join(dir, file), 'utf8'));
    if (!Array.isArray(rows)) throw Error(file + ' must contain a list');
    for (const {va, role, inputs, outputs, source} of rows) {
      const key = Number(va);
      if (!/^0x[0-9a-f]{8}$/i.test(va) || contracts.has(key))
        throw Error(file + ' invalid or duplicate contract ' + va);
      for (const [field, value] of Object.entries({role, inputs, outputs, source})) {
        if (typeof value !== 'string' || !value.trim() || /^(unknown|todo|tbd|n\/a)$/i.test(value.trim()))
          throw Error(file + ' missing ' + field + ' at ' + va);
      }
      if (/^(\/|[a-z]:)|\\|(^|\/)\.\.(\/|$)/i.test(source) ||
          checkFiles && !statSync(join(root, '..', source), {throwIfNoEntry:false})?.isFile())
        throw Error(file + ' invalid source at ' + va + ' ' + source);
      contracts.set(key, {role, inputs, outputs, implementation: source, contractFile: 'data/contracts/' + file});
    }
  }
  return contracts;
}
