//! Producer-side collection for the native RT scene (docs/engine/vulkan-rt/design.md
//! sections 3, 4.1 and 4.4). Pure data: no guest reads and no Vulkan calls, so every rule here
//! is unit-testable.
//!
//! - [`OwnedGeometry`]: one producer geometry, already decoded to `f32x3` positions and `u32`
//!   triangles (design D5), owned so it can outlive the engine call that supplied it.
//! - [`SceneCollector`]: the per-frame geometry and instance lists handed to
//!   `Registry::record`, the per-address generation counters that keep a reused engine address
//!   from being mistaken for the old mesh, and the skip counters.
//! - [`RtLaneTable`]: native lane state keyed `(scene record, lane index)`. The engine's lane
//!   slot `[lane + 0x28]` stays null (console slot); this table is its native counterpart.
//! - [`FrameLedger`]: which recorded frame is waiting to learn whether it was submitted, and
//!   which committed frames are waiting for their submission receipt.

use crate::startup_rt_scene::{Geometry, GeometryKey, Mutability, SceneInstance};
use anyhow::{Result, ensure};
use ash::vk;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;

/// One decoded producer geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnedGeometry {
    pub key: GeometryKey,
    pub revision: u64,
    pub positions: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub mutability: Mutability,
    pub opaque: bool,
    pub material: u32,
}

impl OwnedGeometry {
    /// A static, non-opaque geometry (the default for runtime geometry until a consumer pass
    /// proves opacity, design 3.2).
    pub fn new_static(key: GeometryKey, positions: Vec<[f32; 3]>, triangles: Vec<[u32; 3]>) -> Self {
        Self { key, revision: 1, positions, triangles, mutability: Mutability::Static, opaque: false, material: 0 }
    }

    fn borrowed(&self) -> Geometry<'_> {
        Geometry {
            key: self.key,
            revision: self.revision,
            positions: &self.positions,
            triangles: &self.triangles,
            mutability: self.mutability,
            opaque: self.opaque,
            material: self.material,
            baked: None,
        }
    }
}

/// CPU-side identity of one TLAS instance, at the index of its `InstanceCustomIndex`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RtInstanceRecord {
    /// Engine object pointer the instance came from.
    pub object: u64,
    pub engine_id: u32,
    /// Engine instance flags as read; bits without a Vulkan meaning are kept here.
    pub engine_flags: u32,
    pub lod: u8,
}

/// Why a producer item did not become a BLAS or an instance this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Skip {
    /// Geometry whose only source is a baked `PSR_BVHL` blob (no decoder yet).
    BakedOnly,
    /// Skinned / deformed geometry (needs the shared native skinning output).
    Deformed,
    /// A producer row the adapter could not decode (logged by the adapter).
    Undecoded,
}

/// What `SceneCollector::finish` hands to `Registry::record`.
pub struct Collected<'a> {
    pub geometries: Vec<Geometry<'a>>,
    pub instances: &'a [SceneInstance],
    pub records: &'a [RtInstanceRecord],
}

/// Per-frame scene lists plus the state that survives frames (generation counters, skip counts).
#[derive(Default)]
pub struct SceneCollector {
    generations: HashMap<u64, u64>,
    geometries: Vec<Arc<OwnedGeometry>>,
    by_key: HashMap<GeometryKey, usize>,
    instances: Vec<SceneInstance>,
    records: Vec<RtInstanceRecord>,
    skipped: BTreeMap<Skip, u64>,
    frame_skipped: BTreeMap<Skip, u32>,
}

impl SceneCollector {
    /// The geometry key for an engine object address at its current generation.
    pub fn key_for(&self, object: u64) -> GeometryKey {
        GeometryKey { object, generation: self.generations.get(&object).copied().unwrap_or(1) }
    }

    /// The engine released the object at this address. Returns the key to evict from the
    /// registry; the next geometry at the same address gets a new generation.
    pub fn release(&mut self, object: u64) -> GeometryKey {
        let old = self.key_for(object);
        self.generations.insert(object, old.generation + 1);
        old
    }

    /// Starts a frame: nothing is carried over from the previous instance or geometry list.
    pub fn begin(&mut self) {
        self.geometries.clear();
        self.by_key.clear();
        self.instances.clear();
        self.records.clear();
        self.frame_skipped.clear();
    }

