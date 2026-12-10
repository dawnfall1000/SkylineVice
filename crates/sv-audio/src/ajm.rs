//! Native AJM (audio decode) service: the title's 13 `libSceAjm` imports.
//!
//! Contexts, codec registration, instances, batch job builders, batch execution and
//! one-shot receipts. Opus (codec 24) decodes on `opus-pure`, MP3 (codec 0) on `nanomp3-core`.
//! No device is involved: decoded PCM goes back into title-owned rings, and the title's own
//! mixer consumes it.
//!
//! Contract (`docs/engine/ps5-retail-ajm.md`, retail fixture
//! `tools/title-startup/tests/av/ps5-ajm-opus-fixture.cpp`, Kyty `src/libs/ajm.cpp`):
//! - job builders serialize into the title's batch storage and publish nothing;
//! - `BatchStart` parses the batch, runs every job in order, writes each job's sideband
//!   (8 bytes for initialize/clear, 24 bytes for decode/split) and issues a receipt;
//! - `BatchWait` consumes a receipt exactly once; a second wait fails;
//! - decode-split gathers its input spans, decodes as many complete length-prefixed packets
//!   as fit, and scatters only the produced bytes over the output spans.
//!
//! Execution is synchronous inside `BatchStart`, so a receipt is always complete when it is
//! issued; `BatchWait` therefore never blocks and ignores its timeout.

mod abi;
mod batch;
mod codec;
mod mp3;
mod opus;
#[cfg(test)]
mod tests;

pub use abi::{
    AjmBatchError, AjmBatchInfo, AjmBuffer, AjmDecOpusInitializeParameters, AjmDecodeSideband,
    AjmSidebandResult, AjmSidebandStream,
};

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::sync::{LazyLock, Mutex, MutexGuard};

use abi::*;
use batch::{Job, Params, Span};
use codec::{Codec, DecodeOutcome};

use crate::diag::log_once;

/// Upper bound on the bytes one job may gather or scatter; larger spans are treated as a
/// bad parameter instead of an allocation of guest-chosen size.
const MAX_JOB_BYTES: usize = 64 << 20;

struct Instance {
    context: u32,
    codec: Codec,
}

struct Receipt {
    context: u32,
}

#[derive(Default)]
struct Service {
    /// Context ID to its registered codecs.
    contexts: HashMap<u32, HashSet<u32>>,
    next_context: u32,
    instances: HashMap<u32, Instance>,
    next_slot: u32,
    receipts: HashMap<u32, Receipt>,
    next_batch: u32,
    gather: Vec<u8>,
    scatter: Vec<u8>,
}

static SERVICE: LazyLock<Mutex<Service>> = LazyLock::new(|| Mutex::new(Service::default()));

/// The service lock. A poisoned lock is recovered: codec panics are caught before they can
/// poison it, and the maps stay consistent between statements.
fn service() -> MutexGuard<'static, Service> {
    SERVICE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Next nonzero ID from a wrapping counter that is not in use.
fn next_id(counter: &mut u32, in_use: impl Fn(u32) -> bool) -> u32 {
    loop {
        *counter = counter.wrapping_add(1);
        if *counter != 0 && !in_use(*counter) {
            return *counter;
        }
    }
}

impl Service {
    fn initialize(&mut self) -> u32 {
        let contexts = &self.contexts;
        let id = next_id(&mut self.next_context, |id| contexts.contains_key(&id));
        self.contexts.insert(id, HashSet::new());
        id
    }

    fn finalize(&mut self, context: u32) -> i32 {
        if self.contexts.remove(&context).is_none() {
            return ERROR_INVALID_CONTEXT;
        }
        self.instances
            .retain(|_, instance| instance.context != context);
        self.receipts
            .retain(|_, receipt| receipt.context != context);
        OK
    }

    fn module_register(&mut self, context: u32, codec: u32, reserved: i64) -> i32 {
        let Some(codecs) = self.contexts.get_mut(&context) else {
            return ERROR_INVALID_CONTEXT;
        };
        if reserved != 0 || !codec_is_valid(codec) {
            return ERROR_INVALID_PARAMETER;
        }
        if !codec_is_supported(codec) {
            log_once("ajm.module_register.unsupported", u64::from(codec), || {
                format!("codec {codec} has no native decoder")
            });
            return ERROR_CODEC_NOT_SUPPORTED;
        }
        codecs.insert(codec);
        OK
    }

