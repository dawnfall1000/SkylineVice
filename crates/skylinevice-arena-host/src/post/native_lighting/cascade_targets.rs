//! 0644F7C5..0644F866 selects both standalone colors before optional depth.
//! Return their leases in render order. The recording owner handles pending clears.
use super::title::{Addr, TitleRead};
use crate::startup_reader_chokes::{self, ImageRole, NativeBinding};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;

const CELLS: [u32; 3] = [0x0BE8_5BD0, 0x0BE8_5BD8, 0x0BE8_5BE0];

pub(super) fn acquire(
    title: &dyn TitleRead,
    image: usize,
) -> Result<Option<Vec<(u64, NativeBinding)>>> {
    acquire_with(title, |wrapper| {
        startup_reader_chokes::resolve_attachment(image, wrapper)
    })
}

fn acquire_with(
    title: &dyn TitleRead,
    mut resolve: impl FnMut(usize) -> Option<NativeBinding>,
) -> Result<Option<Vec<(u64, NativeBinding)>>> {
    let read = |slot: usize| title.u64(Addr::Global(CELLS[slot]));
    let colors = [read(0), read(1)];
    // 0644F7E3 jumps to the epilogue before even reading 0BE85BE0.
    if colors.iter().all(Result::is_ok) && colors.iter().any(|c| matches!(c, Ok(0))) {
        return Ok(None);
    }
    let mut bindings = Vec::with_capacity(3);
    let mut resolved = Vec::new();
    let mut failures = Vec::new();
    let mut images = Vec::new();
    let mut size = None;
    for (slot, word) in colors
        .into_iter()
        .chain(std::iter::once_with(|| read(2)))
        .enumerate()
    {
        let cell = CELLS[slot];
        let wrapper = match word {
            Ok(0) if slot == 2 => continue,
            Ok(0) => {
                failures.push(format!("{cell:08X} null color"));
                continue;
            }
            Ok(w) => w,
            Err(e) => {
                failures.push(format!("{cell:08X} cell read: {e:#}"));
                continue;
            }
        };
        let mut source = format!("{cell:08X} wrapper={wrapper:#x}");
        let result = (|| -> Result<NativeBinding> {
            let at = wrapper.checked_add(8).context("backing address overflow")?;
            let backing = title.u64(Addr::Ptr(at)).context("backing read")?;
            source.push_str(&format!(" backing={backing:#x}"));
            let binding = resolve(usize::try_from(wrapper)?).context("no native attachment")?;
            let NativeBinding::Image {
                image,
                view,
                role,
                usage,
                range,
                dimensions,
                format,
                extent,
                ..
            } = &binding
            else {
                bail!("buffer in attachment slot")
            };
            let (expected, required, aspect) = if slot == 2 {
                (
                    ImageRole::Depth,
                    vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                    vk::ImageAspectFlags::DEPTH,
                )
            } else {
                (
                    ImageRole::Color,
                    vk::ImageUsageFlags::COLOR_ATTACHMENT,
                    vk::ImageAspectFlags::COLOR,
                )
            };
            ensure!(
                *image != vk::Image::null()
                    && *view != vk::ImageView::null()
                    && *format != vk::Format::UNDEFINED,
                "invalid handles or format {binding:?}"
            );
            ensure!(
                *role == expected && usage.contains(required),
                "expected {expected:?}, got {binding:?} usage={usage:?}"
            );
            let allowed = if slot == 2 {
                aspect | vk::ImageAspectFlags::STENCIL
            } else {
                aspect
            };
            ensure!(
                range.aspect_mask.contains(aspect)
                    && allowed.contains(range.aspect_mask)
                    && range.level_count == 1
                    && range.base_mip_level < dimensions.0
                    && range.layer_count == 1
                    && range.base_array_layer < dimensions.1,
                "invalid range {range:?} dimensions={dimensions:?}"
            );
            let mip = range.base_mip_level;
            ensure!(
                extent.width > 0
                    && extent.height > 0
                    && extent.depth == 1
                    && mip < extent.width.max(extent.height).ilog2() + 1,
                "invalid extent {extent:?} mip={mip}"
            );
            let actual = ((extent.width >> mip).max(1), (extent.height >> mip).max(1));
            ensure!(
                size.is_none_or(|s| s == actual),
                "extent {actual:?} differs from {size:?}"
            );
            ensure!(!images.contains(image), "duplicate attachment {image:?}");
            size = Some(actual);
            images.push(*image);
            Ok(binding)
        })();
        match result {
            Ok(binding) => {
                resolved.push(format!("{source} {binding:?}"));
                bindings.push((wrapper, binding));
            }
            Err(e) => failures.push(format!("{source}: {e:#}")),
        }
    }
    ensure!(
        failures.is_empty(),
        "cascade attachments failed {failures:?}, resolved {resolved:?}"
    );
    Ok(Some(bindings))
}

pub(super) fn wait(title: &dyn TitleRead) -> Result<()> {
    // Both arms consume the recording thread's context, including the direct
    // path at 082125B3 when the async dispatcher is disabled.
    let enabled = title.u8(Addr::Global(0x0CDC_79E0))?;
    bail!("08212500 cascade synchronization needs native epoch/ticket owner (dispatch={enabled})")
}

