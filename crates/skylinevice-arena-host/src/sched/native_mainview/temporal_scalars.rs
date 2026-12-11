//! Recorder-private temporal scalar sources. Authority: docs/engine/temporal-scalars/source-evidence.
//! No shortened class-0 publication: the 52-byte camera row is private to this adapter.
//! P is the effective PRIMARY/gfx binding, never a recomputation at resolve time.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_effects::startup_effect_readiness::EffectReadiness;
use sv_frame::FrameGeneration;
use sv_prim::bind_tables::table::TransientConst;
use sv_prim::bind_tables::{BindTables, Bound, FrameRing, SlotClass};
use sv_prim::startup_reader_chokes::{Lease, Recording};

use super::camera::{CameraSnapshot, P_BYTES, P_KEY};

pub const ROW_KEY: u32 = 0x314B_8C17;
pub const ROW_BYTES: usize = 0x34;
pub const ROW_DESCRIPTOR_BYTES: usize = 0x40;

/// The two byte selectors are retained separately; their sum is NOT a history/exposure index.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RowSelector {
    pub thread: u8,
    pub lane: u8,
}
impl RowSelector {
    pub fn row(self) -> u16 {
        u16::from(self.thread) + u16::from(self.lane)
    }
}

/// Actual native recording context, not a guest renderer-context address. MainView uses its
/// live guest TLS identity to distinguish worker services; no fs[-28] mirror is instantiated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecordingScope {
    pub context: usize,
    pub view: usize,
    pub recording: FrameGeneration,
    pub segment: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MountIdentity {
    pub mount_generation: u64,
    pub readiness_publication: u64,
    pub device_epoch: u64,
    pub device: vk::Device,
}

/// Acquired from ONE current full FXDB publication. Both semantic ids and the selected
/// readiness belong to that same owner. Numeric generations come from the integrating mount
/// and logical-device owner, not inferred addresses or a process-wide OnceLock.
#[derive(Clone)]
pub struct MountedScalars {
    identity: MountIdentity,
    row_id: u16,
    p_id: u16,
    source: MountSource,
}
#[derive(Clone)]
enum MountSource {
    Live {
        full: Arc<crate::sched::effect_services::FullEffectCatalog>,
        ready: Arc<EffectReadiness>,
        effect: String,
    },
    #[cfg(test)]
    Test(Arc<std::sync::atomic::AtomicBool>),
}
impl MountedScalars {
    /// # Safety
    /// `identity` is the current mount publication and FINAL owning logical-device epoch.
    /// The caller serializes mount/device transitions and uses only that device's FrameRing.
    /// Keep that serialization across acquisition, activation, validation and record; epochs
    /// must never be reused after device replacement (even if VkDevice handles are recycled).
    pub unsafe fn acquire_live(effect: &str, identity: MountIdentity) -> Result<Self> {
        ensure!(
            matches!(effect, "TAA2" | "TAA2U"),
            "temporal scalar mount: unexpected selected effect"
        );
        ensure!(
            identity.mount_generation != 0
                && identity.readiness_publication != 0
                && identity.device_epoch != 0
                && identity.device != vk::Device::null(),
            "MissingPublication: temporal scalar mount/device identity"
        );
        let full = crate::sched::effect_services::full_effects()?;
        let ready = full.prepare_effect(effect)?;
        let id = |class, key| -> Result<u16> {
            Ok(full
                .semantics
                .lookup(class, key)
                .with_context(|| {
                    format!("MissingPublication: temporal scalar semantic {class}/{key:08X}")
                })?
                .value())
        };
        let row_id = id(0, ROW_KEY)?;
        let p_id = id(3, P_KEY)?;
        ensure!(
            row_id != 0
                && p_id != 0
                && usize::from(row_id >> 2) < SlotClass::C0.slots()
                && usize::from(p_id >> 2) < SlotClass::C3.slots(),
            "temporal scalar semantic slot out of range"
        );
        let out = Self {
            identity,
            row_id,
            p_id,
            source: MountSource::Live {
                full,
                ready,
                effect: effect.to_owned(),
            },
        };
        out.validate_current()?;
        Ok(out)
    }

    pub fn identity(&self) -> MountIdentity {
        self.identity
    }
    pub fn projection_id(&self) -> u16 {
        self.p_id
    }
    pub fn row_id(&self) -> u16 {
        self.row_id
    }

