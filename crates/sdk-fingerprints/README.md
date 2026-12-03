# Scarlett FidelityFX loader fingerprints

The supplied SDK and the packaged Xbox loader share one validated implementation among seven documented SDK exports. The table identifies the SDK boundary and its direct title callers. Engine resource ownership and frame ordering require separate title evidence.

| SDK export | Packaged DLL RVA | Result |
|---|---:|---|
| `ffxDestroyContext` | `0x1290` | Validated. Both bodies span 118 bytes and 38 instructions. All 114 fixed bytes agree. The four-byte RIP-relative displacement at body offset 80 resolves in each DLL to the IAT entry for `api-ms-win-crt-heap-l1-1-0.dll!free`. The masked body occurs once in each DLL. |
| `ffxDispatch` | `0x1520` | Weak. All 35 bytes agree. This short export checks pointers and tail-dispatches through a function table. |
| `ffxConfigure`, `ffxCreateContext`, `ffxQuery` | `0x1310`, `0x1170`, `0x1420` | Each name exists in the packaged DLL, with different body lengths and fingerprints. |
| `ffxXboxGetUseFsr4Lite`, `ffxXboxSetUseFsr4Lite` | — | Absent from the packaged export table. Their masked bodies had zero hits. |

### Title lookup

Open the packaged **amd_fidelityfx_loader_xbox.dll** at preferred VA `0x180001290` for the validated destroy routine. Open **game_scarlett_master.exe** at VA `0x1428ef512` for the title call. The enclosing title unwind entry begins at `0x1428ef470`. The call targets thunk `0x145f3ffa0`, which jumps through IAT slot `0x146793fd0`. The existing title decompilation shows this caller releasing other resources, passing a context field to the destroy function and clearing it afterward. This supports a teardown role for the caller. The upscaler dispatch path is a separate caller at RVA `0x28ef700`. [Title decompilation](../../_decomp/ffx/ffx1.txt)

The EXE has four named imports from this DLL. REA independently identified the IAT RVAs as `0x6793fc8` (create), `0x6793fd0` (destroy), `0x6793fd8` (dispatch) and `0x6793fe0` (query). Its `inspect_pe_imports` evidence ID is `ev_34b23bfc9e42f52eb77c7296460d3f3fe7c8c0e21f50f4e31dc07b226bc87f81`. The TSV records six direct calls across those four imports. Each triple lists the containing unwind entry, the call instruction and the jump thunk, all as EXE RVAs. Add the module's actual load base when working with a rebased image. [Fingerprint evidence](../../evidence/sdk-fingerprint-matches.tsv)

### Inputs and scope

| SHA-256 | Input |
|---|---|
| `2326637cebc23ce2432b4fed8eac9e03d6b9bad99a413e7caf9df21e187dab42` | SDK 10.0.26100.9661 SamplesOnly, `Kits/FidelityFX/signedbin/amd_fidelityfx_loader_xbox.dll` |
| `431bdd2e26c0c8214fd7601140eb9fe6d8a249f5000539453a9a9b6a0b7c0ee8` | `G:/GTA6-Dump/amd_fidelityfx_loader_xbox.dll` |
| `e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993` | `G:/GTA6-Dump/game_scarlett_master.exe` |

The Gen9/Scarlett archive inventory had 11 distinct SHA-256 values across those directories and the related PIXEvt, front-panel and FidelityFX sample libraries. Every inventoried archive contained three ordinary AMD64 COFF descriptor objects and short import records. The ordinary objects had zero sections flagged for code or execution. In the six Scarlett GameKit archives the short import counts were 55 for D3D12, 27 for XG, 34 for ACO, four for DXCompiler, one for XDXCompiler and one for DStorage. The other five libraries were XBTC, BCPack, PIXEvt, XFrontPanelDisplay and the DX12 sample import library. The sample's Xbox loader DLL supplies machine code and documented export names. The local sample describes the five core entries and the two Xbox FSR4 Lite exports in `2026.10-GDKX-SamplesOnly/GDKSamples/Graphics/AMD_FSR/readme.md` and `Kits/FidelityFX/api/include/ffx_api_loader.h`.

