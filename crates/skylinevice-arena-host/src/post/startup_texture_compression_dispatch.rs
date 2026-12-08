//! Native BC1 compression for the external terrain atlas. The engine's job
//! still owns the atlas shell, sampled-source view, mip, and extent override.
use super::{skylinevice_startup_texture_compression_is_native, startup_texture_compression_stage};
use crate::startup_reader_chokes::startup_reader_deferred::{guest_thread_context, record};
use crate::startup_reader_chokes::{self as chokes, ImageRole, ImageUse, NativeBinding};
use crate::startup_row181_rest::terrain_atlas;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::cell::Cell;
use std::sync::{Arc, Mutex};
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim, Options, ResourcePath};

const SHIFT: usize = 0x10000;
static ATLAS: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("TextureCompressionDispatchAtlas0C36BA20")
});
static ATLAS_VIEW_VECTOR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("TextureCompressionDispatchAtlasViewVector0C36BA38")
    });
static WARMUP_SOURCE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("TextureCompressionDispatchWarmupSource0C36B9F0")
    });
/// 0354CEC6 reads the three per-frame sources in the same order as the copy loop.
static FRAME_SOURCES: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("TextureCompressionDispatchFrameSources0C35A0B0") + 0x11940
    });
/// Return address of the per-frame call at ELF 0354CEE6 (`UpdateTerrainVirtualTextureState`).
static FRAME_CALLER: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| {
    (sv_core::sym!("TextureCompressionDispatchFrameCaller0354CEEB")) as u32
});
const STATIC_SAMPLER: [u32; 4] = [146, 16_773_120, 83_886_080, 0];
const CS: vk::ShaderStageFlags = vk::ShaderStageFlags::COMPUTE;
const TYPES: [vk::DescriptorType; 4] = [
    vk::DescriptorType::STORAGE_BUFFER,
    vk::DescriptorType::SAMPLED_IMAGE,
    vk::DescriptorType::STORAGE_IMAGE,
    vk::DescriptorType::SAMPLER,
];
static PIPELINES: Mutex<[Option<Arc<Pipeline>>; 2]> = Mutex::new([None, None]);

#[derive(Clone, Copy)]
struct FrameWrite {
    image: usize,
    ctx: usize,
    frame: u64,
    command: vk::CommandBuffer,
    atlas: vk::Image,
    blocks: [u32; 2],
}

thread_local! {
    // The title issues the compression and every page copy for one source on
    // the same guest thread, before overwriting the atlas for the next source.
    static FRAME_WRITE: Cell<Option<FrameWrite>> = const { Cell::new(None) };
}

pub(crate) fn require_frame_write(
    rec: &chokes::Recording<'_>,
    image: usize,
    ctx: usize,
    atlas: vk::Image,
    end: [u32; 2],
) -> Result<()> {
    ensure!(
        FRAME_WRITE.get().is_some_and(|write| {
            write.image == image
                && write.ctx == ctx
                && write.frame == rec.frame
                && write.command == rec.command
                && write.atlas == atlas
                && end[0] <= write.blocks[0]
                && end[1] <= write.blocks[1]
        }),
        "terrain page copy {end:?} has no covering BC1 write on the current primary"
    );
    Ok(())
}

pub(crate) struct Pipeline {
    pub(crate) device: Device,
    pub(crate) pipeline: vk::Pipeline,
    pub(crate) layout: vk::PipelineLayout,
    pub(crate) descriptors: vk::DescriptorSetLayout,
    sampler: vk::Sampler,
}
impl Drop for Pipeline {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device
                .destroy_descriptor_set_layout(self.descriptors, None);
            self.device.destroy_sampler(self.sampler, None);
        }
    }
}

pub(crate) fn retire_device() -> bool {
    let mut pipelines = PIPELINES.lock().unwrap_or_else(|e| e.into_inner());
    let live = pipelines.iter().any(Option::is_some);
    *pipelines = [None, None];
    live
}