    fn module_unregister(&mut self, context: u32, codec: u32) -> i32 {
        let Some(codecs) = self.contexts.get_mut(&context) else {
            return ERROR_INVALID_CONTEXT;
        };
        if !codec_is_valid(codec) {
            return ERROR_INVALID_PARAMETER;
        }
        // Instances already created with this codec live until destroyed or finalized.
        codecs.remove(&codec);
        OK
    }

    fn instance_create(&mut self, context: u32, codec: u32, flags: u64) -> Result<u32, i32> {
        let codecs = self.contexts.get(&context).ok_or(ERROR_INVALID_CONTEXT)?;
        if !codec_is_valid(codec) {
            return Err(ERROR_INVALID_PARAMETER);
        }
        if !codecs.contains(&codec) {
            log_once("ajm.instance_create.unregistered", u64::from(codec), || {
                format!("context {context} creates codec {codec} without registering it")
            });
        }
        let encoding = SampleEncoding::from_instance_flags(flags).ok_or(ERROR_INVALID_PARAMETER)?;
        if flags & INSTANCE_FLAG_RESAMPLE != 0 {
            log_once("ajm.instance_create.resample", flags, || {
                format!(
                    "instance flags {flags:#x} request the resampler; decoding at the source rate"
                )
            });
        }
        let decoder = Codec::new(codec, instance_max_channels(flags), encoding)
            .ok_or(ERROR_CODEC_NOT_SUPPORTED)?;
        let live: HashSet<u32> = self
            .instances
            .keys()
            .map(|id| id & INSTANCE_SLOT_MASK)
            .collect();
        if live.len() >= INSTANCE_SLOT_MASK as usize {
            return Err(ERROR_OUT_OF_RESOURCES);
        }
        let slot = loop {
            let slot =
                next_id(&mut self.next_slot, |slot| live.contains(&slot)) & INSTANCE_SLOT_MASK;
            if slot != 0 && !live.contains(&slot) {
                break slot;
            }
        };
        let id = (codec << INSTANCE_SLOT_BITS) | slot;
        self.instances.insert(
            id,
            Instance {
                context,
                codec: decoder,
            },
        );
        Ok(id)
    }

    fn instance_destroy(&mut self, context: u32, instance: u32) -> i32 {
        if !self.contexts.contains_key(&context) {
            return ERROR_INVALID_CONTEXT;
        }
        match self.instances.get(&instance) {
            Some(entry) if entry.context == context => {
                self.instances.remove(&instance);
                OK
            }
            _ => ERROR_INVALID_INSTANCE,
        }
    }

    /// Parse and run one batch; returns the receipt.
    ///
    /// # Safety
    /// The batch buffer and every pointer captured in its jobs must be valid title memory.
    unsafe fn start(
        &mut self,
        context: u32,
        info: &AjmBatchInfo,
        error: &mut AjmBatchError,
    ) -> Result<u32, i32> {
        if !self.contexts.contains_key(&context) {
            return Err(ERROR_INVALID_CONTEXT);
        }
        if info.offset > info.size || (info.buffer.is_null() && info.offset != 0) {
            error.error_code = ERROR_MALFORMED_BATCH;
            return Err(ERROR_MALFORMED_BATCH);
        }
        let used: &[u8] = if info.offset == 0 {
            &[]
        } else {
            // SAFETY: the title's batch buffer holds `offset <= size` initialized bytes.
            unsafe { std::slice::from_raw_parts(info.buffer.cast::<u8>(), info.offset) }
        };
        let jobs = batch::parse(used).map_err(|bad| {
            error.error_code = ERROR_MALFORMED_BATCH;
            error.job_addr = info.buffer.cast::<u8>().wrapping_add(bad.offset).cast();
            error.cmd_offset = u32::try_from(bad.offset).unwrap_or(u32::MAX);
            ERROR_MALFORMED_BATCH
        })?;
        for (_, job) in jobs {
            unsafe { self.run(context, job) };
        }
        let receipts = &self.receipts;
        let id = next_id(&mut self.next_batch, |id| receipts.contains_key(&id));
        self.receipts.insert(id, Receipt { context });
        Ok(id)
    }

