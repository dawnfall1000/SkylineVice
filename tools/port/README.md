# Porting SkylineVice to a new retail build (1.002 and later)

Hooks must not depend on 1.0 VAs. The 1.0 knowledge is exported once into a **carrier**
(entries described by masked signature, containing function + offset, xref roles, pointer-table
cells, string text, import NID) and **resolved** against any eboot ELF by `elfmap`
(`crates/sv-elfmap`, format in [SCHEMA.md](../../crates/sv-elfmap/SCHEMA.md)). Consumers read
`resolved/<elf_sha256>.tsv` through [`resolved.py`](resolved.py) or `sv_elfmap::resolved::Resolved`
and refuse any entry whose status is not `ok`.

| file | role |
|---|---|
| `run-elfmap.sh selftest` | build, scan 1.0, census, carry, resolve 1.0 (identity), a re-linked shifted copy and a shifted+mutated copy; `check`/`report.py` compare against the known VAs |
| `run-elfmap.sh resolve <elf>` | resolve the 1.0 carrier against another build |
| `prepare-update.sh <dump> <label>` | update dump → ELF → resolved table → stock PE → PE-bias check |
| `census_hardcoded.py` | every hardcoded 1.0 address literal in the repo (installers, crates, witness JSON, cdb, census/boot/kyty tools) → `census-keys.tsv` |
| `report.py` | resolved table summary by origin (patch sites, census, names), writes `unresolved-hooks.tsv` |
| `pe_bias_check.py` | verifies ELF VA → PE RVA bias of a relinked PE (tables carry `pe_bias=10000`) |
| `resolved.py` | Python consumer API |

## Reproduce the 1.0 inputs (how `_decomp/ps5-retail/eboot.elf` was made)

* `_decomp/ps5-retail/eboot.elf` (SHA-256 `8864ed04…679a`, 195,233,998 bytes) is the unwrapped
  retail `eboot.bin` (195,555,354 bytes, SHA-256 `4a8b2d1d…f3b1`, then at `G:/GTAVIPS5`, now absent;
  `Z:/Games/GTAVIPS5` holds only the data). Its layout is exactly what
  `external/AnyPS5/tools/unwrap_self.py` emits (text at file `0x4000`, each next PT_LOAD at the first
  offset ≡ VA mod `p_align` after the previous one: `0x8F70000`, `0x9ED0000`, `0xA3F4000`, …). The
  SELF itself could not be re-unwrapped here, so this is inferred from the layout rule.
* Modules: `unwrap_self.py Z:/Games/GTAVIPS5/sce_module/{libc,libSceNpCppWebApi}.prx` reproduces
  `target/ps5-boot-input/sce_module/*` byte for byte (verified 2026-12-07).
* PE: the pinned relinker (`target/anyps5-current-full`, AnyPS5 `184c5100`) run as in
  `docs/history/ps5-boot-architecture.md` reproduces `target/ps5-boot-current/retail.exe`
  `f0936493…c2c4` byte for byte (verified 2026-12-07, 36 s). `pe_bias_check.py`: text 97.3 %,
  rodata 100 % of sampled windows equal at `+0x10000` (the misses are relinker rewrites).

## Update dump → ELF → resolved table → PE

```bash
tools/port/prepare-update.sh G:/PS5DumpV1-002 v1002
```

1. Finds `eboot.bin` (≤3 levels). Decrypted SELF (`4f 15 3d 1d`) → `unwrap_self.py`; plain ELF is
   copied. An update delivered only as `.pkg` cannot be used offline (PS5 PKG/PFS payloads are
   console-encrypted); dump the installed, patched title folder instead.
2. Unwraps every `sce_module/*.prx` into `target/ps5-boot-input-v1002/sce_module`.
3. `run-elfmap.sh resolve`: scan + resolve the 1.0 carrier, crosschecked against the 1.0 ELF with
   the old→new function matcher; `report.py` → `target/wk-r73-port/v1002/unresolved-hooks.tsv`.
4. Relinks the stock PE `target/ps5-boot-v1002/retail.exe`, then `pe_bias_check.py`.
5. Attaching needs installers that read the resolved table (worker *hookbind*); then
   `STOCK_PE=… ELF=… tools/boot/stage-gate.sh --label v1002`.

## How resolution works

1. **Scan** (`elfmap scan`): PT_LOADs, `.eh_frame_hdr` FDE ranges (275,856 on 1.0) plus call/tail
   targets and gap code, iced-x86 decode of every function (33.5 M instructions, ~0.4 s),
   direct calls/tail jumps, rip-relative refs with access kind, strings referenced by code or
   pointers, RELATIVE-pointer runs (vtables/tables), JUMP_SLOT imports with NIDs and their PLT stubs.
   Masked signature = FNV-1a over the bytes with rip-relative displacements and out-of-function
   branch targets zeroed, plus size.
2. **Carry**: every requested 1.0 key becomes a named entry; `func` keeps signature/size, `site`
   keeps containing function + offset + masked stock window + ±48-byte masked context (keys inside an
   instruction keep the instruction plus `ioff`), `data`/`vtbl`/`str` keep in-edges (`via`):
   code refs (`r w m a c j` at an instruction offset, with ±16-byte context), calls `C`/tail
   jumps `T`, pointer cells `p` (cell = anchor cell + offset) and run neighbours `n` (the cell next to
   one pointing at a known function). Anchors are pulled in as `aux` entries until resolvable.
3. **Resolve**: imports by NID, strings by unique text, functions by unique (signature, size);
   then fixpoint propagation over vias from resolved, body-identical sources (changed sources
   re-find the instruction by context). Checks: function starts, stock bytes modulo relocated
   operands, string text, unanimity of all evaluable vias, and agreement with the old→new
   matcher (`xc=`). A function whose body changed and that is reachable only through pointer
   tables is refused (`ptr-only`); sites in changed bodies are re-found by unique best context
   (`context-unique`, conf 0.92).
