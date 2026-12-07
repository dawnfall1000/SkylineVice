# sv-elfmap file formats (v1)

Three artifacts. All addresses are **ELF virtual addresses** (hex, no `0x`, uppercase, 8+ digits in TSV;
`"0x..."` strings in JSON). PE RVA for the AnyPS5 relink is `va + 0x10000` for every file-backed
segment of the current builds; consumers must still read the per-ELF `pe_bias` column, never assume it.

```
eboot.elf ──elfmap scan──► map/<sha256>.json          (facts about one ELF; no names)
1.0 map + names + sites ──elfmap carry──► carrier.json (named entries, described WITHOUT VAs)
carrier + new map ──elfmap resolve──► resolved/<sha256>.tsv (+ .json)  ← consumers read this
```

## 1. Resolved table — `resolved/<elf_sha256>.tsv` (the hookbind contract)

First line is a comment header, second line the column header, then one row per carrier entry
(resolved or not). UTF-8, `\n`, tab-separated, no quoting (names never contain tabs/spaces).

```
# sv-elfmap resolved v1 elf_sha256=<64 hex> carrier_sha256=<64 hex> pe_bias=10000 status=<n_ok>/<n_total>
name	kind	key	va	size	stock	status	method	confidence	evidence
```

| column | meaning |
|---|---|
| `name` | stable symbolic name, unique. See naming below. |
| `kind` | `func` · `site` · `data` · `str` · `vtbl` · `import` |
| `key` | legacy 1.0 key: the 1.0 ELF VA this entry stood for (8 hex). Unique. Lets a consumer replace a hardcoded 1.0 literal `0xK` by `lookup_key(K)` mechanically. |
| `va` | resolved ELF VA in the target ELF (8+ hex) or `-` when not resolved. |
| `size` | bytes covered (function size, patch window length, data cell width; `0` unknown). |
| `stock` | hex of the target ELF bytes at `va` (sites only, else `-`): `size` bytes, or `size - ioff` for a key inside an instruction (`evidence` has `in-insn+N`; the anchoring instruction starts at `va - N`). For 1.0 it equals the installer literal. |
| `status` | `ok` (unique + verified) · `ambiguous` · `missing` · `mismatch` (found but stock bytes differ beyond relocated operands). Only `ok` rows may be used; consumers must **refuse** anything else by name. |
| `method` | how found: `exact` (masked-signature unique hit), `xref` (via resolved neighbour: call edge, data xref, string), `offset` (site = resolved func + intra offset), `identity` (same sha256 as the carrier source), `crosscheck` (old→new matcher only). |
| `confidence` | 0.00–1.00. `ok` rows are ≥ 0.90. |
| `evidence` | `;`-separated short facts, e.g. `sig=3f2a..;callers=2/2;strs=1`. |

Consumer API (Python): `tools/port/resolved.py` → `Resolved(path).va(name)` / `.va_key(0x0394D3F0)` /
`.pe_rva_key(...)` / `.stock_key(...)` / `.require_keys([...])`; raises `Refused` (a `KeyError`) naming the entry, status and evidence if status ≠ `ok`. Rust: `sv_elfmap::resolved::Resolved` (`va`, `va_key`, `pe_rva_key`).
The JSON twin `resolved/<sha>.json` = `{"schema":"sv-elfmap/resolved/v1","elf_sha256":..,"pe_bias":..,
"entries":[{...same columns...}]}`.

### Naming

* `func`: canonical IDA name from `IDA-Names-PS5-Retail.md` / rmap TSVs when present, else `sub_<KEY>`.
* `site`: `<func>+<off hex>` (containing function name + intra-function offset, e.g.
  `ProcessDeferredRendererOperations+22`). Every installer patch window, cdb breakpoint, witness
  fragment address that falls inside a function is a `site`.
* `data`: IDA name if any, else `g_<KEY>` (global cell), described by its xref roles.
* `str`: `str_<KEY>`; `vtbl`: IDA name or `vt_<KEY>`; `import`: `imp_<NID>` (PLT slot / GOT cell).

## 2. Map — `map/<elf_sha256>.json` (`elfmap scan`)

```json
{"schema":"sv-elfmap/map/v1","elf_sha256":"..","size":N,"entry":"0x..","pe_bias":"0x10000",
 "segments":[{"idx":0,"type":1,"flags":5,"va":"0x0","off":"0x4000","filesz":"0x..","memsz":"0x.."}],
 "functions":[{"va":"0x..","size":N,"src":"eh|call|prologue","sig":"<16 hex masked hash>",
               "exact":"<16 hex>","ninsn":N,"calls":["0x.."],"tails":["0x.."],
               "drefs":[[off,"0xtarget","r|w|lea|call"]],"strs":["0x.."]}],
 "strings":[{"va":"0x..","text":"..","xrefs":["0x.."]}],
 "tables":[{"va":"0x..","count":N,"targets":["0x.."]}],
 "imports":[{"slot":"0x..","nid":"..","lib":"..","plt":"0x.."}]}
```
Plus `map/<sha>.funcs.tsv` (va, size, sig, exact, ncalls, ncallers) for grep.

Masked signature: every instruction decoded by iced-x86; bytes of RIP-relative displacements,
rel8/rel32 branch/call targets and 4-byte immediates that equal a mapped ELF VA are replaced by
`00` (mask bit set); hash = FNV-1a/64 over `(len, masked bytes)` of the function. `exact` hashes raw
bytes.

## 3. Carrier — `carrier.json` (`elfmap carry`)

```json
{"schema":"sv-elfmap/carrier/v1","source_sha256":"8864ed04..","entries":[
 {"name":"..","kind":"func","key":"0394D3F0","size":N,"sig":"..","exact":"..",
  "via":[{"from":"Caller","at":77,"op":"C","pat":"pre|e8????????|post"}]},
 {"name":"F+1A","kind":"site","key":"..","func":"F","off":26,"size":5,
  "stock":"e8xxxxxxxx","mask":"ff00000000","pat":"<48B ctx>|e8????????|<48B ctx>"},
 {"name":"F+1F","kind":"site","func":"F","off":26,"ioff":5,...},      // key inside an instruction
 {"name":"g_..","kind":"data","key":"..","size":8,
  "via":[{"from":"F","at":12,"op":"r","delta":0,"pat":".."},{"from":"g_base","at":40,"op":"p"}]},
 {"name":"imp_..","kind":"import","nid":"xxxxxxxxxxx#A#B"},
 {"name":"sub_..","kind":"func","aux":true,...}]}                     // anchor pulled in by others
```
No entry stores a target VA; `key` is only the legacy label. `via` = in-edges from other entries
(`from`); candidate = edge target in the target ELF + `delta`:

| op | edge |
|---|---|
| `C` / `T` | direct call / tail jump at insn offset `at` of function `from` |
| `r w m a c j` | rip-relative operand (read, write, rmw, lea, `call [rip]`, `jmp [rip]`) at insn offset `at` |
| `p` | RELATIVE pointer cell at `from + at` (`from` = code-referenced anchor cell; `at` may be < 0) |
| `n` | the cell `at` bytes from a cell pointing at `from` (pointer-run neighbour), unique only |

Code edges are evaluated in identical (masked-signature) bodies at the same offset; in changed bodies
the instruction is re-found by its `pat` (`pre|insn|post`, `??` = relocated byte). `ptr`-only edges
never carry a changed function. Sources: `--names` (IDA md / rmap TSV),
`--sites` (TSV `key\tsize\tstock\towner`, e.g. stage-audit app-windows with PE→ELF conversion),
`--keys` (bare 1.0 VA list from the repo census).
