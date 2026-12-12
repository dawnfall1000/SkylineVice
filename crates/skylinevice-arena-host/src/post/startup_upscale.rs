//! Native SDR scene-only FSR1 EASU plus optional contrast-adaptive sharpening.
//! No subgroup operations: all invocations are independent, including wave32.
#![allow(dead_code)] // Installed by the regular-pass integration; directly exercised by the fixture.

use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

// One atomic snapshot from the overlay settings owner. Zero means defaults.
static PUBLISHED_OPTIONS: AtomicU32 = AtomicU32::new(0);

pub(crate) fn publish_options(mode: i32, sharpness: i32, render_scale: i32) {
    let mode = mode.clamp(0, 2) as u32;
    let sharpness = sharpness.clamp(0, 100) as u32;
    let render_scale = render_scale.clamp(33, 100) as u32;
    PUBLISHED_OPTIONS.store(
        mode | (sharpness << 8) | (render_scale << 16),
        Ordering::Release,
    );
}

pub(crate) fn published_options() -> Settings {
    let value = PUBLISHED_OPTIONS.load(Ordering::Acquire);
    if value == 0 {
        return Settings::default();
    }
    Settings::from_overlay(
        (value & 0xff) as i64,
        ((value >> 8) & 0xff) as i64,
        (value >> 16) as i64,
    )
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    #[default]
    Off,
    SpatialFsr,
    TemporalRequested,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Settings {
    pub mode: Mode,
    pub sharpness: f32,
    /// A request to the engine allocation owner, never a sampling rectangle.
    pub render_scale: f32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Off,
            sharpness: 0.0,
            render_scale: 1.0,
        }
    }
}
impl Settings {
    pub(crate) fn from_overlay(mode: i64, sharpness: i64, render_scale: i64) -> Self {
        Self {
            mode: match mode {
                1 => Mode::SpatialFsr,
                2 => Mode::TemporalRequested,
                _ => Mode::Off,
            },
            sharpness: sharpness.clamp(0, 100) as f32 * 0.01,
            render_scale: render_scale.clamp(33, 100) as f32 * 0.01,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Image {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub extent: vk::Extent2D,
}

pub(crate) struct Spatial {
    device: Device,
    sampler: vk::Sampler,
    set: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    format: vk::Format,
    memory: vk::PhysicalDeviceMemoryProperties,
    limits: vk::PhysicalDeviceLimits,
    image_limits: vk::Extent3D,
    pub subgroup_size: u32,
}

/// The external source and output, as well as this allocation, must live until
/// the recording has been reset or its fence has completed and it is not reused.
#[must_use]
pub(crate) struct Dispatch {
    owner: Arc<Spatial>,
    pool: vk::DescriptorPool,
    sets: Vec<vk::DescriptorSet>,
    temp: Option<Scratch>,
    src: Image,
    dst: Image,
    sharp: f32,
}

struct Scratch {
    device: Device,
    memory: vk::DeviceMemory,
    image: Image,
}

impl Spatial {
    /// Device must remain valid until this object and all Dispatches drop.
    pub(crate) unsafe fn new(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        format: vk::Format,
    ) -> Result<Arc<Self>> {
        let code = match format {
            vk::Format::R8G8B8A8_UNORM => &SPV8,
            vk::Format::R32G32B32A32_SFLOAT => &SPV32,
            _ => anyhow::bail!("unsupported SDR upscale storage format {format:?}"),
        };
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE;
        let features = unsafe { instance.get_physical_device_format_properties(physical, format) };
        ensure!(
            features.optimal_tiling_features.contains(
                vk::FormatFeatureFlags::SAMPLED_IMAGE | vk::FormatFeatureFlags::STORAGE_IMAGE
            ),
            "missing sampled/storage format support"
        );
        let image_limits = unsafe {
            instance.get_physical_device_image_format_properties(
                physical,
                format,
                vk::ImageType::TYPE_2D,
                vk::ImageTiling::OPTIMAL,
                usage,
                vk::ImageCreateFlags::empty(),
            )
        }?;
        let mut subgroup = vk::PhysicalDeviceSubgroupProperties::default();
        let mut props = vk::PhysicalDeviceProperties2::default().push_next(&mut subgroup);
        unsafe { instance.get_physical_device_properties2(physical, &mut props) };
        let limits = props.properties.limits;
        let mut out = Self {
            device: device.clone(),
            format,
            limits,
            image_limits: image_limits.max_extent,
            subgroup_size: subgroup.subgroup_size,
            memory: unsafe { instance.get_physical_device_memory_properties(physical) },
            sampler: vk::Sampler::null(),
            set: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
        };
        let stage = vk::ShaderStageFlags::COMPUTE;
        unsafe {
            out.sampler =
                device.create_sampler(&vk::SamplerCreateInfo::default().max_lod(0.0), None)?;
            let bindings = [
                binding(0, vk::DescriptorType::COMBINED_IMAGE_SAMPLER),
                binding(1, vk::DescriptorType::STORAGE_IMAGE),
            ];
            out.set = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            let push = [vk::PushConstantRange {
                stage_flags: stage,
                offset: 0,
                size: 24,
            }];
            out.layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&[out.set])
                    .push_constant_ranges(&push),
                None,
            )?;
            let shader = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(code), None)?;
            let create = [vk::ComputePipelineCreateInfo::default()
                .layout(out.layout)
                .stage(
                    vk::PipelineShaderStageCreateInfo::default()
                        .stage(stage)
                        .module(shader)
                        .name(std::ffi::CStr::from_bytes_with_nul(b"main\0").unwrap()),
                )];
            let result = device.create_compute_pipelines(sv_vkcore::pipeline_cache::handle(&device), &create, None);
            device.destroy_shader_module(shader, None);
            out.pipeline = match result {
                Ok(v) => v[0],
                Err((partial, e)) => {
                    for p in partial {
                        device.destroy_pipeline(p, None)
                    }
                    return Err(e.into());
                }
            };
        }
        Ok(Arc::new(out))
    }

    /// Allocate immutable bindings before recording any dependencies. Source is a
    /// resolved scene-only SDR sampled 2D color view (one mip/layer, no MSAA).
    /// Destination must be nonaliasing, storage-capable and match this format.
    pub(crate) unsafe fn prepare(
        self: &Arc<Self>,
        src: Image,
        dst: Image,
        settings: Settings,
    ) -> Result<Option<Dispatch>> {
        if settings.mode != Mode::SpatialFsr {
            return Ok(None);
        }
        ensure!(
            src.image != dst.image
                && [src, dst]
                    .iter()
                    .all(|i| i.image != vk::Image::null() && i.view != vk::ImageView::null()),
            "invalid/aliasing upscaler images"
        );
        ensure!(
            src.extent.width > 0
                && src.extent.height > 0
                && src.extent.width <= dst.extent.width
                && src.extent.height <= dst.extent.height,
            "invalid upscale extents"
        );
        ensure!(
            dst.extent.width <= self.image_limits.width
                && dst.extent.height <= self.image_limits.height
                && dst.extent.width.div_ceil(8) <= self.limits.max_compute_work_group_count[0]
                && dst.extent.height.div_ceil(8) <= self.limits.max_compute_work_group_count[1],
            "upscale extent exceeds device limits"
        );
        ensure!(settings.sharpness.is_finite(), "nonfinite sharpness");
        let sharp = if src.extent == dst.extent {
            0.0
        } else {
            settings.sharpness.clamp(0.0, 1.0)
        };
        let mut job = Dispatch {
            owner: Arc::clone(self),
            pool: vk::DescriptorPool::null(),
            sets: Vec::new(),
            temp: None,
            src,
            dst,
            sharp,
        };
        let count = if sharp == 0.0 { 1 } else { 2 };
        unsafe {
            if count == 2 {
                job.temp = Some(Scratch::new(self, dst.extent)?);
            }
            let sizes = [
                vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    descriptor_count: count,
                },
                vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::STORAGE_IMAGE,
                    descriptor_count: count,
                },
            ];
            job.pool = self.device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(count)
                    .pool_sizes(&sizes),
                None,
            )?;
            job.sets = self.device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(job.pool)
                    .set_layouts(&[self.set, self.set][..count as usize]),
            )?;
            if let Some(temp) = &job.temp {
                self.write(job.sets[0], src.view, temp.image.view);
                self.write(job.sets[1], temp.image.view, dst.view);
            } else {
                self.write(job.sets[0], src.view, dst.view);
            }
        }
        Ok(Some(job))
    }

    unsafe fn write(&self, set: vk::DescriptorSet, src: vk::ImageView, dst: vk::ImageView) {
        let sampled = [vk::DescriptorImageInfo::default()
            .sampler(self.sampler)
            .image_view(src)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
        let storage = [vk::DescriptorImageInfo::default()
            .image_view(dst)
            .image_layout(vk::ImageLayout::GENERAL)];
        unsafe {
            self.device.update_descriptor_sets(
                &[
                    vk::WriteDescriptorSet::default()
                        .dst_set(set)
                        .dst_binding(0)
                        .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                        .image_info(&sampled),
                    vk::WriteDescriptorSet::default()
                        .dst_set(set)
                        .dst_binding(1)
                        .descriptor_type(vk::DescriptorType::STORAGE_IMAGE)
                        .image_info(&storage),
                ],
                &[],
            )
        };
    }
}

impl Dispatch {
    /// Caller transitions the source to SHADER_READ_ONLY_OPTIMAL (sampled by
    /// COMPUTE_SHADER) and output to GENERAL (SHADER_STORAGE_WRITE), on a queue
    /// that supports compute, outside rendering. Output remains GENERAL with
    /// compute storage writes pending. Source remains shader-read-only.
    pub(crate) unsafe fn record(&self, cmd: vk::CommandBuffer) {
        let owner = &self.owner;
        let device = &owner.device;
        unsafe {
            if let Some(temp) = &self.temp {
                let barrier = vk::ImageMemoryBarrier2::default()
                    .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                    .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::GENERAL)
                    .image(temp.image.image)
                    .subresource_range(range())
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED);
                device.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&[barrier]),
                );
            }
            device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, owner.pipeline);
            self.dispatch(cmd, 0, self.src.extent);
            if let Some(temp) = &self.temp {
                let barrier = vk::ImageMemoryBarrier2::default()
                    .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                    .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                    .dst_access_mask(vk::AccessFlags2::SHADER_SAMPLED_READ)
                    .old_layout(vk::ImageLayout::GENERAL)
                    .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                    .image(temp.image.image)
                    .subresource_range(range())
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED);
                device.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&[barrier]),
                );
                self.dispatch(cmd, 1, self.dst.extent);
            }
        }
    }

    unsafe fn dispatch(&self, cmd: vk::CommandBuffer, pass: u32, src: vk::Extent2D) {
        let owner = &self.owner;
        let dst = self.dst.extent;
        // std430 push constants (no UBO): offset 0 input ivec2; 8 output
        // ivec2; 16 float sharpness; 20 uint pass (0 EASU/identity, 1 sharpen).
        let mut data = [0; 24];
        for (out, v) in data.chunks_exact_mut(4).zip([
            src.width,
            src.height,
            dst.width,
            dst.height,
            self.sharp.to_bits(),
            pass,
        ]) {
            out.copy_from_slice(&v.to_le_bytes());
        }
        unsafe {
            owner.device.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                owner.layout,
                0,
                &[self.sets[pass as usize]],
                &[],
            );
            owner.device.cmd_push_constants(
                cmd,
                owner.layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                &data,
            );
            owner
                .device
                .cmd_dispatch(cmd, dst.width.div_ceil(8), dst.height.div_ceil(8), 1);
        }
    }
}

