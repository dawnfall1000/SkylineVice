//! MV-08 CS2705 inherited graphics state and the shared MV-14 pixel inputs.
//! A linked descriptor and a published record do not prove GPU contents.
use crate::{
    startup_native_pass_slots::{NativePassLink, PASS_TABLES},
    startup_reader_chokes::NativeBinding,
    startup_reader_draws::{SlotKey, Table},
};
use sv_prim::bind_tables::{BindTables, Bound, SlotClass};

// City33, main FXDB effect 785 variation 2. In binding order, excluding
// the nine local publications in tile_link::initial and the static sampler.
// F uses the offset of the address load, before the final dereference.
const INHERITED: [(u8, u32, Table); 19] = [
    (2, 0x120, Table::F),
    (2, 0x130, Table::F),
    (2, 0, Table::A),
    (0, 0x180, Table::A),
    (2, 0x10, Table::A),
    (0, 0x40, Table::A),
    (0, 0x1280, Table::F),
    (0, 0x3a0, Table::B),
    (0, 0x640, Table::B),
    (0, 0xca0, Table::B),
    (0, 0xac0, Table::B),
    (0, 0x8e0, Table::B),
    (2, 0x128, Table::F),
    (0, 0x160, Table::A),
    (0, 0x4c0, Table::B),
    (0, 0x12a0, Table::F),
    (0, 0x1288, Table::F),
    (0, 0xc0, Table::A),
    (0, 0x920, Table::B),
];

use crate::{
    native_geometry::{self, title_mem::TitleMemory},
    startup_native_pass_slots::semantic_class,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use sv_shader::{DescKind, Descriptor, ImageDim, ResourcePath};

type Request = (u8, u32, Table);

pub(super) fn select(
    link: &NativePassLink,
    keys: &[SlotKey],
    (user, at, expected): Request,
) -> Result<SlotKey> {
    let mut found = keys.iter().copied().filter(|k| {
        link.user[..PASS_TABLES].get(usize::from(k.stage)) == Some(&user)
            && u32::from(k.dword) * 8 == at
    });
    let key = found.next().context("unlinked")?;
    ensure!(found.next().is_none(), "duplicate slot at U{user}+{at:x}");
    ensure!(key.table == expected, "expected {expected:?}, got {key:?}");
    Ok(key)
}

fn path((user, at, table): Request) -> ResourcePath {
    if table == Table::F {
        ResourcePath {
            user_sgpr: user.into(),
            chain: vec![(at, false)],
            byte: 0,
            dynamic: false,
        }
    } else {
        ResourcePath::user(user.into(), at)
    }
}

fn contract(req: Request, kind: &DescKind, writable: bool, pending: Option<u16>) -> Result<()> {
    ensure!(!writable, "unexpected writable input");
    ensure!(
        pending == Some(0),
        "unavailable or pending publication {pending:?}"
    );
    let valid = match req {
        (_, _, Table::B) => matches!(
            kind,
            DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                ..
            }
        ),
        (0, 0x40 | 0xc0, Table::A) => matches!(kind, DescKind::TexelBuffer { storage: false, .. }),
        (_, _, Table::A | Table::F) => matches!(kind, DescKind::StorageBuffer),
        _ => false,
    };
    ensure!(valid, "unexpected descriptor {kind:?}");
    Ok(())
}

pub(super) fn buffer(owner: &'static str, b: crate::startup_reader_draws::BufferSlice) -> NativeBinding {
    NativeBinding::Buffer {
        owner,
        buffer: b.buffer,
        offset: b.offset,
        range: b.range,
        shader_offset: 0,
        element_stride: None,
        format: None,
        lease: b.lease,
    }
}

