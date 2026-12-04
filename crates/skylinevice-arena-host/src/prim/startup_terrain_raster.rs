//! Terrain virtual-texture raster recipe (row 181, `UpdateTerrainVirtualTextureState` ELF `0354A0F0`; r53-g5).
//!
//! ELF VAs; PE RVA = VA + 0x10000. Static evidence from the retail ELF (private IDA analysis) and the r49 lowering
//! report; nothing here has been observed live. Evidence file: `target/handoff-r53-g5.md`.
//!
//! # The draw, as the engine issues it (`0354C5B0..0354C95C`, profile-off arm)
//!
//! For each live record of the SoA container at `C35A0B0 + 0x1A10*(i>>4) + 0x1A0*(i&15) + 0x15510`:
//!
//! 1. `sub_920CA0(rec[+0]) -> sub_91F1A0` activates the scheduler item that owns the destination page target
//!    (a native attachment set, resolved by `chokes::current_targets`).
//! 2. `ctx+121D0 := RetailImRectangleVertexRecipeOwner (0E7BB878)`; `ctx+1222D := 0x11` (the engine's
//!    *rectangle list* primitive: the pass-and-draw owner `00074A50` is `ApplyRetailRectanglePassAndDrawState`
//!    and `011ED3A0` resets the primitive to 4 afterwards).
//! 3. `000FC310(ctx, 3*count, 24, &E7BB8E0[ctx+12110])` reserves `3*count` transient vertices of stride 24
//!    (shared CPU page allocator; the console half is the DCB rollover at its `LABEL_2`), stores the count in
//!    `E7BB8B0[..]`, `1` in `E7BB880[..]` (instances) and the first vertex in `E7BB8E0[..]`.
//! 4. Per entry (16 bytes at `rec+8+16*k`, `count = rec[+0x198]`): the 24-byte vertex triple
//!    `v0 = (x, y)`/`uv(u0, v0)`, `v1 = (x, y+s)`/`uv(u0, v1)`, `v2 = (x+s, y+s)`/`uv(u1, v1)` with
//!    `x = float(low32(entry[1])) * s`, `y = float(high32(entry[1])) * s`, `s = [009C7AF7C]`, `u0, v0` from
//!    `entry[0]+0x14`, `u1, v1` from `entry[0]+0x1C`. Each vertex is `{pos.xy @0, 0 @8 (z), 0 @12 (rgba8),
//!    uv @16}` (the interned im record, stride 24). A rectangle list implies the fourth corner
//!    `v3 = v0 + v2 - v1` = `(x+s, y)`/`uv(u1, v0)`.
//! 5. The same loop appends one 8-byte job per entry to the CPU batch at
//!    `C35A0B0 + 0x1008*[C36C324] + 0x12278` (`+4` count, at most `0x1FF`, records from `+8`): the indirection
//!    update list consumed by `0354E126` (native: `startup_row181_terrain_indirection`).
//! 6. `011ED3A0 -> 00074A50(ctx, E7BB8B0[..], E7BB880[..], E7BB8E0[..])` issues the draw.
//!
//! # What the shared reader-draw entry gives, and what it cannot
//!
//! `startup_reader_draws::rectangle_entry` classifies the targets and pass slots and asks the registered
//! pipeline providers. This module is the provider for the terrain pass. A rectangle list is not a Vulkan
//! topology: the draw needs the fourth vertex of every rectangle, so the provider uploads the expanded triangle
//! list ([`expand_rect_list`]) as vertex stream 0 and must replace the `Auto { vertex_count: 3*count }` call by
//! [`expanded_call`] (`6*count` vertices). The reader-draw entry has no such override yet; the exact two-line
//! integration is in the handoff (`NativePipeline::call`).
//!
//! # Programs
//!
//! VS 6341 (`ps5 effect terrain_virtual_texture`, family 0) lowers through sv-shader: two vertex-fetch
//! `StorageBuffer`s (`USER[4]+0x10`, `USER[4][0x30]`), the im vertex contract (matrices from the pending A block
//! `[0,64)` and F block `[0x160,0x1A0)` in push constants). PS 6100 (`PS_VirtualTextureWrite`, family 1) lowers
//! since r53-g5 (`sv-shader::lane_uniform`: the T# index of the implicit-LOD sample at `0x318` is
//! `s_buffer_load_dword`-derived, hence lane-uniform). Its descriptors:
//!
//! | binding | kind | source | engine meaning |
//! |---|---|---|---|
//! | 0 | storage buffer | `USER[4]+0x0` | constant block; dwords `+0x144`/`+0x14C` hold descriptor-table slots of the two source layers |
//! | 1 | runtime sampled-image array (32-byte T#) | `USER[0]{0x10}+0x0[]` | the engine's global descriptor table (`0E7911F8`, slot = address/32) |
//! | 2 | storage buffer | `USER[4]+0x20` | per-tile parameter rows read with `idxen` (waterfall T# indices from here) |
//! | 3, 4, 5 | static samplers | none | fixed S# words in the program |
//! | 6 | storage buffer | `USER[0]{0x10}` | count of live array elements (`RuntimeSampledImageCount`) |
//!
//! Bindings 0..2 and 6 need the join of an sv-shader `ResourcePath` to the engine slot that feeds the same
//! user-data dword (`SlotKey::dword`), which `startup_sv_pixel_binding` documents as missing at every build
//! site; binding 1 additionally needs a native registry from descriptor-table slot (`view+24 - 0E7911F8 >> 5`)
//! to the engine's native view. Neither exists, so the provider refuses a terrain draw with a typed message
//! instead of the generic "no lowered pipeline". It does not guess a table.
#![allow(dead_code)]