    /// Adds a geometry referenced this frame. Pushing the same key again is a no-op (several
    /// instances share one BLAS); an empty geometry or a stale generation is refused.
    pub fn push_geometry(&mut self, geometry: Arc<OwnedGeometry>) -> Result<()> {
        ensure!(
            !geometry.positions.is_empty() && !geometry.triangles.is_empty(),
            "RT geometry {:#x} has no vertices or no triangles",
            geometry.key.object
        );
        ensure!(
            geometry.key == self.key_for(geometry.key.object),
            "RT geometry {:#x} generation {} is not the current generation {}",
            geometry.key.object,
            geometry.key.generation,
            self.key_for(geometry.key.object).generation
        );
        if !self.by_key.contains_key(&geometry.key) {
            self.by_key.insert(geometry.key, self.geometries.len());
            self.geometries.push(geometry);
        }
        Ok(())
    }

    /// Adds an instance of a geometry pushed this frame. `InstanceCustomIndex` is the instance's
    /// ordinal in this frame's list (unique per frame, 24 bits); the engine identity goes into
    /// the record table at the same ordinal. Returns the ordinal.
    pub fn push_instance(
        &mut self,
        geometry: GeometryKey,
        rows: [[f32; 4]; 3],
        mask: u8,
        flags: vk::GeometryInstanceFlagsKHR,
        material: u32,
        record: RtInstanceRecord,
    ) -> Result<u32> {
        ensure!(self.by_key.contains_key(&geometry), "RT instance of a geometry that was not pushed this frame");
        let id = u32::try_from(self.instances.len())?;
        ensure!(id < 1 << 24, "RT instance ordinal exceeds the 24-bit custom index");
        self.instances.push(SceneInstance { geometry, rows, id, mask, flags, material });
        self.records.push(record);
        Ok(id)
    }

    /// Instances pushed in the frame being collected.
    pub fn instance_count(&self) -> usize {
        self.instances.len()
    }

    pub fn count_skip(&mut self, why: Skip) {
        *self.skipped.entry(why).or_default() += 1;
        *self.frame_skipped.entry(why).or_default() += 1;
    }

    /// Items skipped for `why` in the frame being collected.
    pub fn frame_skipped(&self, why: Skip) -> u32 {
        self.frame_skipped.get(&why).copied().unwrap_or(0)
    }

    /// Items skipped for `why` since the collector was created.
    pub fn skipped(&self, why: Skip) -> u64 {
        self.skipped.get(&why).copied().unwrap_or(0)
    }

    pub fn finish(&self) -> Collected<'_> {
        Collected {
            geometries: self.geometries.iter().map(|g| g.borrowed()).collect(),
            instances: &self.instances,
            records: &self.records,
        }
    }
}

/// Engine instance flag bits as the Scarlett build maps them (design 3.3). The PS5 bit layout
/// is not decoded yet (prerequisite B1), so this takes the four decisions, not a raw word.
/// Force-opaque wins over force-no-opaque; cull-disable wins over front-counterclockwise.
pub fn instance_flags(
    force_opaque: bool,
    force_no_opaque: bool,
    cull_disable: bool,
    front_counterclockwise: bool,
) -> vk::GeometryInstanceFlagsKHR {
    use vk::GeometryInstanceFlagsKHR as F;
    let mut flags = F::empty();
    if force_opaque {
        flags |= F::FORCE_OPAQUE;
    } else if force_no_opaque {
        flags |= F::FORCE_NO_OPAQUE;
    }
    if cull_disable {
        flags |= F::TRIANGLE_FACING_CULL_DISABLE;
    } else if front_counterclockwise {
        flags |= F::TRIANGLE_FRONT_COUNTERCLOCKWISE;
    }
    flags
}

/// Engine object-to-world matrix (four columns of four floats, as the engine stores it) to the
/// row-major 3x4 `VkTransformMatrixKHR`.
pub fn rows_from_columns(columns: [[f32; 4]; 4]) -> [[f32; 4]; 3] {
    let mut rows = [[0.0; 4]; 3];
    for (r, row) in rows.iter_mut().enumerate() {
        for (c, value) in row.iter_mut().enumerate() {
            *value = columns[c][r];
        }
    }
    rows
}