    pub fn validate_readiness(&self, selected: &Arc<EffectReadiness>) -> Result<()> {
        match &self.source {
            MountSource::Live { ready, .. } => ensure!(
                Arc::ptr_eq(ready, selected),
                "GenerationChanged: temporal scalar selected readiness"
            ),
            #[cfg(test)]
            MountSource::Test(_) => anyhow::bail!("test mount has no production readiness"),
        }
        self.validate_current()
    }

    pub fn validate_current(&self) -> Result<()> {
        match &self.source {
            MountSource::Live {
                full,
                ready,
                effect,
            } => {
                let current = crate::sched::effect_services::full_effects()?;
                ensure!(
                    Arc::ptr_eq(full, &current),
                    "WithdrawnPublication: temporal scalar FXDB mount"
                );
                ensure!(
                    Arc::ptr_eq(ready, &current.prepare_effect(effect)?),
                    "GenerationChanged: temporal scalar readiness"
                );
                ensure!(
                    current.semantics.lookup(0, ROW_KEY).map(|id| id.value()) == Some(self.row_id)
                        && current.semantics.lookup(3, P_KEY).map(|id| id.value())
                            == Some(self.p_id),
                    "GenerationChanged: temporal scalar semantic registration"
                );
                crate::vk_device::with_startup_device(|_, _, device| {
                    ensure!(
                        device.handle() == self.identity.device,
                        "GenerationChanged: temporal scalar logical device"
                    );
                    Ok(())
                })?;
            }
            #[cfg(test)]
            MountSource::Test(live) => ensure!(
                live.load(std::sync::atomic::Ordering::Acquire),
                "WithdrawnPublication: temporal scalar test mount"
            ),
        }
        Ok(())
    }

    fn same(&self, other: &Self) -> bool {
        self.identity == other.identity
            && self.row_id == other.row_id
            && self.p_id == other.p_id
            && match (&self.source, &other.source) {
                (
                    MountSource::Live {
                        full: a, ready: ar, ..
                    },
                    MountSource::Live {
                        full: b, ready: br, ..
                    },
                ) => Arc::ptr_eq(a, b) && Arc::ptr_eq(ar, br),
                #[cfg(test)]
                (MountSource::Test(a), MountSource::Test(b)) => Arc::ptr_eq(a, b),
                #[cfg(test)]
                _ => false,
            }
    }
    fn leases(&self) -> Vec<Lease> {
        match &self.source {
            MountSource::Live { full, ready, .. } => vec![full.clone(), ready.clone()],
            #[cfg(test)]
            MountSource::Test(live) => vec![live.clone()],
        }
    }
}

/// Captured ONCE at the actual activation, before any selector can change.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Activation {
    pub image: usize,
    pub context: usize,
    pub view: usize,
    pub camera: usize,
    pub selector: RowSelector,
    pub recording: Option<FrameGeneration>,
    pub requested: bool,
    pub callback_present: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceEvent {
    pub serial: u64,
    pub activation: Activation,
}
#[derive(Clone)]
struct RowSource {
    event: SourceEvent,
    mount: Option<MountedScalars>,
    bytes: [u8; ROW_BYTES],
}
type RowStore = BTreeMap<(usize, u16), RowSource>;
static ROW_SOURCES: LazyLock<Arc<Mutex<RowStore>>> =
    LazyLock::new(|| Arc::new(Mutex::new(BTreeMap::new())));
static SOURCE_SERIAL: AtomicU64 = AtomicU64::new(0);
#[derive(Clone)]
struct ProjectionSource {
    event: SourceEvent,
    mount: MountedScalars,
    constant: Arc<TransientConst>,
}
#[derive(Clone)]
struct Scope {
    mount: MountedScalars,
    recording: Option<RecordingScope>,
}

/// Owned alongside CameraPublisher. Persistent sources survive begin_frame and failed
/// recordings; new publications use fresh slices. Never roll back previously accepted work.
pub struct TemporalScalars {
    serial: u64,
    scope: Option<Scope>,
    image: Option<usize>,
    /// Original CPU rows are shared across recording contexts, keyed by title image + row.
    rows: Arc<Mutex<RowStore>>,
    /// Uploads are per native ring owner: never reuse another ring's unflushed host write.
    uploads: BTreeMap<(usize, u16), (SourceEvent, Arc<TransientConst>)>,
    projection: Option<ProjectionSource>,
}
impl Default for TemporalScalars {
    fn default() -> Self {
        #[cfg(not(test))]
        let rows = ROW_SOURCES.clone();
        #[cfg(test)]
        let rows = Arc::new(Mutex::new(BTreeMap::new()));
        Self {
            serial: 0,
            scope: None,
            image: None,
            rows,
            uploads: BTreeMap::new(),
            projection: None,
        }
    }
}
impl TemporalScalars {
    pub(super) fn needs_projection_publication(&self) -> bool {
        self.scope.is_some() && self.projection.is_none()
    }

