//! GPU-free tests of the job-15 owner (`job15.rs`): stock step order over fake title memory, the
//! named omissions, the CDC68D0 store, the active-camera TLS clear and the registration.

use anyhow::Result;
use sv_frame::frame_graph::RangeId;

use super::chain::OutputRefusal;
use super::entry::{self, PostCall};
use super::job15::{self, Job15Host, PostStep, Step};
use super::job30::{PHASE_INPUT_SLOT, PHASE_INPUT_TABLE, POST_CAMERA_WEAK_CELL, TEMPORAL_INPUT_08};
use crate::native_geometry::title_mem::{FakeMemory, TitleMemory, tls};

const PHASE: usize = 0x3000_0000;
const TLS: usize = 0x4000_0000;

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    native: bool,
}

impl Job15Host for Host {
    fn select_range(&mut self, range: RangeId) -> Result<()> {
        self.calls.push(format!("range {range}"));
        Ok(())
    }
    fn post(&mut self, view: u32) -> Result<PostStep> {
        self.calls.push(format!("post {view}"));
        Ok(if self.native {
            PostStep::Native(PostCall::Omitted(OutputRefusal { pass: "PO-test", why: "no recorder".into() }))
        } else {
            PostStep::Omitted
        })
    }
    fn end_job(&mut self) {
        self.calls.push("end".into());
    }
}

fn memory(lane: u8, view: u32) -> FakeMemory {
    let mut mem = FakeMemory::default();
    mem.put_u32(PHASE + job15::PHASE_VIEW, view).unwrap();
    mem.put_u8(TLS - tls::LANE, lane).unwrap();
    mem.put_u64(TLS - job15::TLS_ACTIVE_CAMERA, 0xCAFE_0000).unwrap();
    let input = mem.global(TEMPORAL_INPUT_08);
    mem.put_u64(input, 0x1234_5678).unwrap();
    mem
}

fn omitted(steps: &[Step]) -> Vec<&'static str> {
    steps
        .iter()
        .filter_map(|step| match step {
            Step::Omitted(name) => Some(*name),
            _ => None,
        })
        .collect()
}

#[test]
fn job15_walks_the_body_in_stock_order() {
    let mut mem = memory(2, 5);
    // byte_D1707DD = 1: stock skips sub_816D650.
    let skip = mem.global(job15::SUB_816D650_SKIP_BYTE);
    mem.put_u8(skip, 1).unwrap();
    let mut host = Host { native: true, ..Default::default() };
    let run = job15::run_steps(&mut mem, PHASE, Some(TLS), &mut host).unwrap();

    assert_eq!(run.view, 5);
    assert_eq!(host.calls, ["range 135", "post 5", "end"]);
    let order: Vec<&str> = run
        .steps
        .iter()
        .map(|step| match step {
            Step::Omitted(name) => *name,
            Step::Range(_) => "range",
            Step::InputStore { .. } => "store",
            Step::Post(_) => "post",
            Step::ActiveCameraCleared => "camera",
            Step::End => "end",
        })
        .collect();
    assert_eq!(
        order,
        [
            job15::OMIT_DEFAULT_STATE,
            "range",
            job15::OMIT_BOOKKEEPING,
            job15::OMIT_TARGETS,
            "store",
            "post",
            "camera",
            "end"
        ]
    );
    // Step 4: CDC68D0[lane + 547] = TemporalReconstructionInputReference08.
    assert!(run.steps.iter().any(|s| matches!(s, Step::InputStore { lane: 2, input: 0x1234_5678 })));
    let slot = mem.global(PHASE_INPUT_TABLE) + 8 * (2 + PHASE_INPUT_SLOT);
    assert_eq!(mem.u64_at(slot).unwrap(), 0x1234_5678);
    // Step 5: [fs:0-0x20] = 0 after the post call.
    assert_eq!(mem.u64_at(TLS - job15::TLS_ACTIVE_CAMERA).unwrap(), 0);
    // A refusing native pass is an omission of the chain, not a failure of the job.
    assert!(matches!(run.post(), Some(PostStep::Native(PostCall::Omitted(refusal))) if refusal.pass == "PO-test"));
}

