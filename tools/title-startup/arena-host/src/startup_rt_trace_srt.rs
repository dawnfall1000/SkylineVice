//! Static evidence for retail FXDB effect 753 (`sr_tracing`), not a console packet
//! encoder. Native callers should take engine resources, not materialize these SRTs.
#![allow(dead_code)] // Detached until the integrator connects a native consumer.

pub(crate) const USE_THREAD_DIMENSIONS: u32 = 0x20;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DispatchDimensions {
    pub groups: [u32; 3],
    /// A native shader must exclude invocations outside this limit, not just round up.
    pub thread_limit: Option<[u32; 3]>,
}

impl DispatchDimensions {
    pub fn decode(args: [u32; 3], local: [u16; 3], initiator: u32) -> Option<Self> {
        if local.contains(&0) {
            return None;
        }
        if initiator & USE_THREAD_DIMENSIONS == 0 {
            return Some(Self {
                groups: args,
                thread_limit: None,
            });
        }
        let groups = core::array::from_fn(|i| args[i].div_ceil(u32::from(local[i])));
        Some(Self {
            groups,
            thread_limit: Some(args),
        })
    }
}

/// The two binned selector bits are declaration globals 0B3F3DD6 and the low
/// dword of 0B3F3DD8. At declaration both are one (passes 26/27).
pub(crate) const fn reflection_trace_pass(
    binned: bool,
    variant: bool,
    far: bool,
    mixed: bool,
) -> u8 {
    if binned {
        20 + 4 * mixed as u8 + 2 * variant as u8 + far as u8
    } else {
        18 + far as u8
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StageUserData {
    pub workgroup: [u16; 3],
    pub user_sgprs: u8,
    pub srt_dwords: u8,
    pub srt_start: u8,
    /// Direct kind 4 (PtrInternalGlobalTable), separate from the SRT.
    pub internal_global_pair: Option<u8>,
    pub modifier: u16,
    pub bvh_ops: [u8; 2], // 0xe6 and 0xe7, respectively
}

const WG: [[u16; 3]; 4] = [[8, 8, 1], [64, 1, 1], [8, 4, 1], [32, 1, 1]];
// One row per technique-local pass. Local size, SRT size, occupied user SGPRs,
// dispatch modifier, counts of the two BVH opcodes. Do not equate the counts.
#[rustfmt::skip]
const HEADERS: [(usize, u8, u8, u16, [u8; 2]); 44] = [
    (0,8,8,1,[0,0]), (0,8,8,1,[0,0]), (0,4,4,1,[0,0]), (0,4,4,1,[0,0]), // 0-3
    (0,5,5,1,[0,0]), (0,5,5,1,[0,0]), (0,5,5,1,[0,0]), (0,5,5,1,[0,0]), // 4-7
    (0,5,5,1,[0,0]), (0,5,5,1,[0,0]), (1,5,5,1,[0,0]), (0,5,5,1,[0,0]), // 8-11
    (0,5,5,1,[0,0]), (0,5,5,1,[0,0]), (1,5,5,1,[0,0]), (1,5,5,1,[0,0]), // 12-15
    (1,5,5,1,[0,0]), (0,5,5,1,[0,0]), (2,10,10,0x8001,[9,0]), (2,10,10,0x8001,[21,0]), // 16-19
    (3,10,10,1,[9,0]), (3,10,10,1,[21,0]), (3,10,10,0x8001,[9,0]), (3,10,10,0x8001,[21,0]), // 20-23
    (3,10,12,1,[6,0]), (3,10,12,1,[14,0]), (3,10,12,0x8001,[6,0]), (3,10,12,0x8001,[14,0]), // 24-27
    (2,9,9,0x8001,[0,0]), (3,9,9,0x8001,[0,0]), (3,10,10,0x8001,[9,0]), (3,10,12,0x8001,[0,3]), // 28-31
    (0,6,6,1,[0,0]), (0,6,6,1,[0,0]), (3,9,9,0x8001,[0,0]), (3,9,9,0x8001,[0,0]), // 32-35
    (2,7,7,0x8001,[0,0]), (2,7,7,0x8001,[0,0]), (2,6,6,0x8001,[0,0]), (2,6,6,0x8001,[0,0]), // 36-39
    (2,6,6,0x8001,[0,0]), (3,9,9,0x8001,[0,0]), (3,9,9,0x8001,[0,0]), (0,7,7,1,[0,0]), // 40-43
];

pub(crate) fn stage_user_data(pass: u8) -> Option<StageUserData> {
    let &(wg, srt, user, modifier, bvh_ops) = HEADERS.get(usize::from(pass))?;
    Some(StageUserData {
        workgroup: WG[wg],
        user_sgprs: user,
        srt_dwords: srt,
        srt_start: 0,
        internal_global_pair: (user > srt).then_some(10),
        modifier,
        bvh_ops,
    })
}

/// A read-only structural view. Pointer pairs are opaque guest GPU words and
/// are never read as host pointers. Pair names describe ISA access, not layouts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TracerUserData<'a> {
    pub srt: &'a [u32],
    /// Observed scalar load of the scene-wide table pointer at byte +0xce8.
    pub scene_parent: u64,
    /// Pass-local scalar load base; it is not the scene-wide parent above.
    pub pass_load_base: u64,
    pub internal_global_table: Option<u64>,
}

impl<'a> TracerUserData<'a> {
    pub fn decode(pass: u8, raw: &'a [u32]) -> Option<Self> {
        let stage = stage_user_data(pass)?;
        if stage.bvh_ops == [0, 0] || raw.len() != usize::from(stage.user_sgprs) {
            return None;
        }
        let pair = |i: usize| u64::from(raw[i]) | (u64::from(raw[i + 1]) << 32);
        Some(Self {
            srt: &raw[..usize::from(stage.srt_dwords)],
            scene_parent: pair(2),
            pass_load_base: pair(4),
            internal_global_table: stage.internal_global_pair.map(|i| pair(i.into())),
        })
    }
}

/// Byte offsets in the pass-local table rooted at s[4:5], not in the inline SRT.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TracerTable {
    pub primary_bvh: u16,
    pub other_bvh: Option<u16>,
    pub far_bvh: Option<u16>,
    pub bin_headers_and_coords: Option<[u16; 2]>,
    pub three_word_vbuffer: Option<u16>,
    /// Image descriptors used by image stores. Hash-to-offset correspondence
    /// is not established by this table (the VBuffer is listed separately).
    pub image_writes: &'static [u16],
    pub auxiliary_buffer_writes: &'static [u16],
}

