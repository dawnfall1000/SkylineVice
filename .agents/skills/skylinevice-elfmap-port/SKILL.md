---
name: skylinevice-elfmap-port
description: Use when porting hooks to a new eboot. Use sv-elfmap.
---

# SkylineVice: resolve 1.0 hooks on another eboot (sv-elfmap)

Code: `crates/sv-elfmap` (standalone workspace, own Cargo.lock) + `tools/port/` on branch `port/v1002`. Formats: `crates/sv-elfmap/SCHEMA.md`.

## Commands
- Self-test (identity, re-linked shifted copy, shifted+mutated copy): `bash tools/port/run-elfmap.sh selftest` (~2.5 min). Must show `0 ok-but-WRONG-VA` in all three.
- New dump: `bash tools/port/prepare-update.sh <dump> <label>` (eboot.bin SELF -> unwrap_self -> ELF, modules, resolve, relink PE, `pe_bias_check.py`).
- Consumers: `tools/port/resolved.py` `Resolved(tsv).va_key(0x...)`; never use non-`ok` rows.

## Rules learned
- Key = legacy 1.0 ELF VA; installers' `app_retarget` rows are PE RVAs (subtract 0x10000); `retail+0x...` in cdb/JSON are PE RVAs too.
- Keys inside an instruction (imm/disp patches, e.g. `START=0x0656B019`) are real: anchor on the containing instruction + `ioff`, don't drop them as non-boundary.
- Capstone linear sweep stops at undecodable bytes; set `md.skipdata = True` or classify with the Rust scanner (iced-x86).
- Duplicate-signature virtual methods need pointer-cell edges: anchor cells on the nearest code-referenced cell (vtables are referenced at `vt+0x10`, below or above the slot) and on rare pointer-run neighbours; skip neighbours pointed to from >64 cells (NullVirtual etc.).
- A changed function reachable only through pointer tables must be refused (slots move); code edges from identical bodies may carry changed callees.
- Consistency must block and recompute: an entry later found inconsistent (via disagreement, matcher `xc` differs) has dependents derived from it — clear all `xref` results and re-propagate until nothing new is blocked.
- Matcher cross-check maps intra-function offsets only for body-equal pairs.
- ELF >= end of the last RW PT_LOAD memsz (seg with flags 0, e.g. 0x0E7CB970) is relinker/PE storage, not title data: layout-dependent, not resolvable by matching.
- Relinker and module unwrap are deterministic (1.0 PE f0936493 reproduced byte-for-byte).
- A FIH game package (`\x7FFIH`) needs no key: read members in process with `crates/sv-pkgfs` (skill `ps5-fih-pkgfs`). The small entitlement `.pkg` files beside it hold only `param.json` and are encrypted. Never conclude "not decryptable offline" before probing the outer PFS.
- Package SELFs carry magic `5414f5ee`. The body is the same plaintext as the dump's `4f153d1d` SELF; only the magic differs. `prepare-update.sh` normalizes the magic, unwraps, and refuses unless the result is an ELF.

## New-version intake
1. Take the eboot from the main game package, not from zips: "backport"/firmware zips beside it carry patched variants (several distinct hashes for one version). Extract `eboot.bin` and `sce_module/*` from the package with sv-pkgfs (or mount the package; `run-kyty.ps1 -Pkg`, `SKYLINEVICE_DUMP=<file>.pkg`) and point `prepare-update.sh` at that folder or at the `.pkg`. A `*.pkg.part` is still downloading.
2. Byte-diff the new eboot/ELF against the current one before trusting the version label. Equal apart from the SELF magic means the old dump already was this version and there is nothing to port. A zip variant typically differs by a few dozen firmware stubs written into `int3` padding, with import calls redirected to them.
3. Report coverage for the hook names, not just entries: map every `retail-1.0-symbols.tsv` name through its legacy key to the resolved table and count ok / refused / no-entry / moved. Names with no carrier entry (installer anchor rows) need adding to the elfmap carrier before they can follow a real code move.
4. Under KytyPS5 the backport stubs are unnecessary (the base supplies the imports): prefer booting the unpatched ELF of the same build; ask the user if unsure.
