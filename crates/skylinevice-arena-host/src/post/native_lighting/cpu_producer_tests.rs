//! ABI/transport witnesses, not a surrogate sorting algorithm or parity oracle.
//! Exact permutation/NaN/max visitation uses the original primitive in production.
use super::super::light_numeric::test_inputs;
use super::super::light_resources::{ObjectView, Resource2Snapshot};
use super::*;
use std::cell::RefCell;
thread_local! { static CALLS: RefCell<Vec<(usize,usize,u32,[f32;4],[f32;4])>>=const {RefCell::new(Vec::new())}; }
unsafe extern "sysv64" fn witness(
    begin: *mut SortRow,
    end: *mut SortRow,
    ideal: usize,
    c: SortClosure,
) {
    // SAFETY: this test is called with one original caller-owned slice.
    let n = unsafe { end.offset_from(begin) } as usize;
    CALLS.with_borrow_mut(|calls| {
        calls.push((
            n,
            ideal,
            unsafe { *c.running_max }.to_bits(),
            c.axis,
            c.origin,
        ))
    });
}
unsafe extern "sysv64" fn reverse_transport(
    begin: *mut SortRow,
    end: *mut SortRow,
    ideal: usize,
    c: SortClosure,
) {
    unsafe {
        witness(begin, end, ideal, c);
        std::slice::from_raw_parts_mut(begin, end.offset_from(begin) as usize).reverse();
    }
}
#[derive(Default)]
struct Owner;
impl SourceResources<()> for Owner {
    fn lookup_resident(&mut self, _: u32, _: u64) -> Result<bool, ResourceError> {
        Ok(true)
    }
    fn resolve_view(&mut self, _: u64) -> Result<ObjectView<()>, ResourceError> {
        Err(ResourceError::WrongResourceDomain)
    }
    fn resource2_snapshot(&mut self) -> Result<Resource2Snapshot<()>, ResourceError> {
        Ok(Resource2Snapshot {
            frame: FrameIdentity {
                view: 7,
                selected_scene_row: 90,
                publication: 8,
            },
            scene_identity: 0,
            scene_publication: 0,
            enabled_bits: 0,
            scene_present: false,
            base_published: false,
            scheduler_buffer_indices: [0; 2],
            override_rows: vec![],
            slots: vec![],
        })
    }
}
#[derive(Default)]
struct Helpers {
    slots: Vec<(u32, bool)>,
}
impl CpuHelpers for Helpers {
    fn engine_slot(&mut self, i: u32, b: bool) -> Result<i32, PrepareError> {
        self.slots.push((i, b));
        Ok(9)
    }
    fn proxy_inputs(&mut self, _: u32, _: &LightBytes) -> Result<ProxyInputs, PrepareError> {
        Ok(ProxyInputs {
            radius: 1.0,
            sincos: Some([0.0, 1.0]),
            viewport_default_lane1: 1.0,
        })
    }
}
fn light(kind: u32) -> LightBytes {
    let mut l = LightBytes(Box::new([0; 976]));
    set(&mut l, 0x84, kind);
    set(&mut l, 0x33c, 1f32.to_bits());
    l
}
fn set(l: &mut LightBytes, n: usize, value: u32) {
    l.0[n..n + 4].copy_from_slice(&value.to_le_bytes());
}
fn inputs<'a>(lights: &'a [LightBytes], indices: &'a [u16]) -> GatherInputs<'a> {
    static ZERO: [u32; 12] = [0; 12];
    GatherInputs {
        frame: FrameIdentity {
            view: 7,
            selected_scene_row: 90,
            publication: 8,
        },
        update_thread_buffer_index: 0x100000007,
        buffered_bank: 1,
        reverse_indices: indices,
        lights,
        source_bit_a: &ZERO,
        source_bit_b: &ZERO,
        flags_gate_u32: 0,
        source_flags: &[],
        flags_mode_byte: 0,
        override_mode_byte: 0,
        override_bits: &ZERO,
        separate_flag_bits: &ZERO,
        aux_words: &[],
        numeric_environment: test_inputs::environment(),
        camera: Camera {
            axis: [0.0, 0.0, 1.0, 0.0],
            origin: [0.0; 4],
        },
    }
}
fn gather(lights: &[LightBytes], indices: &[u16], sort: StockCpuSort) -> SortedGather<()> {
    let input = inputs(lights, indices);
    let mut interval = ();
    // Test ABI witness deliberately has no live title/global accesses.
    let mut borrow = unsafe { ProducerBorrow::new(sort, &input, &mut interval) };
    gather_and_sort(&mut borrow, &mut Owner, &mut Helpers::default()).unwrap()
}
#[test]
fn sysv_aggregate_budget_and_empty_singleton_seed() {
    CALLS.with_borrow_mut(Vec::clear);
    for n in [0, 1, 32, 33, 41, 42, 384] {
        let lights = (0..n).map(|_| light(1)).collect::<Vec<_>>();
        let indices = (0..n as u16).collect::<Vec<_>>();
        let result = gather(&lights, &indices, witness);
        assert_eq!(result.lights.len(), n);
        let call = CALLS.with_borrow(|c| c.last().copied().unwrap());
        assert_eq!((call.0, call.1), (n, n));
        assert_eq!(call.2, 1f32.to_bits());
        assert_eq!(call.3, [0.0, 0.0, 1.0, 0.0]);
        assert_eq!(call.4, [0.0; 4]);
    }
}
#[test]
fn singleton_prefold_preserves_nan_and_z_plus_radius() {
    let mut l = light(4);
    set(&mut l, 8, 10f32.to_bits());
    set(&mut l, 0x40, 2f32.to_bits());
    set(&mut l, 0x70, 6f32.to_bits());
    let r = gather(&[l.clone()], &[0], witness);
    assert_eq!(r.maximum, 15.0);
    set(&mut l, 8, f32::NAN.to_bits());
    let r = gather(&[l], &[0], witness);
    assert!(r.maximum.is_nan());
}
#[test]
fn ties_signed_zero_and_nan_transport_keeps_distinct_ordinals() {
    let mut lights = vec![light(1); 42];
    for (i, l) in lights.iter_mut().enumerate() {
        set(l, 8, [0f32, -0f32, f32::NAN, 1f32][i % 4].to_bits());
    }
    let ids = (0..42u16).collect::<Vec<_>>();
    // The witness only exercises transport: no total_cmp, ID tie-breaker, or
    // claim that reversing is the original introsort's permutation.
    let r = gather(&lights, &ids, reverse_transport);
    assert_eq!(
        r.lights.iter().map(|l| l.title_index).collect::<Vec<_>>(),
        (0..42).collect::<Vec<_>>()
    );
    for (i, l) in r.lights.iter().enumerate() {
        assert_eq!(l.light.u32(8), lights[i].u32(8));
    }
}
#[test]
fn reverse_filter_capacity_and_source_flags() {
    let mut lights = vec![light(1); 384];
    set(&mut lights[4], 0x84, 99);
    let ids = (0..384u16).collect::<Vec<_>>();
    let mut input = inputs(&lights, &ids);
    let mut flags = vec![0; 384];
    flags[2] = 1;
    flags[3] = 0x00400001;
    input.source_flags = &flags;
    input.flags_gate_u32 = 7;
    input.flags_mode_byte = 1;
    let mut interval = ();
    let mut borrow = unsafe { ProducerBorrow::new(witness, &input, &mut interval) };
    let r = gather_and_sort(&mut borrow, &mut Owner, &mut Helpers::default()).unwrap();
    let actual = r.lights.iter().map(|l| l.title_index).collect::<Vec<_>>();
    assert_eq!(actual[0], 383);
    assert!(!actual.contains(&2));
    assert!(actual.contains(&3));
    assert!(!actual.contains(&4));
    let repeated = vec![0u16; 500];
    assert_eq!(gather(&[light(1)], &repeated, witness).lights.len(), 384);
}
#[test]
fn slot_helper_receives_independent_b_bit_only_on_original_gate() {
    let mut lights = vec![light(1); 2];
    set(&mut lights[0], 0x7c, 0x40);
    set(&mut lights[0], 0x340, 1);
    let ids = [0, 1];
    let mut input = inputs(&lights, &ids);
    input.source_bit_a = &[0];
    input.source_bit_b = &[1];
    let mut interval = ();
    let mut borrow = unsafe { ProducerBorrow::new(witness, &input, &mut interval) };
    let mut helpers = Helpers::default();
    let r = gather_and_sort(&mut borrow, &mut Owner, &mut helpers).unwrap();
    assert_eq!(helpers.slots, [(0, true)]);
    assert!(!r.lights[1].source_bit_a);
    assert!(r.lights[1].lookup_a2);
}
#[test]
fn empty_publication_and_numeric_failure_never_flip_history() {
    let mut history = LightHistory::new();
    let empty = prepare_batch(gather(&[], &[], witness), &history, vec![]).unwrap();
    assert_eq!(empty.depth_bins_and_footer.len(), 0x1002);
    assert_eq!(empty.numeric.len(), 0);
    assert_eq!(&empty.depth_bins_and_footer[4096..], &[0, 0x3c]);
    history.commit(empty.history).unwrap();
    assert_eq!(history.version(), 1);
    let mut invalid = gather(&[light(1)], &[0], witness);
    invalid.lights[0].light.0[0x84..0x88].copy_from_slice(&99u32.to_le_bytes());
    let result = prepare_batch(invalid, &history, vec![]);
    assert!(matches!(
        result,
        Err(PrepareError::Numeric(NumericError::UnsupportedLightType(
            99
        )))
    ));
    assert_eq!(history.version(), 1);
    assert_eq!(history.count(), 0);
}
#[test]
fn out_of_range_source_never_calls_sort() {
    CALLS.with_borrow_mut(Vec::clear);
    let lights = [light(1)];
    let ids = [1];
    let input = inputs(&lights, &ids);
    let mut interval = ();
    let mut borrow = unsafe { ProducerBorrow::new(witness, &input, &mut interval) };
    assert!(matches!(
        gather_and_sort(&mut borrow, &mut Owner, &mut Helpers::default()),
        Err(PrepareError::SourceRange {
            field: "light array",
            ..
        })
    ));
    CALLS.with_borrow(|c| assert!(c.is_empty()));
}

