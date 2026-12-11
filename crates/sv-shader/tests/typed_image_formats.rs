//! Authored static regressions. Parent integrator runs these; worker only type-checks them.
use sv_shader::{Comp, ComputeIn, DescKind, Options, Stage, StageInput, StageKey};
use sv_shader::reflect::{ReflectOptions, StorageImageFormat as F};

fn code(dmask: u32, op: u32, dim: u32) -> Vec<u8> {
    [
        0xf40c_0201u32, 0xfa00_0020, // s_load_dwordx8 s[8:15], s[2:3], 0x20
        0x7e00_0280, 0x7e02_0280, // XY = 0
        0x7e08_028a, 0x7e0a_0294, 0x7e0c_029e, 0x7e0e_02a8, // data = 10,20,30,40
        0xf000_0000 | (op << 18) | (dmask << 8) | (dim << 3), 0x0002_0400,
        0xbf81_0000,
    ].into_iter().flat_map(u32::to_le_bytes).collect()
}
fn lower(code: &[u8], format: Option<F>, comp: Option<Comp>) -> anyhow::Result<sv_shader::Lowered> {
    let mut input = StageInput::new(StageKey { family: 5, ordinal: 0 }, Stage::Compute, code);
    input.user_sgprs = 4;
    input.compute = Some(ComputeIn { workgroup: [64,1,1], workitem_id_components: 1, ..Default::default() });
    let mut reflection = ReflectOptions::default();
    if let Some(f) = format { reflection.storage_formats.insert("USER[2]+0x20".into(), f); }
    if let Some(c) = comp { reflection.comp_hints.insert("USER[2]+0x20".into(), c); }
    sv_shader::lower_with_reflection(&input, &Options::default(), &reflection)
}
fn instructions(spv: &[u32]) -> Vec<(u16, &[u32])> {
    let mut out = vec![];
    let mut i = 5;
    while i < spv.len() {
        let len = (spv[i] >> 16) as usize;
        out.push((spv[i] as u16, &spv[i+1..i+len]));
        i += len;
    }
    out
}
fn count(l: &sv_shader::Lowered, op: u16) -> usize {
    instructions(&l.spirv).iter().filter(|(o,_)| *o == op).count()
}
fn texel(l: &sv_shader::Lowered) -> Vec<u32> {
    let insts = instructions(&l.spirv);
    let write = insts.iter().find(|(op,_)| *op == 99).unwrap().1;
    insts.iter().find(|(op,args)| *op == 80 && args[1] == write[2]).unwrap().1[2..].to_vec()
}
fn zero(l: &sv_shader::Lowered, id: u32) -> bool {
    let insts = instructions(&l.spirv);
    // Typed zero is an integer constant, a float bitcast of it, or a folded float constant.
    let Some((op,args)) = insts.iter().find(|(op,a)| matches!(op, 43 | 124) && a[1] == id) else { return false };
    if *op == 43 { args[2] == 0 } else { zero(l, args[2]) }
}

