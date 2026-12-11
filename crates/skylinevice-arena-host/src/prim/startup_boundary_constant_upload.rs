//! CN-G entry owner for `UploadAndBindTransientBufferViewDcb` `00090C10` (bc-constants).
//!
//! Stock `00090C10(ctx rdi, slot esi, src rdx, bytes rcx, stride r8, fmt r9b)` has **six**
//! arguments (the decompiler's seventh is the `_XMM0` pseudo-parameter; contract
//! `docs/engine/boundary-coverage/contracts/t_6ed9425a.md` section 1). It copies `bytes` from
//! `src` into the legacy command ring, builds a buffer descriptor (structured when `stride != 0`
//! and `fmt != 0x27`, raw for `0x27`, the format switch only for `stride == 0`) into the context
//! descriptor cell `ctx + 8*(slot>>2) + 0x40`, sets `ctx+0x20 |= 1 << (slot & 3)` and returns the
//! ring address of the copy (0 for `bytes == 0` or a rollover failure). Every caller then runs
//! `0092E0D0(ctx, slot>>2, rax)` and stores `word [ctx + 2*(slot>>2) + 0x6200] = 0`; those
//! consumers already accept the null-context shape, and 0 is a value stock itself returns.
//!
//! Native action (`ctx == 0`, the only case the entry thunk forwards): copy the source **now**
//! (title callers pass stack temporaries and `0C36C2D8`), publish through
//! [`sv_prim::bind_tables::publish_typed_view`] on the native render job's bind tables and
//! constant ring (the same deferred-job-op route the camera owners use) and return 0. No ring
//! pointer into the console segment pool is ever minted. Outside a native render job there are
//! no bind tables to publish into: logged once, nothing else (the CPU stores of the callers
//! after the call stay stock).
//!
//! `ctx != 0` never reaches this module: the thunk replays the stock instructions.
//!
//! # Routing and continuation (t_38861195)
//!
//! The thunk also forwards the guest return address. A publication whose caller is a compute
//! producer ([`COMPUTE_PRODUCERS`]: decal hit detection `03180380`, whose `03182B50` C0 feeds the
//! decal compute items) goes to the compute consumer's scoped tables
//! (`startup_compute_item::publish_typed_view`, inside the caller's recording scope); others keep
//! the native job route. Every native publication records a host receipt
//! (`startup_slot_ref_release`) for the caller's lowered `0092E0D0` / pending-word continuation.
//!
//! The job-route (fallback) receipt (t_e36e5291, review of 1d09536c findings 3 and 4) names the
//! graphics bank only (`Route::GraphicsOnly`: stock `00090C10` addresses the one context bank in
//! `rdi`; `Route::Graphics` would also select the compute companion) and is recorded by the
//! deferred publish op when the job applies the upload at drain; a failed upload cancels the
//! continuation's queued clear. A return address outside the image records no receipt (the
//! continuation then clears nothing).

use anyhow::{Context, Result};
use sv_frame::frame_graph::{DeferredJobOp, JobServices, defer_to_running_job, job_running_on_thread};
use sv_prim::bind_tables::{Route, SlotClass, publish_typed_view};

use crate::native_mainview::services::{ArenaBindTables, ArenaConstantRing};

/// One staged upload: the bytes are owned (copied at the call), the rest are the stock arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedViewUpload {
    pub slot_word: u16,
    pub bytes: Vec<u8>,
    pub stride: u32,
    pub fmt: u8,
}

impl TypedViewUpload {
    /// Reads the stock arguments (`rcx` is `size_t`, nothing is truncated here).
    ///
    /// # Safety
    /// `src` is readable for `bytes` bytes when `bytes != 0` (the caller's buffer); it is not
    /// read when `bytes == 0`.
    pub unsafe fn copy_from(slot_word: u16, src: usize, bytes: usize, stride: u32, fmt: u8) -> Result<Self> {
        anyhow::ensure!(bytes <= u32::MAX as usize, "00090C10: {bytes:#x}-byte upload does not fit the 32-bit size of the view");
        let copy = if bytes == 0 {
            Vec::new()
        } else {
            anyhow::ensure!(src != 0, "00090C10: {bytes:#x}-byte upload from a null source");
            // SAFETY: the caller's contract.
            unsafe { std::slice::from_raw_parts(src as *const u8, bytes) }.to_vec()
        };
        Ok(Self { slot_word, bytes: copy, stride, fmt })
    }

    /// Publishes on the job's services (class 0, graphics route: both domains when the mode-zero
    /// compute companion exists).
    pub fn publish(&self, binds: &mut ArenaBindTables, ring: &mut ArenaConstantRing) -> Result<()> {
        publish_typed_view(&mut binds.tables, Route::Graphics, &mut ring.ring, self.slot_word, &self.bytes, self.stride, self.fmt)
            .with_context(|| format!("00090C10 slot word {:#x}, stride {:#x}, format {:#x}, {:#x} bytes", self.slot_word, self.stride, self.fmt, self.bytes.len()))
    }
}

