//! Native owner of the title's six ACM imports, with synchronous CPU execution at batch
//! start. Builder inputs are copied into opaque native command records; sample buffers stay
//! guest-owned. The command records cannot be mixed with a firmware/Kyty batch builder.
//!
//! The public records and byte extents follow Kyty and the pinned AnyPS5 ACM encoder.
//! DSP data interpretation (binary16 format 1, DC/Nyquist packing and overlap workspace)
//! is a native implementation inferred from those extents, not a console-verified format.
//! Metadata/filter variants and paired FFT I/O are rejected rather than silently skipped.

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::{Mutex, MutexGuard, OnceLock};

mod dsp;

const BAD_CONTEXT: i32 = 0x8194_0002_u32 as i32;
const BAD_POINTER: i32 = 0x8194_0006_u32 as i32;
const BATCH_FULL: i32 = 0x8194_0009_u32 as i32;
const ALIGNMENT: i32 = 0x8194_000a_u32 as i32;
const MAX_CHANNELS: u32 = 256;
const GROUP_SIZE: usize = 8;
const DESCRIPTOR_BYTES: usize = 0x280;
const FFT: u32 = u32::from_le_bytes(*b"SVFT");
const REVERB: u32 = u32::from_le_bytes(*b"SVRV");

type AcmResult<T> = Result<T, i32>;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct AcmBatchInfo {
    pub buffer: *mut c_void,
    pub offset: usize,
    pub buffer_size: usize,
}