fn resource(
    m: &dyn TitleMemory,
    image: usize,
    key: SlotKey,
    req: Request,
    value: &Bound,
    hash: Option<u32>,
) -> Result<NativeBinding> {
    match value {
        Bound::NativeSampledImage(get) | Bound::NativeBuffer(get) => get(),
        Bound::Null if key.table == Table::B => {
            if hash == Some(0xA601_70D6) {
                return super::tile_gated_sample::acquire(m, image, key.slot);
            }
            if hash == Some(0x8FDE_7540) {
                return super::tile_frame_views::gbuffer2(m, image, key.slot.into());
            }
            if hash == Some(0xC596_7399) {
                return crate::native_lighting::inherited_classifier_sample(m, image, key.slot);
            }
            let h = hash.context("missing sample semantic")?;
            ensure!(h != 0x8338_771c, "storage semantic in sampled slot");
            let record = super::depth_processing_inputs::inherited(m, h)?
                .context("no sampled publication")?;
            if h == 0x819f_baec {
                let (wrapper, backing) = super::tile_planes::wrapper(m, 0x0d6f_abd8)?;
                if let Some(b) = sv_prim::startup_prim_keyedtarget::sampled_frame_color(
                    image, backing, wrapper, record, 3,
                )? {
                    return Ok(b);
                }
            }
            super::water_patch_record::bound(image, &Bound::record(record))
        }
        Bound::Null if req == (0, 0x12a0, Table::F) && hash == Some(0xDA94_F6AF) => {
            // 036A09FD and 00932245 both select the same seeded count/stride shell.
            let id = m.u16_at(m.global(0x0BDB_0450))?;
            ensure!(
                id != 0 && id >> 2 == key.slot,
                "mismatched DA94F6AF semantic"
            );
            let (buffer, range, format, lease) =
                sv_prim::startup_prim_misc::count_store_parts(image, m.global(0x0BDB_0110))
                    .context("missing seeded C11 shell")?;
            ensure!(
                range == 48 * 16 && format.is_none(),
                "unexpected C11 seed {range} {format:?}"
            );
            Ok(NativeBinding::Buffer {
                owner: "tile C11",
                buffer,
                offset: 0,
                range,
                shader_offset: 0,
                element_stride: None,
                format,
                lease,
            })
        }
        Bound::Record(p) if req == (0, 0x1288, Table::F) && hash == Some(0xBC56_297B) => {
            let bytes = super::tile_common::project(m, p.get())?;
            Ok(buffer(
                "tile material constants",
                crate::startup_reader_draws::upload(
                    image,
                    &bytes,
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                )?,
            ))
        }
        Bound::Null => {
            ensure!(
                !matches!(req, (0, 0x40 | 0xc0, Table::A)),
                "missing formatted buffer"
            );
            let tls = native_geometry::title_mem::guest_tls().context("missing frame TLS")?;
            let b = native_geometry::compute_frame_buffer(m, tls, image, key)?
                .context("no matching frame owner")?;
            Ok(buffer("tile frame", b))
        }
        Bound::Record(p) if key.table == Table::F && hash == Some(0xB78C_557C) => {
            // Same CPU block as cascade reveal. CS2705 reads +9D8.
            let cell = m.global(0x0BE3_CE20);
            let id = m.u16_at(m.global(0x0BE4_542E))?;
            ensure!(
                id != 0 && id >> 2 == key.slot && p.get() == cell,
                "mismatched B78C557C block"
            );
            let mut bytes = [0u8; 0xb20];
            m.read_gpu_input(cell, &mut bytes)?;
            Ok(buffer(
                "tile B78C557C",
                crate::startup_reader_draws::upload(
                    image,
                    &bytes,
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                )?,
            ))
        }
        Bound::Record(p) if matches!(req, (0, 0x640 | 0x920, Table::B)) => {
            super::tile_frame_views::acquire(m, image, req.1, p.get())
        }
        _ => super::water_patch_record::bound(image, value),
    }
}

// The offsets identify the shader loads. Require the cooked
// semantic and publication kind before reusing a frame owner.
fn pixel_request(
    key: SlotKey,
    value: &Bound,
    semantic: impl FnOnce(u8, u32) -> u16,
) -> Option<(Request, u32)> {
    let at = u32::from(key.dword) * 8;
    let hash = match (key.table, at, value) {
        (Table::B, 0x640, Bound::Record(_)) => 0xFE00_AECB,
        (Table::B, 0x8e0, Bound::Null) => 0x8FDE_7540,
        (Table::B, 0xac0, Bound::Null) => 0xC596_7399,
        (Table::B, 0xf60, Bound::Record(_)) => 0x25CD_C3C1,
        (Table::B, 0xfe0, Bound::Null) => 0x1548_8D3D,
        (Table::B, 0xcc0, Bound::Record(_)) => 0x819F_BAEC,
        (Table::B, 0x10e0, Bound::Null) => 0x26AC_6217,
        (Table::F, 0x1268, Bound::Null) => 0x124C_2194,
        (Table::F, 0x1280, Bound::Record(_)) => 0xB78C_557C,
        (Table::F, 0x1298, Bound::Record(_)) => 0xADED_FF3F,
        (Table::F, 0x12a0, Bound::Null) => 0xDA94_F6AF,
        _ => return None,
    };
    let id = semantic(semantic_class(key.table), hash);
    (id != 0 && id >> 2 == key.slot).then_some(((0, at, key.table), hash))
}

