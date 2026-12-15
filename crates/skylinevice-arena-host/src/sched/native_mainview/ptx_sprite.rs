//! First emitter walk, 00B7DE20. Resolve each sprite or trail before the
//! recorder sees any access declarations. The later viewport walk is separate.
use super::{
    ptx_sprite_dispatch::{self as dispatch, Launch},
    ptx_sprite_frame, ptx_sprite_view, ptx_tint, water_ocean_resources,
    water_patch_record as patch,
};
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_deferred_tiled_vk::{Resource, TiledPipeline},
    startup_output::startup_ptx_prerender::startup_ptx_mask::{Groups, groups},
    startup_prim_rawview as raw,
    startup_reader_chokes::{self as chokes, Lease, NativeBinding},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{collections::BTreeMap, sync::Arc};
use sv_shader::{Lowered, ResourcePath as Path};

pub(super) fn field(m: &dyn TitleMemory, base: usize, at: usize) -> Result<usize> {
    ensure!(base != 0, "null root for +{at:x}");
    let p = base.checked_add(at).context("sprite address overflow")?;
    p.checked_add(7).context("sprite pointer overflow")?;
    let value = m.u64_at(p)? as usize;
    ensure!(value != 0, "null {base:x}+{at:x}");
    Ok(value)
}

pub(super) fn buffer(image: usize, record: usize) -> Result<NativeBinding> {
    ensure!(record != 0, "absent sprite view");
    if let Some(v) = raw::acquire(image, record)? {
        return Ok(NativeBinding::Buffer {
            owner: "particle sprite",
            buffer: v.buffer,
            offset: v.offset,
            range: v.range,
            shader_offset: v.shader_offset,
            element_stride: Some(v.shape.class.element_stride()),
            format: None,
            lease: v,
        });
    }
    chokes::resolve_binding(image, record)?
        .with_context(|| format!("no native buffer for {record:x}"))
}

pub(super) fn alias(m: &dyn TitleMemory, image: usize, cell: u32) -> Result<NativeBinding> {
    let record = m.global_ptr(cell)?;
    let v = raw::acquire(image, record)?
        .with_context(|| format!("alias {cell:x} record {record:x}"))?;
    ensure!(
        v.root == m.global_ptr(cell - 8)?,
        "stale sprite alias {cell:x}"
    );
    Ok(NativeBinding::Buffer {
        owner: "particle alias",
        buffer: v.buffer,
        offset: v.offset,
        range: v.range,
        shader_offset: v.shader_offset,
        element_stride: Some(v.shape.class.element_stride()),
        format: None,
        lease: v,
    })
}

pub(super) fn constant(at: u32) -> Path {
    Path {
        user_sgpr: 2,
        chain: vec![(at, false)],
        byte: 0,
        dynamic: false,
    }
}

// 00B7DFFF and 08211527 both select one densely ranked component.
pub(super) fn component(m: &dyn TitleMemory, definition: usize) -> Result<usize> {
    let flags = m.u32_at(definition.checked_add(0x180).context("component flags")?)?;
    let bits = flags & 0x38000000;
    let component = if bits.count_ones() == 1 {
        let rank = (flags & (bits - 1)).count_ones();
        let data = field(m, definition, 0x188)?;
        m.u64_at(
            data.checked_add(rank as usize * 8)
                .context("component overflow")?,
        )? as usize
    } else {
        0
    };
    Ok(component)
}

// 00B7DFFF..E02D and 00B7E4D1. Only the original CPU calculation
// receives title pointers. The result is owned before the scratch is reused.
pub(crate) fn build_row(
    _phase: usize,
    m: &dyn TitleMemory,
    tls: usize,
    system: usize,
    emitter: usize,
    definition: usize,
    build: crate::startup_output::startup_ptx_prerender::ParticleRow,
) -> Result<[u8; 0x180]> {
    let component = component(m, definition)?;
    // 00B7E4D1 subtracts the carry only for kind zero.
    let kind = m.u8_at(definition.checked_add(0x411).context("particle kind")?)?;
    let selector = m.u8_at(m.global(if kind == 0 { 0x0cdc6a81 } else { 0x0cdc6a82 }))?;
    let camera = m.global(0x0cdc6b40); // 082104D3 activates the job camera
    let mut row = [0; 0x180];
    // SAFETY: installer supplied the pinned SysV CPU entry for this image.
    // The title job owns the resolved pair and TLS until this call returns.
    unsafe {
        build(
            row.as_mut_ptr(),
            system,
            emitter,
            tls,
            component,
            usize::from(selector),
            camera,
        )
    };
    Ok(row)
}