use anyhow::{Context, Result, bail, ensure};
use ash::Device;

use crate::startup_reader_draws::{self as draws, DrawCall, NativePipeline, PipelineRequest};

const PE_SHIFT: usize = 0x10000;
/// Cell holding the retained `terrain_virtual_texture` effect object (`g_terrainVirtualTextureEffectCell`).
pub(crate) const EFFECT_CELL: usize = 0x0C36_C290;
/// Technique selector byte read at `0354BD19` (`byte_C36C298`).
pub(crate) const SELECTOR_CELL: usize = 0x0C36_C298;
/// `RetailImRectangleVertexRecipeOwner`, stored at `ctx+121D0` before the reservation.
pub(crate) const IM_RECTANGLE_RECIPE: usize = 0x0E7B_B878;
/// Constant at `009C7AF7C`: the tile step `s` of step 4 (`dword_9C7AF7C`).
pub(crate) const TILE_STEP_CELL: usize = 0x09C7_AF7C;

pub(crate) const CTX_RECIPE: usize = 0x121D0;
pub(crate) const CTX_PRIMITIVE: usize = 0x1222D;
pub(crate) const CTX_STREAM_PTRS: usize = 0x122B0;
pub(crate) const CTX_STREAM_WORDS: usize = 0x123C8;
pub(crate) const CTX_STREAM_COUNT: usize = 0x123C0;

/// Engine rectangle-list primitive code (`0354C6B4` stores it before the reservation).
pub(crate) const RECT_LIST_PRIMITIVE: u8 = 0x11;
pub(crate) const VERTEX_STRIDE: usize = 24;
pub(crate) const VERTICES_PER_RECT: u32 = 3;

/// sv-shader stage ordinals the title binds for the pass (mounted FXDB; r49 report).
pub(crate) const VS_ORDINAL: u32 = 6341;
pub(crate) const PS_ORDINAL: u32 = 6100;

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

/// 24-byte vertex as six dwords: `[x, y, z, rgba8, u, v]` (floats except dword 3).
fn words(v: &[u8]) -> [u32; 6] {
    let mut out = [0u32; 6];
    for (k, w) in out.iter_mut().enumerate() {
        *w = u32::from_le_bytes(v[4 * k..4 * k + 4].try_into().expect("four bytes"));
    }
    out
}

