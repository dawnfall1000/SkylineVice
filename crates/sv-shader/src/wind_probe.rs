//! Opt-in 0-6682 mesh probe. The host relocates this private binding separately
//! from the reflected title resources and supplies one four-word row per captured lane.
use crate::builder::{Builder, builtin, deco, op, sc};
use crate::ctx::Ctx;

const KEY: &str = "wind_lane_buffer";
const LANES: u32 = crate::ngg::mesh_lower::LANES;
const _: () = assert!(LANES == 128);
const WORDS_PER_LANE: u32 = 4;

/// Number of X workgroups captured at Y = Z = 0 per draw.
pub const WIND_PROBE_GROUPS: u32 = 6;
/// Per-draw storage capacity in u32 words, including the progress word per lane.
pub const WIND_PROBE_WORDS: usize = (WIND_PROBE_GROUPS * LANES * WORDS_PER_LANE) as usize;

fn capture_group(b: &mut Builder, x: u32) -> u32 {
    let limit = b.ku(WIND_PROBE_GROUPS);
    b.ucmp(op::U_LESS_THAN, x, limit)
}

fn buffer(cx: &mut Ctx<'_>) -> u32 {
    if let Some(var) = cx.scratch.get(KEY) {
        return *var.downcast_ref::<u32>().expect("wind probe buffer id");
    }
    let b = &mut cx.b;
    let words = b.runtime_array(b.t_u32, 4);
    let block = b.struct_ty(&[words]);
    b.decorate(block, deco::BLOCK, &[]);
    b.member_decorate(block, 0, deco::OFFSET, &[0]);
    let var = b.global_var(sc::STORAGE_BUFFER, block);
    b.decorate(var, deco::DESCRIPTOR_SET, &[0]);
    b.decorate(var, deco::BINDING, &[crate::WIND_PROBE_BINDING]);
    cx.scratch.insert(KEY, Box::new(var));
    var
}

pub(crate) fn emit(cx: &mut Ctx<'_>, pc: u32) {
    let at_bound = match pc {
        0x19c4 => true,  // immediately after v71 = v15 & 255
        0x1f6c => false, // wave exit, possibly with empty EXEC
        _ => return,
    };
    let out = buffer(cx);
    let (t, v3, boolean) = (cx.b.t_u32, cx.b.t_v3u, cx.b.t_bool);
    let group = cx.builtin_var(builtin::WORKGROUP_ID, sc::INPUT, v3);
    let local = cx.builtin_var(builtin::LOCAL_INVOCATION_INDEX, sc::INPUT, t);
    let wg = cx.b.load(v3, group);
    let [x, y, z] = [0, 1, 2].map(|i| cx.b.emit(op::COMPOSITE_EXTRACT, t, &[wg, i]));
    let zero = cx.b.ku(0);
    let in_range = capture_group(&mut cx.b, x);
    let yz = cx.b.bin(op::BITWISE_OR, y, z);
    let first_row = cx.b.ucmp(op::I_EQUAL, yz, zero);
    let mut record = cx.b.emit(op::LOGICAL_AND, boolean, &[in_range, first_row]);
    if let Some(entered) = cx.wave_block_guard {
        record = cx.b.emit(op::LOGICAL_AND, boolean, &[record, entered]);
    }
    if at_bound {
        let active = cx.lane_active();
        record = cx.b.emit(op::LOGICAL_AND, boolean, &[record, active]);
    }

    let (write, merge) = (cx.b.id(), cx.b.id());
    cx.b.selection_merge(merge);
    cx.b.cond_branch(record, write, merge);
    cx.b.label(write);
    let lanes = cx.b.ku(LANES);
    let base = cx.b.bin(op::I_MUL, x, lanes);
    let lane = cx.b.load(t, local);
    let row = cx.b.bin(op::I_ADD, base, lane);
    let stride = cx.b.ku(WORDS_PER_LANE);
    let start = cx.b.bin(op::I_MUL, row, stride);
    let exit_progress = cx.b.ku(2);
    let values = if at_bound {
        Some([cx.v(73), cx.v(15), cx.v(71), cx.b.ku(1)])
    } else {
        None
    };
    let mut store = |offset, value| {
        let k = cx.b.ku(offset);
        let index = cx.b.bin(op::I_ADD, start, k);
        let ptr = cx.b.ptr_to(sc::STORAGE_BUFFER, t, out, &[zero, index]);
        // MemoryAccess Volatile keeps the intermediate progress store observable.
        // Device loss still gives no guarantee of host visibility.
        cx.b.emit_void(op::STORE, &[ptr, value, 1]);
    };
    if let Some(words) = values {
        for (i, value) in words.into_iter().enumerate() {
            store(i as u32, value);
        }
    } else {
        store(3, exit_progress);
    }
    cx.b.branch(merge);
    cx.b.label(merge);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixth_group_last_lane_ends_at_draw_boundary() {
        let start = |x, lane| ((x * LANES + lane) * WORDS_PER_LANE) as usize;
        assert_eq!(start(2u32, 0u32), 1024);
        assert_eq!(start(5, 127), 3068);
        assert_eq!(start(5, 127) + 4, WIND_PROBE_WORDS);
        assert_eq!(start(6, 0), WIND_PROBE_WORDS);
    }

    #[test]
    fn group_cap_is_exclusive_and_independent_of_exit_progress() {
        let mut b = Builder::new();
        let x = b.id();
        let six = b.ku(6);
        let at = b.body.len();
        let predicate = capture_group(&mut b, x);
        let instruction = &b.body[at..];
        assert_eq!(instruction[0] as u16, op::U_LESS_THAN);
        assert_eq!(&instruction[1..], &[b.t_bool, predicate, x, six]);
    }
}
