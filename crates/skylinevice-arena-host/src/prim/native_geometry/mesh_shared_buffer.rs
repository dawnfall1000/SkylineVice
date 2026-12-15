//! Shared table A owners for PS5996, the CS124/130 and MV-14 particle grid,
//! and the MV-15 exposure record. Row 189 can own the grid without a guest root.
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use crate::startup_prim_rawview::{RootBacking, resolve_root};
use crate::{startup_reader_chokes as chokes, startup_reader_draws as draws};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;

const TEMPORAL_ID: u32 = 0x0C03_6B20;
const RING_INDEX: u32 = 0x0BF0_3ABC;
const TEMPORAL_TABLE: u32 = 0x0BF0_3728;
const GRID_ID: u32 = 0x0C03_6AB0;
const GRID_ROOT: u32 = 0x0D51_BC10;
const GRID_BYTES: u64 = 0x180;

#[derive(Debug, PartialEq, Eq)]
enum Selection {
    Guest(Source),
    NativeGrid { id: u16, cell: usize },
}

#[derive(Debug, PartialEq, Eq)]
struct Source {
    semantic: u32,
    id: u16,
    ring: Option<u32>,
    backing: usize,
    record: usize,
    required: u64,
}

fn source(mem: &dyn TitleMemory, key: draws::SlotKey) -> Result<Option<Selection>> {
    select(mem, key, Consumer::Mesh)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Consumer {
    Mesh,
    Exposure,
    FullGrid,
}

fn exposure_pair(mem: &dyn TitleMemory) -> Result<[usize; 2]> {
    Ok([
        mem.global_ptr(TEMPORAL_TABLE + 0x38)?,
        mem.global_ptr(TEMPORAL_TABLE + 0x40)?,
    ])
}

fn select(mem: &dyn TitleMemory, key: draws::SlotKey, consumer: Consumer) -> Result<Option<Selection>> {
    if key.table != draws::Table::A || (consumer == Consumer::FullGrid && (key.stage != 0 || key.dword != 58)) {
        return Ok(None);
    }
    select_slot(mem, key.slot, consumer)
}

fn select_slot(mem: &dyn TitleMemory, slot: u16, consumer: Consumer) -> Result<Option<Selection>> {
    let temporal = mem.u16_at(mem.global(TEMPORAL_ID))?;
    let exposure = temporal != 0 && temporal >> 2 == slot;
    let (semantic, id, ring, backing, required) = if exposure && consumer != Consumer::FullGrid {
        // 0091E330(0) binds DAAF2AC8 from the current row. The rotating
        // constants caller requires both backing pointers before the call.
        let index = mem.u32_at(mem.global(RING_INDEX))?;
        ensure!(index < 2, "DAAF2AC8 ring index {index:#x} outside the pair");
        let rows = exposure_pair(mem)?;
        if rows.contains(&0) {
            return Ok(None);
        }
        // PS5996 PC9C0 reads the first two dwords.
        (TEMPORAL_ID, temporal, Some(index), rows[index as usize], 8)
    } else if consumer != Consumer::Exposure {
        // 0164DD13..64 binds BD93BF83 from RetailParticleSharedGridRoot.
        let grid = mem.u16_at(mem.global(GRID_ID))?;
        if grid == 0 || grid >> 2 != slot {
            return Ok(None);
        }
        ensure!(!exposure, "A{slot} aliases BD93BF83 and DAAF2AC8");
        // 081D80BC and 081D80EE publish the row 189 buffer and its alias
        // in the native registry while the guest root remains empty.
        let root = mem.global_ptr(GRID_ROOT)?;
        if root == 0 {
            return Ok(Some(Selection::NativeGrid {
                id: grid,
                cell: mem.global(GRID_ROOT),
            }));
        }
        // PS5996 PC8F4 reads through EFh. MV-14 and CS124/130 need the entire grid.
        let bytes = if consumer == Consumer::FullGrid { GRID_BYTES } else { 0xF0 };
        (GRID_ID, grid, None, root, bytes)
    } else {
        return Ok(None);
    };
    let field = backing
        .checked_add(0x28)
        .context("shared buffer record address overflow")?;
    field
        .checked_add(7)
        .context("shared buffer record read overflow")?;
    let record = mem.u64_at(field)? as usize;
    Ok((record != 0).then_some(Selection::Guest(Source {
        semantic,
        id,
        ring,
        backing,
        record,
        required,
    })))
}

fn validate(binding: &chokes::NativeBinding, required: u64) -> Result<()> {
    let chokes::NativeBinding::Buffer {
        buffer,
        offset,
        range,
        shader_offset,
        ..
    } = binding
    else {
        bail!("shared model buffer expected, got {binding:?}");
    };
    ensure!(
        *buffer != vk::Buffer::null()
            && *range >= required
            && offset.checked_add(*range).is_some()
            && *shader_offset == 0,
        "shared model read needs {required:#x} bytes at view start, got {binding:?}"
    );
    Ok(())
}

fn root_binding(root: RootBacking) -> chokes::NativeBinding {
    chokes::NativeBinding::Buffer {
        owner: "shared model buffer root",
        buffer: root.buffer,
        offset: root.base,
        range: root.size,
        shader_offset: 0,
        element_stride: None,
        format: None,
        lease: root.lease,
    }
}

/// 0091E330 selects the current DAAF2AC8 record. Its inline +40 view can
/// have a null +18 descriptor. Follow the leased root only for that exact
/// publication, leaving older rows and explicit overrides to the view owner.
fn bound_temporal(
    mem: &dyn TitleMemory,
    key: draws::SlotKey,
    record: usize,
    root: impl FnOnce(usize) -> Result<Option<RootBacking>>,
) -> Result<Option<chokes::NativeBinding>> {
    let Some(Selection::Guest(input)) = select(mem, key, Consumer::Exposure)? else {
        return Ok(None);
    };
    if input.record != record || input.backing.checked_add(0x40) != Some(record) {
        return Ok(None);
    }
    let Some(backing) = root(input.backing)? else {
        return Ok(None);
    };
    let generation = backing.generation;
    let binding = root_binding(backing);
    // Keep the entire 16-byte exposure publication observed in city1.
    validate(&binding, 16).with_context(|| format!("bound temporal A{} {input:#x?}", key.slot))?;
    sv_core::startup_guard_log::observe_once(
        "MV-15 inline exposure",
        (u64::from(input.id) << 1) | u64::from(input.ring.unwrap_or(0)),
        || format!("slot=A{} {input:x?} generation={generation} binding={binding:?}", key.slot),
    );
    Ok(Some(binding))
}

pub(crate) fn resolve_bound_temporal(
    image: usize,
    key: draws::SlotKey,
    record: usize,
) -> Result<Option<chokes::NativeBinding>> {
    bound_temporal(&ImageMemory::live()?, key, record, |backing| resolve_root(image, backing))
}

/// A queued mesh job carries its own A4 record. The current row can rotate
/// before recording, so use only the row that still publishes this inline view.
fn selected_exposure(
    mem: &dyn TitleMemory,
    key: draws::SlotKey,
    record: usize,
    root: impl FnOnce(usize) -> Result<Option<RootBacking>>,
) -> Result<Option<chokes::NativeBinding>> {
    if key.table != draws::Table::A || record == 0 {
        return Ok(None);
    }
    let id = mem.u16_at(mem.global(TEMPORAL_ID))?;
    if id == 0 || id >> 2 != key.slot {
        return Ok(None);
    }
    let rows = exposure_pair(mem)?;
    if rows.contains(&0) {
        return Ok(None);
    }
    let Some(selected) = rows.iter().position(|row| row.checked_add(0x40) == Some(record)) else {
        return Ok(None);
    };
    let backing = rows[selected];
    // The checked +40 above also bounds the +28 pointer read.
    if mem.u64_at(backing + 0x28)? as usize != record {
        return Ok(None);
    }
    let current = mem.u32_at(mem.global(RING_INDEX))?;
    let Some(native) = root(backing)? else {
        return Ok(None);
    };
    let generation = native.generation;
    let binding = root_binding(native);
    validate(&binding, 16).with_context(|| format!("mesh exposure A{} record={record:#x}", key.slot))?;
    sv_core::startup_guard_log::observe_once(
        "mesh selected exposure",
        (u64::from(id) << 33) | ((selected as u64) << 32) | u64::from(current),
        || format!(
            "slot=A{} selected={selected} current={current} backing={backing:#x} record={record:#x} generation={generation} binding={binding:?}",
            key.slot
        ),
    );
    Ok(Some(binding))
}

pub(super) fn resolve_selected_exposure(
    image: usize,
    key: draws::SlotKey,
    record: usize,
) -> Result<Option<chokes::NativeBinding>> {
    selected_exposure(&ImageMemory::live()?, key, record, |backing| resolve_root(image, backing))
}

fn lookup(
    input: &Source,
    root: impl FnOnce(usize) -> Result<Option<RootBacking>>,
    view: impl FnOnce(usize) -> Result<Option<chokes::NativeBinding>>,
) -> Result<Option<chokes::NativeBinding>> {
    // startup_prim_grid_roots::root_record publishes the inline auxiliary
    // at +40h with a null descriptor slot. Its lease belongs to the root.
    // A replacement +28h pointer has its own view and window.
    if input.backing.checked_add(0x40) == Some(input.record)
        && let Some(backing) = root(input.backing)?
    {
        return Ok(Some(root_binding(backing)));
    }
    view(input.record)
}

pub(super) fn resolve(
    mem: &dyn TitleMemory,
    image: usize,
    key: draws::SlotKey,
) -> Result<Option<(usize, draws::SlotView)>> {
    Ok(resolve_selection(image, source(mem, key)?)?
        .map(|(record, binding)| (record, draws::SlotView::Native(binding))))
}

/// MV-14 inherits 0164DD13..64 only for the linked particle grid read.
/// Keep the selected owner and its lease together through validation.
pub(crate) fn resolve_tiled_grid(
    mem: &dyn TitleMemory,
    image: usize,
    key: draws::SlotKey,
) -> Result<Option<chokes::NativeBinding>> {
    let selected = select(mem, key, Consumer::FullGrid)?;
    Ok(resolve_selection(image, selected)?.map(|(_, binding)| binding))
}

/// CS124/130 check their own table and shader path before requesting the
/// full BD93BF83 publication. Their offsets are independent of MV-14's.
pub(crate) fn resolve_classifier_grid(
    mem: &dyn TitleMemory,
    image: usize,
    slot: u16,
) -> Result<Option<chokes::NativeBinding>> {
    let selected = select_slot(mem, slot, Consumer::FullGrid)?;
    Ok(resolve_selection(image, selected)?.map(|(_, binding)| binding))
}

fn resolve_selection(
    image: usize,
    selected: Option<Selection>,
) -> Result<Option<(usize, chokes::NativeBinding)>> {
    let input = match selected {
        None => return Ok(None),
        Some(Selection::Guest(input)) => input,
        Some(Selection::NativeGrid { id, cell }) => {
            let Some(grid) = crate::startup_row189_rest::acquire(image, GRID_ROOT as usize) else {
                return Ok(None);
            };
            let info = grid.binding();
            let generation = grid.generation;
            ensure!(
                grid.alias_bytes == Some(GRID_BYTES) && info.range == GRID_BYTES,
                "BD93BF83 row 189 generation {generation} alias {:?} range {:#x}",
                grid.alias_bytes,
                info.range
            );
            let binding = chokes::NativeBinding::Buffer {
                owner: "row 189 shared grid",
                buffer: info.buffer,
                offset: info.offset,
                range: info.range,
                shader_offset: 0,
                element_stride: None,
                format: None,
                lease: grid.backing,
            };
            validate(&binding, GRID_BYTES)?;
            sv_core::startup_guard_log::observe_once(
                "mesh shared BD93BF83 grid",
                generation,
                || {
                    format!(
                        "slot=A{} id={id:#x} cell={cell:#x} generation={generation} binding={binding:?}",
                        id >> 2
                    )
                },
            );
            return Ok(Some((cell, binding)));
        }
    };
    let slot = input.id >> 2;
    let Some(binding) = lookup(
        &input,
        |backing| resolve_root(image, backing),
        |record| chokes::resolve_binding(image, record),
    )
    .with_context(|| format!("shared A{slot} {input:#x?}"))?
    else {
        return Ok(None);
    };
    validate(&binding, input.required)
        .with_context(|| format!("shared A{slot} {input:#x?}"))?;
    sv_core::startup_guard_log::observe_once(
        "mesh shared buffer",
        (u64::from(input.semantic) << 17)
            | (u64::from(input.id) << 1)
            | u64::from(input.ring.unwrap_or(0)),
        || format!("slot=A{slot} {input:x?} binding={binding:?}"),
    );
    Ok(Some((input.record, binding)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    use ash::vk::Handle;

    const CURRENT: draws::SlotKey = draws::SlotKey {
        stage: 1,
        table: draws::Table::A,
        slot: 4,
        dword: 0,
    };
    const GRID: draws::SlotKey = draws::SlotKey {
        slot: 153,
        ..CURRENT
    };
    const TILED: draws::SlotKey = draws::SlotKey { stage: 0, dword: 58, ..GRID };

    fn fixture() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.write(mem.g(0x0C03_6B20), &((4u16 << 2) | 3).to_le_bytes())?;
        mem.write(mem.g(0x0C03_6AB0), &((153u16 << 2) | 1).to_le_bytes())?;
        mem.put_u64(mem.g(0x0BF0_3728) + 0x38, 0x20000)?;
        mem.put_u64(mem.g(0x0BF0_3728) + 0x40, 0x30000)?;
        mem.put_u64(mem.g(0x0D51_BC10), 0x40000)?;
        mem.put_u64(0x20028, 0xA0000)?;
        mem.put_u64(0x30028, 0xB0000)?;
        mem.put_u64(0x40028, 0xC0000)?;
        Ok(mem)
    }

    #[test]
    fn classifier_grid_selects_full_guest_view_then_row189_only_for_an_absent_root() -> Result<()> {
        let mut mem = fixture()?;
        assert_eq!(
            select_slot(&mem, 153, Consumer::FullGrid)?,
            Some(Selection::Guest(Source {
                semantic: GRID_ID,
                id: 613,
                ring: None,
                backing: 0x40000,
                record: 0xC0000,
                required: 384,
            }))
        );
        mem.put_u64(0x40028, 0)?;
        assert!(resolve_classifier_grid(&mem, 0, 153)?.is_none());
        mem.put_u64(mem.g(GRID_ROOT), 0)?;
        assert_eq!(
            select_slot(&mem, 153, Consumer::FullGrid)?,
            Some(Selection::NativeGrid { id: 613, cell: mem.g(GRID_ROOT) })
        );
        Ok(())
    }

    #[test]
    fn classifier_grid_rejects_stale_or_ambiguous_ids_without_selecting_exposure() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u32(mem.g(RING_INDEX), u32::MAX)?;
        assert!(resolve_classifier_grid(&mem, 0, CURRENT.slot)?.is_none());
        assert!(resolve_classifier_grid(&mem, 0, 154)?.is_none());
        mem.write(mem.g(TEMPORAL_ID), &((153u16 << 2) | 2).to_le_bytes())?;
        for root in [0x40000, 0] {
            mem.put_u64(mem.g(GRID_ROOT), root)?;
            let err = resolve_classifier_grid(&mem, 0, 153).unwrap_err();
            assert!(err.to_string().contains("aliases BD93BF83 and DAAF2AC8"));
        }
        mem.write(mem.g(GRID_ID), &0u16.to_le_bytes())?;
        assert!(resolve_classifier_grid(&mem, 0, 0)?.is_none());
        Ok(())
    }

    #[test]
    fn tiled_grid_requires_the_full_guest_view_or_the_published_row189_alias() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u64(0x40028, 0x40040)?;
        let Some(Selection::Guest(input)) = select(&mem, TILED, Consumer::FullGrid)? else {
            panic!("expected a guest grid")
        };
        assert_eq!((input.semantic, input.required), (GRID_ID, GRID_BYTES));
        let held: chokes::Lease = std::sync::Arc::new(());
        for size in [0xf0, GRID_BYTES - 1, GRID_BYTES] {
            let binding = lookup(&input, |backing| {
                assert_eq!(backing, 0x40000);
                Ok(Some(RootBacking {
                    buffer: vk::Buffer::from_raw(1),
                    base: 0x200,
                    size,
                    generation: 18,
                    lease: held.clone(),
                }))
            }, |_| panic!("unexpected view lookup"))?.unwrap();
            assert_eq!(validate(&binding, input.required).is_ok(), size == GRID_BYTES);
            let chokes::NativeBinding::Buffer { lease, .. } = binding else { panic!("expected buffer") };
            assert!(std::sync::Arc::ptr_eq(&lease, &held));
        }
        mem.put_u64(0x40028, 0)?;
        assert!(resolve_tiled_grid(&mem, 0, TILED)?.is_none());
        mem.put_u64(mem.g(GRID_ROOT), 0)?;
        assert_eq!(
            select(&mem, TILED, Consumer::FullGrid)?,
            Some(Selection::NativeGrid { id: 613, cell: mem.g(GRID_ROOT) })
        );
        Ok(())
    }

    #[test]
    fn tiled_grid_rejects_stale_semantics_wrong_shape_and_exposure_alias() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u32(mem.g(RING_INDEX), u32::MAX)?;
        for key in [
            draws::SlotKey { stage: 1, ..TILED },
            draws::SlotKey { dword: 59, ..TILED },
            draws::SlotKey { table: draws::Table::B, ..TILED },
            draws::SlotKey { slot: CURRENT.slot, ..TILED },
        ] {
            assert!(select(&mem, key, Consumer::FullGrid)?.is_none());
        }
        for id in [0, (154u16 << 2) | 1] {
            mem.write(mem.g(GRID_ID), &id.to_le_bytes())?;
            assert!(resolve_tiled_grid(&mem, 0, TILED)?.is_none());
        }
        mem.write(mem.g(GRID_ID), &((153u16 << 2) | 1).to_le_bytes())?;
        mem.write(mem.g(TEMPORAL_ID), &((153u16 << 2) | 3).to_le_bytes())?;
        let error = resolve_tiled_grid(&mem, 0, TILED).unwrap_err();
        assert!(error.to_string().contains("aliases BD93BF83 and DAAF2AC8"));
        Ok(())
    }

    #[test]
    fn selects_current_ring_and_independent_particle_grid() -> Result<()> {
        let mut mem = fixture()?;
        for (index, backing, record) in [(0, 0x20000, 0xA0000), (1, 0x30000, 0xB0000)] {
            mem.put_u32(mem.g(0x0BF0_3ABC), index)?;
            let before = mem.bytes.clone();
            assert_eq!(
                source(&mem, CURRENT)?,
                Some(Selection::Guest(Source {
                    semantic: TEMPORAL_ID,
                    id: 19,
                    ring: Some(index),
                    backing,
                    record,
                    required: 8,
                }))
            );
            assert_eq!(
                source(&mem, GRID)?,
                Some(Selection::Guest(Source {
                    semantic: GRID_ID,
                    id: 613,
                    ring: None,
                    backing: 0x40000,
                    record: 0xC0000,
                    required: 0xF0,
                }))
            );
            assert_eq!(mem.bytes, before);
        }
        Ok(())
    }

    #[test]
    fn requires_both_rows_and_a_nonzero_selected_record() -> Result<()> {
        for index in 0..2 {
            let mut mem = fixture()?;
            mem.put_u32(mem.g(RING_INDEX), index)?;
            let other = mem.g(TEMPORAL_TABLE) + 0x38 + 8 * (1 - index as usize);
            mem.put_u64(other, 0)?;
            assert!(resolve(&mem, 0, CURRENT)?.is_none());
            mem.put_u64(other, 0x50000)?;
            assert!(source(&mem, CURRENT)?.is_some());
            mem.put_u64(0x20028 + index as usize * 0x10000, 0)?;
            assert!(resolve(&mem, 0, CURRENT)?.is_none());
        }
        let mut mem = fixture()?;
        mem.put_u64(0x40028, 0)?;
        assert!(resolve(&mem, 0, GRID)?.is_none());
        Ok(())
    }

    #[test]
    fn row189_requires_matching_grid_id_and_empty_guest_root() -> Result<()> {
        let mut mem = fixture()?;
        assert!(matches!(source(&mem, GRID)?, Some(Selection::Guest(_))));
        mem.put_u64(0x40028, 0)?;
        assert!(source(&mem, GRID)?.is_none());
        mem.put_u64(mem.g(GRID_ROOT), 0)?;
        mem.put_u64(0x28, 0xD0000)?;
        assert_eq!(
            source(&mem, GRID)?,
            Some(Selection::NativeGrid {
                id: 613,
                cell: mem.g(0x0D51_BC10)
            })
        );
        assert!(matches!(source(&mem, CURRENT)?, Some(Selection::Guest(_))));
        assert!(source(&mem, draws::SlotKey { slot: 154, ..GRID })?.is_none());
        assert!(
            source(
                &mem,
                draws::SlotKey {
                    table: draws::Table::B,
                    ..GRID
                }
            )?
            .is_none()
        );
        mem.write(mem.g(GRID_ID), &0u16.to_le_bytes())?;
        assert!(source(&mem, draws::SlotKey { slot: 0, ..GRID })?.is_none());
        Ok(())
    }

    #[test]
    fn ignores_neighbors_and_checks_only_the_selected_root() -> Result<()> {
        let mut mem = fixture()?;
        for index in [2, u32::MAX] {
            mem.put_u32(mem.g(RING_INDEX), index)?;
            assert!(source(&mem, CURRENT).is_err());
            assert!(source(&mem, GRID)?.is_some());
        }
        for key in [CURRENT, GRID] {
            assert!(
                source(
                    &mem,
                    draws::SlotKey {
                        slot: key.slot + 1,
                        ..key
                    }
                )?
                .is_none()
            );
            assert!(
                source(
                    &mem,
                    draws::SlotKey {
                        table: draws::Table::B,
                        ..key
                    }
                )?
                .is_none()
            );
        }
        mem.put_u64(mem.g(GRID_ROOT), u64::MAX - 0x28)?;
        assert!(source(&mem, GRID).is_err());
        for word in [TEMPORAL_ID, GRID_ID] {
            mem.write(mem.g(word), &0u16.to_le_bytes())?;
        }
        assert!(source(&mem, draws::SlotKey { slot: 0, ..CURRENT })?.is_none());
        Ok(())
    }

    #[test]
    fn bound_temporal_requires_current_inline_record_and_keeps_lease() -> Result<()> {
        let mut mem = fixture()?;
        let key = draws::SlotKey { slot: 77, ..CURRENT };
        mem.write(mem.g(TEMPORAL_ID), &(key.slot << 2).to_le_bytes())?;
        mem.put_u64(0x20028, 0x20040)?;
        mem.put_u64(0x30028, 0x30040)?;
        let held: chokes::Lease = std::sync::Arc::new(());
        for (index, current, previous) in [(0, 0x20000usize, 0x30000usize), (1, 0x30000, 0x20000)] {
            mem.put_u32(mem.g(RING_INDEX), index)?;
            let root = |size| RootBacking {
                buffer: vk::Buffer::from_raw(1),
                base: 0x200,
                size,
                generation: 7,
                lease: held.clone(),
            };
            let record = current + 0x40;
            let binding = bound_temporal(&mem, key, record, |backing| {
                assert_eq!(backing, current);
                Ok(Some(root(16)))
            })?;
            let Some(chokes::NativeBinding::Buffer { offset, range, lease, .. }) = binding else {
                panic!("expected inline exposure buffer")
            };
            assert_eq!((offset, range), (0x200, 16));
            assert!(std::sync::Arc::ptr_eq(&lease, &held));
            assert!(bound_temporal(&mem, key, previous + 0x40, |_| panic!("old ring row"))?.is_none());
            assert!(bound_temporal(&mem, key, record, |_| Ok(None))?.is_none());
            assert!(bound_temporal(&mem, key, record, |_| Ok(Some(root(8)))).is_err());
            assert!(bound_temporal(&mem, key, record, |_| bail!("root error")).is_err());
        }
        Ok(())
    }

    #[test]
    fn bound_temporal_leaves_overrides_and_grid_to_their_view_owners() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u32(mem.g(RING_INDEX), 0)?;
        mem.put_u64(0x40028, 0x40040)?;
        let other_table = draws::SlotKey { table: draws::Table::C, ..CURRENT };
        for (key, record) in [(CURRENT, 0xA0000), (CURRENT, 0x20040), (GRID, 0x40040), (other_table, 0x20040)] {
            assert!(bound_temporal(&mem, key, record, |_| panic!("unrelated record"))?.is_none());
        }
        mem.put_u64(0x20028, 0x20040)?;
        mem.put_u64(mem.g(TEMPORAL_TABLE) + 0x40, 0)?;
        assert!(bound_temporal(&mem, CURRENT, 0x20040, |_| panic!("missing pair"))?.is_none());
        Ok(())
    }

    #[test]
    fn mesh_exposure_uses_the_selected_lease_across_ring_rotation() -> Result<()> {
        let mut mem = fixture()?;
        let key = draws::SlotKey { stage: 0, dword: 82, ..CURRENT };
        let held: chokes::Lease = std::sync::Arc::new(());
        for backing in [0x20000usize, 0x30000] {
            let record = backing + 0x40;
            mem.put_u64(backing + 0x28, record as u64)?;
            for current in [0, 1] {
                mem.put_u32(mem.g(RING_INDEX), current)?;
                let root = |size| RootBacking {
                    buffer: vk::Buffer::from_raw(1),
                    base: 0x200,
                    size,
                    generation: 18,
                    lease: held.clone(),
                };
                let binding = selected_exposure(&mem, key, record, |row| {
                    assert_eq!(row, backing);
                    Ok(Some(root(16)))
                })?;
                let Some(chokes::NativeBinding::Buffer { offset, range, lease, .. }) = binding else {
                    panic!("expected selected mesh exposure buffer")
                };
                assert_eq!((offset, range), (0x200, 16));
                assert!(std::sync::Arc::ptr_eq(&lease, &held));
                assert!(selected_exposure(&mem, key, record, |_| Ok(Some(root(8)))).is_err());
                assert!(selected_exposure(&mem, key, record, |_| Ok(None))?.is_none());
            }
        }
        Ok(())
    }

    #[test]
    fn mesh_exposure_rejects_overrides_and_incomplete_pairs_before_acquiring() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u32(mem.g(RING_INDEX), 0)?;
        let no_lookup = |_: usize| -> Result<Option<RootBacking>> { panic!("unexpected root lookup") };
        for record in [0, 0x20040, 0xA0000, 0x30040, 0xB0000] {
            assert!(selected_exposure(&mem, CURRENT, record, no_lookup)?.is_none());
        }
        mem.put_u64(0x20028, 0x20040)?;
        for key in [GRID, draws::SlotKey { table: draws::Table::B, ..CURRENT }] {
            assert!(selected_exposure(&mem, key, 0x20040, no_lookup)?.is_none());
        }
        mem.put_u64(mem.g(TEMPORAL_TABLE) + 0x40, 0)?;
        assert!(selected_exposure(&mem, CURRENT, 0x20040, no_lookup)?.is_none());
        Ok(())
    }

    #[test]
    fn inline_root_precedes_view_and_retains_slab_window_and_lease() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u32(mem.g(RING_INDEX), 1)?;
        mem.put_u64(0x30028, 0x30040)?;
        let Some(Selection::Guest(input)) = source(&mem, CURRENT)? else {
            panic!("expected ring row")
        };
        let held: chokes::Lease = std::sync::Arc::new(());
        let binding = lookup(
            &input,
            |backing| {
                assert_eq!(backing, 0x30000);
                Ok(Some(RootBacking {
                    buffer: vk::Buffer::from_raw(1),
                    base: 0x200,
                    size: 0xF0,
                    generation: 7,
                    lease: held.clone(),
                }))
            },
            |_| panic!("inline record already owned by the root"),
        )?
        .unwrap();
        assert!(validate(&binding, 0xF0).is_ok());
        assert!(validate(&binding, 0xF4).is_err());
        let chokes::NativeBinding::Buffer {
            offset,
            range,
            lease,
            ..
        } = binding
        else {
            panic!("expected shared buffer root");
        };
        assert_eq!((offset, range), (0x200, 0xF0));
        assert!(std::sync::Arc::ptr_eq(&lease, &held));
        Ok(())
    }

    #[test]
    fn only_a_missing_inline_root_tries_the_view_and_errors_propagate() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u64(0x40028, 0x40040)?;
        let Some(Selection::Guest(input)) = source(&mem, GRID)? else {
            panic!("expected guest grid")
        };
        let error = lookup(
            &input,
            |_| bail!("root error"),
            |_| panic!("root error must propagate"),
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "root error");
        let tried_root = std::cell::Cell::new(false);
        let error = lookup(
            &input,
            |root| {
                assert_eq!(root, 0x40000);
                tried_root.set(true);
                Ok(None)
            },
            |view| {
                assert!(tried_root.get());
                assert_eq!(view, 0x40040);
                bail!("view error")
            },
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "view error");
        Ok(())
    }

    #[test]
    fn override_uses_only_its_own_record() -> Result<()> {
        let mem = fixture()?;
        for key in [CURRENT, GRID] {
            let Some(Selection::Guest(input)) = source(&mem, key)? else {
                panic!("expected override")
            };
            let result = lookup(
                &input,
                |_| panic!("override cannot use the original root"),
                |view| {
                    assert_eq!(view, input.record);
                    Ok(None)
                },
            )?;
            assert!(result.is_none());
        }
        Ok(())
    }

    #[test]
    fn checks_buffer_coverage_before_binding() {
        let window = |offset, range, shader_offset| chokes::NativeBinding::Buffer {
            owner: "shared model test",
            buffer: vk::Buffer::from_raw(1),
            offset,
            range,
            shader_offset,
            element_stride: None,
            format: None,
            lease: std::sync::Arc::new(()),
        };
        for size in [8, 0xF0] {
            assert!(validate(&window(16, size, 0), size).is_ok());
            assert!(validate(&window(16, size - 1, 0), size).is_err());
            assert!(validate(&window(u64::MAX - 1, size, 0), size).is_err());
            assert!(validate(&window(16, size, 4), size).is_err());
        }
    }
}
