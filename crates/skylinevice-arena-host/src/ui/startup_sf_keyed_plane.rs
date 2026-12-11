//! r300: the keyed-target arm of the Scaleform sampled-plane resolver.
//!
//! A dynamic plane's provider (registry `0AFA9FB0`, e.g. `0523EB50` for id `0x3CE45750`)
//! returns the embedded sampled record `[backing+0x28]` of a keyed render target created
//! by stock `0386A690`. The native image lives in the keyed-target owner's registry under
//! that backing; the record is neither a texfamily token nor a mounted-TXD view. The
//! plane binds the keyed target's dedicated SAMPLED view, never its attachment view (that
//! one is restricted to COLOR_ATTACHMENT by `VkImageViewUsageCreateInfo` and reads zero).
//!
//! Registry access sits behind `KeyedRegistry` so selection order and the identity checks
//! are testable without a GPU.

use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use ash::vk;
use ash::vk::Handle;

use crate::startup_reader_chokes::{ImageRole, Lease, NativeBinding};

pub(crate) const KEYED_SAMPLE_OWNER: &str = "keyed-target";

/// What the keyed owner publishes for one backing (live generation = this `image`).
#[derive(Clone)]
pub(crate) struct KeyedEntry {
    pub image: vk::Image,
    pub sampled: Option<vk::ImageView>,
    pub format: vk::Format,
    pub usage: vk::ImageUsageFlags,
    pub extent: vk::Extent3D,
    pub layers: u32,
    pub mips: u32,
    pub swizzle: vk::ComponentMapping,
    pub aspect: vk::ImageAspectFlags,
    pub lease: Lease,
}

pub(crate) trait KeyedRegistry {
    /// `[backing+0x28]`: the backing's current embedded sampled record.
    fn embedded_sampled_record(&self, backing: usize) -> usize;
    /// The live published entry of `(title image, backing)`, if the keyed owner has one.
    fn entry(&self, image: usize, backing: usize) -> Option<KeyedEntry>;
}

/// Production registry: the shared transient registry (lease + views) joined with the
/// keyed owner's recipe info, which only matches the exact published image generation.
pub(crate) struct LiveKeyed;

impl KeyedRegistry for LiveKeyed {
    fn embedded_sampled_record(&self, backing: usize) -> usize {
        // `backing` may be a stray `[record+8]` word of an unclaimed record: read only mapped memory.
        if !readable(backing + 0x28, 8) {
            return 0;
        }
        // SAFETY: the 8 bytes are committed and readable (checked above).
        unsafe { ((backing + 0x28) as *const usize).read_unaligned() }
    }

    fn entry(&self, image: usize, backing: usize) -> Option<KeyedEntry> {
        let texture = crate::startup_output::startup_transient_transition::TEXTURES
            .lock()
            .ok()?
            .get(&(image, backing))
            .cloned()?;
        let info = crate::startup_prim_keyedtarget::keyed_image_info(image, backing, texture.image).ok()??;
        Some(KeyedEntry {
            image: texture.image,
            sampled: texture.views.sampled,
            format: info.format,
            usage: info.usage,
            extent: info.extent,
            layers: info.layers,
            mips: info.mips,
            swizzle: info.sampled_swizzle,
            aspect: info.sampled_aspect,
            lease: texture.lease,
        })
    }
}

/// The published generation of a keyed plane: the raw handle of the native image.
/// `Some` only when `record` is the backing's current embedded sampled record and the
/// keyed owner has a live entry for the backing.
pub(crate) fn owner_generation(reg: &dyn KeyedRegistry, image: usize, backing: usize, record: usize) -> Option<u64> {
    if backing == 0 || record == 0 {
        return None;
    }
    // Registry identity first (pointer compare), then the backing's embedded record.
    let entry = reg.entry(image, backing)?;
    (reg.embedded_sampled_record(backing) == record).then(|| entry.image.as_raw())
}

