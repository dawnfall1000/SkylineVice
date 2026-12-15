//! MV-14 row 234, 036B64CD..036B654D. The scene cells hold opaque native
//! identities. Only the read-only depth wrapper goes through the reader choke.
use super::range81_targets::scene_color_binding;
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_reader_chokes::{ImageRole, NativeBinding, resolve_attachment},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_frame::startup_scene_registry::{SCENE_TARGETS, scene_extent};

const COLOUR: u32 = 0x0BF1_A3A0;
const SECONDARY: u32 = 0x0BF1_A418;
const DEPTH: u32 = 0x0BF6_DFC8;

#[derive(Debug)]
pub(super) struct Targets {
    pub(super) colour: NativeBinding,
    pub(super) secondary: Option<NativeBinding>,
    pub(super) depth: NativeBinding,
}

fn secondary_binding(token: usize) -> Result<NativeBinding> {
    let owners = SCENE_TARGETS.lock().ok().context("scene target registry poisoned")?;
    let owner = owners[10].as_ref().context("scene 10 unpublished")?;
    let [target] = owner.target.targets() else {
        bail!("expected a single full-resolution scene 10 target");
    };
    let primary = target.primary();
    ensure!(
        token != 0 && token == owner.publication[0] && token == primary.title,
        "scene 10 published {:#x}, primary {:#x}",
        owner.publication[0],
        primary.title
    );
    // SceneTarget::describe gives this primary colour and sampled usage.
    // The writable companion cannot stand in for the primary.
    ensure!(
        (owner.inputs.0[7], owner.inputs.1) == (0x2a, 0xa8)
            && primary.extent == scene_extent(&owner.inputs.0)
            && primary.samples == vk::SampleCountFlags::TYPE_1,
        "scene 10 primary disagrees with FullResolutionR32Uint allocation"
    );
    Ok(NativeBinding::Image {
        owner: "scene-10",
        role: ImageRole::Color,
        image: *primary.image,
        view: *primary.view,
        format: primary.format,
        extent: vk::Extent3D { width: primary.extent.width, height: primary.extent.height, depth: 1 },
        usage: vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
        range: primary.range,
        dimensions: (1, 1),
        clear: None,
        lease: owner.target.clone(),
    })
}

pub(super) fn acquire(image: usize, mem: &dyn TitleMemory) -> Result<Targets> {
    resolve(
        |cell| mem.global_ptr(cell),
        |cell, token| match cell {
            COLOUR => scene_color_binding(token).context("unpublished scene colour"),
            SECONDARY => secondary_binding(token),
            DEPTH => resolve_attachment(image, token).context("unresolved depth wrapper"),
            _ => unreachable!(),
        },
    )
}

