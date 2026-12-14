//! Stage 0-5136 side tables. Frame inputs are shared only inside this job.
//! The material constant is indexed by traversal position, never by effect.
use super::{
    TitleMemory, depth_first_root, depth_frame_rows::Snapshot, depth_storage,
    depth_techniques::Packet,
};
use crate::native_geometry::world_material::MaterialOp;
use crate::native_mainview::job::upload_depth_material_rows;
use crate::startup_reader_draws::{
    BufferSlice, DescriptorResource, DescriptorWrite, SlotKey, Table,
};
use crate::startup_sv_pixel_binding::binder::{BindPlan, Class, PassUserData, Source};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use sv_frame::{FrameGeneration, frame_graph::JobCtx};

pub(super) struct Capture {
    snapshot: Result<Snapshot>,
    first: Result<BufferSlice>,
}

impl Capture {
    pub(super) fn new(mem: &dyn TitleMemory) -> Self {
        Self {
            snapshot: Snapshot::capture(mem),
            first: depth_first_root::acquire(mem),
        }
    }
}

#[derive(Default)]
pub(super) struct Rows {
    shared: BTreeMap<u16, BufferSlice>,
    per_packet: BTreeMap<usize, BufferSlice>,
    pub(super) errors: Vec<String>,
}

pub(super) struct Spec {
    pub(super) key: SlotKey,
    pointer: u16,
    size: u64,
}

const fn a(slot: u16, stage: u8, dword: u16, pointer: u16, size: u64) -> Spec {
    Spec {
        key: SlotKey {
            stage,
            table: Table::A,
            slot,
            dword,
        },
        pointer,
        size,
    }
}

// Exact mounted side fields. Binding numbers come from the relocated plan.
pub(super) const SPECS: [Spec; 5] = [
    a(283, 1, 0, 4, 0x80),    // E688861E
    a(286, 1, 4, 4, 0x120),   // 314B8C17
    a(144, 0, 100, 2, 0x7FC), // 0048742C
    a(146, 0, 110, 2, 0x800), // 6E8725E4
    Spec {
        key: SlotKey {
            stage: 2,
            table: Table::F,
            slot: 162,
            dword: 1,
        },
        pointer: 6,
        size: 656,
    }, // 9DBD8609
];

impl Spec {
    fn matches(&self, user: &PassUserData, key: Option<SlotKey>, source: &Source) -> bool {
        let class = if self.key.table == Table::F {
            Class::Address8
        } else {
            Class::Buffer16
        };
        key == Some(self.key)
            && user.block_owner(self.pointer) == Some(self.key.stage)
            && source
                == &Source::Block {
                    dword: self.pointer,
                    field: self.key.dword,
                    class,
                }
    }
}

impl Rows {
    fn slice(&self, index: usize, spec: &Spec) -> Result<&BufferSlice> {
        let slice = match spec.key.table {
            Table::F => self
                .per_packet
                .get(&index)
                .with_context(|| format!("missing packet {index} constant"))?,
            Table::A => self
                .shared
                .get(&spec.key.slot)
                .context("missing shared row")?,
            _ => anyhow::bail!("unsupported depth table"),
        };
        ensure!(
            slice.range == spec.size,
            "expected {} bytes, found {}",
            spec.size,
            slice.range
        );
        Ok(slice)
    }

    pub(super) fn write(
        &self,
        index: usize,
        spec: &Spec,
        plan: &BindPlan,
        user: &PassUserData,
        limits: &vk::PhysicalDeviceLimits,
    ) -> Result<DescriptorWrite> {
        let mut candidates = plan
            .bindings
            .iter()
            .filter(|b| spec.matches(user, b.slot, &b.source));
        let b = candidates
            .next()
            .context("missing exact side field and pointer owner")?;
        ensure!(
            candidates.next().is_none()
                && b.stages == vk::ShaderStageFlags::MESH_EXT
                && b.ty == vk::DescriptorType::STORAGE_BUFFER,
            "ambiguous or incompatible side binding"
        );
        let slice = self.slice(index, spec)?;
        depth_storage::check(slice, limits)?;
        Ok(DescriptorWrite {
            set: 0,
            binding: b.binding,
            ty: b.ty,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::Buffer(slice.clone()),
        })
    }
}

// PC 710 reads USER[6]+8; the later +1E8 access still belongs to this
// same full material row. Reject ambiguous aliases rather than guessing.
pub(super) fn constant(ops: &[MaterialOp]) -> Result<[u8; 656]> {
    let mut constants = ops.iter().filter_map(|op| match op {
        MaterialOp::Constant { slot, bytes } if *slot >> 2 == 162 => Some((*slot, bytes)),
        _ => None,
    });
    let (id, bytes) = constants.next().context("missing F162 constant")?;
    ensure!(
        id == 0x28a && constants.next().is_none(),
        "ambiguous F162 constant or wrong id {id:#x}"
    );
    bytes
        .as_slice()
        .try_into()
        .with_context(|| format!("F162 has {} bytes, expected 656", bytes.len()))
}

