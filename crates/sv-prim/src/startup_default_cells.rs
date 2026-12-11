//! r209: the engine's 21 sampled default textures, resolved from their engine cells.
//!
//! Stock `ConstructInitialAuxiliaryTargetViews` (`01BC4120`, ELF VA; PE RVA = VA + 0x10000)
//! builds each default with `call 01BC7E10` (name hash, 14-byte description, a3 0, view mode 2,
//! CPU seed cfg, usage 8) and stores the returned backing in its cell (e.g. `01BC44CC mov
//! [0E769EF8], rax`). Those calls reach the shared texture-family owner
//! ([`crate::startup_prim_texfamily`]) by their arguments: the backing is the stock-shaped CPU
//! object, its inline sampled view (`+0x28` -> `+0x60`) carries the registry token at `+0x18`, and
//! the native image was uploaded from the call's CPU seed. Nothing here creates or publishes a
//! texture: a module that needs a default resolves it by kind through the engine cell and the
//! registry. A cell whose record the registry does not own (stock ran, or not created yet)
//! resolves to `None`.
//!
//! The same file keeps the inverse of the stock heap-index arithmetic
//! (`([view+18h] - [0E7911F8]) >> 5`), used by native binders, and the stock default-tail
//! publications. r405: native descriptor words are real slots of the console T32 heap (the texture
//! alias pool the device stage publishes at `[0E7911F8]` / `[0E3840F8]`), so the inverse is O(1):
//! `slot = [0E7911F8] + 32 * index`, then the registry entry of that slot.

use crate::startup_prim_texfamily as tex;
use anyhow::{Result, ensure};
use ash::vk;
use std::sync::Arc;

const PE_SHIFT: usize = 0x10000;
/// `[0E7911F8]`: console T32 descriptor heap base (the texture alias pool base, published by the
/// native device stage like stock 0851A516).
pub const HEAP_BASE: usize = 0x0E79_11F8;
/// `[0E3840F8]`: console T32 descriptor heap count (u32, stock 0851A51D).
pub const HEAP_COUNT: usize = 0x0E38_40F8;
/// Stock object layout used by every reader.
pub const BACKING_INLINE_VIEW: usize = 0x28;
pub const VIEW_DESCRIPTOR: usize = 0x18;

/// The 21 engine defaults in stock construction order (`01BC4461..01BC4D90`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum DefaultKind {
    White2d,
    WhiteZeroAlpha2d,
    BlackOpaque2d,
    BlackOpaqueUint2d,
    TransparentBlack2d,
    GrayOpaque2d,
    ZeroScalar2d,
    OneScalar2d,
    White3d,
    BlackOpaque3d,
    TransparentBlack3d,
    MidRedGreenBlueOne2d,
    AllOnesScalar2d,
    BlackCube,
    BlackArray6,
    WhiteCube,
    WhiteArray6,
    WhiteCubeArray,
    BlackCubeArray,
    BlueArray2,
    WhiteSrgb1d,
}

/// All kinds in stock construction order; the position is the kind's index.
pub const DEFAULT_KINDS: [DefaultKind; 21] = {
    use DefaultKind::*;
    [
        White2d, WhiteZeroAlpha2d, BlackOpaque2d, BlackOpaqueUint2d, TransparentBlack2d,
        GrayOpaque2d, ZeroScalar2d, OneScalar2d, White3d, BlackOpaque3d, TransparentBlack3d,
        MidRedGreenBlueOne2d, AllOnesScalar2d, BlackCube, BlackArray6, WhiteCube, WhiteArray6,
        WhiteCubeArray, BlackCubeArray, BlueArray2, WhiteSrgb1d,
    ]
};

impl DefaultKind {
    /// Index in [`DEFAULT_KINDS`] (stock construction order).
    pub fn index(self) -> usize {
        DEFAULT_KINDS.iter().position(|&kind| kind == self).unwrap_or(0)
    }

    pub fn from_index(index: usize) -> Option<Self> {
        DEFAULT_KINDS.get(index).copied()
    }