fn resolve(
    read: impl Fn(u32) -> Result<usize>,
    lookup: impl Fn(u32, usize) -> Result<NativeBinding>,
) -> Result<Targets> {
    let mut extent = None;
    let mut slots = [None, None, None];
    let mut failures = Vec::new();
    for (slot, cell) in slots.iter_mut().zip([COLOUR, SECONDARY, DEPTH]) {
        let token = match read(cell) {
            Ok(0) if cell == SECONDARY => continue,
            Ok(0) => {
                failures.push(format!("[{cell:08X}] null"));
                continue;
            }
            Err(e) => {
                failures.push(format!("[{cell:08X}] unreadable: {e:#}"));
                continue;
            }
            Ok(token) => token,
        };
        let checked = lookup(cell, token).and_then(|binding| {
            let NativeBinding::Image { image, view, role, usage, range, format, extent: size, .. } = &binding else {
                bail!("resolved to a buffer");
            };
            let compatible = if cell == DEPTH {
                *role == ImageRole::Depth
                    && usage.contains(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT)
                    && range.aspect_mask.contains(vk::ImageAspectFlags::DEPTH)
                    && matches!(
                        *format,
                        vk::Format::D16_UNORM
                            | vk::Format::X8_D24_UNORM_PACK32
                            | vk::Format::D32_SFLOAT
                            | vk::Format::D16_UNORM_S8_UINT
                            | vk::Format::D24_UNORM_S8_UINT
                            | vk::Format::D32_SFLOAT_S8_UINT
                    )
            } else {
                *role == ImageRole::Color
                    && usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT)
                    && range.aspect_mask == vk::ImageAspectFlags::COLOR
                    && *format == if cell == COLOUR { vk::Format::R16G16B16A16_SFLOAT } else { vk::Format::R32_UINT }
            };
            ensure!(
                compatible
                    && *image != vk::Image::null()
                    && *view != vk::ImageView::null()
                    && range.base_mip_level == 0
                    && range.level_count == 1
                    && range.base_array_layer == 0
                    && range.layer_count == 1
                    && size.width > 0
                    && size.height > 0
                    && size.depth == 1,
                "incompatible attachment {binding:?} usage {usage:?} range {range:?}"
            );
            let expected = extent.get_or_insert(*size);
            ensure!(*size == *expected, "extent {size:?} differs from {expected:?}");
            Ok(binding)
        });
        match checked {
            Ok(binding) => *slot = Some(binding),
            Err(e) => failures.push(format!("[{cell:08X}] {token:#x}: {e:#}")),
        }
    }
    ensure!(
        failures.is_empty(),
        "MV-14 tile targets: {}. Resolved [colour, secondary, depth] {slots:?}",
        failures.join("; ")
    );
    let [Some(colour), secondary, Some(depth)] = slots else {
        unreachable!("missing required targets recorded above");
    };
    Ok(Targets { colour, secondary, depth })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use std::sync::Arc;

    fn binding(cell: u32, token: usize) -> Result<NativeBinding> {
        assert_eq!(token, cell as usize);
        let (role, format, usage, aspect) = match cell {
            DEPTH => (
                ImageRole::Depth,
                vk::Format::D32_SFLOAT,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                vk::ImageAspectFlags::DEPTH,
            ),
            COLOUR | SECONDARY => (
                ImageRole::Color,
                if cell == COLOUR { vk::Format::R16G16B16A16_SFLOAT } else { vk::Format::R32_UINT },
                vk::ImageUsageFlags::COLOR_ATTACHMENT,
                vk::ImageAspectFlags::COLOR,
            ),
            _ => panic!("unexpected cell"),
        };
        Ok(NativeBinding::Image {
            owner: "fixture",
            role,
            format,
            usage,
            image: vk::Image::from_raw(token as u64),
            view: vk::ImageView::from_raw(token as u64),
            extent: vk::Extent3D { width: 1280, height: 720, depth: 1 },
            range: vk::ImageSubresourceRange::default().aspect_mask(aspect).level_count(1).layer_count(1),
            dimensions: (1, 1),
            clear: None,
            lease: Arc::new(()),
        })
    }

    #[test]
    fn only_a_null_secondary_skips_lookup() {
        let targets = resolve(|cell| Ok(if cell == SECONDARY { 0 } else { cell as usize }), binding).unwrap();
        assert!(targets.secondary.is_none());
        assert!(resolve(|cell| Ok(cell as usize), binding).unwrap().secondary.is_some());
        let error = resolve(
            |cell| Ok(cell as usize),
            |cell, token| {
                ensure!(cell != SECONDARY, "stale primary");
                binding(cell, token)
            },
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("stale primary") && error.contains("0BF1A418"));
    }

    #[test]
    fn reports_all_bad_slots_and_extent_mismatches() {
        let error = resolve(
            |cell| Ok(cell as usize),
            |cell, token| {
                let mut b = binding(cell, token)?;
                if let NativeBinding::Image { usage, format, .. } = &mut b {
                    if cell == COLOUR {
                        *usage = vk::ImageUsageFlags::SAMPLED;
                    } else {
                        *format = vk::Format::R32_SFLOAT;
                    }
                }
                Ok(b)
            },
        )
        .unwrap_err()
        .to_string();
        for cell in ["0BF1A3A0", "0BF1A418", "0BF6DFC8"] {
            assert!(error.contains(cell));
        }
        let error = resolve(
            |cell| Ok(cell as usize),
            |cell, token| {
                let mut b = binding(cell, token)?;
                if cell == DEPTH {
                    if let NativeBinding::Image { extent, .. } = &mut b {
                        extent.width /= 2;
                    }
                }
                Ok(b)
            },
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("differs from"));
    }
}
