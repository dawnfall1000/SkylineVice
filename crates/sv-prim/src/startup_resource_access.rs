//! S1 RA1: the one shared native `declare()` (spec
//! `docs/engine/native-renderer-spec/S1/spec.md` 2.2).
//!
//! Every native bind/draw/dispatch/copy/clear owner, the replaced title
//! declaration entries (`0023F890`, `00240C50`, `00240EF0`, `062FDC60`,
//! `064137D0`) and the 58 wrapper declare slots funnel here. A declaration is
//! either recorded now (the caller owns the primary recording) or appended to
//! its worker's `ContextLog` and applied when `flush_worker_logs` replays it
//! (`SyncRecorder::access` -> [`replay`]). The tracker state changes only when
//! the declaration is applied, so layout follows recording order.
//!
//! Resolution: the key is the engine object address. Built in: texfamily
//! backings (image) and raw-view roots (buffer); other owners register an
//! [`AccessResolver`]. An unknown key is ignored (stock `0023F890` skips an
//! object without a registry id; a native object is found by address
//! regardless of its `+0x12` id, see the handoff note on id 0).

use crate::startup_reader_chokes::{self as chokes, Lease, Recording};
use anyhow::{Context, Result, bail};
use ash::vk;
use std::collections::HashMap;
use std::sync::Mutex;
use sv_frame::resource_access::{
    self as ra, Access, AccessOp, BufferTracker, EngineClass, Range, ResourceRecord, SubRange, Want,
};

/// What a key resolves to.
#[derive(Clone)]
pub enum Resolved {
    Image {
        owner: &'static str,
        image: vk::Image,
        format: vk::Format,
        mips: u32,
        layers: u32,
        lease: Lease,
    },
    Buffer {
        owner: &'static str,
        buffer: vk::Buffer,
        lease: Lease,
    },
}

/// `(title image base, engine object address) -> native resource`; `None` = not mine.
pub type AccessResolver = fn(usize, u64) -> Option<Resolved>;

static RESOLVERS: Mutex<Vec<AccessResolver>> = Mutex::new(Vec::new());

pub fn register_access_resolver(resolver: AccessResolver) {
    let mut all = RESOLVERS.lock().unwrap_or_else(|e| e.into_inner());
    if !all.iter().any(|known| *known as usize == resolver as usize) {
        all.push(resolver);
    }
}

fn texfamily_backing(image: usize, key: u64) -> Option<Resolved> {
    let backing = crate::startup_prim_texfamily::resolve_backing(image, key as usize)?;
    let native = &backing.image;
    Some(Resolved::Image {
        owner: "texfamily",
        image: native.image,
        format: native.format,
        mips: native.mips.max(1),
        layers: native.layers.max(1),
        lease: native.clone(),
    })
}

fn rawview_root(image: usize, key: u64) -> Option<Resolved> {
    let root = crate::startup_prim_rawview::resolve_root(image, key as usize).ok()??;
    Some(Resolved::Buffer { owner: "rawview", buffer: root.buffer, lease: root.lease })
}

