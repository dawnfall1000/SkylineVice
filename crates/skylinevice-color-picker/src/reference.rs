//! CPU reference of the two ColorPicker compute programs, recovered from the
//! decoded RDNA2 (gfx10.1) instruction streams of the mounted
//! `CS_Reduction_fed21e2b_Wrapped` (ISA bytes `0x000..0x7F8`) and
//! `CS_SetPickedColors_eb6743fa_Wrapped` (`0x000..0x4C`). Every float operation
//! is a separate IEEE operation in the same order as the ISA (`v_mad`/`v_mac`/
//! `v_madak` are multiply then add, never fused). `v_rcp/v_log/v_exp` are
//! hardware approximations in the original (about 1 ULP); here `1/x`, `log2`
//! and `exp2` stand in, so callers compare final bytes with a 1-LSB tolerance
//! only on paths that execute them.

use crate::{RECORD_DWORDS, TILE};

pub const K_255_INV: f32 = f32::from_bits(0x3b80_8081); // literal at ISA 0x478
const K_12_92: f32 = f32::from_bits(0x414e_b852);
const K_LIN_THRESHOLD: f32 = f32::from_bits(0x3b4d_2e1c); // 0.0031308
const K_INV_2_4: f32 = f32::from_bits(0x3ed5_5555);
const K_1_055: f32 = f32::from_bits(0x3f87_0a3d);
const K_NEG_0_055: f32 = f32::from_bits(0xbd61_47ae);
const K_EPS: f32 = f32::from_bits(0x2edb_e6ff); // 1e-10
const K_TWO_THIRDS: f32 = f32::from_bits(0x3f2a_aaab);
const K_NEG_THIRD: f32 = f32::from_bits(0xbeaa_aaab);
const K_SRGB_DEC_THRESHOLD: f32 = f32::from_bits(0x3d25_aee6); // 0.04045
const K_INV_12_92: f32 = f32::from_bits(0x3d9e_8391);
const K_INV_1_055: f32 = f32::from_bits(0x3f72_a76f);
const K_0_055_OVER_1_055: f32 = f32::from_bits(0x3d55_891a);
const K_2_4: f32 = f32::from_bits(0x4019_999a);

/// One 36-byte request record copied from the receiver at `+0x34BC`.
/// Field meaning follows the s_buffer_load offsets and the compares that use
/// them (ISA `0x2CC`, `0x5C0`, `0x5DC`, `0x5F0`, `0x7BC`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileRecord {
    /// `+0x00` destination dword index in the colour table.
    pub dest: u32,
    /// `+0x04` fallback colour, bytes 0..2 = R,G,B (byte 3 ignored).
    pub fallback: u32,
    /// `+0x08/+0x0C/+0x10` minimum |H|, S, V.
    pub min: [f32; 3],
    /// `+0x14/+0x18/+0x1C` maximum |H|, S, V.
    pub max: [f32; 3],
    /// `+0x20` bit 0: clamp an out-of-range mean into the HSV box instead of
    /// keeping the fallback.
    pub flags: u32,
}

impl TileRecord {
    pub fn to_dwords(&self) -> [u32; RECORD_DWORDS] {
        [
            self.dest,
            self.fallback,
            self.min[0].to_bits(),
            self.min[1].to_bits(),
            self.min[2].to_bits(),
            self.max[0].to_bits(),
            self.max[1].to_bits(),
            self.max[2].to_bits(),
            self.flags,
        ]
    }
    pub fn from_dwords(d: &[u32; RECORD_DWORDS]) -> Self {
        let f = |i: usize| f32::from_bits(d[i]);
        TileRecord {
            dest: d[0],
            fallback: d[1],
            min: [f(2), f(3), f(4)],
            max: [f(5), f(6), f(7)],
            flags: d[8],
        }
    }
}

