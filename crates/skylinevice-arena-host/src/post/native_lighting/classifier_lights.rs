//! CS123 classifier light arrays (`0643B3A0`, row 89 `036A51D5`) and the row-88
//! aux-state step (`0643AA30`, `036A51C6`). Contract
//! `docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md` §B, §C;
//! director decision in `X-mv16-inputs.md` (X2).
//!
//! Both rows run only on the stock branch `036A5190..036A51A3`: classifier owner
//! `[0BE846A8] != 0` and `byte owner+0x108 == 1` ([`selected_owner`]).
//!
//! # 0643B3A0 light arrays (bit-exact port, ELF bytes 0643B3EB..0643B64D)
//!
//! * `idx = movslq hi32([0E6B6FE8])`, record `0BE770E0 + 16*idx`: `count` u32 at
//!   `+4`, `ptr` u64 at `+8` (80-byte light records at `ptr + 80*k`).
//! * view rows `m0/m1/m2` at `0BE85980 + 0x3360*bank + {5E10,5E20,5E30}`,
//!   `bank = movslq(dword 0BED0A50 ^ ((dword fs-0xF0 & 6) != 0))`.
//! * `v18 = 2*count` (u32 wrap), `v169 = v18 < 0x578 ? v18 : 0x578`; the loop
//!   writes `k = 0..v169/2` lights (v169 is always even).
//! * array `7DB0A16B` (word owner+0xAC): 24 B per light, format 6 = R32G32B32
//!   float, `12*v169` bytes; array `8360B569` (word owner+0xAE): one u32
//!   `1 << (byte R+0x0C & 31)` per light (`shlx`), format 42 = R16_UINT,
//!   `2*v169` bytes. `owner+0x100 = v169` (dword store at 0643B733 area, after
//!   `0298FF80` wrote 0 there and before the owner+0xB8 0x50-byte constants
//!   are published at word owner+0xA2).
//!
//! Lane arithmetic is binary32. `vmulps`/`vaddps`/`vsubps` round per op,
//! `vfmadd*`/`vfnmsub*` are fused: [`f32::mul_add`] (single rounding, no host
//! FMA feature needed). Order of every operation follows the bytes.
//!
//! Not ported here (stock side effects of 0643B3A0 owned elsewhere): `0298FF80`
//! (shadow_quads `classifier_constants`), `064398F0`, the typed binds and the
//! resource bookkeeping, the dispatch.
//!
//! # 0643AA30 (row 88)
//!
//! CPU only. Raster arm (`byte owner+0x124 != 1`, jump 0643AA56 -> 0643AB8E):
//! `aux = [0CC360C0]`, `aux+0x18C = 0`, handle predicate through `00C1CD10`,
//! `016675A0`, `00143690` (engine handle-table queries: kernel semaphores and
//! fs-8/fs-16 thread cache, no renderer context), then when the predicate is
//! false or `dword aux+0x188 == 5`: `aux+0x180 = 4`, `aux+0x18C = aux[0x1C1] & 1`.
//! `rsi` (renderer context) is never read on that path (only zeroed as the
//! second argument of `016675A0` at 0643AC50), so the stock function is called
//! with `ctx = 0`. The ray arm (`owner+0x124 == 1`) locks a GPU-written dynamic
//! ring slot of the `owner+0xB0` typed-buffer triple shell and may arm a
//! renderer stamp wait on `ctx`. Only the triple-buffered direct lock runs here,
//! after mapping and retirement checks on every possible CPU lane.

use super::title::{self, Addr, TitleRead};
use anyhow::{Context, Result, ensure};
use ash::vk;

