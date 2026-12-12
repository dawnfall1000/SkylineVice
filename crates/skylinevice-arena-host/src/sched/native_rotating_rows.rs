//! Native owner of the rotating-frame-constant-row binding family (r422).
//!
//! Every render pass binds its per-frame constant rows `qword_BF049B0[2*row + [0BF04DA8]]`
//! through three wrappers and three leaf primitives that all act on the renderer context
//! `[fs:0]-0x28` (null natively). r420 owned `BindRegularFrameRotatingConstants` 01140C00; this
//! module holds the shared leaf semantics it now uses too, and the native replays of the wrappers.
//! Entry cuts (`attach_ps5_rotating_rows_cut.py`) send every caller here.
//!
//! # Leaves (stock stores, in stock order, and the native action)
//!
//! | leaf | title-visible stores | context work (skipped) | native |
//! |---|---|---|---|
//! | `SelectRetailFrameRotatingRootBindings` 01209740 `(ctx)` | per phase bit 0x10 / 0x200 / 0x400 of `masks[tid+sel]` that is set: clear it (byte `and`, stock order 4, 9, 10) | when `ctx`: root slot bind (`ctx+0x40+8*s`, `ctx+0x20`, `ReplaceLegacyTextureSlotRefAndRelease`, `ctx+0x6200+2*s`) and, phase 9 only, the lazy `word_C042D1C` semantic cache (inside the ctx branch) | [`select_roots`]: bits cleared as stock; the root lanes of this frame are re-marked dirty |
//! | `BindRetailRotatingFrameConstantRowsSmall` 012094F0 `(ctx, row)` | none (the descriptor copies go into `row+16..`, from context slot objects) | `ctx+0x6200`/`+0x7080` pending words, `EmitDcbCondExecJumpPatch(ctx+0x12610)` | [`bind_rows_small`]: no descriptor bytes; the frame constant lanes are re-marked. Stock reads `[row+8]` unconditionally: a null row (or null record) faults, so it is a named refusal |
//! | `UploadRetailRotatingFrameConstantRows` 01207AB0 `(ctx, row, shell)` | null row: `masks[tid+sel] &= ~8` when bit 3 was set. row + no shell, bit 3 set: ring cursor CAS on `RetailModeTwoGeometryClassCapacityAndCursor`, memcpy of the pool row into the ring `qword_E639E38`, ring address into the row entry of `RetailEarlyImSemanticThirdId` | null row: pool row into the ctx slot of the Third semantic. shell: `SelectRotatingRootChildByLiveSerial` + memcpy into the shell child, `RecordResourceAccessBookkeeping(ctx)`, child descriptor into the row | [`upload_rows`]: the bit-3 clear as stock; ring/shell copy and row descriptor words not done (the console upload ring and the shell children are not native data); the lane of the Third-semantic frame binding (pool `0C032C40 + 0x7FC*(tid+sel)`, published by `skylinevice_publish_frame_constants`) is re-marked |
//!
//! Callers never read `rax` after any of the three leaves (ELF scan in the installer test), so
//! the cut returns 0.
//!
//! # Wrappers `(a1 = ctx, esi = row index)`
//!
//! | step (stock order) | 01208090 | 0120ACB0 | 0249F9E0 | native |
//! |---|---|---|---|---|
//! | `byte_BF04DB0[i] & 1`: row bound this frame | skip to tail | same | same | as stock |
//! | row `= qword_BF049B0[2i + dword_BF04DA8]`; null: no bind | yes | yes | yes | as stock |
//! | `ctx+0x1218C = 0`, `qword_9ED2AE0[i]()`, `ctx+0x1218C = 1` | yes | yes | yes | context bytes skipped; callback see [`Callback`] |
//! | callback true, `[BF04D98]` bit i set: `word_BF04D90` ctx slot clear, Select, Small, Upload(ctx,row,0), bank-0 clears 3/4/9/10 | inline | `sub_120A6B0` | `sub_120A6B0` | leaves as above; 01208090 bank-0 clears in Rust, the others call `sub_120A6B0` from the thunk (after the tail, see below) |
//! | callback true, bit clear: Select, Small | yes | yes | yes | leaves |
//! | `byte_BF04DB0[i] = 1` | yes | yes | yes | as stock |
//! | `dword_E3D1BE0[k] = 0`, `byte_E63A7E0[k] = 0` | k = tid+sel | same | `[k+6]` / `[k+12]` | as stock |
//! | phase clears 3/4/9/10 of `masks[tid+sel]` | bank 0 inline | `sub_120A6B0` | bank `+0x14` inline | as stock (0120ACB0: thunk calls `sub_120A6B0`) |
//! | `ctx+0x1E7F8/0x1E398+8c = [rec]`, `ctx+0x1E818/0x1E3B8+8c = row+16`, `ctx+0x20 \|= 0x1011<<c` | yes | yes | yes | skipped (context) |
//! | return `0x1011 << c`, `c = [row+8] & 3` (row re-read; a null row faults) | yes | yes | yes | same value; null row: named refusal |
//!
//! Order note: on the 0249F9E0 full path stock calls `sub_120A6B0` (bank 0) before the
//! `byte_BF04DB0`/`E3D1BE0`/`E63A7E0`/bank-`+0x14` stores; the thunk calls it after them. The two
//! sets of cells are disjoint and nothing runs in between on this thread.
//!
//! `sub_1209E40` 01209E40 is also entry-cut. Its interface vtable selects the graphics
//! (0A3DC5E8) or compute (0A3DC2C8) tail bank without reading the absent context at
//! `[[a1+8]+0x12192]`. The full path's bank-0 phase clears are replayed before the bound
//! byte, then the selected bank's tail stores, preserving stock order. Neither callback
//! site nor any context write in the original body executes.

