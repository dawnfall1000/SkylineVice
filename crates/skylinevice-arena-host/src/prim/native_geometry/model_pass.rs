//! Inline 0009B250 and 00301320 variations. Keep both CPU callbacks, the
//! item TLS owners, 002CDFE0 housekeeping and fixed-state restore loops.
//! The material and draw operations use typed native handles throughout.
use super::draw_ops::GeomOp;
use super::item_entry::{self, ModelDraw};
use super::material_bind;
use super::model_work::{self, ModelWork};
use super::title_mem::{ImageMemory, TitleMemory, tls};
use crate::startup_native_pass_slots::{linked_scalar_window, native_pass_user_bytes};
use anyhow::{Context, Result, bail, ensure};
use std::cell::RefCell;
use sv_frame::thread_render_state;

const STOCK: u32 = 0;
const HANDLED: u32 = 1;
const NO_DRAW: u32 = 2;
const REFUSED: u32 = 3;
pub(super) const USER_MIRROR: usize = 0x1e6a8;

// 002CDFE0 can call back into the engine. A nested bind must not overwrite
// its caller's draw. No live Vulkan command or pointer into a Rust stack
// frame is kept here. Reacquire the raw view on the actual emit edge.
struct Pending {
    frame: usize,
    ctx: usize,
    draw: ModelDraw,
    material: Option<material_bind::ModelPayload>,
}

struct Bound {
    frame: usize,
    ctx: usize,
    pass: usize,
    material: material_bind::ModelPayload,
}

thread_local! {
    // Both families can enter a nested callback before item selection.
    // Keep the material with its guest frame until the item is published.
    static BOUND: RefCell<Vec<Bound>> = const { RefCell::new(Vec::new()) };
    static PENDING:RefCell<Vec<Pending>> = const { RefCell::new(Vec::new()) };
}

fn take(stack: &mut Vec<Pending>, frame: usize, ctx: usize) -> Result<Pending> {
    let p = stack
        .last()
        .context("missing model draw after TLS maintenance")?;
    ensure!(
        (p.frame, p.ctx) == (frame, ctx),
        "model draw belongs to another frame or block"
    );
    Ok(stack.pop().unwrap())
}

// 00300380(wrapper,0) on the linked VS/PS path. The default arm sets
// the list word to zero. The low 15 bits are the meshlet count. The mesh
// owner derives the actual Vulkan workgroup range from the leased header.
fn direct_scalar(mem: &mut impl TitleMemory, ctx: usize, index: usize) -> Result<()> {
    ensure!(
        index < 16,
        "model scalar USER[{index}] outside the graphics mirror"
    );
    ensure!(
        mem.u64_at(ctx + 0x1e6e8 + (index / 2) * 8)? == 0,
        "model scalar would replace an owned descriptor"
    );
    mem.put_u32(ctx + USER_MIRROR + 4 * index, 0)?;
    for slot in 0..9 {
        let address = ctx + 0x1e728 + slot * 4;
        let old = mem.u32_at(address)?;
        mem.put_u32(address, old.min(index as u32))?;
    }
    Ok(())
}

enum MeshPath {
    Skip,
    Direct,
    Indirect(ModelWork),
    Tessellation(Bins),
}

// 000AE8E1 and 00307320 advance one six-word metadata record and one
// 32-byte command per bin. The local index shift at 000AE95C and 00307386
// is encoded C1 E0 15 (SHL EAX, 0x15), so the low bit of the field is bit 21.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bins {
    pub first: u32,
    pub count: u32,
}

impl Bins {
    pub(super) fn new(first: u32, count: u32) -> Result<Self> {
        ensure!(count != 0 && first.checked_add(count).is_some_and(|end| end <= 4096),
            "tessellation bank range {first}+{count}");
        Ok(Self { first, count })
    }

    pub fn commands(self) -> impl Iterator<Item = (u32, u64)> {
        (0..self.count).map(move |local| {
            let bin = self.first + local;
            (6 * bin | (local << 21), u64::from(bin) * 32 + 16)
        })
    }

    fn finish(self, mem: &mut impl TitleMemory, tls: usize) -> Result<()> {
        mem.put_u32(tls - 0x10d0, self.first + self.count)?;
        mem.put_u32(tls - 0x10cc, 0)
    }
}

