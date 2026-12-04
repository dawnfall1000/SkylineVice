//! Exact logical compute waves without a dependency on native subgroup size or packing.
//!
//! The source partitions X-major local invocations into consecutive waves. Each
//! wave owns its scratch range and has its own scalar state and EXEC. Vulkan
//! workgroup barriers, unlike RDNA scalar branches, must rendezvous *all* waves.
use crate::api::{Stage, StageInput};
use crate::builder::{Builder, builtin, op, sc};
use crate::cfg::{Cfg, Term};
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst};
use anyhow::{Result, ensure};

pub(crate) fn width(wave32: bool) -> u32 {
    if wave32 { 32 } else { 64 }
}

/// The minimum Vulkan limit is not assumed to be the runtime device limit. Bound
/// the NEW shared allocation and scheduling to normal RDNA2 workgroups, without
/// rewriting the source LocalSize or inventing workgroup metadata.
pub(crate) fn geometry(input: &StageInput<'_>) -> Result<(u32, u32)> {
    ensure!(
        input.stage == Stage::Compute,
        "workgroup transport is compute-only"
    );
    let workgroup = input
        .compute
        .as_ref()
        .map(|c| c.workgroup)
        .ok_or_else(|| anyhow::anyhow!("missing compute workgroup dimensions"))?;
    let lanes = workgroup
        .into_iter()
        .try_fold(1, u32::checked_mul)
        .unwrap_or(0);
    ensure!(
        (1..=1024).contains(&lanes),
        "invalid RDNA2 workgroup dimensions {workgroup:?}"
    );
    let width = width(input.wave32);
    ensure!(
        lanes <= width || lanes % width == 0,
        "no exact multi-wave schedule for {lanes} invocations with a partial Wave{width} tail"
    );
    Ok((lanes, width))
}

pub(crate) struct Transport {
    lane: u32,
    base: u32,
    linear: u32,
    /// Number of invocations launched in *this* logical wave (invariant within it).
    live_lanes: u32,
    total: u32,
    width: u32,
    words: u32,
    values: Option<u32>,
    masks: Option<u32>,
}

impl Transport {
    pub(crate) fn init(cx: &mut Ctx<'_>, total: u32, width: u32) -> (Self, (u32, u32)) {
        let t = cx.b.t_u32;
        let index = cx.builtin_var(builtin::LOCAL_INVOCATION_INDEX, sc::INPUT, t);
        let b = &mut cx.b;
        let linear = b.load(t, index);
        let k_mask = b.ku(width - 1);
        let k_base = b.ku(!(width - 1));
        let lane = b.bin(op::BITWISE_AND, linear, k_mask);
        let base = b.bin(op::BITWISE_AND, linear, k_base);
        // Geometry admits either one (possibly short) wave or full waves only.
        let count = total.min(width);
        let live_tail = b.ku(count);
        let live = u64::MAX >> (64 - count);
        let lo = b.ku(live as u32);
        let hi = b.ku((live >> 32) as u32);
        let transport = Self {
            lane,
            base,
            linear,
            live_lanes: live_tail,
            total,
            width,
            words: total.div_ceil(width) * (width / 32),
            values: None,
            masks: None,
        };
        (transport, (lo, hi))
    }

    pub(crate) fn lane(&self) -> u32 {
        self.lane
    }
    pub(crate) fn partial(&self) -> bool {
        self.total % self.width != 0
    }

    pub(crate) fn scratch_dwords(&self) -> u32 {
        (if self.values.is_some() { self.total } else { 0 })
            + (if self.masks.is_some() { self.words } else { 0 })
    }

    fn scratch(b: &mut Builder, var: &mut Option<u32>, len: u32) -> u32 {
        *var.get_or_insert_with(|| {
            let arr = b.array(b.t_u32, len, None);
            b.global_var(sc::WORKGROUP, arr)
        })
    }

