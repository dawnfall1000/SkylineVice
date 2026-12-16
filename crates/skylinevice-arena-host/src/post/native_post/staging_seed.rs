//! Saved working colour and the initial staging tuple of 03837D00 (AT §3.1).
use super::frame_contract::{PostFrame, PostTuple, TargetRef};
use super::live_env::{self, TargetOwner};
use super::output_select::{
    HDR_OUTPUT_ENABLE, SCENE_MODE_SELECTED_COLOR, TLS_SCENE_MODE_COLOR, TRANSIENT_RENDERER_MODE,
};
use super::po16::JobImage;
use super::po20_27::cells::{OUTPUT_H, OUTPUT_W, RENDER_H, RENDER_W};
use super::po25::cell::SAVED_COLOUR;
use super::scene_tail;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result};

/// 03849114 overwrites the earlier 0384860F save on every path to 0384C3AB.
/// Keep its lease even if row 113 later sees a different CD4E250 token.
pub(super) fn save_working(frame: &mut PostFrame, image: usize) -> Result<()> {
    let token = JobImage { image }.global_ptr(SAVED_COLOUR)?;
    frame.state.working = Some(
        scene_tail::acquire(frame, 17, token)
            .context("03849114 saving post working colour from 0CD4E250")?,
    );
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum Destination {
    Primary,
    SceneMode,
    Resize,
}

fn destination(mem: &dyn TitleMemory, tls: usize) -> Result<Destination> {
    // 0384C289 / 038584D7 / 03858509. A known zero TLS cell selects the
    // normal output. An unavailable job TLS base cannot establish that.
    let scene_mode = if mem.u8_at(mem.global(HDR_OUTPUT_ENABLE))? == 1
        && mem.u8_at(mem.global(TRANSIENT_RENDERER_MODE))? == 1
    {
        let address = tls
            .checked_sub(TLS_SCENE_MODE_COLOR)
            .filter(|&address| address >= 0x10000)
            .context("MissingPublication: 03858509 staging D needs job TLS fs:-0x418")?;
        mem.u64_at(address).context("03858509 staging D fs:-0x418")? != 0
    } else {
        false
    };
    // 0384C333..341 compares both dimensions before replacing D.
    if mem.u32_at(mem.global(RENDER_W))? != mem.u32_at(mem.global(OUTPUT_W))?
        || mem.u32_at(mem.global(RENDER_H))? != mem.u32_at(mem.global(OUTPUT_H))?
    {
        Ok(Destination::Resize)
    } else if scene_mode {
        Ok(Destination::SceneMode)
    } else {
        Ok(Destination::Primary)
    }
}

fn tuple(frame: &PostFrame, d: Option<TargetRef>) -> PostTuple {
    PostTuple {
        a: frame.state.inherited_blur_bindings.get(&SAVED_COLOUR).cloned(),
        d,
        g: frame.state.working.clone(),
        ..PostTuple::default()
    }
}

pub(super) fn seed(frame: &mut PostFrame, image: usize, tls: usize) -> Result<()> {
    let d = match destination(&JobImage { image }, tls)? {
        Destination::Primary => Some(frame.state.selected_primary.clone()),
        Destination::SceneMode => {
            let owner = TargetOwner::Keyed {
                cell: SCENE_MODE_SELECTED_COLOR,
                name: "staging D scene-mode colour",
                creator: "CreateRetailSceneModeSelectedColorTarget 04238D2D",
            };
            // SAFETY: the executing job's mapped image holds the keyed wrapper at 0BF1A5B0.
            let views = unsafe { live_env::attest_target(image, frame.frame.device_epoch, owner, frame) }?;
            Some(views.attachment("staging D scene-mode colour")?.clone())
        }
        Destination::Resize => {
            let mut result = tuple(frame, None);
            let companion = result.a.as_ref().context("missing staging A").and_then(|saved| {
                scene_tail::companion(frame, JobImage { image }.global_ptr(0x0BF1_A620)?, saved)
            });
            match companion {
                Ok(target) => result.b = Some(target),
                Err(error) => {
                    sv_core::startup_guard_log::observe_once("post staging B", 0x0384_C364, || {
                        format!("staging B unavailable: {error:#}")
                    });
                }
            }
            match super::staging_suffix::acquire(image, frame) {
                Ok((target, alias)) => {
                    result.d = Some(target);
                    result.e = alias;
                }
                Err(error) => {
                    sv_core::startup_guard_log::observe_once("post staging D/E", 0x0384_C373, || {
                        format!("staging D/E unavailable: {error:#}")
                    });
                }
            }
            frame.state.staging = Some(result);
            return Ok(());
        }
    };
    frame.state.staging = Some(tuple(frame, d));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    use crate::native_post::job30_tests::mock_frame;

    #[test]
    fn scene_mode_needs_both_exact_flags_and_a_nonzero_tls_cell() -> Result<()> {
        let mut mem = FakeMemory::default();
        for (hdr, mode) in [(0, 1), (1, 0), (1, 2), (2, 1)] {
            mem.put_u8(mem.g(HDR_OUTPUT_ENABLE), hdr)?;
            mem.put_u8(mem.g(TRANSIENT_RENDERER_MODE), mode)?;
            assert_eq!(destination(&mem, 0)?, Destination::Primary);
        }
        mem.put_u8(mem.g(HDR_OUTPUT_ENABLE), 1)?;
        mem.put_u8(mem.g(TRANSIENT_RENDERER_MODE), 1)?;
        assert!(destination(&mem, 0).is_err());
        assert!(destination(&mem, TLS_SCENE_MODE_COLOR).is_err());
        let tls = 0x20000;
        assert_eq!(destination(&mem, tls)?, Destination::Primary);
        mem.put_u64(tls - TLS_SCENE_MODE_COLOR, 1 << 32)?;
        assert_eq!(destination(&mem, tls)?, Destination::SceneMode);
        Ok(())
    }

    #[test]
    fn resize_replaces_either_destination_without_inventing_suffix_views() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u32(mem.g(RENDER_W), 1920)?;
        assert_eq!(destination(&mem, 0)?, Destination::Resize);
        mem.put_u32(mem.g(OUTPUT_W), 1920)?;
        mem.put_u32(mem.g(OUTPUT_H), 1080)?;
        mem.put_u8(mem.g(HDR_OUTPUT_ENABLE), 1)?;
        mem.put_u8(mem.g(TRANSIENT_RENDERER_MODE), 1)?;
        mem.put_u64(0x20000 - TLS_SCENE_MODE_COLOR, 1)?;
        assert_eq!(destination(&mem, 0x20000)?, Destination::Resize);

        let mut frame = mock_frame(0);
        let mut saved = frame.state.selected_primary.clone();
        saved.engine_view_identity = 11;
        frame.state.inherited_blur_bindings.insert(SAVED_COLOUR, saved);
        let mut working = frame.state.selected_primary.clone();
        working.engine_view_identity = 22;
        frame.state.working = Some(working);
        let staging = tuple(&frame, None);
        assert_eq!(staging.a.as_ref().unwrap().engine_view_identity, 11);
        assert_eq!(staging.source()?.engine_view_identity, 22);
        assert!(staging.b.is_none() && staging.d.is_none() && staging.e.is_none());
        assert!(staging.c.is_none() && staging.f.is_none());
        Ok(())
    }
}
