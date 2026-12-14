//! Job 65 descriptor sets and ordered mesh commands on the active primary.
use super::depth_record;
use super::{
    TitleMemory, depth_commands, depth_sets, depth_target::Target, depth_techniques::Packet,
};
use crate::native_geometry::{vk_record::VkCall, world_scissor::ScissorRect};
use crate::{startup_reader_chokes, startup_reader_pipelines, vk_device};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::Arc;
use sv_frame::FrameGeneration;

/// 011E7478/80 loads a float4 followed by a float2, copied at 011E7A97..AB8.
/// Keep the pending values unchanged until the target extent is known.
pub(super) fn viewport(mem: &dyn TitleMemory, camera: usize) -> Result<[f32; 6]> {
    let mut lanes = [0.0; 6];
    for (i, lane) in lanes.iter_mut().enumerate() {
        let at = camera
            .checked_add(0x718 + i * 4)
            .context("depth viewport address overflow")?;
        at.checked_add(4).context("depth viewport range overflow")?;
        *lane = f32::from_bits(
            mem.u32_at(at)
                .with_context(|| format!("depth viewport lane {i}"))?,
        );
    }
    Ok(lanes)
}

fn rectangles(
    raw: [f32; 6],
    scissor: Option<ScissorRect>,
    extent: vk::Extent2D,
) -> Result<(vk::Viewport, vk::Rect2D)> {
    let rect = scissor.context("unknown depth scissor")?;
    startup_reader_pipelines::rectangles(raw, [rect.x, rect.y, rect.width, rect.height], extent)
}

pub(super) struct Indexed {
    pub(super) index: usize,
    pub(super) viewport: vk::Viewport,
    pub(super) commands: depth_commands::Commands,
}

pub(super) struct Batch {
    pub(super) sets: depth_sets::Batch,
    pub(super) plans: Vec<Indexed>,
    pub(super) missing: usize,
    pub(super) failed: usize,
    errors: BTreeMap<String, (usize, usize)>,
}

impl Batch {
    pub(super) fn describe(&self) -> String {
        let first = self
            .plans
            .first()
            .map(|p| (p.index, p.viewport, p.commands.scissor));
        let draws = self
            .plans
            .iter()
            .flat_map(|p| &p.commands.calls)
            .filter(|call| matches!(call, VkCall::DrawMeshTasks(_)))
            .count();
        let groups: u64 = self.plans.iter().map(|p| p.commands.groups).sum();
        format!(
            "sets={} planned_packets={} planned_draws={draws} groups={groups} first(index,viewport,scissor)={first:?} missing={} failed={} errors(count,first_index)={:?}",
            self.sets.len(),
            self.plans.len(),
            self.missing,
            self.failed,
            self.errors
        )
    }

    fn failure(&mut self, index: usize, error: anyhow::Error) {
        self.failed += 1;
        let message = format!("{error:#}").chars().take(384).collect::<String>();
        if self.errors.len() < 8 || self.errors.contains_key(&message) {
            self.errors.entry(message).or_insert((0, index)).0 += 1;
        }
    }
}

pub(super) fn prepare(
    image: usize,
    target: Option<&Target>,
    frame: Option<FrameGeneration>,
    raw: &Result<[f32; 6]>,
    packets: &[Packet],
) -> Result<(Arc<Batch>, Result<depth_record::Recorded>)> {
    let target = target.context("missing depth target")?;
    let extent = target.target.binding().extent;
    let frame = frame.context("missing depth projection frame")?;
    let raw = *raw.as_ref().map_err(|why| anyhow::anyhow!("{why:#}"))?;
    // Never hold the renderer pool while allocating sets or taking a recording lock.
    let (device, enabled, instance) = {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("missing depth renderer")?;
        (
            pool.device.handle(),
            pool.enabled_shader_features,
            pool.owner.instance.clone(),
        )
    };
    let mut prepared = None;
    startup_reader_chokes::with_recording(image, &mut |rec| {
        ensure!(
            rec.key == Some(frame),
            "depth recording changed: {:?} vs {frame:?}",
            rec.key
        );
        ensure!(
            rec.device.handle() == device,
            "depth recording device changed"
        );
        let caps = enabled.mesh_shader()?;
        let sets = depth_sets::allocate(rec.device, frame, packets)?;
        let mut batch = Batch {
            plans: Vec::with_capacity(sets.len()),
            sets,
            missing: 0,
            failed: 0,
            errors: BTreeMap::new(),
        };
        for (index, packet) in packets.iter().enumerate() {
            let Some(set) = batch.sets.set(index) else {
                if let Some(why) = batch.sets.refusal(index).map(str::to_owned) {
                    batch.failure(index, anyhow::anyhow!("depth descriptor refused: {why}"));
                    continue;
                }
                batch.missing += 1;
                continue;
            };
            let plan = (|| -> Result<Indexed> {
                let (viewport, scissor) = rectangles(raw, packet.scissor, extent)?;
                let commands = depth_commands::plan(packet, set, &caps, extent)?;
                ensure!(
                    commands.scissor == scissor,
                    "depth scissor disagrees with engine rectangles"
                );
                Ok(Indexed {
                    index,
                    viewport,
                    commands,
                })
            })();
            match plan {
                Ok(plan) => batch.plans.push(plan),
                Err(error) => batch.failure(index, error),
            }
        }
        let batch = Arc::new(batch);
        let recorded = depth_record::record(image, rec, &instance, target, packets, &batch);
        prepared = Some((batch, recorded));
        Ok(())
    })?;
    prepared.context("depth command owner did not visit recording")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::{title_mem::FakeMemory, world_scissor::DEFAULT_RECT};

    #[test]
    fn reads_all_six_camera_lanes_before_converting_to_vulkan() -> Result<()> {
        let mut mem = FakeMemory::default();
        let camera = 0x30000;
        let lanes = [10.0f32, 20.0, 400.0, 200.0, 0.125, 0.875];
        for (i, value) in lanes.into_iter().enumerate() {
            mem.put_u32(camera + 0x718 + i * 4, value.to_bits())?;
        }
        let raw = viewport(&mem, camera)?;
        assert_eq!(raw, lanes);
        let extent = vk::Extent2D {
            width: 800,
            height: 600,
        };
        let (vp, scissor) = rectangles(raw, Some(DEFAULT_RECT), extent)?;
        assert_eq!(
            [vp.x, vp.y, vp.width, vp.height, vp.min_depth, vp.max_depth],
            [10., 220., 400., -200., 0.125, 0.875]
        );
        assert_eq!(scissor.extent, extent);
        Ok(())
    }

    #[test]
    fn unknown_scissor_or_invalid_viewport_never_uses_target_defaults() {
        let mem = FakeMemory::default();
        assert!(viewport(&mem, usize::MAX - 0x728).is_err());
        let extent = vk::Extent2D {
            width: 800,
            height: 600,
        };
        assert!(rectangles([0., 0., 800., 600., 0., 1.], None, extent).is_err());
        assert!(rectangles([0.; 6], Some(DEFAULT_RECT), extent).is_err());
        assert!(rectangles([0., 0., f32::NAN, 600., 0., 1.], Some(DEFAULT_RECT), extent).is_err());
    }
}
