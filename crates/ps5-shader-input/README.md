# PS5 retail shader input prototype

This Rust crate resolves two PS5 retail compute programs from a local dump. The CLI reports the verified program name and dispatch metadata. The library keeps the verified input in an owned buffer for an eventual SPIR-V specialization pass.

```rust
use ps5_shader_input::resolve_clear_to_pixel;

let shader = resolve_clear_to_pixel(dump_root)?;
let metadata = shader.metadata();
let payload = shader.payload();
```

`metadata()` gives the AGC target, full workgroup dimensions and source wave size. `payload()` borrows the declared little-endian payload, which can include compiler metadata after the instructions. The specialization pass must determine instruction boundaries and preserve the source workgroup and lane semantics. `source_name()` identifies the program.

## Embedded clear-to-pixel

`resolve_clear_to_pixel` reads `Agc::Toolkit::cs_dcc_cleartopixel_frags_c` from the pinned readable retail SELF (`eboot.bin`, 195,555,354 bytes). It checks the AGC magic and version, declared extents, stage and register arrays, and the SHA-256 of the concatenated header and payload. The digest covers the two selected ranges.

| Item | Value |
|---|---|
| Header ELF VA | `0x0a3f2748` |
| Payload ELF VA | `0x0a41fd00` |
| Header SELF range, end exclusive | `0x0a440c38..0x0a440d68` (304 bytes) |
| Payload SELF range, end exclusive | `0x0a46e1f0..0x0a46e3d0` (480 bytes) |
| Stage and target | Compute (binary stage 0), target 14 |
| Dispatch metadata | `8 × 8 × 1`, Wave64 |
| SHA-256 of header followed by payload | `1a52cde39fcaecae8395f5b3b8d3a2972759b92f20b0451bb0c40c83ede30160` |
| SHA-256 of declared payload | `6b4bb7e6a3c2bb67978f7ce7bf358fd267935325ca752c7cda696af749c94cff` |

The retail toolkit constructor creates the shader object from these ELF addresses. The clear materialization helper binds that object before the conditional dispatch. [Retail clear-to-pixel evidence](../../docs/history/ps5-first-shader-pass.md)

## Archived CollectTriangles

`resolve_collect_triangles` reads `vfx_triangleClip:CS_CollectTriangles_1b1466d3_Wrapped` from `shaders.rpf`.

| Item | Value |
|---|---|
| File | `shaders.rpf`, 246,563,760 bytes |
| Record range, end exclusive | `0xdbd13e4..0xdbd2bf0` |
| Wrapper marker | `0xdbd1420` |
| Payload start and length | `0xdbd1560`, 5,776 bytes |
| Stage and target | Compute (binary stage 0), target 14 |
| Dispatch metadata | `1024 × 1 × 1`, Wave64 |
| SHA-256 of length-prefixed name through payload | `08c6cbd5baa06c34ac79b145113ecc4a60243353cbc8be54551ff2c0bbc5d15d` |
| SHA-256 of declared payload | `5721ba81c38a42caf720583070dcf39cda72e55310906a19d656ffdf6571b499` |

The resolver reads 6,156 bytes at the pinned offset. It checks the archive length, wrapper and AGC stage, record and register-array bounds, and the complete record digest. The digest covers the metadata as well as the payload. Integrity checking at runtime is scoped to the selected record. A read-only development check also matched the full archive digest in the census documentation. The PSR catalog covers embedded ELF programs referenced by ELF virtual address. This prototype resolves the separate archived TriangleCollection program using physical file offsets. [Census parser](../../tools/census/ps5-shader-census.py) · [Retail shader evidence](../../docs/engine/ps5-shaders.md) · [PSR catalog](../../evidence/ps5-psr-catalog.tsv)

The prototype ends at input resolution. Engine dispatch binding and SPIR-V specialization remain outside its scope. The crate contains only code, metadata and synthetic test records. It reads the local title payload into memory without exporting it.

## Verification

Run from the repository root.

```powershell
cargo test --locked --manifest-path crates/ps5-shader-input/Cargo.toml
cargo run --locked --manifest-path crates/ps5-shader-input/Cargo.toml -- $SKYLINEVICE_DUMP clear-to-pixel
cargo run --locked --manifest-path crates/ps5-shader-input/Cargo.toml -- $SKYLINEVICE_DUMP
```

The CLI defaults to `collect-triangles` when the program argument is omitted. On `$SKYLINEVICE_DUMP` it reports clear-to-pixel as compute target 14, 480 bytes, `8 × 8 × 1`, Wave64 and CollectTriangles as compute target 14, 5,776 bytes, `1024 × 1 × 1`, Wave64. Synthetic tests cover valid inputs, wrong stages, truncations, invalid extents or array pointers, and structurally valid header or payload changes.
