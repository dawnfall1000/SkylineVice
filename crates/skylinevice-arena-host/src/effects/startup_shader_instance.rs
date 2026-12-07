//! Native effect owner for the drawable shader-instance placement
//! (`PlaceRetailDrawableShaderInstance`, ELF `0854A590`).
//!
//! # Stock contract (map in `target/wk-r77-shaderinst/handoff.md`)
//!
//! `PlaceRetailDrawableBase` (`00AA7C90`) calls `0854A590(instance, resource_map)` once per
//! shader of the drawable's shader group (`00AA94E0`, return `00AA94E5`; the only caller).
//! The 0x40-byte CPU instance carries `+0` the effect key (the registry [`name_hash`] of the
//! effect name), `+4` the tag `'meta'`, `+8/+0x10` serialized parameter arrays, `+0x20` the
//! serialized parameter template, `+0x28` the created-view list, `+0x30` constant-buffer
//! groups, `+0x3A` the parameter backing extent.
//!
//! * `0854A5C3..0854A68B`: the key probes the published-effect set `E3F2000` (murmur
//!   finalizer `85EBCA6B/C2B2AE35`); a hit stores `[E67DAC0] + offset` into `instance+0`.
//! * `0854A69A`: zero key, empty set or miss: store the default effect `[0E3F52C8]`
//!   (`standard_rdp_base`, written only by the full-FXDB job at `0654DBAD`) and `INT 41` at
//!   `0854A6AA` when it is null.
//! * `0854A6B0..`: everything after the selection reads CPU data only: the effect's
//!   parameter layout (`effect+0`), `+C88/+C90` declaration tables, `+C98` parameter table and
//!   `+CFD`; `'meta'` check (`INT 41` at `0854A704`), template relocation and the
//!   parameter/texture loops.
//!
//! The native full FXDB never fills `E3F2000` and skips the `0654DBAD` store, so every
//! placement reaches `0854A69A` with a null default. The installer
//! (`installers/effects/attach_ps5_shader_instance.py`) detours that instruction while
//! `skylinevice_full_fxdb_standard_rdp_native` is set and asks [`skylinevice_shader_instance_effect`]
//! for the effect. The owner serves the same CPU effect object the effect registry serves to
//! every other caller (`+0` parameter layout, `+C38..+CFD` tables, console slots null) and the
//! thunk lets the stock `mov [r13], rcx` publish it. The instance object, its relocation, the
//! parameter loops and the destructor (`02C286B0`, which reads only `effect+0` and `+CFD`) stay
//! stock. A zero key selects the stock default `standard_rdp_base`. A non-zero key the mounted
//! FXDB does not serve refuses: stock would silently draw it with the default effect, which is
//! not the title's data. Refusals log synchronously and take the thunk's focused `UD2`.
//!
//! The reinterpreted texture view (`01404490 -> 01BCA490` at `0140455B`) is guarded by
//! [`skylinevice_shader_instance_view_guard`]: a texfamily-owned backing keeps its
//! return-admitted native arm and a stock texture its stock arm, but a texture whose default
//! view carries a native TXD token has no owner for a second view type, so it stops there.
use super::startup_row180_effect_hooks::{serve_key, serve_literal};
use anyhow::Result;
use std::collections::HashSet;
use std::sync::Mutex;
use sv_core::startup_guard_log::log_now;

const PE_SHIFT: usize = 0x10000;
/// Instance tag at `+4`, checked by stock at `0854A6BB` after the selection.
const META: u32 = 0x6d65_7461;
/// The stock zero-key/miss default (`ResolveRetailFullReadyStandardRdpBaseEffect`).
pub(crate) const DEFAULT_EFFECT: &str = "standard_rdp_base";

static PLACEMENT_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ShaderInstancePlacementReturn"));
/// The three `call 01404490` returns inside `0854A590` (its only callers).
fn view_return(caller: usize) -> bool {
    caller == sv_core::sym!("ShaderInstanceViewReturnA")
        || caller == sv_core::sym!("ShaderInstanceViewReturnB")
        || caller == sv_core::sym!("ShaderInstanceViewReturnC")
}