#[test]
fn job15_omits_sub_816d650_hooks_and_a_stock_post_by_name() {
    let mut mem = memory(0, 1);
    // byte_D1707DD = 0 (fake default): stock calls sub_816D650(0, 0); omitted by name.
    for cell in [POST_CAMERA_WEAK_CELL, job15::THIRD_FINISH_WEAK_CELL, job15::POST_CALL_WEAK_CELL] {
        let address = mem.global(cell);
        mem.put_u64(address, 0x77).unwrap();
    }
    let mut host = Host::default();
    let run = job15::run_steps(&mut mem, PHASE, Some(TLS), &mut host).unwrap();
    assert_eq!(
        omitted(&run.steps),
        [
            job15::OMIT_BEGIN_HOOK,
            job15::OMIT_DEFAULT_STATE,
            job15::OMIT_THIRD_FINISH_HOOKS,
            job15::OMIT_BOOKKEEPING,
            job15::OMIT_TARGETS,
            job15::OMIT_SUB_816D650,
            job15::OMIT_STORE_HOOK,
            job15::OMIT_POST_STOCK,
            job15::OMIT_POST_HOOKS,
        ]
    );
    assert!(matches!(run.post(), Some(PostStep::Omitted)));
    // The CPU stores still run in stock mode.
    let slot = mem.global(PHASE_INPUT_TABLE) + 8 * PHASE_INPUT_SLOT;
    assert_eq!(mem.u64_at(slot).unwrap(), 0x1234_5678);
    assert_eq!(mem.u64_at(TLS - job15::TLS_ACTIVE_CAMERA).unwrap(), 0);
    assert_eq!(host.calls, ["range 135", "post 1", "end"]);
}

#[test]
fn job15_without_guest_tls_omits_the_tls_stores_by_name() {
    let mut mem = memory(3, 0);
    let mut host = Host::default();
    let run = job15::run_steps(&mut mem, PHASE, None, &mut host).unwrap();
    let names = omitted(&run.steps);
    assert!(names.contains(&job15::OMIT_INPUT_STORE));
    assert!(names.contains(&job15::OMIT_ACTIVE_CAMERA));
    assert!(!run.steps.iter().any(|s| matches!(s, Step::InputStore { .. } | Step::ActiveCameraCleared)));
    assert_eq!(mem.u64_at(TLS - job15::TLS_ACTIVE_CAMERA).unwrap(), 0xCAFE_0000);
    assert_eq!(host.calls, ["range 135", "post 0", "end"]);
}

#[test]
fn job15_only_native_post_needs_a_render_scope() -> Result<()> {
    for mode in [entry::MODE_STOCK, entry::MODE_OBSERVE] {
        job15::with_render_state(mode, 0, None, || {
            assert!(sv_frame::thread_render_state::current().is_none());
            Ok(())
        })?;
    }
    assert!(job15::with_render_state(entry::MODE_NATIVE, 0, None, || -> Result<()> {
        panic!("missing guest TLS must fail before post")
    }).is_err());
    Ok(())
}

#[test]
fn job15_reuses_outer_state_and_restores_tls_on_error_and_success() -> Result<()> {
    use crate::native_geometry::title_mem::PE_BIAS;
    use sv_frame::thread_render_state::{PASS_KIND, TLS_CONTEXT, current};

    // Cover the three job reset globals just as sv-frame's fake image does.
    let defaults = vec![0u8; 0x0E76_93F0 - 0x0C03_6A3C + 2];
    let image = defaults.as_ptr() as usize - PE_BIAS - 0x0C03_6A3C;
    let slot = std::cell::Cell::new(0x1234usize);
    let guest = slot.as_ptr() as usize + TLS_CONTEXT;
    for fail in [true, false] {
        let result = job15::with_render_state(entry::MODE_NATIVE, image, Some(guest), || {
            let block = current().expect("installed render state");
            assert_eq!(slot.get(), block);
            // SAFETY: PASS_KIND is an i32 in this thread's live state block.
            let pass = (block + PASS_KIND) as *mut i32;
            unsafe { pass.write_unaligned(48) };
            job15::with_render_state(entry::MODE_NATIVE, image, Some(guest), || {
                assert_eq!(current(), Some(block));
                assert_eq!(unsafe { pass.read_unaligned() }, 48);
                Ok(())
            })?;
            assert_eq!(current(), Some(block));
            anyhow::ensure!(!fail, "post failure");
            Ok(())
        });
        assert_eq!(result.is_err(), fail);
        assert_eq!(slot.get(), 0x1234);
        assert!(current().is_none());
    }
    Ok(())
}

#[test]
fn job15_registers_under_its_body_va() {
    let (fn_va, owner) = job15::owner();
    assert_eq!(fn_va, 0x011F_5B30);
    let mut registry = sv_frame::frame_graph::JobRegistry::new();
    registry.register(fn_va, owner).unwrap();
    assert!(matches!(registry.route(0x011F_5B30), sv_frame::frame_graph::Route::Owned(_)));
    let row = sv_frame::frame_graph::job_table::job_row(0x011F_5B30).expect("job table row 15");
    assert_eq!(row.job_type, job15::JOB_TYPE);
    assert_eq!(row.ranges, [job15::RANGE_SECONDARY_TEMPORAL]);
}