pub(super) fn pixel_resource(
    m: &dyn TitleMemory,
    image: usize,
    key: SlotKey,
    value: &Bound,
) -> Result<Option<NativeBinding>> {
    let Some((req, hash)) = pixel_request(key, value, |class, hash| {
        crate::startup_native_pass_slots::engine_semantic_id(image, class, hash)
    }) else {
        return Ok(None);
    };
    match (req, value) {
        // MV-14 consumes the placement at pass 80. The CS2705 view
        // resolves the same record against pass 70.
        ((0, 0x640, Table::B), Bound::Record(p)) => {
            super::tile_frame_views::acquire_at(m, image, 0x640, p.get(), 80).map(Some)
        }
        ((0, at @ (0xf60 | 0xcc0), Table::B), Bound::Record(p)) => {
            let index = if at == 0xf60 { 1 } else { 3 };
            super::tile_frame_views::indexed(m, image, key.slot.into(), index, Some(p.get())).map(Some)
        }
        ((0, 0xfe0, Table::B), Bound::Null) => {
            // 0650DE21..3B supplies the CS289 water-index semantic.
            ensure!(
                super::optical_constants::enabled(m)?,
                "MV-14 B395 15488D3D inactive water-index default unavailable"
            );
            super::optical_views::water_index(m, image, key.slot).map(Some)
        }
        ((0, 0x10e0, Table::B), Bound::Null) => {
            super::tile_frame_views::indexed(m, image, key.slot.into(), 5, None).map(Some)
        }
        ((0, 0x1268, Table::F), Bound::Null) => {
            // 00933DFE selects the active rotating hair constants.
            let tls = native_geometry::title_mem::guest_tls().context("MV-14 hair missing TLS")?;
            let bytes = super::reveal_hair(m, tls, key.slot, None)?;
            let slice = crate::startup_reader_draws::upload(
                image, &bytes, vk::BufferUsageFlags::STORAGE_BUFFER,
            )?;
            Ok(Some(buffer("MV-14 hair constants", slice)))
        }
        ((0, 0x1298, Table::F), Bound::Record(p)) => super::optical_constants::snapshot(
            m, hash, key.slot, p.get(), native_geometry::title_mem::guest_tls(),
            |bytes| {
                let slice = crate::startup_reader_draws::upload(
                    image, bytes, vk::BufferUsageFlags::STORAGE_BUFFER,
                )?;
                Ok(Some(buffer("MV-14 heightmap row", slice)))
            },
        ),
        _ => resource(m, image, key, req, value, Some(hash)).map(Some),
    }
}

