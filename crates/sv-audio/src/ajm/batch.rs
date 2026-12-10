//! Job records in the title's batch storage.
//!
//! Job builders reserve the same byte counts Kyty budgets (control 48, run 64, split
//! `32 + 16 * spans`) and serialize the job there; `BatchStart` parses the used prefix and
//! executes it. Nothing is published before Start (retail fixture: "queue does not publish").
//!
//! Record layout (little endian, unaligned):
//! `+0 u32 tag | +4 u32 instance | +8 u32 record size | +12 u32 aux`, then per kind:
//! - Initialize: `+16 result | +24 params size | +32 16 bytes params (inline when aux = 1,
//!   else the params address in the first 8)`.
//! - ClearContext: `+16 result`.
//! - Decode: `+16 input | +24 input size | +32 output | +40 output size | +48 result`.
//! - DecodeSplit (aux = input spans): `+16 result | +24 output spans | +32 spans {address, size}`.

use std::ffi::c_void;

use super::abi::{
    AjmBatchInfo, AjmBuffer, ERROR_INVALID_PARAMETER, ERROR_JOB_CREATION, JOB_CONTROL_SIZE,
    JOB_RUN_SIZE, JOB_SPLIT_BASE_SIZE, JOB_SPLIT_SPAN_SIZE,
};

const TAG_BASE: u32 = 0x534A_0000;
const TAG_INITIALIZE: u32 = TAG_BASE | 1;
const TAG_CLEAR_CONTEXT: u32 = TAG_BASE | 2;
const TAG_DECODE: u32 = TAG_BASE | 3;
const TAG_DECODE_SPLIT: u32 = TAG_BASE | 4;

const INLINE_PARAMS: usize = 16;

/// A guest memory span (address and byte count) captured in a job.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub address: usize,
    pub size: usize,
}

/// Codec parameters of an initialize job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Params {
    /// Copied into the record when it was built.
    Inline(Vec<u8>),
    /// Larger parameter blocks are read when the batch starts.
    Guest(Span),
}

/// One parsed job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    Initialize {
        instance: u32,
        params: Params,
        result: usize,
    },
    ClearContext {
        instance: u32,
        result: usize,
    },
    Decode {
        instance: u32,
        input: Span,
        output: Span,
        result: usize,
    },
    DecodeSplit {
        instance: u32,
        inputs: Vec<Span>,
        outputs: Vec<Span>,
        result: usize,
    },
}

/// A job record that does not parse; `offset` is its start in the batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed {
    pub offset: usize,
}

/// Reserve `size` zeroed bytes in the batch and advance its offset.
///
/// # Safety
/// `info` must point to an initialized batch whose buffer holds `info.size` writable bytes.
unsafe fn reserve(info: *mut AjmBatchInfo, size: usize) -> Result<*mut u8, i32> {
    // SAFETY: the caller guarantees `info` is valid when non-null.
    let Some(info) = (unsafe { info.as_mut() }) else {
        return Err(ERROR_INVALID_PARAMETER);
    };
    if info.buffer.is_null() {
        return Err(ERROR_INVALID_PARAMETER);
    }
    let end = info.offset.checked_add(size).ok_or(ERROR_JOB_CREATION)?;
    if end > info.size {
        return Err(ERROR_JOB_CREATION);
    }
    // SAFETY: `offset..end` lies inside the caller's buffer.
    let record = unsafe { info.buffer.cast::<u8>().add(info.offset) };
    unsafe { std::ptr::write_bytes(record, 0, size) };
    info.offset = end;
    Ok(record)
}

/// # Safety
/// `record + at .. + 4` must be writable.
unsafe fn put_u32(record: *mut u8, at: usize, value: u32) {
    unsafe { record.add(at).cast::<u32>().write_unaligned(value.to_le()) }
}

/// # Safety
/// `record + at .. + 8` must be writable.
unsafe fn put_u64(record: *mut u8, at: usize, value: u64) {
    unsafe { record.add(at).cast::<u64>().write_unaligned(value.to_le()) }
}

