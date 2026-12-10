//! General SPIR-V module builder (any stage). Generalised from the SR emitter (`sr::spv::Em`): the same value
//! convention (every value handed around is the id of a 32-bit unsigned integer, floats are bitcast) and the same
//! `sem::Be` implementation, so the backend-generic ALU semantics drive both the CPU interpreter and this builder.
use crate::sem::{Be, FCmp};
use std::collections::{BTreeSet, HashMap};

mod integer_compute;

/// `VkPhysicalDeviceFloatControlsProperties::shaderDenormFlushToZeroFloat32` of the device that
/// runs the lowered modules. A module may declare the `DenormFlushToZero` execution mode for
/// 32-bit floats only where this is true (VUID-RuntimeSpirv-shaderDenormFlushToZeroFloat32-06300).
/// Default true: offline lowering and the census keep the console's assumed mode.
static DEVICE_FP32_DENORM_FLUSH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Set once by the device owner before any module is lowered for that device.
pub fn set_device_fp32_denorm_flush(supported: bool) {
    DEVICE_FP32_DENORM_FLUSH.store(supported, std::sync::atomic::Ordering::Relaxed);
}

/// Whether lowered modules may declare `DenormFlushToZero 32`. Where it is false, denormal
/// results follow the device default instead of the console's assumed flush mode.
pub fn device_fp32_denorm_flush() -> bool {
    DEVICE_FP32_DENORM_FLUSH.load(std::sync::atomic::Ordering::Relaxed)
}

