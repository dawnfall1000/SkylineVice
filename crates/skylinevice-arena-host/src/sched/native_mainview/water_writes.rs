//! Same-command-buffer water producers for wetupdate. The frame retains the
//! receipt after recording. It proves neither GPU completion nor a transition.
use super::water_ocean_resources::Access;
use super::water_placement::WaterView;
use crate::startup_reader_chokes::Recording;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex, Weak};
use sv_frame::FrameGeneration;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Identity {
    frame: FrameGeneration,
    command: vk::CommandBuffer,
    image: usize,
    handle: vk::Image,
    format: vk::Format,
    generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Writer {
    Compute(u32),
    ColorClear,
}

impl std::fmt::Display for Writer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Compute(shader) => write!(f, "CS{shader}"),
            Self::ColorClear => f.write_str("color clear"),
        }
    }
}

struct Write {
    id: Identity,
    writer: Writer,
}

// Only the frame owner holds a strong reference. A newer write to the same
// image supersedes the earlier proof even while both frames are in flight.
#[derive(Default)]
struct Index(Vec<Weak<Write>>);

impl Index {
    fn replace(&mut self, write: &Arc<Write>, retained: bool) {
        self.0.retain(|entry| {
            entry.upgrade().is_some_and(|old| {
                (old.id.image, old.id.handle) != (write.id.image, write.id.handle)
            })
        });
        if retained {
            self.0.push(Arc::downgrade(write));
        }
    }

    fn lookup(&mut self, id: Identity) -> Option<Writer> {
        let mut writer = None;
        self.0.retain(|entry| {
            let Some(write) = entry.upgrade() else {
                return false;
            };
            if write.id == id {
                writer = Some(write.writer);
            }
            true
        });
        writer
    }
}

static WRITES: Mutex<Index> = Mutex::new(Index(Vec::new()));

fn validate(access: Access, shader: u32) -> Result<()> {
    let r = access.range;
    ensure!(
        matches!(shader, 728 | 729 | 1434 | 1446 | 1447)
            && (shader != 1447 || (!access.read_old && access.format == vk::Format::R16_SFLOAT))
            && (shader != 1434 || access.format == vk::Format::R16_SFLOAT)
            && access.storage
            && !access.immutable
            && access.image != vk::Image::null()
            && matches!(
                access.format,
                vk::Format::R16_SFLOAT | vk::Format::R32_SFLOAT
            )
            && r.aspect_mask == vk::ImageAspectFlags::COLOR
            && r.base_mip_level == 0
            && r.level_count == 1
            && r.base_array_layer == 0
            && r.layer_count == 1,
        "invalid scalar water write CS{shader} {access:?}"
    );
    Ok(())
}

/// Called only after recording the selected compute dispatch. Bindings on the
/// same recording already retain the destination and its backing generation.
pub(super) fn publish(
    rec: &mut Recording<'_>,
    image: usize,
    access: Access,
    shader: u32,
) -> Result<()> {
    validate(access, shader)?;
    publish_writer(
        rec,
        image,
        access.image,
        access.format,
        access.generation,
        Writer::Compute(shader),
    )
}

fn validate_clear(v: &WaterView) -> Result<()> {
    let r = v.range;
    ensure!(
        !v.alias
            && v.image != vk::Image::null()
            && v.view != vk::ImageView::null()
            && v.format == vk::Format::R32_SFLOAT
            && v.extent.width != 0
            && v.extent.height != 0
            && r.aspect_mask == vk::ImageAspectFlags::COLOR
            && r.base_mip_level == 0
            && r.level_count == 1
            && r.base_array_layer == 0
            && r.layer_count == 1,
        "invalid wetupdate scalar clear {:?} {:?} {r:?} alias={}",
        v.format,
        v.extent,
        v.alias
    );
    Ok(())
}

/// 011EB208. Publish only after recording the full first attachment clear
/// and retaining its lease. The other triplet members are not wet inputs.
pub(super) fn publish_clear(rec: &mut Recording<'_>, image: usize, v: &WaterView) -> Result<()> {
    validate_clear(v)?;
    publish_writer(
        rec,
        image,
        v.image,
        v.format,
        v.generation,
        Writer::ColorClear,
    )
}

fn publish_writer(
    rec: &mut Recording<'_>,
    image: usize,
    handle: vk::Image,
    format: vk::Format,
    generation: u64,
    writer: Writer,
) -> Result<()> {
    let frame = rec.key.context("missing water recording generation")?;
    ensure!(
        image != 0 && rec.command != vk::CommandBuffer::null() && frame.generation() == rec.frame,
        "invalid water recording identity"
    );
    let write = Arc::new(Write {
        id: Identity {
            frame,
            command: rec.command,
            image,
            handle,
            format,
            generation,
        },
        writer,
    });
    // Supersede the old receipt even if retention fails. In that case leave
    // no proof of a usable producer behind. Never call retain under the lock.
    let retained = (rec.retain)(write.clone());
    let mut index = WRITES.lock().ok().context("water write index poisoned")?;
    index.replace(&write, retained.is_ok());
    retained
}