pub(crate) const fn tracer_table(pass: u8) -> Option<TracerTable> {
    let (bvh, other, far, bins, vbuffer, images, buffers): (_, _, _, _, _, &[u16], &[u16]) =
        match pass {
            18 | 19 => (
                0x30,
                Some(0x60),
                if pass == 19 { Some(0x20) } else { None },
                None,
                Some(0x120),
                &[0x130, 0x150, 0x170],
                &[0xe0, 0xf0, 0x100, 0xd0, 0x110],
            ),
            20..=27 => (
                0x40,
                Some(0x70),
                if pass % 2 == 1 { Some(0x10) } else { None },
                Some([0x20, 0x30]),
                Some(0x130),
                &[0x140, 0x160, 0x180],
                &[0xf0, 0x100, 0x110, 0xe0, 0x120],
            ),
            30 | 31 => (
                0x10,
                Some(0x40),
                None,
                Some([0x20, 0x30]),
                None,
                &[],
                &[0xa0],
            ),
            _ => return None,
        };
    Some(TracerTable {
        primary_bvh: bvh,
        other_bvh: other,
        far_bvh: far,
        bin_headers_and_coords: bins,
        three_word_vbuffer: vbuffer,
        image_writes: images,
        auxiliary_buffer_writes: buffers,
    })
}

