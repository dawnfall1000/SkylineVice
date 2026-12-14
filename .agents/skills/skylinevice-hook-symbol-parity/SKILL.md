---
name: skylinevice-hook-symbol-parity
description: Use for PS5 hook rebinding. Prove 1.0 PE parity offline.
version: 1.0.0
author: Nous Research
license: MIT
metadata:
  hermes:
    tags: [skylinevice, ps5, offline-validation]
    related_skills: [ps5-static-import-boundary, skylinevice-retail-boot]
---

## When to Use

Use when moving PS5 startup hook sites, data cells, or return-address filters from literals to resolved symbols.

## Always-on rules

- Never add a new literal title ELF VA/RVA in Rust, installers, cdb fragments or plans: add a named row to `tools/title-startup/installers/retail-1.0-symbols.tsv` (reuse canonical IDA names, never rename rows) and read it through `sv_core::sym!` / `installers/symbols.py`; attach writes `skylinevice_arena.svsym` beside the PE. Hooks must resolve per eboot (`crates/sv-elfmap` scanner/resolver) so a title update is a rescan, not a rewrite.
- Game data comes from `SKYLINEVICE_DUMP` (dump root; `SKYLINEVICE_SHADERS_RPF` override). No hardcoded drive paths; data-dependent tests skip with a message naming the variable.
- Parallel conversion: split candidate files into disjoint sets per worker; the carrier TSV is `merge=union` in `.gitattributes` so appended rows merge; at integration check that no name maps to two values. Workers run `cargo check` only; the parent runs tests and stage-gate once.

## Workflow

1. **Classify each candidate by coordinate space.** ELF VA and AnyPS5 PE RVA (+0x10000) are different spaces; a literal matching both is unresolved until its use proves which. Never call a size, hash, opcode, displacement, count or field offset a symbol from its numeric range. Low mapped VAs can still be real stock helpers or sentinels, so audit below the scan cutoff too.
2. **Find every consumer before changing a const.** Search the whole workspace: sibling and `#[path]` modules, imports, const aliases, match patterns, const contexts (`len()`, const asserts), fixtures. A typed consumer in another worker's file changes in the same integration; never re-hide the old literal to keep its const type. Check that the crate has `sv-core` as a normal dependency: a dev-dependency compiles tests but cannot bind production calls.
3. **Convert by shape.** Scalars -> `static Address`; stored tables -> `LazyLock`/owned arrays; runtime match arms on addresses -> guards; separate `*_COUNT` consts for const contexts. Re-sort binary-searched tables by the resolved key; never sort index-keyed recipe tables.
4. **Prove parity.** Keep a ledger (file, line, name, old literal, bias). Resolve every new `sym!` name (+ bias) back to the removed literal, then re-scan the changed sources with the AST, independent of the seed inventory: struct-table operands and unregistered cells are missing from address-index matches.
5. **Respect the append-only carrier.** When an existing row disagrees with a stock RIP-relative operand, keep the old row, add a distinct byte-verified name, and flag the stale installer row to its owner.
6. **Gate at integration.** Generate the sidecar from the merged carrier, run lib tests serially with `SKYLINEVICE_RUNTIME_SYMBOLS` set (shared-state fixtures flake in parallel), require a byte-identical stage-gate `retail.exe` and the same DLL export set, and run the Kyty plan simulation. Keep sidecars outside the PE so retarget bytes stay comparable. Wait for a copied cargo target dir to finish copying before running cargo on it.

## Post-call detours

- Disassemble the entire stock caller on instruction boundaries and enumerate direct incoming edges to the overwritten interior. If a distinct stock path enters past the first displaced instruction, preserve its behavior with a separately byte-checked retarget to the matching replay point, not the thunk entry.
- Validate the original CALL plus continuation and the alternate edge before writing either patch. Resolve rel32 targets through PE symbols and leave the original CALL untouched so its arguments and return PC remain intact.

## Merging the carrier after parallel workers

- After union-merging worker branches, dedupe rows by name before loading: `installers/symbols.py` refuses a repeated name even when both rows carry the same VA (workers independently add the same canonical name with different evidence/stock fields). Keep the first row per name, and assert the dropped rows' VAs equal the kept one; a name with two different VAs is a real conflict to resolve by hand.
- Then `symbols.load(symbols.CARRIER)` must succeed before any build or test.