/// Weighted per-tile sums `(r, g, b, count)`. Pixel `(x, y)` of the tile has
/// weight 1 when `depth > 0`, else 0; colour is multiplied by that weight
/// (ISA `0x040..0x058`). Rows are folded left to right by lanes `x == 0`
/// (ISA `0x078..0x29C`), then rows `0..15` are folded in order by invocation 0
/// (ISA `0x2D4..0x4AC`). Returns the sums and the `has` predicate
/// `partial_w(rows 0..14) > -row15_w` (ISA `0x490`).
pub fn tile_sums(color: &[[f32; 3]], depth: &[f32]) -> ([f32; 4], bool) {
    assert_eq!(color.len(), TILE * TILE);
    assert_eq!(depth.len(), TILE * TILE);
    let q = |i: usize| {
        let m = if 0.0 < depth[i] { 1.0f32 } else { 0.0 };
        [color[i][0] * m, color[i][1] * m, color[i][2] * m, m]
    };
    let mut rows = [[0.0f32; 4]; TILE];
    for (y, row) in rows.iter_mut().enumerate() {
        let mut s = q(y * TILE);
        for x in 1..TILE {
            let p = q(y * TILE + x);
            for k in 0..4 {
                s[k] += p[k];
            }
        }
        *row = s;
    }
    let mut t = rows[0];
    for row in &rows[1..TILE - 1] {
        for k in 0..4 {
            t[k] += row[k];
        }
    }
    let has = t[3] > -rows[TILE - 1][3];
    for k in 0..4 {
        t[k] += rows[TILE - 1][k];
    }
    (t, has)
}

fn linear_to_srgb(c: f32) -> f32 {
    let lo = c * K_12_92;
    if K_LIN_THRESHOLD >= c {
        lo
    } else {
        let e = (c.log2() * K_INV_2_4).exp2();
        K_1_055 * e + K_NEG_0_055
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if K_SRGB_DEC_THRESHOLD >= c {
        c * K_INV_12_92
    } else {
        let l = (c * K_INV_1_055 + K_0_055_OVER_1_055).log2();
        (l * K_2_4).exp2()
    }
}

/// `RGBtoHCV`-style conversion at ISA `0x564..0x5F8`; returns (|H| input
/// before abs, S, V).
fn rgb_to_hsv(r: f32, g: f32, b: f32) -> [f32; 3] {
    let g_lt_b = g < b;
    let px = g.max(b);
    let py = g.min(b);
    let pz = if g_lt_b { -1.0f32 } else { 0.0 };
    let pw = if g_lt_b { K_TWO_THIRDS } else { K_NEG_THIRD };
    let r_lt_px = r < px;
    let qw_min = r.min(px); // v14
    let qx = r.max(px); // v3 (V)
    let c_min = py.min(qw_min); // v12
    let chroma = qx - c_min; // v7
    let denom_v = K_EPS + qx; // v11
    let qz = if r_lt_px { pw } else { pz };
    let qwy = qw_min - py; // v8
    let rcp_v = 1.0 / denom_v;
    let denom_h = 6.0f32 * chroma + K_EPS; // v_madak
    let s = rcp_v * chroma;
    let rcp_h = 1.0 / denom_h;
    let h = qwy * rcp_h + qz; // v_mac
    [h, s, qx]
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let a = 6.0f32 * h;
    let sat = |x: f32| if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) };
    let r = sat(-1.0f32 + (a + -3.0f32).abs());
    let b = sat(2.0f32 + -(a + -4.0f32).abs());
    let g = sat(2.0f32 + -(a + -2.0f32).abs());
    let sv = s * v;
    let rr = sv * (-1.0f32 + r) + v;
    let gg = sv * (-1.0f32 + g) + v;
    let bb = sv * (-1.0f32 + b) + v;
    [rr, gg, bb]
}

/// `v_cvt_pk_u8_f32` after a clamp: NaN and values <= 0 give 0, >= 255 give
/// 255, else round to nearest even (default float mode `0xC0`).
fn byte(c: f32) -> u32 {
    let clamped = if c.is_nan() { 0.0 } else { c.clamp(0.0, 1.0) };
    let v = 255.0f32 * clamped;
    if v.is_nan() || v <= 0.0 {
        0
    } else if v >= 255.0 {
        255
    } else {
        v.round_ties_even() as u32
    }
}

