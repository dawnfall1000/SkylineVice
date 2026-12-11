//! Typed producer taps for the ordinary, one-mesh Scaleform draw. Never reads an SRT.
#[path = "startup_ui_continuation.rs"]
pub(crate) mod continuation;

#[path = "startup_sf_position.rs"]
mod position;

#[path = "startup_sf_keyed_plane.rs"]
pub(crate) mod keyed_plane;

#[path = "startup_sf_null_texture.rs"]
pub(crate) mod null_texture;

use self::continuation::UiCommandContinuation;
use self::position::{Position, Rows2 as Rows};

use std::{
    cell::RefCell,
    collections::HashMap,
    mem::align_of,
    sync::{Arc, Mutex, Weak},
};

use anyhow::{Context, Result, ensure};
use ash::vk;

use crate::{
    startup_state_registry::{Border, SAMPLER_SLOTS, SamplerSpec},
    startup_ui_menu_graphics::{self as menu, Kind, SfDraw, VariantDraw},
    startup_prim_texfamily as tex,
    startup_reader_chokes::{self as chokes, ImageRole, Lease, NativeBinding},
    startup_reader_draws::{DrawCall, PipelineRequest, Table, pass_slots},
};

const SHIFT: usize = 0x10000;
// Exact return PCs, not the sampled call's last byte. The first is
// 005126D0's viewport path, the second is 00513D50's ordered ring.
static CALLERS: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("UiContextEndAnchorsAnchor116"), 0x0051_3FC8]);
static HAL_FILTER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("UiContextAdmitNoWorkDrawSite124"));
const HAL_INDEXED: usize = 0x08CF_8080;
const TEXTURE_VPTR: usize = 0x0A3E_5C50;
const F_R11: usize = 0;
const F_R10: usize = 1;
const F_RDI: usize = 4;
const F_RSI: usize = 5;
const F_RDX: usize = 6;
const F_RCX: usize = 7;
const F_RAX: usize = 8;
const F_R8: usize = 3;
const SAVED_YMM_BYTES: usize = 32;
const SAVED_GPRS_PTR_OFFSET: usize = 0x200;
pub(crate) const SAMPLER_DWORD: u16 = 4;
const SAMPLER_WORD: usize = 0x1E6A8 + 4 * SAMPLER_DWORD as usize;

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
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SampledOwner {
    Texfamily(u64),
    MountedTxd(crate::startup_txd_views::TxdViewIdentity),
    /// r300: a keyed render target (stock 0386A690) published by the keyed-target owner;
    /// the raw handle of its native image is the live generation.
    KeyedTarget(u64),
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
    matrix: usize,
    batch: usize,
    cache: usize,
    fill: usize,
    kind: Kind,
    position: Position,
    uv: Option<Rows>,
    rgba: Option<[f32; 4]>,
    texture: Option<TextureBind>,
    sampler_write: Option<(usize, u32)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct TxdSampleSlot {
    image: usize,
    ctx: usize,
    pass: usize,
    key: crate::startup_reader_draws::SlotKey,
    plane: SampledPlane,
}

#[derive(Clone, Copy)]
pub(crate) struct SamplerDraw {
    image: usize,
    ctx: usize,
    pass: usize,
    call: DrawCall,
    pub hal: usize,
    pub effect: usize,
    pub id: u32,
    pub expected: SamplerSpec,
}

thread_local! {
    static TXD_SAMPLE: RefCell<Option<(TxdSampleSlot, NativeBinding)>> = const { RefCell::new(None) };
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
    static PUBLISHED: RefCell<Option<(usize, usize, usize)>> = const { RefCell::new(None) };
    static SAMPLER_DRAW: RefCell<Option<SamplerDraw>> = const { RefCell::new(None) };
}

/// Single-use, same-thread receipt. The draw tail clears it even when the
/// reader replays stock or never calls the menu provider.
pub(crate) fn take_sampler_draw(request: &PipelineRequest<'_>) -> Option<SamplerDraw> {
    SAMPLER_DRAW.with_borrow_mut(Option::take).filter(|s| {
        (s.image, s.ctx, s.pass, s.call) == (request.image, request.ctx, request.pass, request.call)
            && request.index_type == Some(vk::IndexType::UINT16)
            // SAFETY: matching receipt from the live synchronous title call.
            && unsafe { rd::<u32>(s.ctx + SAMPLER_WORD) == s.id }
    })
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
            || rd::<usize>(vt + 0x118) != image + SHIFT + (*HAL_FILTER)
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
            matrix: rd(frame - 0x138),
            batch,
            cache,
            fill,
            kind,
            position: Position::default(),
            uv: None,
            rgba: None,
            texture: None,
            sampler_write: None,
        })
    }
}