use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::startup_post_default_roots::PostDefaultRoot;
use crate::startup_worker_context::WORKER_CONTEXT;

pub const PE_BIAS: usize = 0x10000;

const ROWS_VA: usize = 0x0BF0_49B0; // qword_BF049B0 (2 rows per index)
const TOGGLE_VA: usize = 0x0BF0_4DA8; // dword_BF04DA8
const BOUND_VA: usize = 0x0BF0_4DB0; // byte_BF04DB0[i]
const BITSET_PTR_VA: usize = 0x0BF0_4D98; // pointer to the 62-bit row bitset
const SLOT_WORD_VA: usize = 0x0BF0_4D90; // word_BF04D90
const CALLBACKS_VA: usize = 0x09ED_2AE0; // qword_9ED2AE0[62] (relocated function pointers)
const MASKS_VA: usize = 0x0C03_6A00; // RetailFrameDirtyPhaseMasks
const PHASE_DWORDS_VA: usize = 0x0E3D_1BE0; // dword_E3D1BE0
const PHASE_BYTES_VA: usize = 0x0E63_A7E0; // dword_E63A7E0 (byte cells)
const POOL_VA: usize = 0x0C03_2C40; // g_ambientCameraConstantPool = RetailFrameEarlySemanticConstants
const THIRD_SEMANTIC_VA: usize = 0x0C03_6A96; // RetailEarlyImSemanticThirdId
const THIRD_FINISH_WEAK_VA: usize = 0x0A3E_9CC0; // ThirdFinishWeakCell
const POST_CAMERA_FIRST_WEAK_VA: usize = 0x0A3E_9CD0; // RetailPostCameraFirstWeakCell
const POST_CAMERA_SECOND_WEAK_VA: usize = 0x0A3E_9CD8; // RetailPostCameraSecondWeakCell
/// `ReturnRetailOrderedUiRingSentinelMethod` (`xor eax,eax; ret`): row 50's callback, the only
/// one whose static call closure never reaches the renderer context.
const PURE_FALSE_CALLBACK_VA: usize = 0x0001_1550;

/// Row bytes of one pool entry (01207B84 memcpy length).
pub const POOL_STRIDE: usize = 0x7FC;

// TLS (`[fs:0] - N`).
const TLS_THREAD_INDEX: usize = 0x144;
const TLS_FRAME_SELECT: usize = 0x3F8;

/// Root phases of `SelectRetailFrameRotatingRootBindings` in stock test order.
pub const ROOT_PHASES: [(u32, PostDefaultRoot); 3] =
    [(1 << 4, PostDefaultRoot::First), (1 << 9, PostDefaultRoot::Third), (1 << 10, PostDefaultRoot::Second)];
/// Phase bit of the rotating upload (01207AB0, `sub_120A6B0`).
pub const UPLOAD_PHASE: u32 = 1 << 3;
/// The four bits the wrapper tails and `sub_120A6B0` clear, in stock order.
pub const TAIL_PHASES: [u32; 4] = [1 << 3, 1 << 4, 1 << 9, 1 << 10];

/// Addresses of every title cell the family touches (image + VA + bias, or synthetic).
#[derive(Clone, Copy, Debug)]
pub struct RowCells {
    pub rows: usize,
    pub toggle: usize,
    pub bound: usize,
    pub bitset_ptr: usize,
    pub slot_word: usize,
    pub callbacks: usize,
    pub masks: usize,
    pub phase_dwords: usize,
    pub phase_bytes: usize,
    pub pool: usize,
    pub third_semantic: usize,
    pub weak_third_finish: usize,
    pub weak_post_camera: [usize; 2],
    pub pure_false_callback: usize,
}