fn tessellation_lane(mem: &mut impl TitleMemory, tls: usize, ctx: usize, flags: u16) -> Result<()> {
    // The command context and its queue counters are native. Keep the CPU
    // transitions at 000A4E1B and 000A92B4, including both saved ranges.
    if flags & 1 != 0 {
        if flags & 8 == 0 {
            mem.put_u8(tls - 0x1190, flags as u8 | 8)?;
        } else if flags & 16 != 0 {
            if mem.u32_at(tls - 0x1104)? == mem.u32_at(ctx + 0x12120)? {
                for src in [tls - 0x1178, tls - 0x1158] {
                    let value = mem.u64_at(src)?;
                    mem.put_u64(src - 8, value)?;
                    mem.put_u64(src, 0)?;
                }
            }
            mem.put_u8(tls - 0x1190, flags as u8 & !16)?;
        }
    }
    Ok(())
}

// 00300521..00300555 selects the override's raster index when installed.
// BYTE13 of RasterStateInternTable[54 + index] contributes bit 0 of the tag.
fn raster_three(mem: &impl TitleMemory, ctx: usize) -> Result<bool> {
    let state = mem.u64_at(ctx + 0x121e0)? as usize;
    let index = mem.u8_at(if state == 0 { ctx + 0x1221c } else { state + 0x1c })?;
    let table = mem.global(0x0e38_4990);
    Ok(mem.u8_at(table + 16 * usize::from(index) + 0x36d)? == 3)
}

fn fallback(
    mem: &mut impl TitleMemory,
    image: usize,
    ctx: usize,
    tls: usize,
    pass: usize,
) -> Result<MeshPath> {
    let tier = mem.u8_at(ctx + 0x125d3)?;
    if mem.u8_at(tls - 0x10d3)? != 0 {
        return Ok(MeshPath::Skip);
    }
    let mut flags = mem.u16_at(tls - 0x1190)?;
    if mem.u8_at(tls - 0x10c1)? == 0 {
        flags &= !1;
        mem.put_u8(tls - 0x1190, flags as u8)?;
        mem.put_u8(tls - 0x10c1, 1)?;
    }
    if tier >= 12 {
        tessellation_lane(mem, tls, ctx, flags)?;
        let count = mem.u32_at(tls - 0x10cc)?;
        if count == 0 {
            return Ok(MeshPath::Skip);
        }
        let bins = Bins::new(mem.u32_at(tls - 0x10d0)?, count)?;
        let row = mem.u64_at(ctx + 0x125d8)? as usize;
        ensure!(row != 0, "missing tessellation pass row");
        let id = mem.u8_at(row + 11)?;
        let layout = native_pass_user_bytes(image, pass).context("missing tessellation layout")?;
        let (base, size) = linked_scalar_window(&layout).context("missing tessellation scalar window")?;
        ensure!(id < size && usize::from(base) + usize::from(id) == 10,
            "tessellation USER10 mapping {base}+{id} size={size}");
        direct_scalar(mem, ctx, 10)?;
        return Ok(MeshPath::Tessellation(bins));
    }
    let record = mem.u64_at(ctx + 0x125d8)? as usize;
    ensure!(record != 0, "model mesh missing its pass row");
    let item = mem.u64_at(tls - 0xa80)? as usize;
    let wrapper = mem.u64_at(item + 0x40)? as usize;
    let indirect = flags & 3 == 3
        && mem.u8_at(record + 10)? & 16 != 0
        && (tier < 9 || flags & 0x80 != 0 || mem.u64_at(wrapper + 8)? >> 63 != 0);
    if indirect {
        // The private visibility bank supplies USER[10] at draw time.
        // Leave the linked direct scalar and its dirty state untouched.
        let work = model_work::prepare(mem, tls, wrapper, flags, tier, raster_three(mem, ctx)?)?;
        return Ok(MeshPath::Indirect(work));
    }
    ensure!(
        flags & 0x19 != 9,
        "model mesh requires 00309760 command lane transition"
    );
    let id = mem.u8_at(record + 11)?;
    let layout = native_pass_user_bytes(image, pass).context("missing model mesh user layout")?;
    if let Some((base, count)) = linked_scalar_window(&layout)
        && id < count
    {
        direct_scalar(mem, ctx, usize::from(base) + usize::from(id))?;
    } else {
        ensure!(
            material_bind::inactive_graphics_scalar(image, pass, id),
            "unresolved model mesh scalar {id} in {layout:?}"
        );
    }
    Ok(MeshPath::Direct)
}