pub(super) fn upload(
    ctx: &mut JobCtx<'_>,
    frame: Option<FrameGeneration>,
    capture: Option<Capture>,
    packets: &[Packet],
) -> Rows {
    let mut rows = Rows::default();
    let Some(frame) = frame else {
        rows.errors.push("missing projection frame".into());
        return rows;
    };
    if let Some(capture) = capture {
        match capture.first {
            Ok(slice) => {
                rows.shared.insert(146, slice);
            }
            Err(error) => rows.errors.push(format!("A146: {error:#}")),
        }
        match capture
            .snapshot
            .and_then(|snapshot| snapshot.upload(ctx, frame))
        {
            Ok(shared) => {
                for (id, slice) in shared {
                    if !matches!(id, 283 | 286 | 144) {
                        rows.errors.push(format!("unexpected shared row A{id}"));
                    } else if rows.shared.insert(id, slice).is_some() {
                        rows.shared.remove(&id);
                        rows.errors.push(format!("duplicate shared row A{id}"));
                    }
                }
            }
            Err(error) => rows.errors.push(format!("frame rows: {error:#}")),
        }
    } else {
        rows.errors.push("missing active camera rows".into());
    }
    let mut indices = Vec::new();
    let mut records = Vec::new();
    for (index, packet) in packets.iter().enumerate() {
        if !packet
            .mesh
            .as_ref()
            .is_some_and(|mesh| (mesh.vertex_stage.family, mesh.vertex_stage.ordinal) == (0, 5136))
        {
            continue;
        }
        match constant(&packet.plan.ops) {
            Ok(value) => {
                indices.push(index);
                records.push(value);
            }
            Err(error) => rows.errors.push(format!("packet {index} F162: {error:#}")),
        }
    }
    if !records.is_empty() {
        match upload_depth_material_rows::<656>(ctx, frame, &records) {
            Ok(slices) if slices.len() == indices.len() => {
                for (index, slice) in indices.into_iter().zip(slices) {
                    if slice.generation != 0 && slice.range == 656 {
                        rows.per_packet.insert(index, slice.buffer_slice());
                    } else {
                        rows.errors
                            .push(format!("packet {index} invalid F162 lease {slice:?}"));
                    }
                }
            }
            Ok(slices) => rows.errors.push(format!(
                "F162 returned {} of {} slices",
                slices.len(),
                indices.len()
            )),
            Err(error) => rows.errors.push(format!("F162 upload: {error:#}")),
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn exact_f162_constant_only() {
        let op = |slot, len| MaterialOp::Constant {
            slot,
            bytes: vec![0xA7; len],
        };
        assert_eq!(constant(&[op(0x28a, 656)]).unwrap(), [0xA7; 656]);
        assert!(constant(&[]).is_err());
        assert!(constant(&[op(0x28a, 655)]).is_err());
        assert!(constant(&[op(0x28b, 656)]).is_err());
        assert!(constant(&[op(0x28a, 656), op(0x28a, 656)]).is_err());
    }

    #[test]
    fn side_roles_and_packet_identity_are_exact() -> Result<()> {
        let user = PassUserData {
            tables: [Some(2), Some(4), Some(6), None],
            ..Default::default()
        };
        let mut rows = Rows::default();
        for spec in SPECS {
            let class = if spec.key.table == Table::F {
                Class::Address8
            } else {
                Class::Buffer16
            };
            let source = Source::Block {
                dword: spec.pointer,
                field: spec.key.dword,
                class,
            };
            assert!(spec.matches(&user, Some(spec.key), &source));
            assert!(!spec.matches(
                &user,
                Some(SlotKey {
                    stage: 3,
                    ..spec.key
                }),
                &source
            ));
            assert!(!spec.matches(
                &user,
                Some(spec.key),
                &Source::Block {
                    dword: spec.pointer,
                    field: spec.key.dword + 1,
                    class
                }
            ));
            assert!(!spec.matches(&PassUserData::default(), Some(spec.key), &source));
            let slice = BufferSlice {
                buffer: vk::Handle::from_raw(1),
                offset: 64,
                range: spec.size,
                lease: Arc::new(()),
            };
            if spec.key.table == Table::F {
                rows.per_packet.insert(9, slice);
                assert!(rows.slice(8, &spec).is_err());
            } else {
                rows.shared.insert(spec.key.slot, slice);
                assert!(rows.slice(8, &spec).is_ok());
            }
            assert_eq!(rows.slice(9, &spec)?.range, spec.size);
        }
        rows.per_packet.get_mut(&9).unwrap().range = 655;
        assert!(rows.slice(9, &SPECS[4]).is_err());
        Ok(())
    }
}