impl RowCells {
    pub fn from_image(image: usize) -> Self {
        let at = |va: usize| image + va + PE_BIAS;
        Self {
            rows: at(ROWS_VA),
            toggle: at(TOGGLE_VA),
            bound: at(BOUND_VA),
            bitset_ptr: at(BITSET_PTR_VA),
            slot_word: at(SLOT_WORD_VA),
            callbacks: at(CALLBACKS_VA),
            masks: at(MASKS_VA),
            phase_dwords: at(PHASE_DWORDS_VA),
            phase_bytes: at(PHASE_BYTES_VA),
            pool: at(POOL_VA),
            third_semantic: at(THIRD_SEMANTIC_VA),
            weak_third_finish: at(THIRD_FINISH_WEAK_VA),
            weak_post_camera: [at(POST_CAMERA_FIRST_WEAK_VA), at(POST_CAMERA_SECOND_WEAK_VA)],
            pure_false_callback: at(PURE_FALSE_CALLBACK_VA),
        }
    }
}

pub(crate) unsafe fn rd<T: Copy>(addr: usize) -> T {
    unsafe { (addr as *const T).read_unaligned() }
}

pub(crate) unsafe fn wr<T: Copy>(addr: usize, value: T) {
    unsafe { (addr as *mut T).write_unaligned(value) }
}

fn note(key: &str, line: impl FnOnce() -> String) {
    crate::native_mainview::job::log_once(format!("rotating-rows:{key}"), line);
}

/// `tid + sel` (`[fs:0]-0x144` + `[fs:0]-0x3F8`, both bytes, as stock `movzx; add`).
///
/// # Safety
/// `tls`, when set, is this thread's guest TLS base.
pub unsafe fn frame_index(tls: Option<usize>) -> Option<u32> {
    tls.map(|tls| unsafe { u32::from(rd::<u8>(tls - TLS_THREAD_INDEX)) + u32::from(rd::<u8>(tls - TLS_FRAME_SELECT)) })
}

/// Clears `bit` of the mask word at `word` with a byte `and` as stock, if set; returns whether it was.
unsafe fn clear_phase(word: usize, bit: u32) -> bool {
    let byte = word + (bit.trailing_zeros() / 8) as usize;
    let mask = (bit >> (8 * (byte - word))) as u8;
    unsafe {
        let value: u8 = rd(byte);
        wr(byte, value & !mask);
        value & mask != 0
    }
}

/// Unconditional byte `and` of the tail clears (stock does not test).
pub(crate) unsafe fn clear_tail(word: usize) {
    for bit in TAIL_PHASES {
        unsafe { clear_phase(word, bit) };
    }
}

fn weak_notes(cells: &RowCells, who: &str) {
    let set = |cell: usize| unsafe { rd::<usize>(cell) } != 0;
    if set(cells.weak_third_finish) || cells.weak_post_camera.iter().any(|c| set(*c)) {
        note(&format!("weak:{who}"), || format!("{who}: a profiling weak hook cell (0A3E9CC0/0A3E9CD0/0A3E9CD8) is set; stock `call` not made natively"));
    }
}

// ------------------------------------------------------------------ leaves

/// Named refusals: the stock continuation would fault on the same title data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    /// 012094F0 / wrapper epilogue: `[row+8]` of a null row.
    NullRow,
    /// 012094F0 / 01207AB0: the record bytes of a row whose tagged record pointer is null.
    NullRecord,
    /// `call qword_9ED2AE0[i]` of a null entry.
    NullCallback,
    /// No interface object / unproved bank: native binding would target the wrong bank.
    NullInterface,
    UnknownInterface { vtable: usize },
}

/// `SelectRetailFrameRotatingRootBindings` 01209740: for each root phase that is set in
/// `masks[tid+sel]`, (context bind,) clear the bit. Returns the bits found set.
///
/// # Safety
/// `masks` addresses `RetailFrameDirtyPhaseMasks`; `index` is this thread's `tid + sel`.
pub unsafe fn select_roots(masks: usize, index: Option<u32>) -> u32 {
    let Some(index) = index else { return 0 };
    let word = masks + 4 * index as usize;
    let mut found = 0;
    for (bit, _) in ROOT_PHASES {
        if unsafe { clear_phase(word, bit) } {
            found |= bit;
        }
    }
    found
}

/// Layout of a row's tagged record (`[row+8] & ~3`), as 012094F0 reads it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RowLayout {
    pub record: usize,
    pub class: u8,
    /// `rec[10] + rec[11]` (slot copies), `rec[12] + rec[13]` (second table), `rec[15]` (pending table).
    pub counts: [u32; 3],
}

/// Reads `[row+8]` and the record counts (`BindRetailRotatingFrameConstantRowsSmall` 012094F0
/// reads them before any context access).
///
/// # Safety
/// `row`, when non-null, addresses a stock row object whose record is mapped.
pub unsafe fn row_layout(row: usize) -> Result<RowLayout, Refusal> {
    if row == 0 {
        return Err(Refusal::NullRow);
    }
    let tagged: usize = unsafe { rd(row + 8) };
    let record = tagged & !3;
    if record == 0 {
        return Err(Refusal::NullRecord);
    }
    let b = |o: usize| u32::from(unsafe { rd::<u8>(record + o) });
    Ok(RowLayout { record, class: (tagged & 3) as u8, counts: [b(10) + b(11), b(12) + b(13), b(15)] })
}