#[repr(C)]
struct MemoryBasicInformation {
    base_address: usize,
    allocation_base: usize,
    allocation_protect: u32,
    partition_id: u16,
    region_size: usize,
    state: u32,
    protect: u32,
    kind: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualQuery(address: *const u8, info: *mut MemoryBasicInformation, length: usize) -> usize;
}

/// Every page of `[address, address + len)` is committed and readable.
fn readable(address: usize, len: usize) -> bool {
    const COMMIT: u32 = 0x1000;
    const READABLE: u32 = 0x02 | 0x04 | 0x08 | 0x20 | 0x40 | 0x80;
    const GUARD: u32 = 0x100;
    let Some(end) = address.checked_add(len) else { return false };
    let mut at = address;
    while at < end {
        // SAFETY: plain query of the process address space.
        let mut info = unsafe { std::mem::zeroed::<MemoryBasicInformation>() };
        let got = unsafe { VirtualQuery(at as *const u8, &mut info, std::mem::size_of_val(&info)) };
        if got == 0 || info.state != COMMIT || info.protect & READABLE == 0 || info.protect & GUARD != 0 {
            return false;
        }
        let Some(next) = info.base_address.checked_add(info.region_size) else { return false };
        at = next;
    }
    true
}

fn identity_mapping(m: vk::ComponentMapping) -> bool {
    use vk::ComponentSwizzle as C;
    [(m.r, C::R), (m.g, C::G), (m.b, C::B), (m.a, C::A)].into_iter().all(|(c, own)| c == C::IDENTITY || c == own)
}

/// The SAMPLED binding of the keyed target published as `generation`, with the identity
/// checks equivalent to the texfamily arm. Layout transition and ordering are the shared
/// `use_image` / `prepare_reads` path (role Sampled).
pub(crate) fn bind(
    reg: &dyn KeyedRegistry,
    image: usize,
    backing: usize,
    record: usize,
    generation: u64,
) -> Result<(vk::Format, Lease, NativeBinding)> {
    ensure!(
        backing != 0 && reg.embedded_sampled_record(backing) == record,
        "Scaleform plane record {record:#x} is no longer backing {backing:#x}'s embedded sampled record"
    );
    let e = reg
        .entry(image, backing)
        .filter(|e| e.image.as_raw() == generation)
        .context("Scaleform backing generation is no longer live in the keyed-target owner")?;
    let view = e.sampled.filter(|v| *v != vk::ImageView::null())
        .with_context(|| format!("keyed target backing {backing:#x} was published without a SAMPLED view"))?;
    ensure!(
        e.usage.contains(vk::ImageUsageFlags::SAMPLED)
            && (e.aspect == vk::ImageAspectFlags::COLOR || e.aspect == vk::ImageAspectFlags::DEPTH)
            && e.layers == 1
            && identity_mapping(e.swizzle),
        "Scaleform keyed plane {backing:#x} is not a plain single-layer sampled alias (usage {:?}, aspect {:?}, layers {}, mapping {:?})",
        e.usage, e.aspect, e.layers, e.swizzle
    );
    let range = vk::ImageSubresourceRange {
        aspect_mask: e.aspect, base_mip_level: 0, level_count: e.mips.max(1), base_array_layer: 0, layer_count: 1,
    };
    let lease: Lease = e.lease.clone();
    let binding = NativeBinding::Image {
        owner: KEYED_SAMPLE_OWNER, role: ImageRole::Sampled, dimensions: (e.mips, e.layers),
        image: e.image, view, format: e.format, extent: e.extent,
        usage: e.usage, range, clear: None, lease: Arc::clone(&lease),
    };
    Ok((e.format, lease, binding))
}