    /// Engine cell (ELF VA) the stock store publishes the backing into.
    pub fn cell(self) -> usize {
        use DefaultKind::*;
        match self {
            White2d => sv_core::sym!("RetailImOptionalContextImage"),
            WhiteZeroAlpha2d => sv_core::sym!("RetailDefaultWhiteZeroAlpha2dSlot"),
            BlackOpaque2d => sv_core::sym!("RetailDefaultBlackOpaque2dSlot"),
            BlackOpaqueUint2d => sv_core::sym!("RetailDefaultBlackOpaqueUint2dSlot"),
            TransparentBlack2d => sv_core::sym!("RetailDefaultTransparentBlack2dSlot"),
            GrayOpaque2d => sv_core::sym!("RetailDefaultGrayOpaque2dSlot"),
            ZeroScalar2d => sv_core::sym!("RetailDefaultZeroScalar2dSlot"),
            OneScalar2d => sv_core::sym!("RetailDefaultOneScalar2dSlot"),
            White3d => sv_core::sym!("RetailDefaultWhite3dSlot"),
            BlackOpaque3d => sv_core::sym!("RetailDefaultBlackOpaque3dSlot"),
            TransparentBlack3d => sv_core::sym!("RetailDefaultTransparentBlack3dSlot"),
            MidRedGreenBlueOne2d => sv_core::sym!("RetailDefaultMidRedGreenBlueOne2dSlot"),
            AllOnesScalar2d => sv_core::sym!("RetailDefaultAllOnesScalar2dSlot"),
            BlackCube => sv_core::sym!("RetailDefaultBlackCubeSlot"),
            BlackArray6 => sv_core::sym!("RetailDefaultBlackArray6Slot"),
            WhiteCube => sv_core::sym!("RetailDefaultWhiteCubeSlot"),
            WhiteArray6 => sv_core::sym!("RetailDefaultWhiteArray6Slot"),
            WhiteCubeArray => sv_core::sym!("RetailDefaultWhiteCubeArraySlot"),
            BlackCubeArray => sv_core::sym!("RetailDefaultBlackCubeArraySlot"),
            BlueArray2 => sv_core::sym!("RetailDefaultBlueArray2Slot"),
            WhiteSrgb1d => sv_core::sym!("RetailDefaultWhiteSrgb1dSlot"),
        }
    }

    /// The kind whose engine cell is `cell` (ELF VA).
    pub fn from_cell(cell: usize) -> Option<Self> {
        DEFAULT_KINDS.iter().copied().find(|kind| kind.cell() == cell)
    }
}

/// A default's native sampled image, resolved through the texture-family registry.
#[derive(Clone)]
pub struct DefaultImage {
    pub kind: DefaultKind,
    /// The engine backing stored in the cell.
    pub backing: usize,
    /// Its inline sampled view record (`[backing+0x28]`).
    pub record: usize,
    pub view: vk::ImageView,
    pub format: vk::Format,
    pub range: vk::ImageSubresourceRange,
    /// Lease: keeps the image alive through GPU last use.
    pub image: Arc<tex::NativeImage>,
}

impl DefaultImage {
    pub fn sampled_view(&self) -> vk::ImageView {
        self.view
    }

    pub fn vk_image(&self) -> vk::Image {
        self.image.image
    }
}

unsafe fn guest<T: Copy>(image: usize, elf: usize) -> T {
    unsafe { ((image + PE_SHIFT + elf) as *const T).read_unaligned() }
}

/// Resolve `kind` for the title image `image`: cell -> backing -> inline view record ->
/// registry. `None` when the cell is empty or its record is not native.
pub fn resolve_default(image: usize, kind: DefaultKind) -> Option<DefaultImage> {
    if image == 0 {
        return None;
    }
    let backing: usize = unsafe { guest(image, kind.cell()) };
    resolve_default_backing(image, kind, backing)
}

