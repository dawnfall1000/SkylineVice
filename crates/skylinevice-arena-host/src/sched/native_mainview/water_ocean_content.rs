//! Cross-frame content provenance for ocean storage images. The stock
//! schedule reuses spectra, transforms and keyframes written by an earlier
//! frame. This records a content fact (who last wrote the image, in which
//! frame, for which backing generation). Unlike `water_writes` it survives
//! frame retirement and proves no ordering: the image tracker barrier does.
use super::water_ocean_resources::Access;
use ash::vk;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use sv_frame::FrameGeneration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Content {
    generation: u64,
    format: vk::Format,
    shader: u32,
    frame: FrameGeneration,
}

#[derive(Default)]
pub(super) struct Store(HashMap<(usize, vk::Image), Content>);

/// Ocean spectrum, transform, keyframe and interpolation writers (CS725+).
fn ocean_writer(shader: u32) -> bool {
    matches!(shader, 725..=734 | 1446 | 1447)
}

impl Store {
    /// Supersedes the previous entry of the image. A discarded alias is never
    /// a cross-frame content fact.
    pub(super) fn record(
        &mut self,
        image: usize,
        access: Access,
        shader: u32,
        frame: FrameGeneration,
    ) {
        let key = (image, access.image);
        if access.alias || !access.storage || access.immutable || !ocean_writer(shader) {
            self.0.remove(&key);
            return;
        }
        self.0.insert(
            key,
            Content {
                generation: access.generation,
                format: access.format,
                shader,
                frame,
            },
        );
    }

    /// Ok(writer shader) when an earlier recording left matching content.
    pub(super) fn check(
        &mut self,
        image: usize,
        access: Access,
        frame: Option<FrameGeneration>,
    ) -> Result<u32, String> {
        let key = (image, access.image);
        let Some(c) = self.0.get(&key).copied() else {
            return Err("provenance: none".into());
        };
        if c.generation != access.generation {
            // The backing was replaced; the old contents are gone.
            self.0.remove(&key);
            return Err(format!(
                "provenance: other generation {} (wanted {})",
                c.generation, access.generation
            ));
        }
        if access.alias {
            return Err("provenance: discarded alias".into());
        }
        if c.format != access.format {
            return Err(format!(
                "provenance: other format {:?} (wanted {:?})",
                c.format, access.format
            ));
        }
        if !ocean_writer(c.shader) {
            return Err(format!("provenance: other writer CS{}", c.shader));
        }
        match frame {
            Some(f) if f != c.frame => Ok(c.shader),
            _ => Err(format!(
                "provenance: written by CS{} in this recording only after the read",
                c.shader
            )),
        }
    }
}

static CONTENT: LazyLock<Mutex<Store>> = LazyLock::new(Default::default);

pub(super) fn record(image: usize, access: Access, shader: u32, frame: FrameGeneration) {
    if let Ok(mut s) = CONTENT.lock() {
        s.record(image, access, shader, frame);
    }
}

pub(super) fn check(
    image: usize,
    access: Access,
    frame: Option<FrameGeneration>,
) -> Result<u32, String> {
    match CONTENT.lock() {
        Ok(mut s) => s.check(image, access, frame),
        Err(_) => Err("provenance: index poisoned".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    fn access() -> Access {
        Access {
            image: vk::Image::from_raw(1),
            format: vk::Format::R16G16_SFLOAT,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            storage: true,
            immutable: false,
            read_old: false,
            generation: 2,
            alias: false,
        }
    }

    #[test]
    fn earlier_frame_matching_content_is_accepted() {
        let (f1, f2) = (FrameGeneration::synthetic(1, 1), FrameGeneration::synthetic(2, 1));
        let mut s = Store::default();
        s.record(7, access(), 727, f1);
        assert_eq!(s.check(7, Access { storage: false, ..access() }, Some(f2)), Ok(727));
        // same recording is not cross-frame provenance
        assert!(s.check(7, access(), Some(f1)).is_err());
        // a newer write supersedes
        s.record(7, access(), 1446, f2);
        assert_eq!(s.check(7, access(), Some(FrameGeneration::synthetic(3, 1))), Ok(1446));
        // a non-ocean writer erases the fact
        s.record(7, access(), 100, f2);
        assert!(s.check(7, access(), Some(FrameGeneration::synthetic(3, 1))).is_err());
    }

    #[test]
    fn generation_format_alias_and_image_must_match() {
        let (f1, f2) = (FrameGeneration::synthetic(1, 1), FrameGeneration::synthetic(2, 1));
        let mut s = Store::default();
        s.record(7, access(), 727, f1);
        let bad_format = Access { format: vk::Format::R32_SFLOAT, ..access() };
        assert!(s.check(7, bad_format, Some(f2)).unwrap_err().contains("format"));
        assert!(s.check(8, access(), Some(f2)).unwrap_err().contains("none"));
        let alias = Access { alias: true, ..access() };
        assert!(s.check(7, alias, Some(f2)).is_err());
        let newer = Access { generation: 3, ..access() };
        assert!(s.check(7, newer, Some(f2)).unwrap_err().contains("generation"));
        // the stale entry is gone for the old generation too
        assert!(s.check(7, access(), Some(f2)).unwrap_err().contains("none"));
    }

    #[test]
    fn alias_writes_leave_no_provenance() {
        let (f1, f2) = (FrameGeneration::synthetic(1, 1), FrameGeneration::synthetic(2, 1));
        let mut s = Store::default();
        s.record(7, access(), 727, f1);
        s.record(7, Access { alias: true, ..access() }, 727, f1);
        assert!(s.check(7, access(), Some(f2)).is_err());
    }
}