pub(crate) fn range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1)
}
fn binding(index: u32, ty: vk::DescriptorType) -> vk::DescriptorSetLayoutBinding<'static> {
    vk::DescriptorSetLayoutBinding::default()
        .binding(index)
        .descriptor_type(ty)
        .descriptor_count(1)
        .stage_flags(vk::ShaderStageFlags::COMPUTE)
}
impl Scratch {
    unsafe fn new(owner: &Spatial, extent: vk::Extent2D) -> Result<Self> {
        let device = &owner.device;
        let mut out = Self {
            device: device.clone(),
            memory: vk::DeviceMemory::null(),
            image: Image {
                image: vk::Image::null(),
                view: vk::ImageView::null(),
                extent,
            },
        };
        unsafe {
            out.image.image = device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(owner.format)
                    .extent(vk::Extent3D {
                        width: extent.width,
                        height: extent.height,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE),
                None,
            )?;
            let req = device.get_image_memory_requirements(out.image.image);
            let idx = (0..owner.memory.memory_type_count)
                .find(|&i| {
                    (req.memory_type_bits & (1 << i)) != 0
                        && owner.memory.memory_types[i as usize]
                            .property_flags
                            .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                })
                .context("no device-local EASU scratch memory")?;
            out.memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(idx),
                None,
            )?;
            device.bind_image_memory(out.image.image, out.memory, 0)?;
            out.image.view = device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(out.image.image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(owner.format)
                    .subresource_range(range()),
                None,
            )?;
        }
        Ok(out)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_image_view(self.image.view, None);
            self.device.destroy_image(self.image.image, None);
            self.device.free_memory(self.memory, None);
        }
    }
}
impl Drop for Spatial {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_descriptor_set_layout(self.set, None);
            self.device.destroy_sampler(self.sampler, None);
        }
    }
}
impl Drop for Dispatch {
    fn drop(&mut self) {
        unsafe { self.owner.device.destroy_descriptor_pool(self.pool, None) };
    }
}

// Shader license (EASU and contrast-adaptive filter):
// Copyright (c) 2026 KillerPixelCrew
// Copyright (c) 2021 Advanced Micro Devices, Inc.
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