/// The producer and consumer share coordinates but not descriptor offsets.
/// Pass 17's pass-local table is rooted at s[2:3], unlike the trace shaders.
pub(crate) const GENERATE_BINS_PREFIX_DESCRIPTOR: u16 = 0x10;
pub(crate) const GENERATE_BINS_COUNT_UAV: u16 = 0x50;
pub(crate) const GENERATE_BINS_COORD_UAV: u16 = 0x60;
pub(crate) const RESOLVE_VBUFFER_INPUT: u16 = 0x30; // p36, rooted at s[4:5]
pub(crate) const RESOLVE_VBUFFER_RGBA_UAV: u16 = 0xd0; // p36, rooted at s[4:5]

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TraceScalars {
    pub mode: u32,
    pub scalar2: u32, // 1 for VBuffer, 100 for the shadow recorder; meaning unproven.
    pub branch_bit: bool,
}

impl TraceScalars {
    /// Words presented to 01537B0 before the program-specific SGPR base is added.
    pub const fn recorder_words(self) -> [u32; 4] {
        [self.mode, 0, self.scalar2, self.branch_bit as u32]
    }
}

/// Pass 17's output (`v_lshl_or_b32` at +0x5fc) and the binned tracers' input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PixelCoord {
    pub x: u16,
    pub y: u16,
}

impl PixelCoord {
    pub const fn from_word(word: u32) -> Self {
        Self {
            x: word as u16,
            y: (word >> 16) as u16,
        }
    }

    pub const fn words(self) -> u32 {
        self.x as u32 | ((self.y as u32) << 16)
    }
}

/// One word per 32-ray workgroup. Pass 15 writes the chunk table; passes 20–27
/// and 30/31 index it by workgroup X and fetch coordinates at `base + lane`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RayBinChunk {
    pub base: u32,
    pub lanes: u8,
}

impl RayBinChunk {
    pub const fn decode(word: u32) -> Self {
        let count = (word >> 27) as u8;
        Self {
            base: word & 0x07ff_ffff,
            lanes: if count == 0 { 32 } else { count },
        }
    }

    pub fn ray_index(self, lane: u8) -> Option<u32> {
        (lane < self.lanes).then(|| self.base + u32::from(lane))
    }
}

/// One stock three-dword VBuffer store branch, not a complete native hit codec.
/// See pass 18 +0x5c44..+0x5d24. Miss and escape branches are distinct.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct VBufferWords(pub [u32; 3]);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct VBufferFields {
    pub f16_or_status: u16,
    pub flag0: bool,
    pub quantized0: u16,
    pub field0_hi: u8,
    pub key_low10: u16,
    pub field1_mid7: u8,
    pub field1_hi15: u16,
    pub quantized1: u16,
    pub field2_mid17: u32,
    pub flags2: u8,
}