/// Native state of one engine scene lane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RtLaneState {
    /// Lane capacity `n` as the engine sized it.
    pub capacity: u32,
    /// Engine lane mode (two bits).
    pub mode: u8,
    /// Frame counter of the last frame that saw this lane.
    pub seen: u64,
}

/// Lane state keyed `(scene record address, lane index)`. The table does not interpret the lane
/// (design O2); it records what the engine sized so a later step can budget against it.
#[derive(Default)]
pub struct RtLaneTable {
    lanes: BTreeMap<(u64, u32), RtLaneState>,
}

impl RtLaneTable {
    /// Records a lane as seen in `frame`. Returns true when the lane is new or was resized.
    pub fn observe(&mut self, record: u64, lane: u32, capacity: u32, mode: u8, frame: u64) -> bool {
        let state = RtLaneState { capacity, mode, seen: frame };
        match self.lanes.insert((record, lane), state) {
            Some(old) => old.capacity != capacity || old.mode != mode,
            None => true,
        }
    }

    pub fn get(&self, record: u64, lane: u32) -> Option<RtLaneState> {
        self.lanes.get(&(record, lane)).copied()
    }

    /// Scene teardown: forget every lane of `record`.
    pub fn clear_record(&mut self, record: u64) {
        self.lanes.retain(|(owner, _), _| *owner != record);
    }

    pub fn len(&self) -> usize {
        self.lanes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lanes.is_empty()
    }
}

/// State of the submission a recorded frame went into, as the frame owner reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receipt {
    /// The recording is still open.
    Recording,
    /// Submitted, not finished.
    Pending,
    /// Submitted and executed.
    Retired,
    /// Discarded; its commands never ran as a frame.
    Aborted,
}

/// What [`FrameLedger::resolve`] decided.
#[derive(Debug, PartialEq, Eq)]
pub struct Resolution<P> {
    /// The previously recorded frame was submitted: commit it under this serial.
    pub commit: Option<(P, u64)>,
    /// Highest serial whose submission has executed since the last call.
    pub completed: Option<u64>,
    /// The previously recorded frame was discarded; nothing of it may be committed.
    pub abandoned: bool,
    /// The previously recorded frame's recording is still open: no second frame can be recorded.
    pub busy: bool,
}

/// Tracks recorded frames against the frame owner's receipts (`Completion::External`).
/// `K` is the receipt key, `P` the recorded frame.
pub struct FrameLedger<K, P> {
    serial: u64,
    recorded: Option<(K, P)>,
    submitted: VecDeque<(u64, K)>,
}

impl<K, P> Default for FrameLedger<K, P> {
    fn default() -> Self {
        Self { serial: 0, recorded: None, submitted: VecDeque::new() }
    }
}

impl<K: Copy, P> FrameLedger<K, P> {
    /// Keys whose receipt the next `resolve` needs.
    pub fn keys(&self) -> Vec<K> {
        self.recorded.iter().map(|(key, _)| *key).chain(self.submitted.iter().map(|(_, key)| *key)).collect()
    }

    /// The frame recorded last, while its submission is not known yet.
    pub fn recorded(&self) -> Option<&P> {
        self.recorded.as_ref().map(|(_, frame)| frame)
    }

    pub fn in_flight(&self) -> usize {
        self.submitted.len()
    }

    /// Applies the receipts. A recorded frame is committed only once its recording was
    /// submitted; a discarded one is dropped. Committed frames complete in submission order.
    pub fn resolve(&mut self, receipt: impl Fn(K) -> Receipt) -> Resolution<P> {
        let mut out = Resolution { commit: None, completed: None, abandoned: false, busy: false };
        if let Some((key, frame)) = self.recorded.take() {
            match receipt(key) {
                Receipt::Recording => {
                    out.busy = true;
                    self.recorded = Some((key, frame));
                }
                Receipt::Pending | Receipt::Retired => {
                    self.serial += 1;
                    self.submitted.push_back((self.serial, key));
                    out.commit = Some((frame, self.serial));
                }
                Receipt::Aborted => out.abandoned = true,
            }
        }
        while let Some(&(serial, key)) = self.submitted.front() {
            match receipt(key) {
                // Only an actual fence-complete receipt permits retirement.
                Receipt::Retired => {
                    out.completed = Some(serial);
                    self.submitted.pop_front();
                }
                Receipt::Recording | Receipt::Pending | Receipt::Aborted => break,
            }
        }
        out
    }