pub(super) fn record(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    title: &dyn TitleRead,
    image: usize,
    view: u64,
    cascades: u32,
    alternate: bool,
    needs_wait: bool,
) -> Result<()> {
    use super::decl;
    use crate::native_mainview::services;

    let targets = acquire(title, image);
    if needs_wait {
        wait(title)
            .with_context(|| format!("cascade view {view:#x} independent targets {targets:?}"))?;
    }
    let Some(targets) = targets
        .with_context(|| format!("view={view:#x} cascades={cascades} alternate={alternate}"))?
    else {
        super::log_once("cascade-null-color", || {
            "MV-07 0644F7E3 null color return".into()
        });
        return Ok(());
    };
    for (_, binding) in &targets {
        ensure!(
            matches!(
                binding,
                NativeBinding::Image {
                    dimensions: (1, 1),
                    ..
                }
            ),
            "cascade requires subresource tracking for {binding:?}"
        );
    }
    let command = *ctx.segment().context("cascade command segment")?;
    for ((wrapper, _), row) in targets.iter().zip(decl::PREPASS.iter()) {
        ctx.declare()?
            .declare_title(row.lane, *wrapper, decl::WHOLE, row.kind)?;
    }
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.command == command && rec.key.is_some(),
            "cascade recording mismatch"
        );
        for (_, binding) in &targets {
            if let NativeBinding::Image { image: handle, .. } = binding {
                startup_reader_chokes::drain_first_init_of(rec, image, *handle)?;
            }
            startup_reader_chokes::prepare_attachment(rec, image, binding)?;
        }
        Ok(())
    })?;
    bail!(
        "MV-07 prepared {targets:?} view={view:#x} cascades={cascades} alternate={alternate}, missing 0164DB80 shared resources before cascade lists"
    )
}

#[cfg(test)]
mod tests {
    use super::super::title::fake::FakeTitle;
    use super::*;
    use ash::vk::Handle;
    use std::sync::Arc;

    fn title() -> FakeTitle {
        let mut t = FakeTitle::default();
        for (i, cell) in CELLS.into_iter().enumerate() {
            let w = 0x1000 * (i as u64 + 1);
            t.put_u64(Addr::Global(cell), w);
            t.put_u64(Addr::Ptr(w + 8), w + 0x100);
        }
        t
    }

    fn binding(w: usize) -> NativeBinding {
        let depth = w == 0x3000;
        NativeBinding::Image {
            owner: "fixture",
            role: if depth {
                ImageRole::Depth
            } else {
                ImageRole::Color
            },
            image: vk::Image::from_raw(w as u64),
            view: vk::ImageView::from_raw(w as u64 + 1),
            format: if depth {
                vk::Format::D32_SFLOAT
            } else {
                vk::Format::R8_UNORM
            },
            extent: vk::Extent3D {
                width: 128,
                height: 128,
                depth: 1,
            },
            usage: if depth {
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
            } else {
                vk::ImageUsageFlags::COLOR_ATTACHMENT
            },
            range: vk::ImageSubresourceRange::default()
                .layer_count(1)
                .level_count(1)
                .aspect_mask(if depth {
                    vk::ImageAspectFlags::DEPTH
                } else {
                    vk::ImageAspectFlags::COLOR
                }),
            dimensions: (1, 1),
            clear: None,
            lease: Arc::new(()),
        }
    }

    #[test]
    fn null_color_returns_before_depth_or_attachment_resolution() -> Result<()> {
        struct ColorsOnly(FakeTitle);
        impl TitleRead for ColorsOnly {
            fn bytes(&self, addr: Addr, out: &mut [u8]) -> Result<()> {
                assert!(matches!(addr, Addr::Global(c) if c==CELLS[0] || c==CELLS[1]));
                self.0.bytes(addr, out)
            }
        }
        for cell in &CELLS[..2] {
            let mut t = title();
            t.put_u64(Addr::Global(*cell), 0);
            assert!(acquire_with(&ColorsOnly(t), |_| panic!("unexpected lookup"))?.is_none());
        }
        Ok(())
    }

    #[test]
    fn depth_is_optional_and_both_colors_are_kept() -> Result<()> {
        let mut t = title();
        assert_eq!(acquire_with(&t, |w| Some(binding(w)))?.unwrap().len(), 3);
        t.put_u64(Addr::Global(CELLS[2]), 0);
        assert_eq!(acquire_with(&t, |w| Some(binding(w)))?.unwrap().len(), 2);
        Ok(())
    }

    #[test]
    fn collect_unowned_and_incompatible_slots() {
        let err = acquire_with(&title(), |w| match w {
            0x1000 => None,
            0x3000 => Some(binding(0x1000)),
            _ => Some(binding(w)),
        })
        .unwrap_err()
        .to_string();
        for needle in [
            "wrapper=0x1000 backing=0x1100",
            "no native attachment",
            "expected Depth",
            "resolved",
            "wrapper=0x2000 backing=0x2100",
        ] {
            assert!(err.contains(needle), "{err}");
        }
    }

    #[test]
    fn reject_duplicate_invalid_or_mismatched_images() {
        for case in 0..5 {
            assert!(
                acquire_with(&title(), |w| {
                    let mut b = binding(w);
                    if w == 0x2000 {
                        let NativeBinding::Image {
                            image,
                            extent,
                            usage,
                            range,
                            ..
                        } = &mut b
                        else {
                            unreachable!()
                        };
                        match case {
                            0 => *image = vk::Image::from_raw(0x1000),
                            1 => extent.width = 64,
                            2 => *usage = vk::ImageUsageFlags::SAMPLED,
                            3 => range.base_mip_level = 1,
                            _ => range.layer_count = 2,
                        }
                    }
                    Some(b)
                })
                .is_err()
            );
        }
    }
}