pub(super) fn lookup(
    rec: &Recording<'_>,
    image: usize,
    vk_image: vk::Image,
    format: vk::Format,
    generation: u64,
) -> Result<Option<Writer>> {
    let Some(frame) = rec.key else {
        return Ok(None);
    };
    if rec.frame != frame.generation() {
        return Ok(None);
    }
    let id = Identity {
        frame,
        command: rec.command,
        image,
        handle: vk_image,
        format,
        generation,
    };
    Ok(WRITES
        .lock()
        .ok()
        .context("water write index poisoned")?
        .lookup(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn exact_recording_and_backing_only_until_retirement() {
        let id = Identity {
            frame: FrameGeneration::synthetic(1, 7),
            command: vk::CommandBuffer::from_raw(2),
            image: 3,
            handle: vk::Image::from_raw(4),
            format: vk::Format::R16_SFLOAT,
            generation: 5,
        };
        let mut index = Index::default();
        let first = Arc::new(Write {
            id,
            writer: Writer::Compute(729),
        });
        index.replace(&first, true);
        assert_eq!(index.lookup(id), Some(Writer::Compute(729)));
        for other in [
            Identity {
                frame: FrameGeneration::synthetic(2, 7),
                ..id
            },
            Identity {
                frame: FrameGeneration::synthetic(1, 8),
                ..id
            },
            Identity {
                command: vk::CommandBuffer::from_raw(9),
                ..id
            },
            Identity { image: 10, ..id },
            Identity {
                handle: vk::Image::from_raw(11),
                ..id
            },
            Identity {
                format: vk::Format::R32_SFLOAT,
                ..id
            },
            Identity {
                generation: 6,
                ..id
            },
        ] {
            assert_eq!(index.lookup(other), None);
        }
        let latest = Arc::new(Write {
            id,
            writer: Writer::Compute(1446),
        });
        index.replace(&latest, false);
        assert_eq!(index.lookup(id), None);
        index.replace(&first, true);
        index.replace(&latest, true);
        assert_eq!(index.lookup(id), Some(Writer::Compute(1446)));
        drop(latest);
        assert_eq!(index.lookup(first.id), None);
        assert!(index.0.is_empty());
    }

    #[test]
    fn scalar_clear_is_a_distinct_writer_and_requires_a_full_unaliased_plane() {
        let mut v = WaterView {
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            format: vk::Format::R32_SFLOAT,
            extent: vk::Extent2D {
                width: 256,
                height: 256,
            },
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            generation: 1,
            alias: false,
            lease: Arc::new(()),
        };
        assert!(validate_clear(&v).is_ok());
        let id = Identity {
            frame: FrameGeneration::synthetic(1, 2),
            command: vk::CommandBuffer::from_raw(3),
            image: 4,
            handle: v.image,
            format: v.format,
            generation: v.generation,
        };
        let mut index = Index::default();
        let clear = Arc::new(Write {
            id,
            writer: Writer::ColorClear,
        });
        index.replace(&clear, true);
        assert_eq!(index.lookup(id), Some(Writer::ColorClear));
        assert_eq!(
            index.lookup(Identity {
                generation: 2,
                ..id
            }),
            None
        );
        drop(clear);
        assert_eq!(index.lookup(id), None);
        v.alias = true;
        assert!(validate_clear(&v).is_err());
        v.alias = false;
        v.format = vk::Format::R16_SFLOAT;
        assert!(validate_clear(&v).is_err());
        v.format = vk::Format::R32_SFLOAT;
        v.range.layer_count = 2;
        assert!(validate_clear(&v).is_err());
    }

    #[test]
    fn only_mutable_scalar_outputs_are_producers() {
        let access = Access {
            image: vk::Image::from_raw(4),
            format: vk::Format::R16_SFLOAT,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            storage: true,
            immutable: false,
            read_old: true,
            alias: false,
            generation: 5,
        };
        for shader in [728, 729, 1446] {
            assert!(validate(access, shader).is_ok());
        }
        let clear = Access {
            read_old: false,
            ..access
        };
        assert!(validate(clear, 1447).is_ok());
        assert!(validate(access, 1447).is_err());
        assert!(
            validate(
                Access {
                    format: vk::Format::R32_SFLOAT,
                    ..clear
                },
                1447
            )
            .is_err()
        );
        assert!(validate(access, 727).is_err());
        for invalid in [
            Access {
                storage: false,
                ..access
            },
            Access {
                immutable: true,
                ..access
            },
            Access {
                format: vk::Format::R16G16_SFLOAT,
                ..access
            },
            Access {
                range: access.range.base_mip_level(1),
                ..access
            },
            Access {
                range: access.range.layer_count(2),
                ..access
            },
        ] {
            assert!(validate(invalid, 1446).is_err());
        }
    }
}
