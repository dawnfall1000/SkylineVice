# Shader archive coverage

Run the full scan for renderer batches in Git Bash at the repository root. Set the Scarlett directory to include the saved comparison trace. It is optional for a PS5-only run.

```bash
export SKYLINEVICE_SHADERS_RPF=F:/GTAVIPS5/shaders.rpf
export SV_SCARLETT_CENSUS=E:/SkylineVice-Scarlett
bash tools/boot/world-batch.sh <new-label> <previous-stage/skylinevice_arena.svsym> <prior.log.err>
```

The runner compiles and tests the mounted catalog while staging. Follow the normal [boot procedure](boot-howto.md) including the staged PE boundary census. After boot, add the current log to the same batch without recompiling. For example, the following reproduces the world70zb audit.

```powershell
py -3.12 -B tools/census/test_archive_coverage.py
py -3.12 -B tools/census/archive_coverage.py target/world70zb target/ps5-kyty-world70za.log.err target/ps5-kyty-world70zb.log.err --archive F:/GTAVIPS5/shaders.rpf --scarlett E:/SkylineVice-Scarlett
```

## Accounting rules

1. Read the local base and final-init FXDB members at 0x40000 and 0xE980000. Independently parse SGD5 with Python and the engine's Rust readers. Match every visible SGD5 and sgaProg marker in this retail RPF to its table offset. Reject unexpected markers, short reads, out-of-range references and unparsed member tails. This is a build-specific check. Review new layouts or packed members before accepting another build.
2. Identify stages by member, family and ordinal. Keep every wrapper including retail skips and unsupported programs. Resolve all six raw local selectors before applying graphics or compute precedence. Verify the effect, technique, variation, pass record, stage tuple and reference counts. Hash the raw ISA locally. Never merge duplicate code at different ordinals.
3. Probe the primary and fragment independently for every link the adapter can expose. Reuse a pixel probe only with its producer in the same member. A generic lowering refusal may require material-specific reflection. Keep it alongside route results. Report unsupported linkages and adapter failures explicitly.
4. Read VGT_SHADER_STAGES_EN independently from each ready vertex header. Require both model and proxy results for **every** main fast-launch pass. Reject new register configurations, adapter disagreements, duplicate or absent results and wrong stage pairs. Opcode patterns can explain refusals but cannot exclude candidates. The model TSV also exercises ten aggregate compute cases.
5. Compare supplied normal boot logs with the mounted pass and stage identities. Coverage records observed model direct and indirect draws, primary, private and cleared proxy draws, meshlet material dispatches and named model pass refusals. Unnamed failures, other jobs, dynamic state combinations, bindings, submission, retirement and presentation need their own evidence. Compare [Scarlett requests](scarlett-pipelines.md) separately. A shared stage set can serve multiple PS5 effects and pipeline states.

## Reading a batch

Use `target/<label>/archive/verified.json` only after a successful run. The audit removes the previous receipt first. The receipt identifies the archive SHA-256, tables, probes and optional Scarlett totals. It certifies accounting. A shader refusal is a result, and a missing result fails verification.

| File under archive/ | Purpose |
| --- | --- |
| main/ and init/ stages.tsv, isa.tsv, references.tsv | Raw ranges, SHA-256, readiness, refusal reasons and selection counts, including zero references |
| main/ and init/ passes.tsv | Every variation, its original pass offset and exact stages with independent compiler results |
| coverage.tsv | Both catalogs with route results and observed log line numbers. Named refusals come first. Untested means the route was outside that probe's scope. |
| techniques.tsv | Sibling effects and distinct stage sets sharing each technique |
| handout_gaps.tsv | First request order for unambiguous Scarlett mesh mappings without a passing model or proxy check, when the trace is supplied |

Keep these outputs local. For the verified counts and known gaps see [world70zb](../engine/boundary-coverage/world62.md#world70zb-complete-shader-archive-accounting).
