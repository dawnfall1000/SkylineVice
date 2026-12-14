//! MV-15 (range 81) im records, 036B7D2E..036B8D8B: the per-record loop over
//! `[0BDAF818]` (stride 0x60, `[0BDAF814]` records, capacity `[0BDAF810]`)
//! in stock order through [`sv_frame::startup_unlit_boxes::record_frame`].
//!
//! Entry for the plan's `ContextBlock::On { records }` step:
//! [`record_im_records`]. The block-level timer begin/end stay with the caller
//! (`NativeStep::GpuTimerBegin`, nothing recorded).
//!
//! Owned here: the live record read (capacity bound, stock count reload at
//! 036B7D2E), the decode, the shape switch (09D2F714, `> 3` = no draw), the
//! `im` publication check behind R2, and the row-180 mesh lookup for R4.
//! Not yet native, refused by name at the first draw (R4): the attachments
//! MV-15 draws into, the camera-constant publication of the record matrix
//! (011DE310 / the R4a inline publish) and its R5 restore, and the Vulkan
//! state of the three fixed-function ids `0BDAF820/822/824`. The renderer
//! context `[fs:-0x28]` is null in the native job, so none of them can be read
//! from guest context fields.
use crate::{
    native_geometry::title_mem::{ImageMemory, TitleMemory},
    native_mainview::job::log_once,
    startup_output::startup_row180_geometry,
};
use anyhow::{Context, Result, bail, ensure};
use sv_frame::{
    frame_graph::JobCtx,
    startup_unlit_boxes::{
        FrameSummary, RECORD_STRIDE, UNLIT_SELECTOR, UnlitBoxRecord, UnlitBoxRecorder, UnlitMesh,
        record_frame,
    },
};

/// `dword 0BDAF810`: capacity of the record array.
const RECORD_CAPACITY: u32 = 0x0BDA_F810;
/// `dword 0BDAF814`: visible record count (block gate 036B7B6C, reload 036B7D2E).
const RECORD_COUNT: u32 = 0x0BDA_F814;
/// `qword 0BDAF818`: the 0x60-byte records.
const RECORD_ARRAY: u32 = 0x0BDA_F818;
/// `byte 0BDAF820`, `word 0BDAF822`, `word 0BDAF824`: the fixed-function ids
/// 036B7B79..036B7D22 pushes into ctx +0x1221C / +0x1221E / +0x12228.
const STATE_IDS: [u32; 3] = [0x0BDA_F820, 0x0BDA_F822, 0x0BDA_F824];
/// `qword 0BDAF828` / `byte 0BDAF830`: im effect and technique selector (R2).
const IM_EFFECT: u32 = 0x0BDA_F828;
const IM_SELECTOR: u32 = 0x0BDA_F830;

/// What one MV-15 im block did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ImRecordsReceipt {
    pub(crate) summary: FrameSummary,
}

/// Reads the live list exactly as 036B7D2E does and runs the stock per-record
/// loop. `records` is the plan's `On { records }` count; stock reloads the
/// cell, so the reloaded value is used and a difference is logged once.
pub(crate) fn record_im_records(ctx: &mut JobCtx<'_>, records: u32) -> Result<ImRecordsReceipt> {
    let mem = ImageMemory::live()?;
    let image = sv_core::startup_core_win32::title_image()
        .context("im records: title image is not attached")?
        .0;
    let count = mem.u32_at(mem.global(RECORD_COUNT))?;
    if count != records {
        log_once("mv15-im-count-reload", || {
            format!("MV-15 im records: plan count {records}, 036B7D2E reload {count}")
        });
    }
    let ids = (
        mem.u8_at(mem.global(STATE_IDS[0]))?,
        mem.u16_at(mem.global(STATE_IDS[1]))?,
        mem.u16_at(mem.global(STATE_IDS[2]))?,
    );
    log_once("mv15-im-state-ids", || {
        format!("MV-15 im fixed-function ids [0BDAF820]={:#x} [0BDAF822]={:#x} [0BDAF824]={:#x}", ids.0, ids.1, ids.2)
    });
    if count == 0 {
        // 036B7D3B: zero after the reload goes straight to 036B8D8B.
        return Ok(ImRecordsReceipt { summary: FrameSummary::default() });
    }
    let capacity = mem.u32_at(mem.global(RECORD_CAPACITY))?;
    ensure!(
        count <= capacity,
        "im record count [0BDAF814]={count} exceeds capacity [0BDAF810]={capacity}"
    );
    let array = mem.global_ptr(RECORD_ARRAY)?;
    ensure!(array != 0, "im records: [0BDAF818] is null with {count} records");
    let mut bytes = vec![0u8; count as usize * RECORD_STRIDE];
    mem.read(array, &mut bytes)?;
    let decoded = UnlitBoxRecord::decode_live(&bytes, count, capacity)?;

    let mut recorder = LiveRecorder {
        image,
        effect: mem.global_ptr(IM_EFFECT)?,
        selector: mem.u8_at(mem.global(IM_SELECTOR))?,
        recording: ctx.segment().is_some(),
        census: census(image, &decoded),
    };
    // R4 consumes the main-view view-projection only through the native camera
    // publication, which is one of the refused inputs; the CPU rows are
    // computed against identity here and never reach the GPU.
    const IDENTITY: [[f32; 4]; 4] =
        [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]];
    let summary = record_frame(&mut recorder, &decoded, &IDENTITY)?;
    log_once("mv15-im-recorded", || format!("MV-15 im records {summary:?}"));
    Ok(ImRecordsReceipt { summary })
}