/// `RetailUpdateThreadBufferIndex` qword; the bank index is its high dword.
pub const UPDATE_THREAD_BUFFER_INDEX: u32 = 0x0E6B_6FE8;
/// `ymmword_BE770E0`: per-bank `{_, count u32 @+4, records u64 @+8}`, stride 16.
pub const LIGHT_RECORD_TABLE: u32 = 0x0BE7_70E0;
pub const LIGHT_RECORD_STRIDE: u64 = 80;
/// `CascadeShadowSceneState` view rows read by 0643B42A..0643B43C.
pub const VIEW_ROWS: [u64; 3] = [0x5E10, 0x5E20, 0x5E30];
/// `fs:-0xF0` thread flags, `& 6` selects the other camera bank.
pub const TLS_THREAD_FLAGS: u64 = 0xF0;
/// `fs:-0x20` active game camera; origin packed at `camera+0x400`.
pub const TLS_CAMERA: u64 = 0x20;
pub const CAMERA_ORIGIN: u64 = 0x400;
/// 1400 texels = 700 lights.
pub const MAX_TEXELS: u32 = 0x578;
/// `0.5f` at 09C7B784, abs mask at 09C7DDC0 (bytes read from the ELF).
const HALF: f32 = f32::from_bits(0x3F00_0000);

/// Owner words (u16 descriptor slots) of the two CS123 arrays and the count.
pub const OWNER_BOUNDS_WORD: u64 = 0xAC;
pub const OWNER_MASK_WORD: u64 = 0xAE;
pub const OWNER_TEXEL_COUNT: u64 = 0x100;
/// Reflected resource ids of the two arrays.
pub const BOUNDS_ID: u32 = 0x7DB0_A16B;
pub const MASK_ID: u32 = 0x8360_B569;
/// Typed-buffer formats passed to `UploadAndBindTransientBufferViewDcb`.
pub const BOUNDS_FORMAT: vk::Format = vk::Format::R32G32B32_SFLOAT; // console 6
pub const MASK_FORMAT: vk::Format = vk::Format::R16_UINT; // console 42
/// Bound when `v169 == 0` (stock uploads 0 bytes; CS123 reads `< owner+0x100`).
pub const EMPTY_VIEW: [u8; 16] = [0; 16];

/// `0643AA30` and its inputs.
pub const ROW88_FN: u32 = 0x0643_AA30;
pub const OWNER_RAY_ARM: u64 = 0x124;
pub const AUX_STATE_ROOT: u32 = 0x0CC3_60C0;
pub const AUX_MODE: u64 = 0x180;
pub const AUX_SELECT: u64 = 0x188;
pub const AUX_FLAG: u64 = 0x18C;
pub const AUX_FLAG_SOURCE: u64 = 0x1C1;

/// CS123 inputs produced from one title snapshot at row 89.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassifierLights {
    /// `hi32([0E6B6FE8])` (signed, as `movslq`).
    pub update_index: i32,
    /// Camera scene-state slot used for the view rows.
    pub camera_bank: i32,
    /// Raw `count` dword of the record.
    pub count: u32,
    /// `v169`: texel count of both arrays and the `owner+0x100` value.
    pub texel_count: u32,
    /// `ptr` of the light records (0 when not read: `v18 == 0`).
    pub records: u64,
    /// `7DB0A16B`, `12 * texel_count` bytes.
    pub bounds: Vec<u8>,
    /// `8360B569`, `2 * texel_count` bytes.
    pub masks: Vec<u8>,
    /// `u16 owner+0xAC` / `owner+0xAE`: stock binds an array only when nonzero.
    pub bounds_word: u16,
    pub mask_word: u16,
}

impl ClassifierLights {
    pub fn lights(&self) -> usize {
        self.texel_count as usize / 2
    }
    /// Bytes for the `7DB0A16B` texel-buffer view (dummy when empty).
    pub fn bounds_view(&self) -> &[u8] {
        if self.bounds.is_empty() { &EMPTY_VIEW } else { &self.bounds }
    }
    /// Bytes for the `8360B569` texel-buffer view (dummy when empty).
    pub fn mask_view(&self) -> &[u8] {
        if self.masks.is_empty() { &EMPTY_VIEW } else { &self.masks }
    }
    /// The stock store `owner+0x100 = v169`. Must run after `0298FF80` (which
    /// stores 0 there) and before the owner+0xB8 constants are published.
    pub(crate) fn store_texel_count(
        &self,
        m: &mut dyn crate::native_geometry::title_mem::TitleMemory,
        owner: u64,
    ) -> Result<()> {
        ensure!(owner != 0, "0643B3A0 owner+0x100 store: null classifier owner");
        m.put_u32(owner as usize + OWNER_TEXEL_COUNT as usize, self.texel_count)
    }
}

