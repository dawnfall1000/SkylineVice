//! PO-13, before the nested row 67 call. Capture independent engine inputs at
//! the outer reconstruction boundary. This does not claim that a missing PO
//! recorded, transition an image, or publish an output to a downstream pass.
use super::{
    frame_contract::PostFrame, po20_27::cells, rsf_camera, rsf_colour, rsf_depth, rsf_motion,
    rsf_transform,
};
use crate::native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory, guest_tls};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::OnceLock;
use sv_prim::startup_reader_chokes::Lease;

pub(super) struct Source {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    pub usage: vk::ImageUsageFlags,
    pub generation: u64,
    pub token: usize,
    pub lease: Lease,
}

struct Inputs {
    tracked: [Option<vk::ImageLayout>; 3],
    seed: Result<Source>,
    colour: Result<Source>,
    depth: Result<Source>,
    motion: Result<Source>,
    camera: Result<rsf_camera::CameraInputs>,
    transforms: Result<rsf_transform::Transforms>,
    taa_sizes: Result<[u32; 4]>,
    route: Result<u8>,
    sizes: [u32; 4],
    mode: u32,
    owner: usize,
}

// 038386AC..F2 saves the phase byte in rsp+D0. If TLS has not yet
// cached a thread ID, do not emulate the lazy thread-ID call or mutate TLS.
fn phase(mem: &dyn TitleMemory, tls: Option<usize>) -> Result<u8> {
    let scheduler = mem.global_ptr(0x0AFA_B5B0)?;
    ensure!(scheduler != 0, "missing scheduler");
    let a = mem.u8_at(scheduler + 0x10)?;
    let b = mem.u8_at(scheduler + 0x11)?;
    if a == b {
        return Ok(a);
    }
    let base = tls.filter(|&t| t >= 16).context("missing scheduler TLS")?;
    ensure!(mem.u8_at(base - 8)? != 0, "scheduler thread ID not cached");
    Ok(if mem.u64_at(base - 16)? == mem.u64_at(scheduler)? {
        a
    } else {
        b
    })
}

fn capture(frame: &PostFrame, mem: &dyn TitleMemory, tls: Option<usize>) -> Result<Inputs> {
    let image = mem
        .global(0)
        .checked_sub(PE_BIAS)
        .context("missing PE base")?;
    let owner = mem.global_ptr(cells::ACTIVE_TEMPORAL_OWNER)?;
    let mode = mem.u32_at(mem.global(cells::SELECTED_MODE))?;
    let generation = frame.state.selected_primary.publication.generation;
    let route = (|| {
        ensure!(
            mem.u8_at(mem.global(cells::DIRECT_ROUTE_DISABLE))? == 0
                && mem.u8_at(mem.global(cells::DIRECT_ROUTE_ENABLE))? != 0
                && mode >= 2,
            "03842024..45 bypasses the outer input packet"
        );
        phase(mem, tls)
    })();
    let receiver = (|| -> Result<()> {
        ensure!(owner == mem.global(cells::TAA2_OWNER), "not TAA2");
        let vt = mem.u64_at(owner)? as usize;
        ensure!(
            vt == mem.global(cells::TAA2_VTABLE)
                && mem.u64_at(vt + 0x68)? as usize == mem.global(0x062E_AE60),
            "TAA2 receiver mismatch"
        );
        Ok(())
    })();
    let validated = || receiver.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"));
    let camera = validated().and_then(|_| rsf_camera::capture(mem, tls, owner));
    let taa_sizes = validated().and_then(|_| rsf_camera::taa_sizes(mem, owner));
    let transforms = camera
        .as_ref()
        .map_err(|e| anyhow::anyhow!("{e:#}"))
        .and_then(|c| rsf_transform::capture(mem, c));
    let mut sizes = [0; 4];
    for (out, va) in sizes.iter_mut().zip([
        cells::RENDER_W,
        cells::RENDER_H,
        cells::OUTPUT_W,
        cells::OUTPUT_H,
    ]) {
        *out = mem.u32_at(mem.global(va))?;
    }
    let colour = rsf_colour::selected(frame);
    let depth = mem
        .global_ptr(0x0BF1_A428)
        .and_then(|token| rsf_depth::acquire(token, generation));
    let motion = rsf_motion::acquire(mem, image);
    // Inspect mip/layer zero only. The reader tracker does not prove a full
    // producer write, an aspect-specific transition or completion on the GPU.
    let tracked = [&colour, &depth, &motion].map(|source| {
        let runs = sv_prim::startup_reader_chokes::tracked_runs(image, source.as_ref().ok()?.image)
            .ok()?;
        runs.into_iter()
            .find(|&(m, n, l, k, _)| m == 0 && l == 0 && n > 0 && k > 0)?
            .4
    });
    Ok(Inputs {
        tracked,
        seed: mem
            .global_ptr(0x0BF1_A3A0)
            .and_then(|token| rsf_colour::seed(token, generation)),
        colour,
        depth,
        motion,
        camera,
        transforms,
        taa_sizes,
        route,
        sizes,
        mode,
        owner,
    })
}