    /// Publish this instruction's VGPR snapshot before any lane may read it.
    /// The second rendezvous prevents overwriting while old readers are live.
    pub(crate) fn read(&mut self, b: &mut Builder, value: u32, source: u32) -> u32 {
        let t = b.t_u32;
        let values = Self::scratch(b, &mut self.values, self.total);
        let ptr = b.ptr_to(sc::WORKGROUP, t, values, &[self.linear]);
        b.store(ptr, value);
        b.barrier();
        let mask = b.ku(self.width - 1);
        let source = b.bin(op::BITWISE_AND, source, mask);
        let source = if self.partial() {
            // Raw readlane / FI of unlaunched lanes is refused. Other callers
            // use EXEC/participation to discard unavailable sources; avoid OOB
            // even for those unused SPIR-V values by reading the wave's lane 0.
            let z = b.ku(0);
            let launched = b.ucmp(op::U_LESS_THAN, source, self.live_lanes);
            b.emit(op::SELECT, t, &[launched, source, z])
        } else {
            source
        };
        let index = b.bin(op::I_ADD, self.base, source);
        let ptr = b.ptr_to(sc::WORKGROUP, t, values, &[index]);
        let result = b.load(t, ptr);
        b.barrier();
        result
    }

    /// Lane bits OR into the two dwords for their own wave. Every wave executes
    /// this sequence together, including lanes with title EXEC=0.
    pub(crate) fn ballot(&mut self, b: &mut Builder, bit: u32) -> (u32, u32) {
        let t = b.t_u32;
        let masks = Self::scratch(b, &mut self.masks, self.words);
        let (z, one, five, k31, workgroup) = (b.ku(0), b.ku(1), b.ku(5), b.ku(31), b.ku(2));
        let base_word = b.bin(op::SHIFT_RIGHT_LOGICAL, self.base, five);
        let lo_p = b.ptr_to(sc::WORKGROUP, t, masks, &[base_word]);
        let hi_p = if self.width == 64 {
            let next_word = b.bin(op::I_ADD, base_word, one);
            Some(b.ptr_to(sc::WORKGROUP, t, masks, &[next_word]))
        } else {
            None
        };
        let leader = b.ucmp(op::I_EQUAL, self.lane, z);
        // Clear atomically (also on a tail wave with no upper-half writers).
        // This arm reconverges before its workgroup barrier.
        let _: Result<()> = b.guarded(leader, |b| {
            b.emit(op::ATOMIC_EXCHANGE, t, &[lo_p, workgroup, z, z]);
            if let Some(p) = hi_p {
                b.emit(op::ATOMIC_EXCHANGE, t, &[p, workgroup, z, z]);
            }
            Ok(())
        });
        b.barrier();
        let index = b.bin(op::SHIFT_RIGHT_LOGICAL, self.linear, five);
        let shift = b.bin(op::BITWISE_AND, self.lane, k31);
        let contribution = b.bin(op::SHIFT_LEFT, bit, shift);
        let ptr = b.ptr_to(sc::WORKGROUP, t, masks, &[index]);
        b.emit(op::ATOMIC_OR, t, &[ptr, workgroup, z, contribution]);
        b.barrier();
        let lo = b.emit(op::ATOMIC_LOAD, t, &[lo_p, workgroup, z]);
        let hi = hi_p.map_or(z, |p| b.emit(op::ATOMIC_LOAD, t, &[p, workgroup, z]));
        b.barrier();
        (lo, hi)
    }
}