/// Callers of `00090C10` whose publication is consumed by compute work: (function start, end,
/// name). Contract null-ctx-constants-and-release.md section 2: `03182B50` in `03180380`.
pub(crate) const COMPUTE_PRODUCERS: &[(u32, u32, &str)] = &[(0x0318_0380, 0x0318_7FED, "decal hit detection 03180380")];

const PE_SHIFT: usize = 0x10000;

/// ELF VA of a guest return address (`None` outside the image's first 4 GiB above it).
fn elf_return(image: usize, return_address: usize) -> Option<u32> {
    return_address.checked_sub(image.checked_add(PE_SHIFT)?).and_then(|va| u32::try_from(va).ok())
}

fn compute_producer(return_va: Option<u32>) -> Option<&'static str> {
    let va = return_va?;
    COMPUTE_PRODUCERS.iter().find(|(start, end, _)| (*start..*end).contains(&va)).map(|(_, _, name)| *name)
}

fn publication(upload: &TypedViewUpload) -> crate::startup_slot_ref_release::Publication {
    use crate::startup_slot_ref_release::Publication;
    if upload.bytes.is_empty() { Publication::Cleared } else { Publication::Published { generation: None } }
}

/// Compute-consumer route: the caller's scoped compute item.
fn publish_for_compute(image: usize, upload: &TypedViewUpload, return_va: Option<u32>, producer: &str) -> Result<()> {
    use crate::startup_slot_ref_release::{self as release, ReceiptOwner};
    let caller_scope = sv_frame::recording_scope::current_native_recording();
    let key = crate::startup_compute_item::publish_typed_view(image, upload.slot_word, &upload.bytes, upload.stride, upload.fmt)
        .with_context(|| format!("00090C10 for {producer}"))?;
    let owner = ReceiptOwner::Registry { key, route: Route::ComputeOnly };
    let domain = sv_frame::recording_scope::Domain::Compute;
    release::record(release::receipt(owner, domain, SlotClass::C0, upload.slot_word, publication(upload), caller_scope, return_va)?);
    Ok(())
}