To repeat the archive check from the repository root with PowerShell, ripgrep and LLVM:

```powershell
$libs = rg --files --no-ignore _SDK -g '*.lib' | rg '(?i)\\(gen9|Scarlett)\\|\\(PIXEvt|amd_fidelityfx_dx12|xfrontpaneldisplay)\.lib$'
$libs | ForEach-Object { Get-FileHash -LiteralPath $_ } | Group-Object Hash | ForEach-Object {
    $file = $_.Group[0].Path
    $info = llvm-readobj --sections $file
    if ($LASTEXITCODE) { throw "Could not read $file" }
    [pscustomobject]@{
        Library = Split-Path -Leaf $file
        SHA256 = $_.Name
        ShortImports = @($info | Select-String '^Format: COFF-import').Count
        Objects = @($info | Select-String '^Format: COFF-x86-64').Count
        CodeFlags = @($info | Select-String 'IMAGE_SCN_CNT_CODE|IMAGE_SCN_MEM_EXECUTE').Count
    }
}
```

### Reproduce the TSV

Run from `D:/SkylineVice` with Rust and PowerShell. The generator reads the main EXE to establish the import relationship and finds the packaged module next to it. Its stdout contains the SDK catalog and comparison results in one TSV, in symbol order.

```powershell
$sdk = rg --files --no-ignore _SDK -g 'amd_fidelityfx_loader_xbox.dll'
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'skylinevice-sdk-fingerprints-build'
$rows = @(cargo run --release --locked --quiet --manifest-path crates/sdk-fingerprints/Cargo.toml -- "$sdk" G:/GTA6-Dump/game_scarlett_master.exe)
if ($LASTEXITCODE) { throw 'Fingerprint scan failed' }
$report = Join-Path $PWD 'evidence/sdk-fingerprint-matches.tsv'
[IO.File]::WriteAllText($report, ($rows -join "`n") + "`n", [Text.UTF8Encoding]::new($false))
Get-FileHash $report
```

The recorded report hashes to `8fd32fad6bf82f109ff35ad43781a717f2057ea24363a42f663afa2d4eec76dd`. A second run reproduced it byte for byte. An independent PE-section read verified every raw body hash, the destroy call operand in each DLL, the exact 35-byte dispatch comparison and all six call-to-thunk-to-IAT chains.

### Matching rules and limits

- Each body starts at a named executable export. Chained x64 unwind records must form a contiguous extent. For exports without a primary unwind record, the decoder follows local branch arms through returns or tail jumps within a 512-byte cap and the next entry boundary. A gap, overlapping decode, unknown extent or malformed input stops the scan.
- The tool hashes the complete body and a normalized representation. It preserves opcodes, registers, ordinary immediates, structure offsets and internal branch displacements. External direct-branch and RIP-relative fields carry a typed target identity. AMD64 DIR64 base relocations use the preferred image base. The digest includes the field offsets, widths, kinds and targets. Unnamed external destinations must retain their RVA across builds. This conservative rule can miss equivalent moved helpers.
- Every masked pattern is counted at every byte offset in file-backed executable sections of both DLLs. Validation requires a unique occurrence at the same named export in each image, a matching normalized digest and an eligible SDK body. Aliased exports or multiple matching windows yield an ambiguous result. Bodies with fewer than 48 fixed bytes or 12 instructions are short. A jump body of at most three instructions is a thunk, and an otherwise eligible body with fewer than 12 distinct fixed byte values is common. These are conservative local thresholds. Uniqueness applies only to the two scanned images.
- `game_export_rva` and `game_export_va` identify the name-table entry even when its implementation differs. A blank entry means the name is absent. Import and call columns refer to the EXE. The call scan covers direct relative calls on a decoded instruction boundary within a title unwind entry and standard x64 RIP-relative IAT jump thunks. Indirect call paths, dynamically resolved functions and other modules are outside coverage.
- All comparisons use disk images. The results identify an SDK implementation in a packaged support DLL and static callers in the title. They establish neither runtime execution nor PC renderer integration.