/// Effect side of the owner (mockable).
pub(crate) trait Effects {
    fn by_key(&self, image: usize, key: u32, caller: usize) -> Result<usize>;
    fn by_name(&self, image: usize, name: &str, caller: usize) -> Result<usize>;
}

struct Mounted;

impl Effects for Mounted {
    fn by_key(&self, image: usize, key: u32, caller: usize) -> Result<usize> {
        serve_key(image, key, caller)
    }
    fn by_name(&self, image: usize, name: &str, caller: usize) -> Result<usize> {
        serve_literal(image, name, caller)
    }
}

static PLACED: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

/// Select the effect for one placement. `Err` carries the refusal line.
///
/// # Safety
/// `instance` is null or the stock 0x40-byte shader instance (`R13`).
pub(crate) unsafe fn select(
    effects: &dyn Effects,
    image: usize,
    instance: usize,
    ret: usize,
) -> std::result::Result<usize, String> {
    let caller = ret.wrapping_sub(image.wrapping_add(PE_SHIFT));
    if image == 0 || instance == 0 {
        return Err(format!(
            "SkylineVice shader instance placement refused: null image/instance (caller ELF {caller:#x})"
        ));
    }
    if caller != *PLACEMENT_RETURN {
        return Err(format!(
            "SkylineVice shader instance placement refused: caller ELF {caller:#x} is not the drawable placement {:#010x}; instance {instance:#x}",
            *PLACEMENT_RETURN
        ));
    }
    let (key, tag) = unsafe {
        let words = instance as *const u32;
        (words.read_unaligned(), words.add(1).read_unaligned())
    };
    let (object, what) = if key == 0 {
        // Stock: zero key goes straight to the default effect (0854A5CA -> 0854A69A).
        (effects.by_name(image, DEFAULT_EFFECT, caller), format!("default effect '{DEFAULT_EFFECT}'"))
    } else {
        (effects.by_key(image, key, caller), format!("effect key {key:#010x}"))
    };
    let object = match object {
        Ok(0) => {
            return Err(format!(
                "SkylineVice shader instance placement refused: {what} (instance {instance:#x}, tag {tag:#010x}, caller ELF {caller:#x}) has no native CPU effect object (not in the mounted FXDB or its tables were refused); the stock fallback to the legacy default effect [0E3F52C8] is not native"
            ));
        }
        Ok(object) => object,
        Err(error) => {
            return Err(format!(
                "SkylineVice shader instance placement refused: {what} (instance {instance:#x}, caller ELF {caller:#x}): {error:#}"
            ));
        }
    };
    // 0854A6B0 dereferences effect+0 (the CPU parameter layout) unconditionally.
    let layout = unsafe { (object as *const usize).read_unaligned() };
    if layout == 0 {
        return Err(format!(
            "SkylineVice shader instance placement refused: {what} -> effect {object:#x} has no CPU parameter layout at +0 (instance {instance:#x}, caller ELF {caller:#x})"
        ));
    }
    if let Ok(mut placed) = PLACED.lock() {
        if placed.get_or_insert_with(HashSet::new).insert(key) {
            eprintln!(
                "SkylineVice shader instance placement: {what} -> native CPU effect {object:#x} (layout {layout:#x}, tag {}, caller ELF {caller:#x})",
                if tag == META { "meta".to_owned() } else { format!("{tag:#010x}: stock INT 41 follows") }
            );
        }
    }
    Ok(object)
}

/// Thunk target at ELF `0854A69A` (native full FXDB only): `image` = PE base, `instance` =
/// guest `R13`, `ret` = the placement's guest return word (`[RBP+8]`). Returns the CPU effect
/// object the stock store publishes, or 0 for the focused `UD2`.
///
/// # Safety
/// `instance` is the live shader instance of the detoured frame.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_shader_instance_effect(
    image: *mut u8,
    instance: *const u8,
    ret: usize,
) -> usize {
    let result = std::panic::catch_unwind(|| unsafe {
        select(&Mounted, image.addr(), instance.addr(), ret)
    });
    match result {
        Ok(Ok(object)) => object,
        Ok(Err(line)) => {
            log_now(&line);
            0
        }
        Err(_) => {
            log_now("SkylineVice shader instance placement panicked");
            0
        }
    }
}