/// Logical waves may disagree on SCC/EXEC and hence branch independently.
/// For a multi-wave workgroup, a forward CFG admits a topological sweep: every
/// invocation visits every Vulkan block site in the same order, but each wave
/// only commits operations along its *own* source CFG edges. An original title
/// barrier is admitted only if it lies on every entry-to-exit CFG path; the
/// sweep then reaches precisely the same original barrier epochs in all waves.
pub(crate) fn validate_schedule(cx: &Ctx<'_>, cfg: &Cfg) -> Result<()> {
    let (lanes, width) = geometry(cx.input)?;
    if lanes % width != 0 {
        for idx in cfg.blocks.iter().flat_map(|b| b.first..=b.last) {
            let i = &cx.prog.ins[idx];
            // The Wave handler checks raw readlane (but allows proven spills).
            if matches!(i.name, "v_permlane16_b32" | "v_permlanex16_b32") && i.w[0] & (1 << 11) != 0
            {
                return Err(cx.unsupported(idx,
                    "unmasked lane exchange may select an unlaunched lane of a partial workgroup wave"));
            }
        }
    }
    if lanes <= width {
        return Ok(());
    }
    for (bi, block) in cfg.blocks.iter().enumerate() {
        if block.succ.iter().any(|&s| s <= bi) {
            return Err(cx.unsupported(block.last,
                "exact multi-wave workgroup transport cannot schedule a CFG backedge; needs a loop rendezvous proof"));
        }
    }
    // Propagate the set of preceding original barriers common to ALL incoming
    // source paths. An exit missing any barrier is an exact refusal, not an
    // implicit hoist of a possibly skipped original barrier.
    let mut through = vec![vec![]; cfg.blocks.len()];
    let mut barriers = vec![];
    for (bi, block) in cfg.blocks.iter().enumerate() {
        let mut common = block
            .pred
            .first()
            .map_or_else(Vec::new, |&p| through[p].clone());
        for &p in block.pred.iter().skip(1) {
            common.retain(|i| through[p].contains(i));
        }
        for idx in block.first..=block.last {
            if cx.prog.ins[idx].name == "s_barrier" {
                common.push(idx);
                barriers.push(idx);
            }
        }
        through[bi] = common;
    }
    for (bi, block) in cfg.blocks.iter().enumerate() {
        if let Term::End = block.term {
            if let Some(&idx) = barriers.iter().find(|i| !through[bi].contains(i)) {
                return Err(cx.unsupported(idx, format!(
                    "a source CFG path can bypass title s_barrier before exit {:#x}; no workgroup-uniform barrier proof",
                    cx.prog.ins[block.last].pc)));
            }
        }
    }
    Ok(())
}

/// These are register-only handlers that can request shared exchanges. Run their
/// plumbing for every wave, while predicating committed writes on source PC.
/// Inactive-wave speculative register operations cannot touch title memory.
fn converged_register_op(i: &Inst) -> bool {
    matches!(
        i.enc,
        Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P | Enc::VOPC
    ) || i.name == "ds_swizzle_b32"
}

