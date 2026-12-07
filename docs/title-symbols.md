# Title dump and hook symbols

Set `SKYLINEVICE_DUMP` to the root containing the original `eboot.bin`,
`shaders.rpf`, `sce_module/` and `pack/`. There is no drive default.
`SKYLINEVICE_SHADERS_RPF` overrides only `shaders.rpf`; explicit tool arguments
(e.g. `--archive` and Kyty `-Dump`) still take precedence. Retail-dependent
fixtures skip when neither shader setting is configured. A configured archive
can still be the wrong version for a fixture that checks a specific member.

Hook coordinates use the unwrapped **ELF** SHA-256, not the SELF digest and not
its AnyPS5 PE digest. Place scanner output in
`target/elfmap/resolved/<elf-sha256>.tsv` (or use `--symbols-dir`). Specify the
ELF to verify the identity or `--symbols` to pick a named TSV/JSON directly:

```text
py -3.12 tools/title-startup/installers/abi/attach_ps5_arena.py stock.exe stage/retail.exe --elf eboot.elf
py -3.12 tools/boot/r53_w1_profiles.py --menu --elf eboot.elf --pe stage/retail.exe --outdir profiles
py -3.12 tools/kyty/export_kyty_plan.py eboot.elf stock.exe stage/retail.exe
```

The bundled table is a retail 1.0 bootstrap fixture and registry. The 1.0 PE
has a separately pinned digest; supplying a different stock conversion
requires the corresponding `--elf` and `--stock-pe-sha256`. Installer byte
checks still apply, including on an alternate stock conversion. Symbol
resolution is not evidence that an old instruction window or ABI is valid
in a new build.

Attach writes `skylinevice_arena.svsym` beside the PE. Stage them together;
the DLL reads that sidecar on first startup use rather than falling back to
1.0 addresses. Tests that invoke a dependent crate's production code can
point `SKYLINEVICE_RUNTIME_SYMBOLS` at the staged 1.0 sidecar. The runtime
sidecar holds plain ELF VAs; convert to a PE RVA once, at the relevant use.

The exporter writes `<elf-sha256>.svkp`, `.svsym`, and `.json` together under
`target/kyty-plan/` by default. `run-kyty.ps1` verifies the ELF and sidecar hashes
and selects the plan by the ELF hash. It uses `eboot.elf` in the configured
dump if no `-Elf` is passed; unwrap the original SELF offline or pass an
explicit unwrapped ELF. Do not mix the ELF or plan from one build with the
content of another build.