    /// Stores the frame recorded into the recording `key`.
    pub fn set_recorded(&mut self, key: K, frame: P) -> Result<()> {
        ensure!(self.recorded.is_none(), "an RT frame is already recorded and unresolved");
        self.recorded = Some((key, frame));
        Ok(())
    }

    /// Teardown: forget everything (the caller made the device idle or dropped the leases).
    pub fn clear(&mut self) {
        self.recorded = None;
        self.submitted.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri(object: u64, generation: u64) -> Arc<OwnedGeometry> {
        Arc::new(OwnedGeometry::new_static(
            GeometryKey { object, generation },
            vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]],
            vec![[0, 1, 2]],
        ))
    }

    const IDENTITY: [[f32; 4]; 3] = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];

    #[test]
    fn collector_dedupes_geometry_and_numbers_instances_per_frame() {
        let mut c = SceneCollector::default();
        c.begin();
        c.push_geometry(tri(0x10, 1)).unwrap();
        c.push_geometry(tri(0x10, 1)).unwrap();
        c.push_geometry(tri(0x20, 1)).unwrap();
        let none = vk::GeometryInstanceFlagsKHR::empty();
        let record = |object| RtInstanceRecord { object, ..Default::default() };
        assert_eq!(c.push_instance(c.key_for(0x10), IDENTITY, 0xFF, none, 0, record(0xA)).unwrap(), 0);
        assert_eq!(c.push_instance(c.key_for(0x20), IDENTITY, 0xFF, none, 7, record(0xB)).unwrap(), 1);
        assert!(c.push_instance(c.key_for(0x30), IDENTITY, 0xFF, none, 0, record(0xC)).is_err(), "geometry not pushed");
        let collected = c.finish();
        assert_eq!(collected.geometries.len(), 2);
        assert_eq!(collected.instances.iter().map(|i| i.id).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(collected.records[1].object, 0xB);
        assert_eq!(collected.geometries[0].mutability, Mutability::Static);
        assert!(!collected.geometries[0].opaque, "runtime geometry is non-opaque by default");
        // Nothing is carried into the next frame.
        c.begin();
        let collected = c.finish();
        assert!(collected.geometries.is_empty() && collected.instances.is_empty() && collected.records.is_empty());
    }

    #[test]
    fn released_address_gets_a_new_generation() {
        let mut c = SceneCollector::default();
        c.begin();
        c.push_geometry(tri(0x10, 1)).unwrap();
        let evict = c.release(0x10);
        assert_eq!(evict, GeometryKey { object: 0x10, generation: 1 });
        assert_eq!(c.key_for(0x10).generation, 2);
        c.begin();
        assert!(c.push_geometry(tri(0x10, 1)).is_err(), "the old mesh's generation is refused");
        c.push_geometry(tri(0x10, 2)).unwrap();
        assert!(
            c.push_geometry(Arc::new(OwnedGeometry::new_static(c.key_for(0x40), vec![], vec![]))).is_err(),
            "empty geometry"
        );
    }

    #[test]
    fn skips_are_counted_per_frame_and_in_total() {
        let mut c = SceneCollector::default();
        c.begin();
        c.count_skip(Skip::BakedOnly);
        c.count_skip(Skip::Deformed);
        c.count_skip(Skip::Deformed);
        assert_eq!((c.frame_skipped(Skip::Deformed), c.skipped(Skip::Deformed)), (2, 2));
        c.begin();
        c.count_skip(Skip::Deformed);
        assert_eq!((c.frame_skipped(Skip::Deformed), c.skipped(Skip::Deformed)), (1, 3));
        assert_eq!((c.frame_skipped(Skip::BakedOnly), c.skipped(Skip::BakedOnly)), (0, 1));
    }

    #[test]
    fn instance_flag_precedence_and_matrix_transpose() {
        use vk::GeometryInstanceFlagsKHR as F;
        assert_eq!(instance_flags(true, true, false, false), F::FORCE_OPAQUE);
        assert_eq!(instance_flags(false, true, false, false), F::FORCE_NO_OPAQUE);
        assert_eq!(instance_flags(false, false, true, true), F::TRIANGLE_FACING_CULL_DISABLE);
        assert_eq!(instance_flags(false, false, false, true), F::TRIANGLE_FRONT_COUNTERCLOCKWISE);
        // Opaque and no-opaque are never set together (the registry rejects that pair).
        for bits in 0..16u8 {
            let f = instance_flags(bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0);
            assert!(!f.contains(F::FORCE_OPAQUE | F::FORCE_NO_OPAQUE));
        }
        // Columns: x axis, y axis, z axis, translation.
        let columns = [[1., 2., 3., 0.], [4., 5., 6., 0.], [7., 8., 9., 0.], [10., 11., 12., 1.]];
        assert_eq!(rows_from_columns(columns), [[1., 4., 7., 10.], [2., 5., 8., 11.], [3., 6., 9., 12.]]);
    }

    #[test]
    fn lane_table_reports_new_and_resized_lanes() {
        let mut lanes = RtLaneTable::default();
        assert!(lanes.observe(0x1000, 0, 3072, 0, 1));
        assert!(!lanes.observe(0x1000, 0, 3072, 0, 2));
        assert!(lanes.observe(0x1000, 0, 8000, 0, 3), "resized");
        assert!(lanes.observe(0x2000, 0, 3072, 1, 3));
        assert_eq!(lanes.get(0x1000, 0), Some(RtLaneState { capacity: 8000, mode: 0, seen: 3 }));
        lanes.clear_record(0x1000);
        assert_eq!((lanes.len(), lanes.get(0x1000, 0)), (1, None));
    }

    #[test]
    fn submitted_abort_is_not_retirement() {
        let mut ledger = FrameLedger::<u32, &'static str>::default();
        ledger.set_recorded(1, "geometry").unwrap();
        assert_eq!(ledger.resolve(|_| Receipt::Pending).commit, Some(("geometry", 1)));
        let answer = ledger.resolve(|_| Receipt::Aborted);
        assert!(answer.completed.is_none());
        assert_eq!(ledger.in_flight(), 1, "unknown submitted receipt released lifetime");
    }

    #[test]
    fn ledger_commits_only_submitted_frames_and_completes_in_order() {
        use std::cell::RefCell;
        use std::collections::HashMap;
        let receipts: RefCell<HashMap<u32, Receipt>> = RefCell::new(HashMap::new());
        let receipt = |key: u32| receipts.borrow()[&key];
        let mut ledger = FrameLedger::<u32, &'static str>::default();
        assert_eq!(ledger.resolve(receipt), Resolution { commit: None, completed: None, abandoned: false, busy: false });

        // Frame 1: still recording (a second RT job in the same recording) -> busy, kept.
        ledger.set_recorded(1, "one").unwrap();
        assert!(ledger.set_recorded(2, "two").is_err());
        receipts.borrow_mut().insert(1, Receipt::Recording);
        let r = ledger.resolve(receipt);
        assert!(r.busy && r.commit.is_none() && ledger.recorded() == Some(&"one"));

        // Submitted -> committed with serial 1, not yet complete.
        receipts.borrow_mut().insert(1, Receipt::Pending);
        let r = ledger.resolve(receipt);
        assert_eq!((r.commit, r.completed, ledger.in_flight()), (Some(("one", 1)), None, 1));

        // Frame 2 is discarded: never committed; frame 1 retires meanwhile.
        ledger.set_recorded(2, "two").unwrap();
        receipts.borrow_mut().insert(2, Receipt::Aborted);
        receipts.borrow_mut().insert(1, Receipt::Retired);
        let r = ledger.resolve(receipt);
        assert!(r.abandoned && r.commit.is_none());
        assert_eq!((r.completed, ledger.in_flight()), (Some(1), 0));

        // Frames 3 and 4 submitted; 4 cannot complete before 3.
        ledger.set_recorded(3, "three").unwrap();
        receipts.borrow_mut().insert(3, Receipt::Pending);
        assert_eq!(ledger.resolve(receipt).commit, Some(("three", 2)));
        ledger.set_recorded(4, "four").unwrap();
        receipts.borrow_mut().insert(4, Receipt::Retired);
        let r = ledger.resolve(receipt);
        assert_eq!((r.commit, r.completed, ledger.in_flight()), (Some(("four", 3)), None, 2));
        assert_eq!(ledger.keys(), [3, 4]);
        receipts.borrow_mut().insert(3, Receipt::Retired);
        assert_eq!(ledger.resolve(receipt).completed, Some(3));
        ledger.clear();
        assert!(ledger.keys().is_empty());
    }
}