// 0009B250 keeps the group and index relative to RBP. 00301359/00301365
// spill RDX and RCX relative to the original RSP in the 00301320 family.
fn model_item(mem: &impl TitleMemory, phase: u32, frame: usize) -> Result<(usize, u32)> {
    let (group, index) = match phase {
        1 => (frame - 0x278, frame - 0x288),
        4 => (frame + 0x130, frame + 0x138),
        _ => bail!("unknown model item phase {phase}"),
    };
    Ok((mem.u64_at(group)? as usize, mem.u32_at(index)?))
}

fn step(
    image: usize,
    phase: u32,
    tls: usize,
    frame: usize,
    set: usize,
    variation: u32,
) -> Result<u32> {
    let Some(ctx) = thread_render_state::current() else {
        return Ok(STOCK);
    };
    let mut mem = ImageMemory::live()?;
    let block = mem.u64_at(tls.checked_sub(tls::CTX).context("missing model TLS")?)? as usize;
    if block != ctx {
        ensure!(
            !thread_render_state::is_state_block(block),
            "model TLS points to another native block"
        );
        return Ok(STOCK);
    }
    match phase {
        0 | 3 => {
            let plan = material_bind::bind_model(image, tls, set, ctx, variation)?;
            BOUND.with(|s| {
                let mut entries = s.borrow_mut();
                entries.retain(|b| (b.frame, b.ctx) != (frame, ctx));
                if let Some(material) = plan.payload {
                    entries.push(Bound { frame, ctx, pass: plan.pass, material });
                }
            });
            sv_core::startup_guard_log::observe_once(
                if phase == 3 { "00301320 model material bound" } else { "model material bound" },
                plan.pass as u64,
                || {
                    let origin = if phase == 3 { "00301545" } else { "0009B44A" };
                    format!(
                        "{origin} variation={variation} ordinal={} handle={:#x} row={:#x}",
                        plan.ordinal, plan.pass, plan.record
                    )
                },
            );
        }
        1 | 4 => {
            let (group, index) = model_item(&mem, phase, frame)?;
            let bound = BOUND.with(|s| {
                let mut entries = s.borrow_mut();
                let i = entries.iter().position(|b| (b.frame, b.ctx) == (frame, ctx))?;
                Some(entries.swap_remove(i))
            });
            let Some(draw) = item_entry::prepare_model(image, ctx, tls, group, index)? else {
                return Ok(NO_DRAW);
            };
            let material = bound.filter(|b| b.pass == draw.pass).map(|b| b.material);
            PENDING.with(|s| s.borrow_mut().push(Pending { frame, ctx, draw, material }));
        }
        2 | 5 => {
            let Pending { draw, material, .. } = PENDING.with(|s| take(&mut s.borrow_mut(), frame, ctx))?;
            // The bound material belongs to the selected pass. Only the
            // indirect branch needs a culling dispatch and visibility list.
            let mut bins = None;
            let work = if matches!(draw.op, GeomOp::DirectIndexAuto { .. }) {
                match fallback(&mut mem, image, ctx, tls, draw.pass)? {
                    MeshPath::Skip => return Ok(HANDLED),
                    MeshPath::Direct => None,
                    MeshPath::Tessellation(span) => {
                        bins = Some(span);
                        None
                    }
                    MeshPath::Indirect(work) => Some(work),
                }
            } else {
                None
            };
            let pass = draw.pass;
            let op = draw.op;
            item_entry::emit_model(image, ctx, draw, work.as_ref(), material.as_ref(), bins)
                .with_context(|| format!("model {pass:#x} {op:?}"))?;
            if let Some(span) = bins {
                let (word, _) = span.commands().last().unwrap();
                mem.put_u32(ctx + USER_MIRROR + 40, word)?;
                span.finish(&mut mem, tls)?;
            }
            sv_core::startup_guard_log::observe_once(
                if phase == 5 { "00301320 model emission returned" } else { "model emission returned" },
                pass as u64,
                || {
                    let origin = if phase == 5 { "00305A50" } else { "000A4CDF" };
                    format!("{origin} pass={pass:#x} op={op:?} returned to primitive restore")
                },
            );
        }
        _ => bail!("unknown model phase {phase}"),
    }
    Ok(HANDLED)
}