/// `BindRetailRotatingFrameConstantRowsSmall` 012094F0: no title-visible store; natively no
/// descriptor bytes are written into the row.
///
/// # Safety
/// As [`row_layout`].
pub unsafe fn bind_rows_small(row: usize) -> Result<RowLayout, Refusal> {
    unsafe { row_layout(row) }
}

/// Which stock path of 01207AB0 ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UploadPath {
    /// Null row: bit 3 was set (stock binds the pool row into the Third slot, then clears it).
    NullRowBound,
    /// Null row, bit 3 clear: nothing.
    NullRowClean,
    /// Row + shell: pool row copied into the shell child (every call).
    Shell,
    /// Row, no shell, bit 3 set: pool row copied into the console upload ring.
    Ring,
    /// Row, no shell, bit 3 clear: nothing.
    RingClean,
    /// No guest TLS: the mask word is unknown.
    NoFrameIndex,
}

impl UploadPath {
    /// The pool row of this frame was (stock) uploaded: its native binding lane is re-marked.
    pub fn uploads(self) -> bool {
        matches!(self, Self::NullRowBound | Self::Shell | Self::Ring)
    }
}

/// `UploadRetailRotatingFrameConstantRows` 01207AB0.
///
/// # Safety
/// As [`select_roots`] and [`row_layout`].
pub unsafe fn upload_rows(masks: usize, row: usize, shell: usize, index: Option<u32>) -> Result<UploadPath, Refusal> {
    let Some(index) = index else { return Ok(UploadPath::NoFrameIndex) };
    let word = masks + 4 * index as usize;
    let dirty = unsafe { rd::<u8>(word) } & UPLOAD_PHASE as u8 != 0;
    if row == 0 {
        if !dirty {
            return Ok(UploadPath::NullRowClean);
        }
        unsafe { clear_phase(word, UPLOAD_PHASE) };
        return Ok(UploadPath::NullRowBound);
    }
    if shell != 0 {
        unsafe { row_layout(row) }?;
        return Ok(UploadPath::Shell);
    }
    if !dirty {
        return Ok(UploadPath::RingClean);
    }
    unsafe { row_layout(row) }?;
    Ok(UploadPath::Ring)
}

// ------------------------------------------------------------------ native frame constants

/// What one family call asks of the native frame constants.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LaneRequest {
    /// Root phases `select_roots` found set.
    pub root_phases: u32,
    /// The small row bind ran.
    pub small: bool,
    /// The pool row of this frame was uploaded.
    pub upload: bool,
    pub frame_index: Option<u32>,
}

impl LaneRequest {
    fn is_empty(&self) -> bool {
        self.root_phases == 0 && !self.small && !self.upload
    }
}

/// How the stock upload's data maps onto the native frame constant bindings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UploadMatch {
    /// No upload.
    NotRun,
    /// The pool row is the binding of `RetailEarlyImSemanticThirdId`; lane re-marked dirty.
    Bound { semantic: u16 },
    /// No native binding for the semantic.
    Missing { semantic: u16 },
    /// The binding exists but covers another range than `pool + 0x7FC*(tid+sel)`.
    Mismatch { semantic: u16, bound: Range<usize>, wanted: Range<usize> },
    /// No guest TLS: the pool row is unknown.
    NoFrameIndex,
}

/// Lanes a family call re-marks on the native frame constants.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LaneUpdate {
    pub lanes: u64,
    /// Root phase bits with no native root semantic (should not happen: logged).
    pub unbound_roots: u32,
    pub upload: UploadMatch,
}

/// Pure decision: `roots` are the native rotating-root semantics published by
/// `skylinevice_bind_startup_frame_roots`, `bindings` the frame constant ranges published by
/// `skylinevice_publish_frame_constants` (semantic value, title byte range).
pub fn native_lanes(req: &LaneRequest, roots: &[(PostDefaultRoot, u16)], bindings: &[(u16, Range<usize>)], third_semantic: u16, pool: usize) -> LaneUpdate {
    let lane = |semantic: u16| 1u64 << (semantic & 3);
    let mut lanes = 0;
    let mut unbound_roots = 0;
    // 01209740: one root bind per set phase.
    for (bit, root) in ROOT_PHASES {
        if req.root_phases & bit == 0 {
            continue;
        }
        match roots.iter().find(|(r, _)| *r == root) {
            Some((_, semantic)) => lanes |= lane(*semantic),
            None => unbound_roots |= bit,
        }
    }
    // 012094F0: the row's constant slots, as `skylinevice_publish_frame_constants` marks them.
    if req.small {
        for (semantic, _) in bindings {
            lanes |= lane(*semantic);
        }
    }
    // 01207AB0: the pool row of this frame index.
    let upload = if !req.upload {
        UploadMatch::NotRun
    } else if let Some(index) = req.frame_index {
        let start = pool + POOL_STRIDE * index as usize;
        let wanted = start..start + POOL_STRIDE;
        match bindings.iter().find(|(s, _)| *s == third_semantic) {
            None => UploadMatch::Missing { semantic: third_semantic },
            Some((_, bound)) if *bound != wanted => UploadMatch::Mismatch { semantic: third_semantic, bound: bound.clone(), wanted },
            Some(_) => {
                lanes |= lane(third_semantic);
                UploadMatch::Bound { semantic: third_semantic }
            }
        }
    } else {
        UploadMatch::NoFrameIndex
    };
    LaneUpdate { lanes, unbound_roots, upload }
}

