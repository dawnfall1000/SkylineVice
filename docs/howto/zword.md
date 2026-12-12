# Zword for PS5 retail

Use Zword for the first static pass. Keep the durable analysis in the existing IDA and Git workflow. The game boot goal can remain paused during tooling work.

## Short queries

Run from the repo root. These commands do not run the title or write to IDA.

```powershell
py -3.12 -B tools/zword/retail.py lookup 0009D074
py -3.12 -B tools/zword/retail.py decompile DrawModelGeometryByMaterialSelection --find RunRetailPassDraw --lines 2
py -3.12 -B tools/zword/retail.py decompile 0009B250 --start 417 --lines 12
py -3.12 -B tools/zword/retail.py decompile WaterScalarRangeWriter --find 1e6a8
```

The wrapper uses the known function start from IDA and passes `--assume-entry`. Never use an interior instruction label as a new function boundary. `lookup` also handles data and interior sites. It returns up to 600 characters per comment by default. Use `--chars` to adjust this.

Each decompile saves a local UTF-8 file in `target/zword/ps5-retail/<eight-digit-VA>.c` with the binary ID, graph and artifact pins, annotation revision and analysis status. Body line numbers exclude the three header lines. Displayed lines are capped at 320 characters. The saved file contains the full returned text. A fully paged result can still have **partial** analysis. Verify branch sites, bytes, types and inferred arguments before applying names or changing the renderer.

In the 0.2.1 smoke test the original 0031CB40 called the named 0009B250 in the generated text. The 12,843-line 0009B250 result includes the C68/C78 selection and 00920E20 shows the 1E6A8 mirror store. All three are partial. Keep the existing manual excerpt and the Hex-Rays files under `target/pseudoc/00` intact.

## Where the knowledge lives

| Record | Location and update rule |
|---|---|
| Reviewed PS5 addresses, names, comments, prototypes and types | Git in `_decomp-text/ps5-retail/`. Preserve evidence, aliases and limits in the normal batch and verification tables. |
| Canonical PS5 database | `_decomp/ps5-retail/retail.i64`. One writer verifies the ELF, applies the batch, reopens it and refreshes the text export, dependent pseudo-C and query pool. |
| Zword | Per-user store under `~/zword/store`, keyed by SHA-256. Regenerate from the local executable and tracked text. The local store and generated title pseudo-C stay out of Git. |
| Other builds | Use separate binaries and their own verified addresses. This adapter only accepts the PS5 ELF below. |

Run `py -3.12 -B tools/zword/retail.py sync` after the IDA text export. It checks the SHA-256 of `_decomp/ps5-retail/eboot.elf`, imports it and projects function and global names in batches of at most 4,096. It checks each write against the expected revision and reads back the resulting names. Rerunning after interruption reconciles remaining edits. Resolve conflicts and obsolete managed names explicitly. Write new findings back through the normal IDA process before relying on them.

The initial projection included 4,301 function and 11,661 data names. The 42 names over Zword's 128-byte limit retain their full spelling in Git. All 253,823 instruction labels and the original comments remain available through `lookup`. The bridge does not treat instruction labels as functions, truncate canonical names, translate IDA types automatically or push inferred Zword types back to IDA.

## Local setup and verification

Follow the [release verification instructions](https://github.com/sai2fast/zword/blob/v0.2.1/docs/install.md#prebuilt-binaries). This machine uses the Windows x64 v0.2.1 archive, build `f1623bdaf8a3`. Its SHA-256 was `60d4d46adfffd6e2107947a9810169f0caaf53d0d774a2c1365c05e028629c17`. The archive and both executable hashes matched the published qualification receipt. The directory is on the user PATH. The adapter also checks the configured installation path and accepts `ZWORD_EXE` and `ZWORD_STORE` overrides.

For a new Codex installation, register one local stdio server with the [compact tool catalog](https://github.com/sai2fast/zword/blob/v0.2.1/docs/quickstart-agents.md). Run registration once, then start a fresh Codex session if the server is absent from the current tool list.

```powershell
$bin = "$env:LOCALAPPDATA\zword\zword-v0.2.1-x86_64-pc-windows-msvc"
New-Item -ItemType Directory -Force "$HOME\zword\samples" | Out-Null
codex mcp add zword -- "$bin\zword-mcp.exe" --store "$HOME\zword\store" --import-root "$HOME\zword\samples" --tools compact
py -3.12 -B tools/zword/retail.py sync
codex mcp get zword --json | py -3.12 -B tools/zword/check_mcp.py
```

The configured import root is an isolated samples folder. The CLI imports the original local ELF directly once. Use its ID in MCP to avoid exposing the workspace, copying the ELF into samples or hashing it for every query.

```json
{"binary_id":"8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a","address":"0x31cb40","assume_entry":true,"max_bytes":1400}
```

Use that input with `decompile`. Follow the returned cursor when more context is necessary. For an exact site use `compact_evidence` and verify the cited control instruction. The smoke check launches the configured process and verifies two pages of the same artifact. It measured 22 tools and 32,133 bytes of compact catalog JSON. This measures schema size only. No comparison of total tokens against REA has been run.

Zword reported private store files and a Windows parent-directory trust warning for AppData involving CodexSandboxUsers. The installation did not change Windows ACLs. The server uses stdio only. The previous REA registration remains available during the transition.