impl Capture {
    /// Validate the saved matrix identity against the HAL that originally
    /// selected this one-mesh draw. Do not infer this from render state or
    /// from the ordered movie's bounds, or seed a null context.
    unsafe fn selected_matrix(&self) -> Result<usize> {
        ensure!(
            self.matrix != 0 && unsafe { rd::<usize>(self.hal + 0x258) } == self.matrix,
            "Scaleform CPU matrix context is missing or changed"
        );
        Ok(self.matrix)
    }

    unsafe fn select_affine(&mut self, save: *const u8) -> Result<()> {
        let matrix = unsafe { self.selected_matrix()? };
        let regs = unsafe { save.add(SAVED_GPRS_PTR_OFFSET).cast::<*const usize>().read_unaligned() };
        ensure!(unsafe { *regs.add(F_RAX) } == matrix, "wrong live Scaleform clip source");
        // The byte-checked hook saves the exact four source vectors. Their
        // low 16 bytes are what the stock FMAs consume.
        let [v0, v1, h0, h1] = std::array::from_fn(|i| unsafe {
            save.add(i * SAVED_YMM_BYTES).cast::<[f32; 4]>().read_unaligned()
        });
        self.position.select_affine(unsafe { rd(matrix + 0x1e0) }, [h0, h1], [v0, v1])
    }

    unsafe fn confirm_projective(&mut self, regs: *const usize) -> Result<()> {
        self.position.select_projective()?;
        let matrix = unsafe { self.selected_matrix()? };
        let output = self.frame - 0x70;
        ensure!(
            unsafe { *regs.add(F_RDI) } == self.hal + 0x1248
                && unsafe { *regs.add(F_RDX) } == 0x16
                && unsafe { *regs.add(F_RCX) } == output
                && unsafe { *regs.add(F_R8) } == 16,
            "wrong Scaleform projective constant block"
        );
        unsafe {
            self.position.confirm_projective(rd(matrix + 0x200), rd(self.frame - 0xa0), rd(output))
        }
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
        plane_owner(image, backing, record)
    }
}

/// The native owner of a sampled view record over `backing` (context-free part
/// of `sampled_plane`): texfamily by the backing's live generation, else a
/// published mounted-TXD view of (backing, record, token at record+0x18).
unsafe fn plane_owner(image: usize, backing: usize, record: usize) -> Option<SampledPlane> {
    unsafe {
        let token = rd(record + 0x18);
        // Order: texfamily, mounted TXD, keyed target (r300).
        let owner = match keyed_plane::select(
            tex::resolve_backing(image, backing).map(|native| native.generation),
            || crate::startup_txd_views::STARTUP_TXD_VIEWS.acquire_published(backing, record, token).map(|(identity, _)| identity),
            || keyed_plane::owner_generation(&keyed_plane::LiveKeyed, image, backing, record),
        )? {
            keyed_plane::Selected::Texfamily(generation) => SampledOwner::Texfamily(generation),
            keyed_plane::Selected::Mounted(identity) => SampledOwner::MountedTxd(identity),
            keyed_plane::Selected::Keyed(generation) => SampledOwner::KeyedTarget(generation),
        };
        Some(SampledPlane { backing, record, token, owner })
    }
}

/// r295: the native owner of a sampled view record stock resolved for a plane,
/// static (`[[entry]+0x28]`) or dynamic (a provider's result, `01A22F5C`): the
/// texfamily token at `record+0x18` names its backing; otherwise the record's
/// backing reference at `+8` (the mounted-TXD view, as the UI video quad's
/// `081A8A40` view does). Both then go through `plane_owner`.
unsafe fn plane_owner_of_record(image: usize, record: usize) -> Option<SampledPlane> {
    unsafe {
        let token: usize = rd(record + 0x18);
        let backing = match tex::owner_of_token(token) {
            Some((owner_image, owner_record, backing)) if owner_image == image && owner_record == record => backing,
            _ => rd(record + 8),
        };
        (backing != 0).then_some(())?;
        plane_owner(image, backing, record)
    }
}