    /// Parent installs only its actual mounted/device snapshot. MainView supplies the actual
    /// worker/view/recording at activation; consumers supply their own real segment ordinal.
    /// Returns true if the publisher must drop its P dedup filter before the next activation.
    pub(super) fn configure_mount(&mut self, mount: MountedScalars) -> Result<bool> {
        mount.validate_current()?;
        let changed = self.scope.as_ref().is_none_or(|s| !s.mount.same(&mount));
        if changed {
            self.uploads.clear();
            self.projection = None;
        }
        let recording = if changed {
            None
        } else {
            self.scope.as_ref().and_then(|s| s.recording)
        };
        self.scope = Some(Scope { mount, recording });
        Ok(changed || self.projection.is_none())
    }

    /// Current native activation destination with the consumer's independently proved segment.
    pub fn recording_scope(
        &self,
        recording: FrameGeneration,
        segment: u64,
    ) -> Result<RecordingScope> {
        let mut scope = self
            .scope
            .as_ref()
            .and_then(|s| s.recording)
            .context("MissingPublication: native scalar activation recording")?;
        ensure!(
            scope.recording == recording,
            "GenerationChanged: scalar consumer recording"
        );
        scope.segment = segment;
        Ok(scope)
    }

    #[cfg(test)]
    fn begin_scope(&mut self, mount: MountedScalars, recording: RecordingScope) -> Result<()> {
        self.configure_mount(mount)?;
        self.scope.as_mut().unwrap().recording = Some(recording);
        Ok(())
    }

    /// Failed expected GPU publication withdraws future admission; old acquired leases survive.
    pub fn projection_failed(&mut self) {
        self.projection = None;
    }
    pub fn withdraw(&mut self) {
        self.scope = None;
        self.uploads.clear();
        self.projection = None;
    }

    /// Title reload/shutdown withdraws the original shared CPU row publications. Already
    /// acquired constant pairs and recorder-owned leases are not released by this operation.
    pub fn withdraw_image(&mut self, image: usize) -> Result<()> {
        self.rows
            .lock()
            .map_err(|_| anyhow::anyhow!("camera source row lock poisoned"))?
            .retain(|(namespace, _), _| *namespace != image);
        if self.image == Some(image) {
            self.withdraw();
            self.image = None;
        }
        Ok(())
    }