/// Shape histogram and native mesh availability, reported with the refusal.
fn census(image: usize, records: &[UnlitBoxRecord]) -> String {
    let mut shapes = std::collections::BTreeMap::<String, usize>::new();
    for rec in records {
        *shapes.entry(format!("{:?}", rec.shape)).or_default() += 1;
    }
    let meshes: Vec<String> = [UnlitMesh::Bf00f28, UnlitMesh::Box, UnlitMesh::Bf00f38, UnlitMesh::Bf00f40]
        .iter()
        .map(|&m| {
            let state = match startup_row180_geometry::geometry(image, m.bank_index()) {
                Ok(Some(g)) => format!("native/{}", g.index_count),
                Ok(None) => "absent".into(),
                Err(e) => format!("error {e:#}"),
            };
            format!("{:08X}={state}", m.slot_va())
        })
        .collect();
    format!("records={} shapes={shapes:?} meshes=[{}]", records.len(), meshes.join(" "))
}

struct LiveRecorder {
    image: usize,
    effect: usize,
    selector: u8,
    recording: bool,
    census: String,
}

impl UnlitBoxRecorder for LiveRecorder {
    fn query_begin(&mut self, rec: &UnlitBoxRecord) -> Result<()> {
        // R1 = PrepareDeferredLightingContextWork: SetCx(GpuTimerBeginRegisterList)
        // + EventWrite(57), GPU timing only (as NativeStep::GpuTimerBegin).
        log_once("mv15-im-query-begin", || {
            format!("MV-15 im R1 query begin (slot {}) records nothing natively", rec.query_slot)
        });
        Ok(())
    }

    fn select_pass(&mut self) -> Result<()> {
        // R2: the pipeline is the native row-180 `im` publication; any other
        // table would bind a console pass pair natively.
        ensure!(
            self.effect != 0
                && crate::startup_output::startup_row180_tail::unlit::skylinevice_row180_unlit_is_native(self.image, self.effect) == 1,
            "im effect [0BDAF828]={:#x} is not the native row-180 publication",
            self.effect
        );
        ensure!(
            self.selector == UNLIT_SELECTOR,
            "im selector [0BDAF830]={:#x} is not technique 8E1ECA88 ({UNLIT_SELECTOR:#x})",
            self.selector
        );
        Ok(())
    }

    fn record_mesh(&mut self, mesh: UnlitMesh, rec: &UnlitBoxRecord, _: &[[f32; 4]; 4]) -> Result<()> {
        let mut missing = Vec::new();
        match startup_row180_geometry::geometry(self.image, mesh.bank_index()) {
            Ok(Some(g)) if g.index_count == mesh.counts()[1] => {}
            Ok(Some(g)) => missing.push(format!("mesh {:08X} has {} indices", mesh.slot_va(), g.index_count)),
            Ok(None) => missing.push(format!("mesh {:08X} has no native buffers", mesh.slot_va())),
            Err(e) => missing.push(format!("mesh {:08X}: {e:#}", mesh.slot_va())),
        }
        if !self.recording {
            missing.push("no job command segment".into());
        }
        missing.push("MV-15 colour/depth attachments: no native owner of the targets bound at range-81 entry".into());
        missing.push(
            "record matrix camera publication (R4a inline / 011DE310 into [fs:-0x20]) and its R5 restore: \
             not native"
                .into(),
        );
        missing.push("Vulkan colour/depth/raster state of ids [0BDAF820/822/824]: no native decoder named".into());
        bail!(
            "MV-15 im record (slot {}, {:?}) draw of {mesh:?} not recordable: {}; {}",
            rec.query_slot,
            rec.shape,
            missing.join("; "),
            self.census
        )
    }

    fn restore_camera(&mut self) -> Result<()> {
        bail!("MV-15 im R5 camera restore (ActivateViewportCameraConstants 036B8A14) has no native owner")
    }

    fn query_end(&mut self, rec: &UnlitBoxRecord) -> Result<()> {
        // R6: DcbEventWrite(57) / CbReleaseMem on the record's query slot.
        log_once("mv15-im-query-end", || {
            format!("MV-15 im R6 query end (slot {}) records nothing natively", rec.query_slot)
        });
        Ok(())
    }
}