/// One descriptor set per recorded operation; command retirement owns the
/// pool, pipeline and view leases. No mutable descriptor set is reused in flight.
pub(crate) struct Dispatch {
    pub(crate) program: Arc<Pipeline>,
    pub(crate) pool: vk::DescriptorPool,
}
impl Drop for Dispatch {
    fn drop(&mut self) {
        unsafe { self.program.device.destroy_descriptor_pool(self.pool, None) }
    }
}

fn pipeline(image: usize, fast: bool) -> Result<Arc<Pipeline>> {
    if let Some(p) = PIPELINES.lock().ok().context("BC1 cache poisoned")?[usize::from(fast)].clone()
    {
        return Ok(p);
    }
    let (db, id) =
        startup_texture_compression_stage(image, 0, fast)?.context("BC1 stage not in FXDB")?;
    ensure!(
        id.family == 5 && id.ordinal == if fast { 2698 } else { 2697 },
        "unverified BC1 stage {id:?}"
    );
    let stages = crate::startup_effect_readiness::PassStages::Compute(id);
    let input = sv_shader::fxdb::pass_stage_input(&db, &stages, id)?;
    let expected_code = if fast {
        0x1bf8_ab65_d746_57a9
    } else {
        0x68cc_5276_d730_1b02
    };
    ensure!(
        sv_shader::fnv1a64(input.code) == expected_code,
        "BC1 shader fingerprint changed"
    );
    let output_path = ResourcePath::user(0, 0x20);
    let mut reflection = sv_shader::reflect::ReflectOptions::default();
    reflection.comp_hints.insert(output_path.key(), Comp::Uint);
    reflection.storage_formats.insert(
        output_path.key(),
        sv_shader::reflect::StorageImageFormat::Rg32Uint,
    );
    let code = sv_shader::lower_with_reflection(&input, &Options::default(), &reflection)?;
    ensure!(
        code.required_subgroup_size.is_none()
            && code.workgroup == Some([8, 8, 1])
            && code.push.dwords == 2,
        "BC1 workgroup, wave policy or push interface changed"
    );
    let path = |byte| ResourcePath::user(0, byte);
    let mut constants = path(0);
    constants.chain.push((0x60, false));
    let expected = [
        (DescKind::StorageBuffer, constants, false),
        (
            DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: Comp::Float,
            },
            path(0),
            false,
        ),
        (
            DescKind::StorageImage {
                dim: ImageDim::D2,
                arrayed: false,
                comp: Comp::Uint,
            },
            output_path,
            true,
        ),
    ];
    ensure!(
        code.descriptors.len() == 4
            && code.descriptors.iter().enumerate().all(|(i, d)| d.set == 0
                && d.binding == i as u32
                && d.detail == BindingDetail::Single),
        "BC1 descriptor layout changed"
    );
    ensure!(
        code.descriptors[..3]
            .iter()
            .zip(expected)
            .all(|(actual, (kind, source, writable))| actual.kind == kind
                && actual.source == source
                && actual.writable == writable)
            && code.descriptors[3].kind
                == (DescKind::Sampler {
                    static_words: Some(STATIC_SAMPLER)
                }),
        "BC1 reflected descriptor provenance changed: {:?}",
        code.descriptors
    );
    let new = create_pipeline(&code, &TYPES, true)?;
    let mut owner = PIPELINES.lock().ok().context("BC1 cache poisoned")?;
    Ok(owner[usize::from(fast)].get_or_insert(new).clone())
}