/// The implied fourth corner of a rectangle list: `v3 = v0 + v2 - v1` on every float attribute; the packed
/// colour dword is not arithmetic and keeps vertex 0's value.
pub(crate) fn fourth_vertex(v0: &[u8], v1: &[u8], v2: &[u8]) -> [u8; VERTEX_STRIDE] {
    let (a, b, c) = (words(v0), words(v1), words(v2));
    let mut out = [0u8; VERTEX_STRIDE];
    for k in 0..6 {
        let w = if k == 3 {
            a[3]
        } else {
            (f32::from_bits(a[k]) + f32::from_bits(c[k]) - f32::from_bits(b[k])).to_bits()
        };
        out[4 * k..4 * k + 4].copy_from_slice(&w.to_le_bytes());
    }
    out
}

/// Expand a rectangle-list vertex stream (`3 * rects` vertices of stride 24, as written at `0354C729..C85E`)
/// to an indexless triangle list: `(v0, v1, v2), (v0, v2, v3)` per rectangle, preserving the winding of
/// `(v0, v1, v2)`.
pub(crate) fn expand_rect_list(src: &[u8]) -> Result<Vec<u8>> {
    let rect = VERTEX_STRIDE * VERTICES_PER_RECT as usize;
    ensure!(
        !src.is_empty() && src.len() % rect == 0,
        "rectangle-list stream of {} bytes is not a whole number of 3-vertex rectangles of stride {VERTEX_STRIDE}",
        src.len()
    );
    let mut out = Vec::with_capacity(src.len() * 2);
    for r in src.chunks_exact(rect) {
        let (v0, v1, v2) = (&r[..VERTEX_STRIDE], &r[VERTEX_STRIDE..2 * VERTEX_STRIDE], &r[2 * VERTEX_STRIDE..]);
        let v3 = fourth_vertex(v0, v1, v2);
        out.extend_from_slice(v0);
        out.extend_from_slice(v1);
        out.extend_from_slice(v2);
        out.extend_from_slice(v0);
        out.extend_from_slice(v2);
        out.extend_from_slice(&v3);
    }
    Ok(out)
}

/// The draw call of the expanded stream: the title's `Auto { vertex_count: 3*n }` becomes `6*n` vertices.
pub(crate) fn expanded_call(call: DrawCall) -> Result<DrawCall> {
    match call {
        DrawCall::Auto { vertex_count, first_vertex, instances } => {
            ensure!(vertex_count % VERTICES_PER_RECT == 0, "rectangle-list draw of {vertex_count} vertices is not a multiple of 3");
            ensure!(first_vertex % VERTICES_PER_RECT == 0, "rectangle-list draw starts at vertex {first_vertex}, inside a rectangle");
            Ok(DrawCall::Auto { vertex_count: vertex_count / VERTICES_PER_RECT * 6, first_vertex: first_vertex / VERTICES_PER_RECT * 6, instances })
        }
        DrawCall::Indexed { .. } => bail!("the terrain rectangle draw is nonindexed (00074A50 with count, instances, offset)"),
    }
}

/// Whether the bound linked pass is the terrain virtual-texture pass the title selected for this draw.
pub(crate) unsafe fn is_terrain_pass(image: usize, pass: usize) -> bool {
    unsafe {
        let effect = rd::<usize>(image + PE_SHIFT + EFFECT_CELL);
        let selector = rd::<u8>(image + PE_SHIFT + SELECTOR_CELL) as usize;
        draws::bound_pass_is(effect, selector, 0, pass)
    }
}

/// Engine-state checks of one terrain draw that need no GPU: recipe, primitive, stream shape.
pub(crate) unsafe fn check_draw_state(image: usize, ctx: usize, call: DrawCall, primitive: u8) -> Result<()> {
    unsafe {
        let recipe = rd::<usize>(ctx + CTX_RECIPE);
        let owner = rd::<usize>(image + PE_SHIFT + IM_RECTANGLE_RECIPE);
        ensure!(recipe == owner, "terrain draw vertex recipe {recipe:#x} is not RetailImRectangleVertexRecipeOwner {owner:#x}");
        ensure!(primitive == RECT_LIST_PRIMITIVE, "terrain draw primitive {primitive:#x} is not the rectangle list {RECT_LIST_PRIMITIVE:#x}");
        let streams = rd::<u32>(ctx + CTX_STREAM_COUNT);
        ensure!(streams == 1, "terrain draw expects one vertex stream, the context has {streams}");
        let word = rd::<u64>(ctx + CTX_STREAM_WORDS);
        let stride = (word & 0x3FFF) as usize;
        ensure!(stride == VERTEX_STRIDE, "terrain stream stride {stride} is not {VERTEX_STRIDE}");
        let record = rd::<usize>(ctx + CTX_STREAM_PTRS);
        ensure!(record != 0, "terrain stream 0 has no record");
        expanded_call(call)?;
    }
    Ok(())
}

