//! Job 65, 0031CB40/003127D0 -> 0009B250. The material itself is the
//! binding set. Plan against the selected FXDB publication without applying it.
use crate::native_geometry::{
    title_mem::TitleMemory,
    world_material::{self, MaterialPlan, Refusal, Skip},
    world_select::SelectedTechnique,
};
use crate::startup_effect_readiness::EffectReadiness;
use std::{collections::BTreeMap, fmt::Write, ops::Range, sync::Arc};

use super::super::{
    depth_item::Item,
    depth_mesh::{MeshInputs, MeshStats},
};
use ash::vk;
use sv_prim::bind_tables::ring::RingSlice;

// plan_depth_material takes a Sized reader. Never grant a mutable title-memory view.
struct Reader<'a>(&'a dyn TitleMemory);

impl TitleMemory for Reader<'_> {
    fn global(&self, va: u32) -> usize {
        self.0.global(va)
    }
    fn read(&self, address: usize, out: &mut [u8]) -> anyhow::Result<()> {
        self.0.read(address, out)
    }
    fn write(&mut self, _: usize, _: &[u8]) -> anyhow::Result<()> {
        anyhow::bail!("read-only depth material plan")
    }
}

fn check_ordinal(range: Range<usize>, relative: u32, actual: usize) -> Result<(), Skip> {
    if range.contains(&actual) && actual - range.start == relative as usize {
        Ok(())
    } else {
        Err(Skip {
            reason: Refusal::OrdinalOutOfRange,
            detail: format!("selected {range:?} relative {relative}, resolved ordinal {actual}"),
        })
    }
}

/// Return an owned plan to the eventual draw owner. The catalogue lookup can
/// race republication, so join the exact effect and relative pass after planning.
pub(crate) fn validated_plan(
    cascade: bool,
    mem: &dyn TitleMemory,
    material: usize,
    technique: &SelectedTechnique,
    relative: u32,
) -> Result<(MaterialPlan<Arc<EffectReadiness>>, Option<[u8; 80]>), Skip> {
    let (selector, variation) = technique.material_args(relative).map_err(|error| Skip {
        reason: Refusal::PassOutsideTechnique,
        detail: error.to_string(),
    })?;
    let effect = technique.effect();
    let (plan, payload) = world_material::plan_depth_material(
        cascade,
        &Reader(mem),
        effect.image(),
        material,
        selector,
        variation,
    )?;
    effect.validate_material_plan(&plan).map_err(|error| Skip {
        reason: Refusal::EffectNotNative,
        detail: format!(
            "selected effect {:#x}, planned {:#x}: {error}",
            effect.address(),
            plan.effect
        ),
    })?;
    check_ordinal(technique.absolute_passes(), relative, plan.pass_ordinal)?;
    Ok((plan, payload))
}

/// One validated material pass in traversal order. Retain the source even
/// when mesh acquisition is incomplete or this pass needs no scalar record.
pub(crate) struct Packet<R = Arc<EffectReadiness>> {
    pub(crate) item: Item,
    pub(crate) selector: u8,
    pub(crate) program: Option<Arc<crate::native_geometry::mesh_route::Program>>,
    pub(crate) linked: Option<Arc<super::super::depth_bindings::Linked>>,
    pub(crate) relative: u32,
    pub(crate) plan: MaterialPlan<R>,
    pub(crate) mesh: Option<MeshInputs>,
    pub(crate) binding: Option<Binding>,
    pub(crate) transform: Option<RingSlice>,
    pub(crate) storage: Option<super::super::depth_storage::Storage>,
    pub(crate) fixed: Option<world_material::FixedState>,
    pub(crate) pipeline: Option<Arc<crate::startup_sv_pixel_binding::binder::SvPipeline>>,
    pub(crate) scissor: Option<crate::native_geometry::world_scissor::ScissorRect>,
    payload: Option<[u8; 80]>,
}

impl<R> Packet<R> {
    /// Only the private pre-upload copy can change. A failed supplier leaves
    /// the original engine record intact and a leased record is immutable.
    pub(crate) fn pending_payload(&mut self) -> Option<&mut [u8; 80]> {
        if self.binding.is_some() {
            None
        } else {
            self.payload.as_mut()
        }
    }