/// [`resolve_default`] for a backing already read from `kind`'s cell.
pub fn resolve_default_backing(image: usize, kind: DefaultKind, backing: usize) -> Option<DefaultImage> {
    if backing == 0 || backing & 7 != 0 {
        return None;
    }
    tex::resolve_backing(image, backing)?;
    let record = unsafe { ((backing + BACKING_INLINE_VIEW) as *const usize).read_unaligned() };
    if record == 0 {
        return None;
    }
    let (role, view, format, native, range) = tex::resolve_view_with_format(image, record)?;
    (role == tex::Role::Sampled).then(|| DefaultImage { kind, backing, record, view, format, range, image: native })
}

/// The default kind whose cell currently holds `backing`.
pub fn kind_of_backing(image: usize, backing: usize) -> Option<DefaultKind> {
    if image == 0 || backing == 0 {
        return None;
    }
    DEFAULT_KINDS
        .iter()
        .copied()
        .find(|kind| unsafe { guest::<usize>(image, kind.cell()) } == backing)
}

/// The stock dword every heap-index reader computes from a view record (`014C42AE..42B9`).
pub fn stock_heap_index(descriptor: usize, heap_base: usize) -> u32 {
    (descriptor.wrapping_sub(heap_base) >> 5) as u32
}

/// Write the stock tail publications of `01BC4DA3..4E50` from the cells' records: the 1D
/// default's inline view pointer (qword) and six heap-index dwords computed with the stock
/// arithmetic. `pairs` is `(backing cell, consumer cell, is_view_pointer)` in stock order. A
/// consumer stays zero (unchanged) when its default record is not native.
///
/// # Safety
/// `image` is the live title image.
pub unsafe fn publish_tail_consumers(image: usize, pairs: &[(u32, u32, bool)]) -> Result<usize> {
    let heap_base: usize = unsafe { guest(image, HEAP_BASE) };
    let mut written = 0;
    for &(cell, consumer, pointer) in pairs {
        let Some(kind) = DefaultKind::from_cell(cell as usize) else { continue };
        let Some(default) = resolve_default(image, kind) else { continue };
        ensure!(
            default.record == default.backing + 0x60,
            "default cell {cell:#x} lost its inline view"
        );
        let target = image + PE_SHIFT + consumer as usize;
        if pointer {
            unsafe { (target as *mut u64).write_unaligned(default.record as u64) };
        } else {
            let descriptor: usize =
                unsafe { ((default.record + VIEW_DESCRIPTOR) as *const usize).read_unaligned() };
            ensure!(tex::is_token(descriptor), "default cell {cell:#x} view has no registry token");
            unsafe { (target as *mut u32).write_unaligned(stock_heap_index(descriptor, heap_base)) };
        }
        written += 1;
    }
    Ok(written)
}

/// What a stock heap-index dword names, for native binders (bind builders, constant-block owners).
#[derive(Clone)]
pub struct HeapIndexTarget {
    pub record: usize,
    pub backing: usize,
    pub token: usize,
    pub role: tex::Role,
    pub view: vk::ImageView,
    pub image: Arc<tex::NativeImage>,
    pub range: vk::ImageSubresourceRange,
    /// `Some(kind)` when the view belongs to an engine default cell.
    pub default_kind: Option<DefaultKind>,
}

/// Resolve the dword a stock reader computed as `([view+18h] - [0E7911F8]) >> 5` back to the
/// registry view it came from: `slot = [0E7911F8] + 32 * index` inside `[0E3840F8]` slots, then
/// the live registry entry of that slot (O(1)).
pub fn resolve_heap_index(image: usize, index: u32) -> Option<HeapIndexTarget> {
    resolve_descriptor_index(image, index, HEAP_BASE, 5)
}

/// Second heap form of the range-checked readers (`00DC746B`, `0148C140`): when the descriptor
/// address lies outside `[[0E7911F8], +[0E3840F8]*32]` they compute `(addr - [0E7911A0]) >> 4`.
pub const HEAP_BASE_16: usize = 0x0E79_11A0;