#[repr(C)]
pub struct AcmBatchError {
    pub reserved: [u32; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct AcmReverbBuffer {
    pub samples: *mut c_void,
    pub block_metadata: *const c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct AcmReverbInput {
    pub block_size: u32,
    pub block_count: u32,
    pub channel_count: u32,
    pub sample_format: u32,
    pub current_block: u32,
    pub available_blocks: u32,
    pub history: *const *const AcmReverbBuffer,
    pub input_channels: *const *const c_void,
    pub pending_blocks: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct AcmReverbFilter {
    pub block_size: u32,
    pub block_count: u32,
    pub channel_count: u32,
    pub sample_format: u32,
    pub block_metadata: *const c_void,
    pub channels: *const *const AcmReverbBuffer,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct AcmReverbOutput {
    pub block_size: u32,
    pub channel_count: u32,
    pub samples: *const *mut c_void,
    pub workspace: *const *mut c_void,
    pub gain: f32,
    pub previous_gain: f32,
    pub previous_samples: *const *mut c_void,
}

const _: () = {
    use std::mem::offset_of;
    assert!(size_of::<AcmBatchInfo>() == 24);
    assert!(offset_of!(AcmBatchInfo, offset) == 8);
    assert!(offset_of!(AcmBatchInfo, buffer_size) == 16);
    assert!(size_of::<AcmBatchError>() == 32);
    assert!(size_of::<AcmReverbBuffer>() == 16);
    assert!(size_of::<AcmReverbInput>() == 48);
    assert!(offset_of!(AcmReverbInput, history) == 24);
    assert!(offset_of!(AcmReverbInput, input_channels) == 32);
    assert!(offset_of!(AcmReverbInput, pending_blocks) == 40);
    assert!(size_of::<AcmReverbFilter>() == 32);
    assert!(offset_of!(AcmReverbFilter, channels) == 24);
    assert!(size_of::<AcmReverbOutput>() == 40);
    assert!(offset_of!(AcmReverbOutput, workspace) == 16);
    assert!(offset_of!(AcmReverbOutput, previous_samples) == 32);
};

// Native command records. Preserve the FFT extent and the total reverb capacity charge.
// Reverb moves its live descriptor records into the used prefix, leaving the rest of the
// stock 0x280-byte per-group reservation as unused tail space.
#[repr(C)]
#[derive(Clone, Copy)]
struct Header {
    tag: u32,
    bytes: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FftHeader {
    common: Header,
    size: u16,
    input_format: u8,
    output_format: u8,
    flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FftEntry {
    input: *const c_void,
    output: *mut c_void,
    reserved: [u64; 5],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ReverbHeader {
    common: Header,
    size: u32,
    format: u32,
    channels: u32,
    groups: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ReverbSource {
    pcm: *const c_void,
    history: *mut c_void,
    current: u32,
    available: u32,
    capacity: u32,
    reset_overlap: u32,
    reserved: [u64; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ReverbGroup {
    source_index: u32,
    count: u32,
    reserved: [u64; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ReverbRoute {
    filter: *const c_void,
    output: *mut c_void,
    overlap: *mut c_void,
    length: u32,
    format: u32,
    gain: f32,
    reserved: u32,
}

const _: () = {
    assert!(size_of::<FftHeader>() == 16);
    assert!(size_of::<FftEntry>() == 56);
    assert!(size_of::<ReverbHeader>() == 24);
    assert!(size_of::<ReverbSource>() == 56);
    assert!(size_of::<ReverbGroup>() == 40);
    assert!(size_of::<ReverbRoute>() * GROUP_SIZE <= DESCRIPTOR_BYTES);
};

#[derive(Clone, Copy)]
enum Format {
    Float,
    Half,
}

impl Format {
    fn parse(value: u32) -> AcmResult<Self> {
        match value {
            0 => Ok(Self::Float),
            1 => Ok(Self::Half),
            _ => Err(BAD_POINTER),
        }
    }

    fn width(self) -> usize {
        match self {
            Self::Float => 4,
            Self::Half => 2,
        }
    }

    /// Caller supplies a readable span of `len` scalars of this format.
    unsafe fn read(self, ptr: *const c_void, len: usize) -> Vec<f32> {
        let mut values = vec![0.0; len];
        // SAFETY: same readable-span contract as `read_into`.
        unsafe { self.read_into(ptr, &mut values) };
        values
    }

    /// Caller supplies a readable span of `values.len()` scalars of this format.
    unsafe fn read_into(self, ptr: *const c_void, values: &mut [f32]) {
        for (i, dst) in values.iter_mut().enumerate() {
            // SAFETY: the span/format are provided by the ABI caller.
            *dst = unsafe {
                match self {
                    Self::Float => ptr.cast::<f32>().add(i).read_unaligned(),
                    Self::Half => dsp::from_half(ptr.cast::<u16>().add(i).read_unaligned()),
                }
            };
        }
    }

    /// Caller supplies a writable span of `values.len()` scalars of this format.
    unsafe fn write(self, ptr: *mut c_void, values: &[f32]) {
        for (i, &v) in values.iter().enumerate() {
            // SAFETY: the span/format are provided by the ABI caller.
            unsafe {
                match self {
                    Self::Float => ptr.cast::<f32>().add(i).write_unaligned(v),
                    Self::Half => ptr.cast::<u16>().add(i).write_unaligned(dsp::to_half(v)),
                }
            }
        }
    }
}

fn span<T>(ptr: *const T, count: usize) -> AcmResult<()> {
    let n = count.checked_mul(size_of::<T>()).ok_or(BAD_POINTER)?;
    if n > isize::MAX as usize
        || (n != 0 && ptr.is_null())
        || (ptr as usize).checked_add(n).is_none()
    {
        return Err(BAD_POINTER);
    }
    Ok(())
}

fn samples(ptr: *const c_void, count: usize, format: Format) -> AcmResult<()> {
    if ptr.is_null() {
        return Err(BAD_POINTER);
    }
    if ptr.addr() & 127 != 0 {
        return Err(ALIGNMENT);
    }
    span(
        ptr.cast::<u8>(),
        count.checked_mul(format.width()).ok_or(BAD_POINTER)?,
    )
}

fn fft_params(
    size: i32,
    input_format: i32,
    output_format: i32,
    flags: u32,
) -> AcmResult<(Format, Format)> {
    // Bit 0 selects a zero-padded real transform; bit 3 disables firmware telemetry.
    // Paired inputs/outputs and unknown flags are intentionally unsupported.
    if !matches!(size, 256 | 512 | 1024 | 2048)
        || flags & !9 != 0
        || (size == 2048 && flags & 1 == 0)
    {
        return Err(BAD_POINTER);
    }
    Ok((
        Format::parse(input_format as u32)?,
        Format::parse(output_format as u32)?,
    ))
}

struct Buffer {
    ptr: *mut u8,
    cursor: usize,
    limit: usize,
}

impl Buffer {
    fn builder(info: AcmBatchInfo, bytes: usize, reserve: usize) -> AcmResult<Self> {
        if info.buffer.is_null() || info.offset % 8 != 0 {
            return Err(BAD_POINTER);
        }
        let limit = info.buffer_size.checked_sub(reserve).ok_or(BATCH_FULL)?;
        if info.offset > limit || bytes > limit - info.offset {
            return Err(BATCH_FULL);
        }
        let ptr = info.buffer.cast::<u8>();
        span(ptr, info.buffer_size)?;
        Ok(Self {
            ptr,
            cursor: info.offset,
            limit,
        })
    }

    /// Caller has reserved capacity for this write.
    unsafe fn push<T>(&mut self, value: T) {
        // SAFETY: `builder` checks the combined extent before any writes.
        unsafe { self.ptr.add(self.cursor).cast::<T>().write_unaligned(value) };
        self.cursor += size_of::<T>();
    }
}

fn command_bytes(base: usize, n: usize, stride: usize) -> AcmResult<usize> {
    let bytes = n
        .checked_mul(stride)
        .and_then(|bytes| base.checked_add(bytes))
        .ok_or(BATCH_FULL)?;
    u32::try_from(bytes).map_err(|_| BATCH_FULL)?;
    Ok(bytes)
}

unsafe fn build_fft(
    batch: *mut AcmBatchInfo,
    size: i32,
    count: i32,
    input_format: i32,
    inputs: *const *const c_void,
    output_format: i32,
    outputs: *const *mut c_void,
    flags: u32,
) -> AcmResult<()> {
    let (src_format, dst_format) = fft_params(size, input_format, output_format, flags)?;
    if batch.is_null() || count <= 0 {
        return Err(BAD_POINTER);
    }
    let count = count as usize;
    span(inputs, count)?;
    span(outputs, count)?;
    let bytes = command_bytes(size_of::<FftHeader>(), count, size_of::<FftEntry>())?;
    // SAFETY: `batch` and the input/output tables are readable per the FFI contract.
    let mut buffer = Buffer::builder(unsafe { batch.read_unaligned() }, bytes, 0)?;
    let mut entries = Vec::new();
    entries.try_reserve_exact(count).map_err(|_| BATCH_FULL)?;
    let input_len = if flags & 1 != 0 {
        size as usize / 2
    } else {
        size as usize
    };
    for i in 0..count {
        let (input, output) = unsafe {
            (
                inputs.add(i).read_unaligned(),
                outputs.add(i).read_unaligned(),
            )
        };
        samples(input, input_len, src_format)?;
        samples(output, size as usize, dst_format)?;
        entries.push(FftEntry {
            input,
            output,
            reserved: [0; 5],
        });
    }
    // SAFETY: buffer capacity is reserved and the records retain only long-lived sample pointers.
    unsafe {
        buffer.push(FftHeader {
            common: Header {
                tag: FFT,
                bytes: bytes as u32,
            },
            size: size as u16,
            input_format: input_format as u8,
            output_format: output_format as u8,
            flags,
        });
        for entry in entries {
            buffer.push(entry);
        }
        (&raw mut (*batch).offset).write_unaligned(buffer.cursor);
    }
    Ok(())
}

fn block_size(size: u32) -> AcmResult<usize> {
    match size {
        128 | 256 | 512 | 1024 => Ok(size as usize),
        _ => Err(BAD_POINTER),
    }
}

fn spectrum_slots(ptr: *const c_void, block: usize, slots: u32, format: Format) -> AcmResult<()> {
    let elements = block * 2 * slots as usize; // bounded by u32 slot count on the x86-64 ABI
    if slots == 0 || elements * format.width() > u32::MAX as usize {
        return Err(BAD_POINTER);
    }
    samples(ptr, elements, format)
}

unsafe fn build_reverb(
    batch: *mut AcmBatchInfo,
    mode: u32,
    input: *mut AcmReverbInput,
    count: u32,
    filters: *const *const AcmReverbFilter,
    gains: *const f32,
    outputs: *const *const AcmReverbOutput,
) -> AcmResult<()> {
    if batch.is_null() || mode != 1 || input.is_null() || !(1..=MAX_CHANNELS).contains(&count) {
        return Err(BAD_POINTER);
    }
    span(filters, count as usize)?;
    span(outputs, count as usize)?;
    if !gains.is_null() {
        span(gains, count as usize)?;
    }
    // SAFETY: successful validation requires readable guest records and pointer tables.
    let source = unsafe { input.read_unaligned() };
    let block = block_size(source.block_size)?;
    let format = Format::parse(source.sample_format)?;
    if !(1..=MAX_CHANNELS).contains(&source.channel_count)
        || source.block_count == 0
        || source.available_blocks > source.block_count
        || (source.available_blocks != 0 && source.current_block > source.block_count)
    {
        return Err(BAD_POINTER);
    }
    let channels = source.channel_count as usize;
    span(source.history, channels)?;
    span(source.input_channels, channels)?;
    let reset = source.available_blocks == 0;
    let current = if reset || source.current_block == 0 {
        source.block_count
    } else {
        source.current_block
    } - 1;
    let available = source
        .available_blocks
        .saturating_add(1)
        .min(source.block_count);
    let mut sources = Vec::with_capacity(channels);
    let mut routes = vec![Vec::new(); channels];
    // SAFETY: all guest pointer tables/descriptors are readable and live for this call.
    // Only the sample pointers, extents and scalar values survive in the command records.
    unsafe {
        for i in 0..channels {
            let history_ptr = source.history.add(i).read_unaligned();
            if history_ptr.is_null() {
                return Err(BAD_POINTER);
            }
            let history = history_ptr.read_unaligned();
            if !history.block_metadata.is_null() {
                return Err(BAD_POINTER);
            }
            let pcm = source.input_channels.add(i).read_unaligned();
            samples(pcm, block, Format::Float)?;
            spectrum_slots(history.samples, block, source.block_count, format)?;
            sources.push(ReverbSource {
                pcm,
                history: history.samples,
                current,
                available,
                capacity: source.block_count,
                reset_overlap: u32::from(reset),
                reserved: [0; 3],
            });
        }
        for i in 0..count as usize {
            let filter = filters.add(i).read_unaligned();
            let out = outputs.add(i).read_unaligned();
            if filter.is_null() || out.is_null() {
                return Err(BAD_POINTER);
            }
            let (filter, out) = (filter.read_unaligned(), out.read_unaligned());
            let n = filter.channel_count;
            let out_count = n.max(source.channel_count);
            if filter.block_size != source.block_size
                || out.block_size != source.block_size
                || filter.block_count == 0
                || !(1..=MAX_CHANNELS).contains(&n)
                || out.channel_count != out_count
                || (n != source.channel_count && n != 1 && channels != 1)
                || !filter.block_metadata.is_null()
            {
                return Err(BAD_POINTER);
            }
            let filter_format = Format::parse(filter.sample_format)?;
            span(filter.channels, n as usize)?;
            span(out.samples, out_count as usize)?;
            span(out.workspace, out_count as usize)?;
            let gain = if gains.is_null() {
                1.0
            } else {
                gains.add(i).read_unaligned()
            };
            let length = available.min(filter.block_count);
            for channel in 0..out_count as usize {
                let source_channel = if channels == 1 { 0 } else { channel };
                let filter_channel = if n == 1 { 0 } else { channel };
                let ir = filter.channels.add(filter_channel).read_unaligned();
                if ir.is_null() {
                    return Err(BAD_POINTER);
                }
                let ir = ir.read_unaligned();
                if !ir.block_metadata.is_null() {
                    return Err(BAD_POINTER);
                }
                let pcm = out.samples.add(channel).read_unaligned();
                let overlap = out.workspace.add(channel).read_unaligned();
                spectrum_slots(ir.samples, block, length, filter_format)?;
                samples(pcm, block, Format::Float)?;
                samples(overlap, block, Format::Float)?;
                routes[source_channel].push(ReverbRoute {
                    filter: ir.samples,
                    output: pcm,
                    overlap,
                    length,
                    format: filter.sample_format,
                    gain,
                    reserved: 0,
                });
            }
        }
    }
    let groups = routes
        .iter()
        .map(|routes| routes.len().div_ceil(GROUP_SIZE))
        .sum::<usize>();
    let base = command_bytes(
        size_of::<ReverbHeader>(),
        channels,
        size_of::<ReverbSource>(),
    )?;
    let without_routes = command_bytes(base, groups, size_of::<ReverbGroup>())?;
    let route_count = routes.iter().map(Vec::len).sum::<usize>();
    let bytes = command_bytes(without_routes, route_count, size_of::<ReverbRoute>())?;
    // Keep the remaining batch budget unchanged: descriptors in the prefix no longer need
    // space in the tail. Each group has at most GROUP_SIZE routes and fits its reservation.
    let reserve = groups
        .checked_mul(DESCRIPTOR_BYTES)
        .and_then(|n| n.checked_sub(bytes - without_routes))
        .ok_or(BATCH_FULL)?;
    // SAFETY: the FFI caller supplies a readable batch record and writable buffer.
    let mut buffer = Buffer::builder(unsafe { batch.read_unaligned() }, bytes, reserve)?;
    // SAFETY: `builder` checked capacity for every record; `batch` and `input` are writable.
    unsafe {
        buffer.push(ReverbHeader {
            common: Header {
                tag: REVERB,
                bytes: bytes as u32,
            },
            size: source.block_size,
            format: source.sample_format,
            channels: source.channel_count,
            groups: groups as u32,
        });
        for source in sources {
            buffer.push(source);
        }
        for (index, routes) in routes.iter().enumerate() {
            for group in routes.chunks(GROUP_SIZE) {
                buffer.push(ReverbGroup {
                    source_index: index as u32,
                    count: group.len() as u32,
                    reserved: [0; 4],
                });
                for &route in group {
                    buffer.push(route);
                }
            }
        }
        // Publish the new command limit, used length and ring cursor only after validation.
        (&raw mut (*batch).buffer_size).write_unaligned(buffer.limit);
        (&raw mut (*batch).offset).write_unaligned(buffer.cursor);
        (&raw mut (*input).current_block).write_unaligned(current);
        (&raw mut (*input).available_blocks).write_unaligned(available);
    }
    Ok(())
}

struct ReverbChannel {
    source: ReverbSource,
    routes: Vec<ReverbRoute>,
}

enum Job {
    Fft {
        size: usize,
        real: bool,
        input: Format,
        output: Format,
        entries: Vec<FftEntry>,
    },
    Reverb {
        block: usize,
        format: Format,
        channels: Vec<ReverbChannel>,
    },
}

/// The ABI caller guarantees that `info.buffer` is readable for `info.offset` bytes and
/// that any command sample pointers come from the native builders above.
unsafe fn decode(info: AcmBatchInfo, jobs: &mut Vec<Job>) -> AcmResult<()> {
    if info.offset > info.buffer_size || info.offset % 8 != 0 {
        return Err(BAD_POINTER);
    }
    if info.offset == 0 {
        return Ok(());
    }
    let ptr = info.buffer.cast::<u8>();
    span(ptr, info.offset)?;
    let mut pos = 0;
    // SAFETY: each typed read is bounded by the used prefix. Record fields are
    // integers/floats/raw pointers; the caller owns the sample buffers.
    unsafe {
        while pos < info.offset {
            if info.offset - pos < size_of::<Header>() {
                return Err(BAD_POINTER);
            }
            let head = ptr.add(pos).cast::<Header>().read_unaligned();
            let bytes = head.bytes as usize;
            if bytes > info.offset - pos {
                return Err(BAD_POINTER);
            }
            match head.tag {
                FFT if bytes >= size_of::<FftHeader>()
                    && (bytes - size_of::<FftHeader>()) % size_of::<FftEntry>() == 0 =>
                {
                    ()
                }
                REVERB if bytes >= size_of::<ReverbHeader>() => {
                    let h = ptr.add(pos).cast::<ReverbHeader>().read_unaligned();
                    if !(1..=MAX_CHANNELS).contains(&h.channels) || h.groups < h.channels {
                        return Err(BAD_POINTER);
                    }
                    let base = command_bytes(
                        size_of::<ReverbHeader>(),
                        h.channels as usize,
                        size_of::<ReverbSource>(),
                    )?;
                    let group_min = size_of::<ReverbGroup>() + size_of::<ReverbRoute>();
                    let min = command_bytes(base, h.groups as usize, group_min)
                        .map_err(|_| BAD_POINTER)?;
                    if min > bytes {
                        return Err(BAD_POINTER);
                    }
                }
                _ => return Err(BAD_POINTER),
            }
            let base = ptr.add(pos);
            if head.tag == FFT {
                let h = base.cast::<FftHeader>().read_unaligned();
                let (input, output) = fft_params(
                    h.size as i32,
                    h.input_format as i32,
                    h.output_format as i32,
                    h.flags,
                )?;
                let size = h.size as usize;
                let real = h.flags & 1 != 0;
                let count = (head.bytes as usize - size_of::<FftHeader>()) / size_of::<FftEntry>();
                if count == 0 {
                    return Err(BAD_POINTER);
                }
                let entries_ptr = base.add(size_of::<FftHeader>()).cast::<FftEntry>();
                let mut entries = Vec::new();
                entries.try_reserve_exact(count).map_err(|_| BATCH_FULL)?;
                for i in 0..count {
                    let entry = entries_ptr.add(i).read_unaligned();
                    samples(entry.input, if real { size / 2 } else { size }, input)?;
                    samples(entry.output, size, output)?;
                    entries.push(entry);
                }
                jobs.push(Job::Fft {
                    size,
                    real,
                    input,
                    output,
                    entries,
                });
            } else {
                let h = base.cast::<ReverbHeader>().read_unaligned();
                let block = block_size(h.size)?;
                let format = Format::parse(h.format)?;
                let source_ptr = base.add(size_of::<ReverbHeader>()).cast::<ReverbSource>();
                let mut channels = Vec::with_capacity(h.channels as usize);
                for i in 0..h.channels as usize {
                    let source = source_ptr.add(i).read_unaligned();
                    if source.current >= source.capacity
                        || source.available == 0
                        || source.available > source.capacity
                    {
                        return Err(BAD_POINTER);
                    }
                    samples(source.pcm, block, Format::Float)?;
                    spectrum_slots(source.history, block, source.capacity, format)?;
                    channels.push(ReverbChannel {
                        source,
                        routes: Vec::new(),
                    });
                }
                let mut cursor =
                    size_of::<ReverbHeader>() + h.channels as usize * size_of::<ReverbSource>();
                for _ in 0..h.groups {
                    if bytes - cursor < size_of::<ReverbGroup>() {
                        return Err(BAD_POINTER);
                    }
                    let group = base.add(cursor).cast::<ReverbGroup>().read_unaligned();
                    cursor += size_of::<ReverbGroup>();
                    let channel = channels
                        .get_mut(group.source_index as usize)
                        .ok_or(BAD_POINTER)?;
                    if !(1..=GROUP_SIZE as u32).contains(&group.count) {
                        return Err(BAD_POINTER);
                    }
                    let route_bytes = group.count as usize * size_of::<ReverbRoute>();
                    if bytes - cursor < route_bytes {
                        return Err(BAD_POINTER);
                    }
                    let route_ptr = base.add(cursor).cast::<ReverbRoute>();
                    cursor += route_bytes;
                    for j in 0..group.count as usize {
                        let route = route_ptr.add(j).read_unaligned();
                        if route.length > channel.source.available {
                            return Err(BAD_POINTER);
                        }
                        spectrum_slots(
                            route.filter,
                            block,
                            route.length,
                            Format::parse(route.format)?,
                        )?;
                        samples(route.output, block, Format::Float)?;
                        samples(route.overlap, block, Format::Float)?;
                        channel.routes.push(route);
                    }
                }
                if cursor != bytes || channels.iter().any(|channel| channel.routes.is_empty()) {
                    return Err(BAD_POINTER);
                }
                jobs.push(Job::Reverb {
                    block,
                    format,
                    channels,
                });
            }
            pos += bytes;
        }
    }
    Ok(())
}

impl Job {
    /// All source and destination storage is live for batch execution.
    unsafe fn run(self) {
        // SAFETY: `decode` validated format/count/shape; actual guest pointer validity is the
        // caller's responsibility. Reads stage into owned memory before any corresponding write.
        unsafe {
            match self {
                Self::Fft {
                    size,
                    real,
                    input,
                    output,
                    entries,
                } => {
                    let mut packed = vec![0.0; size];
                    for entry in entries {
                        let samples = input.read(entry.input, if real { size / 2 } else { size });
                        if real {
                            dsp::pack(&dsp::forward_real(&samples, size), &mut packed);
                        } else {
                            let mut bins = samples
                                .chunks_exact(2)
                                .map(|pair| dsp::Complex {
                                    re: pair[0],
                                    im: pair[1],
                                })
                                .collect::<Vec<_>>();
                            dsp::transform(&mut bins, false);
                            for (dst, bin) in packed.chunks_exact_mut(2).zip(bins) {
                                dst[0] = bin.re;
                                dst[1] = bin.im;
                            }
                        }
                        output.write(entry.output, &packed);
                    }
                }
                Self::Reverb {
                    block,
                    format,
                    channels,
                } => execute_reverb(block, format, &channels),
            }
        }
    }
}

/// Validated caller-owned PCM, IR, history ring, and overlap buffers stay live to completion.
unsafe fn execute_reverb(block: usize, format: Format, channels: &[ReverbChannel]) {
    let size = 2 * block;
    let stride = size * format.width();
    // Keep each input FFT shared across all its routes; stage sources first so that an
    // output which aliases an input cannot replace another channel's current PCM grain.
    let mut newest = Vec::with_capacity(channels.len());
    // SAFETY: the builder/decoder checked byte extents and the caller owns the buffers.
    unsafe {
        for channel in channels {
            let pcm = Format::Float.read(channel.source.pcm, block);
            let mut packed = vec![0.0; size];
            dsp::pack(&dsp::forward_real(&pcm, size), &mut packed);
            newest.push(packed);
        }
        for (channel, packed) in channels.iter().zip(newest) {
            let source = channel.source;
            let slot = source
                .history
                .cast::<u8>()
                .add(source.current as usize * stride);
            format.write(slot.cast(), &packed);
            let used = channel
                .routes
                .iter()
                .map(|route| route.length)
                .max()
                .unwrap_or(0);
            let mut sums = vec![vec![0.0; size]; channel.routes.len()];
            let mut spectrum = vec![0.0; size];
            let mut partition = vec![0.0; size];
            for age in 0..used as usize {
                let index = (source.current as usize + age) % source.capacity as usize;
                let addr = source.history.cast::<u8>().add(index * stride);
                format.read_into(addr.cast(), &mut spectrum);
                for (route, sum) in channel.routes.iter().zip(&mut sums) {
                    if age >= route.length as usize {
                        continue;
                    }
                    let filter_format = if route.format == 0 {
                        Format::Float
                    } else {
                        Format::Half
                    };
                    let filter_stride = size * filter_format.width();
                    let address = route.filter.cast::<u8>().add(age * filter_stride);
                    filter_format.read_into(address.cast(), &mut partition);
                    dsp::multiply_add(sum, &spectrum, &partition);
                }
            }
            for (route, sum) in channel.routes.iter().zip(sums) {
                let time = dsp::inverse_real(&sum);
                let mut out = if source.reset_overlap != 0 {
                    vec![0.0; block]
                } else {
                    Format::Float.read(route.overlap, block)
                };
                for (dst, sample) in out.iter_mut().zip(&time[..block]) {
                    *dst = (*dst + sample.re) * route.gain;
                }
                let tail = time[block..]
                    .iter()
                    .map(|sample| sample.re)
                    .collect::<Vec<_>>();
                Format::Float.write(route.overlap, &tail);
                Format::Float.write(route.output, &out);
            }
        }
    }
}

#[derive(Default)]
struct Service {
    contexts: HashMap<u32, HashSet<u32>>,
    last_context: u32,
    last_batch: u32,
}

fn next_id(last: &mut u32) -> u32 {
    *last = last.wrapping_add(1).max(1);
    *last
}

impl Service {
    fn create(&mut self) -> u32 {
        loop {
            let id = next_id(&mut self.last_context);
            if let std::collections::hash_map::Entry::Vacant(slot) = self.contexts.entry(id) {
                slot.insert(HashSet::new());
                return id;
            }
        }
    }

    fn destroy(&mut self, context: u32) -> i32 {
        if self.contexts.remove(&context).is_some() {
            0
        } else {
            BAD_CONTEXT
        }
    }

    fn wait(&mut self, context: u32, receipt: u32) -> i32 {
        let Some(ready) = self.contexts.get_mut(&context) else {
            return BAD_CONTEXT;
        };
        if ready.remove(&receipt) {
            0
        } else {
            BAD_POINTER
        }
    }

    /// The caller supplies live guest records and writable receipt/error pointers.
    unsafe fn submit(
        &mut self,
        context: u32,
        count: u32,
        infos: *const *const AcmBatchInfo,
        error: *mut AcmBatchError,
        receipt: *mut u32,
    ) -> AcmResult<()> {
        if receipt.is_null() {
            return Err(BAD_POINTER);
        }
        let ready = self.contexts.get_mut(&context).ok_or(BAD_CONTEXT)?;
        span(infos, count as usize)?;
        let mut jobs = Vec::new();
        // SAFETY: preflight every command before touching any sample buffers.
        unsafe {
            for i in 0..count as usize {
                let info = infos.add(i).read_unaligned();
                if info.is_null() {
                    return Err(BAD_POINTER);
                }
                decode(info.read_unaligned(), &mut jobs)?;
            }
            ready.try_reserve(1).map_err(|_| BATCH_FULL)?;
            let id = loop {
                let id = next_id(&mut self.last_batch);
                if !ready.contains(&id) {
                    break id;
                }
            };
            for job in jobs {
                job.run();
            }
            ready.insert(id);
            if !error.is_null() {
                error.write_unaligned(AcmBatchError { reserved: [0; 8] });
            }
            receipt.write_unaligned(id);
        }
        Ok(())
    }
}

fn owner() -> MutexGuard<'static, Service> {
    static ACM: OnceLock<Mutex<Service>> = OnceLock::new();
    ACM.get_or_init(|| Mutex::new(Service::default()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `ZIXln2K3XMk` sceAcmContextCreate.
///
/// # Safety
/// Non-null `context` must be writable as a guest `u32`.
pub unsafe extern "sysv64" fn skylinevice_native_acm_context_create(context: *mut u32) -> i32 {
    if context.is_null() {
        return BAD_POINTER;
    }
    // SAFETY: pointer validity is supplied by the caller.
    unsafe { context.write_unaligned(owner().create()) };
    0
}

/// `jBgBjAj02R8` sceAcmContextDestroy.
pub extern "sysv64" fn skylinevice_native_acm_context_destroy(context: u32) -> i32 {
    owner().destroy(context)
}

/// `8fe55ktlNVo` sceAcmBatchStartBuffers.
///
/// # Safety
/// `infos` must give `count` readable batch pointers with live used prefixes (`offset` bytes)
/// containing commands emitted only by this owner. All sample buffers must remain live,
/// correctly sized and not accessed concurrently until return. `receipt` and non-null `error`
/// point to writable guest storage and must not alias batch command/sample storage.
pub unsafe extern "sysv64" fn skylinevice_native_acm_batch_start_buffers(
    context: u32,
    count: u32,
    infos: *const *const AcmBatchInfo,
    error: *mut AcmBatchError,
    receipt: *mut u32,
) -> i32 {
    // SAFETY: forwarded to the synchronous service under the same ABI preconditions.
    unsafe { owner().submit(context, count, infos, error, receipt) }
        .map_or_else(|code| code, |()| 0)
}

/// `RLN3gRlXJLE` sceAcmBatchWait. A successful wait consumes the matching completed receipt.
/// There is no pending state or timeout because `BatchStartBuffers` runs synchronously.
pub extern "sysv64" fn skylinevice_native_acm_batch_wait(
    context: u32,
    receipt: u32,
    _timeout: u32,
) -> i32 {
    owner().wait(context, receipt)
}

/// `KovqaFbmtsM` sceAcm_FFT. Appends a transform; does not touch audio data until submit.
///
/// # Safety
/// Non-null guest pointers must be valid: writable batch and command storage, and readable
/// `count`-entry pointer tables. Individual buffers must have format-sized extents through
/// submission: `size/2` real input or `size` interleaved scalars; `size` output scalars.
pub unsafe extern "sysv64" fn skylinevice_native_acm_fft(
    batch: *mut AcmBatchInfo,
    size: i32,
    count: i32,
    input_format: i32,
    inputs: *const *const c_void,
    output_format: i32,
    outputs: *const *mut c_void,
    flags: u32,
) -> i32 {
    // SAFETY: the caller supplies the ABI extent and lifetime.
    unsafe {
        build_fft(
            batch,
            size,
            count,
            input_format,
            inputs,
            output_format,
            outputs,
            flags,
        )
    }
    .map_or_else(|code| code, |()| 0)
}

/// `u70oWo92SYQ` sceAcm_ConvReverb_SharedInput. Appends a partitioned reverb job and
/// advances input ring bookkeeping. Input PCM is shared across all IR routes for each channel.
///
/// # Safety
/// Batch/input records and command storage are writable, filter/output records and all
/// descriptor pointer tables are readable. The still-live submitted buffers hold `block_size`
/// f32 values each for PCM and overlap, and `2 * block_size` packed scalars per history/IR slot.
/// Output and overlap buffers must be distinct. If a route is added to a nonempty ring its
/// overlap must be initialized by the caller. The ring and buffers must not be touched by
/// another thread until the batch finishes. No guest pointer table is retained.
pub unsafe extern "sysv64" fn skylinevice_native_acm_conv_reverb_shared_input(
    batch: *mut AcmBatchInfo,
    mode: u32,
    input: *mut AcmReverbInput,
    count: u32,
    filters: *const *const AcmReverbFilter,
    gains: *const f32,
    outputs: *const *const AcmReverbOutput,
) -> i32 {
    // SAFETY: the caller supplies the ABI extents and lifetime.
    unsafe { build_reverb(batch, mode, input, count, filters, gains, outputs) }
        .map_or_else(|code| code, |()| 0)
}

#[cfg(test)]
mod tests;