fn picker(image: usize) -> Result<NativeBinding> {
    let root = crate::sched::startup_row180_ph_g4::c17_table_root(image)?
        .context("missing C17 color table")?;
    ensure!(root.size == 8964 * 4, "color table size {}", root.size);
    Ok(NativeBinding::Buffer {
        owner: "sprite color table",
        buffer: root.handle(),
        offset: 0,
        range: root.size,
        element_stride: Some(4),
        shader_offset: 0,
        format: None,
        lease: root,
    })
}

pub(super) fn launch(m: &dyn TitleMemory, image: usize, g: Groups) -> Result<Launch> {
    match g {
        Groups::Direct(x) => Ok(Launch::Direct(x)),
        Groups::Indirect(offset) => {
            let v = raw::acquire(image, m.global_ptr(0x0cdc6a48)?)?
                .context("missing CS1124 arguments")?;
            ensure!(
                v.root == m.global_ptr(0x0cdc6a40)? && v.range == 16384 && v.shader_offset == 0,
                "CS1124 argument window changed"
            );
            let (root, usage) = crate::startup_prim_grid_roots::dedicated_root(image, v.root)
                .context("CS1124 argument allocation")?;
            ensure!(
                root.generation == v.backing_generation && root.buffer == v.buffer,
                "stale CS1124 argument generation"
            );
            Ok(Launch::Indirect(
                crate::startup_reader_draws::BufferSlice {
                    buffer: v.buffer,
                    offset: v.offset,
                    range: v.range,
                    lease: v,
                },
                usage,
                u64::from(offset),
            ))
        }
    }
}

#[derive(Default)]
pub(super) struct Inputs {
    pub(super) resources: BTreeMap<String, (Resource, Lease, u32)>,
    pub(super) endpoints: Vec<(NativeBinding, bool)>,
    pub(super) errors: Vec<String>,
}

impl Inputs {
    pub(super) fn add(&mut self, path: Path, value: Result<(Resource, Lease, u32)>) {
        match value {
            Ok(v) => {
                self.resources.insert(path.key(), v);
            }
            Err(e) => self.errors.push(format!("{} {e:#}", path.key())),
        }
    }

    pub(super) fn cpu(&mut self, path: Path, bytes: Result<&[u8]>) {
        self.add(
            path,
            bytes
                .and_then(water_ocean_resources::constants)
                .map(|(r, l)| (r, l, 0)),
        )
    }

    pub(super) fn native(&mut self, path: Path, b: Result<NativeBinding>, write: bool) {
        let result = b.and_then(|n| {
            let (r, l, stride) = match &n {
                NativeBinding::Buffer {
                    format: Some(vk::Format::R8_UINT),
                    element_stride: Some(1),
                    shader_offset: 0,
                    ..
                } if path == Path::user(0, 0x17b0) => {
                    let view = crate::startup_texel_views::provide(
                        &n,
                        vk::DescriptorType::STORAGE_TEXEL_BUFFER,
                    )?;
                    (
                        Resource::Texel {
                            view: view.view,
                            format: vk::Format::R8_UINT,
                            comp: sv_shader::Comp::Uint,
                            components: 1,
                            storage: true,
                        },
                        view.lease,
                        1,
                    )
                }
                NativeBinding::Buffer { element_stride, .. } if path != Path::user(0, 0x17b0) => {
                    let (r, l) = patch::buffer(n.clone(), 1, false)?;
                    (r, l, element_stride.unwrap_or(0))
                }
                NativeBinding::Image { .. } if path == Path::user(2, 0x60) => {
                    let (r, l, _) = patch::sampled(
                        &n,
                        matches!(
                            &n,
                            NativeBinding::Image {
                                format: vk::Format::R16G16B16A16_SFLOAT,
                                ..
                            }
                        )
                        .then_some(vk::Format::R16G16B16A16_SFLOAT),
                    )?;
                    (r, l, 0)
                }
                _ => bail!("wrong sprite resource {n:?}"),
            };
            self.endpoints.push((n, write));
            Ok((r, l, stride))
        });
        self.add(path, result)
    }
}