/// # Safety
/// `record` must have `size` writable bytes.
unsafe fn put_header(record: *mut u8, tag: u32, instance: u32, size: usize, aux: u32) {
    unsafe {
        put_u32(record, 0, tag);
        put_u32(record, 4, instance);
        put_u32(record, 8, size as u32);
        put_u32(record, 12, aux);
    }
}

/// # Safety
/// `info` must be a valid batch; `params` must be readable for `params_size` bytes when
/// `params_size <= 16` (larger blocks are read at Start).
pub unsafe fn record_initialize(
    info: *mut AjmBatchInfo,
    instance: u32,
    params: *const c_void,
    params_size: usize,
    result: *mut c_void,
) -> i32 {
    let record = match unsafe { reserve(info, JOB_CONTROL_SIZE) } {
        Ok(record) => record,
        Err(code) => return code,
    };
    let inline = params.is_null() || params_size <= INLINE_PARAMS;
    unsafe {
        put_header(
            record,
            TAG_INITIALIZE,
            instance,
            JOB_CONTROL_SIZE,
            u32::from(inline),
        );
        put_u64(record, 16, result as u64);
        put_u64(
            record,
            24,
            if params.is_null() {
                0
            } else {
                params_size as u64
            },
        );
        if params.is_null() {
            // A missing block parses as empty parameters; the codec rejects it at Start.
        } else if inline {
            std::ptr::copy_nonoverlapping(params.cast::<u8>(), record.add(32), params_size);
        } else {
            put_u64(record, 32, params as u64);
        }
    }
    0
}

/// # Safety
/// `info` must be a valid batch.
pub unsafe fn record_clear_context(
    info: *mut AjmBatchInfo,
    instance: u32,
    result: *mut c_void,
) -> i32 {
    match unsafe { reserve(info, JOB_CONTROL_SIZE) } {
        Ok(record) => {
            unsafe {
                put_header(record, TAG_CLEAR_CONTEXT, instance, JOB_CONTROL_SIZE, 0);
                put_u64(record, 16, result as u64);
            }
            0
        }
        Err(code) => code,
    }
}

/// # Safety
/// `info` must be a valid batch.
pub unsafe fn record_decode(
    info: *mut AjmBatchInfo,
    instance: u32,
    input: Span,
    output: Span,
    result: *mut c_void,
) -> i32 {
    match unsafe { reserve(info, JOB_RUN_SIZE) } {
        Ok(record) => {
            unsafe {
                put_header(record, TAG_DECODE, instance, JOB_RUN_SIZE, 0);
                put_u64(record, 16, input.address as u64);
                put_u64(record, 24, input.size as u64);
                put_u64(record, 32, output.address as u64);
                put_u64(record, 40, output.size as u64);
                put_u64(record, 48, result as u64);
            }
            0
        }
        Err(code) => code,
    }
}

/// # Safety
/// `info` must be a valid batch; each non-null span array must hold its count of entries.
/// The descriptors are copied now; the spans' bytes are read and written at Start.
pub unsafe fn record_decode_split(
    info: *mut AjmBatchInfo,
    instance: u32,
    inputs: *const AjmBuffer,
    input_count: usize,
    outputs: *const AjmBuffer,
    output_count: usize,
    result: *mut c_void,
) -> i32 {
    let size = input_count
        .checked_add(output_count)
        .and_then(|spans| spans.checked_mul(JOB_SPLIT_SPAN_SIZE))
        .and_then(|bytes| bytes.checked_add(JOB_SPLIT_BASE_SIZE))
        .filter(|&size| u32::try_from(size).is_ok());
    let (Some(size), Ok(aux)) = (size, u32::try_from(input_count)) else {
        return ERROR_JOB_CREATION;
    };
    let record = match unsafe { reserve(info, size) } {
        Ok(record) => record,
        Err(code) => return code,
    };
    unsafe {
        put_header(record, TAG_DECODE_SPLIT, instance, size, aux);
        put_u64(record, 16, result as u64);
        put_u64(record, 24, output_count as u64);
        let mut at = JOB_SPLIT_BASE_SIZE;
        for (array, count) in [(inputs, input_count), (outputs, output_count)] {
            for index in 0..count {
                // A null descriptor array leaves zero spans (no bytes, nothing written).
                if !array.is_null() {
                    let span = array.add(index).read_unaligned();
                    put_u64(record, at, span.address as u64);
                    put_u64(record, at + 8, span.size as u64);
                }
                at += JOB_SPLIT_SPAN_SIZE;
            }
        }
    }
    0
}

