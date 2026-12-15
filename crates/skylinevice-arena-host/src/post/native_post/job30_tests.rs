//! GPU-free tests of the job-30 W0 scaffolding: step 4 output selection, the post frame record
//! over the selected output lease, its output-write tracking, phase flags and the step 6
//! `UiCompositePostBank` condition. Mock handles below are never passed to Vulkan.

use std::collections::BTreeMap;
use std::sync::Arc;

use ash::vk::{self, Handle};
use sv_frame::FrameGeneration;
use sv_frame::startup_regular_finish::{RegularPrimarySource, RegularPrimaryWrite};

use super::compute::ImageFacts;
use super::frame_contract::PostFrame;
use super::job30::{self, PhaseFlags};
use super::output_select::{self, *};
use crate::native_geometry::title_mem::{FakeMemory, TitleMemory};

const MOCK_IMAGE: u64 = 0x51;

fn mock_facts() -> ImageFacts {
    ImageFacts {
        image: vk::Image::from_raw(MOCK_IMAGE),
        view: vk::ImageView::from_raw(MOCK_IMAGE + 1),
        image_type: vk::ImageType::TYPE_2D,
        view_type: vk::ImageViewType::TYPE_2D,
        view_format: vk::Format::R8G8B8A8_UNORM,
        extent: vk::Extent3D { width: 1920, height: 1080, depth: 1 },
        mips: 1,
        layers: 1,
        samples: vk::SampleCountFlags::TYPE_1,
        tiling: vk::ImageTiling::OPTIMAL,
        usage: vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::STORAGE,
        view_usage: vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::STORAGE,
        components: vk::ComponentMapping::default(),
        view_range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1),
        allocation_generation: 3,
    }
}

fn mock_recording() -> FrameGeneration {
    FrameGeneration::synthetic(9, 12)
}

/// A post frame record over a mock primary lease (shared with `tests.rs`).
pub(super) fn mock_frame(view: i32) -> PostFrame {
    output_select::post_frame(
        view,
        SelectedOutputLease {
            frame: mock_recording(),
            world_frame: true,
            // CPU structural model only: no recorder accepts these mock objects in these tests.
            facts: unsafe { mock_facts().attest() },
            device_epoch: 7,
            owner_instance: 17,
            output_generation: 3,
            lease: Arc::new(()),
        },
    )
}

#[test]
fn the_post_frame_record_names_the_selected_output_lease() {
    let frame = mock_frame(2);
    assert_eq!(frame.view, 2);
    assert_eq!(frame.frame.view_identity, 2);
    assert_eq!(mock_frame(-1).frame.view_identity, u64::from(u32::MAX));
    assert_eq!(frame.frame.segment.recording, mock_recording());
    let primary = &frame.state.selected_primary;
    assert_eq!(primary.facts.fact().image, vk::Image::from_raw(MOCK_IMAGE));
    assert_eq!(
        primary.engine_view_identity,
        crate::startup_output::startup_arena_regular_composition::regular_primary_token()
    );
    assert_eq!((primary.publication.device_epoch, primary.publication.generation), (7, 3));
    primary.validate(7).unwrap();
    assert!(primary.validate(8).is_err(), "another device epoch");
    assert!(frame.temporal.is_none() && frame.camera.is_none() && frame.state.working.is_none());
    assert!(frame.temporal().is_err(), "a recorder before PO-12 gets a named refusal");
}

fn write(frame: FrameGeneration, image: u64) -> RegularPrimaryWrite {
    RegularPrimaryWrite { frame, destination: vk::Image::from_raw(image), source: RegularPrimarySource::Direct }
}

#[test]
fn output_writes_keep_the_latest_and_the_superseded() {
    let mut frame = mock_frame(0);
    assert!(frame.note_output_write(write(mock_recording(), MOCK_IMAGE + 5)).is_err(), "not the selected output");
    assert!(frame.note_output_write(write(FrameGeneration::synthetic(9, 13), MOCK_IMAGE)).is_err(), "another recording");
    frame.note_output_write(write(mock_recording(), MOCK_IMAGE)).unwrap();
    frame.note_output_write(write(mock_recording(), MOCK_IMAGE)).unwrap();
    let (last, superseded) = frame.take_output_writes();
    assert!(last.is_some());
    assert_eq!(superseded.len(), 1);
    let (last, superseded) = frame.take_output_writes();
    assert!(last.is_none() && superseded.is_empty());
}

