//! Typed producer taps for the ordinary, one-mesh Scaleform draw. Never reads an SRT.
#[path = "startup_ui_continuation.rs"]
pub(crate) mod continuation;

use self::continuation::UiCommandContinuation;

use std::{
    cell::RefCell,
    collections::HashMap,
    mem::align_of,
    sync::{Arc, Mutex, Weak},
};

use anyhow::{Context, Result, ensure};
use ash::vk;

use crate::{
    startup_ui_menu_graphics::{self as menu, Kind, SfDraw, VariantDraw},
    startup_prim_texfamily as tex,
    startup_reader_chokes::{self as chokes, ImageRole, Lease, NativeBinding},
    startup_reader_draws::{Table, pass_slots},
};

const SHIFT: usize = 0x10000;
// Exact return PCs, not the sampled call's last byte. The first is
// 005126D0's viewport path, the second is 00513D50's ordered ring.
const CALLERS: [usize; 2] = [0x0051_28E2, 0x0051_3FC8];
const HAL_FILTER: usize = 0x01A1_E6E0;
const HAL_INDEXED: usize = 0x08CF_8080;
const TEXTURE_VPTR: usize = 0x0A3E_5C50;
const F_RDI: usize = 4;
const F_RSI: usize = 5;
const F_RDX: usize = 6;
const F_RCX: usize = 7;

type Rows = [[f32; 4]; 2];

// 03866610 installs manager vptr 0A3E59A8 and interns the six authored keys.
// 038667D4/8686A/86900 are slots 0/1/2, 0386681F/868B5/86946 are 3/4/5.
// 0394D435 translates authored axes 1/3/2 to wrap/clamp-last/mirror;
// 0394D45E..0394D565 selects point+point mip (0) or linear+linear mip (0x15).
const MANAGER_VPTR: usize = 0x0A3E_59A8;

struct Sampler {
    device: ash::Device,
    handle: vk::Sampler,
}
impl Drop for Sampler {
    fn drop(&mut self) {
        unsafe { self.device.destroy_sampler(self.handle, None) }
    }
}

// Only the pending draw and in-flight recordings own samplers. Weak cache
// entries do not extend a device's lifetime or need a device-teardown hook.
type SamplerCache = HashMap<(vk::Device, u8), Weak<Sampler>>;
static SAMPLERS: Mutex<Option<SamplerCache>> = Mutex::new(None);

fn sampler_info(control: u16) -> (u8, vk::SamplerCreateInfo<'static>) {
    let idx = (control as u8).wrapping_add(3u8.wrapping_mul((control >> 8) as u8)) % 6;
    use vk::{Filter, SamplerAddressMode as Address, SamplerMipmapMode as Mip};
    let address = [
        Address::REPEAT,
        Address::CLAMP_TO_EDGE,
        Address::MIRRORED_REPEAT,
    ][usize::from(idx % 3)];
    let (filter, mip) = if idx < 3 {
        (Filter::NEAREST, Mip::NEAREST)
    } else {
        (Filter::LINEAR, Mip::LINEAR)
    };
    (
        idx,
        vk::SamplerCreateInfo::default()
            .address_mode_u(address)
            .address_mode_v(address)
            .address_mode_w(Address::CLAMP_TO_EDGE)
            .min_filter(filter)
            .mag_filter(filter)
            .mipmap_mode(mip)
            .max_lod(4095.0 / 256.0),
    )
}

