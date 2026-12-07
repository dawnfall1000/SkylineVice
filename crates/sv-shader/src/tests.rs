//! CPU-only unit tests (no GPU, no title data).
use crate::cfg::{self, CondKind};
use crate::decode::{Enc, Inst, Program};
use crate::structurize::{self, Node, Plan};
use crate::{Options, Stage, StageInput, StageKey, ComputeIn};

mod branch_boundary;
mod tiled_ftz;

/// Synthetic program from (mnemonic, branch target index) pairs; every instruction is one dword at pc = 4 * index.
fn prog(spec: &[(&'static str, Option<usize>)]) -> Program {
    let ins = spec
        .iter()
        .enumerate()
        .map(|(k, (name, target))| {
            let pc = (k * 4) as u32;
            let (enc, w0) = if let Some(t) = target {
                let simm = ((*t as i64 * 4 - (pc as i64 + 4)) / 4) as i16 as u16 as u32;
                (Enc::SOPP, simm)
            } else if name.starts_with("s_") {
                (Enc::SOPP, 0)
            } else {
                (Enc::VOP1, 0)
            };
            Inst { pc, enc, op: 0, name, w: [w0, 0, 0, 0, 0], nw: 1 }
        })
        .collect();
    Program { code_len: (spec.len() * 4) as u32, ins, stop: None }
}

fn blocks_once(n: &Node, total: usize) {
    let mut v = vec![];
    structurize::emitted_blocks(n, &mut v);
    v.sort();
    assert_eq!(v, (0..total).collect::<Vec<_>>(), "every block exactly once: {n:?}");
}

#[test]
fn diamond_is_one_selection() {
    // 0: cbranch_scc1 -> 3 ; 1: x ; 2: branch -> 4 ; 3: y ; 4: endpgm
    let p = prog(&[
        ("s_cbranch_scc1", Some(3)),
        ("v_nop", None),
        ("s_branch", Some(4)),
        ("v_nop", None),
        ("s_endpgm", None),
    ]);
    let c = cfg::build(&p).unwrap();
    assert_eq!(c.blocks.len(), 4);
    let Plan::Structured(n) = structurize::plan(&c) else { panic!("fallback") };
    blocks_once(&n, 4);
    let Node::Seq(v) = &n else { panic!() };
    assert!(matches!(v[1], Node::If { kind: CondKind::Scc1, .. }));
}

#[test]
fn exec_skip_and_loop() {
    // 0: v ; 1: cbranch_execz -> 5 ; 2: v (loop head) ; 3: v ; 4: cbranch_execnz -> 2 ; 5: endpgm
    let p = prog(&[
        ("v_nop", None),
        ("s_cbranch_execz", Some(5)),
        ("v_nop", None),
        ("v_nop", None),
        ("s_cbranch_execnz", Some(2)),
        ("s_endpgm", None),
    ]);
    let c = cfg::build(&p).unwrap();
    assert_eq!(c.loops.len(), 1);
    let Plan::Structured(n) = structurize::plan(&c) else { panic!("fallback") };
    blocks_once(&n, c.blocks.len());
    let s = format!("{n:?}");
    assert!(s.contains("Loop") && s.contains("Continue") && s.contains("Break"), "{s}");
}

#[test]
fn early_exit_to_shared_merge_gets_fresh_merges() {
    // if (a) { if (b) goto end; x } end
    // 0: cbranch_scc0 -> 4 ; 1: cbranch_vccz -> 4 ; 2: v ; 3: v ; 4: endpgm
    let p = prog(&[
        ("s_cbranch_scc0", Some(4)),
        ("s_cbranch_vccz", Some(4)),
        ("v_nop", None),
        ("v_nop", None),
        ("s_endpgm", None),
    ]);
    let c = cfg::build(&p).unwrap();
    let Plan::Structured(n) = structurize::plan(&c) else { panic!("fallback") };
    blocks_once(&n, c.blocks.len());
}

#[test]
fn return_inside_branch() {
    // 0: cbranch_scc1 -> 2 ; 1: endpgm ; 2: v ; 3: endpgm
    let p = prog(&[("s_cbranch_scc1", Some(2)), ("s_endpgm", None), ("v_nop", None), ("s_endpgm", None)]);
    let c = cfg::build(&p).unwrap();
    let Plan::Structured(n) = structurize::plan(&c) else { panic!("fallback") };
    blocks_once(&n, c.blocks.len());
}

#[test]
fn nested_loops() {
    // 0: v ; 1: v (outer) ; 2: v (inner) ; 3: cbranch_scc1 -> 2 ; 4: cbranch_vccnz -> 1 ; 5: endpgm
    let p = prog(&[
        ("v_nop", None),
        ("v_nop", None),
        ("v_nop", None),
        ("s_cbranch_scc1", Some(2)),
        ("s_cbranch_vccnz", Some(1)),
        ("s_endpgm", None),
    ]);
    let c = cfg::build(&p).unwrap();
    assert_eq!(c.loops.len(), 2);
    let Plan::Structured(n) = structurize::plan(&c) else { panic!("fallback") };
    blocks_once(&n, c.blocks.len());
}

#[test]
fn general_decoder_has_no_table_conflicts() {
    assert!(crate::decode::optab_conflicts().is_empty());
}

#[test]
fn trivial_compute_lowers_to_spirv() {
    // s_endpgm
    let code = 0xbf81_0000u32.to_le_bytes();
    let mut input = StageInput::new(StageKey { family: 5, ordinal: 0 }, Stage::Compute, &code);
    input.compute = Some(ComputeIn { workgroup: [8, 8, 1], workitem_id_components: 3, ..Default::default() });
    let l = crate::lower(&input, &Options::default()).unwrap();
    assert_eq!(l.spirv[0], 0x0723_0203);
    assert_eq!(l.workgroup, Some([8, 8, 1]));
    assert_eq!(l.push.fields[0].name, "user");
}

#[test]
fn resource_path_key_matches_sr_rendering() {
    let p = crate::ResourcePath { user_sgpr: 2, chain: vec![(0x10, false), (0x8, true)], byte: 0x20, dynamic: true };
    assert_eq!(p.key(), "USER[2][0x10]{0x8}+0x20[]");
}
