//! Selection for the scene 17 composite at 0384AD23. Keep the early
//! flags on this invocation until both the destination and shaders exist.
use super::{
    chain, composite_select, frame_contract::PostFrame, live_env, po20_27,
    rec_postfx::PostfxProgram,
};
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use crate::native_mainview::services::job_env;
use crate::startup_native_pass_slots::{engine_semantic_id, link_graphics_pass};
use anyhow::{Context, Result, bail, ensure};
use std::sync::Arc;
use sv_frame::frame_graph::JobCtx;

#[derive(Default)]
pub(super) struct Flags {
    masked: Option<Result<u8>>,
    extra: Option<Result<bool>>,
}

// 03838728..038387CC and 038463F8. Do not initialize a missing
// scheduler or fabricate a thread id in the native render worker.
fn masked(mem: &dyn TitleMemory, tls: usize) -> Result<u8> {
    let v = po20_27::view_row(mem)?;
    if !(mem.f32_at(v + 0x26c)? > 0.) {
        return Ok(0);
    }
    ensure!(
        mem.u8_at(mem.global(0x0AFA_9500))? != 0,
        "scheduler initialization pending at 03838743"
    );
    if super::rsf_inputs::phase(mem, Some(tls))? != 0
        || mem.u8_at(mem.global(0x0C62_C3EC))? != 1
        || !(mem.f32_at(mem.global(0x0C62_C43C))? > 0.)
    {
        return Ok(0);
    }
    Ok(mem.u8_at(mem.global(0x0C62_C417))? & 1)
}

// The flags and the owner gate precede the optional pair at 0383C527.
// Even a null second backing does not clear the low byte saved at 0383C5FF.
fn extra(mem: &dyn TitleMemory, tls: usize) -> Result<bool> {
    let flags = mem.u32_at(tls.checked_sub(0xf0).context("missing composite TLS")?)?;
    if !po20_27::bank_pre_route(mem, flags)? {
        return Ok(false);
    }
    let owner = mem.global_ptr(0x0D4E_5ED8)?;
    ensure!(owner != 0, "missing 0383C4C8 owner");
    Ok(mem.u8_at(owner + 0x753)? == 1)
}

pub(super) fn capture(frame: &mut PostFrame, first: u16) {
    // At the segment boundaries immediately after rows 7 and 34. Take the
    // first sample even when the following SR segment is gated off.
    if !matches!(first, 8 | 35) {
        return;
    }
    let flags = &mut frame.state.composite;
    if first == 8 {
        *flags = Flags::default();
        flags.masked = Some(job_env().and_then(|env| masked(&ImageMemory::live()?, env.tls)));
    } else {
        flags.extra = Some(job_env().and_then(|env| extra(&ImageMemory::live()?, env.tls)));
    }
}

struct Composite;
impl chain::SiteRecorder for Composite {
    fn record_site(&self, _: &mut JobCtx<'_>, frame: &mut PostFrame, seq: u16) -> Result<bool> {
        ensure!(seq == 110, "unexpected composite row {seq}");
        let env = job_env()?;
        let mem = ImageMemory::live()?;
        let flags = &frame.state.composite;
        let a = flags
            .masked
            .as_ref()
            .context("missing composite mask")?
            .as_ref();
        let b = flags
            .extra
            .as_ref()
            .context("missing composite bank gate")?
            .as_ref();
        let (Ok(&mask), Ok(&extra)) = (a, b) else {
            bail!("038499B0 mask={a:?} bank={b:?}");
        };
        let selection = composite_select::select(&mem, po20_27::view_row(&mem)?, mask, extra)?;
        let program = PostfxProgram::Postfx {
            relative: u8::try_from(selection.relative)?,
        };
        let dest = frame.state.working.as_ref().map(|t| t.facts.fact().image);
        let linked = (|| -> Result<_> {
            let mount = live_env::live_mount(env.image, program.effect())?;
            let pass = program.resolve(&mount.readiness)?;
            let effect = mount
                .readiness
                .effect(program.effect())
                .context("missing PostFx effect")?;
            let link = link_graphics_pass(
                &mount.readiness,
                effect,
                program.effect(),
                pass.absolute_pass,
                &mut |class, hash| engine_semantic_id(env.image, class, hash),
            )?;
            Ok((pass, link.keys(), link.misses))
        })();
        // The PSO and slots alone do not initialize scene 17. Keep the row
        // open until both constant records and all sampled inputs are ready.
        sv_core::startup_guard_log::observe_once(
            "PO-19 composite",
            u64::from(selection.flags),
            || format!("0384AD23 {selection:?} scene17={dest:?} link={linked:?}"),
        );
        bail!(
            "0384AD23 scene17={dest:?} relative={} config={:#x} mounted={:?}, pending 96/1392 byte records and image bindings",
            selection.relative,
            selection.config,
            linked.as_ref().map(|v| v.0)
        )
    }
}

pub(super) fn register() -> Result<()> {
    chain::register_site("PO-19", &[110], Arc::new(Composite))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn early_mask_preserves_ordered_comparison_and_odd_byte() -> Result<()> {
        let mut m = FakeMemory::default();
        let v = po20_27::view_row(&m)?;
        m.put_f32(v + 0x26c, f32::NAN)?;
        assert_eq!(masked(&m, 0)?, 0);
        m.put_f32(v + 0x26c, 1.)?;
        m.write(m.g(0x0AFA_9500), &[1])?;
        m.put_u64(m.g(0x0AFA_B5B0), 0x20000)?;
        m.write(m.g(0x0C62_C3EC), &[1])?;
        m.put_f32(m.g(0x0C62_C43C), 1.)?;
        m.write(m.g(0x0C62_C417), &[3])?;
        assert_eq!(masked(&m, 0)?, 1);
        m.write(0x20010, &[1, 1])?;
        assert_eq!(masked(&m, 0)?, 0);
        Ok(())
    }

    #[test]
    fn optional_bank_requires_both_predicates() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(!extra(&m, 0x20000)?);
        m.write(m.g(po20_27::cells::BANK_REDIRECT), &[1])?;
        assert!(extra(&m, 0x20000).is_err());
        m.put_u64(m.g(0x0D4E_5ED8), 0x30000)?;
        m.write(0x30753, &[2])?;
        assert!(!extra(&m, 0x20000)?);
        m.write(0x30753, &[1])?;
        assert!(extra(&m, 0x20000)?);
        Ok(())
    }
}