/// Emit one instance of each source block, in a topological order, with the
/// scalar PC replicated per wave. No native branch or early return can cause
/// a logical wave to miss a synthetic workgroup rendezvous.
pub(crate) fn emit_schedule(
    cx: &mut Ctx<'_>,
    cfg: &Cfg,
    emit_inst: impl Fn(&mut Ctx<'_>, usize) -> Result<()>,
    cond_value: impl Fn(&mut Ctx<'_>, crate::cfg::CondKind) -> u32,
) -> Result<()> {
    let t = cx.b.t_u32;
    let zero = cx.b.ku(0);
    let exit = cx.b.ku(cfg.blocks.len() as u32);
    let mut pc = zero;
    for (bi, block) in cfg.blocks.iter().enumerate() {
        let key = cx.b.ku(bi as u32);
        let entered = cx.b.ucmp(op::I_EQUAL, pc, key);
        let mut idx = block.first;
        while idx <= block.last {
            let i = &cx.prog.ins[idx];
            if i.name == "s_barrier" {
                emit_inst(cx, idx)?;
                idx += 1;
            } else if converged_register_op(i) {
                cx.wave_block_guard = Some(entered);
                emit_inst(cx, idx)?;
                cx.wave_block_guard = None;
                idx += 1;
            } else {
                let begin = idx;
                idx += 1;
                while idx <= block.last {
                    let i = &cx.prog.ins[idx];
                    if i.name == "s_barrier" || converged_register_op(i) {
                        break;
                    }
                    idx += 1;
                }
                cx.guarded(entered, |cx| {
                    for k in begin..idx {
                        let barriers = cx.b.barriers;
                        emit_inst(cx, k)?;
                        if barriers != cx.b.barriers || !cx.b.block_open {
                            return Err(cx.unsupported(k,
                                "handler emitted an unclassified rendezvous or terminator inside a wave-only CFG arm"));
                        }
                    }
                    Ok(())
                })?;
            }
        }
        let advanced = match block.term {
            Term::End => exit,
            Term::Fall(x) | Term::Jump(x) => cx.b.ku(x as u32),
            Term::Cond { kind, taken, fall } => {
                let cond = cond_value(cx, kind);
                let (a, b) = (cx.b.ku(taken as u32), cx.b.ku(fall as u32));
                cx.b.emit(op::SELECT, t, &[cond, a, b])
            }
        };
        pc = cx.b.emit(op::SELECT, t, &[entered, advanced, pc]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{ComputeIn, Options, Stage, StageInput, StageKey, WaveModel, builder::op};

    const CMPX: u32 = 0x7da80283; // v_cmpx_gt_u32 3, v1 (only the first wave in 16x16)
    const END: u32 = 0xbf81_0000;
    const BARRIER: u32 = 0xbf8a_0000;
    const READ_FIRST: u32 = 0x7e000501; // v_readfirstlane_b32 s0, v1
    const READ_LANE: [u32; 2] = [0xd7600002, 0x00014100]; // s2 <- v0[32]

    fn compute(words: &[u32], workgroup: [u32; 3]) -> anyhow::Result<crate::Lowered> {
        let code: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let mut input = StageInput::new(StageKey::default(), Stage::Compute, &code);
        input.compute = Some(ComputeIn {
            workgroup,
            workitem_id_components: 3,
            ..Default::default()
        });
        crate::lower(
            &input,
            &Options {
                wave: WaveModel::Workgroup,
                ..Default::default()
            },
        )
    }

    #[test]
    fn multiwave_keeps_local_size_and_uses_no_native_subgroup_transport() {
        let lowered = compute(
            &[CMPX, 0xbf880002, CMPX, READ_FIRST, BARRIER, END],
            [16, 16, 1],
        )
        .unwrap();
        assert_eq!(lowered.workgroup, Some([16, 16, 1]));
        assert_eq!(lowered.required_subgroup_size, None);
        assert_eq!(lowered.uses_lds_dwords, 256 + 8); // 256 snapshots, 4x2 mask dwords
        let mut at = 5;
        let mut barriers = 0;
        while at < lowered.spirv.len() {
            let w = lowered.spirv[at];
            let opcode = w as u16;
            assert_ne!(opcode, op::GROUP_NON_UNIFORM_BALLOT);
            assert_ne!(opcode, op::GROUP_NON_UNIFORM_SHUFFLE);
            barriers += usize::from(opcode == op::CONTROL_BARRIER);
            at += (w >> 16) as usize;
        }
        assert!(
            barriers > 1,
            "both logical ballot sites need workgroup exchange"
        );
    }

    #[test]
    fn multiwave_refuses_a_bypass_of_a_title_workgroup_barrier() {
        let err = compute(&[CMPX, 0xbf880001, BARRIER, END], [16, 16, 1]).unwrap_err();
        assert!(format!("{err:#}").contains("can bypass title s_barrier"));
    }

    #[test]
    fn multiwave_refuses_a_control_flow_backedge() {
        let err = compute(&[CMPX, 0xbf89fffe, END], [16, 16, 1]).unwrap_err();
        assert!(format!("{err:#}").contains("backedge"));
    }

    #[test]
    fn partial_wave_refuses_an_unmasked_readlane() {
        let err = compute(&[READ_LANE[0], READ_LANE[1], END], [6, 5, 1]).unwrap_err();
        assert!(format!("{err:#}").contains("unlaunched lane"));
    }

    #[test]
    fn single_partial_wave_allows_first_active_lane() {
        // EXEC is still the entry mask of launched lanes.
        let lowered = compute(&[READ_FIRST, END], [8, 7, 1]).unwrap();
        assert_eq!(lowered.workgroup, Some([8, 7, 1]));
    }

    #[test]
    fn multiwave_refuses_an_unproven_partial_tail() {
        let err = compute(&[READ_FIRST, END], [10, 7, 1]).unwrap_err();
        assert!(format!("{err:#}").contains("partial Wave64 tail"));
    }
}