fn get_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap_or_default())
}

fn get_u64(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap_or_default())
}

fn get_usize(bytes: &[u8], at: usize) -> usize {
    get_u64(bytes, at) as usize
}

fn span_at(bytes: &[u8], at: usize) -> Span {
    Span {
        address: get_usize(bytes, at),
        size: get_usize(bytes, at + 8),
    }
}

/// Parse the used prefix of a batch into jobs, each with its offset.
pub fn parse(batch: &[u8]) -> Result<Vec<(usize, Job)>, Malformed> {
    let mut jobs = Vec::new();
    let mut offset = 0;
    while offset < batch.len() {
        let malformed = Malformed { offset };
        let rest = &batch[offset..];
        if rest.len() < 16 {
            return Err(malformed);
        }
        let tag = get_u32(rest, 0);
        let instance = get_u32(rest, 4);
        let size = get_u32(rest, 8) as usize;
        let aux = get_u32(rest, 12);
        if size < 16 || size > rest.len() {
            return Err(malformed);
        }
        let record = &rest[..size];
        let job = match (tag, size) {
            (TAG_INITIALIZE, JOB_CONTROL_SIZE) => {
                let params_size = get_usize(record, 24);
                let params = if aux == 1 {
                    if params_size > INLINE_PARAMS {
                        return Err(malformed);
                    }
                    Params::Inline(record[32..32 + params_size].to_vec())
                } else {
                    Params::Guest(Span {
                        address: get_usize(record, 32),
                        size: params_size,
                    })
                };
                Job::Initialize {
                    instance,
                    params,
                    result: get_usize(record, 16),
                }
            }
            (TAG_CLEAR_CONTEXT, JOB_CONTROL_SIZE) => Job::ClearContext {
                instance,
                result: get_usize(record, 16),
            },
            (TAG_DECODE, JOB_RUN_SIZE) => Job::Decode {
                instance,
                input: span_at(record, 16),
                output: span_at(record, 32),
                result: get_usize(record, 48),
            },
            (TAG_DECODE_SPLIT, _) => {
                if size < JOB_SPLIT_BASE_SIZE {
                    return Err(malformed);
                }
                let input_count = aux as usize;
                let output_count = get_usize(record, 24);
                let expected = input_count
                    .checked_add(output_count)
                    .and_then(|spans| spans.checked_mul(JOB_SPLIT_SPAN_SIZE))
                    .and_then(|bytes| bytes.checked_add(JOB_SPLIT_BASE_SIZE));
                if expected != Some(size) {
                    return Err(malformed);
                }
                let spans: Vec<Span> = (0..input_count + output_count)
                    .map(|index| span_at(record, JOB_SPLIT_BASE_SIZE + index * JOB_SPLIT_SPAN_SIZE))
                    .collect();
                let (inputs, outputs) = spans.split_at(input_count);
                Job::DecodeSplit {
                    instance,
                    inputs: inputs.to_vec(),
                    outputs: outputs.to_vec(),
                    result: get_usize(record, 16),
                }
            }
            _ => return Err(malformed),
        };
        jobs.push((offset, job));
        offset += size;
    }
    Ok(jobs)
}

#[cfg(test)]
mod truncated_record_tests {
    use super::*;

    #[test]
    fn split_header_must_cover_the_output_count() {
        for size in 16..JOB_SPLIT_BASE_SIZE {
            let mut record = vec![0u8; size];
            record[0..4].copy_from_slice(&TAG_DECODE_SPLIT.to_le_bytes());
            record[8..12].copy_from_slice(&(size as u32).to_le_bytes());
            assert!(parse(&record).is_err());
        }
    }
}
