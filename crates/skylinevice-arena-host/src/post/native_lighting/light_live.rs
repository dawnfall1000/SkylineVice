//! Inline 062F6D30 producer, before the register and heap encoding.
use super::{
    interface::FrameIdentity,
    light_environment,
    light_numeric::{Camera, LightBytes},
    light_resources::*,
    record::{Access, Publication},
    title,
    worklists::{self, GatherInputs, LightHistory, ProducerBorrow, cpu_helpers::*},
};
use crate::{
    native_geometry::title_mem::{ImageMemory, TitleMemory},
    native_mainview::services,
    startup_reader_chokes::{self, NativeBinding},
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::ptr::NonNull;

// Keep unresolved acceleration selections out of the GPU payload type.
#[derive(Clone)]
enum CpuSource {
    Sampled(Access),
    PendingAcceleration,
}

struct Sources<'a> {
    m: &'a dyn TitleMemory,
    image: usize,
    frame: FrameIdentity,
    mode: u8,
}

impl SourceResources<CpuSource> for Sources<'_> {
    fn lookup_resident(&mut self, key: u32, tree: u64) -> Result<bool, ResourceError> {
        // 062F70C8..710C uses the return solely as a presence test.
        let lookup: unsafe extern "sysv64" fn(u32, u64) -> usize =
            unsafe { std::mem::transmute(self.m.global(0x697b90)) };
        Ok(unsafe { lookup(key, tree) } != 0)
    }
    fn resolve_view(&mut self, object: u64) -> Result<ObjectView<CpuSource>, ResourceError> {
        let missing = ResourceError::SelectedResourceUnavailable { object };
        let m = self.m;
        let result = (|| -> Result<_> {
            let p = usize::try_from(object)?;
            let record = m.u64_at(p + 0x28)? as usize;
            ensure!(record != 0, "missing light view");
            use sv_prim::startup_prim_texfamily as tex;
            let binding = startup_reader_chokes::resolve_binding(self.image, record)?
                .with_context(|| {
                    format!(
                        "missing sampled binding {record:#x} {:?}",
                        tex::streamed_view_diagnostic(self.image, record)
                    )
                })?;
            let NativeBinding::Image {
                view,
                dimensions,
                image,
                owner,
                role,
                ..
            } = &binding
            else {
                anyhow::bail!("light texture is a buffer")
            };
            ensure!(
                *role == startup_reader_chokes::ImageRole::Sampled
                    && *owner != tex::PLACEHOLDER_OWNER,
                "light view {record:#x} owner={owner} {:?}",
                tex::streamed_view_diagnostic(self.image, record)
            );
            let publication = if *owner == tex::STREAMED_OWNER {
                // Streamed objects embed the view instead of publishing a
                // normal record. Its retained image pins the allocation.
                let backing = tex::resolve_backing(self.image, p)
                    .context("missing streamed light backing")?;
                ensure!(
                    backing.image.image == *image,
                    "streamed light backing changed"
                );
                backing.generation
            } else {
                let sampled = tex::acquire_sampled_view(self.image, record, None)
                    .with_context(|| format!("light view {record:#x} owner={owner}"))?;
                ensure!(
                    *view == sampled.view() && sampled.image().image == *image,
                    "light view changed"
                );
                sampled.view_generation()
            };
            let dimensions = [dimensions.0, dimensions.1];
            let access = Access::Image {
                publication: Publication {
                    frame: self.frame,
                    generation: publication,
                },
                binding,
                dimensions,
                stage: vk::PipelineStageFlags2::COMPUTE_SHADER
                    | vk::PipelineStageFlags2::FRAGMENT_SHADER,
                access: vk::AccessFlags2::SHADER_SAMPLED_READ,
                layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                reads_old: true,
            };
            access.validate(self.frame)?;
            Ok(ObjectView {
                resource: ResourceLease {
                    engine_object: object,
                    publication,
                    domain: ResourceDomain::SampledView,
                    resource2: None,
                    native: CpuSource::Sampled(access),
                },
                source_dimensions: [m.u16_at(p + 0x38)?, m.u16_at(p + 0x3a)?],
                source_mode_byte: m.u8_at(p + 0x42)?,
            })
        })();
        result.map_err(|e| {
            sv_core::startup_guard_log::log_now(&format!("MV-08 light texture {object:#x}: {e:#}"));
            missing
        })
    }
    fn resource2_snapshot(&mut self) -> Result<Resource2Snapshot<CpuSource>, ResourceError> {
        use super::light_numeric::numeric_api::{Resource2Override, Resource2Slot};
        let m = self.m;
        let root = m
            .global_ptr(0xbe779f8)
            .map_err(|_| ResourceError::InvalidRoot)?;
        let mut scene = Resource2Snapshot {
            frame: self.frame,
            scene_identity: root as u64,
            scene_publication: self.frame.publication,
            enabled_bits: self.mode,
            scene_present: root != 0,
            base_published: false,
            scheduler_buffer_indices: [0; 2],
            override_rows: vec![],
            slots: vec![],
        };
        if root == 0 || self.mode & 1 == 0 {
            return Ok(scene);
        }
        let ptr = |p| m.u64_at(p).map_err(|_| ResourceError::InvalidRoot);
        let word = |p| m.u32_at(p).map_err(|_| ResourceError::InvalidRoot);
        let array = ptr(root + 8)? as usize;
        if array == 0 {
            return Err(ResourceError::InvalidRoot);
        }
        scene.base_published = ptr(array)? != 0;
        if !scene.base_published {
            return Ok(scene);
        }
        let count = (word(m.global(0xbe779f0))? as i32).max(0) as usize;
        if count > 0 {
            if count > 30 {
                return Err(ResourceError::RangeOutOfBounds);
            }
            scene.scheduler_buffer_indices = [
                word(m.global(0xe6b6fe8))? as i32,
                word(m.global(0xe6b6fec))? as i32,
            ];
            for i in 0..count {
                let row = m.global(0xbe77810) + 16 * i;
                scene.override_rows.push(Resource2Override {
                    active: [word(row)?, word(row + 4)?],
                    light_key: ptr(row + 8)?,
                });
            }
        }
        // The factory allocates one pointer per scene layer. Only the
        // engine identity survives this read. No console descriptor access.
        let layers = word(root + 0x10c)? as usize;
        for i in 0..layers.min(3 + count) {
            let slot = match i {
                0 => Resource2Slot::Base,
                1 => Resource2Slot::Profile100,
                2 => Resource2Slot::Profile80,
                n => Resource2Slot::LightOverride((n - 3) as u32),
            };
            let object = ptr(array + 8 * i)?;
            scene.slots.push((object != 0).then_some(ResourceLease {
                engine_object: object,
                publication: self.frame.publication,
                domain: ResourceDomain::AccelerationPointer16,
                resource2: Some(Resource2Provenance {
                    scene_identity: scene.scene_identity,
                    scene_publication: scene.scene_publication,
                    slot,
                }),
                native: CpuSource::PendingAcceleration,
            }));
        }
        Ok(scene)
    }
}