#[derive(Default)]
struct Cells {
    bytes: BTreeMap<u32, u8>,
    dwords: BTreeMap<u32, u32>,
    qwords: BTreeMap<u32, u64>,
    absolute: BTreeMap<u64, u64>,
    tls_418: Option<u64>,
}

impl SelectorTitle for Cells {
    fn byte(&self, va: u32) -> u8 {
        self.bytes.get(&va).copied().unwrap_or(0)
    }
    fn dword(&self, va: u32) -> u32 {
        self.dwords.get(&va).copied().unwrap_or(0)
    }
    fn qword(&self, va: u32) -> u64 {
        self.qwords.get(&va).copied().unwrap_or(0)
    }
    fn absolute_qword(&self, address: u64) -> u64 {
        self.absolute.get(&address).copied().unwrap_or(0)
    }
    fn tls_qword(&self, offset: usize) -> Option<u64> {
        assert_eq!(offset, TLS_SCENE_MODE_COLOR);
        self.tls_418
    }
}

#[test]
fn step4_defaults_to_the_selected_output_with_null_native_cells() {
    let mut cells = Cells::default();
    cells.dwords.insert(SELECTED_OUTPUT_INDEX, 1);
    let selection = select(&cells);
    assert_eq!(selection.destination, ColorArm::SelectedOutput { index: 1 });
    assert_eq!(selection.destination_cell, 0, "native renderer cells are null");
    assert_eq!((selection.source, selection.source_cell), (None, 0));
    assert!(!selection.ordered_ui_source());
    assert_eq!(selection.ui_target(), (ColorArm::SelectedOutput { index: 1 }, 0));
    // Extents all 0 == 0 and scaling mode 0: the temporal input depth.
    assert_eq!(selection.depth, DepthArm::TemporalInput08);
    cells.dwords.insert(SCALING_MODE, 1);
    assert_eq!(select(&cells).depth, DepthArm::OptionalDisplayDepth);
}

#[test]
fn step4_ordered_ui_source_follows_the_policy_and_the_cell() {
    let mut cells = Cells::default();
    cells.bytes.insert(ORDERED_UI_SOURCE_ENABLE, 1);
    // Enabled but the cell is null: falls through to the output arms (02DA5284).
    assert_eq!(select(&cells).source, None);
    assert_eq!(select(&cells).ui_target().0, ColorArm::SelectedOutput { index: 0 });
    cells.qwords.insert(ORDERED_UI_SOURCE, 0xABC0);
    let selection = select(&cells);
    assert_eq!(
        (selection.source, selection.source_cell, selection.ordered_ui_source()),
        (Some(ColorArm::OrderedUiSource), 0xABC0, true)
    );
    // The source is not the destination: 02F5F0C0's null-destination fallback is the primary.
    assert_eq!(selection.destination, ColorArm::SelectedOutput { index: 0 });
    assert_eq!(selection.ui_target(), (ColorArm::OrderedUiSource, 0xABC0));
    // Policy B3 == 1 with transient mode != 1 excludes the source.
    cells.bytes.insert(ORDERED_UI_OUTPUT_POLICY, 1);
    assert_eq!(select(&cells).source, None);
    cells.bytes.insert(TRANSIENT_RENDERER_MODE, 1);
    assert_eq!(select(&cells).source, Some(ColorArm::OrderedUiSource));
}

