//! Native program production for the two proved ordinary Scaleform passes.
//! No guest shader/effect shell, linked-pass cookie, or AGC payload is produced.
//! In particular this does not replace the generic FXDB effect loader.

use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_ui_material::{
    UiFill, UiMaterialBranch, UiMaterialInput, UiTransformRows, lower_ui_program,
    resolve_ui_material,
};
use anyhow::{Context, Result};

#[derive(Clone, Copy)]
pub(crate) enum UiProgram {
    Solid,
    TexTg,
}

/// One copy per mounted catalog/provider lifetime. Binding to a draw still
/// needs the original effect/pass identity and the engine's live constants.
/// If either pair cannot be decoded, do not publish partial readiness.
pub(crate) struct MenuPrograms {
    solid: [Vec<u32>; 2],
    tex_tg: [Vec<u32>; 2],
}

impl MenuPrograms {
    pub(crate) fn prepare(readiness: &EffectReadiness) -> Result<Self> {
        Self::prepare_pair(readiness, readiness)
    }

    /// Use only once the archive owner reports its mounted full catalog. Some
    /// routes initialize the draw provider before that point; those must use
    /// `prepare` on the strict mode-zero readiness handed to the provider.
    /// `prepare_effect` is the mounted full catalog's lookup, injected by the arena
    /// composition so the UI does not name the mount.
    pub(crate) fn prepare_mounted(
        prepare_effect: impl Fn(&str) -> Result<EffectReadiness>,
    ) -> Result<Self> {
        let solid = prepare_effect("scaleform_shaders_base_text")?;
        let texture = prepare_effect("scaleform_shaders_base")?;
        Self::prepare_pair(&solid, &texture)
    }

    fn prepare_pair(solid: &EffectReadiness, texture: &EffectReadiness) -> Result<Self> {
        Ok(Self {
            solid: prepare_program(solid, UiProgram::Solid).context("prepare SF_Solid")?,
            tex_tg: prepare_program(texture, UiProgram::TexTg).context("prepare SF_TexTG")?,
        })
    }

    pub(crate) fn words(&self, program: UiProgram) -> &[Vec<u32>; 2] {
        match program {
            UiProgram::Solid => &self.solid,
            UiProgram::TexTg => &self.tex_tg,
        }
    }
}

fn prepare_program(readiness: &EffectReadiness, program: UiProgram) -> Result<[Vec<u32>; 2]> {
    let (fill_kind, selector, fill) = match program {
        UiProgram::Solid => (2, 0x800000, UiFill::Solid { bgra: [0; 4] }),
        UiProgram::TexTg => (
            5,
            1,
            UiFill::SingleTexture {
                sampled: (),
                uv: UiTransformRows([[0.; 4]; 2]),
            },
        ),
    };
    // The existing resolver verifies technique/variation, record fingerprint,
    // stage families/ordinals and local stage bytes. Only its .program is used;
    // these unused material values are NOT guest constants or GPU bindings.
    let material = resolve_ui_material(
        readiness,
        UiMaterialInput {
            branch: UiMaterialBranch::Ordinary,
            fill_kind,
            selector,
            position: UiTransformRows([[0.; 4]; 2]),
            fill,
        },
    )?;
    lower_ui_program(&material.program)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_zero};
    use ash::{Entry, vk};
    use std::{ffi::CStr, sync::Arc};

    fn local_catalog() -> Result<Arc<crate::startup_effect_db::EffectCatalog>> {
        let path = std::env::var_os("SKYLINEVICE_UI_FUSE_FXDB")
            .context("set SKYLINEVICE_UI_FUSE_FXDB to extracted mounted init member")?;
        let bytes = std::fs::read(path)?;
        let name = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
        let member = MountedMember {
            expected_path: name,
            opened_path: name,
            logical_len: bytes.len(),
            extended_stages: false,
        };
        Ok(Arc::new(decode_mode_zero(member, bytes.into())?))
    }

    #[test]
    #[ignore = "needs local mounted FXDB and an RTX 5080"]
    fn creates_both_programs_on_rtx_5080_without_guest_shader_objects() -> Result<()> {
        let catalog = local_catalog()?;
        let solid = EffectReadiness::build_for_effect(
            Arc::clone(&catalog),
            false,
            "scaleform_shaders_base_text",
        )?;
        let textured = EffectReadiness::build_for_effect(catalog, false, "scaleform_shaders_base")?;
        assert!(MenuPrograms::prepare(&solid).is_err());
        assert!(MenuPrograms::prepare(&textured).is_err());
        let programs = MenuPrograms::prepare_pair(&solid, &textured)?;
        let solid_program = programs.words(UiProgram::Solid);
        let tex_program = programs.words(UiProgram::TexTg);
        assert_ne!(solid_program[0], tex_program[0]);
        assert_ne!(solid_program[1], tex_program[1]);
        let entry = unsafe { Entry::load()? };
        let application = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
        let instance = unsafe {
            entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&application),
                None,
            )?
        };
        let result = (|| -> Result<()> {
            let physical = unsafe { instance.enumerate_physical_devices()? }
                .into_iter()
                .find(|&pd| {
                    let props = unsafe { instance.get_physical_device_properties(pd) };
                    unsafe { CStr::from_ptr(props.device_name.as_ptr()) }
                        .to_string_lossy()
                        .contains("RTX 5080")
                })
                .context("no RTX 5080 Vulkan physical device")?;
            let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
                .iter()
                .position(|q| {
                    q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                })
                .context("no graphics queue")?;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family as u32)
                .queue_priorities(&[1.])];
            let device = unsafe {
                instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                    None,
                )?
            };
            let result = (|| -> Result<()> {
                for words in solid_program.iter().chain(tex_program) {
                    let module = unsafe {
                        device.create_shader_module(
                            &vk::ShaderModuleCreateInfo::default().code(words),
                            None,
                        )?
                    };
                    unsafe { device.destroy_shader_module(module, None) };
                }
                use crate::startup_default_textures::DefaultTexture;
                let format = crate::vk_formats::engine_format_to_vk(0x1C, 0)
                    .context("map retail color format")?
                    .format;
                let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED;
                let limits = unsafe {
                    instance.get_physical_device_image_format_properties(
                        physical,
                        format,
                        vk::ImageType::TYPE_2D,
                        vk::ImageTiling::OPTIMAL,
                        usage,
                        vk::ImageCreateFlags::empty(),
                    )?
                };
                assert!(limits.sample_counts.contains(vk::SampleCountFlags::TYPE_1));
                let image_info = vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D {
                        width: 16,
                        height: 16,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage);
                let view_info = vk::ImageViewCreateInfo::default()
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .level_count(1)
                            .layer_count(1),
                    );
                let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
                let owned = Arc::new(unsafe {
                    DefaultTexture::create_sampled(&device, &memory, &image_info, view_info)?
                });
                crate::startup_ui_deferred_views::test_retained_view(owned.sampled_view(), owned);
                Ok(())
            })();
            unsafe { device.destroy_device(None) };
            result
        })();
        unsafe { instance.destroy_instance(None) };
        result
    }
}