    fn instance_mut(&mut self, context: u32, instance: u32) -> Option<&mut Instance> {
        let found = self
            .instances
            .get_mut(&instance)
            .filter(|entry| entry.context == context);
        if found.is_none() {
            log_once("ajm.job.instance", u64::from(instance), || {
                format!("job names instance {instance:#x} not live in context {context}")
            });
        }
        found
    }

    /// # Safety
    /// Every pointer captured in `job` must be valid title memory.
    unsafe fn run(&mut self, context: u32, job: Job) {
        match job {
            Job::Initialize {
                instance,
                params,
                result,
            } => {
                let params = match params {
                    Params::Inline(bytes) => bytes,
                    // SAFETY: the title keeps its parameter block alive until the batch runs.
                    Params::Guest(span) => unsafe { read_span(span) }.unwrap_or_default(),
                };
                let outcome = match self.instance_mut(context, instance) {
                    Some(entry) => entry.codec.initialize(&params),
                    None => DecodeOutcome::status(RESULT_INVALID_PARAMETER),
                };
                unsafe { publish(result, outcome.sideband_result()) };
            }
            Job::ClearContext { instance, result } => {
                let outcome = match self.instance_mut(context, instance) {
                    Some(entry) => entry.codec.reset(),
                    None => DecodeOutcome::status(RESULT_INVALID_PARAMETER),
                };
                unsafe { publish(result, outcome.sideband_result()) };
            }
            Job::Decode {
                instance,
                input,
                output,
                result,
            } => {
                let outcome = unsafe { self.decode_spans(context, instance, &[input], &[output]) };
                unsafe { publish(result, outcome.decode_sideband()) };
            }
            Job::DecodeSplit {
                instance,
                inputs,
                outputs,
                result,
            } => {
                let outcome = unsafe { self.decode_spans(context, instance, &inputs, &outputs) };
                unsafe { publish(result, outcome.decode_sideband()) };
            }
        }
    }

    /// Gather `inputs`, decode into scratch, then scatter the produced bytes over `outputs`.
    /// Bytes past what the codec produced stay untouched in title memory.
    ///
    /// # Safety
    /// Every non-null span must be valid title memory of its size.
    unsafe fn decode_spans(
        &mut self,
        context: u32,
        instance: u32,
        inputs: &[Span],
        outputs: &[Span],
    ) -> DecodeOutcome {
        let total = |spans: &[Span]| {
            spans
                .iter()
                .filter(|span| span.address != 0)
                .try_fold(0usize, |sum, span| sum.checked_add(span.size))
                .filter(|&sum| sum <= MAX_JOB_BYTES)
        };
        let (Some(input_bytes), Some(output_bytes)) = (total(inputs), total(outputs)) else {
            return DecodeOutcome::status(RESULT_INVALID_PARAMETER);
        };
        let mut gather = std::mem::take(&mut self.gather);
        let mut scatter = std::mem::take(&mut self.scatter);
        gather.clear();
        gather.reserve(input_bytes);
        for span in inputs
            .iter()
            .filter(|span| span.address != 0 && span.size != 0)
        {
            // SAFETY: the title owns the input span until the batch completes.
            gather.extend_from_slice(unsafe {
                std::slice::from_raw_parts(span.address as *const u8, span.size)
            });
        }
        scatter.clear();
        scatter.resize(output_bytes, 0);
        let outcome = match self.instance_mut(context, instance) {
            Some(entry) => entry.codec.decode(&gather, &mut scatter, true),
            None => DecodeOutcome::status(RESULT_INVALID_PARAMETER),
        };
        let mut produced = &scatter[..outcome.output_written.min(scatter.len())];
        for span in outputs.iter().filter(|span| span.address != 0) {
            if produced.is_empty() {
                break;
            }
            let count = span.size.min(produced.len());
            // SAFETY: the title owns the output span until the batch completes.
            unsafe {
                std::ptr::copy_nonoverlapping(produced.as_ptr(), span.address as *mut u8, count)
            };
            produced = &produced[count..];
        }
        self.gather = gather;
        self.scatter = scatter;
        outcome
    }

    fn wait(&mut self, context: u32, batch: u32) -> i32 {
        match self.receipts.get(&batch) {
            Some(receipt) if receipt.context == context => {
                self.receipts.remove(&batch);
                OK
            }
            _ => ERROR_INVALID_BATCH,
        }
    }

