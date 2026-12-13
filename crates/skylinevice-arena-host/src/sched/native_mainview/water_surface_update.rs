//! CS1432 at 0615C89D. Prepare the real descriptors independently of the
//! producer barriers. The two grid buffers are device-written ring entries.
use super::{
    water_ocean_resources::{Step, constants},
    water_surface_bind::Input,
    water_surface_constants, water_surface_images,
    water_surface_wave::Wave,
};
use crate::native_geometry::title_mem::TitleMemory;
use crate::startup_deferred_tiled_vk::{Binding, Resource, StageBindings};
use crate::startup_prim_rawview::resolve_root;
use crate::startup_reader_chokes::Lease;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;

pub(super) struct Update {
    pub(super) step: Step,
    pub(super) generations: [u64; 2],
}

// 025D36A5 and 025D36D5 allocate the two independent rings. The shells
// select roots at +0 and writable views at +40 for the same rotation.
fn grid(cell: u32) -> Result<(usize, u64)> {
    match cell {
        0x0B17_7648 => Ok((0, 0x400 * 16)),
        0x0B17_7644 => Ok((1, 0x8000 * 4)),
        _ => bail!("unknown surface grid cell {cell:#x}"),
    }
}

fn push_words(layout: &sv_shader::PushLayout, inputs: &[Input]) -> Result<[u32; 5]> {
    let mut words = [0; 5];
    let mut seen = [false; 3];
    ensure!(
        layout.dwords == 5
            && layout.fields.len() == 4
            && layout
                .fields
                .iter()
                .any(|f| f.name == "user" && f.at == 0 && f.dwords == 2),
        "CS1432 push {layout:?}"
    );
    // Single compute stage. surface_bind validates local descriptor indices
    // against reflection order. The descriptor table itself is fully lowered.
    for field in layout.fields.iter().filter(|f| f.name != "user") {
        let local = field
            .name
            .strip_prefix("buffer_stride_")
            .and_then(|n| n.parse::<usize>().ok())
            .context("CS1432 stride index")?;
        let (owner, stride) = match inputs.get(local) {
            Some(Input::Buffer(0x0B17_7640)) => (0, 0x70),
            Some(Input::Buffer(0x0B17_7648)) => (1, 16),
            Some(Input::Buffer(0x0B17_7644)) => (2, 4),
            other => bail!("CS1432 stride {local} has no owner {other:?}"),
        };
        let at = field.at as usize;
        ensure!(
            field.dwords == 1 && (2..5).contains(&at) && words[at] == 0 && !seen[owner],
            "CS1432 conflicting stride {field:?}"
        );
        seen[owner] = true;
        words[at] = stride;
    }
    ensure!(seen == [true; 3], "CS1432 incomplete strides");
    Ok(words)
}

fn empty_disturbance() -> Result<Vec<u8>> {
    use sv_prim::startup_ctx_inline_buffer::{InlineBuffer, InlineFormat, snapshot_cpu};
    let source = InlineBuffer {
        ptr: 0,
        bytes: 0,
        stride: 0x70,
        format: InlineFormat::Structured,
    };
    // SAFETY: the owner implements zero-record bounds semantics without
    // reading a guest address. Reject any attempt to read CPU memory.
    let (_, bytes) = unsafe { snapshot_cpu(&source, &|_, _| false) }?;
    Ok(bytes)
}

fn disturbance(bytes: Option<&[u8]>) -> Result<(Resource, Lease)> {
    // 0135E54C binds the packed array at scene+B1A0, ending before +271A0.
    // The source lane count alone never proves that packing has occurred.
    let bytes = bytes.context("0135E4B0 packed disturbance publication pending")?;
    if bytes.is_empty() {
        return constants(&empty_disturbance()?);
    }
    ensure!(
        bytes.len() <= 0x1c000 && bytes.len() % 0x70 == 0,
        "invalid packed disturbance range {}",
        bytes.len()
    );
    constants(bytes)
}