    /// Native activation hook. Row CPU updates are independent of P publication/recording.
    /// `p_published` means the actual CameraPublisher changed its primary P slot, not merely
    /// that activation ran or dirty bits were consumed. On false retain the previous P event.
    /// # Safety
    /// Snapshot, selectors, callback gate and CPU identities are captured coherently at the
    /// actual native activation. If p_published, the effective P was just fully written by
    /// CameraPublisher::publish_tp from THIS snapshot on this scope's device/ring.
    pub unsafe fn observe_activation(
        &mut self,
        activation: Activation,
        camera: &CameraSnapshot,
        tables: &BindTables,
        p_id: u16,
        p_published: bool,
    ) -> Result<SourceEvent> {
        self.serial = SOURCE_SERIAL
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |s| s.checked_add(1))
            .map_err(|_| anyhow::anyhow!("temporal scalar source serial exhausted"))?
            + 1;
        if self.image.replace(activation.image) != Some(activation.image) {
            self.projection = None;
        }
        let event = SourceEvent {
            serial: self.serial,
            activation,
        };
        let mount = if let Some(scope) = &mut self.scope {
            scope.mount.validate_current()?;
            scope.recording = activation.recording.map(|recording| RecordingScope {
                context: activation.context,
                view: activation.view,
                recording,
                segment: 0,
            });
            Some(scope.mount.clone())
        } else {
            None
        };
        if activation.camera != 0 && activation.requested && activation.callback_present {
            self.rows
                .lock()
                .map_err(|_| anyhow::anyhow!("camera source row lock poisoned"))?
                .insert(
                    (activation.image, activation.selector.row()),
                    RowSource {
                        event,
                        mount: mount.clone(),
                        bytes: row_prefix(camera),
                    },
                );
        }
        // The alternate helper can bind this same semantic. An old ordinary native slot
        // alone cannot prove its contents would remain effective on that unowned producer.
        // Keep outstanding leases, but refuse NEW use until an owned ordinary publication.
        if activation.requested && activation.recording.is_some() && camera.bytes[0x716] != 1 {
            self.projection = None;
        }
        if p_published {
            // SAFETY: this method's caller proves the same actual P publication.
            unsafe { self.observe_projection(event, camera, tables, p_id) }?;
        }
        Ok(event)
    }

    /// Complete a successful P publication after the independent CPU row event. If upload or
    /// binding fails the caller does NOT call this: the CPU row and old accepted P survive.
    /// # Safety
    /// The effective primary P was fully published by CameraPublisher::publish_tp from the
    /// snapshot and exact event passed here, on this scope's device/ring.
    pub unsafe fn observe_projection(
        &mut self,
        event: SourceEvent,
        camera: &CameraSnapshot,
        tables: &BindTables,
        p_id: u16,
    ) -> Result<()> {
        ensure!(
            event.serial == self.serial,
            "GenerationChanged: projection activation event"
        );
        let mount = self.scope.as_ref().map(|s| s.mount.clone());
        if let Some(current) = &mount {
            current.validate_current()?;
        }
        // An unscoped publication cannot later be laundered into a mounted source event.
        self.projection = None;
        if let Some(mount) = mount {
            ensure!(
                p_id == mount.p_id && camera.bytes[0x716] == 1,
                "GenerationChanged: ordinary projection producer gate/semantic"
            );
            let p = effective_projection(tables, p_id)?;
            validate_constant(&p, P_BYTES, P_BYTES)?;
            self.projection = Some(ProjectionSource {
                event,
                mount,
                constant: p,
            });
        }
        Ok(())
    }

    fn validate_pair(&self, pair: &TemporalScalarPair) -> Result<()> {
        let scope = self
            .scope
            .as_ref()
            .context("WithdrawnPublication: scalar owner")?;
        ensure!(
            scope.mount.same(&pair.mount)
                && scope
                    .recording
                    .is_some_and(|s| same_recording(s, pair.scope)),
            "GenerationChanged: scalar owner scope"
        );
        let rows = self
            .rows
            .lock()
            .map_err(|_| anyhow::anyhow!("camera source row lock poisoned"))?;
        let key = (pair.row_event.activation.image, pair.selector.row());
        let row = rows.get(&key).context("WithdrawnPublication: scalar row")?;
        let projection = self
            .projection
            .as_ref()
            .context("WithdrawnPublication: scalar projection")?;
        ensure!(
            row.event == pair.row_event
                && projection.event == pair.projection_event
                && self.uploads.get(&key).is_some_and(
                    |(event, r)| *event == row.event && Arc::ptr_eq(r, &pair.camera_row)
                )
                && Arc::ptr_eq(&projection.constant, &pair.projection),
            "GenerationChanged: scalar source publication replaced"
        );
        Ok(())
    }

    /// Acquire the explicit two-source pair on the primary logical binding route. Both mounts
    /// are rechecked, P must STILL be the very same effective binding. Independent producer
    /// gates intentionally allow different source camera identities and event serials.
    /// Use only the FrameRing owned by current.identity.device/device_epoch (the same owner
    /// as activation). Flush that ring's non-coherent ranges AFTER this call, BEFORE submit.
    /// The frame/segment owner retains the slices and mount through GPU completion; this API
    /// neither submits work nor retires or aborts any segment.
    pub fn acquire(
        &mut self,
        current: &MountedScalars,
        use_scope: RecordingScope,
        selector: RowSelector,
        tables: &BindTables,
        ring: &mut FrameRing,
    ) -> Result<TemporalScalarPair> {
        current.validate_current()?;
        let scope = self
            .scope
            .as_ref()
            .context("MissingPublication: scalar activation scope")?;
        ensure!(
            scope.mount.same(current)
                && scope
                    .recording
                    .is_some_and(|s| same_recording(s, use_scope)),
            "GenerationChanged: scalar mount/device/recording segment"
        );
        let image = self
            .image
            .context("MissingPublication: scalar title image")?;
        let key = (image, selector.row());
        let rows = self
            .rows
            .lock()
            .map_err(|_| anyhow::anyhow!("camera source row lock poisoned"))?;
        let row = rows
            .get(&key)
            .context("MissingPublication: selected native camera row")?;
        ensure!(
            row.mount.as_ref().is_some_and(|m| m.same(current)),
            "GenerationChanged: camera row mount publication"
        );

        let projection = self
            .projection
            .as_ref()
            .context("MissingPublication: effective native P source event")?;
        ensure!(
            projection.mount.same(current),
            "GenerationChanged: projection mount"
        );
        let effective = effective_projection(tables, current.p_id)?;
        ensure!(
            Arc::ptr_eq(&effective, &projection.constant),
            "GenerationChanged: prior primary projection binding overwritten"
        );
        validate_constant(&effective, P_BYTES, P_BYTES)?;
        let row_constant = if let Some((_, upload)) = self
            .uploads
            .get(&key)
            .filter(|(event, _)| *event == row.event)
        {
            upload.clone()
        } else {
            // 12 bytes explicit alignment padding, NOT initialized title row tail.
            // Keep a later publication outside every earlier non-coherent atom as well as
            // descriptor alignment. Padding is explicitly initialized, never claimed as game data.
            let atom = ring.limits().non_coherent_atom_size.max(1);
            let range = (ROW_DESCRIPTOR_BYTES as u64).div_ceil(atom) * atom;
            let slice = ring.alloc(range, atom)?;
            // SAFETY: a fresh exclusive slice of the existing owning FrameRing.
            unsafe {
                std::ptr::copy_nonoverlapping(row.bytes.as_ptr(), slice.cpu_ptr(), ROW_BYTES);
                std::ptr::write_bytes(
                    slice.cpu_ptr().add(ROW_BYTES),
                    0,
                    range as usize - ROW_BYTES,
                );
            }
            let generation = slice.generation;
            let out = Arc::new(TransientConst {
                slice: sv_prim::bind_tables::table::TransientSlice::Ring(slice),
                vec4: 4,
                bytes: ROW_BYTES as u32,
                generation,
                view: None,
            });
            self.uploads.insert(key, (row.event, out.clone()));
            out
        };
        validate_constant(&row_constant, ROW_BYTES, ROW_DESCRIPTOR_BYTES)?;
        Ok(TemporalScalarPair {
            camera_row: row_constant,
            projection: effective,
            row_event: row.event,
            projection_event: projection.event,
            selector,
            mount: current.clone(),
            scope: use_scope,
        })
    }
}