pub(crate) fn create_pipeline(
    code: &sv_shader::Lowered,
    types: &[vk::DescriptorType],
    bc1: bool,
) -> Result<Arc<Pipeline>> {
    crate::vk_device::with_startup_device(|instance, physical, device| {
        ensure!(
            !bc1 || unsafe { instance.get_physical_device_features(physical) }
                .shader_storage_image_extended_formats
                == vk::TRUE,
            "BC1 atlas requires typed Rg32ui storage-image support"
        );
        let mut p = Pipeline {
            device: device.clone(),
            pipeline: vk::Pipeline::null(),
            layout: vk::PipelineLayout::null(),
            descriptors: vk::DescriptorSetLayout::null(),
            sampler: vk::Sampler::null(),
        };
        let bindings: Vec<_> = types
            .iter()
            .enumerate()
            .map(|(i, &ty)| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(i as u32)
                    .descriptor_type(ty)
                    .descriptor_count(1)
                    .stage_flags(CS)
            })
            .collect();
        unsafe {
            // Fixed nearest + clamp-to-edge sampler encoded in these two stages.
            if bc1 {
                p.sampler = device.create_sampler(
                    &vk::SamplerCreateInfo::default()
                        .mag_filter(vk::Filter::NEAREST)
                        .min_filter(vk::Filter::NEAREST)
                        .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .max_lod(4095.0 / 256.0),
                    None,
                )?;
            }
            p.descriptors = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            let set_layouts = [p.descriptors];
            let push = [vk::PushConstantRange::default()
                .stage_flags(CS)
                .size(code.push.dwords * 4)];
            p.layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&set_layouts)
                    .push_constant_ranges(&push),
                None,
            )?;
            let module = device.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(&code.spirv),
                None,
            )?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .module(module)
                .name(c"main")
                .stage(CS);
            let result = device.create_compute_pipelines(
                vk::PipelineCache::null(),
                &[vk::ComputePipelineCreateInfo::default()
                    .layout(p.layout)
                    .stage(stage)],
                None,
            );
            device.destroy_shader_module(module, None);
            match result {
                Ok(v) => p.pipeline = v[0],
                Err((partial, e)) => {
                    for pipeline in partial {
                        device.destroy_pipeline(pipeline, None);
                    }
                    return Err(e.into());
                }
            }
        }
        Ok(Arc::new(p))
    })
}

unsafe fn get<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

/// Pixel region a job compresses. `03745D5x` takes the override only when both halves are nonzero
/// (`(_DWORD)a4 != 0 && HIDWORD(a4) != 0`), otherwise the job extent at mip 0; the frame caller clamps each
/// half to `0x528` before the call (`0354CE82..EA9`). Dispatch groups are `ceil(extent / 32)`.
fn compression_region(override_extent: u64, job: [u16; 2]) -> Result<[u32; 2]> {
    let (w, h) = (override_extent as u32, (override_extent >> 32) as u32);
    let region = if w != 0 && h != 0 {
        [w, h]
    } else {
        [u32::from(job[0]), u32::from(job[1])]
    };
    ensure!(
        region[0] <= u32::from(job[0]) && region[1] <= u32::from(job[1]),
        "compression region {region:?} exceeds the job extent {job:?}"
    );
    Ok(region)
}