#[test]
fn step4_secondary_output_and_hdr_scene_mode_arms() {
    let mut cells = Cells::default();
    cells.bytes.insert(SECONDARY_OUTPUT_ENABLE, 1);
    cells.dwords.insert(SELECTED_OUTPUT_INDEX, 2);
    cells.qwords.insert(ALTERNATE_OUTPUT_ARRAY, 0x1000);
    cells.absolute.insert(0x1010, 0x77);
    let selection = select(&cells);
    assert_eq!((selection.source, selection.source_cell), (Some(ColorArm::AlternateOutput { index: 2 }), 0x77));
    assert_eq!(selection.destination, ColorArm::SelectedOutput { index: 2 });
    assert_eq!(selection.depth, DepthArm::OptionalDisplayDepth, "secondary output never uses the temporal depth");

    let mut cells = Cells::default();
    cells.bytes.insert(HDR_OUTPUT_ENABLE, 1);
    cells.bytes.insert(TRANSIENT_RENDERER_MODE, 1);
    assert_eq!(select(&cells).destination, ColorArm::Unresolved, "fs:-0x418 unknown");
    cells.tls_418 = Some(0);
    assert_eq!(select(&cells).destination, ColorArm::SelectedOutput { index: 0 });
    cells.tls_418 = Some(0x40);
    cells.qwords.insert(SCENE_MODE_SELECTED_COLOR, 0x99);
    let selection = select(&cells);
    assert_eq!((selection.destination, selection.destination_cell), (ColorArm::SceneModeSelected, 0x99));
    // HDR + mode 1 with an ordered-UI source: source v509, destination the scene-mode colour.
    cells.bytes.insert(ORDERED_UI_SOURCE_ENABLE, 1);
    cells.qwords.insert(ORDERED_UI_SOURCE, 0xABC0);
    let selection = select(&cells);
    assert_eq!((selection.source, selection.destination), (Some(ColorArm::OrderedUiSource), ColorArm::SceneModeSelected));
}

#[test]
fn a_non_primary_arm_has_no_native_frame_record() {
    let selection = OutputSelection {
        destination: ColorArm::SelectedOutput { index: 0 },
        destination_cell: 0,
        source: Some(ColorArm::OrderedUiSource),
        source_cell: 0x10,
        depth: DepthArm::TemporalInput08,
    };
    let why = output_select::frame_record(0, Some(&selection)).err().expect("named");
    assert!(why.contains("OrderedUiSource") && why.contains("W11"), "{why}");
    let hdr = OutputSelection { destination: ColorArm::SceneModeSelected, source: None, source_cell: 0, ..selection };
    let why = output_select::frame_record(0, Some(&hdr)).err().expect("named");
    assert!(why.contains("SceneModeSelected"), "{why}");
}

#[test]
fn phase_flags_follow_the_stock_tests() {
    assert!(!PhaseFlags(2).post_chain(), "bit 1 alone: the &1 block is skipped");
    assert!(PhaseFlags(3).post_chain() && PhaseFlags(3).default_state());
    assert!(PhaseFlags(4).ui_prepass() && !PhaseFlags(4).default_state());
}

#[test]
fn ui_composite_post_bank_work_uses_the_update_thread_bank() {
    let mut mem = FakeMemory::default();
    let index_cell = mem.global(job30::UPDATE_THREAD_BUFFER_INDEX) + 4;
    mem.put_u32(index_cell, 1).unwrap();
    assert!(!job30::ui_composite_post_bank_has_work(&mem).unwrap());
    let bank = mem.global(job30::UI_COMPOSITE_POST_BANK) + job30::BANK_STRIDE;
    mem.put_u32(bank + job30::BANK_PENDING_COUNT, u32::MAX).unwrap();
    assert!(!job30::ui_composite_post_bank_has_work(&mem).unwrap(), "signed count -1");
    mem.put_u32(bank + job30::BANK_PENDING_COUNT, 2).unwrap();
    assert!(job30::ui_composite_post_bank_has_work(&mem).unwrap());
    mem.put_u32(bank + job30::BANK_PENDING_COUNT, 0).unwrap();
    mem.put_u8(bank + job30::BANK_PENDING_BYTE, 1).unwrap();
    assert!(job30::ui_composite_post_bank_has_work(&mem).unwrap());
}

#[test]
fn job30_registers_under_its_body_va() {
    let (fn_va, owner) = job30::owner();
    assert_eq!(fn_va, 0x02DA_4F70);
    let mut registry = sv_frame::frame_graph::JobRegistry::new();
    registry.register(fn_va, owner).unwrap();
    assert!(matches!(registry.route(0x02DA_4F70), sv_frame::frame_graph::Route::Owned(_)));
    let row = sv_frame::frame_graph::job_table::job_row(0x02DA_4F70).expect("job table row 30");
    assert_eq!(row.job_type, job30::JOB_TYPE);
    assert_eq!(row.ranges, [job30::RANGE_UI, job30::RANGE_UI_COMPOSITE_POST]);
}
