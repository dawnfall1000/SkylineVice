//! 062D923F..062D9BEA builds a local camera for the six patch planes.
//! 062CE2BA builds a separate axis-1 camera for worker activation.
//! 0369F442..0369F4D3 and 0195B800 build the row 19 water viewport camera.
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

    fn water_viewport_projection(&mut self, position: [f32; 2]) {
        self.reset();
        self.0[0x714 / 4] &= !255;
        // 0369F488..0369F4BA snaps the lower corner down to a quarter unit.
        let [x, y] = position.map(|v| v.mul_add(4., -128.).floor() * 0.25);
        let (right, bottom) = (x + 64., y + 64.);
        self.set(0x550, &[x, right, y, bottom].map(f32::to_bits));
        let (near, far) = (-10f32, 100f32);
        self.set(0x6d0, &[near, far].map(f32::to_bits));
        // 0195BD47..0195BDDB uses the packed scale directly and reverses
        // the depth denominator relative to the patch worker projection.
        let z = 1. / (near - far);
        let mut projection = identity();
        projection[0] = (2f32 / 64.).to_bits();
        projection[5] = (-2f32 / 64.).to_bits();
        projection[10] = z.to_bits();
        projection[12] = ((right + x) / (x - right)).to_bits();
        projection[13] = ((y + bottom) / (bottom - y)).to_bits();
        projection[14] = (z * near).to_bits();
        self.set(0x80, &projection);
        self.set(0x2c0, &projection);
    }

    fn water_viewport_extent(&mut self, m: &dyn TitleMemory, view: usize) -> Result<()> {
        let texture = m.u64_at(view + 8)? as usize;
        let mip = (m.u8_at(view + 0x12)? >> 1) & 15;
        let [w, h] = [m.u16_at(texture + 0x38)?, m.u16_at(texture + 0x3a)?]
            .map(|v| i32::from((v >> mip).max(1)));
        self.set(
            0x718,
            &[0., 0., w as f32, h as f32, 0., 1.].map(f32::to_bits),
        );
        // 0195BEB2 negates before the arithmetic shift for odd heights.
        // The derived third row at +220 stays untouched.
        let (cx, cy) = ((w >> 1) as f32, (h >> 1) as f32);
        self.set(0x200, &[cx.to_bits(), 0, 0, 0]);
        self.set(0x210, &[0, ((-h >> 1) as f32).to_bits(), 0, 0]);
        self.set(0x230, &[cx.to_bits(), cy.to_bits(), 0, ONE]);
        Ok(())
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

pub(super) fn viewport(m: &ImageMemory, view: usize) -> Result<Box<Local>> {
    let source = m.global_ptr(0x0BF6_9318)?;
    anyhow::ensure!(source != 0, "missing water viewport origin");
    let mut camera = Box::new(Local([0; 0x730 / 4]));
    camera.water_viewport_projection([m.f32_at(source + 0x90)?, m.f32_at(source + 0x94)?]);
    // SAFETY: 0195BDE4..0195BDEC runs on the T0 worker before the private
    // 730h camera enters TLS. The box remains live through both calls.
    unsafe { derive(m, camera.ptr()) };
    camera.water_viewport_extent(m, view)?;
    // 0195C2EF supplies a default affine transform. Run the stock CPU
    // transform before publishing the local camera so 01967AFB returns
    // before console allocation. Native activation then publishes T/P/K.
    if camera.0[0x714 / 4] & 0xff00 == 0 {
        let mut transform = identity();
        transform[15] = 0;
        // SAFETY: local is distinct from the TLS camera, and both buffers
        // live through the synchronous SysV64 worker call.
        unsafe {
            let activate: unsafe extern "sysv64" fn(usize, *const u32) =
                std::mem::transmute(m.global(0x0196_78A0));
            activate(camera.ptr(), transform.as_ptr());
        }
        camera.0[0x714 / 4] |= 0x100;
    }
    Ok(camera)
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
    fn viewport_snaps_down_and_uses_the_row_19_depth_projection() {
        let mut c = Local([0; 0x730 / 4]);
        c.water_viewport_projection([-0.01, 1.45]);
        assert_eq!(
            &c.0[0x550 / 4..0x560 / 4],
            &[-32.25, 31.75, -30.75, 33.25].map(f32::to_bits)
        );
        assert_eq!(c.0[0x714 / 4], 0x10000);
        assert_eq!(c.matrix(0x80), c.matrix(0x2c0));
        let z = -1f32 / 110.;
        assert_eq!(
            c.matrix(0x80).map(f32::from_bits),
            [
                1. / 32.,
                0.,
                0.,
                0.,
                0.,
                -1. / 32.,
                0.,
                0.,
                0.,
                0.,
                z,
                0.,
                0.5 / 64.,
                2.5 / 64.,
                -10. * z,
                1.,
            ]
        );
    }

    #[test]
    fn viewport_selects_mip_and_rounds_negative_half_height_down() -> Result<()> {
        let mut m = crate::native_geometry::title_mem::FakeMemory::default();
        m.put_u64(0x1008, 0x2000)?;
        m.put_u32(0x2038, 23 | (15 << 16))?;
        m.put_u8(0x1012, 0xe5)?;
        let mut c = Local([0; 0x730 / 4]);
        c.set(0x220, &[1, 2, 3, 4]);
        c.water_viewport_extent(&m, 0x1000)?;
        assert_eq!(
            &c.0[0x718 / 4..],
            &[0., 0., 5., 3., 0., 1.].map(f32::to_bits)
        );
        let matrix = c.matrix(0x200);
        assert_eq!(matrix[0], 2f32.to_bits());
        assert_eq!(matrix[5], (-2f32).to_bits());
        assert_eq!(&matrix[8..12], &[1, 2, 3, 4]);
        assert_eq!(&matrix[12..], &[2., 1., 0., 1.].map(f32::to_bits));
        m.put_u8(0x1012, 0xff)?;
        c.water_viewport_extent(&m, 0x1000)?;
        assert_eq!(&c.0[0x720 / 4..0x728 / 4], &[ONE, ONE]);
        Ok(())
    }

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
