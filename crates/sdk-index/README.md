# Scarlett SDK identification database

Open `evidence/scarlett-sdk.sqlite` with any SQLite reader, or run the Rust CLI from the repository root. It accepts a function start or instruction address from [Zword](../../docs/history/producer-evidence.md#replay-an-index-lookup-with-zword) as an RVA or preferred VA. For a live process, subtract its actual module load base first.

```powershell
$manifest = 'crates/sdk-index/Cargo.toml'
$db = 'evidence/scarlett-sdk.sqlite'
cargo run --quiet --locked --manifest-path $manifest -- query $db function 0x14193de10
cargo run --quiet --locked --manifest-path $manifest -- query $db method CreatePlacedResourceX1
cargo run --quiet --locked --manifest-path $manifest -- query $db site 0x1416f71fb
cargo run --quiet --locked --manifest-path $manifest -- query $db slot 0x1f0
cargo run --quiet --locked --manifest-path $manifest -- query $db import D3D12XboxCreateDevice
```

In the supplied executable, `function 0x14193de10` finds placed-texture calls at RVAs `0x193dff8` and `0x193e2d4`. The middle call at `0x193e1b4` uses the committed-resource method. Each result carries its archived observation row and byte-check status. Use Zword on the verified Scarlett PE to inspect the receiver and its inputs at those instructions and follow the enclosing title routine to the resource producer. A function range in the database comes from PE x64 unwind data. Optimized functions can have multiple ranges or no unwind entry.

The `slot` result for `0x1f0` contains both `D3D12Device::CreateComputePipelineStateX` and `D3D12GraphicsCommandList::CopyMemoryToMemoryX`. The `site` query reports the evidence from the archive and all SDK declarations compatible with the decoded displacement. A `method` match requires the recorded receiver, the recorded method name, and an x86-64 memory-indirect call or jump with the method's byte displacement. The original observation retains its confidence, producer, consumer, lifetime and unresolved questions. The same instruction can have observations from multiple investigations.

## What identifies a function

| Lookup | Source and coverage |
|---|---|
| Imported symbol | 587 import-address entries read from the title PE. The SDK export join uses both DLL and symbol names. |
| Byte-identical SDK procedure | 33 SHA-256 fingerprints of named exported procedures in the supplied Scarlett D3D12 and XG DLLs. Each spans the raw bytes of an executable unwind range starting at the export and at least 32 bytes long. The title's unwind ranges produced zero exact-body matches. Recompiled, relocated, or inlined procedures can have different bytes. Use `query $db hash <sha256>` with bytes from the same raw range. |
| Receiver and slot | 3,260 method rows across 90 D3D/DXGI tables, the XG texture address computer, and eight DirectStorage interfaces plus their IUnknown base. Each inherited entry identifies its declaring table and source line. The three standard IUnknown slots in the DirectStorage hierarchy use line zero. D3D table entries independently match all 3,164 entries in the archived slot dictionary. |
| Annotated title instruction | All 2,196 producer observations retained. The builder recomputed 1,377 available archive byte windows against the executable, all matched. 169 records join to an SDK method via reported receiver/name and decoded displacement. Two of those records have inferred confidence. |

This database covers the listed headers, DLL exports and archived sites. More interfaces, unobserved call sites, private SDK methods and inline implementations remain outside this coverage. SDK declarations identify downstream calls. The engine code preparing those calls retains its own identity.

## Rebuild

```powershell
$headers = rg --files _SDK | Where-Object { $_ -like '*\GXDK\gameKit\Include\Scarlett\d3d12_xs.h' } | Select-Object -First 1
$include = Split-Path $headers
cargo run --locked --manifest-path crates/sdk-index/Cargo.toml -- build $include 'G:\GTA6-Dump\game_scarlett_master.exe' '_decomp/xbox-dx-call-inventory/producer-observations.tsv' 'evidence/scarlett-sdk.sqlite'
```

The builder checks the executable SHA-256 and constructs a replacement database in a temporary file. It publishes the file after the SQLite transaction and integrity check complete. The archived RVAs apply to game version 1.0.2.1, preferred image base `0x140000000`, executable SHA-256 `e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993`. The supplied SDK identifies itself in `gxdk.ini` as October 2026 GXDK, edition 261000, build 10.0.26100.9661. The SDK build used to compile this title remains unknown. Provenance for the three headers, SDK DLLs, GXDK edition file, executable and observation TSV lives in `sources`.

```sql
SELECT key, value FROM metadata;
SELECT name, sha256 FROM sources;
SELECT module, symbol, size, sha256 FROM sdk_function_hashes;
SELECT lane, map_row, producer_name, inputs, owner, retirement, gap
FROM identified_calls WHERE site_rva = 0x16f71fb;
```