fn same_recording(a: RecordingScope, b: RecordingScope) -> bool {
    (a.context, a.view, a.recording) == (b.context, b.view, b.recording)
}

fn effective_projection(tables: &BindTables, id: u16) -> Result<Arc<TransientConst>> {
    ensure!(
        id != 0 && usize::from(id >> 2) < SlotClass::C3.slots(),
        "projection semantic slot out of range"
    );
    match tables.gfx.get(SlotClass::C3, usize::from(id >> 2)) {
        Some(Bound::Transient(p)) => Ok(p.clone()),
        _ => anyhow::bail!("MissingPublication: primary P is not a native transient lease"),
    }
}
fn validate_constant(c: &TransientConst, initialized: usize, descriptor: usize) -> Result<()> {
    // Temporal scalars are ring publications (TransientSlice::Ring since c679c719); a
    // recording-owned slice has no ring generation to match and is refused here.
    let Some(ring) = c.slice.ring() else {
        anyhow::bail!("UninitializedRead: temporal scalar is not a ring-backed publication");
    };
    ensure!(
        c.bytes as usize >= initialized
            && ring.range >= descriptor as u64
            && c.generation != 0
            && c.generation == ring.generation
            && ring.buffer != vk::Buffer::null()
            && c.view.is_none(),
        "UninitializedRead: temporal scalar initialized/descriptor extent or generation"
    );
    Ok(())
}