/// # Safety
/// Called only by the byte-checked thunks with live 0009B250 RBP or
/// 00301320 RSP, the calling thread's TLS and the image owning the native block.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_model_material_step(
    image: usize,
    phase: u32,
    tls: usize,
    frame: usize,
    set: usize,
    variation: u32,
) -> u32 {
    let family = match phase {
        0..=2 => "0009B250",
        3..=5 => "00301320",
        _ => "unknown",
    };
    match std::panic::catch_unwind(|| step(image, phase, tls, frame, set, variation)) {
        Ok(Ok(status)) => status,
        // Emission phases (2: 0009B250, 5: 00301320): a read slot without a native view omits
        // this draw by name before it records anything; the walker continues (AGENTS).
        Ok(Err(err)) if matches!(phase, 2 | 5) && super::mesh_route::is_input_omission(&err) => {
            crate::native_geometry::depth_lists::draw_break::skipped("model mesh draw skipped", (family, phase, variation, err.root_cause().to_string()), || {
                format!("{family} phase {phase}: draw omitted (no command recorded), stock draw not run: {err:#}")
            });
            HANDLED
        }
        Ok(Err(err)) => {
            sv_vkcore::vk_device::checkpoint_pipelines();
            // The trap immediately follows the return. Send the root cause and
            // all context in a single write, as on the primary proxy path.
            let line = format!(
                "SkylineVice {family} native model phase {phase} refused: {} [frame={frame:#x} set={set:#x} variation={variation}: {err:#}]\n",
                err.root_cause()
            );
            let _ = std::io::Write::write_all(&mut std::io::stderr().lock(), line.as_bytes());
            REFUSED
        }
        Err(_) => {
            eprintln!("SkylineVice {family} native model phase {phase} panicked");
            REFUSED
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::*;

    #[test]
    fn tessellation_bins_preserve_global_and_local_indices() -> Result<()> {
        let span = Bins::new(15, 2)?;
        assert_eq!(span.commands().collect::<Vec<_>>(), [(90, 496), (0x20_0060, 528)]);
        assert_eq!(
            Bins::new(0, 3)?.commands().collect::<Vec<_>>(),
            [(0, 16), (0x20_0006, 48), (0x40_000c, 80)]
        );
        // A new material restarts the local index even in the middle of the bank.
        assert_eq!(Bins::new(2, 1)?.commands().next(), Some((12, 80)));
        assert_eq!(Bins::new(4095, 1)?.commands().next(), Some((24570, 131056)));
        assert!(Bins::new(4095, 2).is_err());
        assert!(Bins::new(0, 0).is_err());
        assert!(Bins::new(u32::MAX, 1).is_err());
        let mut mem = FakeMemory::default();
        let tls = 0x20000;
        span.finish(&mut mem, tls)?;
        assert_eq!(mem.u32_at(tls - 0x10d0)?, 17);
        assert_eq!(mem.u32_at(tls - 0x10cc)?, 0);
        Ok(())
    }

    #[test]
    fn model_replay_outside_block_touches_no_title_memory() {
        for phase in 0..6 {
            assert_eq!(step(0, phase, 0, 0, 0, 0).unwrap(), STOCK)
        }
    }

    #[test]
    fn model_item_spills_follow_the_guest_frame_family() -> Result<()> {
        let mut mem = FakeMemory::default();
        let frame = 0x20_000;
        mem.put_u64(frame - 0x278, 0x11_2233_4455)?;
        mem.put_u32(frame - 0x288, 17)?;
        mem.put_u64(frame + 0x130, 0x66_7788_99aa)?;
        mem.put_u64(frame + 0x138, 0xdead_beef_0000_0023)?;
        assert_eq!(model_item(&mem, 1, frame)?, (0x11_2233_4455, 17));
        assert_eq!(model_item(&mem, 4, frame)?, (0x66_7788_99aa, 35));
        Ok(())
    }

    #[test]
    fn model_tls_callback_nesting_preserves_outer_pass() {
        let pending = |frame| Pending {
            frame,
            ctx: 42,
            material: Some(material_bind::ModelPayload {
                kind: material_bind::ModelLayout::Structure,
                set: frame + 2,
                effect: frame + 3,
                bytes: vec![],
            }),
            draw: ModelDraw {
                pass: frame + 1,
                raw: None,
                op: GeomOp::DirectIndexAuto { count: 4 },
            },
        };
        let mut stack = vec![pending(10), pending(30)];
        assert!(take(&mut stack, 10, 42).is_err());
        assert!(take(&mut stack, 30, 7).is_err());
        for frame in [30, 10] {
            let item = take(&mut stack, frame, 42).unwrap();
            assert_eq!(item.draw.pass, frame + 1);
            assert_eq!(item.material.unwrap().set, frame + 2);
        }
        assert!(take(&mut stack, 10, 42).is_err());
    }

    #[test]
    fn indexed_model_refuses_mesh_material_before_acquiring_resources() {
        let draw = ModelDraw {
            pass: 1,
            raw: None,
            op: GeomOp::DrawIndexed {
                index_count: 3, instance_count: 1, first_index: 0, vertex_offset: 0,
                index: super::super::draw_ops::IndexSource::Bound,
            },
        };
        let material = material_bind::ModelPayload {
            kind: material_bind::ModelLayout::Structure, set: 2, effect: 3, bytes: vec![],
        };
        let err = item_entry::emit_model(0, 0, draw, None, Some(&material), None).unwrap_err();
        assert!(err.to_string().contains("prebuilt material requires a model mesh"));
    }

    #[test]
    fn model_raster_override_takes_precedence() -> Result<()> {
        let mut mem = FakeMemory::default();
        let ctx = 0x20_000;
        let state = 0x40_000;
        let table = mem.global(0x0e38_4990);
        mem.put_u8(ctx + 0x1221c, 5)?;
        mem.put_u8(table + (54 + 5) * 16 + 13, 3)?;
        assert!(raster_three(&mem, ctx)?);
        mem.put_u64(ctx + 0x121e0, state as u64)?;
        mem.put_u8(state + 0x1c, 0xff)?;
        mem.put_u8(table + (54 + 255) * 16 + 13, 2)?;
        assert!(!raster_three(&mem, ctx)?);
        mem.put_u8(table + (54 + 255) * 16 + 13, 3)?;
        assert!(raster_three(&mem, ctx)?);
        Ok(())
    }

    #[test]
    fn model_job70_handoff_preserves_direct_scalar() -> Result<()> {
        let mut mem = FakeMemory::default();
        let (ctx, tls, row, item, wrapper, view) =
            (0x20_000, 0x40_000, 0x50_000, 0x60_000, 0x70_000, 0x80_000);
        mem.put_u8(ctx + 0x125d3, 8)?;
        mem.put_u64(ctx + 0x125d8, row as u64)?;
        mem.put_u8(row + 10, 0x10)?;
        mem.put_u8(tls - 0x10c1, 1)?;
        mem.write(tls - 0x1190, &0x1043u16.to_le_bytes())?;
        mem.put_u64(tls - 0xa80, item as u64)?;
        mem.put_u64(item + 0x40, wrapper as u64)?;
        mem.put_u32(wrapper + 8, 0x033e_0007)?;
        mem.put_u64(tls - 0x20, view as u64)?;
        mem.put_u8(view + 0x714, 1)?;
        mem.put_u32(tls - 0x10e0, 70)?;
        mem.put_u32(ctx + USER_MIRROR + 40, 0xdead)?;
        mem.put_u32(ctx + 0x1e728, 15)?;
        let MeshPath::Indirect(work) = fallback(&mut mem, 0, ctx, tls, 0)? else {
            panic!("job 70 lost the selected model cull")
        };
        assert_eq!((work.phase, work.count, work.groups), (70, 7, 1));
        assert_eq!(work.records[0][0], 0x0600_0001);
        assert_eq!(mem.u32_at(ctx + USER_MIRROR + 40)?, 0xdead);
        assert_eq!(mem.u32_at(ctx + 0x1e728)?, 15);
        mem.put_u8(tls - 0x10d3, 1)?;
        assert!(matches!(fallback(&mut mem, 0, ctx, tls, 0)?, MeshPath::Skip));
        Ok(())
    }

    #[test]
    fn model_scalar_matches_00920eb1_and_preserves_owned_descriptors() -> Result<()> {
        let ctx = 0x20_000;
        let mut mem = FakeMemory::default();
        let value = ctx + 0x1e6a8 + 40;
        mem.put_u32(value, 0xdead)?;
        mem.put_u32(ctx + 0x1e248 + 40, 0xbeef)?;
        let owner = ctx + 0x1e6e8 + 40;
        mem.put_u64(owner, 0x10000)?;
        for i in 0..9 {
            mem.put_u32(ctx + 0x1e728 + i * 4, 2 * i as u32)?;
        }
        assert!(direct_scalar(&mut mem, ctx, 10).is_err());
        assert!(direct_scalar(&mut mem, ctx, 16).is_err());
        assert_eq!(mem.u32_at(value)?, 0xdead);
        mem.put_u64(owner, 0)?;
        direct_scalar(&mut mem, ctx, 10)?;
        assert_eq!(mem.u32_at(value)?, 0);
        assert_eq!(mem.u32_at(ctx + 0x1e248 + 40)?, 0xbeef);
        for i in 0..9 {
            assert_eq!(mem.u32_at(ctx + 0x1e728 + i * 4)?, 10.min(2 * i as u32));
        }
        Ok(())
    }
}