/// The first 64 bytes of a backing for the unknown-owner refusal, as hex dwords.
/// `<null>` / `<unmapped>` when the word is not a readable pointer.
pub(crate) fn backing_dump(backing: usize) -> String {
    if backing == 0 {
        return "<null>".into();
    }
    if !readable(backing, 64) {
        return "<unmapped>".into();
    }
    (0..16)
        // SAFETY: the 64 bytes are committed and readable (checked above).
        .map(|i| format!("{:08x}", unsafe { ((backing + 4 * i) as *const u32).read_unaligned() }))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Message of the named refusal for a record no owner claims.
pub(crate) fn unknown_owner_message(record: usize, backing_field: usize, dump: &str) -> String {
    format!(
        "Scaleform plane record {record:#x} has no native sampled owner (not texfamily, mounted TXD or keyed target): \
         [record+8] {backing_field:#x}, backing first 64 bytes {dump}"
    )
}

/// Owner selection order: texfamily, then mounted TXD, then keyed target.
pub(crate) fn select<T, M, K>(texfamily: Option<T>, mounted: impl FnOnce() -> Option<M>, keyed: impl FnOnce() -> Option<K>) -> Option<Selected<T, M, K>> {
    if let Some(t) = texfamily {
        return Some(Selected::Texfamily(t));
    }
    if let Some(m) = mounted() {
        return Some(Selected::Mounted(m));
    }
    keyed().map(Selected::Keyed)
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Selected<T, M, K> {
    Texfamily(T),
    Mounted(M),
    Keyed(K),
}

/// Feedback-loop check: a sampled image must not also be an attachment of the draw.
pub(crate) fn ensure_not_attachment(sampled: vk::Image, attachments: &[vk::Image], at: &str) -> Result<()> {
    ensure!(
        !attachments.contains(&sampled),
        "Scaleform keyed plane {sampled:?} is also an attachment of the pass the draw renders into (feedback loop; {at})"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, collections::HashMap};

    const IMG: usize = 0x7000_0000_0000;
    const BACKING: usize = 0x11_17d4_6000;
    const RECORD: usize = 0x10_1730_5260;

    #[derive(Default)]
    struct Fake {
        embedded: HashMap<usize, usize>,
        entries: HashMap<(usize, usize), KeyedEntry>,
    }
    impl KeyedRegistry for Fake {
        fn embedded_sampled_record(&self, backing: usize) -> usize {
            *self.embedded.get(&backing).unwrap_or(&0)
        }
        fn entry(&self, image: usize, backing: usize) -> Option<KeyedEntry> {
            self.entries.get(&(image, backing)).cloned()
        }
    }

    fn entry(raw: u64) -> KeyedEntry {
        KeyedEntry {
            image: vk::Image::from_raw(raw),
            sampled: Some(vk::ImageView::from_raw(0x77)),
            format: vk::Format::R16G16B16A16_SFLOAT,
            usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT,
            extent: vk::Extent3D { width: 1920, height: 1080, depth: 1 },
            layers: 1,
            mips: 1,
            swizzle: vk::ComponentMapping::default(),
            aspect: vk::ImageAspectFlags::COLOR,
            lease: Arc::new(()),
        }
    }

    fn fake(raw: u64) -> Fake {
        let mut f = Fake::default();
        f.embedded.insert(BACKING, RECORD);
        f.entries.insert((IMG, BACKING), entry(raw));
        f
    }

    #[test]
    fn selection_order_is_texfamily_then_mounted_then_keyed() {
        let keyed_called = Cell::new(false);
        let r = select(Some(1u8), || Some(2u8), || { keyed_called.set(true); Some(3u8) });
        assert_eq!(r, Some(Selected::Texfamily(1)));
        assert!(!keyed_called.get());
        assert_eq!(select(None::<u8>, || Some(2u8), || Some(3u8)), Some(Selected::Mounted(2)));
        assert_eq!(select(None::<u8>, || None::<u8>, || Some(3u8)), Some(Selected::Keyed(3)));
        assert_eq!(select(None::<u8>, || None::<u8>, || None::<u8>), None);
    }

    #[test]
    fn keyed_arm_requires_current_embedded_record_and_live_entry() {
        let f = fake(0x55);
        assert_eq!(owner_generation(&f, IMG, BACKING, RECORD), Some(0x55));
        // a record that is not the backing's embedded sampled record (attachment record)
        assert_eq!(owner_generation(&f, IMG, BACKING, RECORD + 0x40), None);
        // unknown backing, null backing/record, foreign title image
        assert_eq!(owner_generation(&f, IMG, BACKING + 0x100, RECORD), None);
        assert_eq!(owner_generation(&f, IMG, 0, RECORD), None);
        assert_eq!(owner_generation(&f, IMG, BACKING, 0), None);
        assert_eq!(owner_generation(&f, IMG + 1, BACKING, RECORD), None);
    }

    #[test]
    fn bind_uses_the_sampled_view_and_checks_generation() {
        let f = fake(0x55);
        let (format, _lease, binding) = bind(&f, IMG, BACKING, RECORD, 0x55).unwrap();
        assert_eq!(format, vk::Format::R16G16B16A16_SFLOAT);
        let NativeBinding::Image { owner, role, image, view, range, usage, extent, .. } = binding else { panic!() };
        assert_eq!((owner, role), (KEYED_SAMPLE_OWNER, ImageRole::Sampled));
        assert_eq!((image.as_raw(), view.as_raw()), (0x55, 0x77));
        assert_eq!((range.aspect_mask, range.layer_count, range.level_count), (vk::ImageAspectFlags::COLOR, 1, 1));
        assert!(usage.contains(vk::ImageUsageFlags::SAMPLED));
        assert_eq!((extent.width, extent.height), (1920, 1080));
        // re-published backing (new image): the old generation is retired
        let e = format!("{:#}", bind(&f, IMG, BACKING, RECORD, 0x56).err().unwrap());
        assert!(e.contains("no longer live"), "{e}");
        // embedded record changed
        let mut g = fake(0x55);
        g.embedded.insert(BACKING, RECORD + 8);
        assert!(bind(&g, IMG, BACKING, RECORD, 0x55).is_err());
    }

    #[test]
    fn bind_refuses_missing_sampled_view_and_wrong_shapes() {
        let mut f = fake(0x55);
        f.entries.get_mut(&(IMG, BACKING)).unwrap().sampled = None;
        assert!(format!("{:#}", bind(&f, IMG, BACKING, RECORD, 0x55).err().unwrap()).contains("without a SAMPLED view"));
        let mut f = fake(0x55);
        f.entries.get_mut(&(IMG, BACKING)).unwrap().usage = vk::ImageUsageFlags::COLOR_ATTACHMENT;
        assert!(bind(&f, IMG, BACKING, RECORD, 0x55).is_err());
        let mut f = fake(0x55);
        f.entries.get_mut(&(IMG, BACKING)).unwrap().aspect = vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL;
        assert!(bind(&f, IMG, BACKING, RECORD, 0x55).is_err());
        let mut f = fake(0x55);
        f.entries.get_mut(&(IMG, BACKING)).unwrap().layers = 6;
        assert!(bind(&f, IMG, BACKING, RECORD, 0x55).is_err());
        let mut f = fake(0x55);
        f.entries.get_mut(&(IMG, BACKING)).unwrap().swizzle.r = vk::ComponentSwizzle::ZERO;
        assert!(bind(&f, IMG, BACKING, RECORD, 0x55).is_err());
        // depth single aspect is accepted
        let mut f = fake(0x55);
        f.entries.get_mut(&(IMG, BACKING)).unwrap().aspect = vk::ImageAspectFlags::DEPTH;
        assert!(bind(&f, IMG, BACKING, RECORD, 0x55).is_ok());
    }

    #[test]
    fn feedback_loop_and_unknown_owner_messages() {
        let a = vk::Image::from_raw(1);
        let b = vk::Image::from_raw(2);
        assert!(ensure_not_attachment(a, &[b], "x").is_ok());
        assert!(ensure_not_attachment(a, &[b, a], "x").unwrap_err().to_string().contains("feedback loop"));
        let m = unknown_owner_message(0x10, 0x20, "00000001");
        assert!(m.contains("0x10") && m.contains("[record+8] 0x20") && m.contains("00000001"));
    }
}