fn acquire_sampler(image: usize, control: u16, format: vk::Format) -> Result<Arc<Sampler>> {
    let (idx, info) = sampler_info(control);
    let expected_device =
        crate::vk_device::with_startup_device(|instance, physical, device| {
            let properties =
                unsafe { instance.get_physical_device_format_properties(physical, format) };
            let mut required = vk::FormatFeatureFlags::SAMPLED_IMAGE;
            if info.min_filter == vk::Filter::LINEAR {
                required |= vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR;
            }
            ensure!(
                properties.optimal_tiling_features.contains(required),
                "Scaleform sampler {idx} requires {required:?} on {format:?}"
            );
            Ok(device.handle())
        })?;
    let mut result = None;
    chokes::with_recording(image, &mut |rec| {
        ensure!(
            rec.device.handle() == expected_device,
            "Scaleform sampler device does not own the active recorder"
        );
        let mut cache = SAMPLERS
            .lock()
            .ok()
            .context("Scaleform sampler cache poisoned")?;
        let cache = cache.get_or_insert_with(Default::default);
        let key = (rec.device.handle(), idx);
        if let Some(s) = cache.get(&key).and_then(Weak::upgrade) {
            result = Some(s);
        } else {
            cache.retain(|_, v| v.strong_count() != 0);
            let handle = unsafe { rec.device.create_sampler(&info, None) }
                .with_context(|| format!("create authored Scaleform sampler {idx}"))?;
            let sampler = Arc::new(Sampler {
                device: rec.device.clone(),
                handle,
            });
            cache.insert(key, Arc::downgrade(&sampler));
            result = Some(sampler);
        }
        Ok(())
    })?;
    result.context("Scaleform renderer did not run the recording callback")
}

