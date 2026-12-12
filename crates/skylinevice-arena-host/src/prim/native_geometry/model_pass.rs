//! Inline 0009B250 variations. Keep the CPU callback at 9BB00, the item
//! TLS owner and A4C84..A4CDE, and the complete fixed-state restore loop.
//! The material and draw operations use typed native handles throughout.
use super::draw_ops::GeomOp;
use super::item_entry::{self, ModelDraw};
use super::material_bind;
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
}
thread_local! {
    static PENDING:RefCell<Vec<Pending>> = const { RefCell::new(Vec::new()) };
}

fn take(stack: &mut Vec<Pending>, frame: usize, ctx: usize) -> Result<ModelDraw> {
    let p = stack
        .last()
        .context("missing model draw after TLS maintenance")?;
    ensure!(
        (p.frame, p.ctx) == (frame, ctx),
        "model draw belongs to another frame or block"
    );
    Ok(stack.pop().unwrap().draw)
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

fn fallback(
    mem: &mut impl TitleMemory,
    image: usize,
    ctx: usize,
    tls: usize,
    pass: usize,
) -> Result<bool> {
    let tier = mem.u8_at(ctx + 0x125d3)?;
    ensure!(
        tier < 12,
        "model mesh tier {tier} needs the indirect producer"
    );
    if mem.u8_at(tls - 0x10d3)? != 0 {
        return Ok(false);
    }
    let mut flags = mem.u16_at(tls - 0x1190)?;
    if mem.u8_at(tls - 0x10c1)? == 0 {
        flags &= !1;
        mem.put_u8(tls - 0x1190, flags as u8)?;
        mem.put_u8(tls - 0x10c1, 1)?;
    }
    // A selected culling/indirect leg or a required renderer rollover
    // needs a separate producer. Never substitute a full direct draw.
    let record = mem.u64_at(ctx + 0x125d8)? as usize;
    ensure!(record != 0, "model mesh missing its pass row");
    let item = mem.u64_at(tls - 0xa80)? as usize;
    let wrapper = mem.u64_at(item + 0x40)? as usize;
    let indirect = flags & 3 == 3
        && mem.u8_at(record + 10)? & 16 != 0
        && (tier < 9 || flags & 0x80 != 0 || mem.u64_at(wrapper + 8)? >> 63 != 0);
    ensure!(!indirect, "model mesh selected 00300380 indirect work");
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
    Ok(true)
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
        0 => {
            let plan = material_bind::bind_model(image, tls, set, ctx, variation)?;
            sv_core::startup_guard_log::observe_once(
                "model material bound",
                plan.pass as u64,
                || {
                    format!(
                        "0009B44A variation={variation} ordinal={} handle={:#x} row={:#x}",
                        plan.ordinal, plan.pass, plan.record
                    )
                },
            );
        }
        1 => {
            let group = mem.u64_at(frame - 0x278)? as usize;
            let index = mem.u32_at(frame - 0x288)?;
            let Some(draw) = item_entry::prepare_model(image, ctx, tls, group, index)? else {
                return Ok(NO_DRAW);
            };
            PENDING.with(|s| s.borrow_mut().push(Pending { frame, ctx, draw }));
        }
        2 => {
            let draw = PENDING.with(|s| take(&mut s.borrow_mut(), frame, ctx))?;
            if matches!(draw.op, GeomOp::DirectIndexAuto { .. })
                && !fallback(&mut mem, image, ctx, tls, draw.pass)?
            {
                return Ok(HANDLED);
            }
            let pass = draw.pass;
            let op = draw.op;
            item_entry::emit_model(image, ctx, draw)
                .with_context(|| format!("model {pass:#x} {op:?}"))?;
            sv_core::startup_guard_log::observe_once(
                "model emission returned",
                pass as u64,
                || format!("000A4CDF pass={pass:#x} op={op:?} returned to primitive restore"),
            );
        }
        _ => bail!("unknown model phase {phase}"),
    }
    Ok(HANDLED)
}

/// # Safety
/// Called only by the three byte-checked thunks with the live 0009B250
/// frame, the calling thread's TLS and the image owning the native block.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_model_material_step(
    image: usize,
    phase: u32,
    tls: usize,
    frame: usize,
    set: usize,
    variation: u32,
) -> u32 {
    match std::panic::catch_unwind(|| step(image, phase, tls, frame, set, variation)) {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => {
            eprintln!(
                "SkylineVice 0009B250 native model phase {phase} frame={frame:#x} set={set:#x} variation={variation}: {err:#}"
            );
            REFUSED
        }
        Err(_) => {
            eprintln!("SkylineVice 0009B250 native model phase {phase} panicked");
            REFUSED
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::*;

    #[test]
    fn model_replay_outside_block_touches_no_title_memory() {
        for phase in 0..3 {
            assert_eq!(step(0, phase, 0, 0, 0, 0).unwrap(), STOCK)
        }
    }

    #[test]
    fn model_tls_callback_nesting_preserves_outer_pass() {
        let pending = |frame| Pending {
            frame,
            ctx: 42,
            draw: ModelDraw {
                pass: frame + 1,
                raw: None,
                op: GeomOp::DirectIndexAuto { count: 4 },
            },
        };
        let mut stack = vec![pending(10), pending(30)];
        assert!(take(&mut stack, 10, 42).is_err());
        assert!(take(&mut stack, 30, 7).is_err());
        assert_eq!(take(&mut stack, 30, 42).unwrap().pass, 31);
        assert_eq!(take(&mut stack, 10, 42).unwrap().pass, 11);
        assert!(take(&mut stack, 10, 42).is_err());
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