/* GLSL source for the SPIR-V below; rebuild with glslang -V -Os [-DOUT8] easu.comp.
#version 450
// EASU adapted from ReScaleFrame sr12/easu.hlsl (MIT, KillerPixelCrew 2026),
// based on AMD FidelityFX FSR1 (MIT, Advanced Micro Devices, Inc. 2021).
layout(local_size_x=8,local_size_y=8) in;
layout(set=0,binding=0) uniform sampler2D s;
#ifdef OUT8
layout(set=0,binding=1,rgba8) uniform writeonly image2D dst;
#else
layout(set=0,binding=1,rgba32f) uniform writeonly image2D dst;
#endif
layout(push_constant) uniform Push { ivec2 src; ivec2 outSize; float sharp; uint pass; } pc;
vec4 raw(ivec2 p) { return texelFetch(s,clamp(p,ivec2(0),pc.src-1),0); }
float peak(vec3 v) { return max(v.r,max(v.g,v.b)); }
vec4 tap(ivec2 p) { vec4 v=raw(p); v.rgb=max(v.rgb,0); v.rgb=sqrt(v.rgb/(1+peak(v.rgb))); return v; }
float lum(vec3 c) { return .5*c.r+c.g+.5*c.b; }
void direction(inout vec2 dir,inout float len,float w,vec4 a,vec4 b,vec4 c,vec4 d,vec4 e) {
 float C=lum(c.rgb), B=lum(b.rgb), D=lum(d.rgb), A=lum(a.rgb), E=lum(e.rgb);
 vec2 diff=vec2(D-B,E-A);
 vec2 strength=clamp(abs(diff)/max(max(abs(vec2(D,E)-C),abs(C-vec2(B,A))),vec2(1e-8)),0,1);
 dir+=w*diff; len+=w*dot(strength,strength);
}
void main() {
 ivec2 id=ivec2(gl_GlobalInvocationID.xy);
 if(any(greaterThanEqual(id,pc.outSize))) return;
 if(pc.pass==1u) {
  vec4 c=raw(id);
  vec3 b=raw(id+ivec2(0,-1)).rgb,d=raw(id+ivec2(-1,0)).rgb,f=raw(id+ivec2(1,0)).rgb,h=raw(id+ivec2(0,1)).rgb;
  vec3 mn=min(min(b,d),min(f,h)),mx=max(max(b,d),max(f,h));
  // Contrast-adaptive negative lobe, limited by UNORM black/white headroom.
  vec3 hit=min(mn,c.rgb)/max(4*mx,vec3(1e-6));
  vec3 hitHi=(1-max(mx,c.rgb))/min(4*mn-4,vec3(-1e-6));
  float lobe=clamp(peak(max(-hit,hitHi)),-.1875,0)*pc.sharp;
  c.rgb=clamp((c.rgb+lobe*(b+d+f+h))/(1+4*lobe),0,1);
  imageStore(dst,id,c); return;
 }
 if(all(equal(pc.src,pc.outSize))) { imageStore(dst,id,raw(id)); return; }
 vec2 p=(vec2(id)+.5)*vec2(pc.src)/vec2(pc.outSize)-.5;
 ivec2 base=ivec2(floor(p)); p=fract(p);
 const ivec2 offsets[12]=ivec2[](ivec2(0,-1),ivec2(1,-1),ivec2(-1,0),ivec2(0,0),ivec2(1,0),ivec2(2,0),ivec2(-1,1),ivec2(0,1),ivec2(1,1),ivec2(2,1),ivec2(0,2),ivec2(1,2));
 vec4 t[12]; for(int i=0;i<12;i++) t[i]=tap(base+offsets[i]);
 vec4 weights=vec4((1-p.x)*(1-p.y),p.x*(1-p.y),(1-p.x)*p.y,p.x*p.y);
 vec2 dir=vec2(0); float len=0;
 direction(dir,len,weights.x,t[0],t[2],t[3],t[4],t[7]);
 direction(dir,len,weights.y,t[1],t[3],t[4],t[5],t[8]);
 direction(dir,len,weights.z,t[3],t[6],t[7],t[8],t[10]);
 direction(dir,len,weights.w,t[4],t[7],t[8],t[9],t[11]);
 dir=dot(dir,dir)<1./32768.? vec2(1,0):normalize(dir);
 len=clamp(.5*len,0,1); len*=len;
 vec2 stretch=vec2(mix(1,1/max(abs(dir.x),abs(dir.y)),len),1-.5*len);
 float lob=mix(.5,.21,len), wt=0; vec3 c=vec3(0);
 for(int i=0;i<12;i++) {
  vec2 off=vec2(offsets[i])-p;
  vec2 v=vec2(dot(off,dir),dot(off,vec2(-dir.y,dir.x)))*stretch;
  float d2=min(dot(v,v),1/lob);
  float a=lob*d2-1,b=.4*d2-1,w=(1.5625*b*b-.5625)*a*a;
  wt+=w; c+=w*t[i].rgb;
 }
 vec4 low=min(min(t[3],t[4]),min(t[7],t[8])), high=max(max(t[3],t[4]),max(t[7],t[8]));
 c=clamp(abs(wt)>1e-6?c/wt:t[3].rgb,low.rgb,high.rgb);
 c=min(c*c,.9999); c/=1-peak(c);
 imageStore(dst,id,vec4(c,dot(weights,vec4(t[3].a,t[4].a,t[7].a,t[8].a))));
}
*/
#[rustfmt::skip]
const SPV8: [u32; 3365] = [
    0x07230203, 0x00010000, 0x0008000b, 0x000005ab, 0x00000000, 0x00020011, 0x00000001, 0x0006000b,
    0x00000001, 0x4c534c47, 0x6474732e, 0x3035342e, 0x00000000, 0x0003000e, 0x00000000, 0x00000001,
    0x0006000f, 0x00000005, 0x00000004, 0x6e69616d, 0x00000000, 0x000000c7, 0x00060010, 0x00000004,
    0x00000011, 0x00000008, 0x00000008, 0x00000001, 0x00030003, 0x00000002, 0x000001c2, 0x00040005,
    0x00000004, 0x6e69616d, 0x00000000, 0x00030005, 0x0000002d, 0x00000073, 0x00040005, 0x00000033,
    0x68737550, 0x00000000, 0x00040006, 0x00000033, 0x00000000, 0x00637273, 0x00050006, 0x00000033,
    0x00000001, 0x5374756f, 0x00657a69, 0x00050006, 0x00000033, 0x00000002, 0x72616873, 0x00000070,
    0x00050006, 0x00000033, 0x00000003, 0x73736170, 0x00000000, 0x00030005, 0x00000035, 0x00006370,
    0x00080005, 0x000000c7, 0x475f6c67, 0x61626f6c, 0x766e496c, 0x7461636f, 0x496e6f69, 0x00000044,
    0x00030005, 0x00000153, 0x00747364, 0x00030005, 0x00000188, 0x00000074, 0x00050005, 0x00000196,
    0x65646e69, 0x6c626178, 0x00000065, 0x00050005, 0x0000025c, 0x65646e69, 0x6c626178, 0x00000065,
    0x00040047, 0x0000002d, 0x00000021, 0x00000000, 0x00040047, 0x0000002d, 0x00000022, 0x00000000,
    0x00030047, 0x00000033, 0x00000002, 0x00050048, 0x00000033, 0x00000000, 0x00000023, 0x00000000,
    0x00050048, 0x00000033, 0x00000001, 0x00000023, 0x00000008, 0x00050048, 0x00000033, 0x00000002,
    0x00000023, 0x00000010, 0x00050048, 0x00000033, 0x00000003, 0x00000023, 0x00000014, 0x00040047,
    0x000000c7, 0x0000000b, 0x0000001c, 0x00030047, 0x00000153, 0x00000019, 0x00040047, 0x00000153,
    0x00000021, 0x00000001, 0x00040047, 0x00000153, 0x00000022, 0x00000000, 0x00040047, 0x000002e7,
    0x0000000b, 0x00000019, 0x00020013, 0x00000002, 0x00030021, 0x00000003, 0x00000002, 0x00040015,
    0x00000006, 0x00000020, 0x00000001, 0x00040017, 0x00000007, 0x00000006, 0x00000002, 0x00040020,
    0x00000008, 0x00000007, 0x00000007, 0x00030016, 0x00000009, 0x00000020, 0x00040017, 0x0000000a,
    0x00000009, 0x00000004, 0x00040017, 0x0000000f, 0x00000009, 0x00000003, 0x00040017, 0x0000001b,
    0x00000009, 0x00000002, 0x00040020, 0x0000001d, 0x00000007, 0x00000009, 0x00040020, 0x0000001e,
    0x00000007, 0x0000000a, 0x00090019, 0x0000002a, 0x00000009, 0x00000001, 0x00000000, 0x00000000,
    0x00000000, 0x00000001, 0x00000000, 0x0003001b, 0x0000002b, 0x0000002a, 0x00040020, 0x0000002c,
    0x00000000, 0x0000002b, 0x0004003b, 0x0000002c, 0x0000002d, 0x00000000, 0x0004002b, 0x00000006,
    0x00000030, 0x00000000, 0x0005002c, 0x00000007, 0x00000031, 0x00000030, 0x00000030, 0x00040015,
    0x00000032, 0x00000020, 0x00000000, 0x0006001e, 0x00000033, 0x00000007, 0x00000007, 0x00000009,
    0x00000032, 0x00040020, 0x00000034, 0x00000009, 0x00000033, 0x0004003b, 0x00000034, 0x00000035,
    0x00000009, 0x00040020, 0x00000036, 0x00000009, 0x00000007, 0x0004002b, 0x00000006, 0x00000039,
    0x00000001, 0x0004002b, 0x00000032, 0x00000041, 0x00000000, 0x0004002b, 0x00000032, 0x00000044,
    0x00000001, 0x0004002b, 0x00000009, 0x00000054, 0x00000000, 0x0004002b, 0x00000009, 0x0000005f,
    0x3f800000, 0x0004002b, 0x00000009, 0x00000071, 0x3f000000, 0x0004002b, 0x00000009, 0x000000b1,
    0x322bcc77, 0x0005002c, 0x0000001b, 0x000000b2, 0x000000b1, 0x000000b1, 0x00040017, 0x000000c5,
    0x00000032, 0x00000003, 0x00040020, 0x000000c6, 0x00000001, 0x000000c5, 0x0004003b, 0x000000c6,
    0x000000c7, 0x00000001, 0x00040017, 0x000000c8, 0x00000032, 0x00000002, 0x00020014, 0x000000cf,
    0x00040017, 0x000000d0, 0x000000cf, 0x00000002, 0x0004002b, 0x00000006, 0x000000d6, 0x00000003,
    0x00040020, 0x000000d7, 0x00000009, 0x00000032, 0x0004002b, 0x00000006, 0x000000e3, 0xffffffff,
    0x0005002c, 0x00000007, 0x000000e4, 0x00000030, 0x000000e3, 0x0005002c, 0x00000007, 0x000000eb,
    0x000000e3, 0x00000030, 0x0005002c, 0x00000007, 0x000000f2, 0x00000039, 0x00000030, 0x0005002c,
    0x00000007, 0x000000f9, 0x00000030, 0x00000039, 0x0004002b, 0x00000009, 0x00000113, 0x40800000,
    0x0004002b, 0x00000009, 0x00000116, 0x358637bd, 0x0006002c, 0x0000000f, 0x00000117, 0x00000116,
    0x00000116, 0x00000116, 0x0004002b, 0x00000009, 0x00000125, 0xb58637bd, 0x0006002c, 0x0000000f,
    0x00000126, 0x00000125, 0x00000125, 0x00000125, 0x0004002b, 0x00000009, 0x00000130, 0xbe400000,
    0x0004002b, 0x00000006, 0x00000132, 0x00000002, 0x00040020, 0x00000133, 0x00000009, 0x00000009,
    0x00090019, 0x00000151, 0x00000009, 0x00000001, 0x00000000, 0x00000000, 0x00000000, 0x00000002,
    0x00000004, 0x00040020, 0x00000152, 0x00000000, 0x00000151, 0x0004003b, 0x00000152, 0x00000153,
    0x00000000, 0x0004002b, 0x00000006, 0x00000183, 0x0000000c, 0x0004002b, 0x00000032, 0x00000185,
    0x0000000c, 0x0004001c, 0x00000186, 0x0000000a, 0x00000185, 0x00040020, 0x00000187, 0x00000007,
    0x00000186, 0x0004001c, 0x0000018b, 0x00000007, 0x00000185, 0x0005002c, 0x00000007, 0x0000018c,
    0x00000039, 0x000000e3, 0x0005002c, 0x00000007, 0x0000018d, 0x00000132, 0x00000030, 0x0005002c,
    0x00000007, 0x0000018e, 0x000000e3, 0x00000039, 0x0005002c, 0x00000007, 0x0000018f, 0x00000039,
    0x00000039, 0x0005002c, 0x00000007, 0x00000190, 0x00000132, 0x00000039, 0x0005002c, 0x00000007,
    0x00000191, 0x00000030, 0x00000132, 0x0005002c, 0x00000007, 0x00000192, 0x00000039, 0x00000132,
    0x000f002c, 0x0000018b, 0x00000193, 0x000000e4, 0x0000018c, 0x000000eb, 0x00000031, 0x000000f2,
    0x0000018d, 0x0000018e, 0x000000f9, 0x0000018f, 0x00000190, 0x00000191, 0x00000192, 0x00040020,
    0x00000195, 0x00000007, 0x0000018b, 0x0005002c, 0x0000001b, 0x000001ba, 0x00000054, 0x00000054,
    0x0004002b, 0x00000006, 0x000001bc, 0x00000004, 0x0004002b, 0x00000006, 0x000001bd, 0x00000007,
    0x0004002b, 0x00000006, 0x000001d7, 0x00000005, 0x0004002b, 0x00000006, 0x000001d8, 0x00000008,
    0x0004002b, 0x00000006, 0x000001f2, 0x00000006, 0x0004002b, 0x00000006, 0x000001f3, 0x0000000a,
    0x0004002b, 0x00000006, 0x0000020d, 0x00000009, 0x0004002b, 0x00000006, 0x0000020e, 0x0000000b,
    0x0004002b, 0x00000032, 0x00000214, 0x00000003, 0x0004002b, 0x00000009, 0x0000022c, 0x38000000,
    0x0005002c, 0x0000001b, 0x00000231, 0x0000005f, 0x00000054, 0x0004002b, 0x00000009, 0x0000024c,
    0x3e570a3d, 0x0006002c, 0x0000000f, 0x00000251, 0x00000054, 0x00000054, 0x00000054, 0x0004002b,
    0x00000009, 0x0000027e, 0x3ecccccd, 0x0004002b, 0x00000009, 0x00000283, 0x3fc80000, 0x0004002b,
    0x00000009, 0x00000288, 0x3f100000, 0x0004002b, 0x00000009, 0x000002ca, 0x3f7ff972, 0x0004002b,
    0x00000032, 0x000002e6, 0x00000008, 0x0006002c, 0x000000c5, 0x000002e7, 0x000002e6, 0x000002e6,
    0x00000044, 0x0006002c, 0x0000000f, 0x0000058e, 0x0000005f, 0x0000005f, 0x0000005f, 0x0006002c,
    0x0000000f, 0x0000058f, 0x00000113, 0x00000113, 0x00000113, 0x0005002c, 0x0000001b, 0x00000590,
    0x00000071, 0x00000071, 0x0005002c, 0x0000001b, 0x00000591, 0x0000005f, 0x0000005f, 0x0006002c,
    0x0000000f, 0x00000592, 0x000002ca, 0x000002ca, 0x000002ca, 0x00050036, 0x00000002, 0x00000004,
    0x00000000, 0x00000003, 0x000200f8, 0x00000005, 0x0004003b, 0x00000187, 0x00000188, 0x00000007,
    0x0004003b, 0x00000195, 0x00000196, 0x00000007, 0x0004003b, 0x00000195, 0x0000025c, 0x00000007,
    0x000300f7, 0x000002e8, 0x00000000, 0x000300fb, 0x00000041, 0x000002e9, 0x000200f8, 0x000002e9,
    0x0004003d, 0x000000c5, 0x000000c9, 0x000000c7, 0x0007004f, 0x000000c8, 0x000000ca, 0x000000c9,
    0x000000c9, 0x00000000, 0x00000001, 0x0004007c, 0x00000007, 0x000000cb, 0x000000ca, 0x00050041,
    0x00000036, 0x000000cd, 0x00000035, 0x00000039, 0x0004003d, 0x00000007, 0x000000ce, 0x000000cd,
    0x000500af, 0x000000d0, 0x000000d1, 0x000000cb, 0x000000ce, 0x0004009a, 0x000000cf, 0x000000d2,
    0x000000d1, 0x000300f7, 0x000000d4, 0x00000000, 0x000400fa, 0x000000d2, 0x000000d3, 0x000000d4,
    0x000200f8, 0x000000d3, 0x000200f9, 0x000002e8, 0x000200f8, 0x000000d4, 0x00050041, 0x000000d7,
    0x000000d8, 0x00000035, 0x000000d6, 0x0004003d, 0x00000032, 0x000000d9, 0x000000d8, 0x000500aa,
    0x000000cf, 0x000000da, 0x000000d9, 0x00000044, 0x000300f7, 0x000000dc, 0x00000000, 0x000400fa,
    0x000000da, 0x000000db, 0x000000dc, 0x000200f8, 0x000000db, 0x0004003d, 0x0000002b, 0x000002f0,
    0x0000002d, 0x00050041, 0x00000036, 0x000002f2, 0x00000035, 0x00000030, 0x0004003d, 0x00000007,
    0x000002f3, 0x000002f2, 0x00050082, 0x00000007, 0x000002f5, 0x000002f3, 0x0000018f, 0x0008000c,
    0x00000007, 0x000002f6, 0x00000001, 0x0000002d, 0x000000cb, 0x00000031, 0x000002f5, 0x00040064,
    0x0000002a, 0x000002f7, 0x000002f0, 0x0007005f, 0x0000000a, 0x000002f8, 0x000002f7, 0x000002f6,
    0x00000002, 0x00000030, 0x00050080, 0x00000007, 0x000000e5, 0x000000cb, 0x000000e4, 0x0004003d,
    0x0000002b, 0x000002fb, 0x0000002d, 0x0008000c, 0x00000007, 0x00000301, 0x00000001, 0x0000002d,
    0x000000e5, 0x00000031, 0x000002f5, 0x00040064, 0x0000002a, 0x00000302, 0x000002fb, 0x0007005f,
    0x0000000a, 0x00000303, 0x00000302, 0x00000301, 0x00000002, 0x00000030, 0x0008004f, 0x0000000f,
    0x000000e8, 0x00000303, 0x00000303, 0x00000000, 0x00000001, 0x00000002, 0x00050080, 0x00000007,
    0x000000ec, 0x000000cb, 0x000000eb, 0x0004003d, 0x0000002b, 0x00000306, 0x0000002d, 0x0008000c,
    0x00000007, 0x0000030c, 0x00000001, 0x0000002d, 0x000000ec, 0x00000031, 0x000002f5, 0x00040064,
    0x0000002a, 0x0000030d, 0x00000306, 0x0007005f, 0x0000000a, 0x0000030e, 0x0000030d, 0x0000030c,
    0x00000002, 0x00000030, 0x0008004f, 0x0000000f, 0x000000ef, 0x0000030e, 0x0000030e, 0x00000000,
    0x00000001, 0x00000002, 0x00050080, 0x00000007, 0x000000f3, 0x000000cb, 0x000000f2, 0x0004003d,
    0x0000002b, 0x00000311, 0x0000002d, 0x0008000c, 0x00000007, 0x00000317, 0x00000001, 0x0000002d,
    0x000000f3, 0x00000031, 0x000002f5, 0x00040064, 0x0000002a, 0x00000318, 0x00000311, 0x0007005f,
    0x0000000a, 0x00000319, 0x00000318, 0x00000317, 0x00000002, 0x00000030, 0x0008004f, 0x0000000f,
    0x000000f6, 0x00000319, 0x00000319, 0x00000000, 0x00000001, 0x00000002, 0x00050080, 0x00000007,
    0x000000fa, 0x000000cb, 0x000000f9, 0x0004003d, 0x0000002b, 0x0000031c, 0x0000002d, 0x0008000c,
    0x00000007, 0x00000322, 0x00000001, 0x0000002d, 0x000000fa, 0x00000031, 0x000002f5, 0x00040064,
    0x0000002a, 0x00000323, 0x0000031c, 0x0007005f, 0x0000000a, 0x00000324, 0x00000323, 0x00000322,
    0x00000002, 0x00000030, 0x0008004f, 0x0000000f, 0x000000fd, 0x00000324, 0x00000324, 0x00000000,
    0x00000001, 0x00000002, 0x0007000c, 0x0000000f, 0x00000101, 0x00000001, 0x00000025, 0x000000e8,
    0x000000ef, 0x0007000c, 0x0000000f, 0x00000104, 0x00000001, 0x00000025, 0x000000f6, 0x000000fd,
    0x0007000c, 0x0000000f, 0x00000105, 0x00000001, 0x00000025, 0x00000101, 0x00000104, 0x0007000c,
    0x0000000f, 0x00000109, 0x00000001, 0x00000028, 0x000000e8, 0x000000ef, 0x0007000c, 0x0000000f,
    0x0000010c, 0x00000001, 0x00000028, 0x000000f6, 0x000000fd, 0x0007000c, 0x0000000f, 0x0000010d,
    0x00000001, 0x00000028, 0x00000109, 0x0000010c, 0x0008004f, 0x0000000f, 0x00000111, 0x000002f8,
    0x000002f8, 0x00000000, 0x00000001, 0x00000002, 0x0007000c, 0x0000000f, 0x00000112, 0x00000001,
    0x00000025, 0x00000105, 0x00000111, 0x0005008e, 0x0000000f, 0x00000115, 0x0000010d, 0x00000113,
    0x0007000c, 0x0000000f, 0x00000118, 0x00000001, 0x00000028, 0x00000115, 0x00000117, 0x00050088,
    0x0000000f, 0x00000119, 0x00000112, 0x00000118, 0x0007000c, 0x0000000f, 0x0000011e, 0x00000001,
    0x00000028, 0x0000010d, 0x00000111, 0x00050083, 0x0000000f, 0x00000120, 0x0000058e, 0x0000011e,
    0x0005008e, 0x0000000f, 0x00000122, 0x00000105, 0x00000113, 0x00050083, 0x0000000f, 0x00000124,
    0x00000122, 0x0000058f, 0x0007000c, 0x0000000f, 0x00000127, 0x00000001, 0x00000025, 0x00000124,
    0x00000126, 0x00050088, 0x0000000f, 0x00000128, 0x00000120, 0x00000127, 0x0004007f, 0x0000000f,
    0x0000012b, 0x00000119, 0x0007000c, 0x0000000f, 0x0000012d, 0x00000001, 0x00000028, 0x0000012b,
    0x00000128, 0x00050051, 0x00000009, 0x00000328, 0x0000012d, 0x00000000, 0x00050051, 0x00000009,
    0x0000032a, 0x0000012d, 0x00000001, 0x00050051, 0x00000009, 0x0000032c, 0x0000012d, 0x00000002,
    0x0007000c, 0x00000009, 0x0000032d, 0x00000001, 0x00000028, 0x0000032a, 0x0000032c, 0x0007000c,
    0x00000009, 0x0000032e, 0x00000001, 0x00000028, 0x00000328, 0x0000032d, 0x0008000c, 0x00000009,
    0x00000131, 0x00000001, 0x0000002b, 0x0000032e, 0x00000130, 0x00000054, 0x00050041, 0x00000133,
    0x00000134, 0x00000035, 0x00000132, 0x0004003d, 0x00000009, 0x00000135, 0x00000134, 0x00050085,
    0x00000009, 0x00000136, 0x00000131, 0x00000135, 0x00050081, 0x0000000f, 0x0000013c, 0x000000e8,
    0x000000ef, 0x00050081, 0x0000000f, 0x0000013e, 0x0000013c, 0x000000f6, 0x00050081, 0x0000000f,
    0x00000140, 0x0000013e, 0x000000fd, 0x0005008e, 0x0000000f, 0x00000141, 0x00000140, 0x00000136,
    0x00050081, 0x0000000f, 0x00000142, 0x00000111, 0x00000141, 0x00050085, 0x00000009, 0x00000144,
    0x00000113, 0x00000136, 0x00050081, 0x00000009, 0x00000145, 0x0000005f, 0x00000144, 0x00060050,
    0x0000000f, 0x00000146, 0x00000145, 0x00000145, 0x00000145, 0x00050088, 0x0000000f, 0x00000147,
    0x00000142, 0x00000146, 0x0008000c, 0x0000000f, 0x0000014a, 0x00000001, 0x0000002b, 0x00000147,
    0x00000251, 0x0000058e, 0x00050051, 0x00000009, 0x0000014c, 0x0000014a, 0x00000000, 0x00060052,
    0x0000000a, 0x00000597, 0x0000014c, 0x000002f8, 0x00000000, 0x00050051, 0x00000009, 0x0000014e,
    0x0000014a, 0x00000001, 0x00060052, 0x0000000a, 0x00000599, 0x0000014e, 0x00000597, 0x00000001,
    0x00050051, 0x00000009, 0x00000150, 0x0000014a, 0x00000002, 0x00060052, 0x0000000a, 0x0000059b,
    0x00000150, 0x00000599, 0x00000002, 0x0004003d, 0x00000151, 0x00000154, 0x00000153, 0x00040063,
    0x00000154, 0x000000cb, 0x0000059b, 0x000200f9, 0x000002e8, 0x000200f8, 0x000000dc, 0x00050041,
    0x00000036, 0x00000158, 0x00000035, 0x00000030, 0x0004003d, 0x00000007, 0x00000159, 0x00000158,
    0x000500aa, 0x000000d0, 0x0000015c, 0x00000159, 0x000000ce, 0x0004009b, 0x000000cf, 0x0000015d,
    0x0000015c, 0x000300f7, 0x0000015f, 0x00000000, 0x000400fa, 0x0000015d, 0x0000015e, 0x0000015f,
    0x000200f8, 0x0000015e, 0x0004003d, 0x00000151, 0x00000160, 0x00000153, 0x0004003d, 0x0000002b,
    0x00000331, 0x0000002d, 0x00050082, 0x00000007, 0x00000336, 0x00000159, 0x0000018f, 0x0008000c,
    0x00000007, 0x00000337, 0x00000001, 0x0000002d, 0x000000cb, 0x00000031, 0x00000336, 0x00040064,
    0x0000002a, 0x00000338, 0x00000331, 0x0007005f, 0x0000000a, 0x00000339, 0x00000338, 0x00000337,
    0x00000002, 0x00000030, 0x00040063, 0x00000160, 0x000000cb, 0x00000339, 0x000200f9, 0x000002e8,
    0x000200f8, 0x0000015f, 0x0004006f, 0x0000001b, 0x00000168, 0x000000cb, 0x00050081, 0x0000001b,
    0x0000016a, 0x00000168, 0x00000590, 0x0004006f, 0x0000001b, 0x0000016d, 0x00000159, 0x00050085,
    0x0000001b, 0x0000016e, 0x0000016a, 0x0000016d, 0x0004006f, 0x0000001b, 0x00000171, 0x000000ce,
    0x00050088, 0x0000001b, 0x00000172, 0x0000016e, 0x00000171, 0x00050083, 0x0000001b, 0x00000174,
    0x00000172, 0x00000590, 0x0006000c, 0x0000001b, 0x00000177, 0x00000001, 0x00000008, 0x00000174,
    0x0004006e, 0x00000007, 0x00000178, 0x00000177, 0x0006000c, 0x0000001b, 0x0000017a, 0x00000001,
    0x0000000a, 0x00000174, 0x000200f9, 0x0000017d, 0x000200f8, 0x0000017d, 0x000700f5, 0x00000006,
    0x0000057e, 0x00000030, 0x0000015f, 0x0000019e, 0x0000017e, 0x000500b1, 0x000000cf, 0x00000184,
    0x0000057e, 0x00000183, 0x000400f6, 0x0000017f, 0x0000017e, 0x00000000, 0x000400fa, 0x00000184,
    0x0000017e, 0x0000017f, 0x000200f8, 0x0000017e, 0x0003003e, 0x00000196, 0x00000193, 0x00050041,
    0x00000008, 0x00000197, 0x00000196, 0x0000057e, 0x0004003d, 0x00000007, 0x00000198, 0x00000197,
    0x00050080, 0x00000007, 0x00000199, 0x00000178, 0x00000198, 0x0004003d, 0x0000002b, 0x0000035d,
    0x0000002d, 0x00050082, 0x00000007, 0x00000362, 0x00000159, 0x0000018f, 0x0008000c, 0x00000007,
    0x00000363, 0x00000001, 0x0000002d, 0x00000199, 0x00000031, 0x00000362, 0x00040064, 0x0000002a,
    0x00000364, 0x0000035d, 0x0007005f, 0x0000000a, 0x00000365, 0x00000364, 0x00000363, 0x00000002,
    0x00000030, 0x0008004f, 0x0000000f, 0x00000342, 0x00000365, 0x00000365, 0x00000000, 0x00000001,
    0x00000002, 0x0007000c, 0x0000000f, 0x00000344, 0x00000001, 0x00000028, 0x00000342, 0x00000251,
    0x00050051, 0x00000009, 0x00000346, 0x00000344, 0x00000000, 0x00060052, 0x0000000a, 0x0000059d,
    0x00000346, 0x00000365, 0x00000000, 0x00050051, 0x00000009, 0x00000348, 0x00000344, 0x00000001,
    0x00060052, 0x0000000a, 0x0000059f, 0x00000348, 0x0000059d, 0x00000001, 0x00050051, 0x00000009,
    0x0000034a, 0x00000344, 0x00000002, 0x00060052, 0x0000000a, 0x000005a1, 0x0000034a, 0x0000059f,
    0x00000002, 0x0008004f, 0x0000000f, 0x0000034c, 0x000005a1, 0x000005a1, 0x00000000, 0x00000001,
    0x00000002, 0x0007000c, 0x00000009, 0x0000036e, 0x00000001, 0x00000028, 0x00000348, 0x0000034a,
    0x0007000c, 0x00000009, 0x0000036f, 0x00000001, 0x00000028, 0x00000346, 0x0000036e, 0x00050081,
    0x00000009, 0x00000350, 0x0000005f, 0x0000036f, 0x00060050, 0x0000000f, 0x00000351, 0x00000350,
    0x00000350, 0x00000350, 0x00050088, 0x0000000f, 0x00000352, 0x0000034c, 0x00000351, 0x0006000c,
    0x0000000f, 0x00000353, 0x00000001, 0x0000001f, 0x00000352, 0x00050051, 0x00000009, 0x00000355,
    0x00000353, 0x00000000, 0x00060052, 0x0000000a, 0x000005a6, 0x00000355, 0x000005a1, 0x00000000,
    0x00050051, 0x00000009, 0x00000357, 0x00000353, 0x00000001, 0x00060052, 0x0000000a, 0x000005a8,
    0x00000357, 0x000005a6, 0x00000001, 0x00050051, 0x00000009, 0x00000359, 0x00000353, 0x00000002,
    0x00060052, 0x0000000a, 0x000005aa, 0x00000359, 0x000005a8, 0x00000002, 0x00050041, 0x0000001e,
    0x0000019c, 0x00000188, 0x0000057e, 0x0003003e, 0x0000019c, 0x000005aa, 0x00050080, 0x00000006,
    0x0000019e, 0x0000057e, 0x00000039, 0x000200f9, 0x0000017d, 0x000200f8, 0x0000017f, 0x00050051,
    0x00000009, 0x000001a1, 0x0000017a, 0x00000000, 0x00050083, 0x00000009, 0x000001a2, 0x0000005f,
    0x000001a1, 0x00050051, 0x00000009, 0x000001a4, 0x0000017a, 0x00000001, 0x00050083, 0x00000009,
    0x000001a5, 0x0000005f, 0x000001a4, 0x00050085, 0x00000009, 0x000001a6, 0x000001a2, 0x000001a5,
    0x00050085, 0x00000009, 0x000001ac, 0x000001a1, 0x000001a5, 0x00050085, 0x00000009, 0x000001b2,
    0x000001a2, 0x000001a4, 0x00050085, 0x00000009, 0x000001b7, 0x000001a1, 0x000001a4, 0x00070050,
    0x0000000a, 0x000001b8, 0x000001a6, 0x000001ac, 0x000001b2, 0x000001b7, 0x00050041, 0x0000001e,
    0x000001c6, 0x00000188, 0x00000030, 0x0004003d, 0x0000000a, 0x000001c7, 0x000001c6, 0x00050041,
    0x0000001e, 0x000001c9, 0x00000188, 0x00000132, 0x0004003d, 0x0000000a, 0x000001ca, 0x000001c9,
    0x00050041, 0x0000001e, 0x000001cc, 0x00000188, 0x000000d6, 0x0004003d, 0x0000000a, 0x000001cd,
    0x000001cc, 0x00050041, 0x0000001e, 0x000001cf, 0x00000188, 0x000001bc, 0x0004003d, 0x0000000a,
    0x000001d0, 0x000001cf, 0x00050041, 0x0000001e, 0x000001d2, 0x00000188, 0x000001bd, 0x0004003d,
    0x0000000a, 0x000001d3, 0x000001d2, 0x00050051, 0x00000009, 0x000003b8, 0x000001cd, 0x00000000,
    0x00050085, 0x00000009, 0x000003b9, 0x00000071, 0x000003b8, 0x00050051, 0x00000009, 0x000003bb,
    0x000001cd, 0x00000001, 0x00050081, 0x00000009, 0x000003bc, 0x000003b9, 0x000003bb, 0x00050051,
    0x00000009, 0x000003be, 0x000001cd, 0x00000002, 0x00050085, 0x00000009, 0x000003bf, 0x00000071,
    0x000003be, 0x00050081, 0x00000009, 0x000003c0, 0x000003bc, 0x000003bf, 0x00050051, 0x00000009,
    0x000003c4, 0x000001ca, 0x00000000, 0x00050085, 0x00000009, 0x000003c5, 0x00000071, 0x000003c4,
    0x00050051, 0x00000009, 0x000003c7, 0x000001ca, 0x00000001, 0x00050081, 0x00000009, 0x000003c8,
    0x000003c5, 0x000003c7, 0x00050051, 0x00000009, 0x000003ca, 0x000001ca, 0x00000002, 0x00050085,
    0x00000009, 0x000003cb, 0x00000071, 0x000003ca, 0x00050081, 0x00000009, 0x000003cc, 0x000003c8,
    0x000003cb, 0x00050051, 0x00000009, 0x000003d0, 0x000001d0, 0x00000000, 0x00050085, 0x00000009,
    0x000003d1, 0x00000071, 0x000003d0, 0x00050051, 0x00000009, 0x000003d3, 0x000001d0, 0x00000001,
    0x00050081, 0x00000009, 0x000003d4, 0x000003d1, 0x000003d3, 0x00050051, 0x00000009, 0x000003d6,
    0x000001d0, 0x00000002, 0x00050085, 0x00000009, 0x000003d7, 0x00000071, 0x000003d6, 0x00050081,
    0x00000009, 0x000003d8, 0x000003d4, 0x000003d7, 0x00050051, 0x00000009, 0x000003dc, 0x000001c7,
    0x00000000, 0x00050085, 0x00000009, 0x000003dd, 0x00000071, 0x000003dc, 0x00050051, 0x00000009,
    0x000003df, 0x000001c7, 0x00000001, 0x00050081, 0x00000009, 0x000003e0, 0x000003dd, 0x000003df,
    0x00050051, 0x00000009, 0x000003e2, 0x000001c7, 0x00000002, 0x00050085, 0x00000009, 0x000003e3,
    0x00000071, 0x000003e2, 0x00050081, 0x00000009, 0x000003e4, 0x000003e0, 0x000003e3, 0x00050051,
    0x00000009, 0x000003e8, 0x000001d3, 0x00000000, 0x00050085, 0x00000009, 0x000003e9, 0x00000071,
    0x000003e8, 0x00050051, 0x00000009, 0x000003eb, 0x000001d3, 0x00000001, 0x00050081, 0x00000009,
    0x000003ec, 0x000003e9, 0x000003eb, 0x00050051, 0x00000009, 0x000003ee, 0x000001d3, 0x00000002,
    0x00050085, 0x00000009, 0x000003ef, 0x00000071, 0x000003ee, 0x00050081, 0x00000009, 0x000003f0,
    0x000003ec, 0x000003ef, 0x00050083, 0x00000009, 0x0000038e, 0x000003d8, 0x000003cc, 0x00050083,
    0x00000009, 0x00000391, 0x000003f0, 0x000003e4, 0x00050050, 0x0000001b, 0x00000392, 0x0000038e,
    0x00000391, 0x0006000c, 0x0000001b, 0x00000394, 0x00000001, 0x00000004, 0x00000392, 0x00050050,
    0x0000001b, 0x00000397, 0x000003d8, 0x000003f0, 0x00050050, 0x0000001b, 0x00000399, 0x000003c0,
    0x000003c0, 0x00050083, 0x0000001b, 0x0000039a, 0x00000397, 0x00000399, 0x0006000c, 0x0000001b,
    0x0000039b, 0x00000001, 0x00000004, 0x0000039a, 0x00050050, 0x0000001b, 0x0000039f, 0x000003cc,
    0x000003e4, 0x00050083, 0x0000001b, 0x000003a1, 0x00000399, 0x0000039f, 0x0006000c, 0x0000001b,
    0x000003a2, 0x00000001, 0x00000004, 0x000003a1, 0x0007000c, 0x0000001b, 0x000003a3, 0x00000001,
    0x00000028, 0x0000039b, 0x000003a2, 0x0007000c, 0x0000001b, 0x000003a4, 0x00000001, 0x00000028,
    0x000003a3, 0x000000b2, 0x00050088, 0x0000001b, 0x000003a5, 0x00000394, 0x000003a4, 0x0008000c,
    0x0000001b, 0x000003a8, 0x00000001, 0x0000002b, 0x000003a5, 0x000001ba, 0x00000591, 0x0005008e,
    0x0000001b, 0x000003ab, 0x00000392, 0x000001a6, 0x00050094, 0x00000009, 0x000003b1, 0x000003a8,
    0x000003a8, 0x00050085, 0x00000009, 0x000003b2, 0x000001a6, 0x000003b1, 0x00050041, 0x0000001e,
    0x000001e1, 0x00000188, 0x00000039, 0x0004003d, 0x0000000a, 0x000001e2, 0x000001e1, 0x0004003d,
    0x0000000a, 0x000001e5, 0x000001cc, 0x0004003d, 0x0000000a, 0x000001e8, 0x000001cf, 0x00050041,
    0x0000001e, 0x000001ea, 0x00000188, 0x000001d7, 0x0004003d, 0x0000000a, 0x000001eb, 0x000001ea,
    0x00050041, 0x0000001e, 0x000001ed, 0x00000188, 0x000001d8, 0x0004003d, 0x0000000a, 0x000001ee,
    0x000001ed, 0x00050051, 0x00000009, 0x00000439, 0x000001e8, 0x00000000, 0x00050085, 0x00000009,
    0x0000043a, 0x00000071, 0x00000439, 0x00050051, 0x00000009, 0x0000043c, 0x000001e8, 0x00000001,
    0x00050081, 0x00000009, 0x0000043d, 0x0000043a, 0x0000043c, 0x00050051, 0x00000009, 0x0000043f,
    0x000001e8, 0x00000002, 0x00050085, 0x00000009, 0x00000440, 0x00000071, 0x0000043f, 0x00050081,
    0x00000009, 0x00000441, 0x0000043d, 0x00000440, 0x00050051, 0x00000009, 0x00000445, 0x000001e5,
    0x00000000, 0x00050085, 0x00000009, 0x00000446, 0x00000071, 0x00000445, 0x00050051, 0x00000009,
    0x00000448, 0x000001e5, 0x00000001, 0x00050081, 0x00000009, 0x00000449, 0x00000446, 0x00000448,
    0x00050051, 0x00000009, 0x0000044b, 0x000001e5, 0x00000002, 0x00050085, 0x00000009, 0x0000044c,
    0x00000071, 0x0000044b, 0x00050081, 0x00000009, 0x0000044d, 0x00000449, 0x0000044c, 0x00050051,
    0x00000009, 0x00000451, 0x000001eb, 0x00000000, 0x00050085, 0x00000009, 0x00000452, 0x00000071,
    0x00000451, 0x00050051, 0x00000009, 0x00000454, 0x000001eb, 0x00000001, 0x00050081, 0x00000009,
    0x00000455, 0x00000452, 0x00000454, 0x00050051, 0x00000009, 0x00000457, 0x000001eb, 0x00000002,
    0x00050085, 0x00000009, 0x00000458, 0x00000071, 0x00000457, 0x00050081, 0x00000009, 0x00000459,
    0x00000455, 0x00000458, 0x00050051, 0x00000009, 0x0000045d, 0x000001e2, 0x00000000, 0x00050085,
    0x00000009, 0x0000045e, 0x00000071, 0x0000045d, 0x00050051, 0x00000009, 0x00000460, 0x000001e2,
    0x00000001, 0x00050081, 0x00000009, 0x00000461, 0x0000045e, 0x00000460, 0x00050051, 0x00000009,
    0x00000463, 0x000001e2, 0x00000002, 0x00050085, 0x00000009, 0x00000464, 0x00000071, 0x00000463,
    0x00050081, 0x00000009, 0x00000465, 0x00000461, 0x00000464, 0x00050051, 0x00000009, 0x00000469,
    0x000001ee, 0x00000000, 0x00050085, 0x00000009, 0x0000046a, 0x00000071, 0x00000469, 0x00050051,
    0x00000009, 0x0000046c, 0x000001ee, 0x00000001, 0x00050081, 0x00000009, 0x0000046d, 0x0000046a,
    0x0000046c, 0x00050051, 0x00000009, 0x0000046f, 0x000001ee, 0x00000002, 0x00050085, 0x00000009,
    0x00000470, 0x00000071, 0x0000046f, 0x00050081, 0x00000009, 0x00000471, 0x0000046d, 0x00000470,
    0x00050083, 0x00000009, 0x0000040f, 0x00000459, 0x0000044d, 0x00050083, 0x00000009, 0x00000412,
    0x00000471, 0x00000465, 0x00050050, 0x0000001b, 0x00000413, 0x0000040f, 0x00000412, 0x0006000c,
    0x0000001b, 0x00000415, 0x00000001, 0x00000004, 0x00000413, 0x00050050, 0x0000001b, 0x00000418,
    0x00000459, 0x00000471, 0x00050050, 0x0000001b, 0x0000041a, 0x00000441, 0x00000441, 0x00050083,
    0x0000001b, 0x0000041b, 0x00000418, 0x0000041a, 0x0006000c, 0x0000001b, 0x0000041c, 0x00000001,
    0x00000004, 0x0000041b, 0x00050050, 0x0000001b, 0x00000420, 0x0000044d, 0x00000465, 0x00050083,
    0x0000001b, 0x00000422, 0x0000041a, 0x00000420, 0x0006000c, 0x0000001b, 0x00000423, 0x00000001,
    0x00000004, 0x00000422, 0x0007000c, 0x0000001b, 0x00000424, 0x00000001, 0x00000028, 0x0000041c,
    0x00000423, 0x0007000c, 0x0000001b, 0x00000425, 0x00000001, 0x00000028, 0x00000424, 0x000000b2,
    0x00050088, 0x0000001b, 0x00000426, 0x00000415, 0x00000425, 0x0008000c, 0x0000001b, 0x00000429,
    0x00000001, 0x0000002b, 0x00000426, 0x000001ba, 0x00000591, 0x0005008e, 0x0000001b, 0x0000042c,
    0x00000413, 0x000001ac, 0x00050081, 0x0000001b, 0x0000042e, 0x000003ab, 0x0000042c, 0x00050094,
    0x00000009, 0x00000432, 0x00000429, 0x00000429, 0x00050085, 0x00000009, 0x00000433, 0x000001ac,
    0x00000432, 0x00050081, 0x00000009, 0x00000435, 0x000003b2, 0x00000433, 0x0004003d, 0x0000000a,
    0x000001fd, 0x000001cc, 0x00050041, 0x0000001e, 0x000001ff, 0x00000188, 0x000001f2, 0x0004003d,
    0x0000000a, 0x00000200, 0x000001ff, 0x0004003d, 0x0000000a, 0x00000203, 0x000001d2, 0x0004003d,
    0x0000000a, 0x00000206, 0x000001ed, 0x00050041, 0x0000001e, 0x00000208, 0x00000188, 0x000001f3,
    0x0004003d, 0x0000000a, 0x00000209, 0x00000208, 0x00050051, 0x00000009, 0x000004ba, 0x00000203,
    0x00000000, 0x00050085, 0x00000009, 0x000004bb, 0x00000071, 0x000004ba, 0x00050051, 0x00000009,
    0x000004bd, 0x00000203, 0x00000001, 0x00050081, 0x00000009, 0x000004be, 0x000004bb, 0x000004bd,
    0x00050051, 0x00000009, 0x000004c0, 0x00000203, 0x00000002, 0x00050085, 0x00000009, 0x000004c1,
    0x00000071, 0x000004c0, 0x00050081, 0x00000009, 0x000004c2, 0x000004be, 0x000004c1, 0x00050051,
    0x00000009, 0x000004c6, 0x00000200, 0x00000000, 0x00050085, 0x00000009, 0x000004c7, 0x00000071,
    0x000004c6, 0x00050051, 0x00000009, 0x000004c9, 0x00000200, 0x00000001, 0x00050081, 0x00000009,
    0x000004ca, 0x000004c7, 0x000004c9, 0x00050051, 0x00000009, 0x000004cc, 0x00000200, 0x00000002,
    0x00050085, 0x00000009, 0x000004cd, 0x00000071, 0x000004cc, 0x00050081, 0x00000009, 0x000004ce,
    0x000004ca, 0x000004cd, 0x00050051, 0x00000009, 0x000004d2, 0x00000206, 0x00000000, 0x00050085,
    0x00000009, 0x000004d3, 0x00000071, 0x000004d2, 0x00050051, 0x00000009, 0x000004d5, 0x00000206,
    0x00000001, 0x00050081, 0x00000009, 0x000004d6, 0x000004d3, 0x000004d5, 0x00050051, 0x00000009,
    0x000004d8, 0x00000206, 0x00000002, 0x00050085, 0x00000009, 0x000004d9, 0x00000071, 0x000004d8,
    0x00050081, 0x00000009, 0x000004da, 0x000004d6, 0x000004d9, 0x00050051, 0x00000009, 0x000004de,
    0x000001fd, 0x00000000, 0x00050085, 0x00000009, 0x000004df, 0x00000071, 0x000004de, 0x00050051,
    0x00000009, 0x000004e1, 0x000001fd, 0x00000001, 0x00050081, 0x00000009, 0x000004e2, 0x000004df,
    0x000004e1, 0x00050051, 0x00000009, 0x000004e4, 0x000001fd, 0x00000002, 0x00050085, 0x00000009,
    0x000004e5, 0x00000071, 0x000004e4, 0x00050081, 0x00000009, 0x000004e6, 0x000004e2, 0x000004e5,
    0x00050051, 0x00000009, 0x000004ea, 0x00000209, 0x00000000, 0x00050085, 0x00000009, 0x000004eb,
    0x00000071, 0x000004ea, 0x00050051, 0x00000009, 0x000004ed, 0x00000209, 0x00000001, 0x00050081,
    0x00000009, 0x000004ee, 0x000004eb, 0x000004ed, 0x00050051, 0x00000009, 0x000004f0, 0x00000209,
    0x00000002, 0x00050085, 0x00000009, 0x000004f1, 0x00000071, 0x000004f0, 0x00050081, 0x00000009,
    0x000004f2, 0x000004ee, 0x000004f1, 0x00050083, 0x00000009, 0x00000490, 0x000004da, 0x000004ce,
    0x00050083, 0x00000009, 0x00000493, 0x000004f2, 0x000004e6, 0x00050050, 0x0000001b, 0x00000494,
    0x00000490, 0x00000493, 0x0006000c, 0x0000001b, 0x00000496, 0x00000001, 0x00000004, 0x00000494,
    0x00050050, 0x0000001b, 0x00000499, 0x000004da, 0x000004f2, 0x00050050, 0x0000001b, 0x0000049b,
    0x000004c2, 0x000004c2, 0x00050083, 0x0000001b, 0x0000049c, 0x00000499, 0x0000049b, 0x0006000c,
    0x0000001b, 0x0000049d, 0x00000001, 0x00000004, 0x0000049c, 0x00050050, 0x0000001b, 0x000004a1,
    0x000004ce, 0x000004e6, 0x00050083, 0x0000001b, 0x000004a3, 0x0000049b, 0x000004a1, 0x0006000c,
    0x0000001b, 0x000004a4, 0x00000001, 0x00000004, 0x000004a3, 0x0007000c, 0x0000001b, 0x000004a5,
    0x00000001, 0x00000028, 0x0000049d, 0x000004a4, 0x0007000c, 0x0000001b, 0x000004a6, 0x00000001,
    0x00000028, 0x000004a5, 0x000000b2, 0x00050088, 0x0000001b, 0x000004a7, 0x00000496, 0x000004a6,
    0x0008000c, 0x0000001b, 0x000004aa, 0x00000001, 0x0000002b, 0x000004a7, 0x000001ba, 0x00000591,
    0x0005008e, 0x0000001b, 0x000004ad, 0x00000494, 0x000001b2, 0x00050081, 0x0000001b, 0x000004af,
    0x0000042e, 0x000004ad, 0x00050094, 0x00000009, 0x000004b3, 0x000004aa, 0x000004aa, 0x00050085,
    0x00000009, 0x000004b4, 0x000001b2, 0x000004b3, 0x00050081, 0x00000009, 0x000004b6, 0x00000435,
    0x000004b4, 0x0004003d, 0x0000000a, 0x00000219, 0x000001cf, 0x0004003d, 0x0000000a, 0x0000021c,
    0x000001d2, 0x0004003d, 0x0000000a, 0x0000021f, 0x000001ed, 0x00050041, 0x0000001e, 0x00000221,
    0x00000188, 0x0000020d, 0x0004003d, 0x0000000a, 0x00000222, 0x00000221, 0x00050041, 0x0000001e,
    0x00000224, 0x00000188, 0x0000020e, 0x0004003d, 0x0000000a, 0x00000225, 0x00000224, 0x00050051,
    0x00000009, 0x0000053b, 0x0000021f, 0x00000000, 0x00050085, 0x00000009, 0x0000053c, 0x00000071,
    0x0000053b, 0x00050051, 0x00000009, 0x0000053e, 0x0000021f, 0x00000001, 0x00050081, 0x00000009,
    0x0000053f, 0x0000053c, 0x0000053e, 0x00050051, 0x00000009, 0x00000541, 0x0000021f, 0x00000002,
    0x00050085, 0x00000009, 0x00000542, 0x00000071, 0x00000541, 0x00050081, 0x00000009, 0x00000543,
    0x0000053f, 0x00000542, 0x00050051, 0x00000009, 0x00000547, 0x0000021c, 0x00000000, 0x00050085,
    0x00000009, 0x00000548, 0x00000071, 0x00000547, 0x00050051, 0x00000009, 0x0000054a, 0x0000021c,
    0x00000001, 0x00050081, 0x00000009, 0x0000054b, 0x00000548, 0x0000054a, 0x00050051, 0x00000009,
    0x0000054d, 0x0000021c, 0x00000002, 0x00050085, 0x00000009, 0x0000054e, 0x00000071, 0x0000054d,
    0x00050081, 0x00000009, 0x0000054f, 0x0000054b, 0x0000054e, 0x00050051, 0x00000009, 0x00000553,
    0x00000222, 0x00000000, 0x00050085, 0x00000009, 0x00000554, 0x00000071, 0x00000553, 0x00050051,
    0x00000009, 0x00000556, 0x00000222, 0x00000001, 0x00050081, 0x00000009, 0x00000557, 0x00000554,
    0x00000556, 0x00050051, 0x00000009, 0x00000559, 0x00000222, 0x00000002, 0x00050085, 0x00000009,
    0x0000055a, 0x00000071, 0x00000559, 0x00050081, 0x00000009, 0x0000055b, 0x00000557, 0x0000055a,
    0x00050051, 0x00000009, 0x0000055f, 0x00000219, 0x00000000, 0x00050085, 0x00000009, 0x00000560,
    0x00000071, 0x0000055f, 0x00050051, 0x00000009, 0x00000562, 0x00000219, 0x00000001, 0x00050081,
    0x00000009, 0x00000563, 0x00000560, 0x00000562, 0x00050051, 0x00000009, 0x00000565, 0x00000219,
    0x00000002, 0x00050085, 0x00000009, 0x00000566, 0x00000071, 0x00000565, 0x00050081, 0x00000009,
    0x00000567, 0x00000563, 0x00000566, 0x00050051, 0x00000009, 0x0000056b, 0x00000225, 0x00000000,
    0x00050085, 0x00000009, 0x0000056c, 0x00000071, 0x0000056b, 0x00050051, 0x00000009, 0x0000056e,
    0x00000225, 0x00000001, 0x00050081, 0x00000009, 0x0000056f, 0x0000056c, 0x0000056e, 0x00050051,
    0x00000009, 0x00000571, 0x00000225, 0x00000002, 0x00050085, 0x00000009, 0x00000572, 0x00000071,
    0x00000571, 0x00050081, 0x00000009, 0x00000573, 0x0000056f, 0x00000572, 0x00050083, 0x00000009,
    0x00000511, 0x0000055b, 0x0000054f, 0x00050083, 0x00000009, 0x00000514, 0x00000573, 0x00000567,
    0x00050050, 0x0000001b, 0x00000515, 0x00000511, 0x00000514, 0x0006000c, 0x0000001b, 0x00000517,
    0x00000001, 0x00000004, 0x00000515, 0x00050050, 0x0000001b, 0x0000051a, 0x0000055b, 0x00000573,
    0x00050050, 0x0000001b, 0x0000051c, 0x00000543, 0x00000543, 0x00050083, 0x0000001b, 0x0000051d,
    0x0000051a, 0x0000051c, 0x0006000c, 0x0000001b, 0x0000051e, 0x00000001, 0x00000004, 0x0000051d,
    0x00050050, 0x0000001b, 0x00000522, 0x0000054f, 0x00000567, 0x00050083, 0x0000001b, 0x00000524,
    0x0000051c, 0x00000522, 0x0006000c, 0x0000001b, 0x00000525, 0x00000001, 0x00000004, 0x00000524,
    0x0007000c, 0x0000001b, 0x00000526, 0x00000001, 0x00000028, 0x0000051e, 0x00000525, 0x0007000c,
    0x0000001b, 0x00000527, 0x00000001, 0x00000028, 0x00000526, 0x000000b2, 0x00050088, 0x0000001b,
    0x00000528, 0x00000517, 0x00000527, 0x0008000c, 0x0000001b, 0x0000052b, 0x00000001, 0x0000002b,
    0x00000528, 0x000001ba, 0x00000591, 0x0005008e, 0x0000001b, 0x0000052e, 0x00000515, 0x000001b7,
    0x00050081, 0x0000001b, 0x00000530, 0x000004af, 0x0000052e, 0x00050094, 0x00000009, 0x00000534,
    0x0000052b, 0x0000052b, 0x00050085, 0x00000009, 0x00000535, 0x000001b7, 0x00000534, 0x00050081,
    0x00000009, 0x00000537, 0x000004b6, 0x00000535, 0x00050094, 0x00000009, 0x0000022b, 0x00000530,
    0x00000530, 0x000500b8, 0x000000cf, 0x0000022d, 0x0000022b, 0x0000022c, 0x000300f7, 0x00000230,
    0x00000000, 0x000400fa, 0x0000022d, 0x0000022f, 0x00000232, 0x000200f8, 0x0000022f, 0x000200f9,
    0x00000230, 0x000200f8, 0x00000232, 0x0006000c, 0x0000001b, 0x00000234, 0x00000001, 0x00000045,
    0x00000530, 0x000200f9, 0x00000230, 0x000200f8, 0x00000230, 0x000700f5, 0x0000001b, 0x0000057f,
    0x00000231, 0x0000022f, 0x00000234, 0x00000232, 0x00050085, 0x00000009, 0x00000237, 0x00000071,
    0x00000537, 0x0008000c, 0x00000009, 0x00000238, 0x00000001, 0x0000002b, 0x00000237, 0x00000054,
    0x0000005f, 0x00050085, 0x00000009, 0x0000023b, 0x00000238, 0x00000238, 0x00050051, 0x00000009,
    0x0000023e, 0x0000057f, 0x00000000, 0x0006000c, 0x00000009, 0x0000023f, 0x00000001, 0x00000004,
    0x0000023e, 0x00050051, 0x00000009, 0x00000241, 0x0000057f, 0x00000001, 0x0006000c, 0x00000009,
    0x00000242, 0x00000001, 0x00000004, 0x00000241, 0x0007000c, 0x00000009, 0x00000243, 0x00000001,
    0x00000028, 0x0000023f, 0x00000242, 0x00050088, 0x00000009, 0x00000244, 0x0000005f, 0x00000243,
    0x0008000c, 0x00000009, 0x00000246, 0x00000001, 0x0000002e, 0x0000005f, 0x00000244, 0x0000023b,
    0x00050085, 0x00000009, 0x00000248, 0x00000071, 0x0000023b, 0x00050083, 0x00000009, 0x00000249,
    0x0000005f, 0x00000248, 0x00050050, 0x0000001b, 0x0000024a, 0x00000246, 0x00000249, 0x0008000c,
    0x00000009, 0x0000024e, 0x00000001, 0x0000002e, 0x00000071, 0x0000024c, 0x0000023b, 0x000200f9,
    0x00000253, 0x000200f8, 0x00000253, 0x000700f5, 0x0000000f, 0x00000583, 0x00000251, 0x00000230,
    0x00000298, 0x00000254, 0x000700f5, 0x00000009, 0x00000582, 0x00000054, 0x00000230, 0x00000290,
    0x00000254, 0x000700f5, 0x00000006, 0x00000581, 0x00000030, 0x00000230, 0x0000029a, 0x00000254,
    0x000500b1, 0x000000cf, 0x00000259, 0x00000581, 0x00000183, 0x000400f6, 0x00000255, 0x00000254,
    0x00000000, 0x000400fa, 0x00000259, 0x00000254, 0x00000255, 0x000200f8, 0x00000254, 0x0003003e,
    0x0000025c, 0x00000193, 0x00050041, 0x00000008, 0x0000025d, 0x0000025c, 0x00000581, 0x0004003d,
    0x00000007, 0x0000025e, 0x0000025d, 0x0004006f, 0x0000001b, 0x0000025f, 0x0000025e, 0x00050083,
    0x0000001b, 0x00000261, 0x0000025f, 0x0000017a, 0x00050094, 0x00000009, 0x00000265, 0x00000261,
    0x0000057f, 0x0004007f, 0x00000009, 0x00000269, 0x00000241, 0x00050050, 0x0000001b, 0x0000026c,
    0x00000269, 0x0000023e, 0x00050094, 0x00000009, 0x0000026d, 0x00000261, 0x0000026c, 0x00050050,
    0x0000001b, 0x0000026e, 0x00000265, 0x0000026d, 0x00050085, 0x0000001b, 0x00000270, 0x0000026e,
    0x0000024a, 0x00050094, 0x00000009, 0x00000274, 0x00000270, 0x00000270, 0x00050088, 0x00000009,
    0x00000276, 0x0000005f, 0x0000024e, 0x0007000c, 0x00000009, 0x00000277, 0x00000001, 0x00000025,
    0x00000274, 0x00000276, 0x00050085, 0x00000009, 0x0000027b, 0x0000024e, 0x00000277, 0x00050083,
    0x00000009, 0x0000027c, 0x0000027b, 0x0000005f, 0x00050085, 0x00000009, 0x00000280, 0x0000027e,
    0x00000277, 0x00050083, 0x00000009, 0x00000281, 0x00000280, 0x0000005f, 0x00050085, 0x00000009,
    0x00000285, 0x00000283, 0x00000281, 0x00050085, 0x00000009, 0x00000287, 0x00000285, 0x00000281,
    0x00050083, 0x00000009, 0x00000289, 0x00000287, 0x00000288, 0x00050085, 0x00000009, 0x0000028b,
    0x00000289, 0x0000027c, 0x00050085, 0x00000009, 0x0000028d, 0x0000028b, 0x0000027c, 0x00050081,
    0x00000009, 0x00000290, 0x00000582, 0x0000028d, 0x00050041, 0x0000001e, 0x00000293, 0x00000188,
    0x00000581, 0x0004003d, 0x0000000a, 0x00000294, 0x00000293, 0x0008004f, 0x0000000f, 0x00000295,
    0x00000294, 0x00000294, 0x00000000, 0x00000001, 0x00000002, 0x0005008e, 0x0000000f, 0x00000296,
    0x00000295, 0x0000028d, 0x00050081, 0x0000000f, 0x00000298, 0x00000583, 0x00000296, 0x00050080,
    0x00000006, 0x0000029a, 0x00000581, 0x00000039, 0x000200f9, 0x00000253, 0x000200f8, 0x00000255,
    0x0004003d, 0x0000000a, 0x0000029d, 0x000001cc, 0x0004003d, 0x0000000a, 0x0000029f, 0x000001cf,
    0x0007000c, 0x0000000a, 0x000002a0, 0x00000001, 0x00000025, 0x0000029d, 0x0000029f, 0x0004003d,
    0x0000000a, 0x000002a2, 0x000001d2, 0x0004003d, 0x0000000a, 0x000002a4, 0x000001ed, 0x0007000c,
    0x0000000a, 0x000002a5, 0x00000001, 0x00000025, 0x000002a2, 0x000002a4, 0x0007000c, 0x0000000a,
    0x000002a6, 0x00000001, 0x00000025, 0x000002a0, 0x000002a5, 0x0004003d, 0x0000000a, 0x000002a9,
    0x000001cc, 0x0004003d, 0x0000000a, 0x000002ab, 0x000001cf, 0x0007000c, 0x0000000a, 0x000002ac,
    0x00000001, 0x00000028, 0x000002a9, 0x000002ab, 0x0004003d, 0x0000000a, 0x000002ae, 0x000001d2,
    0x0004003d, 0x0000000a, 0x000002b0, 0x000001ed, 0x0007000c, 0x0000000a, 0x000002b1, 0x00000001,
    0x00000028, 0x000002ae, 0x000002b0, 0x0007000c, 0x0000000a, 0x000002b2, 0x00000001, 0x00000028,
    0x000002ac, 0x000002b1, 0x0006000c, 0x00000009, 0x000002b4, 0x00000001, 0x00000004, 0x00000582,
    0x000500ba, 0x000000cf, 0x000002b5, 0x000002b4, 0x00000116, 0x000300f7, 0x000002b8, 0x00000000,
    0x000400fa, 0x000002b5, 0x000002b7, 0x000002bd, 0x000200f8, 0x000002b7, 0x00060050, 0x0000000f,
    0x000002bb, 0x00000582, 0x00000582, 0x00000582, 0x00050088, 0x0000000f, 0x000002bc, 0x00000583,
    0x000002bb, 0x000200f9, 0x000002b8, 0x000200f8, 0x000002bd, 0x0004003d, 0x0000000a, 0x000002bf,
    0x000001cc, 0x0008004f, 0x0000000f, 0x000002c0, 0x000002bf, 0x000002bf, 0x00000000, 0x00000001,
    0x00000002, 0x000200f9, 0x000002b8, 0x000200f8, 0x000002b8, 0x000700f5, 0x0000000f, 0x00000584,
    0x000002bc, 0x000002b7, 0x000002c0, 0x000002bd, 0x0008004f, 0x0000000f, 0x000002c3, 0x000002a6,
    0x000002a6, 0x00000000, 0x00000001, 0x00000002, 0x0008004f, 0x0000000f, 0x000002c5, 0x000002b2,
    0x000002b2, 0x00000000, 0x00000001, 0x00000002, 0x0008000c, 0x0000000f, 0x000002c6, 0x00000001,
    0x0000002b, 0x00000584, 0x000002c3, 0x000002c5, 0x00050085, 0x0000000f, 0x000002c9, 0x000002c6,
    0x000002c6, 0x0007000c, 0x0000000f, 0x000002cc, 0x00000001, 0x00000025, 0x000002c9, 0x00000592,
    0x00050051, 0x00000009, 0x00000577, 0x000002cc, 0x00000000, 0x00050051, 0x00000009, 0x00000579,
    0x000002cc, 0x00000001, 0x00050051, 0x00000009, 0x0000057b, 0x000002cc, 0x00000002, 0x0007000c,
    0x00000009, 0x0000057c, 0x00000001, 0x00000028, 0x00000579, 0x0000057b, 0x0007000c, 0x00000009,
    0x0000057d, 0x00000001, 0x00000028, 0x00000577, 0x0000057c, 0x00050083, 0x00000009, 0x000002d0,
    0x0000005f, 0x0000057d, 0x00060050, 0x0000000f, 0x000002d2, 0x000002d0, 0x000002d0, 0x000002d0,
    0x00050088, 0x0000000f, 0x000002d3, 0x000002cc, 0x000002d2, 0x0004003d, 0x00000151, 0x000002d4,
    0x00000153, 0x00060041, 0x0000001d, 0x000002d8, 0x00000188, 0x000000d6, 0x00000214, 0x0004003d,
    0x00000009, 0x000002d9, 0x000002d8, 0x00060041, 0x0000001d, 0x000002da, 0x00000188, 0x000001bc,
    0x00000214, 0x0004003d, 0x00000009, 0x000002db, 0x000002da, 0x00060041, 0x0000001d, 0x000002dc,
    0x00000188, 0x000001bd, 0x00000214, 0x0004003d, 0x00000009, 0x000002dd, 0x000002dc, 0x00060041,
    0x0000001d, 0x000002de, 0x00000188, 0x000001d8, 0x00000214, 0x0004003d, 0x00000009, 0x000002df,
    0x000002de, 0x00070050, 0x0000000a, 0x000002e0, 0x000002d9, 0x000002db, 0x000002dd, 0x000002df,
    0x00050094, 0x00000009, 0x000002e1, 0x000001b8, 0x000002e0, 0x00050051, 0x00000009, 0x000002e2,
    0x000002d3, 0x00000000, 0x00050051, 0x00000009, 0x000002e3, 0x000002d3, 0x00000001, 0x00050051,
    0x00000009, 0x000002e4, 0x000002d3, 0x00000002, 0x00070050, 0x0000000a, 0x000002e5, 0x000002e2,
    0x000002e3, 0x000002e4, 0x000002e1, 0x00040063, 0x000002d4, 0x000000cb, 0x000002e5, 0x000200f9,
    0x000002e8, 0x000200f8, 0x000002e8, 0x000100fd, 0x00010038,
];
// The two compiler outputs differ only in OpTypeImage Image Format (Rgba8=4, Rgba32f=1).
const SPV32: [u32; 3365] = {
    let mut words = SPV8;
    words[360] = 1;
    words
};