/// The descriptor address `[base_cell] + (index << shift)` a stock index names (shift 5: the T32
/// heap, bounded by `[0E3840F8]`; shift 4: the 16-byte buffer heap `[0E7911A0]`). `None` when the
/// heap is not published or the index is outside the T32 heap.
pub fn descriptor_address(heap_base: usize, heap_count: u32, index: u32, base_cell: usize, shift: u32) -> Option<usize> {
    match shift {
        5 if base_cell == HEAP_BASE => crate::startup_descriptor_heap::slot_of_index(index, heap_base, heap_count),
        4 | 5 => (heap_base != 0).then(|| heap_base.wrapping_add((index as usize) << shift)),
        _ => None,
    }
}

/// Inverse of `(addr - [base_cell]) >> shift` (shift 5 or 4): the address, then the live registry
/// entry of that slot. Native slots all lie in the T32 heap, so a shift-4 index (the range-checked
/// readers' buffer form) never names a native view.
pub fn resolve_descriptor_index(
    image: usize,
    index: u32,
    base_cell: usize,
    shift: u32,
) -> Option<HeapIndexTarget> {
    if image == 0 {
        return None;
    }
    let heap_base: usize = unsafe { guest(image, base_cell) };
    let heap_count: u32 = unsafe { guest(image, HEAP_COUNT) };
    let token = descriptor_address(heap_base, heap_count, index, base_cell, shift)?;
    let (image_base, record, backing, role, view, img, range) = tex::resolve_token(token)?;
    (image_base == image).then(|| HeapIndexTarget {
        record,
        backing,
        token,
        role,
        view,
        image: img,
        range,
        default_kind: kind_of_backing(image, backing),
    })
}