/// The stock branch 036A5190..036A51A3: `Some(owner)` when rows 88/89 run.
pub fn selected_owner(title: &dyn TitleRead) -> Result<Option<u64>> {
    let owner = title.u64(Addr::Global(title::CLASSIFIER_OWNER_CELL))?;
    if owner == 0 {
        return Ok(None);
    }
    let async_byte = title.u8(Addr::Ptr(owner + title::CLASSIFIER_ASYNC))?;
    Ok((async_byte == 1).then_some(owner))
}

fn va(base: u32, offset: i64) -> u32 {
    (i64::from(base) + offset) as u32
}

fn f32x4(title: &dyn TitleRead, addr: Addr) -> Result<[f32; 4]> {
    let mut b = [0u8; 16];
    title.bytes(addr, &mut b)?;
    Ok(lanes(&b))
}

fn lanes(b: &[u8]) -> [f32; 4] {
    std::array::from_fn(|i| f32::from_le_bytes(b[4 * i..4 * i + 4].try_into().expect("lane")))
}

fn lane3(b: &[u8], at: usize) -> [f32; 3] {
    std::array::from_fn(|i| f32::from_le_bytes(b[at + 4 * i..at + 4 * i + 4].try_into().expect("lane")))
}

/// Transposed view columns (0643B4B4..0643B4E2), w lanes zero.
#[derive(Clone, Copy, Debug)]
struct Basis {
    c0: [f32; 4],
    c1: [f32; 4],
    c2: [f32; 4],
}

impl Basis {
    fn new(m0: [f32; 4], m1: [f32; 4], m2: [f32; 4]) -> Self {
        Self {
            c0: [m0[0], m1[0], m2[0], 0.0],
            c1: [m0[1], m1[1], m2[1], 0.0],
            c2: [m0[2], m1[2], m2[2], 0.0],
        }
    }
    /// `vmulps(bcast x, C0); vfmadd231ps(C1, bcast y); vfmadd231ps(C2, bcast z)`.
    fn xf(&self, v: [f32; 3]) -> [f32; 4] {
        std::array::from_fn(|i| {
            let t = v[0] * self.c0[i];
            let t = self.c1[i].mul_add(v[1], t);
            self.c2[i].mul_add(v[2], t)
        })
    }
    /// 0643B519..0643B53A: `-(C2*o.z) - (C1*o.y + o.x*C0)` (vfnmsub231ps).
    fn translation(&self, o: [f32; 4]) -> [f32; 4] {
        std::array::from_fn(|i| {
            let t = o[0] * self.c0[i];
            let t = self.c1[i].mul_add(o[1], t);
            (-self.c2[i]).mul_add(o[2], -t)
        })
    }
}

/// One light (loop body 0643B548..0643B642). Returns the 24 output bytes'
/// six floats and the mask dword.
fn light(basis: &Basis, t: [f32; 4], r: &[u8]) -> ([f32; 6], u32) {
    let a0 = basis.xf(lane3(r, 0x20));
    let a1 = basis.xf(lane3(r, 0x30));
    let a2 = basis.xf(lane3(r, 0x40));
    let p0 = lanes(&r[0x00..0x10]);
    let p1 = lanes(&r[0x10..0x20]);
    let c: [f32; 4] = std::array::from_fn(|i| (p1[i] + p0[i]) * HALF);
    let h: [f32; 4] = std::array::from_fn(|i| (p1[i] - p0[i]) * HALF);
    let lane = |i: usize| {
        // xmm12 = c.x*A0, += A1*c.y, += A2*c.z
        let cv = c[0] * a0[i];
        let cv = a1[i].mul_add(c[1], cv);
        let cv = a2[i].mul_add(c[2], cv);
        // xmm6 = h.x*|A0|; xmm10 = |A1|*h.y + xmm6; xmm6 = |A2|*h.z + xmm10
        let e = h[0] * a0[i].abs();
        let e = a1[i].abs().mul_add(h[1], e);
        let e = a2[i].abs().mul_add(h[2], e);
        let v = cv + t[i];
        let mn = (cv - e) + t[i];
        let mx = v + e;
        (mn, mx)
    };
    let (x, y, z) = (lane(0), lane(1), lane(2));
    // vinsertps 0x30 -> (mn.x, mn.y, mn.z, mx.x); vshufps 0xE9 + vmovlps -> (mx.y, mx.z)
    let out = [x.0, y.0, z.0, x.1, y.1, z.1];
    let mask = 1u32 << (u32::from(r[0x0C]) & 31);
    (out, mask)
}