/// Classification of a texture handed to the reinterpreted-view call.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ViewOwner {
    /// texfamily owns the backing: its return-admitted `01BCA490` arm creates the view.
    Texfamily,
    /// Stock texture with a stock default view: stock `01BCA490`.
    Stock,
    // A default view with a native (`1`) or stale (`-1`) TXD token is a refusal (`Err`).
}

/// Native-ownership queries (mockable).
pub(crate) trait Views {
    fn texfamily_backing(&self, image: usize, texture: usize) -> bool;
    /// `skylinevice_txd_view_edge(texture, view, token, 0)`.
    fn txd_edge(&self, texture: usize, view: usize, token: usize) -> i32;
}

struct Native;

impl Views for Native {
    fn texfamily_backing(&self, image: usize, texture: usize) -> bool {
        sv_prim::startup_prim_texfamily::resolve_backing(image, texture).is_some()
    }
    fn txd_edge(&self, texture: usize, view: usize, token: usize) -> i32 {
        sv_prim::startup_txd_views::skylinevice_txd_view_edge(texture, view, token, 0)
    }
}

/// Decide the `0140455B` call. `Ok(())` runs it; `Err` is the refusal line.
///
/// # Safety
/// `texture` is the stock texture (`R12`) whose default view `[texture+0x28]` stock already
/// read at `014044EC`; `request` is the stock 0x20-byte view request.
pub(crate) unsafe fn check_view(
    views: &dyn Views,
    image: usize,
    texture: usize,
    request: usize,
    ret: usize,
) -> std::result::Result<ViewOwner, String> {
    let caller = ret.wrapping_sub(image.wrapping_add(PE_SHIFT));
    if !view_return(caller) {
        return Err(format!(
            "SkylineVice shader instance view refused: 01404490 return ELF {caller:#x} is not a 0854A590 parameter loop; texture {texture:#x}"
        ));
    }
    if texture == 0 || request == 0 {
        return Err(format!(
            "SkylineVice shader instance view refused: null texture/request (caller ELF {caller:#x})"
        ));
    }
    if views.texfamily_backing(image, texture) {
        return Ok(ViewOwner::Texfamily);
    }
    let (view, wanted) = unsafe {
        ((texture as *const u8).add(0x28).cast::<usize>().read_unaligned(), (request as *const u8).add(0x19).read())
    };
    if view == 0 {
        return Ok(ViewOwner::Stock);
    }
    let (token, current) = unsafe {
        let p = view as *const u8;
        (p.add(0x18).cast::<usize>().read_unaligned(), p.add(0x10).read())
    };
    match views.txd_edge(texture, view, token) {
        0 => Ok(ViewOwner::Stock),
        edge => Err(format!(
            "SkylineVice shader instance view refused: texture {texture:#x} default view {view:#x} carries a {} TXD token {token:#x} (view type/kind byte {current:#04x}); the shader parameter needs a reinterpreted view of type {wanted} (01404490 -> 01BCA490, caller ELF {caller:#x}) and no native owner creates a second view of a TXD image",
            if edge == 1 { "native" } else { "stale" }
        )),
    }
}