/// Applies [`native_lanes`] to this worker's live frame (roots and constants of this frame's
/// `RunInitialFrameSetup`; nothing is re-published). Returns the update, or `None` when the
/// worker has no native frame constants.
pub fn mark_native_frame(req: &LaneRequest, cells_pool: usize, third_cell: usize, who: &str) -> Option<LaneUpdate> {
    if req.is_empty() {
        return None;
    }
    let third: u16 = unsafe { rd(third_cell) };
    let applied = WORKER_CONTEXT.with_borrow_mut(|context| {
        let frame = context.first_frame.as_mut()?;
        let generation = frame.commands.active().map(|active| active.key());
        let roots: Vec<(PostDefaultRoot, u16)> = match frame.roots.as_mut() {
            Some(roots) if Some(roots.generation) == generation => {
                for (bit, root) in ROOT_PHASES {
                    if req.root_phases & bit != 0 {
                        roots.owner.reselect(root);
                    }
                }
                roots.semantics.iter().map(|(r, s)| (*r, s.value())).collect()
            }
            Some(_) => {
                note(&format!("roots-generation:{who}"), || format!("{who}: native rotating roots belong to another recording; root lanes not marked"));
                Vec::new()
            }
            None => Vec::new(),
        };
        let constants = frame.constants.as_mut()?;
        let bindings: Vec<(u16, Range<usize>)> = constants.bindings.iter().map(|(s, r)| (s.value(), r.clone())).collect();
        let update = native_lanes(req, &roots, &bindings, third, cells_pool);
        constants.dirty_lanes |= update.lanes;
        Some(update)
    });
    match &applied {
        None => note(&format!("no-frame:{who}"), || {
            format!("{who}: no native frame constants on this worker (RunInitialFrameSetup bridges did not run); CPU stores only")
        }),
        Some(update) => {
            if update.unbound_roots != 0 {
                note(&format!("unbound-roots:{who}"), || format!("{who}: root phases {:#x} set with no native root of this frame", update.unbound_roots));
            }
            match &update.upload {
                UploadMatch::NotRun | UploadMatch::Bound { .. } => {}
                other => note(&format!("upload:{who}"), || format!("{who}: rotating upload not mapped to a native binding: {other:?}")),
            }
        }
    }
    applied
}

// ------------------------------------------------------------------ wrappers

/// The four wrapper entries this module owns.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Wrapper {
    /// `sub_1209E40`: interface-selected bank, both tails replayed here.
    Rows1209E40 { compute: bool },
    /// `BindRetailRotatingFrameConstantRows_1208090` 01208090 (graphics bank, inline tail).
    Rows1208090,
    /// `sub_120ACB0` 0120ACB0 (graphics bank, tail `sub_120A6B0`).
    Rows120ACB0,
    /// `sub_249F9E0` 0249F9E0 (compute bank: masks `+0x14`, `E3D1BE0[k+6]`, `E63A7E0[k+12]`).
    Rows249F9E0,
}

impl Wrapper {
    pub fn name(self) -> &'static str {
        match self {
            Self::Rows1209E40 { .. } => "sub_1209E40 01209E40",
            Self::Rows1208090 => "BindRetailRotatingFrameConstantRows 01208090",
            Self::Rows120ACB0 => "sub_120ACB0 0120ACB0",
            Self::Rows249F9E0 => "sub_249F9E0 0249F9E0",
        }
    }
    /// Byte offsets of the tail cells (masks, `E3D1BE0`, `E63A7E0`) from the bank-0 cell of `k`.
    fn tail_bank(self) -> (usize, usize, usize) {
        match self {
            Self::Rows249F9E0 | Self::Rows1209E40 { compute: true } => (0x14, 0x18, 0xC),
            _ => (0, 0, 0),
        }
    }
}

/// Resolve the diagnosed interface identity, never dereferencing its removed context (+8).
///
/// # Safety
/// `interface` is the title interface object; only its first qword must be readable.
pub unsafe fn interface_wrapper(image: usize, interface: usize) -> Result<Wrapper, Refusal> {
    if interface == 0 {
        return Err(Refusal::NullInterface);
    }
    let vtable: usize = unsafe { rd(interface) };
    use sv_prim::bind_tables::{Route, entries::wrapper_route};

    let route = vtable.checked_sub(image + PE_BIAS).and_then(|va| u32::try_from(va).ok()).and_then(wrapper_route);
    match route {
        Some(Route::GraphicsOnly) => Ok(Wrapper::Rows1209E40 { compute: false }),
        Some(Route::ComputeOnly) => Ok(Wrapper::Rows1209E40 { compute: true }),
        _ => Err(Refusal::UnknownInterface { vtable }),
    }
}

