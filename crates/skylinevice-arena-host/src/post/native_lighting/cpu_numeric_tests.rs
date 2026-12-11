//! Source-field oracles from contracts/cpu-numeric/fixtures.md; parent executes.
use super::test_inputs::{args, environment};
use super::*;
fn light(kind: u32) -> LightBytes {
    let mut l = LightBytes(Box::new([0; 976]));
    set(&mut l, 0x84, kind);
    set(&mut l, 0x40, 2f32.to_bits());
    set(&mut l, 0x33c, 1f32.to_bits());
    set(&mut l, 0x20, 1f32.to_bits());
    set(&mut l, 0x34, 1f32.to_bits());
    l
}
fn set(l: &mut LightBytes, at: usize, bits: u32) {
    l.0[at..at + 4].copy_from_slice(&bits.to_le_bytes());
}
fn bytes(n: &NumericLightN1) -> [u8; 512] {
    let words = n
        .words_00_2f
        .into_iter()
        .chain([n.scalar_30_u8])
        .chain(n.words_34_4b)
        .chain([n.scalar_4c_u8])
        .chain(n.words_50_5f)
        .chain([n.scalar_60_u8])
        .chain(n.words_64_1ff);
    let mut b = [0; 512];
    for (i, w) in words.enumerate() {
        b[4 * i..4 * i + 4].copy_from_slice(&w.to_le_bytes());
    }
    b
}
fn run(l: &LightBytes, a: &NumericArgs, e: &NumericEnvironment) -> [u8; 512] {
    assert!(
        numeric_capable(),
        "exact AVX2/FMA/F16C/BMI1/BMI2 native kernel required for this fixture"
    );
    bytes(&emit_numeric(l, a, e).unwrap())
}
fn word(b: &[u8; 512], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}
#[test]
fn numeric_scalars_are_unshifted_and_independent_of_unused_resource_holes() {
    for (v, want) in [
        (-1.0, 0),
        (-0.0, 0),
        (0.0, 0),
        (0.5, 128),
        (1.0, 255),
        (2.0, 255),
        (f32::NAN, 0),
    ] {
        let mut l = light(1);
        set(&mut l, 0x324, v.to_bits());
        let mut a = args();
        let e = environment();
        let n = run(&l, &a, &e);
        assert_eq!(word(&n, 0x30), want);
        a.unused = [0xff; 8];
        assert_eq!(run(&l, &a, &e), n, "unused holes must affect no byte");
    }
}
#[test]
fn numerical_axes_half_packing_and_kind_bits_follow_source() {
    for (kind, ty) in [(1, 0), (2, 1), (4, 2), (32, 3)] {
        let mut l = light(kind);
        for (at, value) in [
            (0x20, 1f32),
            (0x24, 2.0),
            (0x28, 4.0),
            (0x30, 0.5),
            (0x34, -1.0),
            (0x38, 0.0),
        ] {
            set(&mut l, at, value.to_bits());
        }
        let b = run(&l, &args(), &environment());
        assert_eq!(word(&b, 0x14), 0x40003c00);
        assert_eq!(word(&b, 0x20), 0xbc003800);
        assert_eq!(word(&b, 0x24) & 0xffff, 0);
        assert_eq!(word(&b, 0x18) & 0xffff, 0x4400);
        assert_eq!(word(&b, 0x18) >> 30, ty);
    }
}
#[test]
fn numeric_history_frame_halves_mode_and_aux_slots_are_real_inputs() {
    let mut l = light(1);
    set(&mut l, 0x3bc, 0xabcd1234);
    for slot in [-1, 0, 383] {
        for half in [0, 1] {
            for mode in [0u32, 1, 2] {
                let mut a = args();
                a.current_slot = slot;
                a.previous_slot = slot;
                a.aux_slot = slot;
                a.frame_half_index = half;
                a.resource_mode = mode;
                let b = run(&l, &a, &environment());
                assert_eq!((word(&b, 0x34) >> 16) & 511, (slot as u32) & 511);
                assert_eq!(word(&b, 0x54) & 511, (slot as u32) & 511);
                assert_eq!(
                    word(&b, 0x68) >> 16,
                    if half == 0 { 0x1234 } else { 0xabcd }
                );
                assert_eq!((word(&b, 0x10) >> 18) & 15, mode.wrapping_add(15) & 15);
                assert_eq!(&b[0x1c0..], [0u8; 64]);
                l.0[0x3c2] |= 4;
                let tail = run(&l, &a, &environment());
                assert_eq!(word(&tail, 0x1fc), (slot as u32).wrapping_add(2));
                l.0[0x3c2] &= !4;
            }
        }
    }
}
#[test]
fn all_plane_prefix_stops_store_the_sentinel_and_preserve_signed_zero_nan() {
    for stop in 0..=8 {
        for sign in [false, true] {
            let mut l = light(1);
            set(&mut l, 0x7c, 1 << 18);
            set(&mut l, 0x80, if sign { 16 } else { 0 });
            for i in 0..8 {
                for j in 0..8 {
                    let value = if j < 4 {
                        if i == stop {
                            if j % 2 == 0 { 0.0f32 } else { -0.0f32 }
                        } else if j == 0 {
                            1.0
                        } else {
                            0.0
                        }
                    } else {
                        (i * 8 + j) as f32
                    };
                    set(&mut l, 0xd0 + i * 32 + j * 4, value.to_bits());
                }
            }
            let b = run(&l, &args(), &environment());
            assert_eq!(b[0x3f], stop as u8);
            for i in 0..8 {
                for j in 0..8 {
                    let expected = if i <= stop {
                        l.u32(0xd0 + i * 32 + j * 4) ^ if sign { 0x80000000 } else { 0 }
                    } else {
                        0
                    };
                    assert_eq!(
                        word(&b, 0x90 + i * 32 + j * 4),
                        expected,
                        "stop={stop},plane={i},lane={j}"
                    );
                }
            }
        }
    }
    for lane in 0..4 {
        let mut l = light(1);
        set(&mut l, 0x7c, 1 << 18);
        set(&mut l, 0xd0 + lane * 4, 0x7fc12345);
        let b = run(&l, &args(), &environment());
        assert_eq!(b[0x3f], 1);
        assert_eq!(word(&b, 0x90 + lane * 4), 0x7fc12345);
    }
}
#[test]
fn absent_planes_preserve_first_sign_sentinel_and_zero_suffix() {
    for sign in [false, true] {
        let mut l = light(1);
        set(&mut l, 0x80, if sign { 16 } else { 0 });
        l.0[0xd0..0x1d0].fill(0xff);
        let b = run(&l, &args(), &environment());
        assert_eq!(b[0x3f], 0);
        for j in 0..8 {
            assert_eq!(word(&b, 0x90 + j * 4), if sign { 0x80000000 } else { 0 });
        }
        assert!(b[0xb0..0x190].iter().all(|b| *b == 0));
    }
}
#[test]
fn native_numeric_abi_keeps_exact_layout_and_bounds_fail_before_entry() {
    assert_eq!(size_of::<NumericEnvironment>(), 240);
    assert_eq!(align_of::<NumericEnvironment>(), 16);
    assert_eq!(size_of::<NumericArgs>(), 52);
    for n in [10, 255] {
        let mut a = args();
        a.frame_half_index = n;
        assert!(
            matches!(emit_numeric(&light(1),&a,&environment()),Err(NumericError::InvalidFrameHalf(x)) if x==n)
        );
    }
    assert!(matches!(
        emit_numeric(&light(99), &args(), &environment()),
        Err(NumericError::UnsupportedLightType(99))
    ));
}
#[test]
fn classified_tail_predicates_are_distinct_and_exact() {
    let mut l = light(1);
    set(&mut l, 0x7c, 8 | 0x10 | 0x400);
    assert!(classified_tail_gate(&l));
    l.0[0x3cb] = 4;
    assert!(!classified_tail_gate(&l));
    l.0[0x3cb] = 0;
    set(&mut l, 0x80, 0x800000);
    assert!(!classified_tail_gate(&l));
    set(&mut l, 0x7c, 0x400 | 0x10);
    assert!(!classified_tail_gate(&l));
    l.0[0x368] = 1;
    assert!(classified_tail_gate(&l));
    set(&mut l, 0x7c, 0x10);
    assert!(classified_tail_gate(&l));
    set(&mut l, 0x7c, 0);
    assert!(!classified_tail_gate(&l));
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
#[test]
fn native_numeric_kernel_has_static_windows_unwind_coverage() {
    #[repr(C)]
    struct RuntimeFunction {
        begin: u32,
        end: u32,
        unwind: u32,
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlLookupFunctionEntry(
            pc: u64,
            base: *mut u64,
            history: *mut core::ffi::c_void,
        ) -> *const RuntimeFunction;
    }
    let pc = sv_lighting_numeric_n1 as *const () as u64;
    let mut image = 0;
    // SAFETY: OS image lookup; the kernel's .pdata/.xdata are immutable linked
    // image data. This fixture does not execute the numerical kernel.
    let entry = unsafe { RtlLookupFunctionEntry(pc, &mut image, std::ptr::null_mut()) };
    assert!(!entry.is_null(), "kernel missing .pdata entry");
    let e = unsafe { &*entry };
    assert_eq!(image + u64::from(e.begin), pc);
    assert!(e.end > e.begin);
    let header =
        unsafe { std::slice::from_raw_parts((image + u64::from(e.unwind)) as *const u8, 4) };
    assert_eq!(header[0] & 7, 1);
    assert_eq!(header[1], 20);
    assert_eq!(header[2], 8);
    assert_eq!(header[3], 0);
    // ALLOC_LARGE(440), then six PUSH_NONVOL codes in reverse prologue order.
    let codes =
        unsafe { std::slice::from_raw_parts((image + u64::from(e.unwind) + 4) as *const u8, 16) };
    assert_eq!(
        codes,
        [
            20, 1, 55, 0, 13, 0x30, 12, 0xc0, 10, 0xd0, 8, 0xe0, 6, 0xf0, 1, 0x50
        ]
    );
}

#[cfg(target_arch = "x86_64")]
#[test]
fn native_numeric_preserves_mxcsr_controls_in_all_rounding_daz_ftz_modes() {
    unsafe fn read() -> u32 {
        let mut x = 0u32;
        unsafe {
            core::arch::asm!("stmxcsr [{p}]",p=in(reg)&mut x,options(nostack,preserves_flags));
        }
        x
    }
    unsafe fn write(x: u32) {
        unsafe {
            core::arch::asm!("ldmxcsr [{p}]",p=in(reg)&x,options(nostack,preserves_flags));
        }
    }
    struct Restore(u32);
    impl Drop for Restore {
        fn drop(&mut self) {
            unsafe { write(self.0) }
        }
    }
    let original = unsafe { read() };
    let _restore = Restore(original);
    for rounding in 0..4 {
        for tiny in 0..4 {
            let requested = (original & !0xe07f)
                | 0x1f80
                | (rounding << 13)
                | ((tiny & 1) << 6)
                | ((tiny >> 1) << 15);
            unsafe { write(requested) };
            let _ = run(&light(1), &args(), &environment());
            assert_eq!(unsafe { read() } & 0xffc0, requested & 0xffc0);
        }
    }
}
