//! 062D923F..062D9BEA builds a local camera for the six patch planes.
//! 062CE2BA builds a separate axis-1 camera for worker activation.
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use anyhow::{Context, Result};

#[repr(C, align(32))]
pub(super) struct Local([u32; 0x730 / 4]);

pub(super) fn source(m: &dyn TitleMemory) -> Result<usize> {
    let index = m.u32_at(m.global(0x0E6B_6FEC))? as i32;
    m.global(0x0DCC_8350)
        .checked_add_signed(index as isize * 0x730)
        .context("water camera address")
}

const ONE: u32 = 1f32.to_bits();
fn identity() -> [u32; 16] {
    std::array::from_fn(|i| if i % 5 == 0 { ONE } else { 0 })
}

impl Local {
    fn copy(m: &dyn TitleMemory, at: usize) -> Result<Box<Self>> {
        let mut c = Box::new(Self([0; 0x730 / 4]));
        // SAFETY: u32 accepts every bit pattern. Exclude tail alignment padding.
        let bytes = unsafe { std::slice::from_raw_parts_mut(c.0.as_mut_ptr().cast(), 0x730) };
        m.read(at, bytes)?;
        Ok(c)
    }
    pub(super) fn ptr(&mut self) -> usize {
        self.0.as_mut_ptr() as usize
    }
    fn matrix(&self, off: usize) -> [u32; 16] {
        std::array::from_fn(|i| self.0[off / 4 + i])
    }
    fn set(&mut self, off: usize, v: &[u32]) {
        self.0[off / 4..off / 4 + v.len()].copy_from_slice(v);
    }
    fn reset(&mut self) {
        let id = identity();
        for row in self.0[..0x400 / 4].chunks_exact_mut(16) {
            row.copy_from_slice(&id);
        }
        // 062D954A multiplies the rounded zero by -32. INSERTPS
        // clears lane 2 and takes lane 3 from the packed integers.
        for off in [0x400, 0x470, 0x480] {
            self.set(off, &[0x80000000, 0x80000000, 0, 0]);
        }
        self.0[0x640 / 4..0x6c0 / 4].fill(0);
        self.set(0x6c0, &[u32::MAX, u32::MAX, 0]);
        self.0[0x6cc / 4] &= !255;
        for off in [0x6d0, 0x6e0] {
            self.set(off, &[0, ONE, 60f32.to_bits(), 0]);
        }
        self.set(0x6f0, &[ONE, ONE]);
        self.0[0x6f8 / 4..0x714 / 4].fill(0);
        self.0[0x714 / 4] = (self.0[0x714 / 4] & 0xff000000) | 0x010001;
    }
    fn planes(&self) -> [[u32; 4]; 6] {
        std::array::from_fn(|column| {
            std::array::from_fn(|row| self.0[0x5c0 / 4 + (column / 4) * 16 + row * 4 + column % 4])
        })
    }
    fn orthographic(&mut self) {
        let f = |off: usize| f32::from_bits(self.0[off / 4]);
        let (left, right, top, bottom) = (f(0x550), f(0x554), f(0x558), f(0x55c));
        let z = 1. / (f(0x6d4) - f(0x6d0));
        let projection = [
            2. / (right - left),
            0.,
            0.,
            0.,
            0.,
            2. / (top - bottom),
            0.,
            0.,
            f(0x6f8),
            f(0x6fc),
            z,
            0.,
            (left + right) / (left - right),
            (bottom + top) / (bottom - top),
            z * f(0x6d4),
            1.,
        ]
        .map(f32::to_bits);
        self.set(0x80, &projection);
        self.set(0x2c0, &projection);
    }
}

// These are the title's CPU matrix producers. In the staged PE the only
// changed instructions on the local paths are FS loads. Each publication
// tail checks TLS active-camera identity, so never activate the scratch
// object until all its CPU transforms have finished.
unsafe fn derive(m: &ImageMemory, p: usize) {
    for va in [0x0195_9C50, 0x0195_A3D0] {
        // SAFETY: live worker, aligned writable local camera, SysV64 ABI.
        let f: unsafe extern "sysv64" fn(usize) = unsafe { std::mem::transmute(m.global(va)) };
        unsafe { f(p) };
    }
}