pub fn resolve(image: usize, key: u64) -> Option<Resolved> {
    if key == 0 {
        return None;
    }
    if let Some(found) = texfamily_backing(image, key).or_else(|| rawview_root(image, key)) {
        return Some(found);
    }
    let registered = RESOLVERS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    registered.into_iter().find_map(|r| r(image, key))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ignore {
    /// No native owner and registry id 0 (stock `0023F890` guard).
    IdZero,
    /// No native owner claims the key.
    UnknownKey,
    NullRecord,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declared {
    /// Per-thread declare switch off (stock `ctx+0x1218C != 1`).
    Disabled,
    Ignored(Ignore),
    /// Appended to the worker log; applied at replay.
    Logged,
    Recorded { barriers: usize },
}

/// Where the declaration goes.
pub enum Sink<'a, 'r> {
    /// The caller owns the active primary recording: apply now.
    Record(&'a mut Recording<'r>),
    /// A worker command context (`ContextLog` key): apply at replay.
    Log(u64),
}

/// The shared declaration (S1 2.2). `image` is the title image base.
pub fn declare(image: usize, sink: Sink<'_, '_>, op: AccessOp) -> Result<Declared> {
    if !ra::declare_enabled() {
        return Ok(Declared::Disabled);
    }
    if let Access::Engine(engine) = op.access {
        // Unknown kinds are a named stop (S1 2.2.1); never lowered by guess.
        ra::engine_class(u32::from(engine.raw))?;
    }
    match sink {
        Sink::Log(buffer) => {
            sv_frame::startup_sync_owner::log_worker_access(buffer, op)?;
            Ok(Declared::Logged)
        }
        Sink::Record(rec) => replay(rec, image, &op),
    }
}

/// Title declaration `0023F890(ctx, a2, a3 = record, a4 = packed range, a5 = access)`:
/// decodes on the declaring thread (the record may be freed before replay).
///
/// # Safety
/// `record` is null or a readable stock resource record.
pub unsafe fn declare_engine(image: usize, sink: Sink<'_, '_>, lane: u8, a2: u8, record: usize, packed: u64, a5: u32) -> Result<Declared> {
    if !ra::declare_enabled() {
        return Ok(Declared::Disabled);
    }
    if record == 0 {
        return Ok(Declared::Ignored(Ignore::NullRecord));
    }
    let (access, _class) = ra::decode_access(a5, a2)?;
    let fields = unsafe { ResourceRecord::read(record) };
    if resolve(image, record as u64).is_none() {
        return Ok(Declared::Ignored(if fields.id == 0 { Ignore::IdZero } else { Ignore::UnknownKey }));
    }
    let range = if fields.is_typed_texture() {
        let sub = ra::decode_range(packed, &fields)?;
        if sub.mip0 == 0 && sub.layer0 == 0 && sub.mips == fields.total_mips() && sub.layers == fields.total_layers() {
            Range::Whole
        } else {
            Range::Sub(sub)
        }
    } else {
        Range::Whole
    };
    declare(image, sink, AccessOp { lane, key: record as u64, range, access: Access::Engine(access) })
}

fn want_of(access: Access) -> Result<Want> {
    Ok(match access {
        Access::Native(n) => Want::State(n.state()),
        Access::Engine(e) => match ra::engine_class(u32::from(e.raw))? {
            EngineClass::OrderOnly => Want::OrderOnly,
        },
    })
}

static BUFFERS: Mutex<Option<HashMap<(usize, u64), BufferTracker>>> = Mutex::new(None);

/// Apply one declaration to the active recording (replay of a worker log, or a
/// frame-thread declaration). The single place the tracker changes for it.
pub fn replay(rec: &mut Recording<'_>, image: usize, op: &AccessOp) -> Result<Declared> {
    let Some(found) = resolve(image, op.key) else {
        sv_core::startup_guard_log::observe_once("declare unknown key", op.key, || {
            format!("resource-access declaration for {:#x} ({:?}) has no native owner: ignored", op.key, op.access)
        });
        return Ok(Declared::Ignored(Ignore::UnknownKey));
    };
    let want = want_of(op.access)?;
    match found {
        Resolved::Image { owner, image: vk_image, format, mips, layers, lease } => {
            let range = match op.range {
                Range::Whole => None,
                Range::Sub(sub) => Some(check_range(owner, sub, mips, layers)?),
            };
            if let Access::Native(n) = op.access {
                if n.is_read() && !chokes::image_tracked(image, vk_image)? {
                    // S1 2.2.3: unwritten-before-read keeps the first-init path.
                    if !chokes::drain_first_init_of(rec, image, vk_image)? {
                        bail!(
                            "{owner} image {vk_image:?} declared {n:?} before any tracked producer wrote it: \
                             bind it through use_image for its first-use initialisation"
                        );
                    }
                }
            }
            let barriers = chokes::apply_image_access(rec, image, vk_image, format, Some((mips, layers)), range, want, &lease)?;
            Ok(Declared::Recorded { barriers })
        }
        Resolved::Buffer { buffer, lease, .. } => {
            (rec.retain)(lease)?;
            let planned = {
                let mut all = BUFFERS.lock().unwrap_or_else(|e| e.into_inner());
                all.get_or_insert_with(HashMap::new)
                    .entry((image, vk::Handle::as_raw(buffer)))
                    .or_default()
                    .plan(want)
            };
            let Some(planned) = planned else { return Ok(Declared::Recorded { barriers: 0 }) };
            let barrier = planned.memory_barrier();
            unsafe {
                rec.device.cmd_pipeline_barrier2(
                    rec.command,
                    &vk::DependencyInfo::default().memory_barriers(std::slice::from_ref(&barrier)),
                );
            }
            Ok(Declared::Recorded { barriers: 1 })
        }
    }
}

/// Engine slices must be the image layers for a partial range (cube faces etc. are not mapped).
fn check_range(owner: &str, sub: SubRange, mips: u32, layers: u32) -> Result<SubRange> {
    if sub.end_mip() > mips || sub.end_layer() > layers {
        bail!("{owner}: declared range {sub:?} exceeds the native image ({mips} mips, {layers} layers)");
    }
    Ok(sub)
}

/// A buffer's tracker is dropped with its owner (raw-view root / keyed buffer retire).
pub fn forget_buffer(image: usize, buffer: vk::Buffer) {
    if let Some(all) = BUFFERS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        all.remove(&(image, vk::Handle::as_raw(buffer)));
    }
}

/// Bridge for a replaced title declaration entry: 0 = applied/ignored, 2 = named stop.
pub fn status(result: Result<Declared>) -> u32 {
    match result.context("resource-access declaration") {
        Ok(_) => 0,
        Err(error) => {
            eprintln!("SkylineVice declare stop: {error:#}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_frame::resource_access::{NativeAccess, decode_access_fields};

    fn record(id: u16) -> [u8; 0x48] {
        let mut r = [0u8; 0x48];
        r[0x10..0x12].copy_from_slice(&0x980u16.to_le_bytes());
        r[0x12..0x14].copy_from_slice(&id.to_le_bytes());
        r[0x3C..0x3E].copy_from_slice(&1u16.to_le_bytes());
        r[0x42] = 1;
        r
    }

    #[test]
    fn ra4_enable_flag_off_suppresses() {
        let _off = ra::DeclareScope::new(false);
        let r = record(5);
        let out = unsafe { declare_engine(0x1000, Sink::Log(1), 0, 0, r.as_ptr() as usize, u64::MAX, 0x83) }.unwrap();
        assert_eq!(out, Declared::Disabled);
        let op = AccessOp { lane: 0, key: 1, range: Range::Whole, access: Access::Native(NativeAccess::Sampled) };
        assert_eq!(declare(0x1000, Sink::Log(1), op).unwrap(), Declared::Disabled);
    }

    #[test]
    fn ra6_unknown_key_and_id_zero_are_ignored() {
        let image = 0x5_5500_0000usize;
        let zero = record(0);
        let named = record(9);
        assert_eq!(
            unsafe { declare_engine(image, Sink::Log(7), 0, 0, zero.as_ptr() as usize, u64::MAX, 0x85) }.unwrap(),
            Declared::Ignored(Ignore::IdZero)
        );
        assert_eq!(
            unsafe { declare_engine(image, Sink::Log(7), 0, 1, named.as_ptr() as usize, u64::MAX, 0x85) }.unwrap(),
            Declared::Ignored(Ignore::UnknownKey)
        );
        assert_eq!(
            unsafe { declare_engine(image, Sink::Log(7), 0, 0, 0, u64::MAX, 0x85) }.unwrap(),
            Declared::Ignored(Ignore::NullRecord)
        );
        // Unknown kinds stop by name even before resolution.
        assert!(unsafe { declare_engine(image, Sink::Log(7), 0, 0, named.as_ptr() as usize, u64::MAX, 0x84) }.is_err());
        let bad = AccessOp { lane: 0, key: 1, range: Range::Whole, access: Access::Engine(decode_access_fields(0x84, 0).unwrap()) };
        assert!(declare(image, Sink::Log(7), bad).is_err());
        assert_eq!(resolve(image, 0).map(|_| ()), None);
    }

    #[test]
    fn engine_kinds_lower_order_only() {
        let (access, _) = ra::decode_access(0x83, 0).unwrap();
        assert_eq!(want_of(Access::Engine(access)).unwrap(), Want::OrderOnly);
        assert_eq!(want_of(Access::Native(NativeAccess::ColorAttachment)).unwrap(), Want::State(NativeAccess::ColorAttachment.state()));
    }
}