    fn cancel(&mut self, context: u32, batch: u32) -> i32 {
        // Batches run to completion inside Start; a live receipt has nothing left to cancel
        // and stays available for its one Wait.
        match self.receipts.get(&batch) {
            Some(receipt) if receipt.context == context => OK,
            _ => ERROR_INVALID_BATCH,
        }
    }
}

/// # Safety
/// `span` must be readable title memory when non-null.
unsafe fn read_span(span: Span) -> Option<Vec<u8>> {
    if span.address == 0 || span.size > MAX_JOB_BYTES {
        return None;
    }
    Some(unsafe { std::slice::from_raw_parts(span.address as *const u8, span.size) }.to_vec())
}

/// Write a sideband record to the title's result pointer (skipped when null).
///
/// # Safety
/// `address` must be writable for `size_of::<T>()` bytes when non-null.
unsafe fn publish<T: Copy>(address: usize, value: T) {
    if address != 0 {
        unsafe { (address as *mut T).write_unaligned(value) };
    }
}

/// # Safety
/// `error` must be writable when non-null.
unsafe fn write_error(error: *mut AjmBatchError, value: AjmBatchError) {
    if !error.is_null() {
        unsafe { error.write_unaligned(value) };
    }
}

// ---------------------------------------------------------------------------------------
// Guest entry points (SysV). NIDs from docs/engine/audio-native/title-audio-callsites.tsv.
// ---------------------------------------------------------------------------------------

/// `sceAjmInitialize` (`dl+4eHSzUu4`). The title passes 4 in `reserved`; it is not checked.
///
/// # Safety
/// `context` must be writable when non-null.
pub unsafe extern "sysv64" fn skylinevice_native_ajm_initialize(
    reserved: i64,
    context: *mut u32,
) -> i32 {
    if context.is_null() {
        return ERROR_INVALID_PARAMETER;
    }
    let id = service().initialize();
    log_once("ajm.initialize", 0, || {
        format!("context {id} (reserved {reserved})")
    });
    unsafe { context.write_unaligned(id) };
    OK
}

/// `sceAjmFinalize` (`MHur6qCsUus`): drops the context with its instances and receipts.
pub extern "sysv64" fn skylinevice_native_ajm_finalize(context: u32) -> i32 {
    service().finalize(context)
}

/// `sceAjmModuleRegister` (`Q3dyFuwGn64`). The title registers 0 (MP3) and 24 (Opus).
pub extern "sysv64" fn skylinevice_native_ajm_module_register(
    context: u32,
    codec: u32,
    reserved: i64,
) -> i32 {
    service().module_register(context, codec, reserved)
}

/// `sceAjmModuleUnregister` (`Wi7DtlLV+KI`).
pub extern "sysv64" fn skylinevice_native_ajm_module_unregister(context: u32, codec: u32) -> i32 {
    service().module_unregister(context, codec)
}

/// `sceAjmInstanceCreate` (`AxoDrINp4J8`): instance ID is `(codec << 14) | slot`.
///
/// # Safety
/// `instance` must be writable when non-null.
pub unsafe extern "sysv64" fn skylinevice_native_ajm_instance_create(
    context: u32,
    codec: u32,
    flags: u64,
    instance: *mut u32,
) -> i32 {
    if instance.is_null() {
        return ERROR_INVALID_PARAMETER;
    }
    match service().instance_create(context, codec, flags) {
        Ok(id) => {
            unsafe { instance.write_unaligned(id) };
            OK
        }
        Err(code) => code,
    }
}

/// `sceAjmInstanceDestroy` (`RbLbuKv8zho`).
pub extern "sysv64" fn skylinevice_native_ajm_instance_destroy(context: u32, instance: u32) -> i32 {
    service().instance_destroy(context, instance)
}

/// `sceAjmBatchInitialize` (`MmpF1XsQiHw`): writes `{buffer, 0, size}`.
///
/// # Safety
/// `info` must be writable for 24 bytes when non-null.
pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_initialize(
    buffer: *mut c_void,
    size: usize,
    info: *mut AjmBatchInfo,
) -> i32 {
    if buffer.is_null() || info.is_null() {
        return ERROR_INVALID_PARAMETER;
    }
    unsafe {
        info.write_unaligned(AjmBatchInfo {
            buffer,
            offset: 0,
            size,
        })
    };
    OK
}