unsafe fn route(
    image: usize,
    dst: usize,
    src: usize,
    mip: u32,
    override_extent: u64,
    caller: u32,
) -> Result<usize> {
    if !skylinevice_startup_texture_compression_is_native() {
        return Ok(0); // caller replays stock, including the original return word.
    }
    ensure!(image != 0 && dst != 0, "null compression job");
    if caller == (sv_core::sym!("TextureCompressionDispatchStockCompressionReturn02BB757C")) as u32
    {
        // 03745D0C..D1B tests these CPU job fields before touching the
        // source view. An unallocated non-external job returns null even
        // with native texturecompression mounted. Do not apply this to
        // BA20: its null internal final slot is deliberate.
        if unsafe { get::<usize>(dst + 0x18) == 0 && get::<u8>(dst + 0x58) == 0 } {
            return Ok(1);
        }
        anyhow::bail!(
            "material compression job {dst:#x} mip={mip} src={src:#x} override={override_extent:#x} has no native output mapping (selector={}, fast={}, external={})",
            unsafe { get::<u32>(dst + 0x10) },
            unsafe { get::<u8>(dst + 0x59) },
            unsafe { get::<u8>(dst + 0x58) },
        );
    }
    ensure!(src != 0, "null compression source");
    let at = |va| image + SHIFT + va;
    // r53-g5: 0354CEE6 is the per-frame caller in UpdateTerrainVirtualTextureState (three page sources
    // per frame, each followed by the atlas -> BC page copy cut at 0354D139). Same job (BA20), same
    // register convention; the source is the page source's own sampled view, not the warmup root's.
    let frame = caller == *FRAME_CALLER;
    let warmup =
        caller == (sv_core::sym!("TextureCompressionDispatchWarmupCompressionReturn0374553B")) as u32;
    // The only natively owned compression output is the terrain BC1 atlas job.
    ensure!(
        dst == unsafe { get(at(*ATLAS)) },
        "compression job {dst:#x} from caller {caller:08x} (mip={mip} override={override_extent:#x}) has no native output mapping"
    );
    if !frame && !warmup {
        sv_core::startup_guard_log::observe_once("BC1 atlas compression caller", u64::from(caller), || {
            format!("terrain BC1 atlas compression from caller {caller:08x}; admitted (source: any published page or warmup view)")
        });
        let page = (0..3).any(|i| unsafe {
            let shell = get::<usize>(at(*FRAME_SOURCES + i * 8));
            shell != 0 && {
                let backing = get::<usize>(shell + 8);
                backing != 0 && get::<usize>(backing + 0x28) == src
            }
        });
        let warm = unsafe {
            let shell: usize = get(at(*WARMUP_SOURCE));
            shell != 0 && {
                let backing: usize = get(shell + 8);
                backing != 0 && get::<usize>(backing + 0x28) == src
            }
        };
        ensure!(page || warm, "terrain BC1 source {src:#x} is neither a page source nor the warmup view");
    } else if frame {
        ensure!(
            (0..3).any(|i| unsafe {
                let shell = get::<usize>(at(*FRAME_SOURCES + i * 8));
                if shell == 0 {
                    return false;
                }
                let backing = get::<usize>(shell + 8);
                backing != 0 && get::<usize>(backing + 0x28) == src
            }),
            "terrain BC1 source {src:#x} is not a published frame page source"
        );
    } else {
        let source_shell: usize = unsafe { get(at(*WARMUP_SOURCE)) };
        ensure!(
            source_shell != 0,
            "terrain compression source shell not published"
        );
        let source_backing: usize = unsafe { get(source_shell + 8) };
        ensure!(
            source_backing != 0 && unsafe { get::<usize>(source_backing + 0x28) } == src,
            "terrain BC1 source is not the warmup root's sampled view"
        );
    }
    let [width, height]: [u16; 2] = unsafe { get(dst) };
    ensure!(
        unsafe { get::<u8>(dst + 0x58) } == 1
            && unsafe { get::<u32>(dst + 0x10) } == 0
            && [width, height] == [1320, 1320]
            && mip == 0
            && (!warmup || override_extent == 0),
        "unverified BC1 job (external-atlas bit, selector, extent, mip or override)"
    );
    let [region_w, region_h] = compression_region(override_extent, [width, height])?;
    let atlas = terrain_atlas(image)?.context("native compression atlas is unpublished")?;
    ensure!(
        unsafe { get::<usize>(dst + 0x20) } == atlas.backing,
        "BC1 atlas generation changed"
    );
    let source =
        chokes::resolve_binding(image, src)?.context("unresolved native BC1 source view")?;
    let NativeBinding::Image {
        image: source_image,
        view: src_view,
        extent,
        range,
        format,
        usage,
        ..
    } = &source
    else {
        anyhow::bail!("BC1 source is not an image view");
    };
    ensure!(
        *source_image != atlas.image
            && extent.depth == 1
            && range.base_mip_level == 0
            && range.level_count == 1
            && range.layer_count == 1
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && matches!(
                *format,
                vk::Format::R8G8B8A8_UNORM
                    | vk::Format::B8G8R8A8_UNORM
                    | vk::Format::R8G8B8A8_SRGB
                    | vk::Format::B8G8R8A8_SRGB
                    | vk::Format::R16G16B16A16_SFLOAT
            ),
        "BC1 source view class differs ({format:?}, {range:?})"
    );
    if extent.width < u32::from(width) || extent.height < u32::from(height) {
        return Ok(1); // stock failure returns RAX=0, not a completed compression.
    }
    // 08D4EA24 copies the engine alias vector into job+38. The stock
    // 03745DF5 branch returns null if the selected entry has gone away.
    let mip_views = unsafe { get::<usize>(dst + 0x38) };
    ensure!(
        mip_views != 0
            && unsafe { get::<usize>(at(*ATLAS_VIEW_VECTOR)) } == mip_views
            && unsafe { get::<u32>(dst + 0x40) } == 1,
        "external BC1 job has no one-entry engine mip-view vector"
    );
    let selected_view = unsafe { get::<usize>(mip_views) };
    if selected_view == 0 {
        return Ok(1); // original null mip-view branch, no work bit or dispatch
    }
    ensure!(
        atlas.alias_record == Some(selected_view),
        "external BC1 job selected a stale atlas alias"
    );
    let dst_view = atlas
        .alias_view
        .context("BC1 atlas storage view not published")?;
    let result_backing = atlas.backing;
    let atlas_image = atlas.image;
    let destination = NativeBinding::Image {
        owner: "row181-bc1-compression",
        role: ImageRole::Sampled,
        image: atlas.image,
        view: dst_view,
        format: vk::Format::R32G32_UINT,
        extent: vk::Extent3D {
            width: 330,
            height: 330,
            depth: 1,
        },
        usage: vk::ImageUsageFlags::STORAGE,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1),
        clear: None,
        lease: Arc::new(atlas),
    };
    // 3745D9F/DA7/DB7 produce the format-dependent scalar; 3745EDD..F24
    // publish source inverse extents, the scalar, and the original fourth word.
    let fmt: u8 = unsafe { get(dst + 7) };
    let enable = fmt == 0x1d
        || (0x48..=0x7c).contains(&fmt) && (0x0014_0000_0808_0049u64 >> (fmt - 0x48)) & 1 != 0;
    let unit: f32 = unsafe {
        get(at(sv_core::sym!(
            "RegularUiSkylinevicePrepareRegularUiOutputImageOperand2"
        )))
    };
    let constants = [
        (unit / extent.width as f32).to_bits(),
        (unit / extent.height as f32).to_bits(),
        if enable { unit.to_bits() } else { 0 },
        unsafe {
            get::<u32>(at(sv_core::sym!(
                "TextureCompressionDispatchCompressionFrameCounter0E799304"
            )))
        },
    ];
    let push = [0u8; 8]; // These two user SGPR words root the SRT; all its dereferences are native bindings.
    let bytes: Vec<_> = constants.into_iter().flat_map(u32::to_le_bytes).collect();
    let program = pipeline(image, unsafe { get::<u8>(dst + 0x59) } != 0)?;
    let cbuf =
        crate::startup_reader_draws::upload(image, &bytes, vk::BufferUsageFlags::STORAGE_BUFFER)?;
    let buffer_info = [vk::DescriptorBufferInfo::default()
        .buffer(cbuf.buffer)
        .offset(cbuf.offset)
        .range(16)];
    let ctx = unsafe { guest_thread_context(image) }.1;
    ensure!(
        ctx != 0 && unsafe { get::<u32>(ctx + 0x1e690) } == 0,
        "BC1 compression has deferred work or no guest context"
    );
    let groups = [region_w.div_ceil(32), region_h.div_ceil(32), 1];
    let mut recorded = None;
    ensure!(
        record(image, ctx, &mut |rec| {
            ensure!(
                !rec.dynamic_rendering && rec.device.handle() == program.device.handle(),
                "BC1 recording at the wrong scope/device"
            );
            let sizes =
                TYPES.map(|ty| vk::DescriptorPoolSize::default().ty(ty).descriptor_count(1));
            let pool = unsafe {
                rec.device.create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default()
                        .max_sets(1)
                        .pool_sizes(&sizes),
                    None,
                )?
            };
            let dispatch = Arc::new(Dispatch {
                program: program.clone(),
                pool,
            });
            let layouts = [program.descriptors];
            let set = unsafe {
                rec.device.allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default()
                        .descriptor_pool(pool)
                        .set_layouts(&layouts),
                )?
            }[0];
            let infos = [
                vk::DescriptorImageInfo::default()
                    .image_view(*src_view)
                    .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
                vk::DescriptorImageInfo::default()
                    .image_view(dst_view)
                    .image_layout(vk::ImageLayout::GENERAL),
                vk::DescriptorImageInfo::default().sampler(program.sampler),
            ];
            let write = |binding: u32| {
                vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(binding)
                    .descriptor_type(TYPES[binding as usize])
            };
            unsafe {
                rec.device.update_descriptor_sets(
                    &[
                        write(0).buffer_info(&buffer_info),
                        write(1).image_info(&infos[0..1]),
                        write(2).image_info(&infos[1..2]),
                        write(3).image_info(&infos[2..3]),
                    ],
                    &[],
                )
            };
            (rec.retain)(dispatch)?;
            (rec.retain)(cbuf.lease.clone())?;
            chokes::use_image(rec, image, &source, ImageUse::ComputeSampled)?;
            chokes::use_image(rec, image, &destination, ImageUse::ComputeStorageWrite)?;
            unsafe {
                rec.device.cmd_bind_pipeline(
                    rec.command,
                    vk::PipelineBindPoint::COMPUTE,
                    program.pipeline,
                );
                rec.device.cmd_bind_descriptor_sets(
                    rec.command,
                    vk::PipelineBindPoint::COMPUTE,
                    program.layout,
                    0,
                    &[set],
                    &[],
                );
                rec.device
                    .cmd_push_constants(rec.command, program.layout, CS, 0, &push);
                rec.device
                    .cmd_dispatch(rec.command, groups[0], groups[1], groups[2]);
            }
            if frame {
                recorded = Some(FrameWrite {
                    image,
                    ctx,
                    frame: rec.frame,
                    command: rec.command,
                    atlas: atlas_image,
                    blocks: [region_w / 4, region_h / 4],
                });
            }
            Ok(())
        })?,
        "terrain compression has no owning recording"
    );
    unsafe { ((ctx + 0x12124) as *mut u8).write(1) };
    if frame {
        FRAME_WRITE.set(recorded);
    }
    Ok(result_backing)
}