impl VBufferWords {
    pub const fn fields(self) -> VBufferFields {
        let [a, b, c] = self.0;
        VBufferFields {
            f16_or_status: (a & 0x7fff) as u16,
            flag0: a & 0x8000 != 0,
            quantized0: ((a >> 16) & 0x7ff) as u16,
            field0_hi: (a >> 27) as u8,
            key_low10: (b & 0x3ff) as u16,
            field1_mid7: ((b >> 10) & 0x7f) as u8,
            field1_hi15: (b >> 17) as u16,
            quantized1: (c & 0x7ff) as u16,
            field2_mid17: (c >> 11) & 0x1ffff,
            flags2: (c >> 28) as u8,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PassSelection {
    Fixed(u8),
    Range(u8, u8),
    MaterialEffect,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArgumentOffset {
    Zero,
    /// Choose bytes 0/64 or 32/96 (second 32-byte slot in each extent).
    ExtentClass {
        second_slot: bool,
    },
    /// The caller chooses a 32-byte argument slot, not a launch dimension or flag.
    ShaderBin,
}

impl ArgumentOffset {
    pub fn bytes(self, wide_extent: bool, bin: u32) -> Option<u32> {
        match self {
            Self::Zero => Some(0),
            Self::ExtentClass { second_slot } => {
                Some(64 * u32::from(wide_extent) + 32 * u32::from(second_slot))
            }
            Self::ShaderBin => bin.checked_mul(32),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DispatchSource {
    ScheduledGroups,
    Indirect {
        elf_cell: u32,
        mode_indexed: bool,
        offset: ArgumentOffset,
    },
    ShaderBinArguments {
        elf_cell: u32,
        indexed_bank: bool,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RecorderSite {
    pub recorder: u32,
    pub dispatch_call: u32,
    pub passes: PassSelection,
    pub scalar_count: Option<u8>,
    pub source: DispatchSource,
}

use DispatchSource::*;
use PassSelection::*;
const MODE_ARGS: u32 = 0x0b3f4370;
const BIN_ARGS: u32 = 0x0b3f4038;
const fn indirect(elf_cell: u32, mode_indexed: bool, offset: ArgumentOffset) -> DispatchSource {
    Indirect {
        elf_cell,
        mode_indexed,
        offset,
    }
}
const fn mode_offset(second_slot: bool) -> DispatchSource {
    indirect(MODE_ARGS, true, ArgumentOffset::ExtentClass { second_slot })
}
const fn shader_bin(indexed_bank: bool) -> DispatchSource {
    ShaderBinArguments {
        elf_cell: 0x0b3f41e0,
        indexed_bank,
    }
}
const fn site(
    recorder: u32,
    dispatch_call: u32,
    passes: PassSelection,
    scalar_count: Option<u8>,
    source: DispatchSource,
) -> RecorderSite {
    RecorderSite {
        recorder,
        dispatch_call,
        passes,
        scalar_count,
        source,
    }
}

/// ELF VAs. `scalar_count` describes the preceding stock writer, not active SGPRs.
#[rustfmt::skip]
pub(crate) const RECORDER_SITES: &[RecorderSite] = &[
    site(0x0632d750,0x0632dd8b,Fixed(0),Some(4),ScheduledGroups),
    site(0x0632d750,0x0632de46,Fixed(0),Some(4),ScheduledGroups),
    site(0x0632d750,0x0632ea09,Range(1,3),Some(4),ScheduledGroups),
    site(0x0632eaf0,0x0632f078,Fixed(13),Some(1),mode_offset(false)),
    site(0x0632f110,0x0632fb3d,Fixed(14),Some(2),ScheduledGroups),
    site(0x0632f110,0x0633089e,Range(4,9),Some(2),mode_offset(false)),
    site(0x0632f110,0x06330bd8,Fixed(10),Some(1),ScheduledGroups),
    site(0x0632f110,0x0633127a,Range(11,12),Some(1),mode_offset(false)),
    site(0x0632f110,0x06331703,Fixed(15),Some(2),ScheduledGroups),
    site(0x0632f110,0x06331989,Fixed(16),Some(2),ScheduledGroups),
    site(0x0632f110,0x06331e00,Fixed(17),Some(2),mode_offset(false)),
    site(0x0632f110,0x06332bc4,Range(18,19),Some(4),mode_offset(true)),
    site(0x0632f110,0x06332d11,Range(20,27),Some(4),indirect(BIN_ARGS,false,ArgumentOffset::Zero)),
    site(0x06332f60,0x06333390,Range(32,33),Some(1),mode_offset(false)),
    site(0x06335980,0x0633602e,Fixed(31),Some(4),indirect(BIN_ARGS,false,ArgumentOffset::Zero)),
    site(0x063374a0,0x06337d7b,MaterialEffect,Some(4),shader_bin(true)),
    site(0x063374a0,0x063383b6,Fixed(41),Some(3),shader_bin(false)),
    site(0x063374a0,0x063387ab,Fixed(36),Some(1),mode_offset(true)),
    site(0x063374a0,0x06338ac7,Fixed(34),Some(3),shader_bin(false)),
    site(0x063374a0,0x06339154,Range(38,40),Some(1),mode_offset(true)),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct EngineSemantic {
    pub id_cell: u32,
    pub hash: u32,
    pub class: u8,
}

/// Producer paths confirmed by CPU stores. The hash identifies the binding,
/// not a unique SRT offset, resource type, or meaning in every shader variant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EngineSource {
    Cell(u32),
    ModeCell(u32),
    SceneRootArray(u32),
    SceneVersionedViewArray(u32),
}
use EngineSource::*;
#[rustfmt::skip]
pub(crate) const ENGINE_BINDINGS: &[(EngineSemantic, EngineSource)] = &[
    (EngineSemantic { id_cell: 0x0bdb05f0, hash: 0x4c24f4e0, class: 0 }, SceneRootArray(0x08)),
    (EngineSemantic { id_cell: 0x0bdb05f2, hash: 0x7a032465, class: 0 }, SceneRootArray(0x08)),
    (EngineSemantic { id_cell: 0x0bed1a6c, hash: 0xe670e259, class: 0 }, SceneRootArray(0x08)),
    (EngineSemantic { id_cell: 0x0bdb05f6, hash: 0x3d66a9cf, class: 0 }, SceneVersionedViewArray(0x68)),
    (EngineSemantic { id_cell: 0x0bdb05f8, hash: 0x95fb3cde, class: 0 }, SceneVersionedViewArray(0x68)),
    (EngineSemantic { id_cell: 0x0b3f46da, hash: 0x80a5868d, class: 0 }, Cell(0x0b3f4108)), // p17
    (EngineSemantic { id_cell: 0x0b3f46d6, hash: 0x0c0c53c3, class: 0 }, ModeCell(0x0b3f4050)),
    (EngineSemantic { id_cell: 0x0b3f46d2, hash: 0x046e49bd, class: 0 }, ModeCell(0x0b3f4000)), // p36 VBuffer read
    (EngineSemantic { id_cell: 0x0b3f46e0, hash: 0x92e97155, class: 0 }, ModeCell(0x0b3f42f0)),
    (EngineSemantic { id_cell: 0x0b3f46dc, hash: 0xa4587316, class: 0 }, ModeCell(0x0b3f4130)),
    (EngineSemantic { id_cell: 0x0b3f46de, hash: 0x64da7a60, class: 0 }, Cell(0x0b3f4118)),
    (EngineSemantic { id_cell: 0x0b3f4708, hash: 0x23c22abf, class: 1 }, Cell(0x0b3f4040)), // p14,15
    (EngineSemantic { id_cell: 0x0b3f46f4, hash: 0xfb8f659a, class: 1 }, Cell(0x0b3f4170)), // p14,16,17
    (EngineSemantic { id_cell: 0x0b3f46f4, hash: 0xfb8f659a, class: 1 }, Cell(0x0b3f4190)), // p18-27
    (EngineSemantic { id_cell: 0x0b3f46f4, hash: 0xfb8f659a, class: 1 }, ModeCell(0x0b3f4020)), // p31
    (EngineSemantic { id_cell: 0x0b3f46f6, hash: 0x253fb8fa, class: 1 }, ModeCell(0x0b3f4150)), // p17
    (EngineSemantic { id_cell: 0x0b3f46f6, hash: 0x253fb8fa, class: 1 }, ModeCell(0x0b3f4020)), // p18-27
    (EngineSemantic { id_cell: 0x0b3f46f8, hash: 0xda622340, class: 1 }, Cell(0x0b3f4198)), // p18-27
    (EngineSemantic { id_cell: 0x0b3f46fa, hash: 0xec4bc713, class: 1 }, ModeCell(0x0b3f40b0)),
    (EngineSemantic { id_cell: 0x0b3f46ea, hash: 0x3419adf4, class: 1 }, ModeCell(0x0b3f3ee0)), // p36,38-41
    (EngineSemantic { id_cell: 0x0b3f46ec, hash: 0x28ec979a, class: 1 }, ModeCell(0x0b3f3f20)),
    (EngineSemantic { id_cell: 0x0b3f46f2, hash: 0xaad070d1, class: 1 }, ModeCell(0x0b3f42b0)),
    (EngineSemantic { id_cell: 0x0b3f4702, hash: 0x7658ce48, class: 1 }, ModeCell(0x0b3f4070)),
    (EngineSemantic { id_cell: 0x0b3f4706, hash: 0xbab4d547, class: 1 }, ModeCell(0x0b3f3f60)),
];