/// Mode-6 reconstruction adapter. This is the low-level frame ABI, not a
/// provider selector. The RSF core owns the context, capabilities, plan and
/// history. The `0x0384295B` engine owner is the only intended caller; no
/// title address or title layout is passed across the ABI.
pub(crate) mod reconstruction {
    use super::{Mode, Settings};
    use ash::vk::{self, Handle};
    use std::{ffi::c_void, mem::size_of, ptr};

    #[repr(C)]
    pub(crate) struct Camera {
        pub size: u32,
        pub abi: u32,
        pub view_to_clip: [f32; 16],
        pub clip_to_view: [f32; 16],
        pub view_to_world: [f32; 16],
        pub world_to_view: [f32; 16],
        pub clip_to_previous_clip: [f32; 16],
        pub jitter: [f32; 2],
        pub previous_jitter: [f32; 2],
        pub render: [u32; 2],
        pub output: [u32; 2],
        pub near: f32,
        pub far: f32,
        pub fov: f32,
        pub depth_inverted: u32,
        pub motion_jittered: u32,
        pub time_seconds: f32,
    }

    #[repr(C)]
    pub(crate) struct Record {
        pub size: u32,
        pub abi: u32,
        pub frame: u64,
        pub session: u64,
        pub view: u32,
        pub generation: u32,
        pub phase: u32,
        pub flags: u32,
        pub screen: u32,
        pub render: [u32; 2],
        pub output: [u32; 2],
        pub input_qpc: u64,
        pub time_ms: f32,
        pub camera: Camera,
        pub source_provenance: u32,
        pub source_qpc: u64,
        pub source_qpc_frequency: u64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub(crate) struct Surface {
        pub device: *mut c_void,
        pub image: u64,
        pub format: u32,
        pub width: u32,
        pub height: u32,
        pub layout: u32,
        pub copy_source: u32,
    }
    impl Surface {
        pub(crate) fn new(
            device: vk::Device,
            image: super::Image,
            format: vk::Format,
            layout: vk::ImageLayout,
            copy_source: bool,
        ) -> Self {
            Self {
                device: device.as_raw() as usize as *mut c_void,
                image: image.image.as_raw(),
                format: format.as_raw() as u32,
                width: image.extent.width,
                height: image.extent.height,
                layout: layout.as_raw() as u32,
                copy_source: u32::from(copy_source),
            }
        }
        fn is(
            self,
            device: *mut c_void,
            extent: [u32; 2],
            allowed: &[vk::Format],
            layout: vk::ImageLayout,
        ) -> bool {
            !device.is_null()
                && self.device == device
                && self.image != 0
                && [self.width, self.height] == extent
                && allowed.iter().any(|f| f.as_raw() as u32 == self.format)
                && self.layout == layout.as_raw() as u32
                && self.copy_source <= 1
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(crate) struct Sharpening {
        pub size: u32,
        pub abi: u32,
        pub mode: u32,
        pub sharpness: f32,
        pub mas: u32,
        pub motion_sharpness: f32,
        pub motion_threshold: f32,
        pub motion_scale_limit: f32,
        pub contrast_enabled: u32,
        pub contrast: f32,
        pub depth_scale: f32,
        pub depth_bias: f32,
        pub clamp_output: u32,
        pub debug: u32,
    }

    #[repr(C)]
    pub(crate) struct Packet {
        size: u32,
        abi: u32,
        record: *const Record,
        color: Surface,
        depth: Surface,
        motion: Surface,
        output: Surface,
        reactive: Surface,
        composition: Surface,
        motion_scale: [f32; 2],
        pre_exposure: f32,
        exposure: Surface,
        sharpening: Sharpening,
        log: Option<unsafe extern "C" fn(*mut c_void, *const std::ffi::c_char)>,
        log_user: *mut c_void,
        bias_current_color: Surface,
    }

    const _: () = {
        assert!(size_of::<Camera>() == 384);
        assert!(size_of::<Record>() == 480);
        assert!(size_of::<Surface>() == 40);
        assert!(size_of::<Sharpening>() == 56);
        assert!(size_of::<Packet>() == 424);
    };

    pub(crate) struct VerifiedInputs<'a> {
        pub record: &'a Record,
        pub color: Surface,
        pub depth: Surface,
        pub motion: Surface,
        pub output: Surface,
        pub exposure: Option<Surface>,
        pub reactive: Option<Surface>,
        pub composition: Option<Surface>,
        pub motion_scale: [f32; 2],
        pub pre_exposure: f32,
    }