fn terrain_provider(request: &PipelineRequest<'_>, _device: &Device) -> Result<Option<NativePipeline>> {
    if request.pass == 0 || !unsafe { is_terrain_pass(request.image, request.pass) } {
        return Ok(None);
    }
    unsafe { check_draw_state(request.image, request.ctx, request.call, request.primitive) }
        .context("terrain virtual-texture draw (0354C8BE -> 011ED3A0 -> 00074A50)")?;
    bail!(
        "terrain virtual-texture pass (VS {VS_ORDINAL} / PS {PS_ORDINAL}) has no native binder yet: PS bindings 0/2/6 need the \
         sv-shader ResourcePath -> SlotKey::dword join and binding 1 the descriptor-table slot -> native view registry \
         (0E7911F8 + 32*slot); the rectangle-list expansion and engine-state checks passed (target/handoff-r53-g5.md)"
    )
}

/// Register the terrain provider. Providers are tried in registration order; this one answers only for the
/// terrain pass, so it can be registered anywhere after `startup_reader_draws` is mounted.
pub(crate) fn register() -> Result<()> {
    draws::register_pipeline_provider(terrain_provider)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vertex(x: f32, y: f32, u: f32, v: f32) -> [u8; VERTEX_STRIDE] {
        let mut out = [0u8; VERTEX_STRIDE];
        out[0..4].copy_from_slice(&x.to_le_bytes());
        out[4..8].copy_from_slice(&y.to_le_bytes());
        out[16..20].copy_from_slice(&u.to_le_bytes());
        out[20..24].copy_from_slice(&v.to_le_bytes());
        out
    }

    #[test]
    fn fourth_corner_is_the_parallelogram_completion() {
        let (s, x, y) = (0.25f32, 3.0f32, 5.0f32);
        // Dyadic UVs: v0 + v2 - v1 is then exact in f32 (0.2 + 0.2 - 0.6 is not).
        let v0 = vertex(x * s, y * s, 0.125, 0.25);
        let v1 = vertex(x * s, y * s + s, 0.125, 0.75);
        let v2 = vertex(x * s + s, y * s + s, 0.5, 0.75);
        let v3 = fourth_vertex(&v0, &v1, &v2);
        assert_eq!(v3, vertex(x * s + s, y * s, 0.5, 0.25));
    }

    #[test]
    fn expansion_keeps_both_triangles_and_winding() {
        let tri = [vertex(0.0, 0.0, 0.0, 0.0), vertex(0.0, 1.0, 0.0, 1.0), vertex(1.0, 1.0, 1.0, 1.0)].concat();
        let out = expand_rect_list(&tri).unwrap();
        assert_eq!(out.len(), 6 * VERTEX_STRIDE);
        assert_eq!(&out[3 * VERTEX_STRIDE..4 * VERTEX_STRIDE], &tri[..VERTEX_STRIDE]);
        assert_eq!(&out[4 * VERTEX_STRIDE..5 * VERTEX_STRIDE], &tri[2 * VERTEX_STRIDE..]);
        assert_eq!(&out[5 * VERTEX_STRIDE..], &vertex(1.0, 0.0, 1.0, 0.0));
    }

    #[test]
    fn partial_rectangles_are_refused() {
        assert!(expand_rect_list(&[0u8; 2 * VERTEX_STRIDE]).is_err());
        assert!(expand_rect_list(&[]).is_err());
    }

    #[test]
    fn call_is_doubled_per_rectangle() {
        let call = DrawCall::Auto { vertex_count: 9, first_vertex: 3, instances: 1 };
        assert_eq!(expanded_call(call).unwrap(), DrawCall::Auto { vertex_count: 18, first_vertex: 6, instances: 1 });
        assert!(expanded_call(DrawCall::Auto { vertex_count: 4, first_vertex: 0, instances: 1 }).is_err());
    }
}