/// Thunk target at ELF `0140455B` (before `call CreateSampledTextureView`): 0 runs the call
/// with its original return word, nonzero takes the focused `UD2`.
///
/// # Safety
/// Arguments are the live guest `R12` (texture), `RSI` (request) and `[RBP+8]`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_shader_instance_view_guard(
    image: *mut u8,
    texture: usize,
    request: usize,
    ret: usize,
) -> u32 {
    let result = std::panic::catch_unwind(|| unsafe { check_view(&Native, image.addr(), texture, request, ret) });
    match result {
        Ok(Ok(_)) => 0,
        Ok(Err(line)) => {
            log_now(&line);
            1
        }
        Err(_) => {
            log_now("SkylineVice shader instance view guard panicked");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::name_hash;
    use std::cell::RefCell;

    const IMAGE: usize = 0x4000_0000;

    fn ret(elf: usize) -> usize {
        IMAGE + PE_SHIFT + elf
    }

    #[derive(Default)]
    struct Fx {
        objects: Vec<(u32, usize)>,
        asked: RefCell<Vec<String>>,
        fail: bool,
    }

    impl Effects for Fx {
        fn by_key(&self, _: usize, key: u32, caller: usize) -> Result<usize> {
            anyhow::ensure!(!self.fail, "no mounted FXDB");
            self.asked.borrow_mut().push(format!("key {key:#x} {caller:#x}"));
            Ok(self.objects.iter().find(|(k, _)| *k == key).map_or(0, |&(_, o)| o))
        }
        fn by_name(&self, _: usize, name: &str, caller: usize) -> Result<usize> {
            self.asked.borrow_mut().push(format!("name {name} {caller:#x}"));
            self.by_key(IMAGE, name_hash(name.as_bytes()), caller)
        }
    }

    fn instance(key: u32) -> Box<[u32; 16]> {
        let mut words = Box::new([0u32; 16]);
        words[0] = key;
        words[1] = META;
        words
    }

    #[test]
    fn placement_serves_the_registry_object_for_the_instance_key() {
        let sky = name_hash(b"sky_system");
        assert_eq!(sky, 0xbd37_f63e, "the r77v fault key");
        // A CPU effect object whose +0 is a parameter layout.
        let layout = [0u8; 0x70];
        let sky_object = Box::new([layout.as_ptr().addr(), 0, 0, 0]);
        let default_object = Box::new([layout.as_ptr().addr(), 1, 0, 0]);
        let no_layout = Box::new([0usize; 4]);
        let fx = Fx {
            objects: vec![
                (sky, sky_object.as_ptr().addr()),
                (name_hash(DEFAULT_EFFECT.as_bytes()), default_object.as_ptr().addr()),
                (0x1111_2222, no_layout.as_ptr().addr()),
            ],
            ..Fx::default()
        };
        let placement = ret(*PLACEMENT_RETURN);
        assert_eq!(*PLACEMENT_RETURN, 0x00aa_94e5);
        let inst = instance(sky);
        let got = unsafe { select(&fx, IMAGE, inst.as_ptr().addr(), placement) };
        assert_eq!(got, Ok(sky_object.as_ptr().addr()));
        assert_eq!(fx.asked.borrow()[0], format!("key {sky:#x} {:#x}", 0x00aa_94e5));
        // Zero key: the stock default effect, by name.
        let zero = instance(0);
        let got = unsafe { select(&fx, IMAGE, zero.as_ptr().addr(), placement) };
        assert_eq!(got, Ok(default_object.as_ptr().addr()));
        assert!(fx.asked.borrow().iter().any(|a| a.starts_with("name standard_rdp_base")));
        // Unknown key refuses naming the key and caller (no silent default).
        let unknown = instance(0xdead_beef);
        let err = unsafe { select(&fx, IMAGE, unknown.as_ptr().addr(), placement) }.unwrap_err();
        assert!(err.contains("0xdeadbeef") && err.contains("0xaa94e5"), "{err}");
        // An object without a parameter layout refuses (0854A6B0 dereferences it).
        let bare = instance(0x1111_2222);
        let err = unsafe { select(&fx, IMAGE, bare.as_ptr().addr(), placement) }.unwrap_err();
        assert!(err.contains("parameter layout"), "{err}");
        // Unknown caller and null instance refuse before any lookup.
        let before = fx.asked.borrow().len();
        assert!(unsafe { select(&fx, IMAGE, inst.as_ptr().addr(), ret(0x00aa_94e0)) }.is_err());
        assert!(unsafe { select(&fx, IMAGE, 0, placement) }.is_err());
        assert_eq!(fx.asked.borrow().len(), before);
        // Catalog errors refuse.
        let broken = Fx { fail: true, ..Fx::default() };
        assert!(unsafe { select(&broken, IMAGE, inst.as_ptr().addr(), placement) }.unwrap_err().contains("no mounted FXDB"));
        // A wrong tag is still served: the stock 'meta' INT 41 (0854A704) runs after the store.
        let mut odd = instance(sky);
        odd[1] = 0x1234_5678;
        assert_eq!(unsafe { select(&fx, IMAGE, odd.as_ptr().addr(), placement) }, Ok(sky_object.as_ptr().addr()));
    }

    #[test]
    fn exported_bridge_refuses_without_a_mounted_catalog() {
        let inst = instance(0xbd37_f63e);
        // No archive bank in this process: the bridge answers 0 (focused UD2), never a pointer.
        let got = unsafe {
            skylinevice_shader_instance_effect(IMAGE as *mut u8, inst.as_ptr().cast(), ret(*PLACEMENT_RETURN))
        };
        assert_eq!(got, 0);
        let got = unsafe {
            skylinevice_shader_instance_effect(IMAGE as *mut u8, inst.as_ptr().cast(), ret(0x1234))
        };
        assert_eq!(got, 0);
    }

    struct Vw {
        texfamily: bool,
        edge: i32,
        seen: RefCell<Vec<(usize, usize, usize)>>,
    }

    impl Views for Vw {
        fn texfamily_backing(&self, _: usize, _: usize) -> bool {
            self.texfamily
        }
        fn txd_edge(&self, texture: usize, view: usize, token: usize) -> i32 {
            self.seen.borrow_mut().push((texture, view, token));
            self.edge
        }
    }

    #[test]
    fn reinterpreted_views_of_native_txd_textures_stop() {
        // Default view record: +0x10 type/kind byte, +0x18 token.
        let mut view = Box::new([0u8; 0x20]);
        view[0x10] = 0x81; // type 8 (not in the 0xAC8 set) over kind 1
        view[0x18..0x20].copy_from_slice(&0x7777_0000usize.to_le_bytes());
        let mut texture = Box::new([0u8; 0x60]);
        texture[0x28..0x30].copy_from_slice(&view.as_ptr().addr().to_le_bytes());
        let mut request = Box::new([0u8; 0x20]);
        request[0x19] = 6;
        let (t, r) = (texture.as_ptr().addr(), request.as_ptr().addr());
        let mk = |texfamily, edge| Vw { texfamily, edge, seen: RefCell::new(Vec::new()) };
        for elf in [
            sv_core::sym!("ShaderInstanceViewReturnA"),
            sv_core::sym!("ShaderInstanceViewReturnB"),
            sv_core::sym!("ShaderInstanceViewReturnC"),
        ] {
            let stock = mk(false, 0);
            assert_eq!(unsafe { check_view(&stock, IMAGE, t, r, ret(elf)) }, Ok(ViewOwner::Stock));
            assert_eq!(stock.seen.borrow()[0], (t, view.as_ptr().addr(), 0x7777_0000));
            let tex = mk(true, 1);
            assert_eq!(unsafe { check_view(&tex, IMAGE, t, r, ret(elf)) }, Ok(ViewOwner::Texfamily));
            assert!(tex.seen.borrow().is_empty(), "texfamily backings never consult the TXD registry");
            let err = unsafe { check_view(&mk(false, 1), IMAGE, t, r, ret(elf)) }.unwrap_err();
            assert!(err.contains("native TXD token") && err.contains("type 6") && err.contains("0x81"), "{err}");
            let err = unsafe { check_view(&mk(false, -1), IMAGE, t, r, ret(elf)) }.unwrap_err();
            assert!(err.contains("stale"), "{err}");
        }
        assert_eq!(
            [sv_core::sym!("ShaderInstanceViewReturnA"), sv_core::sym!("ShaderInstanceViewReturnB"), sv_core::sym!("ShaderInstanceViewReturnC")],
            [0x0854_b06c, 0x0854_b0b9, 0x0854_b7ad]
        );
        // Unknown caller, null texture.
        assert!(unsafe { check_view(&mk(false, 0), IMAGE, t, r, ret(0x0140_4560)) }.is_err());
        assert!(unsafe { check_view(&mk(false, 0), IMAGE, 0, r, ret(0x0854_b06c)) }.is_err());
        // A texture without a default view keeps the stock arm.
        let bare = Box::new([0u8; 0x60]);
        assert_eq!(unsafe { check_view(&mk(false, 1), IMAGE, bare.as_ptr().addr(), r, ret(0x0854_b06c)) }, Ok(ViewOwner::Stock));
    }
}
