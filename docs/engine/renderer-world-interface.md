# World renderer interface — native retail records

Status: **implementation in progress, not an observed rendered-world milestone**.
This work does not introduce `set_world`, a mock heightmap, an independent camera, or placeholder
entity meshes. The owner rejected that interpretation of the generated task. The source of scene
geometry, transforms, materials, and camera state is the running retail title.

## Engine-to-native entry points

All addresses below are retail ELF VAs; PE RVA = VA + `0x10000`. New entry thunks are byte-checked
against the original executable and replay stock outside a native thread render-state scope.

| Entry | Inputs | Native owner |
|---|---|---|
| `011FD3C0`, `01200FF0`, `011FC350` | render-job argument is the title phase object | `native_geometry/opaque_list_jobs.rs`, job types 69, 70, 71 |
| `002EBB00` | SysV `rdi=binding set`, `rsi=context`, `edx=pass index` | `native_geometry/material_bind.rs` |
| `002E2040`, `002DD270` | SysV `rdi=geometry group`, `esi=item index` | `native_geometry/item_entry.rs` |
| `0008DF30` and existing reader-draw entries | current engine bindings plus draw arguments | `sv-prim/startup_reader_draws.rs`, fallback `world_pass_provider.rs` |
| `0001F280` | native thread state and direct mesh workgroup count | `native_geometry/mesh_route.rs` |

The host exports added for the three new engine cuts are:

```rust
extern "sysv64" fn skylinevice_apply_effect_technique_bindings(
    set: usize, ctx: usize, pass_index: u32, image: usize, tls: usize,
) -> Handled; // { value: u64, handled: u64 }

extern "sysv64" fn skylinevice_world_item(
    image: usize, entry: u32, group: usize, index: u32, tls: usize,
) -> u32;
```

These are internal ABI bridges, **not application APIs accepting arbitrary pointers**. The caller
must be the title worker with its live phase/geometry objects and matching TLS. The installer
supplies image/TLS and preserves the displaced entry instructions on the stock continuation.

### Lists

For job types 69/70/71, phase-list record pointer is:

```
*(u64*)&D4B61A8[338 * render_buffer_high_dword + 132 + 6 * phase_u32_at_12]
```

The job consumes the 40-byte list header at record `+280`, `+320`, or `+360` respectively.
A header has signed count at `+28` and entry-array pointer at `+32`. Entries are 32 bytes;
`+8` is the render-proxy object, `+18` the pass mask, `+20` the class mask, `+28` the batch key,
and `+30` lane bits. The native runner preserves mask filtering, batch callbacks, proxy slot-6
calls, and the selector-dependent two-pass loop. See `engine/world-draw-path/E1.md`.

### Material bindings

The binding set carries effect at `+0`, constant-source pointer array at `+8`, texture array at
`+16`, and optional prebuilt 16-byte constant records at `+48`. The title's technique selector
comes from TLS `-2372`. Native pass identity and resource/user-data layout come from the mounted
FXDB registry. **A native pass handle is opaque**: no stock `pass+0x79`, stage-pointer, or hardware
cache read is valid on it.

The native binder handles the mapped CPU texture/constant bind-list branches and fixed-state
recipe overrides. Failed or panicking publication rolls back the touched CPU state; the live
export then invalidates the linked pass and pending recipe so the following draw cannot reuse
the previous material. Frame-owned transient allocations are retired normally, not rewound.

### Geometry items

`item = *(u64*)(*(u64*)(group+8) + 8*index)`:

| Offset | Meaning |
|---|---|
| `+0x08` | vertex-buffer engine root |
| `+0x10` | index-buffer engine root |
| `+0x20` | vertex declaration |
| `+0x38` | optional meshlet-set selection data |
| `+0x40` | meshlet wrapper |

Root element count is `u32 +8`, stride is `u16 +0xC & 0xFFF`, auxiliary view pointer is at `+0x28`,
and vertex-layout pointer is at `+0x40`. Native root resolution is
`sv_prim::startup_prim_rawview::resolve_root(image, root)`. Its leased buffer, base, size and
allocation generation are used directly: **static vertex/index data is not reuploaded per draw**.

Classic attributes use the declaration and engine stream layout. Raw vertex pulling uses a
scoped native root-backed storage-buffer descriptor, matched to the first qword of graphics
inline range 0 in the FXDB user layout. It does not encode or reinterpret a console V#.
The resource tracker is told about this raw root before either classic or mesh emission.

Fast-launch NGG stages are lowered through the existing mesh-shader transformer. The meshlet
CPU header, alias range, native buffer, and alias lease are now acquired under one pool lock;
the exact snapshot is used for descriptor binding, preventing a prefix/placement-generation race.

### Transforms, camera, textures, depth

No second coordinate conversion or model transform is synthesized. The title's scene/model
producers and constant publications remain the source of model/camera inputs. This avoids
introducing an independent handedness convention; **their actual rendered placement and camera
movement have not yet been visually verified by this batch**. Controls and camera constants:
`howto/camera-and-controls.md`.

Textures resolve through the existing native streamed-texture registry; unsupported texture
shapes/formats retain the upstream logged checkerboard fallback described in
`engine/ps5-streamed-texture-assets.md`. This batch adds no substitute world mesh or terrain grid.

Fixed-function state comes from title interner records; the mapped opaque state uses reverse-Z
`GREATER_OR_EQUAL` depth test/write and stencil replacement. Pipelines use the selected native
attachment formats, including depth/stencil aspects. Repeated dynamic-rendering scopes now emit
a STORE-to-LOAD/write dependency even when attachment layouts do not change.

## Verification and limits

The isolated release stage gate succeeded after the final review corrections:
`target/te3ff-stage/cycles/te3ff-release/`: 2,999 retarget rows, zero original-ELF or staged-PE
patch mismatches, and no unresolved armed imports. SDL's initial Visual Studio-generator build
failed on `generate.stamp`; using the already-installed VS-bundled Ninja built SDL successfully.
Final test/build receipts are in `engine/world-draw-path/implementation-status.md`.

A successful build or CPU fixture is **not evidence of an actual title draw**. No title boot was
run by this resumed implementation batch. The boundary census on that staged PE still reports
959 candidate edges at 262 entries. It is conservative (some engine-state-only bodies are meant
to run inside the scope), but the reachable console frontier also remains incomplete. The
pre-boot rule therefore has not been satisfied.

Known incomplete contracts, not success paths:

- Active meshlet-set Path A handle selection (E4) is named and skipped; no guessed fallback item.
- Prebuilt material scalar branches requiring legacy-storage-relative address encoding are named
  and refused; they need a native semantic consumer, not a fabricated offset.
- Inline range 0 element 0 is served as storage; other inline elements and UBO usage are refused.
- `0009B250`, `00301320`, related pass/item runners and remaining proxy-frontier consumers need
  native ownership or complete branch proofs. Existing AGC guards are loud stops, not native owners.
- Terrain job 72, further world jobs, full lighting/composition and several `native_geometry::submit`
  paths are not completed by these cuts. Debug scene-target blitting is not a lighting milestone.
- No rendered terrain/entities, camera movement, stable in-world frame time, resize/shutdown soak,
  or zero-VUID world run is claimed. Those task acceptance criteria remain open.

Do not start a soak or claim a navigable world merely because these source-level entry points
exist. Close the static frontier, stage the integrated batch, then validate normal startup with
window captures and validation enabled.