struct TextureBind {
    wrapper: usize,
    control: u16,
    slot_word: u16,
    published: Option<SampledPlane>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SampledOwner {
    Texfamily(u64),
    MountedTxd(crate::startup_txd_views::TxdViewIdentity),
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct SampledPlane {
    backing: usize,
    record: usize,
    token: usize,
    owner: SampledOwner,
}

struct Capture {
    image: usize,
    frame: usize,
    hal: usize,
    ctx: usize,
    batch: usize,
    cache: usize,
    fill: usize,
    kind: Kind,
    position: Option<Rows>,
    uv: Option<Rows>,
    rgba: Option<[f32; 4]>,
    texture: Option<TextureBind>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct TxdSampleSlot {
    image: usize,
    ctx: usize,
    pass: usize,
    key: crate::startup_reader_draws::SlotKey,
    plane: SampledPlane,
}

thread_local! {
    static TXD_SAMPLE: RefCell<Option<(TxdSampleSlot, NativeBinding)>> = const { RefCell::new(None) };
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
    static PUBLISHED: RefCell<Option<(usize, usize, usize)>> = const { RefCell::new(None) };
}

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

/// Called only at checked machine-code windows in a stock `01A1FFA0` frame.
unsafe fn capture_selection(
    image: usize,
    frame: usize,
    interface: usize,
    selector: u32,
) -> Option<Capture> {
    unsafe {
        let parent = rd::<usize>(frame + 8).checked_sub(image)?.checked_sub(SHIFT)?;
        if !CALLERS.contains(&parent) {
            return None;
        }
        let hal: usize = rd(frame - 0xB0);
        let primitive: usize = rd(frame - 0x128);
        let batch: usize = rd(frame - 0x120);
        let end: usize = rd(frame - 0x140);
        let cache: usize = rd(frame - 0xE0);
        let fill: usize = rd(frame - 0xF8);
        if [hal, primitive, batch, cache, fill].contains(&0)
            || interface != hal + 0x1248
            || rd::<u32>(hal + 0x5C) & 0x28 != 0x28
            || rd::<usize>(batch + 8) != end || end == batch
            || rd::<usize>(batch + 0x40) != primitive
            || rd::<usize>(primitive + 0x18) != fill
            || rd::<u32>(primitive + 0x40) == 0
            || rd::<usize>(batch + 0x20) != cache
            || rd::<u32>(batch + 0x48) != 1 // the matrix loop visits exactly one mesh
            || rd::<u32>(batch + 0x28) == 2
        {
            return None;
        }
        let vt: usize = rd(hal);
        if vt == 0
            || rd::<usize>(vt + 0x118) != image + SHIFT + HAL_FILTER
            || rd::<usize>(vt + 0x380) != image + SHIFT + HAL_INDEXED
        {
            return None;
        }
        let ctx: usize = rd(hal + 0x9BA0);
        if ctx == 0 {
            return None;
        }
        let kind = match (rd::<u32>(fill + 0x10), selector) {
            (2, 0x800000) => Kind::SfSolid,
            (5, 1) => Kind::SfTex,
            // Exact selector, caller, one-mesh gate and (at publication) bound
            // pass identity. The 2D clip-row tap must also have executed.
            (_, 0x1005) => Kind::SfVertex,
            _ => return None,
        };
        Some(Capture {
            image,
            frame,
            hal,
            ctx,
            batch,
            cache,
            fill,
            kind,
            position: None,
            uv: None,
            rgba: None,
            texture: None,
        })
    }
}

// Observe the binder's completed CPU publication, including its already-bound
// fast path. 01A22FCD consumes all four authored wrapper words before returning.
unsafe fn sampled_plane(image: usize, ctx: usize, bind: &TextureBind) -> Option<SampledPlane> {
    let wrapper = bind.wrapper;
    unsafe {
        if bind.slot_word == 0
            || rd::<usize>(wrapper) != image + SHIFT + TEXTURE_VPTR
            || rd::<u8>(wrapper + 0x45) != 1
            || rd::<u64>(wrapper + 0x98) != 0
        {
            return None;
        }
        let plane: usize = rd(wrapper + 0x60);
        let backing = (plane != 0).then(|| rd::<usize>(plane))?;
        let record = (backing != 0).then(|| rd::<usize>(backing + 0x28))?;
        if record == 0 || rd::<usize>(ctx + 0x40 + 8 * usize::from(bind.slot_word >> 2)) != record {
            return None;
        }
        let token = rd(record + 0x18);
        let owner = if let Some(native) = tex::resolve_backing(image, backing) {
            SampledOwner::Texfamily(native.generation)
        } else {
            let (identity, _) = crate::startup_txd_views::STARTUP_TXD_VIEWS
                .acquire_published(backing, record, token)?;
            SampledOwner::MountedTxd(identity)
        };
        Some(SampledPlane { backing, record, token, owner })
    }
}

pub(crate) const MOUNTED_TXD_SAMPLE_OWNER: &str = "ordered-ui-mounted-txd";

// Only the ordered SF_TexTG draw may consume this texture. Do not register
// the token as a generally bindable guest descriptor at every reader.
pub(crate) unsafe fn take_txd_sample(
    image: usize, ctx: usize, pass: usize, key: crate::startup_reader_draws::SlotKey, record: usize,
) -> Result<Option<NativeBinding>> {
    let pending = TXD_SAMPLE.with_borrow_mut(|pending| {
        if pending.as_ref().is_some_and(|(slot, _)|
            (slot.image, slot.ctx, slot.key) == (image, ctx, key))
        {
            pending.take()
        } else {
            None
        }
    });
    let Some((slot, binding)) = pending else { return Ok(None) };
    let SampledPlane { backing, record: expected, token, owner } = slot.plane;
    ensure!(pass == slot.pass && record == expected && unsafe { rd::<usize>(record + 0x18) } == token,
        "mounted TXD pass or slot changed before draw");
    ensure!(crate::startup_txd_views::STARTUP_TXD_VIEWS.acquire_published(backing, record, token)
        .is_some_and(|(identity, _)| owner == SampledOwner::MountedTxd(identity)),
        "mounted TXD generation retired before draw");
    Ok(Some(binding))
}

unsafe fn textured(c: &Capture, pass: usize) -> Result<(Rows, vk::Sampler, Lease, Option<(TxdSampleSlot, NativeBinding)>)> {
    unsafe {
        let uv = c.uv.context("no first generated 2D texture matrix")?;
        let bind = c.texture.as_ref().context("no matching texture wrapper bind")?;
        let TextureBind { wrapper, control, slot_word, .. } = *bind;
        ensure!(
            rd::<usize>(c.fill + 0x20) == wrapper && rd::<u16>(c.fill + 0x18) == control,
            "Scaleform fill or sampler control changed"
        );
        let published = bind.published.context("Scaleform bind produced no native single-plane slot")?;
        ensure!(sampled_plane(c.image, c.ctx, bind) == Some(published),
            "Scaleform sampled slot changed after binding");
        let SampledPlane { backing, record, token, owner } = published;
        let slots = pass_slots(pass)?;
        let mut b = slots.iter().filter(|k| k.table == Table::B);
        let key = *b.next().context("Scaleform pass lacks its sampled slot")?;
        ensure!(
            slot_word != 0 && slot_word >> 2 == key.slot && b.next().is_none()
                && rd::<usize>(c.ctx + 0x40 + 8 * usize::from(key.slot)) == record,
            "Scaleform sampled slot names another record"
        );
        let (format, lease, txd) = match owner {
            SampledOwner::Texfamily(generation) => {
                let nb = tex::resolve_backing(c.image, backing)
                    .filter(|b| b.generation == generation)
                    .context("Scaleform backing generation is no longer live in texfamily")?;
                let (image, owner_record, owner_backing, role, view, native, range) =
                    tex::resolve_token(token).context("Scaleform sampled record is retired")?;
                ensure!(
                    image == c.image && owner_record == record && owner_backing == backing
                        && role == tex::Role::Sampled && Arc::ptr_eq(&nb.image, &native)
                        && native.usage.contains(vk::ImageUsageFlags::SAMPLED)
                        && range.aspect_mask == vk::ImageAspectFlags::COLOR && range.layer_count == 1,
                    "Scaleform plane is not the native sampled alias"
                );
                let format = match chokes::resolve_binding(c.image, record)? {
                    Some(NativeBinding::Image {
                        role: ImageRole::Sampled, image, view: bound_view, format, ..
                    }) if image == native.image && bound_view == view => format,
                    _ => anyhow::bail!("Scaleform reader binding is not this plane's sampled alias"),
                };
                (format, Arc::new((nb, native)) as Lease, None)
            }
            SampledOwner::MountedTxd(identity) => {
                let (actual, view) = crate::startup_txd_views::STARTUP_TXD_VIEWS
                    .acquire_published(backing, record, token)
                    .context("mounted TXD sampled generation retired")?;
                let desc = view.description();
                ensure!(actual == identity && desc.view_type == vk::ImageViewType::TYPE_2D
                    && desc.range.aspect_mask == vk::ImageAspectFlags::COLOR
                    && desc.range.base_mip_level == 0 && desc.range.level_count == desc.mip_levels
                    && desc.range.base_array_layer == 0 && desc.range.layer_count == 1,
                    "Scaleform needs the mounted TXD default 2D sampled range");
                let (image, handle) = (view.resource().image(), view.view());
                let lease = Arc::new(view) as Lease;
                let binding = NativeBinding::Image {
                    owner: MOUNTED_TXD_SAMPLE_OWNER, role: ImageRole::Sampled,
                    image, view: handle, format: desc.format, extent: desc.extent,
                    usage: vk::ImageUsageFlags::SAMPLED, range: desc.range,
                    clear: None, lease: lease.clone(),
                };
                let slot = TxdSampleSlot { image: c.image, ctx: c.ctx, pass, key, plane: published };
                (desc.format, lease, Some((slot, binding)))
            }
        };
        let handle: usize = rd(wrapper + 0x28);
        let manager = if handle != 0 { rd(handle + 0x10) } else { 0 };
        let renderer: usize = rd(c.hal + 0x2560);
        ensure!(
            renderer != 0
                && manager != 0
                && rd::<usize>(renderer + 0x9E80) == manager
                && rd::<usize>(manager) == c.image + SHIFT + MANAGER_VPTR,
            "Scaleform fill has no matching six-entry sampler-bank owner"
        );
        let sampler = acquire_sampler(c.image, control, format)?;
        Ok((uv, sampler.handle, Arc::new((sampler, lease)), txd))
    }
}

unsafe fn draw(c: Capture, regs: *const usize) -> Result<()> {
    unsafe {
        let index_byte_offset: usize = rd(c.cache + 0x80);
        let count: u32 = rd(c.cache + 0x5C);
        if *regs.add(F_RDI) != c.ctx || rd::<usize>(c.hal + 0x9BA0) != c.ctx
            || rd::<usize>(c.batch + 0x20) != c.cache
            || count == 0 || *regs.add(F_RSI) as u32 != count
            || index_byte_offset & 1 != 0 || *regs.add(F_RDX) as u32 != (index_byte_offset >> 1) as u32
            || *regs.add(F_RCX) as u32 != 0
            || rd::<u64>(c.ctx + 0x49068) & 0xE000_0000 == 0
        {
            return Ok(());
        }
        let Ok(targets) = chokes::current_targets(c.image, c.ctx) else {
            // The reader owns stock, mixed and attachment-error dispatch.
            return Ok(());
        };
        if targets.color.iter().all(Option::is_none) && targets.depth.is_none() {
            return Ok(());
        }
        let pass: usize = rd(c.ctx + 0x121D8);
        if !menu::scaleform_draw_matches(c.hal, c.kind, pass)? {
            return Ok(());
        }
        // The generic native reader does not advance this legacy ring. Do not
        // publish material constants if returning through 01A2127B would need
        // an unlowered wait/rollover. Leave the actual title tail in place.
        let header: usize = rd(c.ctx + 0x12118);
        ensure!(
            header != 0 && header % align_of::<u32>() == 0,
            "Scaleform draw has no aligned live command header"
        );
        let continuation =
            UiCommandContinuation::inspect_with(c.image, c.ctx, Some(header), |addr| {
                // Same live title fields the checked stock tail reads; reread
                // the phase from memory on each access.
                Ok((addr as *const u32).read_volatile())
            })?;
        ensure!(
            continuation == UiCommandContinuation::CpuCacheTail,
            "Scaleform draw requires unlowered command continuation {continuation:?}"
        );
        menu::set_scaleform_hal(c.hal)?;
        let position = c.position.context("missing 2D clip matrix from 01A206D7")?;
        if c.kind == Kind::SfVertex {
            // VS54 reads just these rows. Vertex fields still have to pass the
            // separate recipe admission check; do not infer them from 0x1005.
            menu::publish_variant_draw(
                c.ctx,
                VariantDraw {
                    position: Some(position),
                    uv: None,
                    cxform: None,
                    dither_layer: None,
                    sampler: vk::Sampler::null(),
                    lease: Arc::new(()),
                },
            )?;
            PUBLISHED.with_borrow_mut(|pending| *pending = Some((c.image, c.frame, c.ctx)));
            return Ok(());
        }
        let (uv, rgba, sampler, lease, txd) = match c.kind {
            Kind::SfSolid => (
                [[0.; 4]; 2],
                c.rgba
                    .context("missing normalized solid colour from 01A22184")?,
                vk::Sampler::null(),
                Arc::new(()) as Lease,
                None,
            ),
            Kind::SfTex => {
                let (uv, sampler, lease, txd) = textured(&c, pass)?;
                (uv, [0.; 4], sampler, lease, txd)
            }
            _ => unreachable!("variant returned above and capture_selection admits only three kinds"),
        };
        // The supported selectors do not use cxform. Blend is the stock-interned
        // context state (written at 01A210EF and read by the menu provider).
        menu::publish_sf_draw(
            c.ctx,
            SfDraw {
                position,
                uv,
                rgba,
                sampler,
                lease,
            },
        )?;
        TXD_SAMPLE.with_borrow_mut(|pending| *pending = txd);
        PUBLISHED.with_borrow_mut(|pending| *pending = Some((c.image, c.frame, c.ctx)));
        Ok(())
    }
}

fn clear_pending(image: usize, frame: usize) -> Result<()> {
    let ctx = PUBLISHED.with_borrow_mut(|pending| match *pending {
        Some((im, fp, ctx)) if im == image && fp == frame => {
            *pending = None;
            Some(ctx)
        }
        _ => None,
    });
    if let Some(ctx) = ctx {
        TXD_SAMPLE.with_borrow_mut(|pending| *pending = None);
        menu::clear_sf_draw(ctx)?;
    }
    Ok(())
}

unsafe fn tap(image: usize, op: u32, regs: *const usize, frame: usize) -> Result<()> {
    unsafe {
        match op {
            0 => {
                clear_pending(image, frame)?;
                let c = capture_selection(image, frame, *regs.add(F_RDI), *regs.add(F_RSI) as u32);
                CAPTURE.with_borrow_mut(|pending| *pending = c);
            }
            5 => {
                let c = CAPTURE.with_borrow_mut(Option::take);
                if let Some(c) = c.filter(|c| c.image == image && c.frame == frame) {
                    draw(c, regs)?;
                }
            }
            6 => clear_pending(image, frame)?,
            // r23-p5: UI mesh-cache page mirror (frame = preserved R15 batch / unused).
            7 => crate::startup_ui_cache_mirror::publish_after_miss(image, regs, frame)?,
            8 => crate::startup_ui_cache_mirror::withdraw_on_retire(image, *regs.add(F_RDI))?,
            1..=4 | 9 => CAPTURE.with_borrow_mut(|pending| {
                let Some(c) = pending
                    .as_mut()
                    .filter(|c| c.image == image && c.frame == frame)
                else {
                    return;
                };
                match (op, c.kind) {
                    (1, Kind::SfSolid)
                        if *regs.add(F_RDI) == c.hal + 0x1248
                            && *regs.add(F_RCX) == frame - 0x70
                            && *regs.add(F_RDX) as u32 == 8 =>
                    {
                        c.rgba = Some(rd(frame - 0x70));
                    }
                    (2, _) => c.position = Some(rd(frame - 0x70)),
                    // The loop emits texgen rows in order. Only the first pair is used by SF_TexTG.
                    (3, Kind::SfTex) if c.uv.is_none() => c.uv = Some(rd(frame - 0x70)),
                    (4, Kind::SfTex) => {
                        let wrapper = *regs.add(F_RDI);
                        // 01A204E5 stores the authored binding word; 01A22E2D
                        // indexes it with ESI + plane (zero for a single plane).
                        let ordinal = *regs.add(F_RSI) as u32 as usize;
                        c.texture = if wrapper != 0
                            && wrapper == rd::<usize>(c.fill + 0x20)
                            && ordinal < 4
                        {
                            Some(TextureBind {
                                wrapper,
                                control: rd(c.fill + 0x18),
                                slot_word: rd(wrapper + 0x98 + 2 * ordinal),
                                published: None,
                            })
                        } else {
                            None
                        };
                    }
                    (9, Kind::SfTex) => {
                        if let Some(bind) = c.texture.as_mut() {
                            bind.published = sampled_plane(image, c.ctx, bind);
                        }
                    }
                    _ => {}
                }
            }),
            _ => unreachable!(),
        }
        Ok(())
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_sf_publish(
    image: usize,
    op: u32,
    regs: *const usize,
    frame: usize,
) {
    if let Err(error) = unsafe { tap(image, op, regs, frame) } {
        // Let the reader preserve stock or issue its owner-qualified stop. Never replace the CALL here.
        eprintln!("Scaleform producer op {op}: {error:#}");
    }
}