/// What the thunk does after the export returns.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u64)]
pub enum Code {
    /// `ret` with `[out]` in rax.
    Return = 0,
    /// `call sub_120A6B0`, then `ret` with `[out]`.
    PhaseClear = 1,
    /// Named refusal (already logged): `ud2`.
    Refuse = 2,
}

/// The per-row callback `qword_9ED2AE0[i]`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Callback {
    /// Row already bound this frame, or null row: not called by stock either.
    NotReached,
    /// `ReturnRetailOrderedUiRingSentinelMethod` (`xor eax,eax; ret`): result 0, no stores.
    PureFalse,
    /// A native owner published this row before the remaining stock stores.
    Native,
    /// Every other callback reaches the renderer context (static call closure): not run; the
    /// native bind proceeds as if it returned true.
    Skipped { address: usize },
}

/// Result of a wrapper replay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WrapperReplay {
    pub code: Code,
    /// Stock return value `0x1011 << class` (0 on refusal).
    pub rax: u64,
    pub row: usize,
    pub callback: Callback,
    /// `[BF04D98]` bit i when the callback path ran.
    pub full: Option<bool>,
    pub upload: Option<UploadPath>,
    /// `word_BF04D90` when the full path's context slot clear was skipped.
    pub slot_word: Option<u16>,
    pub lanes: LaneRequest,
    pub refusal: Option<Refusal>,
}

impl WrapperReplay {
    fn refuse(self, refusal: Refusal) -> Self {
        Self { code: Code::Refuse, rax: 0, refusal: Some(refusal), ..self }
    }
}

/// CPU replay of a wrapper: every title-visible store in stock order, the leaves through the
/// shared functions; `sub_120A6B0` is left to the thunk ([`Code::PhaseClear`]).
///
/// # Safety
/// `cells` address mapped title memory; `index` is this thread's `tid + sel`; non-null rows,
/// their records and the bitset pointer address mapped title memory.
pub unsafe fn replay_wrapper(wrapper: Wrapper, cells: &RowCells, row_index: u32, index: Option<u32>) -> WrapperReplay {
    unsafe { replay_with_binding(wrapper, cells, row_index, index, |_| Ok::<_, std::convert::Infallible>(false)) }
        .unwrap()
}