/// 0=stock replay, 1=stock null result, 2=typed stop, otherwise return the
/// already-published engine backing (not a Vulkan object or completion token).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_dispatch_texture_compression(
    image: usize,
    dst: usize,
    src: usize,
    mip: u32,
    override_extent: u64,
    caller: u32,
) -> usize {
    match std::panic::catch_unwind(|| {
        // Clear an earlier write even if this call declines or returns stock null.
        FRAME_WRITE.set(None);
        unsafe { route(image, dst, src, mip, override_extent, caller) }
    }) {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => {
            eprintln!("[arena] texture compression {caller:08x}: {err:#}");
            2
        }
        Err(_) => {
            eprintln!("[arena] texture compression {caller:08x} panic");
            2
        }
    }
}

#[cfg(test)]
mod region_tests {
    use super::compression_region;

    #[test]
    fn override_needs_both_halves() {
        assert_eq!(compression_region(0, [1320, 1320]).unwrap(), [1320, 1320]);
        assert_eq!(compression_region(264, [1320, 1320]).unwrap(), [1320, 1320]);
        assert_eq!(
            compression_region((528u64 << 32) | 792, [1320, 1320]).unwrap(),
            [792, 528]
        );
    }

    #[test]
    fn region_larger_than_the_job_is_refused() {
        assert!(compression_region((1584u64 << 32) | 264, [1320, 1320]).is_err());
    }
}