/// Rewrite released bindless elements once the submissions that may read them completed, with
/// the engine black defaults of each view type (2D `BlackOpaque2d`, CUBE `BlackCube`) when their
/// native views exist. Call with the completed timeline value of submissions that bind the set
/// (`startup_bindless_heap::note_submitted` records those).
pub fn bindless_retire_completed(image: usize, completed: u64) {
    use crate::startup_bindless_heap as bindless;
    if !bindless::is_active() {
        return;
    }
    let default_of = |kind, want| {
        let d = resolve_default(image, kind)?;
        (tex::view_type_of(image, d.record)? == want).then(|| (d.view, d.image.clone() as bindless::Lease))
    };
    bindless::set_defaults(
        default_of(DefaultKind::BlackOpaque2d, vk::ImageViewType::TYPE_2D),
        default_of(DefaultKind::BlackCube, vk::ImageViewType::CUBE),
    );
    bindless::retire_completed(completed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heap_index_inverse_is_the_stock_formula() {
        let base = 0x7000_0000usize;
        for index in [0u32, 1, 77, 131071] {
            let slot = descriptor_address(base, 131072, index, HEAP_BASE, 5).unwrap();
            assert_eq!(slot, base + 32 * index as usize);
            assert_eq!(stock_heap_index(slot, base), index);
        }
        assert_eq!(descriptor_address(base, 131072, 131072, HEAP_BASE, 5), None, "outside [0E3840F8]");
        assert_eq!(descriptor_address(0, 131072, 3, HEAP_BASE, 5), None, "heap not published");
        assert_eq!(descriptor_address(0x5000, 0, 3, HEAP_BASE_16, 4), Some(0x5030));
        assert_eq!(descriptor_address(base, 8, 3, HEAP_BASE, 6), None);
    }

    #[test]
    fn stock_index_matches_014c42ae() {
        // mov rdx,[rax+18h]; sub rdx,rcx; shr rdx,5; mov [rbx+0Ch],edx
        assert_eq!(stock_heap_index(0x1000, 0), 0x80);
        assert_eq!(stock_heap_index(0x10_0000_0020, 0x10_0000_0000), 1);
        assert_eq!(
            stock_heap_index(0xfc_0147_d4b0, 0),
            (0xfc_0147_d4b0usize >> 5) as u32
        );
    }

    /// Kind -> engine cell, against independent ELF literals: the rip-relative target of each
    /// stock store after `call 01BC7E10` in 01BC4120 (store address + 7 + disp32).
    #[test]
    fn kinds_map_to_the_stock_store_cells() {
        use DefaultKind::*;
        let stores: [(DefaultKind, u32, i32, usize); 21] = [
            (White2d, 0x01BC4487, 0x0cba5a5a, 0x0E769EE8),
            (WhiteZeroAlpha2d, 0x01BC44CC, 0x0cba5a25, 0x0E769EF8),
            (BlackOpaque2d, 0x01BC4511, 0x0cba59d8, 0x0E769EF0),
            (BlackOpaqueUint2d, 0x01BC4553, 0x0c80d6e6, 0x0E3D1C40),
            (TransparentBlack2d, 0x01BC459C, 0x0cbb8c55, 0x0E77D1F8),
            (GrayOpaque2d, 0x01BC45E2, 0x0c80d66f, 0x0E3D1C58),
            (ZeroScalar2d, 0x01BC462B, 0x0c80d5fe, 0x0E3D1C30),
            (OneScalar2d, 0x01BC4671, 0x0c80d5c0, 0x0E3D1C38),
            (White3d, 0x01BC46BA, 0x0c97b60f, 0x0E53FCD0),
            (BlackOpaque3d, 0x01BC46FA, 0x0c80d547, 0x0E3D1C48),
            (TransparentBlack3d, 0x01BC4742, 0x0c80d507, 0x0E3D1C50),
            (MidRedGreenBlueOne2d, 0x01BC4786, 0x0c97ba53, 0x0E5401E0),
            (AllOnesScalar2d, 0x01BC47AC, 0x0c80d4f5, 0x0E3D1CA8),
            (BlackCube, 0x01BC4A93, 0x0c80d1c6, 0x0E3D1C60),
            (BlackArray6, 0x01BC4B0F, 0x0c80d152, 0x0E3D1C68),
            (WhiteCube, 0x01BC4B5A, 0x0c80d10f, 0x0E3D1C70),
            (WhiteArray6, 0x01BC4BE0, 0x0c80d091, 0x0E3D1C78),
            (WhiteCubeArray, 0x01BC4C4A, 0x0c80d02f, 0x0E3D1C80),
            (BlackCubeArray, 0x01BC4CB5, 0x0c80cfcc, 0x0E3D1C88),
            (BlueArray2, 0x01BC4D0A, 0x0c80cf7f, 0x0E3D1C90),
            (WhiteSrgb1d, 0x01BC4D95, 0x0c80cf14, 0x0E3D1CB0),
        ];
        for (index, (kind, store, disp, cell)) in stores.into_iter().enumerate() {
            assert_eq!((store as usize + 7).wrapping_add_signed(disp as isize), cell, "{kind:?}");
            assert_eq!(kind.cell(), cell, "{kind:?}");
            assert_eq!(DEFAULT_KINDS[index], kind);
            assert_eq!(kind.index(), index);
            assert_eq!(DefaultKind::from_index(index), Some(kind));
            assert_eq!(DefaultKind::from_cell(cell), Some(kind));
        }
        assert_eq!(DefaultKind::from_index(21), None);
        assert_eq!(DefaultKind::from_cell(0x0E3D1C98), None, "auxiliary colour backing is not a default");
    }

    /// Registry lookup through a fake title image whose only readable cell is `kind`'s: an empty
    /// cell and a backing the registry does not own both resolve to `None` (stock ran, or not
    /// created yet); nothing is fabricated.
    #[test]
    fn unowned_cells_resolve_to_none() {
        let kind = DefaultKind::TransparentBlack2d;
        let mut storage = [0usize; 1];
        let cell = storage.as_mut_ptr();
        let image = (cell as usize).wrapping_sub(PE_SHIFT + kind.cell());
        assert!(resolve_default(image, kind).is_none(), "empty cell");
        let backing = [0u64; 32];
        unsafe { cell.write(backing.as_ptr() as usize) };
        assert!(resolve_default_backing(image, kind, backing.as_ptr() as usize).is_none(), "stock (non-registry) record");
        assert!(resolve_default(image, kind).is_none(), "stock (non-registry) record");
        assert!(resolve_default(0, kind).is_none());
        assert_eq!(kind_of_backing(image, 0), None);
    }
}