/// SPIR-V opcodes (unified specification numbers).
pub mod op {
    pub const SOURCE: u16 = 3;
    pub const NAME: u16 = 5;
    pub const MEMBER_NAME: u16 = 6;
    pub const EXTENSION: u16 = 10;
    pub const EXT_INST_IMPORT: u16 = 11;
    pub const EXT_INST: u16 = 12;
    pub const MEMORY_MODEL: u16 = 14;
    pub const ENTRY_POINT: u16 = 15;
    pub const EXEC_MODE: u16 = 16;
    pub const CAPABILITY: u16 = 17;
    pub const TYPE_VOID: u16 = 19;
    pub const TYPE_BOOL: u16 = 20;
    pub const TYPE_INT: u16 = 21;
    pub const TYPE_FLOAT: u16 = 22;
    pub const TYPE_VECTOR: u16 = 23;
    pub const TYPE_IMAGE: u16 = 25;
    pub const TYPE_SAMPLER: u16 = 26;
    pub const TYPE_SAMPLED_IMAGE: u16 = 27;
    pub const TYPE_ARRAY: u16 = 28;
    pub const TYPE_RUNTIME_ARRAY: u16 = 29;
    pub const TYPE_STRUCT: u16 = 30;
    pub const TYPE_POINTER: u16 = 32;
    pub const TYPE_FUNCTION: u16 = 33;
    pub const CONSTANT_TRUE: u16 = 41;
    pub const CONSTANT_FALSE: u16 = 42;
    pub const CONSTANT: u16 = 43;
    pub const CONSTANT_COMPOSITE: u16 = 44;
    pub const FUNCTION: u16 = 54;
    pub const FUNCTION_END: u16 = 56;
    pub const VARIABLE: u16 = 59;
    pub const IMAGE_TEXEL_POINTER: u16 = 60;
    pub const LOAD: u16 = 61;
    pub const STORE: u16 = 62;
    pub const ACCESS_CHAIN: u16 = 65;
    pub const ARRAY_LENGTH: u16 = 68;
    pub const DECORATE: u16 = 71;
    pub const MEMBER_DECORATE: u16 = 72;
    pub const VECTOR_EXTRACT_DYNAMIC: u16 = 77;
    pub const VECTOR_SHUFFLE: u16 = 79;
    pub const COMPOSITE_CONSTRUCT: u16 = 80;
    pub const COMPOSITE_EXTRACT: u16 = 81;
    pub const COMPOSITE_INSERT: u16 = 82;
    pub const SAMPLED_IMAGE: u16 = 86;
    pub const IMAGE_SAMPLE_IMPLICIT_LOD: u16 = 87;
    pub const IMAGE_SAMPLE_EXPLICIT_LOD: u16 = 88;
    pub const IMAGE_SAMPLE_DREF_IMPLICIT_LOD: u16 = 89;
    pub const IMAGE_SAMPLE_DREF_EXPLICIT_LOD: u16 = 90;
    pub const IMAGE_FETCH: u16 = 95;
    pub const IMAGE_GATHER: u16 = 96;
    pub const IMAGE_DREF_GATHER: u16 = 97;
    pub const IMAGE_READ: u16 = 98;
    pub const IMAGE_WRITE: u16 = 99;
    pub const IMAGE_QUERY_SIZE_LOD: u16 = 103;
    pub const IMAGE_QUERY_SIZE: u16 = 104;
    pub const IMAGE_QUERY_LOD: u16 = 105;
    pub const IMAGE_QUERY_LEVELS: u16 = 106;
    pub const CONVERT_F_TO_U: u16 = 109;
    pub const CONVERT_F_TO_S: u16 = 110;
    pub const CONVERT_S_TO_F: u16 = 111;
    pub const CONVERT_U_TO_F: u16 = 112;
    pub const F_CONVERT: u16 = 115;
    pub const BITCAST: u16 = 124;
    pub const S_NEGATE: u16 = 126;
    pub const F_NEGATE: u16 = 127;
    pub const I_ADD: u16 = 128;
    pub const F_ADD: u16 = 129;
    pub const I_SUB: u16 = 130;
    pub const F_SUB: u16 = 131;
    pub const I_MUL: u16 = 132;
    pub const F_MUL: u16 = 133;
    pub const U_DIV: u16 = 134;
    pub const S_DIV: u16 = 135;
    pub const F_DIV: u16 = 136;
    pub const U_MOD: u16 = 137;
    pub const U_MUL_EXTENDED: u16 = 151;
    pub const S_MUL_EXTENDED: u16 = 152;
    pub const ANY: u16 = 154;
    pub const ALL: u16 = 155;
    pub const IS_NAN: u16 = 156;
    pub const IS_INF: u16 = 157;
    pub const LOGICAL_OR: u16 = 166;
    pub const LOGICAL_AND: u16 = 167;
    pub const LOGICAL_NOT: u16 = 168;
    pub const SELECT: u16 = 169;
    pub const I_EQUAL: u16 = 170;
    pub const I_NOT_EQUAL: u16 = 171;
    pub const U_GREATER_THAN: u16 = 172;
    pub const S_GREATER_THAN: u16 = 173;
    pub const U_GREATER_THAN_EQUAL: u16 = 174;
    pub const S_GREATER_THAN_EQUAL: u16 = 175;
    pub const U_LESS_THAN: u16 = 176;
    pub const S_LESS_THAN: u16 = 177;
    pub const U_LESS_THAN_EQUAL: u16 = 178;
    pub const S_LESS_THAN_EQUAL: u16 = 179;
    pub const F_ORD_EQUAL: u16 = 180;
    pub const F_UNORD_NOT_EQUAL: u16 = 183;
    pub const F_ORD_LESS_THAN: u16 = 184;
    pub const F_ORD_GREATER_THAN: u16 = 186;
    pub const F_ORD_LESS_EQUAL: u16 = 188;
    pub const F_ORD_GREATER_EQUAL: u16 = 190;
    pub const SHIFT_RIGHT_LOGICAL: u16 = 194;
    pub const SHIFT_RIGHT_ARITH: u16 = 195;
    pub const SHIFT_LEFT: u16 = 196;
    pub const BITWISE_OR: u16 = 197;
    pub const BITWISE_XOR: u16 = 198;
    pub const BITWISE_AND: u16 = 199;
    pub const NOT: u16 = 200;
    pub const BIT_FIELD_INSERT: u16 = 201;
    pub const BIT_FIELD_S_EXTRACT: u16 = 202;
    pub const BIT_FIELD_U_EXTRACT: u16 = 203;
    pub const BIT_REVERSE: u16 = 204;
    pub const BIT_COUNT: u16 = 205;
    pub const DPDX: u16 = 207;
    pub const DPDY: u16 = 208;
    pub const DPDX_FINE: u16 = 210;
    pub const DPDY_FINE: u16 = 211;
    pub const EMIT_VERTEX: u16 = 218;
    pub const END_PRIMITIVE: u16 = 219;
    pub const CONTROL_BARRIER: u16 = 224;
    pub const MEMORY_BARRIER: u16 = 225;
    pub const ATOMIC_LOAD: u16 = 227;
    pub const ATOMIC_STORE: u16 = 228;
    pub const ATOMIC_EXCHANGE: u16 = 229;
    pub const ATOMIC_COMPARE_EXCHANGE: u16 = 230;
    pub const ATOMIC_I_INCREMENT: u16 = 232;
    pub const ATOMIC_I_DECREMENT: u16 = 233;
    pub const ATOMIC_I_ADD: u16 = 234;
    pub const ATOMIC_I_SUB: u16 = 235;
    pub const ATOMIC_S_MIN: u16 = 236;
    pub const ATOMIC_U_MIN: u16 = 237;
    pub const ATOMIC_S_MAX: u16 = 238;
    pub const ATOMIC_U_MAX: u16 = 239;
    pub const ATOMIC_AND: u16 = 240;
    pub const ATOMIC_OR: u16 = 241;
    pub const ATOMIC_XOR: u16 = 242;
    pub const LOOP_MERGE: u16 = 246;
    pub const SELECTION_MERGE: u16 = 247;
    pub const LABEL: u16 = 248;
    pub const BRANCH: u16 = 249;
    pub const BRANCH_CONDITIONAL: u16 = 250;
    pub const SWITCH: u16 = 251;
    pub const KILL: u16 = 252;
    pub const RETURN: u16 = 253;
    pub const UNREACHABLE: u16 = 255;
    pub const GROUP_NON_UNIFORM_ELECT: u16 = 333;
    pub const GROUP_NON_UNIFORM_ALL: u16 = 334;
    pub const GROUP_NON_UNIFORM_ANY: u16 = 335;
    pub const GROUP_NON_UNIFORM_BROADCAST: u16 = 337;
    pub const GROUP_NON_UNIFORM_BROADCAST_FIRST: u16 = 338;
    pub const GROUP_NON_UNIFORM_BALLOT: u16 = 339;
    pub const GROUP_NON_UNIFORM_SHUFFLE: u16 = 345;
    pub const GROUP_NON_UNIFORM_SHUFFLE_XOR: u16 = 346;
    pub const GROUP_NON_UNIFORM_QUAD_BROADCAST: u16 = 365;
    pub const GROUP_NON_UNIFORM_QUAD_SWAP: u16 = 366;
    pub const GROUP_NON_UNIFORM_QUAD_ANY_KHR: u16 = 5111;
    pub const TERMINATE_INVOCATION: u16 = 4416;
    pub const DEMOTE_TO_HELPER_INVOCATION: u16 = 5380;
}

pub(crate) mod execution_mode {
    pub const DENORM_FLUSH_TO_ZERO: u32 = 4460;
    pub const SIGNED_ZERO_INF_NAN_PRESERVE: u32 = 4461;
    pub const QUAD_DERIVATIVES_KHR: u32 = 5088;
    pub const REQUIRE_FULL_QUADS_KHR: u32 = 5089;
    pub const MAXIMALLY_RECONVERGES_KHR: u32 = 6023;
    pub const DERIVATIVE_GROUP_LINEAR_KHR: u32 = 5290;
}

