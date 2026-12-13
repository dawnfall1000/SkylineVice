//! Same-command-buffer water producers for wetupdate. The frame retains the
//! receipt after dispatch. It proves neither GPU completion nor a transition.
use super::water_ocean_resources::Access;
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

struct Write {
    id: Identity,
    shader: u32,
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

    fn lookup(&mut self, id: Identity) -> Option<u32> {
        let mut shader = None;
        self.0.retain(|entry| {
            let Some(write) = entry.upgrade() else {
                return false;
            };
            if write.id == id {
                shader = Some(write.shader);
            }
            true
        });
        shader
    }
}

static WRITES: Mutex<Index> = Mutex::new(Index(Vec::new()));

fn validate(access: Access, shader: u32) -> Result<()> {
    let r = access.range;
    ensure!(
        matches!(shader, 728 | 729 | 1446)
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
            handle: access.image,
            format: access.format,
            generation: access.generation,
        },
        shader,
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
) -> Result<Option<u32>> {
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
        let first = Arc::new(Write { id, shader: 729 });
        index.replace(&first, true);
        assert_eq!(index.lookup(id), Some(729));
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
        let latest = Arc::new(Write { id, shader: 1446 });
        index.replace(&latest, false);
        assert_eq!(index.lookup(id), None);
        index.replace(&first, true);
        index.replace(&latest, true);
        assert_eq!(index.lookup(id), Some(1446));
        drop(latest);
        assert_eq!(index.lookup(first.id), None);
        assert!(index.0.is_empty());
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
