//! Engine defaults borrowed by the billboard initializer. AGC descriptor
//! numbers and GPU addresses never escape into the native recipe.

use anyhow::{Result, ensure};
use std::collections::BTreeSet;

#[path = "startup_default_slots.rs"]
pub mod slots;

pub const PE_SHIFT: usize = 0x10000;
pub const TRANSPARENT_BLACK: usize = 0x0e77_d1f8;
pub const TRANSPARENT_BLACK_VIEW: u32 = 0x0e3d_1cc4;
const C28_RECORDS: usize = 0x0bf2_afa0;
const C28_ACTIVE_BILLBOARDS: usize = 0x0bf2_af94;
pub const C28_COLD_WORDS: usize = 2 * 0x1400;
static C28_RETIRE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DefaultReadersRetireAnchor4"));

/// Single owner: `sv_frame::startup_archive_facts` (shared with post).
pub use sv_frame::startup_archive_facts::DefaultViewId;

/// The archive owns and locks these borrows. Prim owns the reader state and
/// consumes the published identity without exposing the texture catalog.
pub trait DefaultSampledViews {
    fn reader_state(&mut self) -> &mut DefaultReaderState;
    fn transparent_black(&self) -> Result<DefaultViewId>;
}

pub struct DefaultReaderState {
    image: usize,
    // CPU records can move when the title grows the bank. Use its ordinal,
    // never the initial storage address, to identify the three sampled lanes.
    billboard_records: BTreeSet<u32>,
    billboard_defaults: Option<DefaultViewId>,
}

impl DefaultReaderState {
    pub fn matches_image(&self, image: usize) -> bool {
        self.image == image
    }
    pub fn contains_record(&self, ordinal: u32) -> bool {
        self.billboard_records.contains(&ordinal)
    }
    pub fn billboard_defaults(&self) -> Option<DefaultViewId> {
        self.billboard_defaults
    }

    pub fn new(image: usize) -> Self {
        Self {
            image,
            billboard_records: BTreeSet::new(),
            billboard_defaults: None,
        }
    }
}

unsafe fn guest<T: Copy>(image: usize, elf: usize) -> T {
    unsafe { ((image + PE_SHIFT + elf) as *const T).read_unaligned() }
}

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REJECT: u32 = 2;

/// 0: replay stock; 1: native CPU recipe or unchanged empty refresh;
/// 2: invalid owner/input, or a separately gated, unported nonempty reader.
/// `site` is the original ELF VA. `record`/`ordinal` are live RCX/EAX only
/// at the row-180 per-record seeding edge.
/// # Safety
/// `image` must be a live title image; the original guest bank fields must be readable.
pub unsafe fn apply_default_reader(
    image: usize,
    site: u32,
    record: usize,
    ordinal: u32,
    with_views: impl FnOnce(
        &mut dyn FnMut(bool, Option<&mut dyn DefaultSampledViews>) -> Result<u32>,
    ) -> Result<u32>,
) -> u32 {
    let apply = || -> Result<u32> {
        ensure!(image != 0, "missing image");
        let stock = unsafe { guest::<usize>(image, TRANSPARENT_BLACK) };
        // r53-z1: the slot now holds this owner's stock-shaped object, not a stock backing.
        let stock = if slots::is_default_backing(image, TRANSPARENT_BLACK as u32, stock) {
            0
        } else {
            stock
        };
        with_views(&mut |has_archive, views| {
            if site as usize == *C28_RETIRE {
                if let Some(views) = views {
                    let state = views.reader_state();
                    if state.matches_image(image) {
                        ensure!(stock == 0, "mixed stock/native billboard retirement");
                        state.billboard_records.clear();
                        state.billboard_defaults = None;
                    }
                }
                return Ok(STOCK); // Keep the CPU record releases and free.
            }
            if !has_archive {
                ensure!(stock != 0, "default texture has no owner");
                return Ok(STOCK);
            }
            let Some(views) = views else {
                ensure!(stock != 0, "default tail has not published");
                return Ok(STOCK);
            };
            if !views.reader_state().matches_image(image) {
                ensure!(stock != 0, "foreign image has no stock default");
                return Ok(STOCK);
            }
            ensure!(stock == 0, "mixed stock/native transparent-black ownership");
            let id = views.transparent_black()?;
            let state = views.reader_state();
            let site = site as usize;
            if site == sv_core::sym!("DefaultReadersRecordAnchor1") {
                    let capacity = unsafe { guest::<u32>(image, C28_RECORDS) };
                    let count = unsafe { guest::<u32>(image, C28_RECORDS + 4) };
                    let base = unsafe { guest::<usize>(image, C28_RECORDS + 8) };
                    ensure!(
                        base != 0
                            && ordinal < capacity
                            && ordinal.checked_add(1) == Some(count)
                            && base.checked_add(ordinal as usize * 0x38) == Some(record),
                        "billboard record does not match the engine bank"
                    );
                    state.billboard_records.insert(ordinal);
            } else if site == sv_core::sym!("DefaultReadersArraysAnchor2") {
                state.billboard_defaults = Some(id);
            } else if site == sv_core::sym!("DefaultReadersRefreshAnchor3") {
                    ensure!(
                        state.billboard_defaults == Some(id),
                        "missing billboard cold fallback"
                    );
                    // 061ACF55 gates the only identified writer of the rotating
                    // legacy arrays. No live entries => no descriptor-index copy.
                    ensure!(
                        unsafe { guest::<u32>(image, C28_ACTIVE_BILLBOARDS) } == 0,
                        "nonempty billboard refresh is not lowered"
                    );
            } else if site == sv_core::sym!("DefaultReadersNonemptyAnchor5") || site == sv_core::sym!("DefaultReadersNonemptyAnchor6") || site == sv_core::sym!("DefaultReadersNonemptyAnchor7") {
                anyhow::bail!("nonempty billboard descriptor consumer is not lowered")
            } else {
                anyhow::bail!("unrecognized default reader")
            }
            Ok(NATIVE)
        })
    };
    match apply() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice default reader {site:08x}: {error:#}");
            REJECT
        }
    }
}