/// The native sampled binding of a published plane (context-free part of
/// `textured`): format, lease and the image binding with the identity checks.
unsafe fn resolve_plane_native(image: usize, published: SampledPlane) -> Result<(vk::Format, Lease, NativeBinding)> {
    let SampledPlane { backing, record, token, owner } = published;
    match owner {
        SampledOwner::Texfamily(generation) => {
            let nb = tex::resolve_backing(image, backing)
                .filter(|b| b.generation == generation)
                .context("Scaleform backing generation is no longer live in texfamily")?;
            // The plane is the engine record; its descriptor word can be re-minted after
            // publication (texfamily rebuilds the record's view when its backing is rebuilt),
            // so the live word at draw time names the view, not the word captured at publish.
            let live = unsafe { rd::<usize>(record + 0x18) };
            let token = if live != token && tex::resolve_token(live).is_some() { live } else { token };
            if tex::resolve_token(token).is_none() {
                // The record's descriptor slot was released (01BCBAB0 pushes it back to the pool and
                // memsets the 32-byte T# to zero) while the prepared batch still names it. Stock then
                // samples a zero T#, which returns 0 in every channel: the native equivalent is the
                // engine's transparent-black 2D default.
                sv_core::startup_guard_log::observe_once("Scaleform plane over a released slot", record as u64, || {
                    format!(
                        "record {record:#x} backing {backing:#x} word {token:#x}: descriptor slot released while the batch \
                         names it; sampled as the zero T# (transparent black)"
                    )
                });
                let default = sv_prim::startup_default_cells::resolve_default(image, sv_prim::startup_default_cells::DefaultKind::TransparentBlack2d)
                    .context("Scaleform plane over a released slot: transparent-black default not native")?;
                let binding = chokes::resolve_binding(image, default.record)?
                    .context("transparent-black default has no reader binding")?;
                let NativeBinding::Image { format, .. } = &binding else {
                    anyhow::bail!("transparent-black default binding is not an image");
                };
                return Ok((*format, Arc::new(default.image) as Lease, binding));
            }
            let (owner_image, owner_record, owner_backing, role, view, native, range) =
                tex::resolve_token(token).with_context(|| {
                    format!(
                        "Scaleform sampled record is retired (record {record:#x} backing {backing:#x} published word {token:#x} \
                         live word {live:#x} owner(published) {:?} owner(live) {:?} backing records {:?})",
                        tex::owner_of_token(token),
                        tex::owner_of_token(live),
                        tex::records_with_token(image, |_| true)
                            .into_iter()
                            .filter(|(r, _)| unsafe { rd::<usize>(*r + 8) } == backing)
                            .collect::<Vec<_>>()
                    )
                })?;
            // r295: a sampled view of a depth image names exactly its DEPTH aspect
            // (texfamily make_view; VUID-VkDescriptorImageInfo-imageView-01976): the
            // depth-based UI shader samples the scene depth as a float texture through
            // the ordinary sampler bank (no comparison sampler).
            ensure!(
                owner_image == image && owner_record == record && owner_backing == backing
                    && role == tex::Role::Sampled && Arc::ptr_eq(&nb.image, &native)
                    && native.usage.contains(vk::ImageUsageFlags::SAMPLED)
                    && sampled_aspect_ok(range),
                "Scaleform plane is not the native sampled alias (aspect {:?}, layers {})",
                range.aspect_mask, range.layer_count
            );
            let binding = match chokes::resolve_binding(image, record)? {
                Some(b @ NativeBinding::Image { role: ImageRole::Sampled, image: bound, view: bound_view, .. })
                    if bound == native.image && bound_view == view => b,
                _ => anyhow::bail!("Scaleform reader binding is not this plane's sampled alias"),
            };
            let NativeBinding::Image { format, .. } = &binding else { unreachable!() };
            Ok((*format, Arc::new((nb, native)) as Lease, binding))
        }
        SampledOwner::KeyedTarget(generation) => {
            keyed_plane::bind(&keyed_plane::LiveKeyed, image, backing, record, generation)
        }
        SampledOwner::MountedTxd(identity) => {
            // Any COLOR 2D view is a valid sampler2D source (mip or layer sub-range included);
            // a non-2D view gets a TYPE_2D view of the same image, cached and retired with
            // the dictionary entry. Only a non-colour aspect or a 3D image is refused.
            let (actual, view) = crate::startup_txd_views::acquire_startup_sampled_2d(backing, record, token)
                .context("Scaleform mounted TXD sampled plane")?
                .context("mounted TXD sampled generation retired")?;
            ensure!(actual == identity, "mounted TXD sampled generation changed");
            let desc = view.description();
            let published = view.published();
            let default_2d = published.view_type == vk::ImageViewType::TYPE_2D
                && published.range.base_mip_level == 0 && published.range.level_count == published.mip_levels
                && published.range.base_array_layer == 0 && published.range.layer_count == 1;
            if !default_2d {
                sv_core::startup_guard_log::observe_once(
                    "Scaleform mounted TXD sampled plane shape", record as u64, || format!(
                        "record {record:#x} texture {backing:#x} token {token:#x}: published {published:?}; \
                         bound {} {desc:?}",
                        if view.is_derived() { "derived TYPE_2D view" } else { "published view" }));
            }
            let (bound, handle) = (view.resource().image(), view.view());
            let dimensions = (published.mip_levels, published.array_layers);
            let lease = Arc::new(view) as Lease;
            let binding = NativeBinding::Image {
                owner: MOUNTED_TXD_SAMPLE_OWNER, role: ImageRole::Sampled, dimensions,
                image: bound, view: handle, format: desc.format, extent: desc.extent,
                usage: vk::ImageUsageFlags::SAMPLED, range: desc.range,
                clear: None, lease: lease.clone(),
            };
            Ok((desc.format, lease, binding))
        }
    }
}