#[test]
fn deferred_args_use_transaction_slots_not_source_index_or_engine_slot() {
    let mut ls = vec![light(1); 2];
    set(&mut ls[0], 0x340, 77);
    set(&mut ls[1], 0x340, 77);
    for l in &mut ls {
        set(l, 0x80, 2);
        set(l, 0x30c, 0x1234);
        set(l, 0x7c, 0x1000);
        set(l, 0x338, 1f32.to_bits());
    }
    let history = LightHistory::new();
    let g = gather(&ls, &[0, 1], witness);
    let s = &g.lights[0];
    let sorted = SortedLight {
        z_minus_r: 0.0,
        z_plus_r: 1.0,
        flags124: s.light.u32(0x7c),
        scalar338: 1.0,
        byte3c2: 0,
        key: 77,
        engine_slot: 9,
        override_p: true,
        flags128: 2,
        aux_word: 17,
    };
    let tx = history
        .prepare(&SortedWorklistInput {
            max_z_plus_r: 1.0,
            lights: &[sorted],
        })
        .unwrap();
    let a = deferred_numeric_args(s, &sorted, tx.outputs().slots[0]);
    assert_eq!(a.current_slot, 0);
    assert_eq!(a.engine_slot, -1);
    assert_eq!(a.previous_slot, -1);
    assert_eq!(a.aux_slot, 17);
    assert_eq!(a.light_lane_30c, 0x1234);
    assert_eq!(a.source_bit1, 1);
    assert_eq!(a.depth_bin_gate, 1);
    assert_eq!(
        [
            a.alternate_scalar,
            a.caller_zero_2b,
            a.frame_half_index,
            a.unscaled_radius
        ],
        [0; 4]
    );
    assert_eq!(history.version(), 0);
}
#[test]
fn nonempty_batch_prepares_all_outputs_and_never_commits_history_early() {
    if !light_numeric::numeric_capable() {
        // explicit expected native capability error
        let h = LightHistory::new();
        assert!(matches!(
            prepare_batch(gather(&[light(1)], &[0], witness), &h, vec![]),
            Err(PrepareError::Numeric(NumericError::UnsupportedCpuFeatures))
        ));
        return;
    }
    let ls = [light(1), light(2), light(4), light(32)];
    let h = LightHistory::new();
    let b = prepare_batch(gather(&ls, &[0, 1, 2, 3], witness), &h, vec![]).unwrap();
    assert_eq!(b.numeric.len(), 4);
    assert_eq!(b.resources.len(), 4);
    assert_eq!(
        b.proxies.iter().map(Vec::len).collect::<Vec<_>>(),
        [1, 1, 1, 1]
    );
    assert_eq!(b.depth_bins_and_footer.len(), 0x1002);
    assert_eq!(h.version(), 0);
    assert_eq!(h.parity(), 0);
    h.abort(b.history);
    assert_eq!(h.version(), 0);
}
#[test]
fn mixed_camera_numerical_snapshot_is_rejected_before_original_sort() {
    CALLS.with_borrow_mut(Vec::clear);
    let ls = [light(1)];
    let ids = [0];
    let mut i = inputs(&ls, &ids);
    i.numeric_environment.camera_origin[0] = -0.0;
    let mut interval = ();
    let mut b = unsafe { ProducerBorrow::new(witness, &i, &mut interval) };
    assert!(matches!(
        gather_and_sort(&mut b, &mut Owner, &mut Helpers::default()),
        Err(PrepareError::SourceRange {
            field: "camera/environment snapshot",
            ..
        })
    ));
    CALLS.with_borrow(|c| assert!(c.is_empty()));
}