pub(super) fn build_planes(m: &ImageMemory) -> Result<[[u32; 4]; 6]> {
    let at = source(m)?;
    let mut c = Local::copy(m, at)?;
    let p = c.ptr();
    // SAFETY: T0 runs on a mapped title worker. This 730h camera copy
    // remains alive and distinct from the active camera throughout.
    unsafe {
        let evaluate: unsafe extern "sysv64" fn(usize, f32, f32) =
            std::mem::transmute(m.global(0x0196_3F50));
        evaluate(p, 0., 0.);
    }
    let projection = c.matrix(0x80);
    let mut view = c.matrix(0xc0);
    for i in 0..4 {
        let origin = if i == 3 {
            0.
        } else {
            m.f32_at(at + 0xf0 + i * 4)?
        };
        view[12 + i] = (f32::from_bits(view[12 + i]) - origin).to_bits();
    }
    c.reset();
    let mut viewport = identity();
    viewport[15] = 0;
    // SAFETY: both matrix inputs span four vectors. The temporary
    // camera is still private, including on the derived update path.
    unsafe {
        let init: unsafe extern "sysv64" fn(usize, *const u32) =
            std::mem::transmute(m.global(0x0196_78A0));
        let transform: unsafe extern "sysv64" fn(usize, *const u32, u32) =
            std::mem::transmute(m.global(0x0196_9FC0));
        init(p, viewport.as_ptr());
        c.0[0x714 / 4] = (c.0[0x714 / 4] & 0xffff0000) | 0x101;
        c.set(0x80, &projection);
        c.set(0x2c0, &projection);
        derive(m, p);
        transform(p, view.as_ptr(), 0);
    }
    Ok(c.planes())
}

pub(super) fn worker(m: &ImageMemory, at: usize) -> Result<Box<Local>> {
    let mut c = Local::copy(m, at)?;
    c.0[0x6cc / 4] = (c.0[0x6cc / 4] & !255) | 1;
    let p = c.ptr();
    if c.0[0x714 / 4] & 255 == 1 {
        // SAFETY: 062CE328 supplies a private copy before activation.
        unsafe {
            let update: unsafe extern "sysv64" fn(usize) =
                std::mem::transmute(m.global(0x0196_C4A0));
            update(p);
        }
    } else {
        c.orthographic();
        // SAFETY: 062CECBE and 062CECCA use this same local copy.
        unsafe { derive(m, p) };
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn planes_follow_the_two_transposed_camera_blocks() {
        let mut c = Local(std::array::from_fn(|i| i as u32 * 4));
        let planes = c.planes();
        assert_eq!(planes[0], [0x5c0, 0x5d0, 0x5e0, 0x5f0]);
        assert_eq!(planes[5], [0x604, 0x614, 0x624, 0x634]);
        c.reset();
        assert_eq!(c.matrix(0x3c0), identity());
        assert_eq!(c.planes(), planes);
        assert_eq!(c.0[0x714 / 4], 0x10001);
    }
    #[test]
    fn alternate_projection_preserves_offsets_and_duplicates_the_matrix() {
        let mut c = Local([0; 0x730 / 4]);
        c.set(0x550, &[-1., 3., 5., 1.].map(f32::to_bits));
        c.set(0x6d0, &[1., 5.].map(f32::to_bits));
        c.set(0x6f8, &[1, 2]);
        c.orthographic();
        assert_eq!(c.matrix(0x80), c.matrix(0x2c0));
        assert_eq!(&c.matrix(0x80)[8..10], &[1, 2]);
        assert_eq!(
            &c.matrix(0x80)[12..],
            &[-0.5, -1.5, 1.25, 1.].map(f32::to_bits)
        );
    }
}