/// One sampled aspect (COLOR, or DEPTH of a depth image) over one layer.
fn sampled_aspect_ok(range: vk::ImageSubresourceRange) -> bool {
    (range.aspect_mask == vk::ImageAspectFlags::COLOR || range.aspect_mask == vk::ImageAspectFlags::DEPTH)
        && range.layer_count == 1
}

/// The six-entry sampler-bank owner of a fill's texture wrapper: manager =
/// [[wrapper+28]+10], the HAL renderer's [ +9E80] and class `MANAGER_VPTR`.
unsafe fn sampler_manager(image: usize, hal: usize, wrapper: usize) -> Result<usize> {
    unsafe {
        let handle: usize = rd(wrapper + 0x28);
        let manager = if handle != 0 { rd(handle + 0x10) } else { 0 };
        let renderer: usize = rd(hal + 0x2560);
        ensure!(
            renderer != 0
                && manager != 0
                && rd::<usize>(renderer + 0x9E80) == manager
                && rd::<usize>(manager) == image + SHIFT + MANAGER_VPTR,
            "Scaleform fill has no matching six-entry sampler-bank owner (wrapper {wrapper:#x} handle {handle:#x} manager {manager:#x} renderer {renderer:#x})"
        );
        Ok(manager)
    }
}

/// r321 (G4): the six-entry sampler bank a null-context draw's `[HAL+9B50]` words
/// index: the HAL renderer's `[[HAL+2560]+9E80]`. Stock rebinds every wrapper to
/// exactly this manager before it stores a bank id (`sub_8EF1B60` at 01A1FFA0.c
/// ~765 / ~1436, 08CF5660.c:25-27), so no wrapper identity is needed. The class
/// check stays: reading the bank of another object would select the wrong sampler.
pub(crate) unsafe fn hal_sampler_manager(image: usize, hal: usize) -> Result<usize> {
    unsafe {
        let renderer: usize = rd(hal + 0x2560);
        let manager: usize = if renderer != 0 { rd(renderer + 0x9E80) } else { 0 };
        ensure!(
            manager != 0 && rd::<usize>(manager) == image + SHIFT + MANAGER_VPTR,
            "Scaleform HAL {hal:#x} renderer {renderer:#x} has no six-entry sampler-bank owner at [+9E80] (manager {manager:#x})"
        );
        Ok(manager)
    }
}