/// Sealed explicit pair. Parent converts these TWO leases to its private typed BufferRef pair.
/// No path/offset wildcard; row is USER2+0 only, projection is USER2[290] with P base0.
#[derive(Clone)]
pub struct TemporalScalarPair {
    camera_row: Arc<TransientConst>,
    projection: Arc<TransientConst>,
    row_event: SourceEvent,
    projection_event: SourceEvent,
    selector: RowSelector,
    mount: MountedScalars,
    scope: RecordingScope,
}
impl TemporalScalarPair {
    pub fn row_event(&self) -> SourceEvent {
        self.row_event
    }
    pub fn projection_event(&self) -> SourceEvent {
        self.projection_event
    }
    pub fn selector(&self) -> RowSelector {
        self.selector
    }
    pub fn camera_row(&self) -> &Arc<TransientConst> {
        &self.camera_row
    }
    pub fn projection(&self) -> &Arc<TransientConst> {
        &self.projection
    }
    pub fn mount_identity(&self) -> MountIdentity {
        self.mount.identity
    }
    pub fn scope(&self) -> RecordingScope {
        self.scope
    }
    pub fn row_initialized(&self) -> Range<u64> {
        0..ROW_BYTES as u64
    }
    pub fn projection_initialized(&self) -> Range<u64> {
        0..P_BYTES as u64
    }
    /// Revalidate immediately before dispatch; previously acquired pairs remain leased after
    /// withdrawal but cannot authorize NEW dispatches on a changed mount/binding/segment.
    pub fn validate(
        &self,
        owner: &TemporalScalars,
        current: &MountedScalars,
        scope: RecordingScope,
        tables: &BindTables,
    ) -> Result<()> {
        owner.validate_pair(self)?;
        current.validate_current()?;
        ensure!(
            self.mount.same(current) && self.scope == scope,
            "GenerationChanged: temporal scalar acquired pair scope"
        );
        ensure!(
            Arc::ptr_eq(
                &self.projection,
                &effective_projection(tables, current.p_id)?
            ),
            "GenerationChanged: acquired primary P binding overwritten"
        );
        validate_constant(&self.camera_row, ROW_BYTES, ROW_DESCRIPTOR_BYTES)?;
        validate_constant(&self.projection, P_BYTES, P_BYTES)
    }
    /// Retain BEFORE recording any dispatch. A retain error leaves all already accepted
    /// recorder leases intact. No abort, frame-retire or rollback API is called here.
    pub fn retain(
        &self,
        owner: &TemporalScalars,
        current: &MountedScalars,
        scope: RecordingScope,
        tables: &BindTables,
        rec: &mut Recording<'_>,
    ) -> Result<()> {
        self.validate(owner, current, scope, tables)?;
        ensure!(
            rec.key == Some(scope.recording) && rec.device.handle() == current.identity.device,
            "GenerationChanged: temporal scalar actual recorder"
        );
        (rec.retain)(self.camera_row.clone())?;
        (rec.retain)(self.projection.clone())?;
        for lease in self.mount.leases() {
            (rec.retain)(lease)?;
        }
        Ok(())
    }
}

/// Exact 00136BFA..00136E6E / 00137A60 recipe. Separate x MUL/HADD/SUB; y/z FMA.
/// Rust's ordinary f32 operations do not contract into FMA. Only mul_add requests FMA.
pub fn row_prefix(camera: &CameraSnapshot) -> [u8; ROW_BYTES] {
    let f = |o: usize| f32::from_le_bytes(camera.bytes[o..o + 4].try_into().expect("camera field"));
    let n = f(0x6d0);
    let far = f(0x6d4);
    let (sx, sy, first) = if camera.bytes[0x714] == 1 {
        let q = far / (far - n);
        let sx = f(0x6f0);
        let sy = f(0x6f4);
        let neg_n = f32::from_bits(n.to_bits() ^ 0x8000_0000);
        let neg_q = f32::from_bits(q.to_bits() ^ 0x8000_0000);
        (sx, sy, [sx, sy, neg_n * q, neg_q])
    } else {
        let sx = (f(0x554) - f(0x550)) * 0.5;
        let sy = (f(0x558) - f(0x55c)) * 0.5;
        (sx, sy, [sx, sy, n, far - n])
    };
    let u = (f(0x708) + f(0x6f8)) * sx;
    let v = (f(0x70c) + f(0x6fc)) * sy;
    let x = ((u * f(0xc0)) + (v * f(0xd0))) - f(0xe0);
    let y = v.mul_add(f(0xd4), u * f(0xc4)) - f(0xe4);
    let z = v.mul_add(f(0xd8), u * f(0xc8)) - f(0xe8);
    let words = [
        first[0],
        first[1],
        first[2],
        first[3],
        f(0xc0) * sx,
        f(0xd0) * sy,
        x,
        f(0xc4) * sx,
        f(0xd4) * sy,
        y,
        f(0xc8) * sx,
        f(0xd8) * sy,
        z,
    ];
    let mut out = [0; ROW_BYTES];
    for (dst, word) in out.chunks_exact_mut(4).zip(words) {
        dst.copy_from_slice(&word.to_le_bytes());
    }
    out
}

#[cfg(test)]
#[path = "temporal_scalars_tests.rs"]
mod tests;