/// `v169` from the raw record count (0643B445..0643B459).
pub fn texel_count(count: u32) -> u32 {
    let v18 = count.wrapping_mul(2);
    if v18 < MAX_TEXELS { v18 } else { MAX_TEXELS }
}

/// Bit-exact 0643B3A0 light-array build over title memory. `tls` is the guest
/// `fs:0` of the executing job. Unreadable spans are named errors.
pub fn light_arrays(title: &dyn TitleRead, owner: u64, tls: u64) -> Result<ClassifierLights> {
    ensure!(owner != 0, "0643B3A0: null classifier owner");
    ensure!(tls != 0, "0643B3A0: no guest TLS for the camera bank");
    let packed = title.u64(Addr::Global(UPDATE_THREAD_BUFFER_INDEX))?;
    let update_index = (packed >> 32) as u32 as i32;
    let flags = title
        .u32(Addr::Ptr(tls - TLS_THREAD_FLAGS))
        .context("0643B3A0 fs-0xF0 thread flags")?;
    let parity = title.u32(Addr::Global(title::SCENE_PARITY_CELL))?;
    let camera_bank = (parity ^ u32::from(flags & 6 != 0)) as i32;
    let slot = i64::from(camera_bank) * title::SCENE_STATE_STRIDE as i64;
    let rows = VIEW_ROWS.map(|row| va(title::SCENE_STATE, slot + row as i64));
    let basis = Basis::new(
        f32x4(title, Addr::Global(rows[0]))?,
        f32x4(title, Addr::Global(rows[1]))?,
        f32x4(title, Addr::Global(rows[2]))?,
    );
    let record = i64::from(update_index) * 16;
    let count = title
        .u32(Addr::Global(va(LIGHT_RECORD_TABLE, record + 4)))
        .with_context(|| format!("0643B3A0 BE770E0 record idx={update_index}"))?;
    let texels = texel_count(count);
    let bounds_word = u16::from_le_bytes([
        title.u8(Addr::Ptr(owner + OWNER_BOUNDS_WORD))?,
        title.u8(Addr::Ptr(owner + OWNER_BOUNDS_WORD + 1))?,
    ]);
    let mask_word = u16::from_le_bytes([
        title.u8(Addr::Ptr(owner + OWNER_MASK_WORD))?,
        title.u8(Addr::Ptr(owner + OWNER_MASK_WORD + 1))?,
    ]);
    let mut out = ClassifierLights {
        update_index,
        camera_bank,
        count,
        texel_count: texels,
        records: 0,
        // Pre-zeroed to 12*v169 exactly as 0643B469..0643B492.
        bounds: vec![0; 12 * texels as usize],
        masks: vec![0; 2 * texels as usize],
        bounds_word,
        mask_word,
    };
    if count.wrapping_mul(2) == 0 {
        return Ok(out);
    }
    let camera = title.u64(Addr::Ptr(tls - TLS_CAMERA)).context("0643B3A0 fs-0x20 camera")?;
    ensure!(camera != 0, "0643B3A0: null active camera (fs-0x20)");
    let mut packed_origin = [0u8; 16];
    title
        .bytes(Addr::Ptr(camera + CAMERA_ORIGIN), &mut packed_origin)
        .context("0643B3A0 camera+0x400 origin")?;
    let origin = super::shadow_quads::camera_origin(packed_origin);
    let t = basis.translation(origin);
    let ptr = title.u64(Addr::Global(va(LIGHT_RECORD_TABLE, record + 8)))?;
    ensure!(ptr != 0, "0643B3A0: BE770E0 idx={update_index} count={count} has null records");
    out.records = ptr;
    let lights = texels as usize / 2;
    let mut records = vec![0u8; lights * LIGHT_RECORD_STRIDE as usize];
    title
        .bytes(Addr::Ptr(ptr), &mut records)
        .with_context(|| format!("0643B3A0 {lights} light records at {ptr:#x}"))?;
    for (k, r) in records.chunks_exact(LIGHT_RECORD_STRIDE as usize).enumerate() {
        let (floats, mask) = light(&basis, t, r);
        for (j, f) in floats.iter().enumerate() {
            out.bounds[24 * k + 4 * j..24 * k + 4 * j + 4].copy_from_slice(&f.to_le_bytes());
        }
        out.masks[4 * k..4 * k + 4].copy_from_slice(&mask.to_le_bytes());
    }
    if let Some(first) = records.get(..LIGHT_RECORD_STRIDE as usize) {
        let first = first.to_vec();
        let (bank, idx, n) = (out.camera_bank, out.update_index, out.texel_count);
        sv_core::startup_guard_log::observe_once("0643B3A0 classifier light record", 0, move || {
            format!(
                "idx={idx} bank={bank} count={count} owner+0x100={n} words=({bounds_word:#x},{mask_word:#x}) record0={}",
                first.iter().map(|b| format!("{b:02x}")).collect::<String>()
            )
        });
    }
    Ok(out)
}