    pub(crate) fn requires_upload(&self) -> bool {
        self.payload.is_some() && self.binding.is_none()
    }
}

/// No persistent global slot or title scalar is changed by constructing this binding.
pub(crate) struct Binding {
    slice: RingSlice,
}

impl Binding {
    pub(crate) fn slice(&self) -> &RingSlice {
        &self.slice
    }

    // USER[2]+560h. PC14 copies s19 to s45, used at PCs 738/7C0/7C8.
    // The descriptor starts at this record, so user dword 11 is relative zero.
    pub(crate) fn mesh_inputs(&self) -> (u32, vk::DescriptorBufferInfo, (u32, u32)) {
        let info = vk::DescriptorBufferInfo::default()
            .buffer(self.slice.buffer)
            .offset(self.slice.offset)
            .range(self.slice.range);
        (7, info, (11, 0))
    }
}

/// The frame ring writes a fresh slice per input in the given order. Reject
/// incomplete batches before exposing any relative scalar or descriptor.
pub(crate) fn upload<R>(
    mut packets: Vec<Packet<R>>,
    write: impl FnOnce(&[[u8; 80]]) -> anyhow::Result<Vec<RingSlice>>,
) -> anyhow::Result<Vec<Packet<R>>> {
    let bytes: Vec<_> = packets
        .iter()
        .filter(|packet| packet.requires_upload())
        .filter_map(|packet| packet.payload)
        .collect();
    if bytes.is_empty() {
        return Ok(packets);
    }
    let slices = write(&bytes)?;
    anyhow::ensure!(
        bytes.len() == slices.len(),
        "depth records planned={} returned={}",
        bytes.len(),
        slices.len()
    );
    for (packet, slice) in packets
        .iter_mut()
        .filter(|p| p.requires_upload())
        .zip(slices)
    {
        anyhow::ensure!(
            slice.buffer != vk::Buffer::null()
                && slice.generation != 0
                && slice.range == 80
                && slice.offset % 16 == 0
                && slice.offset.checked_add(slice.range).is_some(),
            "material={:#x} relative={} invalid depth slice {slice:?}",
            packet.item.material,
            packet.relative
        );
        packet.binding = Some(Binding { slice });
    }
    Ok(packets)
}

#[derive(Default)]
pub(super) struct Plans {
    pub(super) cascade: bool,
    pub(super) packets: Vec<Packet>,
    mesh: MeshStats,
    records: usize,
    validated: usize,
    operations: usize,
    first: Option<(&'static str, usize, usize, usize)>,
    skips: BTreeMap<&'static str, (usize, String)>,
}

impl Plans {
    pub(super) fn capture(
        &mut self,
        mem: &dyn TitleMemory,
        item: Item,
        technique: &SelectedTechnique,
    ) {
        for relative in 0..u32::from(technique.pass_count()) {
            let result = validated_plan(self.cascade, mem, item.material, technique, relative);
            if let Some(mut packet) = self.note(item, technique.selector(), relative, result) {
                packet.mesh = self.mesh.acquire(mem, item, &packet.plan);
                self.packets.push(packet);
            }
        }
    }

    fn note<R>(
        &mut self,
        item: Item,
        selector: u8,
        relative: u32,
        result: Result<(MaterialPlan<R>, Option<[u8; 80]>), Skip>,
    ) -> Option<Packet<R>> {
        let material = item.material;
        match result {
            Ok((plan, payload)) => {
                self.validated += 1;
                self.operations += plan.ops.len();
                self.first.get_or_insert((
                    plan.name,
                    plan.effect_ordinal,
                    plan.pass_ordinal,
                    plan.pass,
                ));
                self.records += usize::from(payload.is_some());
                Some(Packet {
                    item,
                    selector,
                    program: None,
                    linked: None,
                    relative,
                    plan,
                    payload,
                    mesh: None,
                    binding: None,
                    transform: None,
                    storage: None,
                    fixed: None,
                    pipeline: None,
                    scissor: None,
                })
            }
            Err(skip) => {
                let entry = self.skips.entry(skip.reason.name()).or_insert_with(|| {
                    (
                        0,
                        format!("material={material:#x} relative={relative} {}", skip.detail),
                    )
                });
                entry.0 += 1;
                None
            }
        }
    }