fn words(m: &dyn TitleMemory, base: usize, len: usize) -> Result<Vec<u32>> {
    (0..len).map(|i| m.u32_at(base + 4 * i)).collect()
}

fn camera(m: &dyn TitleMemory, tls: usize) -> Result<(usize, Camera)> {
    let p = m.u64_at(tls - 0x20)? as usize;
    ensure!(p != 0, "missing active light camera");
    let sign = m.u32_at(m.global(0x9c7be20))?;
    let mut camera = Camera {
        axis: [0.; 4],
        origin: [0.; 4],
    };
    for i in 0..4 {
        camera.axis[i] = f32::from_bits(m.u32_at(p + 0xe0 + i * 4)? ^ sign);
        camera.origin[i] = m.f32_at(p + 0xf0 + i * 4)?;
    }
    Ok((p, camera))
}

fn selected_indices(m: &dyn TitleMemory, bank: usize) -> Result<Vec<u16>> {
    let n = m.u32_at(m.global(0xb536d20) + 4 * bank)? as usize;
    ensure!(n <= 384, "light index list exceeds 768-byte bank: {n}");
    let base = m.global(0xb536720) + 768 * bank;
    (0..n).map(|i| m.u16_at(base + 2 * i)).collect()
}

pub(super) fn prepare(image: usize, parity: u32) -> Result<()> {
    let env = services::job_env()?;
    let m = &ImageMemory::live()?;
    let packed = m.u64_at(m.global(0xe6b6fe8))? as i64;
    let bank = usize::try_from(packed >> 32)?;
    let indices = selected_indices(m, bank)?;
    let (active, camera) =
        camera(m, env.tls).with_context(|| format!("bank={bank} lights={}", indices.len()))?;
    let mut epoch = None;
    services::with_job_recording(&mut |rec| {
        epoch = rec.key;
        Ok(())
    })?;
    let epoch = epoch.context("lighting frame")?;
    let frame = FrameIdentity {
        view: u32::try_from(sv_frame::renderer_context::thread_context_id())?,
        selected_scene_row: m.global(title::SCENE_STATE) as u64
            + u64::from(parity ^ 1) * title::SCENE_STATE_STRIDE,
        publication: u64::from(epoch.epoch()),
    };
    let root = m.global_ptr(0xa918c50)?;
    let count = indices.iter().max().map_or(0, |i| usize::from(*i) + 1);
    let mut lights = Vec::with_capacity(count);
    ensure!(count == 0 || root != 0, "missing light array");
    for i in 0..count {
        let mut bytes = Box::new([0; 976]);
        m.read_gpu_input(root + i * 976, &mut *bytes)?;
        lights.push(LightBytes(bytes));
    }
    let table = m.global(0xb3efb80) + 16 * bank;
    let gate = m.u32_at(table + 4)?;
    let mode = m.u8_at(m.global(0xb9aaea0))?;
    let flags = if count != 0 && (gate != 0 || mode == 1) {
        let data = m.u64_at(table + 8)? as usize;
        ensure!(data != 0, "missing flag table");
        words(m, data, count)?
    } else {
        vec![]
    };
    let override_mode = m.u8_at(m.global(0xbe77800))?;
    let bits = |va| words(m, m.global(va) + 48 * bank, 12);
    let aux = (0..count)
        .map(|i| {
            m.u16_at(m.global(0xbe77100) + 768 * bank + i * 2)
                .map(|v| v as i16)
        })
        .collect::<Result<Vec<_>>>()?;
    let inputs = GatherInputs {
        frame,
        update_thread_buffer_index: packed,
        buffered_bank: bank as i32,
        reverse_indices: &indices,
        lights: &lights,
        source_bit_a: &bits(0xb536d30)?,
        source_bit_b: &bits(0xb536d90)?,
        flags_gate_u32: gate,
        source_flags: &flags,
        flags_mode_byte: mode,
        override_mode_byte: override_mode,
        override_bits: &bits(0xbe77700)?,
        separate_flag_bits: &bits(0xbe77760)?,
        aux_words: &aux,
        camera,
        numeric_environment: light_environment::capture(m, env.tls, camera.origin)?,
    };
    let mut sources = Sources {
        m,
        image,
        frame,
        mode: override_mode,
    };
    let mut scope = ();
    // The executing MainView job retains the original CPU array through the
    // helper calls and sort. Only semantic records leave this interval.
    let mut borrow = unsafe {
        ProducerBorrow::new(
            std::mem::transmute(m.global(0x62fba30)),
            &inputs,
            &mut scope,
        )
    };
    let symbols = unsafe {
        CpuSymbols {
            engine_slot: std::mem::transmute(m.global(0xe414f0)),
            proxy_radius: std::mem::transmute(m.global(0x1fa93a0)),
            sincos: std::mem::transmute(m.global(0x8f68980)),
        }
    };
    let lanes = ProxyRuntimeLanes {
        angle_scale: m.f32_at(m.global(0x9c7a850))?,
        viewport_default_lane1: m.f32_at(m.global(0x9abeee4))?,
    };
    let root = NonNull::new(root as *mut u8).unwrap_or_else(NonNull::dangling);
    let mut helpers = unsafe { OriginalCpuHelpers::new(root, &lights, symbols, lanes) }
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let sorted=worklists::gather_and_sort(&mut borrow,&mut sources,&mut helpers)
        .map_err(|e|anyhow::anyhow!("bank={bank} lights={} gate={gate} mode={mode} override={override_mode} gather {e:?}",indices.len()))?;
    let history = LightHistory::new();
    let batch = worklists::prepare_batch(sorted, &history, vec![])
        .map_err(|e| anyhow::anyhow!("numeric light records: {e:?}"))?;
    // The first pass has no previously submitted history. Keep it pending
    // through consumer preflight. Dropping the attempt must never advance it.
    sv_core::startup_guard_log::log_now(&format!(
        "MV-08 camera={active:#x} bank={bank} source={} sorted={} proxies={:?} bins={} max={:?}",
        indices.len(),
        batch.numeric.len(),
        batch.proxies.each_ref().map(Vec::len),
        batch.depth_bins_and_footer.len(),
        f32::from_bits(batch.max_depth_bits)
    ));
    let mut pending = std::collections::BTreeSet::new();
    for r in &batch.resources {
        for resource in [&r.texture0, &r.texture1, &r.resource2]
            .into_iter()
            .flatten()
        {
            match &resource.native {
                CpuSource::Sampled(access) => access.validate(frame)?,
                CpuSource::PendingAcceleration => {
                    let provenance = resource
                        .resource2
                        .context("missing acceleration provenance")?;
                    pending.insert((provenance.scene_identity, resource.engine_object));
                }
            }
        }
    }
    history.abort(batch.history);
    ensure!(
        pending.is_empty(),
        "light acceleration slots awaiting native scene leases {pending:x?}"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn scene_slots_follow_the_published_table_and_keep_missing_entries() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0xbe779f8), 0x30000)?;
        m.put_u64(0x30008, 0x40000)?;
        m.put_u32(0x3010c, 4)?;
        m.put_u64(0x40000, 0x50000)?;
        m.put_u64(0x40018, 0x60000)?;
        m.put_u32(m.g(0xbe779f0), 1)?;
        m.put_u32(m.g(0xbe77814), 1)?;
        m.put_u64(m.g(0xbe77818), 0x1234)?;
        m.put_u32(m.g(0xe6b6fec), 1)?;
        let frame = FrameIdentity {
            view: 0,
            selected_scene_row: 1,
            publication: 2,
        };
        let mut sources = Sources {
            m: &m,
            image: 0,
            frame,
            mode: 1,
        };
        let scene = sources.resource2_snapshot().unwrap();
        assert_eq!(scene.scheduler_buffer_indices, [0, 1]);
        assert_eq!(scene.override_rows[0].active, [0, 1]);
        assert_eq!(scene.override_rows[0].light_key, 0x1234);
        assert!(scene.slots[1].is_none());
        let last = scene.slots[3].as_ref().unwrap();
        assert_eq!(last.engine_object, 0x60000);
        assert_eq!(last.resource2.unwrap().scene_identity, 0x30000);
        assert!(matches!(last.native, CpuSource::PendingAcceleration));
        Ok(())
    }

    #[test]
    fn buffered_indices_preserve_order_and_duplicates() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0xb536d20) + 4, 3)?;
        m.write(m.g(0xb536720) + 768, &[5, 0, 2, 0, 5, 0])?;
        assert!(selected_indices(&m, 0)?.is_empty());
        assert_eq!(selected_indices(&m, 1)?, [5, 2, 5]);
        Ok(())
    }

    #[test]
    fn camera_axis_uses_bitwise_sign_and_preserves_origin() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(0x10000 - 0x20, 0x30000)?;
        m.put_u32(m.g(0x9c7be20), 0x80000000)?;
        m.put_u32(0x300e4, 0xffc01234)?;
        m.put_f32(0x300f8, -2.5)?;
        let (_, c) = camera(&m, 0x10000)?;
        assert_eq!(c.axis[0].to_bits(), 0x80000000);
        assert_eq!(c.axis[1].to_bits(), 0x7fc01234);
        assert_eq!(c.origin[2], -2.5);
        Ok(())
    }
}