#[test]
fn scene_snapshot_is_acquired_once_for_all_lights_and_gate_copy_is_coherent() {
    struct Counting {
        calls: usize,
        gate: u8,
    }
    impl SourceResources<()> for Counting {
        fn lookup_resident(&mut self, _: u32, _: u64) -> Result<bool, ResourceError> {
            Ok(true)
        }
        fn resolve_view(&mut self, _: u64) -> Result<ObjectView<()>, ResourceError> {
            Err(ResourceError::WrongResourceDomain)
        }
        fn resource2_snapshot(&mut self) -> Result<Resource2Snapshot<()>, ResourceError> {
            self.calls += 1;
            let mut s = Owner.resource2_snapshot()?;
            s.enabled_bits = self.gate;
            Ok(s)
        }
    }
    let ls = vec![light(1); 42];
    let ids = (0..42).collect::<Vec<u16>>();
    let input = inputs(&ls, &ids);
    let mut interval = ();
    let mut b = unsafe { ProducerBorrow::new(witness, &input, &mut interval) };
    let mut o = Counting { calls: 0, gate: 0 };
    let g = gather_and_sort(&mut b, &mut o, &mut Helpers::default()).unwrap();
    assert_eq!(g.lights.len(), 42);
    assert_eq!(o.calls, 1);
    let mut o = Counting { calls: 0, gate: 1 };
    assert!(matches!(
        gather_and_sort(&mut b, &mut o, &mut Helpers::default()),
        Err(PrepareError::Resource(ResourceError::PublicationMismatch))
    ));
    assert_eq!(o.calls, 1);
}