    pub(crate) type Evaluate = unsafe extern "C" fn(*mut c_void, *mut c_void, *const Packet) -> i32;

    // Passed only by the RSF core owner; no SkylineVice DLL discovery or SDK
    // creation on the recording path. Lifetime is established by the caller.
    pub(crate) struct CoreSession {
        pub context: *mut c_void,
        pub evaluate: Evaluate,
        pub sharpening: Sharpening,
    }

    #[must_use]
    #[derive(Debug, PartialEq, Eq)]
    pub(crate) enum Evaluation {
        /// No provider was invoked; keep the engine resolve untouched.
        KeepEngineResolve,
        /// Accepted provider write into the engine output; still commit/fence it.
        OutputRecorded,
        /// Not a clean fallback: submit this command buffer as required by RSF,
        /// or retire the context before reuse. Do not publish a provider output.
        ProviderRefusedAfterCall(i32),
    }

    /// Mode-6 TAA2U caller must have proved conventions and all lease identities
    /// for the *same* engine frame/view/generation, already transitioned full
    /// level-zero resources, and supplied a core-planned/reset-aware session.
    /// Serialized; caller retains session and textures through completion,
    /// submits in original order, and calls the core's retire hook after reset.
    /// Never calls any Sony API or submits Vulkan work by itself.
    pub(crate) unsafe fn evaluate_mode6(
        settings: Settings,
        session: Option<&CoreSession>,
        cmd: vk::CommandBuffer,
        inputs: Option<VerifiedInputs<'_>>,
    ) -> Evaluation {
        if settings.mode != Mode::TemporalRequested {
            return Evaluation::KeepEngineResolve;
        }
        let (Some(core), Some(i)) = (session, inputs) else {
            return Evaluation::KeepEngineResolve;
        };
        let r = i.record;
        let c = &r.camera;
        let dev = i.color.device;
        let read = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        let dst = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
        let rgba = [vk::Format::R16G16B16A16_SFLOAT];
        let mask = [vk::Format::R8_UNORM];
        let required = [i.color.image, i.depth.image, i.motion.image, i.output.image];
        if cmd == vk::CommandBuffer::null()
            || core.context.is_null()
            || r.size as usize != size_of::<Record>()
            || r.abi != 2
            || c.size as usize != size_of::<Camera>()
            || c.abi != 1
            || r.session == 0
            || r.flags & 0x2 != 0
            || c.render != r.render
            || c.output != r.output
            || r.render == r.output
            || r.render
                .into_iter()
                .zip(r.output)
                .any(|(a, b)| a == 0 || a > b)
            || c.depth_inverted > 1
            || c.motion_jittered > 1
            || ![r.time_ms, c.time_seconds, c.near, c.fov, i.pre_exposure]
                .into_iter()
                .all(|v| v.is_finite() && v > 0.0)
            || !(c.far > c.near && c.fov < std::f32::consts::PI)
            || !c
                .jitter
                .iter()
                .chain(&c.previous_jitter)
                .chain(&c.view_to_clip)
                .chain(&c.clip_to_view)
                .chain(&c.view_to_world)
                .chain(&c.world_to_view)
                .chain(&c.clip_to_previous_clip)
                .all(|v| v.is_finite())
            || !i
                .motion_scale
                .into_iter()
                .all(|v| v.is_finite() && v != 0.0)
            || !i.color.is(dev, r.render, &rgba, read)
            || !i.depth.is(
                dev,
                r.render,
                &[vk::Format::D32_SFLOAT, vk::Format::R32_SFLOAT],
                read,
            )
            || !i
                .motion
                .is(dev, r.render, &[vk::Format::R16G16_SFLOAT], read)
            || !i.output.is(dev, r.output, &rgba, dst)
            || required[..3].contains(&i.output.image)
            || i.exposure.is_some_and(|s| {
                !s.is(
                    dev,
                    [1, 1],
                    &[vk::Format::R16_SFLOAT, vk::Format::R32_SFLOAT],
                    read,
                ) || s.image == i.output.image
            })
            || [i.reactive, i.composition]
                .into_iter()
                .flatten()
                .any(|s| !s.is(dev, r.render, &mask, read) || s.image == i.output.image)
        {
            return Evaluation::KeepEngineResolve;
        }
        let packet = Packet {
            size: size_of::<Packet>() as u32,
            abi: 2,
            record: r,
            color: i.color,
            depth: i.depth,
            motion: i.motion,
            output: i.output,
            reactive: i.reactive.unwrap_or_default(),
            composition: i.composition.unwrap_or_default(),
            motion_scale: i.motion_scale,
            pre_exposure: i.pre_exposure,
            exposure: i.exposure.unwrap_or_default(),
            sharpening: core.sharpening,
            log: None,
            log_user: ptr::null_mut(),
            bias_current_color: Surface::default(),
        };
        match unsafe {
            (core.evaluate)(core.context, cmd.as_raw() as usize as *mut c_void, &packet)
        } {
            0 => Evaluation::OutputRecorded,
            status => Evaluation::ProviderRefusedAfterCall(status),
        }
    }
}