/// SPIR-V enumerants used across modules.
pub mod sc {
    // storage classes
    pub const UNIFORM_CONSTANT: u32 = 0;
    pub const INPUT: u32 = 1;
    pub const UNIFORM: u32 = 2;
    pub const OUTPUT: u32 = 3;
    pub const WORKGROUP: u32 = 4;
    pub const PRIVATE: u32 = 6;
    pub const FUNCTION: u32 = 7;
    pub const PUSH_CONSTANT: u32 = 9;
    pub const IMAGE: u32 = 11;
    pub const STORAGE_BUFFER: u32 = 12;
}
pub mod deco {
    pub const BLOCK: u32 = 2;
    pub const ARRAY_STRIDE: u32 = 6;
    pub const BUILTIN: u32 = 11;
    pub const NO_PERSPECTIVE: u32 = 13;
    pub const FLAT: u32 = 14;
    pub const NON_WRITABLE: u32 = 24;
    pub const NON_READABLE: u32 = 25;
    pub const LOCATION: u32 = 30;
    pub const COMPONENT: u32 = 31;
    pub const INDEX: u32 = 32;
    pub const BINDING: u32 = 33;
    pub const DESCRIPTOR_SET: u32 = 34;
    pub const OFFSET: u32 = 35;
    pub const NO_CONTRACTION: u32 = 42;
}
pub mod builtin {
    pub const POSITION: u32 = 0;
    pub const POINT_SIZE: u32 = 1;
    pub const CLIP_DISTANCE: u32 = 3;
    pub const PRIMITIVE_ID: u32 = 7;
    pub const INVOCATION_ID: u32 = 8;
    pub const LAYER: u32 = 9;
    pub const VIEWPORT_INDEX: u32 = 10;
    pub const FRAG_COORD: u32 = 15;
    pub const FRONT_FACING: u32 = 17;
    pub const SAMPLE_ID: u32 = 18;
    pub const SAMPLE_MASK: u32 = 20;
    pub const FRAG_DEPTH: u32 = 22;
    pub const HELPER_INVOCATION: u32 = 23;
    pub const NUM_WORKGROUPS: u32 = 24;
    pub const WORKGROUP_ID: u32 = 26;
    pub const LOCAL_INVOCATION_ID: u32 = 27;
    pub const GLOBAL_INVOCATION_ID: u32 = 28;
    pub const LOCAL_INVOCATION_INDEX: u32 = 29;
    pub const SUBGROUP_SIZE: u32 = 36;
    pub const SUBGROUP_LOCAL_INVOCATION_ID: u32 = 41;
    pub const VERTEX_INDEX: u32 = 42;
    pub const INSTANCE_INDEX: u32 = 43;
    pub const BASE_VERTEX: u32 = 4424;
    pub const BASE_INSTANCE: u32 = 4425;
}
pub mod cap {
    pub const SHADER: u32 = 1;
    pub const GEOMETRY: u32 = 2;
    pub const FLOAT16: u32 = 9;
    pub const INT64: u32 = 11;
    pub const INT16: u32 = 22;
    pub const IMAGE_GATHER_EXTENDED: u32 = 25;
    pub const IMAGE_GATHER_BIAS_LOD_AMD: u32 = 5009;
    pub const SAMPLED_1D: u32 = 43;
    pub const IMAGE_1D: u32 = 44;
    pub const SAMPLED_BUFFER: u32 = 46;
    pub const IMAGE_BUFFER: u32 = 47;
    pub const IMAGE_QUERY: u32 = 50;
    pub const DERIVATIVE_CONTROL: u32 = 51;
    pub const STORAGE_IMAGE_READ_WITHOUT_FORMAT: u32 = 55;
    pub const STORAGE_IMAGE_WRITE_WITHOUT_FORMAT: u32 = 56;
    pub const GROUP_NON_UNIFORM: u32 = 61;
    pub const GROUP_NON_UNIFORM_VOTE: u32 = 62;
    pub const GROUP_NON_UNIFORM_ARITHMETIC: u32 = 63;
    pub const GROUP_NON_UNIFORM_BALLOT: u32 = 64;
    pub const GROUP_NON_UNIFORM_SHUFFLE: u32 = 65;
    pub const GROUP_NON_UNIFORM_SHUFFLE_RELATIVE: u32 = 66;
    pub const GROUP_NON_UNIFORM_QUAD: u32 = 68;
    pub const QUAD_CONTROL_KHR: u32 = 5087;
    /// r63 mem: SPV_KHR_compute_shader_derivatives (`computeDerivativeGroupLinear`).
    pub const COMPUTE_DERIVATIVE_GROUP_LINEAR_KHR: u32 = 5350;
    pub const DENORM_FLUSH_TO_ZERO: u32 = 4465;
    pub const SIGNED_ZERO_INF_NAN_PRESERVE: u32 = 4466;
    pub const DEMOTE_TO_HELPER_INVOCATION: u32 = 5379;
}
pub mod glsl {
    pub const ROUND_EVEN: u32 = 2;
    pub const TRUNC: u32 = 3;
    pub const FABS: u32 = 4;
    pub const FLOOR: u32 = 8;
    pub const CEIL: u32 = 9;
    pub const FRACT: u32 = 10;
    pub const SIN: u32 = 13;
    pub const COS: u32 = 14;
    pub const EXP2: u32 = 29;
    pub const LOG2: u32 = 30;
    pub const SQRT: u32 = 31;
    pub const INVERSE_SQRT: u32 = 32;
    pub const FMA: u32 = 50;
    pub const FIND_ILSB: u32 = 73;
    pub const FIND_S_MSB: u32 = 74;
    pub const FIND_U_MSB: u32 = 75;
    pub const NMIN: u32 = 79;
    pub const NMAX: u32 = 80;
}

pub fn put(sec: &mut Vec<u32>, opc: u16, ops: &[u32]) {
    sec.push((((ops.len() + 1) as u32) << 16) | u32::from(opc));
    sec.extend_from_slice(ops);
}

