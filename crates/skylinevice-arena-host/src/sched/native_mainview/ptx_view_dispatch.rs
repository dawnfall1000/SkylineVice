//! Job 82 second emitter walk, 08211933..08211A6E. Each enabled viewport
//! selects its own CD73A168 output before consuming the CS1124 launch slot.
use super::{
    depth_processing_access,
    ptx_sprite_dispatch::{Launch, check_arguments},
    services,
};
use crate::{
    startup_deferred_tiled_vk::{Binding, Resource, StageBindings, TiledPipeline},
    startup_reader_chokes::{Lease, NativeBinding},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{collections::BTreeMap, sync::Arc};
use sv_shader::{BindingDetail, DescKind, Descriptor, Lowered, PushLayout, Stage};

// CS1127..1129 permute Vulkan binding indices. Use USER[0] table order
// for access validation and Vulkan binding order only for shader strides.
const CPU_TABLE: usize = 1;
const OUTPUT: usize = 3;
const NATIVE: [usize; 3] = [0, 2, OUTPUT];
type Window = vk::DescriptorBufferInfo;

fn slot(d: &Descriptor, stride: u32) -> Result<usize> {
    let path = &d.source;
    let i = match (path.chain.as_slice(), path.byte) {
        ([], at @ (0 | 0x10 | 0x20 | 0x30)) => at / 16,
        ([(at @ (0x40 | 0x48 | 0x50 | 0x58), false)], 0) => 4 + (*at - 0x40) / 8,
        _ => bail!("unexpected viewport path {path:?}"),
    } as usize;
    ensure!(
        path.user_sgpr == 0
            && !path.dynamic
            && d.set == 0
            && d.kind == DescKind::StorageBuffer
            && d.detail == BindingDetail::Single
            && d.writable == (i == OUTPUT),
        "invalid particle viewport descriptor {d:?}"
    );
    // 01360326..01360347 binds F4BEF167 from manager+29508h.
    // This CPU upload is independent of the CD73A168 output.
    ensure!(
        i != CPU_TABLE || stride == 128,
        "viewport F4BEF167 table stride {stride}, expected 128"
    );
    Ok(i)
}

fn validate_access(windows: &[Window; 8], endpoints: &[(NativeBinding, bool)]) -> Result<()> {
    // Prepared bindings retain the four constant uploads and the CPU table.
    // Only the two native reads and the viewport output need tracked access.
    let mut matched = [false; NATIVE.len()];
    for (n, write) in endpoints {
        let NativeBinding::Buffer {
            buffer,
            offset,
            range,
            shader_offset: 0,
            ..
        } = n
        else {
            bail!("invalid particle viewport endpoint {n:?}");
        };
        let index = NATIVE
            .into_iter()
            .enumerate()
            .position(|(index, i)| {
                let b = windows[i];
                !matched[index]
                    && *write == (i == OUTPUT)
                    && b.buffer == *buffer
                    && b.offset == *offset
                    && b.range == *range
            })
            .with_context(|| format!("unbound particle viewport endpoint {n:?}"))?;
        matched[index] = true;
    }
    ensure!(
        matched == [true; NATIVE.len()],
        "missing viewport accesses {matched:?}"
    );
    for b in windows {
        ensure!(
            b.buffer != vk::Buffer::null()
                && b.range != 0
                && b.range != vk::WHOLE_SIZE
                && b.offset.checked_add(b.range).is_some(),
            "invalid viewport buffer {b:?}"
        );
    }
    let out = windows[OUTPUT];
    for (i, b) in windows.iter().enumerate() {
        ensure!(
            i == OUTPUT
                || b.buffer != out.buffer
                || b.offset + b.range <= out.offset
                || out.offset + out.range <= b.offset,
            "viewport output {out:?} overlaps input {i} {b:?}"
        );
    }
    Ok(())
}

fn push_words(layout: &PushLayout, strides: &BTreeMap<u32, u32>) -> Result<Vec<u32>> {
    let mut push = vec![0; layout.dwords as usize];
    let mut used = vec![false; push.len()];
    for f in &layout.fields {
        let at = f.at as usize;
        let end = at
            .checked_add(f.dwords as usize)
            .context("viewport scalar overflow")?;
        let slots = used
            .get_mut(at..end)
            .context("viewport scalar out of bounds")?;
        ensure!(!slots.contains(&true), "overlapping viewport scalar {f:?}");
        slots.fill(true);
        if f.name == "user" {
            // Both pointer words are replaced by native descriptors.
            continue;
        }
        push[at] = f
            .name
            .strip_prefix("buffer_stride_")
            .and_then(|v| v.parse::<u32>().ok())
            .and_then(|i| strides.get(&i).copied())
            .filter(|&s| s != 0 && f.dwords == 1)
            .with_context(|| format!("unresolved viewport scalar {f:?}"))?;
    }
    Ok(push)
}

pub(super) fn record(
    image: usize,
    code: &Lowered,
    pipeline: &Arc<TiledPipeline>,
    mut resources: BTreeMap<String, (Resource, Lease, u32)>,
    endpoints: &[(NativeBinding, bool)],
    launch: Launch,
) -> Result<()> {
    let ordinal = code.key.ordinal;
    ensure!(
        code.stage == Stage::Compute
            && code.key.family == 5
            && matches!(ordinal, 1127..=1129)
            && code.descriptors.len() == 8
            && resources.len() == 8,
        "invalid viewport CS{ordinal} with {} descriptors and {} resources",
        code.descriptors.len(),
        resources.len()
    );
    let key = crate::startup_output::active_frame_generation()?;
    let mut bindings = Vec::with_capacity(8);
    let mut windows = [Window::default(); 8];
    let mut strides = BTreeMap::new();
    for d in &code.descriptors {
        let name = d.source.key();
        let (resource, lease, stride) = resources
            .remove(&name)
            .with_context(|| format!("CS{ordinal} missing or repeated binding {name}"))?;
        let Resource::Buffer(window) = resource else {
            bail!("CS{ordinal} expected buffer at {name}")
        };
        windows[slot(d, stride)?] = window;
        ensure!(
            strides.insert(d.binding, stride).is_none(),
            "CS{ordinal} duplicate binding {}",
            d.binding
        );
        bindings.push(Binding {
            binding: d.binding,
            source: d.source.clone(),
            resource,
            lease,
        });
    }
    validate_access(&windows, endpoints)?;
    if let Launch::Indirect(args, _, offset) = &launch {
        check_arguments(*offset, args.offset, args.range, endpoints, args.buffer)?;
    }
    let push = push_words(&code.push, &strides)?;
    let prepared = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &push,
    }])?;
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key == Some(key),
            "CS{ordinal} viewport generation changed"
        );
        match &launch {
            Launch::Direct(x) => prepared.validate_dispatch(rec, [*x, 1, 1])?,
            Launch::Indirect(args, usage, offset) => {
                prepared.validate_indirect(rec, args, *usage, *offset)?
            }
        }
        (rec.retain)(prepared.clone())?;
        depth_processing_access::prepare(rec, image, endpoints)
            .with_context(|| format!("CS{ordinal} viewport access"))?;
        // SAFETY: job 82 owns the active primary outside rendering. Bindings
        // retain all eight views. dispatch_indirect retains and barriers the
        // selected argument slice before the device reads its three words.
        unsafe {
            match &launch {
                Launch::Direct(x) => prepared.dispatch(rec, [*x, 1, 1])?,
                Launch::Indirect(args, usage, offset) => {
                    prepared.dispatch_indirect(rec, args.clone(), *usage, *offset)?
                }
            }
        }
        depth_processing_access::finish(rec);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use sv_shader::{PushField, ResourcePath};

    #[test]
    fn viewport_roles_follow_paths_across_binding_permutations() {
        for order in [
            [4, 0, 5, 2, 7, 1, 6, 3],
            [4, 0, 2, 5, 7, 1, 6, 3],
            [4, 6, 7, 0, 5, 2, 1, 3],
        ] {
            for (binding, i) in order.into_iter().enumerate() {
                let mut source = ResourcePath::user(0, 0);
                if i < 4 {
                    source.byte = i * 16;
                } else {
                    source.chain.push((0x40 + (i - 4) * 8, false));
                }
                let mut d = Descriptor {
                    set: 0,
                    binding: binding as u32,
                    kind: DescKind::StorageBuffer,
                    source,
                    writable: i == 3,
                    detail: BindingDetail::Single,
                };
                let stride = if i == 1 { 128 } else { 8 };
                assert_eq!(slot(&d, stride).unwrap(), i as usize);
                if i == 1 {
                    assert!(slot(&d, 8).is_err());
                    assert!(slot(&d, 0).is_err());
                }
                d.writable = !d.writable;
                assert!(slot(&d, stride).is_err());
                d.writable = !d.writable;
                d.source.dynamic = true;
                assert!(slot(&d, stride).is_err());
            }
        }
    }

    fn endpoints(w: &[Window; 8]) -> Vec<(NativeBinding, bool)> {
        [3, 2, 0]
            .into_iter()
            .map(|i| {
                (
                    NativeBinding::Buffer {
                        owner: "viewport test",
                        buffer: w[i].buffer,
                        offset: w[i].offset,
                        range: w[i].range,
                        shader_offset: 0,
                        element_stride: Some(8),
                        format: None,
                        lease: Arc::new(()),
                    },
                    i == OUTPUT,
                )
            })
            .collect()
    }

    #[test]
    fn three_native_endpoints_and_no_in_place_updates() {
        let mut w = std::array::from_fn(|i| {
            Window::default()
                .buffer(vk::Buffer::from_raw(1))
                .offset(i as u64 * 128)
                .range(128)
        });
        let e = endpoints(&w);
        assert!(validate_access(&w, &e).is_ok());
        assert!(validate_access(&w, &e[1..]).is_err());
        let mut extra = e.clone();
        let mut cpu = w;
        cpu[0] = w[CPU_TABLE];
        extra.push(endpoints(&cpu).pop().unwrap());
        assert!(validate_access(&w, &extra).is_err());
        w[OUTPUT] = w[CPU_TABLE];
        assert!(validate_access(&w, &e).is_err());
        assert!(validate_access(&w, &endpoints(&w)).is_err());
        w[OUTPUT] = w[CPU_TABLE].range(56);
        assert!(validate_access(&w, &endpoints(&w)).is_err());
        w[OUTPUT] = w[2];
        assert!(validate_access(&w, &endpoints(&w)).is_err());
        w[OUTPUT] = w[6];
        assert!(validate_access(&w, &endpoints(&w)).is_err());
    }

    #[test]
    fn viewport_stride_comes_from_the_lowered_binding() {
        let layout = PushLayout {
            dwords: 3,
            fields: vec![
                PushField {
                    name: "user".into(),
                    at: 0,
                    dwords: 2,
                },
                PushField {
                    name: "buffer_stride_5".into(),
                    at: 2,
                    dwords: 1,
                },
            ],
        };
        let strides = BTreeMap::from([(1, 4), (5, 128)]);
        assert_eq!(push_words(&layout, &strides).unwrap(), [0, 0, 128]);
        assert!(push_words(&layout, &BTreeMap::from([(5, 0)])).is_err());
        assert!(push_words(&layout, &BTreeMap::new()).is_err());
    }
}