/// Invoke an existing native binding owner at the original 0120AD30 call,
/// before the row can be marked bound. A failed publication stops the replay.
///
/// # Safety
/// Same title-memory and thread requirements as [`replay_wrapper`].
pub(crate) unsafe fn replay_with_binding<E>(
    wrapper: Wrapper,
    cells: &RowCells,
    row_index: u32,
    index: Option<u32>,
    on_bind: impl FnOnce(usize) -> Result<bool, E>,
) -> Result<WrapperReplay, E> {
    let i = row_index as usize;
    let mut out = WrapperReplay {
        code: if wrapper == Wrapper::Rows120ACB0 { Code::PhaseClear } else { Code::Return },
        rax: 0,
        row: 0,
        callback: Callback::NotReached,
        full: None,
        upload: None,
        slot_word: None,
        lanes: LaneRequest { frame_index: index, ..LaneRequest::default() },
        refusal: None,
    };
    let row_cell = |toggle: u32| cells.rows + 16 * i + 8 * toggle as usize;
    unsafe {
        if rd::<u8>(cells.bound + i) & 1 == 0 {
            let row: usize = rd(row_cell(rd(cells.toggle)));
            out.row = row;
            if row != 0 {
                weak_notes(cells, wrapper.name());
                let callback: usize = rd(cells.callbacks + 8 * i);
                let bind = if callback == 0 {
                    return Ok(out.refuse(Refusal::NullCallback));
                } else if callback == cells.pure_false_callback {
                    out.callback = Callback::PureFalse;
                    false
                } else {
                    out.callback = if on_bind(callback)? {
                        Callback::Native
                    } else {
                        Callback::Skipped { address: callback }
                    };
                    true
                };
                if bind {
                    let bitset: usize = rd(cells.bitset_ptr);
                    let full = if bitset == 0 {
                        note("null-bitset", || "rotating rows: bitset pointer [0BF04D98] is null (stock dereferences it); small path".into());
                        false
                    } else {
                        rd::<u32>(bitset + 4 * (i >> 5)) >> (row_index & 31) & 1 != 0
                    };
                    out.full = Some(full);
                    if full {
                        out.slot_word = Some(rd::<u16>(cells.slot_word)).filter(|w| *w != 0);
                    }
                    out.lanes.root_phases = select_roots(cells.masks, index);
                    if let Err(refusal) = bind_rows_small(row) {
                        return Ok(out.refuse(refusal));
                    }
                    out.lanes.small = true;
                    if full {
                        match upload_rows(cells.masks, row, 0, index) {
                            Ok(path) => {
                                out.upload = Some(path);
                                out.lanes.upload = path.uploads();
                            }
                            Err(refusal) => return Ok(out.refuse(refusal)),
                        }
                        match wrapper {
                            Wrapper::Rows1208090 | Wrapper::Rows1209E40 { .. } => {
                                if let Some(k) = index {
                                    clear_tail(cells.masks + 4 * k as usize);
                                }
                            }
                            _ => out.code = Code::PhaseClear,
                        }
                    }
                }
            }
            wr::<u8>(cells.bound + i, 1);
        }
        let (mask_off, dword_off, byte_off) = wrapper.tail_bank();
        if let Some(k) = index {
            let k = k as usize;
            wr::<u32>(cells.phase_dwords + dword_off + 4 * k, 0);
            wr::<u8>(cells.phase_bytes + byte_off + k, 0);
            if wrapper != Wrapper::Rows120ACB0 {
                clear_tail(cells.masks + mask_off + 4 * k);
            }
        }
        let row: usize = rd(row_cell(rd(cells.toggle)));
        // Stock: `rcx = [row+8]`, `[row+16]` address, `[rcx & ~3]` (record qword): a null row or
        // record faults.
        match row_layout(row) {
            Ok(layout) => out.rax = 0x1011u64 << layout.class,
            Err(refusal) => return Ok(out.refuse(refusal)),
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------ exports

static NO_TLS_LOGGED: AtomicBool = AtomicBool::new(false);

unsafe fn thread_index(image: usize, who: &str) -> Option<u32> {
    let (tls, _) = unsafe { crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(image) };
    let tls = (tls != 0).then_some(tls);
    if tls.is_none() && !NO_TLS_LOGGED.swap(true, Ordering::AcqRel) {
        sv_core::startup_guard_log::log_now(&format!("SkylineVice rotating rows: {who} without guest TLS; frame-indexed phase stores skipped"));
    }
    unsafe { frame_index(tls) }
}

fn refuse(who: &str, row_index: Option<u32>, row: usize, refusal: Refusal) -> u64 {
    sv_core::startup_guard_log::log_now(&format!(
        "SkylineVice rotating rows: {who} refused ({refusal:?}): row index {row_index:?} row {row:#x}; the stock continuation would fault on this title data"
    ));
    Code::Refuse as u64
}

fn context_note(who: &str, ctx: usize) {
    if ctx != 0 {
        note(&format!("ctx:{who}"), || format!("{who}: non-null renderer context argument {ctx:#x} ignored (no native context state)"));
    }
}

/// Entry cut at 01209740 (`rdi` = ctx). `[out]` = 0 (no caller reads rax).
///
/// # Safety
/// Only the byte-checked entry thunk calls this, on a title thread; `out` is the thunk's slot.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_rotating_rows_select(image: usize, ctx: usize, _a2: usize, _a3: usize, out: *mut u64) -> u64 {
    const WHO: &str = "SelectRetailFrameRotatingRootBindings 01209740";
    unsafe { out.write(0) };
    context_note(WHO, ctx);
    let cells = RowCells::from_image(image);
    let index = unsafe { thread_index(image, WHO) };
    weak_notes(&cells, WHO);
    let req = LaneRequest { root_phases: unsafe { select_roots(cells.masks, index) }, frame_index: index, ..LaneRequest::default() };
    mark_native_frame(&req, cells.pool, cells.third_semantic, WHO);
    note("select", || format!("{WHO} native: root phases {:#x}", req.root_phases));
    Code::Return as u64
}

/// Entry cut at 012094F0 (`rdi` = ctx, `rsi` = row). `[out]` = 0.
///
/// # Safety
/// As [`skylinevice_rotating_rows_select`]; a non-null `row` is a stock row object.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_rotating_rows_small(image: usize, ctx: usize, row: usize, _a3: usize, out: *mut u64) -> u64 {
    const WHO: &str = "BindRetailRotatingFrameConstantRowsSmall 012094F0";
    unsafe { out.write(0) };
    context_note(WHO, ctx);
    let cells = RowCells::from_image(image);
    let layout = match unsafe { bind_rows_small(row) } {
        Ok(layout) => layout,
        Err(refusal) => return refuse(WHO, None, row, refusal),
    };
    let index = unsafe { thread_index(image, WHO) };
    mark_native_frame(&LaneRequest { small: true, frame_index: index, ..LaneRequest::default() }, cells.pool, cells.third_semantic, WHO);
    note("small", || format!("{WHO} native: row {row:#x} record {:#x} class {} counts {:?}; no descriptor bytes", layout.record, layout.class, layout.counts));
    Code::Return as u64
}

/// Entry cut at 01207AB0 (`rdi` = ctx, `rsi` = row, `rdx` = shell). `[out]` = 0.
///
/// # Safety
/// As [`skylinevice_rotating_rows_small`].
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_rotating_rows_upload(image: usize, ctx: usize, row: usize, shell: usize, out: *mut u64) -> u64 {
    const WHO: &str = "UploadRetailRotatingFrameConstantRows 01207AB0";
    unsafe { out.write(0) };
    context_note(WHO, ctx);
    let cells = RowCells::from_image(image);
    let index = unsafe { thread_index(image, WHO) };
    weak_notes(&cells, WHO);
    let path = match unsafe { upload_rows(cells.masks, row, shell, index) } {
        Ok(path) => path,
        Err(refusal) => return refuse(WHO, None, row, refusal),
    };
    mark_native_frame(&LaneRequest { upload: path.uploads(), frame_index: index, ..LaneRequest::default() }, cells.pool, cells.third_semantic, WHO);
    note(&format!("upload:{path:?}"), || {
        format!("{WHO} native: row {row:#x} shell {shell:#x} path {path:?} (ring/shell copy and row descriptor words not done; Third-semantic frame lane re-marked)")
    });
    Code::Return as u64
}

unsafe fn wrapper_export(wrapper: Wrapper, image: usize, ctx: usize, row_index: usize, out: *mut u64) -> u64 {
    let who = wrapper.name();
    unsafe { out.write(0) };
    context_note(who, ctx);
    let cells = RowCells::from_image(image);
    let row_index = row_index as u32;
    let index = unsafe { thread_index(image, who) };
    let replay = unsafe { replay_wrapper(wrapper, &cells, row_index, index) };
    if let Callback::Skipped { address } = replay.callback {
        note(&format!("callback:{row_index}"), || {
            format!(
                "rotating rows: row {row_index} callback qword_9ED2AE0[{row_index}] = ELF {:08X} acts on the renderer context; not run (native bind proceeds)",
                address.wrapping_sub(image + PE_BIAS)
            )
        });
    }
    if let Some(word) = replay.slot_word {
        note("slot-word", || format!("rotating rows: word_BF04D90 = {word:#x} context slot clear skipped (null renderer context)"));
    }
    if let Some(refusal) = replay.refusal {
        return refuse(who, Some(row_index), replay.row, refusal);
    }
    mark_native_frame(&replay.lanes, cells.pool, cells.third_semantic, who);
    note(&format!("wrapper:{who}"), || {
        format!(
            "{who} native: row {row_index} ({:#x}) callback {:?} full {:?} upload {:?} lanes {:?} rax {:#x} code {:?}",
            replay.row, replay.callback, replay.full, replay.upload, replay.lanes, replay.rax, replay.code
        )
    });
    unsafe { out.write(replay.rax) };
    replay.code as u64
}

/// Entry cut at 01208090 (`rdi` = ctx, `esi` = row index).
///
/// # Safety
/// As [`skylinevice_rotating_rows_select`].
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_rotating_rows_bind_1208090(image: usize, ctx: usize, row_index: usize, _a3: usize, out: *mut u64) -> u64 {
    unsafe { wrapper_export(Wrapper::Rows1208090, image, ctx, row_index, out) }
}

/// Entry cut at 01209E40 (`rdi` = interface, `esi` = row index).
///
/// # Safety
/// As [`interface_wrapper`] and [`skylinevice_rotating_rows_select`].
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_rotating_rows_bind_1209e40(image: usize, interface: usize, row_index: usize, _a3: usize, out: *mut u64) -> u64 {
    unsafe { out.write(0) };
    let wrapper = match unsafe { interface_wrapper(image, interface) } {
        Ok(wrapper) => wrapper,
        Err(reason) => return refuse("sub_1209E40 01209E40", Some(row_index as u32), 0, reason),
    };
    unsafe { wrapper_export(wrapper, image, 0, row_index, out) }
}

/// Entry cut at 0120ACB0 (`rdi` = ctx, `esi` = row index).
///
/// # Safety
/// As [`skylinevice_rotating_rows_select`].
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_rotating_rows_bind_120acb0(image: usize, ctx: usize, row_index: usize, _a3: usize, out: *mut u64) -> u64 {
    unsafe { wrapper_export(Wrapper::Rows120ACB0, image, ctx, row_index, out) }
}

/// Entry cut at 0249F9E0 (`rdi` = ctx, `esi` = row index).
///
/// # Safety
/// As [`skylinevice_rotating_rows_select`].
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_rotating_rows_bind_249f9e0(image: usize, ctx: usize, row_index: usize, _a3: usize, out: *mut u64) -> u64 {
    unsafe { wrapper_export(Wrapper::Rows249F9E0, image, ctx, row_index, out) }
}

#[cfg(test)]
#[path = "native_rotating_rows_tests.rs"]
mod tests;