pub fn str_words(text: &str) -> Vec<u32> {
    let mut b = text.as_bytes().to_vec();
    b.push(0);
    while b.len() % 4 != 0 {
        b.push(0);
    }
    b.chunks(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

/// Module under construction. Sections are assembled in the order required by the SPIR-V logical layout.
pub struct Builder {
    next: u32,
    caps: BTreeSet<u32>,
    exts: BTreeSet<String>,
    pub exec_modes: Vec<u32>,
    pub debug: Vec<u32>,
    pub decor: Vec<u32>,
    /// Types, constants and module-scope variables (one section: declaration order is preserved).
    pub types: Vec<u32>,
    /// Function-scope `OpVariable`s (hoisted to the entry block on assembly).
    pub vars: Vec<u32>,
    pub body: Vec<u32>,
    ty: HashMap<String, u32>,
    consts: HashMap<(u32, u32), u32>,
    const_ids: BTreeSet<u32>,
    pub glsl: u32,
    pub barriers: usize,
    pub t_void: u32,
    pub t_bool: u32,
    pub t_u32: u32,
    pub t_i32: u32,
    pub t_f32: u32,
    pub t_v2u: u32,
    pub t_v3u: u32,
    pub t_v4u: u32,
    pub t_v2f: u32,
    pub t_v3f: u32,
    pub t_v4f: u32,
    /// Interface variables (Input/Output, all storage classes for SPIR-V >= 1.4 not used: 1.3 lists Input/Output).
    pub interface: Vec<u32>,
    pub block_open: bool,
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

impl Builder {
    pub fn new() -> Self {
        let mut b = Builder {
            next: 0,
            caps: BTreeSet::new(),
            exts: BTreeSet::new(),
            exec_modes: vec![],
            debug: vec![],
            decor: vec![],
            types: vec![],
            vars: vec![],
            body: vec![],
            ty: HashMap::new(),
            consts: HashMap::new(),
            const_ids: BTreeSet::new(),
            glsl: 0,
            barriers: 0,
            t_void: 0,
            t_bool: 0,
            t_u32: 0,
            t_i32: 0,
            t_f32: 0,
            t_v2u: 0,
            t_v3u: 0,
            t_v4u: 0,
            t_v2f: 0,
            t_v3f: 0,
            t_v4f: 0,
            interface: vec![],
            block_open: false,
        };
        b.capability(crate::builder::cap::SHADER);
        b.glsl = b.id();
        b.t_void = b.ty_cached("void", |s, id| put(&mut s.types, op::TYPE_VOID, &[id]));
        b.t_bool = b.ty_cached("bool", |s, id| put(&mut s.types, op::TYPE_BOOL, &[id]));
        b.t_u32 = b.ty_cached("u32", |s, id| put(&mut s.types, op::TYPE_INT, &[id, 32, 0]));
        b.t_i32 = b.ty_cached("i32", |s, id| put(&mut s.types, op::TYPE_INT, &[id, 32, 1]));
        b.t_f32 = b.ty_cached("f32", |s, id| put(&mut s.types, op::TYPE_FLOAT, &[id, 32]));
        let (u, f) = (b.t_u32, b.t_f32);
        b.t_v2u = b.vec(u, 2);
        b.t_v3u = b.vec(u, 3);
        b.t_v4u = b.vec(u, 4);
        b.t_v2f = b.vec(f, 2);
        b.t_v3f = b.vec(f, 3);
        b.t_v4f = b.vec(f, 4);
        b
    }

    pub fn id(&mut self) -> u32 {
        self.next += 1;
        self.next
    }
    pub fn bound(&self) -> u32 {
        self.next + 1
    }
    pub fn capability(&mut self, c: u32) {
        self.caps.insert(c);
    }
    pub fn has_capability(&self, c: u32) -> bool {
        self.caps.contains(&c)
    }
    pub fn extension(&mut self, name: &str) {
        self.exts.insert(name.to_string());
    }
    pub fn name(&mut self, id: u32, text: &str) {
        let mut ops = vec![id];
        ops.extend(str_words(text));
        put(&mut self.debug, op::NAME, &ops);
    }
    pub fn decorate(&mut self, id: u32, d: u32, extra: &[u32]) {
        let mut ops = vec![id, d];
        ops.extend_from_slice(extra);
        put(&mut self.decor, op::DECORATE, &ops);
    }
    pub fn member_decorate(&mut self, id: u32, member: u32, d: u32, extra: &[u32]) {
        let mut ops = vec![id, member, d];
        ops.extend_from_slice(extra);
        put(&mut self.decor, op::MEMBER_DECORATE, &ops);
    }
    /// Type deduplicated by `key`.
    pub fn ty_cached(&mut self, key: &str, make: impl FnOnce(&mut Self, u32)) -> u32 {
        if let Some(&t) = self.ty.get(key) {
            return t;
        }
        let t = self.id();
        make(self, t);
        self.ty.insert(key.to_string(), t);
        t
    }
    pub fn vec(&mut self, comp: u32, n: u32) -> u32 {
        self.ty_cached(&format!("vec{comp}x{n}"), |s, id| put(&mut s.types, op::TYPE_VECTOR, &[id, comp, n]))
    }
    pub fn ptr(&mut self, class: u32, t: u32) -> u32 {
        self.ty_cached(&format!("ptr{class}_{t}"), |s, id| put(&mut s.types, op::TYPE_POINTER, &[id, class, t]))
    }
    pub fn array(&mut self, elem: u32, len: u32, stride: Option<u32>) -> u32 {
        let n = self.ku(len);
        self.ty_cached(&format!("arr{elem}_{len}_{stride:?}"), |s, id| {
            put(&mut s.types, op::TYPE_ARRAY, &[id, elem, n]);
            if let Some(st) = stride {
                put(&mut s.decor, op::DECORATE, &[id, crate::builder::deco::ARRAY_STRIDE, st]);
            }
        })
    }
    pub fn runtime_array(&mut self, elem: u32, stride: u32) -> u32 {
        self.ty_cached(&format!("rta{elem}_{stride}"), |s, id| {
            put(&mut s.types, op::TYPE_RUNTIME_ARRAY, &[id, elem]);
            put(&mut s.decor, op::DECORATE, &[id, crate::builder::deco::ARRAY_STRIDE, stride]);
        })
    }
    /// Runtime descriptor array, not a byte-addressed array member of a buffer block.
    pub(crate) fn runtime_descriptor_array(&mut self, elem: u32) -> u32 {
        self.ty_cached(&format!("descriptor_rta{elem}"), |s, id| {
            put(&mut s.types, op::TYPE_RUNTIME_ARRAY, &[id, elem]);
        })
    }
    /// Uncached struct (blocks need distinct decorations).
    pub fn struct_ty(&mut self, members: &[u32]) -> u32 {
        let id = self.id();
        let mut ops = vec![id];
        ops.extend_from_slice(members);
        put(&mut self.types, op::TYPE_STRUCT, &ops);
        id
    }
    /// `OpTypeImage` with sampled type `comp` (u32/i32/f32 id). `sampled`: 1 sampled, 2 storage. `format` 0 = Unknown.
    pub fn image(&mut self, comp: u32, dim: u32, depth: u32, arrayed: bool, ms: bool, sampled: u32, format: u32) -> u32 {
        let key = format!("img{comp}_{dim}_{depth}_{arrayed}_{ms}_{sampled}_{format}");
        self.ty_cached(&key, |s, id| {
            put(&mut s.types, op::TYPE_IMAGE, &[id, comp, dim, depth, u32::from(arrayed), u32::from(ms), sampled, format])
        })
    }
    pub fn sampler(&mut self) -> u32 {
        self.ty_cached("sampler", |s, id| put(&mut s.types, op::TYPE_SAMPLER, &[id]))
    }
    pub fn sampled_image(&mut self, img: u32) -> u32 {
        self.ty_cached(&format!("simg{img}"), |s, id| put(&mut s.types, op::TYPE_SAMPLED_IMAGE, &[id, img]))
    }
    pub fn konst(&mut self, ty: u32, v: u32) -> u32 {
        if let Some(&c) = self.consts.get(&(ty, v)) {
            return c;
        }
        let c = self.id();
        put(&mut self.types, op::CONSTANT, &[ty, c, v]);
        self.consts.insert((ty, v), c);
        self.const_ids.insert(c);
        c
    }
    pub fn is_const(&self, id: u32) -> bool {
        self.const_ids.contains(&id)
    }
    pub fn ku(&mut self, v: u32) -> u32 {
        let t = self.t_u32;
        self.konst(t, v)
    }
    pub fn kf(&mut self, v: f32) -> u32 {
        let t = self.t_f32;
        self.konst(t, v.to_bits())
    }
    pub fn kbool(&mut self, v: bool) -> u32 {
        let t = self.t_bool;
        self.ty_cached(&format!("kbool{v}"), |s, id| put(&mut s.types, if v { op::CONSTANT_TRUE } else { op::CONSTANT_FALSE }, &[t, id]))
    }
    /// Module-scope variable (`types` section).
    pub fn global_var(&mut self, class: u32, ty: u32) -> u32 {
        let p = self.ptr(class, ty);
        let v = self.id();
        put(&mut self.types, op::VARIABLE, &[p, v, class]);
        if class == sc::INPUT || class == sc::OUTPUT {
            self.interface.push(v);
        }
        v
    }
    /// Function-scope variable (hoisted to the entry block). A non-constant initialiser is stored at the call site.
    pub fn func_var(&mut self, ty: u32, init: Option<u32>) -> u32 {
        let p = self.ptr(sc::FUNCTION, ty);
        let v = self.id();
        let mut ops = vec![p, v, sc::FUNCTION];
        let mut late = None;
        if let Some(i) = init {
            if self.is_const(i) {
                ops.push(i);
            } else {
                late = Some(i);
            }
        }
        put(&mut self.vars, op::VARIABLE, &ops);
        if let Some(i) = late {
            self.store(v, i);
        }
        v
    }
    pub fn emit(&mut self, opc: u16, ty: u32, ops: &[u32]) -> u32 {
        let r = self.id();
        let mut v = vec![ty, r];
        v.extend_from_slice(ops);
        put(&mut self.body, opc, &v);
        r
    }
    pub fn emit_void(&mut self, opc: u16, ops: &[u32]) {
        put(&mut self.body, opc, ops);
    }
    pub fn ext_glsl(&mut self, inst: u32, ty: u32, ops: &[u32]) -> u32 {
        let mut v = vec![self.glsl, inst];
        v.extend_from_slice(ops);
        self.emit(op::EXT_INST, ty, &v)
    }
    pub fn load(&mut self, ty: u32, ptr: u32) -> u32 {
        self.emit(op::LOAD, ty, &[ptr])
    }
    pub fn store(&mut self, ptr: u32, v: u32) {
        self.emit_void(op::STORE, &[ptr, v]);
    }
    pub fn ptr_to(&mut self, class: u32, ty: u32, base: u32, idx: &[u32]) -> u32 {
        let p = self.ptr(class, ty);
        let mut ops = vec![base];
        ops.extend_from_slice(idx);
        self.emit(op::ACCESS_CHAIN, p, &ops)
    }
    pub fn bitcast(&mut self, ty: u32, a: u32) -> u32 {
        self.emit(op::BITCAST, ty, &[a])
    }
    pub fn tf(&mut self, a: u32) -> u32 {
        let t = self.t_f32;
        self.bitcast(t, a)
    }
    pub fn tu(&mut self, a: u32) -> u32 {
        let t = self.t_u32;
        self.bitcast(t, a)
    }
    pub fn bool_u(&mut self, c: u32) -> u32 {
        let (one, zero) = (self.ku(1), self.ku(0));
        let t = self.t_u32;
        self.emit(op::SELECT, t, &[c, one, zero])
    }
    pub fn to_bool(&mut self, a: u32) -> u32 {
        let (z, t) = (self.ku(0), self.t_bool);
        self.emit(op::I_NOT_EQUAL, t, &[a, z])
    }
    pub fn not_bool(&mut self, c: u32) -> u32 {
        let t = self.t_bool;
        self.emit(op::LOGICAL_NOT, t, &[c])
    }
    pub fn bin(&mut self, opc: u16, a: u32, b: u32) -> u32 {
        let t = self.t_u32;
        self.emit(opc, t, &[a, b])
    }
    pub fn ucmp(&mut self, opc: u16, a: u32, b: u32) -> u32 {
        let t = self.t_bool;
        self.emit(opc, t, &[a, b])
    }
    pub fn fbin(&mut self, opc: u16, a: u32, b: u32) -> u32 {
        let (fa, fb, t) = (self.tf(a), self.tf(b), self.t_f32);
        let r = self.emit(opc, t, &[fa, fb]);
        if opc == op::F_ADD || opc == op::F_SUB || opc == op::F_MUL {
            self.decorate(r, deco::NO_CONTRACTION, &[]);
        }
        self.tu(r)
    }
    pub fn glsl1(&mut self, inst: u32, a: u32) -> u32 {
        let t = self.t_f32;
        let fa = self.tf(a);
        let r = self.ext_glsl(inst, t, &[fa]);
        self.tu(r)
    }
    pub fn glsl2(&mut self, inst: u32, a: u32, b: u32) -> u32 {
        let t = self.t_f32;
        let (fa, fb) = (self.tf(a), self.tf(b));
        let r = self.ext_glsl(inst, t, &[fa, fb]);
        self.tu(r)
    }
    fn fcmp_raw(&mut self, opc: u16, a: u32, b: u32) -> u32 {
        let (fa, fb, t) = (self.tf(a), self.tf(b), self.t_bool);
        self.emit(opc, t, &[fa, fb])
    }
    // ---- control flow
    pub fn label(&mut self, l: u32) {
        put(&mut self.body, op::LABEL, &[l]);
        self.block_open = true;
    }
    pub fn branch(&mut self, l: u32) {
        self.emit_void(op::BRANCH, &[l]);
        self.block_open = false;
    }
    pub fn cond_branch(&mut self, c: u32, t: u32, f: u32) {
        self.emit_void(op::BRANCH_CONDITIONAL, &[c, t, f]);
        self.block_open = false;
    }
    pub fn selection_merge(&mut self, merge: u32) {
        self.emit_void(op::SELECTION_MERGE, &[merge, 0]);
    }
    pub fn loop_merge(&mut self, merge: u32, cont: u32) {
        self.emit_void(op::LOOP_MERGE, &[merge, cont, 0]);
    }
    pub fn ret(&mut self) {
        self.emit_void(op::RETURN, &[]);
        self.block_open = false;
    }
    pub fn unreachable(&mut self) {
        self.emit_void(op::UNREACHABLE, &[]);
        self.block_open = false;
    }
    /// `if (cond) { f }` with a structured merge (cond is a bool id).
    pub fn guarded<E>(&mut self, cond: u32, f: impl FnOnce(&mut Self) -> Result<(), E>) -> Result<(), E> {
        let (then_l, merge_l) = (self.id(), self.id());
        self.selection_merge(merge_l);
        self.cond_branch(cond, then_l, merge_l);
        self.label(then_l);
        f(self)?;
        self.branch(merge_l);
        self.label(merge_l);
        Ok(())
    }
    /// Workgroup execution + memory barrier (AcquireRelease | WorkgroupMemory).
    pub fn barrier(&mut self) {
        let (s2, sem) = (self.ku(2), self.ku(0x108));
        self.emit_void(op::CONTROL_BARRIER, &[s2, s2, sem]);
        self.barriers += 1;
    }

    /// Assemble the module. `body` must start with the entry label of the single function `main_fn` of type
    /// `void()` (created by the driver).
    pub fn assemble(self, exec_model: u32, main_fn: u32, fn_ty: u32) -> Vec<u32> {
        self.assemble_with_fp32_ftz(exec_model, main_fn, fn_ty, true)
    }

    fn assemble_with_fp32_ftz(mut self, exec_model: u32, main_fn: u32, fn_ty: u32, fp32_ftz: bool) -> Vec<u32> {
        let fp32_ftz = fp32_ftz && device_fp32_denorm_flush();
        let mut out: Vec<u32> = vec![0x0723_0203, 0x0001_0300, 0, 0, 0];
        if fp32_ftz {
            self.capability(cap::DENORM_FLUSH_TO_ZERO);
        }
        self.capability(cap::SIGNED_ZERO_INF_NAN_PRESERVE);
        self.extension("SPV_KHR_float_controls");
        for c in &self.caps {
            put(&mut out, op::CAPABILITY, &[*c]);
        }
        for e in &self.exts {
            put(&mut out, op::EXTENSION, &str_words(e));
        }
        let mut imp = vec![self.glsl];
        imp.extend(str_words("GLSL.std.450"));
        put(&mut out, op::EXT_INST_IMPORT, &imp);
        put(&mut out, op::MEMORY_MODEL, &[0, 1]);
        let mut ep = vec![exec_model, main_fn];
        ep.extend(str_words("main"));
        ep.extend(&self.interface);
        put(&mut out, op::ENTRY_POINT, &ep);
        if fp32_ftz {
            put(&mut out, op::EXEC_MODE, &[main_fn, execution_mode::DENORM_FLUSH_TO_ZERO, 32]);
        }
        put(&mut out, op::EXEC_MODE, &[main_fn, execution_mode::SIGNED_ZERO_INF_NAN_PRESERVE, 32]);
        out.extend(&self.exec_modes);
        out.extend(&self.debug);
        out.extend(&self.decor);
        out.extend(&self.types);
        put(&mut out, op::FUNCTION, &[self.t_void, main_fn, 0, fn_ty]);
        let label_words = (self.body[0] >> 16) as usize;
        out.extend(&self.body[..label_words]);
        out.extend(&self.vars);
        out.extend(&self.body[label_words..]);
        put(&mut out, op::FUNCTION_END, &[]);
        out[3] = self.next + 1;
        out
    }
}

impl Be for Builder {
    type V = u32;
    fn k(&mut self, x: u32) -> u32 {
        self.ku(x)
    }
    fn add(&mut self, a: u32, b: u32) -> u32 {
        self.bin(op::I_ADD, a, b)
    }
    fn sub(&mut self, a: u32, b: u32) -> u32 {
        self.bin(op::I_SUB, a, b)
    }
    fn mul(&mut self, a: u32, b: u32) -> u32 {
        self.bin(op::I_MUL, a, b)
    }
    fn mulhi_u(&mut self, a: u32, b: u32) -> u32 {
        let st = self.ty_cached("st_u32u32", |s, id| {
            let t = s.t_u32;
            put(&mut s.types, op::TYPE_STRUCT, &[id, t, t]);
        });
        let r = self.emit(op::U_MUL_EXTENDED, st, &[a, b]);
        let t = self.t_u32;
        self.emit(op::COMPOSITE_EXTRACT, t, &[r, 1])
    }
    fn mulhi_s(&mut self, a: u32, b: u32) -> u32 {
        let st = self.ty_cached("st_i32i32", |s, id| {
            let t = s.t_i32;
            put(&mut s.types, op::TYPE_STRUCT, &[id, t, t]);
        });
        let ti = self.t_i32;
        let (ai, bi) = (self.bitcast(ti, a), self.bitcast(ti, b));
        let r = self.emit(op::S_MUL_EXTENDED, st, &[ai, bi]);
        let h = self.emit(op::COMPOSITE_EXTRACT, ti, &[r, 1]);
        self.tu(h)
    }
    fn and(&mut self, a: u32, b: u32) -> u32 {
        self.bin(op::BITWISE_AND, a, b)
    }
    fn or(&mut self, a: u32, b: u32) -> u32 {
        self.bin(op::BITWISE_OR, a, b)
    }
    fn xor(&mut self, a: u32, b: u32) -> u32 {
        self.bin(op::BITWISE_XOR, a, b)
    }
    fn not(&mut self, a: u32) -> u32 {
        let t = self.t_u32;
        self.emit(op::NOT, t, &[a])
    }
    fn shl(&mut self, a: u32, n: u32) -> u32 {
        let m = self.ku(31);
        let n = self.bin(op::BITWISE_AND, n, m);
        self.bin(op::SHIFT_LEFT, a, n)
    }
    fn shr(&mut self, a: u32, n: u32) -> u32 {
        let m = self.ku(31);
        let n = self.bin(op::BITWISE_AND, n, m);
        self.bin(op::SHIFT_RIGHT_LOGICAL, a, n)
    }
    fn sar(&mut self, a: u32, n: u32) -> u32 {
        let m = self.ku(31);
        let n = self.bin(op::BITWISE_AND, n, m);
        self.bin(op::SHIFT_RIGHT_ARITH, a, n)
    }
    fn ult(&mut self, a: u32, b: u32) -> u32 {
        let c = self.ucmp(op::U_LESS_THAN, a, b);
        self.bool_u(c)
    }
    fn slt(&mut self, a: u32, b: u32) -> u32 {
        let ti = self.t_i32;
        let (ai, bi) = (self.bitcast(ti, a), self.bitcast(ti, b));
        let c = self.ucmp(op::S_LESS_THAN, ai, bi);
        self.bool_u(c)
    }
    fn eq(&mut self, a: u32, b: u32) -> u32 {
        let c = self.ucmp(op::I_EQUAL, a, b);
        self.bool_u(c)
    }
    fn sel(&mut self, c: u32, a: u32, b: u32) -> u32 {
        let cb = self.to_bool(c);
        let t = self.t_u32;
        self.emit(op::SELECT, t, &[cb, a, b])
    }
    fn brev(&mut self, a: u32) -> u32 {
        let t = self.t_u32;
        self.emit(op::BIT_REVERSE, t, &[a])
    }
    fn ctz(&mut self, a: u32) -> u32 {
        let t = self.t_u32;
        self.ext_glsl(glsl::FIND_ILSB, t, &[a])
    }
    fn popc(&mut self, a: u32) -> u32 {
        let t = self.t_u32;
        self.emit(op::BIT_COUNT, t, &[a])
    }
    fn fadd(&mut self, a: u32, b: u32) -> u32 {
        self.fbin(op::F_ADD, a, b)
    }
    fn fsub(&mut self, a: u32, b: u32) -> u32 {
        self.fbin(op::F_SUB, a, b)
    }
    fn fmul(&mut self, a: u32, b: u32) -> u32 {
        self.fbin(op::F_MUL, a, b)
    }
    fn ffma(&mut self, a: u32, b: u32, c: u32) -> u32 {
        let t = self.t_f32;
        let (fa, fb, fc) = (self.tf(a), self.tf(b), self.tf(c));
        let r = self.ext_glsl(glsl::FMA, t, &[fa, fb, fc]);
        self.tu(r)
    }
    fn fmin(&mut self, a: u32, b: u32) -> u32 {
        self.glsl2(glsl::NMIN, a, b)
    }
    fn fmax(&mut self, a: u32, b: u32) -> u32 {
        self.glsl2(glsl::NMAX, a, b)
    }
    fn fneg(&mut self, a: u32) -> u32 {
        let k = self.ku(0x8000_0000);
        self.bin(op::BITWISE_XOR, a, k)
    }
    fn fabs(&mut self, a: u32) -> u32 {
        let k = self.ku(0x7fff_ffff);
        self.bin(op::BITWISE_AND, a, k)
    }
    fn frcp(&mut self, a: u32) -> u32 {
        let one = self.kf(1.0);
        let one_u = self.tu(one);
        self.fbin(op::F_DIV, one_u, a)
    }
    fn frsq(&mut self, a: u32) -> u32 {
        self.glsl1(glsl::INVERSE_SQRT, a)
    }
    fn fsqrt(&mut self, a: u32) -> u32 {
        self.glsl1(glsl::SQRT, a)
    }
    fn fexp2(&mut self, a: u32) -> u32 {
        self.glsl1(glsl::EXP2, a)
    }
    fn flog2(&mut self, a: u32) -> u32 {
        self.glsl1(glsl::LOG2, a)
    }
    fn fsin(&mut self, a: u32) -> u32 {
        let tau = self.kf(std::f32::consts::TAU);
        let tau_u = self.tu(tau);
        let x = self.fbin(op::F_MUL, a, tau_u);
        self.glsl1(glsl::SIN, x)
    }
    fn fcos(&mut self, a: u32) -> u32 {
        let tau = self.kf(std::f32::consts::TAU);
        let tau_u = self.tu(tau);
        let x = self.fbin(op::F_MUL, a, tau_u);
        self.glsl1(glsl::COS, x)
    }
    fn ffloor(&mut self, a: u32) -> u32 {
        self.glsl1(glsl::FLOOR, a)
    }
    fn fceil(&mut self, a: u32) -> u32 {
        self.glsl1(glsl::CEIL, a)
    }
    fn ftrunc(&mut self, a: u32) -> u32 {
        self.glsl1(glsl::TRUNC, a)
    }
    fn frne(&mut self, a: u32) -> u32 {
        self.glsl1(glsl::ROUND_EVEN, a)
    }
    fn fcmp(&mut self, c: FCmp, a: u32, b: u32) -> u32 {
        let (opc, neg) = match c {
            FCmp::Lt => (op::F_ORD_LESS_THAN, false),
            FCmp::Eq => (op::F_ORD_EQUAL, false),
            FCmp::Le => (op::F_ORD_LESS_EQUAL, false),
            FCmp::Gt => (op::F_ORD_GREATER_THAN, false),
            FCmp::Ge => (op::F_ORD_GREATER_EQUAL, false),
            FCmp::Lg | FCmp::Nlg => {
                let l = self.fcmp_raw(op::F_ORD_LESS_THAN, a, b);
                let g = self.fcmp_raw(op::F_ORD_GREATER_THAN, a, b);
                let (lu, gu) = (self.bool_u(l), self.bool_u(g));
                let o = self.bin(op::BITWISE_OR, lu, gu);
                if c == FCmp::Lg {
                    return o;
                }
                let one = self.ku(1);
                return self.bin(op::BITWISE_XOR, o, one);
            }
            FCmp::Nge => (op::F_ORD_GREATER_EQUAL, true),
            FCmp::Ngt => (op::F_ORD_GREATER_THAN, true),
            FCmp::Nle => (op::F_ORD_LESS_EQUAL, true),
            FCmp::Nlt => (op::F_ORD_LESS_THAN, true),
            FCmp::Neq => (op::F_ORD_EQUAL, true),
        };
        let c = self.fcmp_raw(opc, a, b);
        let u = self.bool_u(c);
        if neg {
            let one = self.ku(1);
            self.bin(op::BITWISE_XOR, u, one)
        } else {
            u
        }
    }
    fn f2u(&mut self, a: u32) -> u32 {
        let (tb, tu, tf) = (self.t_bool, self.t_u32, self.t_f32);
        let f = self.tf(a);
        let (k0, kmax) = (self.kf(0.0), self.kf(4_294_967_296.0));
        let pos = self.emit(op::F_ORD_GREATER_THAN, tb, &[f, k0]);
        let big = self.emit(op::F_ORD_GREATER_EQUAL, tb, &[f, kmax]);
        let lim = self.kf(4_294_967_040.0);
        let c = self.ext_glsl(glsl::NMIN, tf, &[f, lim]);
        let c2 = self.ext_glsl(glsl::NMAX, tf, &[c, k0]);
        let safe = self.emit(op::CONVERT_F_TO_U, tu, &[c2]);
        let (z, m) = (self.ku(0), self.ku(u32::MAX));
        let a1 = self.emit(op::SELECT, tu, &[pos, safe, z]);
        self.emit(op::SELECT, tu, &[big, m, a1])
    }
    fn f2i(&mut self, a: u32) -> u32 {
        let (tb, tu, tf, ti) = (self.t_bool, self.t_u32, self.t_f32, self.t_i32);
        let f = self.tf(a);
        let (lo, hi) = (self.kf(-2_147_483_648.0), self.kf(2_147_483_520.0));
        let nan = self.emit(op::IS_NAN, tb, &[f]);
        let k0 = self.kf(0.0);
        let f0 = self.emit(op::SELECT, tf, &[nan, k0, f]);
        let c1 = self.ext_glsl(glsl::NMAX, tf, &[f0, lo]);
        let c2 = self.ext_glsl(glsl::NMIN, tf, &[c1, hi]);
        let r = self.emit(op::CONVERT_F_TO_S, ti, &[c2]);
        self.bitcast(tu, r)
    }
    fn u2f(&mut self, a: u32) -> u32 {
        let t = self.t_f32;
        let r = self.emit(op::CONVERT_U_TO_F, t, &[a]);
        self.tu(r)
    }
    fn i2f(&mut self, a: u32) -> u32 {
        let (t, ti) = (self.t_f32, self.t_i32);
        let si = self.bitcast(ti, a);
        let r = self.emit(op::CONVERT_S_TO_F, t, &[si]);
        self.tu(r)
    }
}