/// Entry cut at `00090C10` (`attach_ps5_boundary_constant_upload.py`): the thunk forwards only
/// `rdi == 0` calls, with `rdi` replaced by the mapped image and the guest return address as the
/// seventh argument. Returns the stock receipt: always 0.
///
/// # Safety
/// Only the byte-checked entry thunk calls this, on a title thread with the stock arguments;
/// `src` is readable for `bytes` bytes when `bytes != 0`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_boundary_upload_typed_view(
    image: usize,
    slot: u32,
    src: usize,
    bytes: usize,
    stride: u32,
    fmt: u32,
    return_address: usize,
) -> u64 {
    let slot_word = slot as u16;
    let upload = match unsafe { TypedViewUpload::copy_from(slot_word, src, bytes, stride, fmt as u8) } {
        Ok(upload) => upload,
        Err(error) => {
            sv_core::startup_guard_log::observe_once("boundary-typed-view-source", u64::from(slot_word), || {
                format!("SkylineVice constants: 00090C10 upload dropped ({error:#}); receipt 0")
            });
            return 0;
        }
    };
    let return_va = elf_return(image, return_address);
    if let Some(producer) = compute_producer(return_va) {
        if let Err(error) = publish_for_compute(image, &upload, return_va, producer) {
            sv_core::startup_guard_log::observe_once("boundary-typed-view-compute", u64::from(return_va.unwrap_or(0)), || {
                format!("SkylineVice constants: {error:#}; receipt 0, nothing published")
            });
        }
        return 0;
    }
    if !job_running_on_thread() {
        sv_core::startup_guard_log::observe_once("boundary-typed-view-outside-job", 0, || {
            "SkylineVice constants: 00090C10 outside a native render job: no job bind tables / constant ring; \
             receipt 0, nothing published"
                .into()
        });
        return 0;
    }
    let caller_scope = sv_frame::recording_scope::current_native_recording();
    // The continuation's receipt: exact graphics bank, recorded when the job applies the upload.
    use crate::startup_slot_ref_release::{self as release, ReceiptOwner};
    let receipt = match return_va {
        Some(_) => release::receipt(
            ReceiptOwner::JobServices { route: Route::GraphicsOnly },
            sv_frame::recording_scope::Domain::Graphics,
            SlotClass::C0,
            slot_word,
            publication(&upload),
            caller_scope,
            return_va,
        )
        .map_err(|error| {
            sv_core::startup_guard_log::observe_once("boundary-typed-view-receipt", u64::from(slot_word), || {
                format!("SkylineVice constants: 00090C10 receipt: {error:#}")
            })
        })
        .ok(),
        None => {
            sv_core::startup_guard_log::observe_once("boundary-typed-view-return", return_address as u64, || {
                format!("SkylineVice constants: 00090C10 return address {return_address:#x} is outside the image: no continuation receipt")
            });
            None
        }
    };
    let op = DeferredJobOp::Services(Box::new(move |services: &mut JobServices<'_>| {
        let JobServices { binds, constants, .. } = services;
        let (Some(binds), Some(ring)) = (
            binds.as_deref_mut().and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>()),
            constants.as_deref_mut().and_then(|c| c.as_any_mut().downcast_mut::<ArenaConstantRing>()),
        ) else {
            anyhow::bail!("00090C10 typed view publish without native S3 services");
        };
        let applied = (|| {
            // SAFETY: the dispatcher's mapped title image.
            let recording = unsafe { crate::startup_output::begin_job_frame_recording(image as *mut u8) }?
                .context("00090C10 typed view publish without a native frame recording")?;
            ring.enter_frame(recording.key());
            upload.publish(binds, ring)?;
            ring.flush()
        })();
        match (&applied, receipt) {
            (Ok(()), Some(receipt)) => release::applied(receipt),
            (Err(_), _) => release::cancel(SlotClass::C0, upload.slot_word >> 2, return_va),
            (Ok(()), None) => {}
        }
        applied
    }));
    if defer_to_running_job(op).is_err() {
        sv_core::startup_guard_log::observe_once("boundary-typed-view-defer", 0, || {
            "SkylineVice constants: 00090C10: the native job ended before the upload was queued".into()
        });
        return 0;
    }
    // The continuation queues its clear behind this publication (FIFO, same thread); it
    // consumes the receipt the op records once the upload applied.
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_the_source_at_the_call() {
        let mut source = vec![0x5Au8; 0x68];
        let upload = unsafe { TypedViewUpload::copy_from(0x0BF1, source.as_ptr() as usize, source.len(), 0x68, 0) }.unwrap();
        source.fill(0);
        assert_eq!(upload.bytes, vec![0x5A; 0x68]);
        assert_eq!((upload.slot_word, upload.stride, upload.fmt), (0x0BF1, 0x68, 0));
    }

    #[test]
    fn zero_bytes_never_reads_the_source() {
        let upload = unsafe { TypedViewUpload::copy_from(0x0C36, 1, 0, 0, 0xEE) }.unwrap();
        assert!(upload.bytes.is_empty());
    }

    #[test]
    fn a_null_source_or_oversize_upload_is_refused_not_read() {
        assert!(unsafe { TypedViewUpload::copy_from(4, 0, 16, 4, 0) }.is_err());
        assert!(unsafe { TypedViewUpload::copy_from(4, 1, 1usize << 33, 4, 0) }.is_err());
    }

    #[test]
    fn outside_a_job_the_receipt_is_zero() {
        let source = [1u8; 8];
        let receipt = unsafe { skylinevice_boundary_upload_typed_view(0, 0x0C36, source.as_ptr() as usize, 8, 8, 0, 0) };
        assert_eq!(receipt, 0);
    }

    #[test]
    fn decal_hit_detection_publications_route_to_the_compute_item() {
        use sv_frame::recording_scope::{BindOwner, Domain, Producer, ScopeRequest, with_native_recording};
        std::thread::spawn(|| {
            const IMAGE: usize = 0x4000_0000;
            assert_eq!(elf_return(IMAGE, IMAGE + PE_SHIFT + 0x0318_2B55), Some(0x0318_2B55));
            assert_eq!(compute_producer(Some(0x0318_2B55)), Some("decal hit detection 03180380"));
            assert_eq!(compute_producer(Some(0x0260_0392)), None);
            let source = [0x11u8; 0x20];
            let request = ScopeRequest { image: IMAGE, frame: None, domain: Domain::Unspecified, bind_owner: BindOwner::ActiveFrame, producer: Producer::StockJob { fn_va: 0x0318_0380, serial: 3 } };
            with_native_recording(request, || {
                let ret = IMAGE + PE_SHIFT + 0x0318_2B55;
                let receipt = unsafe { skylinevice_boundary_upload_typed_view(IMAGE, (17 << 2) | 2, source.as_ptr() as usize, source.len(), 0, 0x2A, ret) };
                assert_eq!(receipt, 0);
                let receipts = crate::startup_slot_ref_release::pending_receipts();
                let r = receipts.iter().find(|r| r.slot == 17).expect("receipt for the continuation");
                assert_eq!((r.class, r.domain, r.publisher_return), (SlotClass::C0, Domain::Compute, Some(0x0318_2B55)));
                // The continuation consumes it on the item's compute tables.
                assert_eq!(crate::startup_slot_ref_release::continue_after_publication(0x0318_2B55, SlotClass::C0, 17, 0), crate::startup_slot_ref_release::CONTINUE);
                assert!(crate::startup_slot_ref_release::pending_receipts().iter().all(|r| r.slot != 17));
            });
        })
        .join()
        .unwrap();
    }
}