fn describe(source: &Result<Source>) -> String {
    match source {
        Err(err) => format!("{err:#}"),
        Ok(s) => format!(
            "{:#x} {:?}/{:?} {:?} {}x{} usage={:?} gen={}",
            s.token,
            s.image,
            s.view,
            s.format,
            s.extent.width,
            s.extent.height,
            s.usage,
            s.generation
        ),
    }
}

pub(super) fn observe(frame: &PostFrame) {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    if !*ENABLED.get_or_init(|| {
        std::env::var_os("SKYLINEVICE_DIAG_RSF_INPUTS").as_deref()
            == Some(std::ffi::OsStr::new("1"))
    }) {
        return;
    }
    let snapshot = ImageMemory::live().and_then(|m| capture(frame, &m, guest_tls()));
    let Ok(s) = snapshot else {
        sv_core::startup_guard_log::observe_once("RSF input capture failed", 0, || {
            format!("SkylineVice RSF capture: {:?}", snapshot.err())
        });
        return;
    };
    let flags = [
        s.seed.is_ok(),
        s.colour.is_ok(),
        s.depth.is_ok(),
        s.motion.is_ok(),
        s.camera.is_ok(),
        s.transforms.is_ok(),
        s.taa_sizes.is_ok(),
        s.camera.as_ref().is_ok_and(|c| c.jitter != [0.0; 2]),
    ]
    .into_iter()
    .fold(0u64, |bits, ok| bits * 2 + u64::from(ok));
    let flags = s.tracked.iter().fold(flags, |bits, layout| {
        bits * 2 + u64::from(layout.is_some_and(|l| l != vk::ImageLayout::UNDEFINED))
    });
    let key = (frame.view as u32 as u64) << 32
        | u64::from(s.mode & 255) << 20
        | u64::from(s.route.as_ref().copied().unwrap_or(255)) << 12
        | flags;
    sv_core::startup_guard_log::observe_once("RSF outer input sources", key, || {
        format!(
            "SkylineVice RSF PO13 {:?} view={} mode={} owner={:#x} branch-byte={:?} render/output={:?} seed=[{}] native-G/A=[{}] tracked-colour-depth-motion={:?} depth=[{}] motion=[{}] camera={:?} TAA2-render/reconstruction={:?} (vertical-fov-radians,projection-inverted)={:?} producer writes, output and history pending, no provider call",
            frame.frame.segment,
            frame.view,
            s.mode,
            s.owner,
            s.route,
            s.sizes,
            describe(&s.seed),
            describe(&s.colour),
            s.tracked,
            describe(&s.depth),
            describe(&s.motion),
            s.camera,
            s.taa_sizes,
            s.transforms
                .as_ref()
                .map(|t| (t.vertical_fov_radians, t.depth_inverted))
        )
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn alternate_branch_uses_the_cached_thread_only_when_needed() -> Result<()> {
        let mut m = FakeMemory::default();
        let s = 0x10_0000;
        let t = 0x20_0000;
        m.put_u64(m.g(0x0AFA_B5B0), s as u64)?;
        m.put_u8(s + 16, 1)?;
        m.put_u8(s + 17, 1)?;
        assert_eq!(phase(&m, None)?, 1);
        m.put_u8(s + 17, 0)?;
        assert!(phase(&m, None).is_err());
        m.put_u8(t - 8, 0)?;
        assert!(phase(&m, Some(t)).is_err());
        m.put_u8(t - 8, 1)?;
        m.put_u64(s, 37)?;
        m.put_u64(t - 16, 37)?;
        assert_eq!(phase(&m, Some(t))?, 1);
        m.put_u64(t - 16, 38)?;
        assert_eq!(phase(&m, Some(t))?, 0);
        Ok(())
    }
}
