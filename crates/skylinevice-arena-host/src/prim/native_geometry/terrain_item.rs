//! 0091E8E0 inlines three structured CPU binds on the selected terrain item.
//! Keep the original data pointers live until the native reader snapshots them.
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use anyhow::{Context, Result, ensure};
use sv_core::startup_guard_log::{effect_bridge_result, observe_once};
use sv_prim::bind_tables::table::C0_SLOTS;
use sv_prim::startup_ctx_inline_buffer::publish_structured;

const SEMANTICS: [u32; 3] = [0x0C36_C29A, 0x0C36_C29C, 0x0C36_C29E];

fn bind(
    mem: &mut dyn TitleMemory,
    ctx: usize,
    item: usize,
    section: u32,
    publish: impl FnOnce(u32, usize, u32, u32) -> Result<bool>,
) -> Result<()> {
    let va = *SEMANTICS.get(section as usize).context("unknown terrain item section")?;
    let id = mem.u16_at(mem.global(va))?;
    if id == 0 {
        observe_once("terrain item structured bind", section.into(), || format!("section={section} id=0"));
        return Ok(());
    }

    let slot = usize::from(id >> 2);
    ensure!(slot < C0_SLOTS, "terrain section {section} slot {slot:#x} outside C0");
    let old = mem.u64_at(ctx + 0xe780 + 8 * slot)?;
    ensure!(old == 0, "terrain section {section} slot {slot:#x} requires legacy release {old:#x}");
    ensure!(item != 0, "missing terrain item for section {section}");
    let (field, count, stride) = match section {
        0 => (0xd10, mem.u32_at(item + 0xcdc)? & 0x01ff_ffff, 128),
        1 => (0xd08, 1, 0x174),
        2 => (0xd18, 64, 4),
        _ => unreachable!(),
    };
    let ptr = mem.u64_at(item + field)? as usize;
    ensure!(publish(slot as u32, ptr, count, stride)?, "terrain item lost native context");
    mem.or_u64(ctx + 0x20, 1u64 << (id & 3))?;
    mem.write(ctx + 0x6200 + 2 * slot, &0u16.to_le_bytes())?;
    observe_once("terrain item structured bind", section.into(), || {
        format!("section={section} item={item:#x} id={id:#x} slot={slot:#x} ptr={ptr:#x} count={count} stride={stride}")
    });
    Ok(())
}

/// Return 0 to replay stock, 1 for a handled section, 2 on native refusal.
///
/// # Safety
/// The installer supplies the live image and selected item on the owning
/// thread. Its CPU arrays must remain readable through the last consumer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_terrain_item_bind(
    image: usize,
    item: usize,
    section: u32,
) -> u32 {
    effect_bridge_result("0091E8E0 terrain item", || {
        let Some(ctx) = sv_frame::thread_render_state::current() else {
            return Ok(0);
        };
        let mut mem = ImageMemory::live()?;
        bind(&mut mem, ctx, item, section, |slot, ptr, count, stride| {
            // SAFETY: the installed block belongs to this worker and the
            // original producer owns the CPU range through consumption.
            unsafe { publish_structured(ctx, slot, ptr, count, stride) }
        }).with_context(|| format!("image={image:#x} item={item:#x} section={section}"))?;
        Ok(1)
    }).unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const CTX: usize = 0x1_0000;
    const ITEM: usize = 0x4_0000;
    const SLOT: usize = 0x530;
    const PENDING: usize = CTX + 0x6200 + 2 * SLOT;

    #[test]
    fn publishes_all_three_cpu_arrays_and_only_the_selected_pending_word() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u32(ITEM + 0xcdc, 0xfe00_002a)?;
        mem.put_u64(ITEM + 0xd10, 0x1_0000_0010)?;
        mem.put_u64(ITEM + 0xd08, 0x1_0000_0008)?;
        mem.put_u64(ITEM + 0xd18, 0x1_0000_0018)?;
        mem.put_u64(CTX + 0x20, 1 << 60)?;
        for (section, ptr, count, stride) in [
            (0u32, 0x1_0000_0010usize, 42u32, 128u32),
            (1, 0x1_0000_0008, 1, 0x174),
            (2, 0x1_0000_0018, 64, 4),
        ] {
            let id = ((SLOT as u16) << 2) | (section as u16 + 1);
            mem.write(mem.g(0x0C36_C29A + section * 2), &id.to_le_bytes())?;
            mem.put_u64(PENDING - 2, u64::MAX)?;
            let mut observed = None;
            bind(&mut mem, CTX, ITEM, section, |s, p, n, stride| {
                observed = Some((s, p, n, stride));
                Ok(true)
            })?;
            assert_eq!(observed, Some((SLOT as u32, ptr, count, stride)));
            assert_eq!(mem.u64_at(PENDING - 2)?, 0xffff_ffff_0000_ffff);
            assert_eq!(mem.u64_at(CTX + 0x20)?, (1u64 << 60) | ((4u64 << section) - 2));
        }
        Ok(())
    }

    #[test]
    fn zero_semantic_does_not_require_item_or_publish() -> Result<()> {
        let mut mem = FakeMemory::default();
        bind(&mut mem, CTX, 0, 0, |_, _, _, _| panic!("absent semantic"))?;
        assert!(mem.bytes.is_empty());
        Ok(())
    }

    #[test]
    fn invalid_slot_old_reference_and_failed_publish_leave_state_unchanged() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u32(PENDING, 0xffff)?;
        mem.write(mem.g(SEMANTICS[0]), &((C0_SLOTS as u16) << 2).to_le_bytes())?;
        assert!(bind(&mut mem, CTX, ITEM, 0, |_, _, _, _| panic!("invalid slot")).is_err());
        mem.write(mem.g(SEMANTICS[0]), &((SLOT as u16) << 2).to_le_bytes())?;
        let old = CTX + 0xe780 + 8 * SLOT;
        mem.put_u64(old, 0x8_0000)?;
        assert!(bind(&mut mem, CTX, ITEM, 0, |_, _, _, _| panic!("lost reference")).is_err());
        assert_eq!(mem.u64_at(old)?, 0x8_0000);
        mem.put_u64(old, 0)?;
        assert!(bind(&mut mem, CTX, ITEM, 0, |_, _, _, _| Ok(false)).is_err());
        assert_eq!(mem.u16_at(PENDING)?, 0xffff);
        assert_eq!(mem.u64_at(CTX + 0x20)?, 0);
        Ok(())
    }
}