pub(crate) struct Sprite<'a> {
    pub m: &'a dyn TitleMemory,
    pub image: usize,
    pub tls: usize,
    pub phase: usize,
    pub code: &'a Lowered,
    pub pipeline: &'a Arc<TiledPipeline>,
    pub table: &'a (Resource, Lease, u32),
}

impl Sprite<'_> {
    pub(crate) fn record(
        &self,
        emitter: usize,
        definition: usize,
        constants: Result<&[u8; 0x180]>,
    ) -> Result<()> {
        let Self {
            m,
            image,
            tls,
            phase,
            code,
            pipeline,
            table,
        } = *self;
        // CS1126 lacks the texture at +60h and bank UAV at +80h.
        // Its four writable slots and all five constants move down 30h.
        let delta = match code.key.ordinal {
            1125 => 0,
            1126 => 0x30,
            ordinal => bail!("unexpected first-walk emitter CS{ordinal}"),
        };
        let trail = code.key.ordinal == 1126;
        let indirect = m.u32_at(emitter.checked_add(0x370).context("sprite state")?)? != 0;
        let Some(g) = groups(m, emitter, indirect, false)? else {
            // The producer binds before it tests groups. Its CPU work must
            // still be accounted for even when there is no dispatch.
            constants?;
            return Ok(());
        };
        let mut inputs = Inputs::default();
        let launch = launch(m, image, g);
        if let Err(e) = &launch {
            inputs.errors.push(format!("launch {e:#}"));
        }
        for (path, row) in ptx_sprite_frame::rows(m, phase, tls) {
            let path = if trail && path == constant(0xd8) {
                constant(0xa8)
            } else {
                path
            };
            inputs.cpu(path, row.as_deref().map_err(|e| anyhow::anyhow!("{e:#}")));
        }
        for (at, b) in [
            (0, alias(m, image, 0x0cdc6a78)),
            (16, alias(m, image, 0x0e77bb88)),
        ] {
            inputs.native(Path::user(2, at), b, false)
        }
        // 01360318..52 publishes F4BEF167 from the manager's CPU lane.
        // All emitters share the job's upload and retain its lease.
        inputs.add(Path::user(2, 0x20), Ok(table.clone()));
        inputs.native(Path::user(0, 0x2c0), picker(image), false);
        inputs.native(
            Path::user(0, 0x17b0),
            super::water_row_temporal::current_storage(m)
                .and_then(|token| super::depth_processing::storage(image, token)),
            true,
        );
        if !trail {
            let bank = if indirect { 0x0cdc6940 } else { 0x0cdc6910 };
            inputs.native(
                Path::user(2, 0x60),
                field(m, definition, 0x388)
                    .and_then(|texture| ptx_tint::texture_view(m, image, texture)),
                false,
            );
            inputs.native(
                Path::user(2, 0x80),
                (|| {
                    let view = raw::acquire(image, m.global_ptr(bank + 0x78)?)?
                        .context("missing particle bank alias")?;
                    ensure!(
                        view.root == m.global_ptr(bank + 0x60)?
                            && view.shape.class.element_stride() == 8
                            && view.shape.offset == 0,
                        "particle bank alias changed"
                    );
                    Ok(NativeBinding::Buffer {
                        owner: "sprite output bank",
                        buffer: view.buffer,
                        offset: view.offset,
                        range: view.range,
                        element_stride: Some(8),
                        shader_offset: view.shader_offset,
                        format: None,
                        lease: view,
                    })
                })(),
                true,
            );
        }
        for (at, cell) in [(0x90, 0x0cdc6a28), (0xb0, 0x0cdc69f8), (0xc0, 0x0cdc6a38)] {
            inputs.native(Path::user(2, at - delta), alias(m, image, cell), true)
        }
        inputs.native(
            Path::user(2, 0xa0 - delta),
            (|| {
                // 00B819EF..19FD selects the trail output only for kind 2.
                // Other nonzero kinds also select CS1126 but skip this bind.
                if trail {
                    let kind = m.u8_at(definition.checked_add(0x411).context("trail kind")?)?;
                    ensure!(
                        kind == 2,
                        "CS1126 has no proven 5F140B9B output for definition kind {kind}"
                    );
                }
                let method = field(m, field(m, emitter, 0)?, 0x58)?;
                if method == m.global(0x08d22400) {
                    let ring = field(m, m.global_ptr(0x0e7996f8)?, 0x29550)?;
                    let index = super::water_inputs::rotation_index(m, tls, ring, false)?;
                    return buffer(image, field(m, ring, 0x40 + index * 8)?);
                }
                ensure!(
                    method == m.global(0x08d23070),
                    "alternate emitter method {method:x}"
                );
                buffer(image, m.global_ptr(0x0e774b20)?)
            })(),
            true,
        );
        let lane = m.u8_at(
            m.global_ptr(0x0e791228)?
                .checked_add(1)
                .context("sprite lane")?,
        )?;
        // 00B85938 stores the lane pointer directly in a 2Eh-block
        // descriptor. 00B85895 instead binds an existing descriptor.
        // Both CS1125 and CS1126 read through +2CFh and +17h respectively.
        let lane_bytes = (|| -> Result<_> {
            let ptr = field(m, emitter, 0x2d0 + usize::from(lane) * 128)?;
            let mut bytes = [0; 0x2d0];
            m.read_gpu_input(ptr, &mut bytes)?;
            Ok(bytes)
        })();
        inputs.cpu(
            constant(0xe0 - delta),
            lane_bytes
                .as_ref()
                .map(|b| &b[..])
                .map_err(|e| anyhow::anyhow!("{e:#}")),
        );
        let def_bytes = field(m, definition, 0x390).and_then(|v| patch::address_prefix::<24>(m, v));
        inputs.cpu(
            constant(0xe8 - delta),
            def_bytes
                .as_ref()
                .map(|b| &b[..])
                .map_err(|e| anyhow::anyhow!("{e:#}")),
        );
        match constants {
            Ok(base) => {
                let view = ptx_sprite_view::view_row(m, definition, base, 0);
                inputs.cpu(constant(0xd0 - delta), Ok(base));
                inputs.cpu(
                    constant(0xf0 - delta),
                    view.as_ref()
                        .map(|v| &v[..])
                        .map_err(|e| anyhow::anyhow!("{e:#}")),
                );
            }
            Err(e) => inputs.errors.push(format!("C8D4D241/5DA02933 {e:#}")),
        }
        ensure!(
            inputs.errors.is_empty(),
            "CS{} {} of {} bound, missing {:?}",
            code.key.ordinal,
            inputs.resources.len(),
            if trail { 18 } else { 20 },
            inputs.errors
        );
        dispatch::record(
            image,
            code,
            pipeline,
            inputs.resources,
            &inputs.endpoints,
            launch?,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::{FakeMemory, tls};

    unsafe extern "sysv64" fn capture_selector(
        row: *mut u8,
        _: usize,
        _: usize,
        _: usize,
        _: usize,
        selector: usize,
        _: usize,
    ) {
        // SAFETY: build_row supplies the writable 180h-byte CPU scratch.
        unsafe { row.write(selector as u8) }
    }

    #[test]
    fn emitter_constants_use_the_selected_pass_byte() -> Result<()> {
        let mut m = FakeMemory::default();
        let definition = 0x20000;
        let tls_base = 0x50000;
        m.put_u8(tls_base - tls::LANE, 0)?;
        m.put_u32(definition + 0x180, 0)?;
        m.put_u8(m.g(0x0cdc6a81), 13)?;
        m.put_u8(m.g(0x0cdc6a82), 41)?;
        // 00B7E4D1 selects by zero versus nonzero. The write-view
        // publication separately checks for kind two at 00B819EF.
        for (kind, expected) in [(0, 13), (1, 41), (2, 41)] {
            m.put_u8(definition + 0x411, kind)?;
            let row = build_row(
                0x60000,
                &m,
                tls_base,
                0x30000,
                0x40000,
                definition,
                capture_selector,
            )?;
            assert_eq!(row[0], expected);
        }
        Ok(())
    }
}