#[test]
fn r_full_x_and_selected_absent_components_do_not_read() {
    for f in [F::R32Float,F::R32Uint,F::R16Uint,F::R8Uint,F::R8Unorm] {
        for mask in [1,5,15] {
            let l = lower(&code(mask,8,1),Some(f),Some(f.comp())).unwrap();
            assert_eq!(count(&l,98),0);
            assert_eq!(count(&l,99),1);
            let c = texel(&l);
            assert!(!zero(&l,c[0]));
            assert!(c[1..].iter().all(|&id| zero(&l,id)));
        }
    }
}
#[test]
fn rg_partial_preserves_real_x_but_full_xy_does_not_read() {
    for f in [F::Rg32Uint,F::Rg8Unorm] {
        let partial = lower(&code(2,8,1),Some(f),Some(f.comp())).unwrap();
        assert_eq!(count(&partial,98),1);
        let c = texel(&partial);
        assert!(instructions(&partial.spirv).iter().any(|(op,a)| *op==81 && a[1]==c[0] && a[3]==0));
        assert!(!zero(&partial,c[1]));
        assert!(c[2..].iter().all(|&id| zero(&partial,id)));
        let full = lower(&code(3,8,1),Some(f),Some(f.comp())).unwrap();
        assert_eq!(count(&full,98),0);
        assert_eq!(count(&full,99),1);
    }
}
#[test]
fn absent_y_does_not_slide_into_x() {
    let l = lower(&code(2,8,1),Some(F::R32Float),Some(Comp::Float)).unwrap();
    assert_eq!(count(&l,98),1);
    let c = texel(&l);
    assert!(instructions(&l.spirv).iter().any(|(op,a)| *op==81 && a[1]==c[0] && a[3]==0));
    assert!(c[1..].iter().all(|&id| zero(&l,id)));
}
#[test]
fn typed_integer_loads_and_storage_reads_keep_uint_bits() {
    let c = code(1,0,1); // image_load (not a store)
    let sampled = lower(&c,None,Some(Comp::Uint)).unwrap();
    assert!(matches!(sampled.descriptors[0].kind,DescKind::SampledImage {comp:Comp::Uint,..}));
    assert_eq!(count(&sampled,95),1); // OpImageFetch
    let storage = lower(&c,Some(F::R16Uint),Some(Comp::Uint)).unwrap();
    assert!(matches!(storage.descriptors[0].kind,DescKind::StorageImage {comp:Comp::Uint,..}));
    assert_eq!(count(&storage,98),1);
    // Result is uvec4, not float with a numeric conversion of packed data.
    let insts = instructions(&storage.spirv);
    let read = insts.iter().find(|(op,_)| *op==98).unwrap().1;
    let vector = insts.iter().find(|(op,a)| *op==23 && a[0]==read[0]).unwrap().1;
    assert!(insts.iter().any(|(op,a)| *op==21 && a[0]==vector[1] && a[1..]==[32,0]));
}
#[test]
fn wrong_class_float_atomic_and_non_d2_are_rejected() {
    for (f,c) in [(F::R32Float,Comp::Uint),(F::R8Uint,Comp::Float),(F::R16Uint,Comp::Sint)] {
        assert!(lower(&code(1,8,1),Some(f),Some(c)).is_err());
    }
    assert!(lower(&code(1,8,0),Some(F::R32Float),None).is_err()); // D1
    assert!(lower(&code(1,0x0f,1),Some(F::R32Float),None).is_err()); // atomic swap
    assert!(lower(&code(1,0x0f,1),Some(F::R8Uint),Some(Comp::Uint)).is_err());
    assert!(lower(&code(1,0x0f,1),Some(F::R32Uint),Some(Comp::Uint)).is_ok());
}
#[test]
fn legacy_r16_dynamic_array_stays_uint_and_rejects_float_contract() {
    let c: Vec<_> = [
        0xf408_0200u32, 0xfa00_0010, // s_load_dwordx4 s[8:11], s[0:1], 0x10
        0x8f6a_8502, // s_lshl_b32 s106, s2, 5
        0xf42c_0204, 0xd400_0000, // indexed T# s[8:15]
        0x7e00_0280, 0x7e02_0280, 0x7e08_028a,
        0xf020_0108, 0x0002_0400, // image_store X
        0xbf81_0000,
    ].into_iter().flat_map(u32::to_le_bytes).collect();
    let mut i = StageInput::new(StageKey {family:5,ordinal:0},Stage::Compute,&c);
    i.user_sgprs=3;
    i.compute=Some(ComputeIn {workgroup:[64,1,1],workitem_id_components:3,..Default::default()});
    let mut r = ReflectOptions::default();
    let path = "USER[0]{0x10}+0x0[]";
    r.storage_formats.insert(path.into(),F::R16Uint);
    let l = sv_shader::lower_with_reflection(&i,&Options::default(),&r).unwrap();
    assert!(matches!(l.descriptors[0].kind,DescKind::StorageImage {comp:Comp::Uint,..}));
    assert!(matches!(l.descriptors[0].detail,sv_shader::BindingDetail::RuntimeR16UintImageArray {entry_bytes:32}));
    assert_eq!(count(&l,98),0);
    assert_eq!(count(&l,99),1);
    r.comp_hints.insert(path.into(),Comp::Float);
    assert!(sv_shader::lower_with_reflection(&i,&Options::default(),&r).is_err());
    r.comp_hints.clear();
    r.storage_formats.insert(path.into(),F::R32Float);
    assert!(sv_shader::lower_with_reflection(&i,&Options::default(),&r).is_err());
}

#[test]
fn default_unknown_format_keeps_real_rgba_preservation() {
    let c = code(1,8,1);
    let l = lower(&c,None,None).unwrap();
    assert_eq!(count(&l,98),1);
    assert_eq!(count(&l,99),1);
    let input = {
        let mut i = StageInput::new(StageKey {family:5,ordinal:0},Stage::Compute,&c);
        i.user_sgprs=4;
        i.compute=Some(ComputeIn {workgroup:[64,1,1],workitem_id_components:1,..Default::default()}); i
    };
    assert_eq!(l.spirv,sv_shader::lower(&input,&Options::default()).unwrap().spirv);
}