    pub(super) fn describe(&self, line: &mut String) {
        let _ = write!(
            line,
            " material_plans={} operations={} depth_records_planned={}",
            self.validated, self.operations, self.records
        );
        self.mesh.describe(line);
        if let Some((name, effect, ordinal, handle)) = self.first {
            let _ = write!(
                line,
                " first_plan(effect={name} effect_ordinal={effect} pass_ordinal={ordinal} handle={handle:#x})"
            );
        }
        for (reason, (count, first)) in &self.skips {
            let _ = write!(line, " plan_skip[{reason}]={count} first({first})");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::{title_mem::FakeMemory, world_material::MaterialOp};

    use sv_prim::bind_tables::ring::{FrameRing, RingLimits, RingMemory, RingPage};

    struct Heap;

    impl RingMemory for Heap {
        fn allocate(&mut self, size: u64) -> anyhow::Result<RingPage> {
            let mut page = vec![0u128; size.div_ceil(16) as usize].into_boxed_slice();
            Ok(RingPage {
                buffer: vk::Handle::from_raw(17),
                memory: vk::DeviceMemory::null(),
                memory_offset: 0,
                mapped: std::ptr::NonNull::new(page.as_mut_ptr().cast()).unwrap(),
                size,
                coherent: true,
                lease: Arc::new(page),
            })
        }
    }

    fn ring() -> FrameRing {
        let limits = RingLimits {
            min_storage_buffer_offset_alignment: 256,
            min_uniform_buffer_offset_alignment: 16,
            min_texel_buffer_offset_alignment: 16,
            non_coherent_atom_size: 64,
        };
        FrameRing::new(Box::new(Heap), limits, 512)
    }

    fn item(material: usize) -> Item {
        Item {
            proxy: 1,
            drawable: 2,
            model: 3,
            material,
            source_geometry: 4,
            source_index: 5,
            output_index: 6,
        }
    }

    fn packet(relative: u32) -> Packet<()> {
        let plan = MaterialPlan {
            image: 1,
            effect: 0x60000,
            name: "fixture",
            readiness: (),
            effect_ordinal: 5,
            pass_ordinal: 9 + relative as usize,
            pass: 0x80000 + relative as usize,
            fixed: Default::default(),
            epoch: 42,
            ops: Vec::new(),
        };
        Plans::default()
            .note(
                item(0x50000 + relative as usize),
                17,
                relative,
                Ok((plan, Some([relative as u8; 80]))),
            )
            .unwrap()
    }

    #[test]
    fn only_a_pending_packet_exposes_its_private_payload() -> anyhow::Result<()> {
        let mut p = packet(1);
        p.pending_payload().unwrap()[0] = 9;
        let mut packets = upload(vec![p], |bytes| {
            assert_eq!(bytes[0][0], 9);
            Ok(vec![ring().write(&bytes[0], 80)?])
        })?;
        assert!(packets[0].pending_payload().is_none());
        Ok(())
    }

    #[test]
    fn depth_records_match_their_exact_pass_and_leased_descriptor() -> anyhow::Result<()> {
        let mut ring = ring();
        let mut middle = packet(7);
        middle.payload = None;
        let packets = upload(vec![packet(2), middle, packet(1)], |bytes| {
            assert_eq!(bytes, &[[2; 80], [1; 80]]);
            bytes.iter().map(|b| ring.write(b, 80)).collect()
        })?;
        drop(ring);
        assert_eq!(packets.len(), 3);
        assert!(
            packets
                .iter()
                .all(|p| p.selector == 17 && p.program.is_none())
        );
        assert!(packets[1].binding.is_none());
        assert_eq!(packets[1].relative, 7);
        assert_eq!(packets[1].plan.pass_ordinal, 16);
        for (record, relative, offset) in [(&packets[0], 2, 0), (&packets[2], 1, 256)] {
            let binding = record.binding.as_ref().unwrap();
            assert_eq!(record.item.material, 0x50000 + relative as usize);
            assert_eq!(record.relative, relative);
            assert_eq!(record.plan.pass_ordinal, 9 + relative as usize);
            let (slot, descriptor, push) = binding.mesh_inputs();
            assert_eq!((slot, push), (7, (11, 0)));
            assert_eq!(descriptor.buffer, binding.slice().buffer);
            assert_eq!((descriptor.offset, descriptor.range), (offset, 80));
            // SAFETY: this test owns the only live slices and does not mutate them.
            assert_eq!(
                unsafe { binding.slice().bytes() },
                record.payload.as_ref().unwrap()
            );
        }
        Ok(())
    }

    #[test]
    fn no_payload_passes_remain_in_order_without_ring_access() -> anyhow::Result<()> {
        let mut packets = vec![packet(4), packet(3)];
        for p in &mut packets {
            p.payload = None;
        }
        let packets = upload(packets, |_| panic!("unexpected ring access"))?;
        assert_eq!(
            packets.iter().map(|p| p.relative).collect::<Vec<_>>(),
            [4, 3]
        );
        assert!(packets.iter().all(|p| p.binding.is_none()));
        Ok(())
    }

    #[test]
    fn missing_or_invalid_slices_never_expose_relative_zero() {
        assert!(upload(vec![packet(1)], |_| Ok(Vec::new())).is_err());
        assert!(upload(vec![packet(1)], |_| anyhow::bail!("ring unavailable")).is_err());
        for case in 0..5 {
            assert!(
                upload(vec![packet(1)], |bytes| {
                    let mut slice = ring().write(&bytes[0], 80)?;
                    match case {
                        0 => slice.range = 79,
                        1 => slice.range = 81,
                        2 => slice.buffer = vk::Buffer::null(),
                        3 => slice.offset = u64::MAX - 15,
                        _ => return Ok(vec![slice.clone(), slice]),
                    }
                    Ok(vec![slice])
                })
                .is_err()
            );
        }
    }

    #[test]
    fn exact_relative_pass_required() {
        assert!(check_ordinal(9..12, 1, 10).is_ok());
        for (relative, actual) in [(1, 9), (0, 8), (3, 12), (1, 1)] {
            assert_eq!(
                check_ordinal(9..12, relative, actual).unwrap_err().reason,
                Refusal::OrdinalOutOfRange
            );
        }
    }

    #[test]
    fn plans_count_operations_and_group_skips_without_applying() -> anyhow::Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(0x70000, 7)?;
        let mut reader = Reader(&mem);
        assert!(reader.put_u64(0x70000, 42).is_err());
        let mut plans = Plans::default();
        for ordinal in [9, 10] {
            let packet = plans.note(
                item(0x50000),
                12,
                ordinal - 9,
                Ok((
                    MaterialPlan {
                        image: 1,
                        effect: 0x60000,
                        name: "fixture",
                        readiness: (),
                        effect_ordinal: 5,
                        pass_ordinal: ordinal as usize,
                        pass: 0x80000 + ordinal as usize,
                        fixed: Default::default(),
                        epoch: 42,
                        ops: vec![
                            MaterialOp::Stamp {
                                address: 0x70000,
                                previous: 7,
                            },
                            MaterialOp::Constant {
                                slot: 2,
                                bytes: vec![0; 4],
                            },
                        ],
                    },
                    None,
                )),
            );
            let packet = packet.unwrap();
            assert_eq!(packet.selector, 12);
            assert_eq!(packet.relative, ordinal - 9);
            assert!(!packet.requires_upload());
        }
        for (reason, detail) in [
            (Refusal::NoPassLink, "first link"),
            (Refusal::NullPass, "missing"),
            (Refusal::NoPassLink, "later link"),
        ] {
            let packet = plans.note::<()>(
                item(0x50000),
                12,
                0,
                Err(Skip {
                    reason,
                    detail: detail.into(),
                }),
            );
            assert!(packet.is_none());
        }
        assert_eq!(reader.u64_at(0x70000)?, 7);
        let mut text = String::new();
        plans.describe(&mut text);
        assert!(text.contains("material_plans=2 operations=4"));
        assert!(text.contains("effect=fixture effect_ordinal=5 pass_ordinal=9 handle=0x80009"));
        assert!(text.contains("plan_skip[no-native-pass-link]=2"));
        assert!(text.contains("plan_skip[null-pass-entry]=1"));
        assert!(text.contains("first link") && !text.contains("later link"));
        Ok(())
    }
}
