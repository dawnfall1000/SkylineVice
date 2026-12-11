//! The 51 render-job enqueue rows of spec S5 plus the scheduler-registered hair callback (type 62, t_4d7717fa) (`docs/engine/native-renderer-spec/S5/job_table.tsv`).
//! Generated from that TSV; `ranges` is the scan's upper bound of `SwitchRetailLegacyCommandRange`
//! immediates in the body (S5 section 10 item 12: bodies > 0x30000 bytes are candidates only).

/// Boundary side of the job body (`boundary.tsv`, S5 job table).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BoundarySide { Mixed, Renderer, GameCore, NotInBoundarySet }

/// One enqueue site and the job function it stores into the record (`rec+8`).
#[derive(Clone, Copy, Debug)]
pub struct JobRow {
    pub job_type: u32,
    /// ELF VA of the producer (`BuildDrawList` slot or helper caller).
    pub enqueue_fn: u32,
    /// ELF VA of the job body; the registry key.
    pub job_fn: u32,
    pub name: &'static str,
    pub side: BoundarySide,
    pub agc_imports: u32,
    pub ranges: &'static [u16],
    pub body_bytes: u32,
    pub family: &'static str,
    pub contract: &'static str,
}

#[rustfmt::skip]
pub static JOB_TABLE: [JobRow; 52] = [
    JobRow { job_type: 1, enqueue_fn: 0x01912260, job_fn: 0x0369E590, name: "MainViewRenderPhase_ExecuteJob", side: BoundarySide::Mixed, agc_imports: 31, ranges: &[62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 78, 79, 80, 81, 82, 83], body_bytes: 196608, family: "MAINVIEW", contract: "FG-MV" },
    JobRow { job_type: 6, enqueue_fn: 0x01911910, job_fn: 0x011F7C30, name: "RenderPhaseType6_ExecuteJob", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[], body_bytes: 2768, family: "SMALL", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 7, enqueue_fn: 0x01911630, job_fn: 0x011ED730, name: "RenderPhaseType7_ExecuteJob", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[18], body_bytes: 4784, family: "SMALL(range18)", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 8, enqueue_fn: 0x019117A0, job_fn: 0x011F4F10, name: "RenderPhaseType8_ExecuteJob", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[19, 20], body_bytes: 336, family: "BARRIER(range19/20)", contract: "FG-JOB-SMALL" },
    JobRow { job_type: 11, enqueue_fn: 0x01917080, job_fn: 0x03256CB0, name: "sub_3256CB0", side: BoundarySide::Renderer, agc_imports: 2, ranges: &[88, 90, 104, 107, 108, 109, 110, 111], body_bytes: 153824, family: "FIRSTPERSON-WEAPON", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 13, enqueue_fn: 0x01917080, job_fn: 0x02E51B10, name: "sub_2E51B10", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[112], body_bytes: 196608, family: "FIRSTPERSON-WEAPON", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 14, enqueue_fn: 0x01917080, job_fn: 0x0120B340, name: "sub_120B340", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[112, 122, 124, 126], body_bytes: 11744, family: "FIRSTPERSON-WEAPON", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 15, enqueue_fn: 0x01911FC0, job_fn: 0x011F5B30, name: "RunRetailSecondaryTemporalReconstruction", side: BoundarySide::Mixed, agc_imports: 0, ranges: &[135], body_bytes: 880, family: "SECONDARY-VIEW", contract: "FG-SEC" },
    JobRow { job_type: 16, enqueue_fn: 0x01911D20, job_fn: 0x011F5720, name: "DispatchRetailSecondaryFrameCompanionWork", side: BoundarySide::Mixed, agc_imports: 0, ranges: &[191], body_bytes: 1040, family: "SECONDARY-VIEW", contract: "FG-SEC" },
    JobRow { job_type: 17, enqueue_fn: 0x01916F30, job_fn: 0x0249A640, name: "RenderPhaseType17_ExecuteJob", side: BoundarySide::Renderer, agc_imports: 2, ranges: &[4, 11], body_bytes: 13728, family: "EARLY-SCENE(range4/11)", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 18, enqueue_fn: 0x019113C0, job_fn: 0x02D73FC0, name: "sub_2D73FC0", side: BoundarySide::Renderer, agc_imports: 1, ranges: &[37], body_bytes: 196608, family: "SCENE-A(range37)", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 19, enqueue_fn: 0x01916370, job_fn: 0x00136AA0, name: "sub_136AA0", side: BoundarySide::NotInBoundarySet, agc_imports: 0, ranges: &[], body_bytes: 64, family: "CAMERA-RESET", contract: "FG-JOB-SMALL" },
    JobRow { job_type: 20, enqueue_fn: 0x06456E50, job_fn: 0x000012D0, name: "NullVirtual_ret", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[], body_bytes: 0, family: "EMPTY", contract: "FG-JOB-SMALL" },
    JobRow { job_type: 21, enqueue_fn: 0x01915C20, job_fn: 0x011F8700, name: "ShadowMapRenderPhase_ExecuteJob", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[53], body_bytes: 6160, family: "SHADOW", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 27, enqueue_fn: 0x01915DA0, job_fn: 0x011F3450, name: "sub_11F3450", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[54], body_bytes: 2704, family: "SHADOW", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 28, enqueue_fn: 0x01915DA0, job_fn: 0x011D8740, name: "sub_11D8740", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[46, 54], body_bytes: 8832, family: "SHADOW", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 30, enqueue_fn: 0x01916C90, job_fn: 0x02DA4F70, name: "sub_2DA4F70", side: BoundarySide::Renderer, agc_imports: 1, ranges: &[178, 183], body_bytes: 196608, family: "UI-COMPOSITE", contract: "FG-UI" },
    JobRow { job_type: 32, enqueue_fn: 0x0627DEC5, job_fn: 0x011F50E0, name: "SwitchRangeAndResetRetailCameraBindings", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[], body_bytes: 64, family: "CAMERA-RESET+RANGE", contract: "FG-JOB-SMALL" },
    JobRow { job_type: 33, enqueue_fn: 0x01911BD0, job_fn: 0x011F5060, name: "RunTerrainCallbackGatedByEnableByte", side: BoundarySide::GameCore, agc_imports: 0, ranges: &[34, 35], body_bytes: 128, family: "TERRAIN-CALLBACK", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 36, enqueue_fn: 0x01912110, job_fn: 0x02BB3B70, name: "sub_2BB3B70", side: BoundarySide::NotInBoundarySet, agc_imports: 0, ranges: &[], body_bytes: 48, family: "DECORATION/DECAL", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 36, enqueue_fn: 0x019169F0, job_fn: 0x03180380, name: "ProcessDecalHitDetectionPass_Candidate", side: BoundarySide::Renderer, agc_imports: 3, ranges: &[21, 22, 23, 26, 27, 28, 29, 30, 31], body_bytes: 50416, family: "DECORATION/DECAL", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 40, enqueue_fn: 0x01911A80, job_fn: 0x01202680, name: "RenderPhaseType40_ExecuteJob", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[60], body_bytes: 224, family: "SCENE-B", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 41, enqueue_fn: 0x037E7400, job_fn: 0x0198D4A0, name: "TopDownCascadeRenderPhase_ExecuteJob", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[36], body_bytes: 10784, family: "TOPDOWN-CASCADE", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 42, enqueue_fn: 0x01916600, job_fn: 0x011F3EE0, name: "RenderPhaseType42_ExecuteJob", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[56], body_bytes: 3584, family: "SCENE-B", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 43, enqueue_fn: 0x06459700, job_fn: 0x06459850, name: "RenderPhaseType43_ExecuteJob", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[61], body_bytes: 11392, family: "SCENE-C", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 44, enqueue_fn: 0x01916DE0, job_fn: 0x01361760, name: "RenderPhaseType44_ExecuteJob", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[14, 17], body_bytes: 13088, family: "SCENE-C", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 45, enqueue_fn: 0x019168A0, job_fn: 0x01317B80, name: "RasterizeAndReduceQueuedColorPickerRequests", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[12], body_bytes: 5680, family: "COLOR-PICKER", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 46, enqueue_fn: 0x01916B40, job_fn: 0x011F6050, name: "sub_11F6050", side: BoundarySide::NotInBoundarySet, agc_imports: 0, ranges: &[], body_bytes: 32, family: "EMPTY", contract: "FG-JOB-SMALL" },
    JobRow { job_type: 47, enqueue_fn: 0x01911E70, job_fn: 0x011F61C0, name: "sub_11F61C0", side: BoundarySide::NotInBoundarySet, agc_imports: 0, ranges: &[], body_bytes: 32, family: "EMPTY", contract: "FG-JOB-SMALL" },
    JobRow { job_type: 48, enqueue_fn: 0x01915DA0, job_fn: 0x011E5B70, name: "RenderPhaseType22_ExecuteJobAlt", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[54], body_bytes: 4032, family: "SHADOW(alt)", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 58, enqueue_fn: 0x01916750, job_fn: 0x001236D0, name: "EmitRetailComputeDispatchStateFlush_1236D0", side: BoundarySide::Renderer, agc_imports: 22, ranges: &[32, 33], body_bytes: 16288, family: "COMPUTE-FLUSH", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 60, enqueue_fn: 0x06469A90, job_fn: 0x0645D930, name: "RenderPhaseType60_ExecuteJob", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[131], body_bytes: 24624, family: "SCENE-D(range131)", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 62, enqueue_fn: 0x0627DFA0, job_fn: 0x06F684C0, name: "RunHairKeyBankTransferCallback", side: BoundarySide::Mixed, agc_imports: 0, ranges: &[0], body_bytes: 33056, family: "SCHEDULER-HAIR", contract: "FG-SCHED" },
    JobRow { job_type: 64, enqueue_fn: 0x064FE420, job_fn: 0x06F705E0, name: "RunRetailSchedulerFrameCallbackThird", side: BoundarySide::Mixed, agc_imports: 0, ranges: &[192], body_bytes: 7232, family: "SCHEDULER-THIRD", contract: "FG-SCHED" },
    JobRow { job_type: 65, enqueue_fn: 0x064564B0, job_fn: 0x02E33470, name: "sub_2E33470", side: BoundarySide::Renderer, agc_imports: 23, ranges: &[], body_bytes: 124560, family: "MESHLET-CULL/COMPOSITE", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 66, enqueue_fn: 0x019174A0, job_fn: 0x0134EF90, name: "RenderBillboardBatchesFrameJob", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[], body_bytes: 10544, family: "BILLBOARDS/THIN", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 66, enqueue_fn: 0x06454820, job_fn: 0x06454CF0, name: "RenderPhaseType66_ThinJob", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[40], body_bytes: 7888, family: "BILLBOARDS/THIN", contract: "FG-JOBS-SPEC-ELSEWHERE" },
    JobRow { job_type: 68, enqueue_fn: 0x01917610, job_fn: 0x012031A0, name: "sub_12031A0", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[], body_bytes: 10320, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 69, enqueue_fn: 0x01917610, job_fn: 0x011FD3C0, name: "sub_11FD3C0", side: BoundarySide::Renderer, agc_imports: 1, ranges: &[], body_bytes: 1616, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 70, enqueue_fn: 0x01917610, job_fn: 0x01200FF0, name: "sub_1200FF0", side: BoundarySide::Renderer, agc_imports: 1, ranges: &[], body_bytes: 3744, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 71, enqueue_fn: 0x01917610, job_fn: 0x011FC350, name: "sub_11FC350", side: BoundarySide::Renderer, agc_imports: 1, ranges: &[], body_bytes: 1952, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 72, enqueue_fn: 0x01917610, job_fn: 0x0091F4A0, name: "sub_91F4A0", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[], body_bytes: 5856, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 73, enqueue_fn: 0x01917610, job_fn: 0x01201E90, name: "sub_1201E90", side: BoundarySide::Renderer, agc_imports: 1, ranges: &[], body_bytes: 2032, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 74, enqueue_fn: 0x01917610, job_fn: 0x012059F0, name: "sub_12059F0", side: BoundarySide::Renderer, agc_imports: 1, ranges: &[], body_bytes: 8384, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 75, enqueue_fn: 0x01917610, job_fn: 0x011FCAF0, name: "sub_11FCAF0", side: BoundarySide::Renderer, agc_imports: 1, ranges: &[], body_bytes: 2256, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 76, enqueue_fn: 0x01917610, job_fn: 0x011FDA10, name: "sub_11FDA10", side: BoundarySide::Renderer, agc_imports: 1, ranges: &[], body_bytes: 1760, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 77, enqueue_fn: 0x01917610, job_fn: 0x011FE4A0, name: "sub_11FE4A0", side: BoundarySide::Renderer, agc_imports: 1, ranges: &[], body_bytes: 1648, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 79, enqueue_fn: 0x01917610, job_fn: 0x011E9820, name: "sub_11E9820", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[43], body_bytes: 8624, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 80, enqueue_fn: 0x01917610, job_fn: 0x026A4070, name: "sub_26A4070", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[], body_bytes: 196608, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 81, enqueue_fn: 0x01917610, job_fn: 0x011DB0C0, name: "sub_11DB0C0", side: BoundarySide::Renderer, agc_imports: 0, ranges: &[48], body_bytes: 12240, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 82, enqueue_fn: 0x01917610, job_fn: 0x0315CB80, name: "sub_315CB80", side: BoundarySide::Renderer, agc_imports: 7, ranges: &[50, 51, 52], body_bytes: 145392, family: "VISIBILITY-PHASE-2(types68-82)", contract: "FG-VIS" },
    JobRow { job_type: 90, enqueue_fn: 0x0627E12A, job_fn: 0x02083D80, name: "sub_2083D80", side: BoundarySide::Renderer, agc_imports: 2, ranges: &[], body_bytes: 196608, family: "WORLD-CB(row181)", contract: "FG-JOBS-SPEC-ELSEWHERE" },
];

/// The table row of a job function VA, if the static map knows it.
pub fn job_row(job_fn: u32) -> Option<&'static JobRow> {
    JOB_TABLE.iter().find(|row| row.job_fn == job_fn)
}
