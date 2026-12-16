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
use std::hash::{DefaultHasher, Hash, Hasher};
use super::rsf_evidence;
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
    sizes: [Result<u32>; 4],
    mode: Result<u32>,
    owner: Result<usize>,
}

const DIMENSIONS: [(u32, &str); 4] = [
    (cells::RENDER_W, "render width"),
    (cells::RENDER_H, "render height"),
    (cells::OUTPUT_W, "output width"),
    (cells::OUTPUT_H, "output height"),
];

// 038386AC..F2 saves the phase byte in rsp+D0. If TLS has not yet
// cached a thread ID, do not emulate the lazy thread-ID call or mutate TLS.
pub(super) fn phase(mem: &dyn TitleMemory, tls: Option<usize>) -> Result<u8> {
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
    let owner = mem
        .global_ptr(cells::ACTIVE_TEMPORAL_OWNER)
        .context("active temporal owner");
    let mode = mem
        .u32_at(mem.global(cells::SELECTED_MODE))
        .context("selected mode");
    let generation = frame.state.selected_primary.publication.generation;
    let route = (|| {
        let mode = *mode.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
        ensure!(
            mem.u8_at(mem.global(cells::DIRECT_ROUTE_DISABLE))? == 0
                && mem.u8_at(mem.global(cells::DIRECT_ROUTE_ENABLE))? != 0
                && mode >= 2,
            "03842024..45 bypasses the outer input packet"
        );
        phase(mem, tls)
    })();
    let receiver = (|| -> Result<usize> {
        let owner = *owner.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
        ensure!(owner == mem.global(cells::TAA2_OWNER), "not TAA2");
        let vt = mem.u64_at(owner)? as usize;
        ensure!(
            vt == mem.global(cells::TAA2_VTABLE)
                && mem.u64_at(vt + 0x68)? as usize == mem.global(0x062E_AE60),
            "TAA2 receiver mismatch"
        );
        Ok(owner)
    })();
    let validated = || {
        receiver
            .as_ref()
            .copied()
            .map_err(|e| anyhow::anyhow!("{e:#}"))
    };
    let camera = validated().and_then(|owner| rsf_camera::capture(mem, tls, owner));
    let taa_sizes = validated().and_then(|owner| rsf_camera::taa_sizes(mem, owner));
    let transforms = camera
        .as_ref()
        .map_err(|e| anyhow::anyhow!("{e:#}"))
        .and_then(|c| rsf_transform::capture_with_owner(mem, c, validated()?));
    let sizes = DIMENSIONS.map(|(va, name)| mem.u32_at(mem.global(va)).context(name));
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

fn observation_key(view: i32, s: &Inputs) -> u64 {
    // Hash the full scalar results. An unreadable field is distinct from a
    // readable zero, and phase 255 is distinct from a branch read failure.
    fn scalar<T: Hash>(key: &mut DefaultHasher, value: &Result<T>) {
        value.as_ref().map_err(|e| format!("{e:#}")).hash(key);
    }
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
    let mut key = DefaultHasher::new();
    (view, flags).hash(&mut key);
    scalar(&mut key, &s.mode);
    scalar(&mut key, &s.owner);
    scalar(&mut key, &s.route);
    for size in &s.sizes {
        scalar(&mut key, size);
    }
    key.finish()
}

fn display<T: std::fmt::Display>(value: &Result<T>) -> String {
    match value {
        Ok(v) => v.to_string(),
        Err(e) => format!("Err({e:#})"),
    }
}

pub(super) fn observe(frame: &PostFrame) {
    if !rsf_evidence::enabled() {
        return;
    }
    let snapshot = ImageMemory::live().and_then(|m| capture(frame, &m, guest_tls()));
    let Ok(s) = snapshot else {
        sv_core::startup_guard_log::observe_once("RSF input capture failed", 0, || {
            format!("SkylineVice RSF capture: {:?}", snapshot.err())
        });
        return;
    };
    let draws = rsf_evidence::matching(
        frame.frame.segment.recording,
        [&s.colour, &s.depth, &s.motion].map(|r| r.as_ref().ok().map(|s| s.image)),
    );
    let mut key = DefaultHasher::new();
    observation_key(frame.view, &s).hash(&mut key);
    draws.map(|d| d.map(|r| (r.label, r.model.is_some()))).hash(&mut key);
    sv_core::startup_guard_log::observe_once(
        "RSF outer input sources",
        key.finish(),
        || {
            format!(
                "SkylineVice RSF PO13 {:?} view={} mode={} owner={} branch-byte={:?} render/output=[{}] seed=[{}] native-G/A=[{}] tracked-colour-depth-motion={:?} depth=[{}] motion=[{}] camera={:?} TAA2-render/reconstruction={:?} (vertical-fov-radians,projection-inverted,normalized-jitter)={:?} recorded attachments (colour,depth,motion; final field is model command/view)={:?} writes, output and history pending, no provider call",
                frame.frame.segment,
                frame.view,
                display(&s.mode),
                s.owner
                    .as_ref()
                    .map_or_else(|e| format!("Err({e:#})"), |owner| format!("{owner:#x}")),
                s.route,
                s.sizes.each_ref().map(display).join(", "),
                describe(&s.seed),
                describe(&s.colour),
                s.tracked,
                describe(&s.depth),
                describe(&s.motion),
                s.camera,
                s.taa_sizes,
                s.transforms.as_ref().map(|t| (
                    t.vertical_fov_radians,
                    t.depth_inverted,
                    t.normalized_jitter
                )),
                draws.map(|d| d.map(|r| (r.label, r.command, r.view, r.scissor, r.model)))
            )
        },
    );
}

#[cfg(test)]
mod tests {
    use super::super::job30_tests::mock_frame;
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    // FakeMemory returns zero for absent bytes. Explicitly fail selected
    // reads so the tests distinguish that case from a real zero in memory.
    struct PartialMemory {
        mem: FakeMemory,
        unreadable: Vec<u32>,
    }

    impl TitleMemory for PartialMemory {
        fn global(&self, va: u32) -> usize {
            self.mem.g(va)
        }

        fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
            for &va in &self.unreadable {
                ensure!(address != self.global(va), "unreadable {va:08X}");
            }
            self.mem.read(address, out)
        }

        fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()> {
            self.mem.write(address, bytes)
        }
    }

    fn fixture() -> Result<PartialMemory> {
        let mut mem = FakeMemory::default();
        let owner = mem.g(cells::TAA2_OWNER);
        let vt = mem.g(cells::TAA2_VTABLE);
        mem.put_u64(mem.g(cells::ACTIVE_TEMPORAL_OWNER), owner as u64)?;
        mem.put_u64(owner, vt as u64)?;
        mem.put_u64(vt + 0x68, mem.g(0x062E_AE60) as u64)?;
        mem.put_f32(owner + 0x190, 0.25)?;
        mem.put_u32(mem.g(cells::SELECTED_MODE), 6)?;
        mem.put_u8(mem.g(cells::DIRECT_ROUTE_ENABLE), 1)?;
        mem.put_u64(mem.g(0x0AFA_B5B0), 0x10_0000)?;
        mem.put_u8(0x10_0010, 255)?;
        mem.put_u8(0x10_0011, 255)?;
        for (i, ((va, _), size)) in DIMENSIONS
            .into_iter()
            .zip([2560, 1440, 3840, 2160])
            .enumerate()
        {
            mem.put_u32(mem.g(va), size)?;
            mem.put_u32(owner + 0x44 + 4 * i, size)?;
        }
        Ok(PartialMemory {
            mem,
            // Stop before any live image registry lookup.
            unreadable: vec![0x0BF1_A3A0, 0x0BF1_A428, 0x0D6F_ABE0],
        })
    }

    #[test]
    fn missing_owner_keeps_route_and_independent_image_results() -> Result<()> {
        let mut m = fixture()?;
        m.unreadable.push(cells::ACTIVE_TEMPORAL_OWNER);
        let s = capture(&mock_frame(0), &m, Some(0x20_0000))?;
        assert!(s.owner.is_err());
        assert!(
            s.camera
                .unwrap_err()
                .to_string()
                .contains("active temporal owner")
        );
        assert!(s.taa_sizes.is_err());
        assert_eq!(s.mode?, 6);
        assert_eq!(s.route?, 255);
        assert_eq!(s.sizes.map(Result::unwrap), [2560, 1440, 3840, 2160]);
        for (source, reason) in [
            (s.seed, "0BF1A3A0"),
            (s.colour, "G/A source"),
            (s.depth, "0BF1A428"),
            (s.motion, "0D6FABE0"),
        ] {
            assert!(source.is_err_and(|e| e.to_string().contains(reason)));
        }
        Ok(())
    }

    #[test]
    fn unreadable_mode_and_dimensions_preserve_camera_and_sibling_sizes() -> Result<()> {
        let mut m = fixture()?;
        m.unreadable
            .extend([cells::SELECTED_MODE, cells::RENDER_H, cells::OUTPUT_W]);
        let s = capture(&mock_frame(0), &m, Some(0x20_0000))?;
        assert!(s.mode.is_err());
        assert!(s.route.unwrap_err().to_string().contains("selected mode"));
        assert_eq!(s.owner?, m.global(cells::TAA2_OWNER));
        assert_eq!(s.camera?.jitter, [0.25, 0.0]);
        assert_eq!(s.taa_sizes?, [2560, 1440, 3840, 2160]);
        let [w, h, ow, oh] = s.sizes;
        assert_eq!((w?, oh?), (2560, 2160));
        assert_eq!(h.unwrap_err().to_string(), "render height");
        assert_eq!(ow.unwrap_err().to_string(), "output width");
        Ok(())
    }

    #[test]
    fn observation_distinguishes_each_missing_dimension_and_phase_failure() -> Result<()> {
        let mut m = fixture()?;
        let frame = mock_frame(0);
        let key = |m: &PartialMemory| -> Result<u64> {
            Ok(observation_key(
                frame.view,
                &capture(&frame, m, Some(0x20_0000))?,
            ))
        };
        let mut keys = std::collections::HashSet::from([key(&m)?]);
        for va in DIMENSIONS
            .map(|(va, _)| va)
            .into_iter()
            .chain([0x0AFA_B5B0])
        {
            m.unreadable.push(va);
            assert!(keys.insert(key(&m)?));
            m.unreadable.pop();
        }
        m.put_u32(m.global(cells::RENDER_W), 0)?;
        assert!(keys.insert(key(&m)?));
        Ok(())
    }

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