pub fn pack(c: [f32; 3]) -> u32 {
    byte(c[0]) | (byte(c[1]) << 8) | (byte(c[2]) << 16) | (255 << 24)
}

/// Which arm of the ISA's final stage produced a tile colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    /// No pixel had depth > 0 (ISA branch `0x4B4` straight to `0x780`).
    NoPixels,
    /// Mean colour inside the HSV box.
    Mean,
    /// Outside the box, flag bit 0 clear: the record's fallback colour.
    OutsideFallback,
    /// Outside the box, flag bit 0 set: HSV clamp and sRGB decode (log2/exp2).
    OutsideClamped,
}

/// Final per-tile colour (ISA `0x4B4..0x7F0`) from the tile sums.
pub fn tile_color(sums: [f32; 4], has: bool, rec: &TileRecord) -> u32 {
    tile_color_path(sums, has, rec).0
}

pub fn tile_color_path(sums: [f32; 4], has: bool, rec: &TileRecord) -> (u32, Path) {
    let fb = |sh: u32| ((rec.fallback >> sh) & 0xff) as f32 * K_255_INV;
    let fallback = [fb(0), fb(8), fb(16)];
    if !has {
        return (pack(fallback), Path::NoPixels);
    }
    let rcp = 1.0 / sums[3];
    let mean = [sums[0] * rcp, sums[1] * rcp, sums[2] * rcp];
    let enc = mean.map(linear_to_srgb);
    let [h_raw, s, v] = rgb_to_hsv(enc[0], enc[1], enc[2]);
    let h = h_raw.abs();
    let outside = h < rec.min[0]
        || s < rec.min[1]
        || v < rec.min[2]
        || h > rec.max[0]
        || s > rec.max[1]
        || v > rec.max[2];
    let path = if !outside {
        Path::Mean
    } else if rec.flags & 1 == 0 {
        Path::OutsideFallback
    } else {
        Path::OutsideClamped
    };
    let color = if !outside {
        mean
    } else if rec.flags & 1 == 0 {
        fallback
    } else {
        let hc = rec.min[0].max(rec.max[0].min(h));
        let sc = rec.min[1].max(rec.max[1].min(s));
        let vc = rec.min[2].max(rec.max[2].min(v));
        hsv_to_rgb(hc, sc, vc).map(srgb_to_linear)
    };
    (pack(color), path)
}

/// Whole `CS_Reduction` dispatch of `groups` tiles. `color(g, i)`/`depth(g, i)`
/// return pixel `i = y * 16 + x` of tile `g` (tile `g` is the 16x16 block at
/// `x = 16 g`). Writes `table[rec.dest]` when in range (structured-buffer
/// out-of-range stores are dropped).
pub fn reduction(
    color: &dyn Fn(usize, usize) -> [f32; 3],
    depth: &dyn Fn(usize, usize) -> f32,
    records: &[TileRecord],
    groups: usize,
    table: &mut [u32],
) {
    for g in 0..groups {
        let c: Vec<[f32; 3]> = (0..TILE * TILE).map(|i| color(g, i)).collect();
        let d: Vec<f32> = (0..TILE * TILE).map(|i| depth(g, i)).collect();
        let (sums, has) = tile_sums(&c, &d);
        let rec = &records[g];
        if let Some(slot) = table.get_mut(rec.dest as usize) {
            *slot = tile_color(sums, has, rec);
        }
    }
}

/// `CS_SetPickedColors`: thread `i < count` stores `requests[i].1` at dword
/// `requests[i].0` when in range. Duplicate destinations race on hardware, so
/// callers keep them unique.
pub fn set_picked_colors(requests: &[(u32, u32)], count: usize, table: &mut [u32]) {
    for &(dest, packed) in requests.iter().take(count) {
        if let Some(slot) = table.get_mut(dest as usize) {
            *slot = packed;
        }
    }
}