/// `sceAjmBatchJobInitialize` (`ezM2OhNxzck`): queues codec initialization; the 8-byte
/// result is written at Start.
///
/// # Safety
/// `info` must be a batch from `skylinevice_native_ajm_batch_initialize`; `params` readable
/// for `params_size` bytes.
pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_job_initialize(
    info: *mut AjmBatchInfo,
    instance: u32,
    params: *const c_void,
    params_size: usize,
    result: *mut c_void,
) -> i32 {
    unsafe { batch::record_initialize(info, instance, params, params_size, result) }
}

/// `sceAjmBatchJobClearContext` (`uJ3m8INuikg`): queues a decoder reset.
///
/// # Safety
/// `info` must be a valid batch.
pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_job_clear_context(
    info: *mut AjmBatchInfo,
    instance: u32,
    result: *mut c_void,
) -> i32 {
    unsafe { batch::record_clear_context(info, instance, result) }
}

/// `sceAjmBatchJobDecode` (`39WxhR-ePew`): queues a multi-packet decode; 24-byte result.
///
/// # Safety
/// `info` must be a valid batch; the spans must stay valid until the batch is started.
pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_job_decode(
    info: *mut AjmBatchInfo,
    instance: u32,
    input: *const c_void,
    input_size: usize,
    output: *mut c_void,
    output_size: usize,
    result: *mut c_void,
) -> i32 {
    let input = Span {
        address: input as usize,
        size: input_size,
    };
    let output = Span {
        address: output as usize,
        size: output_size,
    };
    unsafe { batch::record_decode(info, instance, input, output, result) }
}

/// `sceAjmBatchJobDecodeSplit` (`SJ3i0DXP8vg`): queues a scatter/gather decode; 24-byte
/// result.
///
/// # Safety
/// `info` must be a valid batch; the span arrays must hold their counts; the spans must stay
/// valid until the batch is started.
pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_job_decode_split(
    info: *mut AjmBatchInfo,
    instance: u32,
    inputs: *const AjmBuffer,
    input_count: usize,
    outputs: *const AjmBuffer,
    output_count: usize,
    result: *mut c_void,
) -> i32 {
    unsafe {
        batch::record_decode_split(
            info,
            instance,
            inputs,
            input_count,
            outputs,
            output_count,
            result,
        )
    }
}

/// `sceAjmBatchStart` (`5tOfnaClcqM`): runs the batch and issues a receipt. `priority`
/// (0x28 from the title) does not change ordering because execution is synchronous.
///
/// # Safety
/// `info` must be a valid batch; `error` and `batch` writable when non-null.
pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_start(
    context: u32,
    info: *const AjmBatchInfo,
    priority: i32,
    error: *mut AjmBatchError,
    batch: *mut u32,
) -> i32 {
    let mut report = AjmBatchError::ZERO;
    let status = if info.is_null() || batch.is_null() {
        ERROR_INVALID_PARAMETER
    } else {
        let info = unsafe { info.read_unaligned() };
        log_once("ajm.batch_start.priority", priority as u64, || {
            format!("priority {priority:#x}")
        });
        match unsafe { service().start(context, &info, &mut report) } {
            Ok(id) => {
                unsafe { batch.write_unaligned(id) };
                OK
            }
            Err(code) => {
                log_once("ajm.batch_start.error", code as u32 as u64, || {
                    format!(
                        "context {context}: {code:#x} at batch offset {:#x}",
                        report.cmd_offset
                    )
                });
                code
            }
        }
    };
    unsafe { write_error(error, report) };
    status
}

/// `sceAjmBatchWait` (`-qLsfDAywIY`): consumes a receipt once. `timeout` is irrelevant
/// because every issued receipt is already complete.
///
/// # Safety
/// `error` writable when non-null.
pub unsafe extern "sysv64" fn skylinevice_native_ajm_batch_wait(
    context: u32,
    batch: u32,
    timeout: u32,
    error: *mut AjmBatchError,
) -> i32 {
    let _ = timeout;
    let status = service().wait(context, batch);
    unsafe { write_error(error, AjmBatchError::ZERO) };
    status
}

/// `sceAjmBatchCancel` (not imported by the title; no NID wired): a started batch has
/// already completed, so a live receipt is left for its Wait.
pub extern "sysv64" fn skylinevice_native_ajm_batch_cancel(context: u32, batch: u32) -> i32 {
    service().cancel(context, batch)
}
