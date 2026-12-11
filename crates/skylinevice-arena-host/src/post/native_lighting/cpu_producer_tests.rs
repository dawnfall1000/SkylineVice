//! ABI/transport witnesses, not a surrogate sorting algorithm or parity oracle.
//! Exact permutation/NaN/max visitation uses the original primitive in production.
use super::super::light_resources::{ObjectView, ResourceLease};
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
    fn resource2(&mut self, _: &LightBytes) -> Result<Option<ResourceLease<()>>, ResourceError> {
        Ok(None)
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
    let result = prepare_batch(gather(&[light(1)], &[0], witness), &history, vec![]);
    assert!(matches!(
        result,
        Err(PrepareError::Numeric(
            NumericError::UnimplementedC90510NumericTranslation
        ))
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