/// The registry sampler spec the authored control selects (`sampler_info`).
fn sampler_spec(control: u16) -> (u8, SamplerSpec) {
    let (selector, info) = sampler_info(control);
    (selector, SamplerSpec {
        mag: info.mag_filter, min: info.min_filter, mipmap: info.mipmap_mode,
        address: [info.address_mode_u, info.address_mode_v, info.address_mode_w],
        lod_bias_sixteenths: 0, anisotropy: None, compare: None,
        border: Border::TransparentBlack, reduction: vk::SamplerReductionMode::WEIGHTED_AVERAGE,
    })
}

pub(crate) use sv_prim::startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER;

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

unsafe fn textured(c: &Capture, pass: usize, call: DrawCall) -> Result<(Rows, vk::Sampler, Lease, Option<(TxdSampleSlot, NativeBinding)>, Option<SamplerDraw>)> {
    unsafe {
        let uv = c.uv.context("no first generated 2D texture matrix")?;
        let bind = c.texture.as_ref().context("no matching texture wrapper bind")?;
        let TextureBind { wrapper, control, slot_word, .. } = *bind;
        ensure!(
            rd::<usize>(c.fill + 0x20) == wrapper && rd::<u16>(c.fill + 0x18) == control,
            "Scaleform fill or sampler control changed"
        );
        // r295: the completed CPU publication (01A22FCD zeroed the words), read at the draw.
        let published = sampled_plane(c.image, c.ctx, bind)
            .context("Scaleform bind produced no native single-plane slot")?;
        let SampledPlane { record, owner, .. } = published;
        let slots = pass_slots(pass)?;
        let mut b = slots.iter().filter(|k| k.table == Table::B);
        let key = *b.next().context("Scaleform pass lacks its sampled slot")?;
        ensure!(
            slot_word != 0 && slot_word >> 2 == key.slot && b.next().is_none()
                && rd::<usize>(c.ctx + 0x40 + 8 * usize::from(key.slot)) == record,
            "Scaleform sampled slot names another record"
        );
        let (format, lease, binding) = resolve_plane_native(c.image, published)?;
        let txd = matches!(owner, SampledOwner::MountedTxd(_))
            .then(|| (TxdSampleSlot { image: c.image, ctx: c.ctx, pass, key, plane: published }, binding));
        let manager = sampler_manager(c.image, c.hal, wrapper)?;
        let (selector, expected) = sampler_spec(control);
        let sampler_draw = c.sampler_write.and_then(|(writer_pass, id)| {
            let manager_id = rd::<u32>(manager + 0x1E8 + 4 * usize::from(selector));
            let effects = rd::<usize>(c.hal + menu::HAL_EFFECTS);
            let effect = (effects != 0).then(|| rd::<usize>(effects + 8 * menu::SF_TEX_ROW))?;
            (writer_pass == pass && id < SAMPLER_SLOTS && id == manager_id
                && id == rd::<u32>(c.ctx + SAMPLER_WORD) && effect != 0).then_some(SamplerDraw {
                image: c.image, ctx: c.ctx, pass, call, hal: c.hal, effect, id, expected,
            })
        });
        let sampler = acquire_sampler(c.image, control, format)?;
        Ok((uv, sampler.handle, Arc::new((sampler, lease)), txd, sampler_draw))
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
        if matches!(c.position, Position::Projective) {
            // Stock owns this 16-float shader path. Never publish an affine
            // indexed-draw receipt for it.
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
        let position = c.position.affine().context("missing confirmed 2D clip matrix from 01A20641/01A206D7")?;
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
        let (uv, rgba, sampler, lease, txd, sampler_draw) = match c.kind {
            Kind::SfSolid => (
                [[0.; 4]; 2],
                c.rgba
                    .context("missing normalized solid colour from 01A22184")?,
                vk::Sampler::null(),
                Arc::new(()) as Lease,
                None,
                None,
            ),
            Kind::SfTex => {
                let call = DrawCall::Indexed {
                    index_count: count, first_index: (index_byte_offset >> 1) as u32,
                    vertex_offset: 0, instances: 1,
                };
                let (uv, sampler, lease, txd, id) = textured(&c, pass, call)?;
                (uv, [0.; 4], sampler, lease, txd, id)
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
        SAMPLER_DRAW.with_borrow_mut(|pending| *pending = sampler_draw);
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
        SAMPLER_DRAW.with_borrow_mut(|pending| *pending = None);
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
            6 => {
                // r295: binds this live-context draw published into the console
                // context are not the null-context route's.
                null_texture::discard();
                clear_pending(image, frame)?
            }
            // r23-p5: UI mesh-cache page mirror (frame = preserved R15 batch / unused).
            7 => crate::startup_ui_cache_mirror::publish_after_miss(image, regs, frame)?,
            8 => crate::startup_ui_cache_mirror::withdraw_on_retire(image, *regs.add(F_RDI))?,
            // r295: the entry of 01A22D20 (RDI = wrapper, ESI = first slot), every
            // caller. `frame` is the caller's RBP and is not used.
            15 => {
                let (wrapper, first) = (*regs.add(F_RDI), *regs.add(F_RSI) as u32);
                null_texture::tap_entry(&null_texture::Raw, wrapper, first);
                // The live-context capture takes the bind of its own fill wrapper
                // (argument identity: [fill+0x20]); other binds leave it unchanged.
                CAPTURE.with_borrow_mut(|pending| {
                    if let Some(c) = pending.as_mut().filter(|c| c.image == image && c.kind == Kind::SfTex) {
                        let ordinal = first as usize;
                        if wrapper != 0 && wrapper == rd::<usize>(c.fill + 0x20) && ordinal < 4 {
                            // 01A204E5 stores the authored binding word; 01A22E2D
                            // indexes it with ESI + plane (zero for a single plane).
                            c.texture = Some(TextureBind {
                                wrapper,
                                control: rd(c.fill + 0x18),
                                slot_word: rd(wrapper + 0x98 + 2 * ordinal),
                            });
                        }
                    }
                });
            }
            1..=3 | 10..=12 => {
                CAPTURE.with_borrow_mut(|pending| {
                let Some(c) = pending
                    .as_mut()
                    .filter(|c| c.image == image && c.frame == frame)
                else {
                    return Ok(());
                };
                match (op, c.kind) {
                    (1, Kind::SfSolid)
                        if *regs.add(F_RDI) == c.hal + 0x1248
                            && *regs.add(F_RCX) == frame - 0x70
                            && *regs.add(F_RDX) as u32 == 8 =>
                    {
                        c.rgba = Some(rd(frame - 0x70));
                    }
                    (2, _) => c.position.confirm_affine(rd(frame - 0x70))?,
                    // This op alone receives the aligned _SAVE base, not its
                    // GPR spill. All existing operations retain their ABI.
                    (11, _) => c.select_affine(regs.cast())?,
                    (12, _) => c.confirm_projective(regs)?,
                    // The loop emits texgen rows in order. Only the first pair is used by SF_TexTG.
                    (3, Kind::SfTex) if c.uv.is_none() => c.uv = Some(rd(frame - 0x70)),
                    (10, Kind::SfTex) => {
                        // R10 = selected linked pass; ECX = first scalar dword;
                        // R11 = copy count (zero reaches the rejoin without writing).
                        let pass = *regs.add(F_R10);
                        c.sampler_write = (pass != 0 && pass == rd::<usize>(c.ctx + 0x121D8)
                            && rd::<usize>(c.hal + 0x9BA0) == c.ctx
                            && *regs.add(F_RCX) as u32 == u32::from(SAMPLER_DWORD)
                            && *regs.add(F_R11) == 2)
                            .then(|| (pass, rd::<u32>(c.ctx + SAMPLER_WORD)));
                    }
                    _ => {}
                }
                Ok::<_, anyhow::Error>(())
            })?
            }
            _ => unreachable!(),
        }
        Ok(())
    }
}

/// r124: guard B (`kind` 1) / C (`kind` 2) of `01A22D20` on the null-context
/// path: the wrapper (`[rbp-0x30]`), R12 (the sampled view record stock would
/// publish into `[ctx+0x40+slot*8]`: static `[[entry]+0x28]` or, r295, the
/// provider result of a dynamic plane), RBX (slot word) and R14 (plane index).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_sf_texture_plane(
    image: usize,
    kind: u32,
    wrapper: usize,
    record: usize,
    word: usize,
    index: usize,
) {
    // r321 (G2): also the store / clear of this thread's persistent slot table.
    unsafe { null_texture::plane_event(image, kind, wrapper, record, word as u16, index as u32) };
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

#[cfg(test)]
mod r124_manager_tests {
    use super::*;

    /// r295: a sampled plane names one aspect over one layer: COLOR, or DEPTH of a
    /// depth image (the scene depth the depth-based UI shader samples, r291a).
    #[test]
    fn sampled_plane_accepts_colour_or_depth_single_aspect() {
        let range = |aspect_mask, layer_count| vk::ImageSubresourceRange {
            aspect_mask, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count,
        };
        use vk::ImageAspectFlags as A;
        assert!(sampled_aspect_ok(range(A::COLOR, 1)));
        assert!(sampled_aspect_ok(range(A::DEPTH, 1)));
        assert!(!sampled_aspect_ok(range(A::DEPTH | A::STENCIL, 1)));
        assert!(!sampled_aspect_ok(range(A::STENCIL, 1)));
        assert!(!sampled_aspect_ok(range(A::DEPTH, 2)));
        assert!(!sampled_aspect_ok(range(A::COLOR, 6)));
    }

    /// r124: the six-entry sampler-bank owner of a wrapper: [[wrapper+28]+10]
    /// must be the HAL renderer's [+9E80] with class MANAGER_VPTR.
    #[test]
    fn sampler_manager_requires_the_hal_renderer_bank() {
        let image = 0x7000_0000_0000usize;
        let mut manager = vec![0usize; 0x200];
        manager[0] = image + SHIFT + MANAGER_VPTR;
        let m = manager.as_ptr() as usize;
        let mut handle = vec![0usize; 4];
        handle[2] = m; // +0x10
        let mut wrapper = vec![0usize; 0x20];
        wrapper[5] = handle.as_ptr() as usize; // +0x28
        let mut renderer = vec![0usize; 0x9E80 / 8 + 1];
        renderer[0x9E80 / 8] = m;
        let mut hal = vec![0usize; 0x2560 / 8 + 1];
        hal[0x2560 / 8] = renderer.as_ptr() as usize;
        let (w, h) = (wrapper.as_ptr() as usize, hal.as_ptr() as usize);
        assert_eq!(unsafe { sampler_manager(image, h, w) }.unwrap(), m);
        // foreign manager class
        manager[0] = image + SHIFT + 0x1234;
        let e = unsafe { sampler_manager(image, h, w) }.unwrap_err().to_string();
        assert!(e.contains("sampler-bank owner") && e.contains(&format!("{m:#x}")), "{e}");
        manager[0] = image + SHIFT + MANAGER_VPTR;
        // a bank the HAL renderer does not own
        renderer[0x9E80 / 8] = m + 8;
        assert!(unsafe { sampler_manager(image, h, w) }.is_err());
        let _ = (&mut wrapper, &mut handle, &mut hal);
    }

    /// r321 (G4): the null-context draw's bank is the HAL renderer's [+9E80] of class
    /// MANAGER_VPTR, with no wrapper identity.
    #[test]
    fn hal_sampler_manager_reads_the_renderer_bank_without_a_wrapper() {
        let image = 0x7000_0000_0000usize;
        let mut manager = vec![0usize; 0x200];
        manager[0] = image + SHIFT + MANAGER_VPTR;
        let m = manager.as_ptr() as usize;
        let mut renderer = vec![0usize; 0x9E80 / 8 + 1];
        renderer[0x9E80 / 8] = m;
        let mut hal = vec![0usize; 0x2560 / 8 + 1];
        hal[0x2560 / 8] = renderer.as_ptr() as usize;
        let h = hal.as_ptr() as usize;
        assert_eq!(unsafe { hal_sampler_manager(image, h) }.unwrap(), m);
        manager[0] = image + SHIFT + 0x1234;
        assert!(unsafe { hal_sampler_manager(image, h) }.unwrap_err().to_string().contains("sampler-bank owner"));
        renderer[0x9E80 / 8] = 0;
        assert!(unsafe { hal_sampler_manager(image, h) }.is_err());
        let _ = (&mut manager, &mut hal);
    }
}