/// Row-88 state the stock call reads and writes.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AuxState {
    pub mode: u32,
    pub select: u32,
    pub flag: u8,
    pub flag_source: u8,
}

impl AuxState {
    fn read(title: &dyn TitleRead, aux: u64) -> Result<Self> {
        Ok(Self {
            mode: title.u32(Addr::Ptr(aux + AUX_MODE))?,
            select: title.u32(Addr::Ptr(aux + AUX_SELECT))?,
            flag: title.u8(Addr::Ptr(aux + AUX_FLAG))?,
            flag_source: title.u8(Addr::Ptr(aux + AUX_FLAG_SOURCE))?,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Row88Plan {
    /// `owner+0x124 != 1`: call stock 0643AA30 (CPU only, no context).
    Raster { aux: u64, before: AuxState },
    /// `owner+0x124 == 1`: requires coherent feedback visibility before stock.
    Ray,
}

#[derive(Debug)]
pub(super) enum Row88 {
    Raster { aux: u64, before: AuxState, after: AuxState },
    Ray(Result<super::classifier_feedback::FeedbackBindings, String>),
}

/// Reads the arm selector and the aux state before the call.
pub fn plan_row88(title: &dyn TitleRead, owner: u64) -> Result<Row88Plan> {
    ensure!(owner != 0, "0643AA30: null classifier owner");
    let arm = title.u8(Addr::Ptr(owner + OWNER_RAY_ARM))?;
    let async_byte = title.u8(Addr::Ptr(owner + title::CLASSIFIER_ASYNC))?;
    sv_core::startup_guard_log::observe_once(
        "0643AA30 classifier owner arm",
        u64::from(arm) | u64::from(async_byte) << 8,
        || format!("owner[0x124]={arm} owner+0x108={async_byte}"),
    );
    if arm == 1 {
        return Ok(Row88Plan::Ray);
    }
    let aux = title.u64(Addr::Global(AUX_STATE_ROOT))?;
    // Stock dereferences [0CC360C0] unconditionally at 0643AB9E.
    ensure!(aux != 0, "0643AA30: CascadeShadowAuxStateRecordRoot [0CC360C0] is null");
    Ok(Row88Plan::Raster { aux, before: AuxState::read(title, aux)? })
}

/// Row 88 at 036A51C6. The mapped title owns the lock, handle queries and aux stores.
pub(super) fn prepare_row88(image: usize, owner: u64) -> Result<Row88> {
    let live = title::LiveTitle { image };
    match plan_row88(&live, owner)? {
        Row88Plan::Ray => {
            let selected = (|| -> Result<_> {
                // SAFETY: the live title job owns the mapped image and its thread TLS.
                let (epoch, serial, secondary) = unsafe { crate::native_terrain_vt::feedback_clock(image)? };
                let plan = super::classifier_feedback::plan(&live, owner, epoch, serial, secondary)?;
                let bindings = super::classifier_feedback::acquire(&live, image, &plan);
                super::log_once("0643AA30 ray arm", || {
                    format!("0643AA30 ray feedback selection {plan:x?} resources={bindings:x?}")
                });
                let bindings = bindings?;
                let _exclusive = super::classifier_receipts::exclusive()?;
                let _roots = bindings.visible_ring(&live, image)?;
                // SAFETY: this job owns the shell. 0643AACE skips the only
                // context access (0643AC7A) for a triple ring. Every possible
                // lock returns a coherent, seeded or retired root at 0133D28C.
                unsafe {
                    let row88: unsafe extern "sysv64" fn(u64, u64) =
                        std::mem::transmute(image + title::PE_BIAS + ROW88_FN as usize);
                    row88(owner, 0);
                }
                let cursor = live.u32(Addr::Ptr(plan.shell + 0x4c))?;
                let sample = live.u32(Addr::Ptr(owner + 0x12c))?;
                super::log_once("classifier-stock-feedback", || {
                    format!("0643AA30 stock feedback cursor={cursor} expected={} locked={} owner+12C={sample:08x}",
                        plan.cursor, plan.locked)
                });
                Ok(bindings)
            })();
            Ok(Row88::Ray(selected.map_err(|e| format!("{e:#}"))))
        }
        Row88Plan::Raster { aux, before } => {
            ensure!(image != 0, "0643AA30: no title image bound");
            // SAFETY: the stock CPU function at its mapped ELF VA, called on the
            // title job thread as 036A51C6 does. On the raster arm rsi is never
            // dereferenced (bytes 0643AB8E..0643ABF9, 0643AC3F..0643AC65).
            unsafe {
                let row88: unsafe extern "sysv64" fn(u64, u64) =
                    std::mem::transmute(image + title::PE_BIAS + ROW88_FN as usize);
                row88(owner, 0);
            }
            let after = AuxState::read(&live, aux)?;
            sv_core::startup_guard_log::observe_once(
                "0643AA30 raster aux state",
                u64::from(before.mode)
                    | u64::from(after.mode) << 8
                    | u64::from(before.select) << 16
                    | u64::from(after.flag) << 24,
                || format!(
                    "owner[0x124]!=1 aux+0x188={} aux+0x180 {}->{} aux+0x18C {}->{} (aux+0x1C1={})",
                    before.select, before.mode, after.mode, before.flag, after.flag, after.flag_source
                ),
            );
            Ok(Row88::Raster { aux, before, after })
        }
    }
}

/// Row 89 (`036A51D5`) light arrays from the live title on the job thread,
/// including the stock `owner+0x100` store.
pub fn capture_row89(image: usize, owner: u64) -> Result<ClassifierLights> {
    let env = crate::native_mainview::services::job_env()?;
    let lights = light_arrays(&title::LiveTitle { image }, owner, env.tls as u64)?;
    let mut m = crate::native_geometry::title_mem::ImageMemory::live()?;
    lights.store_texel_count(&mut m, owner)?;
    Ok(lights)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::title::fake::FakeTitle;

    const OWNER: u64 = 0x4000_0000;
    const TLS: u64 = 0x5000_1000;
    const CAMERA: u64 = 0x6000_0000;
    const RECORDS: u64 = 0x7000_0000;
    const AUX: u64 = 0x8000_0000;

    fn put_f32s(t: &mut FakeTitle, addr: Addr, v: &[f32]) {
        let b: Vec<u8> = v.iter().flat_map(|f| f.to_le_bytes()).collect();
        t.put(addr, &b);
    }

    fn record(p0: [f32; 4], p1: [f32; 4], axes: [[f32; 3]; 3], mask: u8) -> Vec<u8> {
        let mut r = vec![0u8; 80];
        for i in 0..4 {
            r[4 * i..4 * i + 4].copy_from_slice(&p0[i].to_le_bytes());
            r[16 + 4 * i..20 + 4 * i].copy_from_slice(&p1[i].to_le_bytes());
        }
        for (a, axis) in axes.iter().enumerate() {
            for i in 0..3 {
                let at = 0x20 + 0x10 * a + 4 * i;
                r[at..at + 4].copy_from_slice(&axis[i].to_le_bytes());
            }
        }
        r[0x0C] = mask;
        r
    }

    /// Identity view, camera origin (10,20,30), bank 0 via parity 0 / flags 0.
    fn title(count: u32, records: &[Vec<u8>]) -> FakeTitle {
        let mut t = FakeTitle::default();
        t.put_u64(Addr::Global(UPDATE_THREAD_BUFFER_INDEX), 1u64 << 32);
        t.put_u32(Addr::Ptr(TLS - TLS_THREAD_FLAGS), 0);
        t.put_u64(Addr::Ptr(TLS - TLS_CAMERA), CAMERA);
        let mut origin = [0u8; 16];
        origin[0..4].copy_from_slice(&10f32.to_le_bytes());
        origin[4..8].copy_from_slice(&20f32.to_le_bytes());
        origin[8..12].copy_from_slice(&30f32.to_le_bytes());
        t.put(Addr::Ptr(CAMERA + CAMERA_ORIGIN), &origin);
        put_f32s(&mut t, Addr::Global(title::SCENE_STATE + 0x5E10), &[1., 0., 0., 0.]);
        put_f32s(&mut t, Addr::Global(title::SCENE_STATE + 0x5E20), &[0., 1., 0., 0.]);
        put_f32s(&mut t, Addr::Global(title::SCENE_STATE + 0x5E30), &[0., 0., 1., 0.]);
        t.put_u32(Addr::Global(LIGHT_RECORD_TABLE + 16 + 4), count);
        t.put_u64(Addr::Global(LIGHT_RECORD_TABLE + 16 + 8), RECORDS);
        for (k, r) in records.iter().enumerate() {
            t.put(Addr::Ptr(RECORDS + 80 * k as u64), r);
        }
        t.put(Addr::Ptr(OWNER + OWNER_BOUNDS_WORD), &[0x6B, 0xA1, 0x6F, 0x00]);
        t
    }

    fn floats(b: &[u8]) -> Vec<f32> {
        b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()
    }

    const IDENTITY: [[f32; 3]; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];

    #[test]
    fn identity_light_bounds_and_mask() {
        let r = record([1., 2., 3., 0.], [3., 6., 9., 0.], IDENTITY, 17);
        let t = title(1, &[r]);
        let l = light_arrays(&t, OWNER, TLS).unwrap();
        assert_eq!((l.update_index, l.camera_bank, l.count, l.texel_count), (1, 0, 1, 2));
        assert_eq!(l.bounds.len(), 24);
        assert_eq!(floats(&l.bounds), vec![-9., -18., -27., -7., -14., -21.]);
        // u32 1<<17: R16 texel 0 = 0, texel 1 = 2.
        assert_eq!(l.masks, vec![0, 0, 2, 0]);
        assert_eq!((l.bounds_word, l.mask_word), (0xA16B, 0x006F));
        assert_eq!(l.records, RECORDS);
    }

    #[test]
    fn mask_shift_is_five_bit() {
        let r = record([0.; 4], [0.; 4], IDENTITY, 33);
        let l = light_arrays(&title(1, &[r]), OWNER, TLS).unwrap();
        assert_eq!(l.masks, 2u32.to_le_bytes().to_vec());
    }

    #[test]
    fn empty_count_reads_no_records() {
        let mut t = title(0, &[]);
        t.put_u64(Addr::Ptr(TLS - TLS_CAMERA), 0);
        let l = light_arrays(&t, OWNER, TLS).unwrap();
        assert_eq!(l.texel_count, 0);
        assert!(l.bounds.is_empty() && l.masks.is_empty());
        assert_eq!(l.bounds_view(), &EMPTY_VIEW);
        assert_eq!(l.records, 0);
    }

    #[test]
    fn count_clamps_to_700_lights() {
        assert_eq!(texel_count(700), 1400);
        assert_eq!(texel_count(701), 1400);
        assert_eq!(texel_count(699), 1398);
        assert_eq!(texel_count(0x8000_0000), 0); // 2*count wraps to 0
        assert_eq!(texel_count(0x8000_0001), 2);
    }

    #[test]
    fn unreadable_records_are_named_errors() {
        let t = title(2, &[record([0.; 4], [0.; 4], IDENTITY, 0)]);
        let e = light_arrays(&t, OWNER, TLS).unwrap_err();
        assert!(format!("{e:#}").contains("light records"), "{e:#}");
    }

    #[test]
    fn camera_bank_follows_thread_flags() {
        let mut t = title(0, &[]);
        t.put_u32(Addr::Global(title::SCENE_PARITY_CELL), 1);
        t.put_u32(Addr::Ptr(TLS - TLS_THREAD_FLAGS), 4);
        assert_eq!(light_arrays(&t, OWNER, TLS).unwrap().camera_bank, 0);
        t.put_u32(Addr::Ptr(TLS - TLS_THREAD_FLAGS), 1);
        assert_eq!(light_arrays(&t, OWNER, TLS).unwrap().camera_bank, 1);
    }

    #[test]
    fn translation_is_single_rounding() {
        // -(c*z) - t with one rounding equals -fma(c, z, t).
        let b = Basis::new([1.0 + f32::EPSILON, 0., 0., 0.], [0.; 4], [1.0 / 3.0, 0., 0., 0.]);
        let o = [3.0, 0.0, 7.0, 0.0];
        let t = b.translation(o);
        let expect = -(b.c2[0].mul_add(o[2], o[0] * b.c0[0]));
        assert_eq!(t[0].to_bits(), expect.to_bits());
    }

    #[test]
    fn row88_arms() {
        let mut t = FakeTitle::default();
        t.put_u8(Addr::Ptr(OWNER + title::CLASSIFIER_ASYNC), 1);
        t.put_u8(Addr::Ptr(OWNER + OWNER_RAY_ARM), 1);
        assert_eq!(plan_row88(&t, OWNER).unwrap(), Row88Plan::Ray);
        t.put_u8(Addr::Ptr(OWNER + OWNER_RAY_ARM), 0);
        assert!(plan_row88(&t, OWNER).is_err(), "null aux root must be named");
        t.put_u64(Addr::Global(AUX_STATE_ROOT), AUX);
        t.put_u32(Addr::Ptr(AUX + AUX_MODE), 3);
        t.put_u32(Addr::Ptr(AUX + AUX_SELECT), 5);
        t.put_u8(Addr::Ptr(AUX + AUX_FLAG), 1);
        t.put_u8(Addr::Ptr(AUX + AUX_FLAG_SOURCE), 1);
        assert_eq!(
            plan_row88(&t, OWNER).unwrap(),
            Row88Plan::Raster {
                aux: AUX,
                before: AuxState { mode: 3, select: 5, flag: 1, flag_source: 1 }
            }
        );
    }

    #[test]
    fn selected_owner_follows_stock_branch() {
        let mut t = FakeTitle::default();
        assert_eq!(selected_owner(&t).unwrap(), None);
        t.put_u64(Addr::Global(title::CLASSIFIER_OWNER_CELL), OWNER);
        t.put_u8(Addr::Ptr(OWNER + title::CLASSIFIER_ASYNC), 0);
        assert_eq!(selected_owner(&t).unwrap(), None);
        t.put_u8(Addr::Ptr(OWNER + title::CLASSIFIER_ASYNC), 1);
        assert_eq!(selected_owner(&t).unwrap(), Some(OWNER));
    }

    #[test]
    fn texel_count_store() {
        let l = light_arrays(&title(1, &[record([0.; 4], [0.; 4], IDENTITY, 0)]), OWNER, TLS).unwrap();
        let mut m = crate::native_geometry::title_mem::FakeMemory::default();
        l.store_texel_count(&mut m, OWNER).unwrap();
        use crate::native_geometry::title_mem::TitleMemory;
        assert_eq!(m.u32_at(OWNER as usize + 0x100).unwrap(), 2);
    }
}