pub(super) fn prepare(
    m: &dyn TitleMemory,
    image: usize,
    scene: usize,
    w: &Wave,
    packed: Option<&[u8]>,
) -> Result<Update> {
    let extent = vk::Extent2D {
        width: m.u32_at(scene.checked_add(0x2d1cc).context("wave width overflow")?)?,
        height: m.u32_at(scene.checked_add(0x2d1d0).context("wave height overflow")?)?,
    };
    ensure!(
        extent.width > 0
            && extent.height > 0
            && w.groups[2] == 1
            && w.groups[0].checked_mul(16) == Some(extent.width)
            && w.groups[1].checked_mul(16) == Some(extent.height),
        "CS1432 groups do not cover {extent:?}"
    );
    let bank = crate::startup_row181_rest::water_programs(image)?;
    let program = bank.surface(41)?;
    let pipeline = &program.pipeline;
    let push = push_words(pipeline.push_layout(0), &program.inputs)?;
    let descriptors = pipeline.descriptors(0);
    ensure!(
        descriptors.len() == 11 && program.inputs.len() == 11,
        "CS1432 descriptor count changed"
    );
    let mut generations = [0; 2];
    let mut accesses = Vec::new();
    let mut bindings = Vec::new();
    let mut errors = Vec::new();
    for (d, &input) in descriptors.iter().zip(program.inputs.iter()) {
        if input == Input::StaticSampler {
            continue;
        }
        let result = (|| -> Result<(Resource, Lease)> {
            match input {
                Input::WaveConstants => constants(&water_surface_constants::wave(m, scene)?),
                Input::SimConstants => {
                    constants(&water_surface_constants::simulation(m, scene, false)?)
                }
                Input::Buffer(0x0B17_7640) => disturbance(packed),
                Input::Buffer(cell) => {
                    let (i, range) = grid(cell)?;
                    let key = w.buffers[i];
                    ensure!(key != 0, "missing grid root");
                    let root = resolve_root(image, key)?
                        .with_context(|| format!("unowned grid root {key:#x}"))?;
                    ensure!(
                        root.size == range && root.base.checked_add(range).is_some(),
                        "grid root {key:#x} range {} expected {range}",
                        root.size
                    );
                    generations[i] = root.generation;
                    Ok((
                        Resource::Buffer(
                            vk::DescriptorBufferInfo::default()
                                .buffer(root.buffer)
                                .offset(root.base)
                                .range(range),
                        ),
                        root.lease,
                    ))
                }
                Input::Sampled(_) | Input::Storage(_) => {
                    let (resource, lease, access) =
                        water_surface_images::resolve(m, image, w, extent, input)?;
                    accesses.push(access);
                    Ok((resource, lease))
                }
                Input::StaticSampler => unreachable!(),
            }
        })();
        match result {
            Ok((resource, lease)) => bindings.push(Binding {
                binding: d.binding,
                source: d.source.clone(),
                resource,
                lease,
            }),
            Err(e) => errors.push(e.context(format!("binding {} {input:x?}", d.binding))),
        }
    }
    if !errors.is_empty() {
        let first = errors.remove(0);
        let resolved: Vec<_> = bindings.iter().map(|b| b.binding).collect();
        return Err(first.context(format!("CS1432 resolved {resolved:?} grid generations {generations:?}, additional failures {errors:?}")));
    }
    ensure!(
        !accesses
            .iter()
            .any(|a| a.storage && accesses.iter().any(|b| !b.storage && a.image == b.image)),
        "surface update output overlaps a sampled input"
    );
    let bindings = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &push,
    }])?;
    Ok(Update {
        step: Step {
            variation: 41,
            bindings,
            groups: w.groups,
            accesses,
        },
        generations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn push_uses_semantic_stride_even_when_descriptor_order_changes() -> Result<()> {
        let field = |name: &str, at, dwords| sv_shader::PushField {
            name: name.into(),
            at,
            dwords,
        };
        let mut layout = sv_shader::PushLayout {
            dwords: 5,
            fields: vec![
                field("user", 0, 2),
                field("buffer_stride_1", 4, 1),
                field("buffer_stride_0", 2, 1),
                field("buffer_stride_2", 3, 1),
            ],
        };
        let inputs = [
            Input::Buffer(0x0B17_7644),
            Input::Buffer(0x0B17_7648),
            Input::Buffer(0x0B17_7640),
        ];
        assert_eq!(push_words(&layout, &inputs)?, [0, 0, 4, 0x70, 16]);
        layout.fields[1].at = 2;
        assert!(push_words(&layout, &inputs).is_err());
        layout.fields[1] = field("buffer_stride_0", 4, 1);
        assert!(push_words(&layout, &inputs).is_err());
        Ok(())
    }

    #[test]
    fn update_grid_rings_keep_distinct_ranges() -> Result<()> {
        assert_eq!(grid(0x0B17_7648)?, (0, 16384));
        assert_eq!(grid(0x0B17_7644)?, (1, 131072));
        assert!(grid(0x0B17_7640).is_err());
        Ok(())
    }

    #[test]
    fn packed_stream_rejects_pending_partial_and_overlapping_ranges() {
        assert!(disturbance(None).is_err());
        assert_eq!(empty_disturbance().unwrap(), vec![0; 0x70]);
        assert!(disturbance(Some(&[0; 0x71])).is_err());
        assert!(disturbance(Some(&vec![0; 0x1c070])).is_err());
    }
}