/// Keep each lease keyed by the actual shader load until all independent
/// inputs have been checked. A partial set cannot become a dispatch.
pub(super) fn acquire(
    m: &dyn TitleMemory,
    image: usize,
    link: &NativePassLink,
    tables: &BindTables,
    hashes: &BTreeMap<(u8, u16), u32>,
    descriptors: &[Descriptor],
) -> Result<BTreeMap<ResourcePath, NativeBinding>> {
    ensure!(
        link.effect == "tiled_lighting" && link.ordinal == 2705,
        "wrong material pass"
    );
    let keys = link.keys();
    let mut inputs = BTreeMap::new();
    let mut failed = Vec::new();
    let mut report = Vec::new();
    for req in INHERITED {
        let source = path(req);
        let mut label = source.key();
        let result = (|| -> Result<NativeBinding> {
            let key = select(link, &keys, req)?;
            let hash = hashes.get(&(semantic_class(key.table), key.slot)).copied();
            label = format!(
                "{:?}{}({:08X})",
                key.table,
                key.slot,
                hash.unwrap_or_default()
            );
            let mut matching = descriptors.iter().filter(|d| d.source == source);
            let d = matching.next().context("descriptor absent")?;
            ensure!(matching.next().is_none(), "ambiguous descriptor");
            let class = if key.table == Table::F {
                SlotClass::C3
            } else {
                SlotClass::C0
            };
            let slot = key.slot.into();
            contract(
                req,
                &d.kind,
                d.writable,
                tables.gfx.pending_len(class, slot),
            )?;
            let value = tables.gfx.get(class, slot).context("outside table")?;
            let binding = resource(m, image, key, req, value, hash)?;
            match &binding {
                NativeBinding::Image {
                    usage, image, view, ..
                } => ensure!(
                    key.table == Table::B
                        && usage.contains(vk::ImageUsageFlags::SAMPLED)
                        && *image != vk::Image::null()
                        && *view != vk::ImageView::null(),
                    "invalid sampled input {binding:?}"
                ),
                NativeBinding::Buffer {
                    buffer,
                    range,
                    offset,
                    ..
                } => ensure!(
                    key.table != Table::B
                        && *buffer != vk::Buffer::null()
                        && *range > 0
                        && offset.checked_add(*range).is_some(),
                    "invalid buffer input {binding:?}"
                ),
            }
            Ok(binding)
        })();
        match result {
            Ok(binding) => {
                report.push(format!("{label}={binding:?}"));
                inputs.insert(source, binding);
            }
            Err(e) => failed.push(format!("{label}={e:#}")),
        }
    }
    ensure!(
        failed.is_empty() && inputs.len() == INHERITED.len(),
        "CS2705 inherited {}/19 missing {failed:?} resolved {report:?}",
        inputs.len()
    );
    Ok(inputs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_native_pass_slots::NativeSlotTable;

    #[test]
    fn pixel_inputs_require_matching_semantic_load_and_publication() {
        for (table, slot, dword, hash, value) in [
            (Table::B, 10, 200, 0xFE00_AECB, Bound::record(1)),
            (Table::B, 11, 284, 0x8FDE_7540, Bound::Null),
            (Table::B, 14, 492, 0x25CD_C3C1, Bound::record(4)),
            (Table::B, 395, 508, 0x1548_8D3D, Bound::Null),
            (Table::B, 479, 408, 0x819F_BAEC, Bound::record(5)),
            (Table::B, 487, 540, 0x26AC_6217, Bound::Null),
            (Table::B, 488, 344, 0xC596_7399, Bound::Null),
            (Table::F, 8, 589, 0x124C_2194, Bound::Null),
            (Table::F, 10, 596, 0xDA94_F6AF, Bound::Null),
            (Table::F, 12, 592, 0xB78C_557C, Bound::record(2)),
            (Table::F, 14, 595, 0xADED_FF3F, Bound::record(3)),
        ] {
            let key = SlotKey {
                stage: 0,
                table,
                slot,
                dword,
            };
            let semantic = |class, h| {
                assert_eq!((class, h), (if table == Table::F { 3 } else { 0 }, hash));
                slot << 2
            };
            assert_eq!(
                pixel_request(key, &value, semantic),
                Some(((0, u32::from(dword) * 8, table), hash))
            );
            let other = if value.is_null() {
                Bound::record(1)
            } else {
                Bound::Null
            };
            assert!(pixel_request(key, &other, semantic).is_none());
            assert!(
                pixel_request(
                    SlotKey {
                        table: Table::A,
                        ..key
                    },
                    &value,
                    semantic
                )
                .is_none()
            );
            assert!(
                pixel_request(
                    SlotKey {
                        dword: dword + 1,
                        ..key
                    },
                    &value,
                    semantic
                )
                .is_none()
            );
            assert!(
                pixel_request(
                    SlotKey {
                        slot: slot + 1,
                        ..key
                    },
                    &value,
                    semantic
                )
                .is_none()
            );
            assert!(pixel_request(SlotKey { slot: 0, ..key }, &value, |_, _| 0).is_none());
        }
    }

    #[test]
    fn separates_unlinked_null_and_duplicate_without_local_outputs() {
        let mut user = [0xff; 12];
        user[..2].copy_from_slice(&[2, 0]);
        let key = |stage, table, slot, offset: u16| SlotKey {
            stage,
            table,
            slot,
            dword: offset / 8,
        };
        let link = NativePassLink {
            effect: "tiled_lighting",
            ordinal: 2705,
            user,
            misses: vec![],
            tables: vec![NativeSlotTable {
                stage: 0,
                side_index: 0,
                block_qwords: 39,
                keys: vec![
                    key(0, Table::B, 1112, 0x20),
                    key(0, Table::A, 285, 0),
                    key(0, Table::F, 75, 0x120),
                    key(0, Table::F, 76, 0x120),
                    key(4, Table::A, 1, 0x10),
                    key(0, Table::B, 86, 0x130),
                ],
            }],
        };
        let keys = link.keys();
        assert_eq!(select(&link, &keys, INHERITED[2]).unwrap().slot, 285);
        assert!(select(&link, &keys, INHERITED[4]).is_err());
        assert!(select(&link, &keys, INHERITED[0]).is_err());
        assert!(select(&link, &keys, INHERITED[1]).is_err());
        let paths = INHERITED
            .map(path)
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(paths.len(), 19);
        assert!(!paths.contains(&ResourcePath::user(2, 0x20)));
        assert_eq!(path(INHERITED[0]).key(), "USER[2][0x120]+0x0");
    }
    #[test]
    fn read_only_rows_never_replace_pending_or_texel_publications() {
        let storage = DescKind::StorageBuffer;
        for req in [
            INHERITED[0],
            INHERITED[2],
            INHERITED[3],
            INHERITED[4],
            INHERITED[13],
        ] {
            assert!(contract(req, &storage, false, Some(0)).is_ok());
            assert!(contract(req, &storage, true, Some(0)).is_err());
            assert!(contract(req, &storage, false, Some(4)).is_err());
            assert!(contract(req, &storage, false, None).is_err());
        }
        for i in [5, 17] {
            assert!(contract(INHERITED[i], &storage, false, Some(0)).is_err());
        }
    }
}
