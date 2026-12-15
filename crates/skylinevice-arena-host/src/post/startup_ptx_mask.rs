//! The CS1124 mask and the later per-emitter dispatch walk use the same
//! handle generations, but only the first walk tests the mask enable word.
use crate::native_geometry::title_mem::{TitleMemory, tls};
use anyhow::{Context, Result, ensure};

const LANE_OWNER: u32 = 0x0E79_1228;
const LISTS: u32 = 0x0CDC_6930;

// Use the checked title-memory path for the indirect inputs of this GPU pass.
fn read<const N: usize>(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<[u8; N]> {
    ensure!(base != 0, "null particle emitter input at +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("particle emitter address overflow")?;
    address
        .checked_add(N)
        .context("particle emitter span overflow")?;
    let mut bytes = [0; N];
    m.read_gpu_input(address, &mut bytes)?;
    Ok(bytes)
}

fn pointer(m: &dyn TitleMemory, cell: u32) -> Result<usize> {
    Ok(usize::from_le_bytes(read(m, m.global(cell), 0)?))
}

fn is_worker(m: &dyn TitleMemory, tls: usize) -> Result<bool> {
    let flags = tls
        .checked_sub(tls::THREAD_FLAGS)
        .context("missing particle TLS")?;
    Ok(read::<1>(m, flags, 0)?[0] & 6 != 0)
}

enum Kind {
    System,
    Emitter,
}

fn resolve(m: &dyn TitleMemory, handle: u32, worker: bool, kind: Kind) -> Result<Option<usize>> {
    let generation = (handle >> 16) as u16;
    if generation == 0 {
        return Ok(None);
    }
    let (mask, registry, records, present, pending, stride) = match kind {
        Kind::System => (0xffff, 0x0E77_DFA0, 0x0E77_DFB8, 0x440, 0x480, 0x10a0),
        Kind::Emitter if handle & 0x8000 != 0 => {
            (0x7fff, 0x0E77_DFB0, 0x0E77_DFC8, 0x440, 0x480, 0x60f0)
        }
        Kind::Emitter => (0x7fff, 0x0E77_DFA8, 0x0E77_DFC0, 0x880, 0x900, 0x580),
    };
    let id = (handle & mask) as usize;
    let table = pointer(m, registry)?;
    if u16::from_le_bytes(read(m, table, 2 * id)?) != generation {
        return Ok(None);
    }
    let word = (id >> 6) * 8;
    let bit = 1u64 << (id & 63);
    if u64::from_le_bytes(read(m, table, present + word)?) & bit == 0
        || (!worker && u64::from_le_bytes(read(m, table, pending + word)?) & bit != 0)
    {
        return Ok(None);
    }
    let base = pointer(m, records)?;
    if base == 0 && id == 0 {
        return Ok(None);
    }
    ensure!(base != 0, "missing particle records for handle {handle:#x}");
    let record = base
        .checked_add(id * stride)
        .context("particle record overflow")?;
    Ok(Some(record))
}

// Both emitter walks at 02645011 and 026451F1 share these registries.
pub(crate) fn cascade_emitter(
    m: &dyn TitleMemory,
    tls: usize,
    handle: u32,
) -> Result<Option<usize>> {
    resolve(m, handle, is_worker(m, tls)?, Kind::Emitter)
}

// 06451B46 supplies the manager to 0260D3F0. The lane holds packed u32
// system handles, with no paired emitter or mask predicate on this walk.
pub(crate) fn cascade_systems(m: &dyn TitleMemory, tls: usize) -> Result<(u8, u32, Vec<usize>)> {
    let manager = pointer(m, 0x0E79_96F8)?;
    let lane = read::<1>(m, pointer(m, LANE_OWNER)?, 1)?[0];
    let offset = usize::from(lane) * 16;
    let count = u32::from_le_bytes(read(m, manager, 0x2974c + offset)?);
    let mut systems = Vec::new();
    if count != 0 {
        let entries = usize::from_le_bytes(read(m, manager, 0x29750 + offset)?);
        let worker = is_worker(m, tls)?;
        for i in 0..count as usize {
            let handle = u32::from_le_bytes(read(m, entries, i * 4)?);
            if let Some(record) = resolve(m, handle, worker, Kind::System)? {
                systems.push(record);
            }
        }
    }
    Ok((lane, count, systems))
}

// 08210F27..35 reloads the lane before tint. The branch at 082110E2 is signed.
pub(super) fn loop_count(m: &dyn TitleMemory) -> Result<i32> {
    let lane = usize::from(read::<1>(m, pointer(m, LANE_OWNER)?, 1)?[0]);
    Ok(i32::from_le_bytes(read(m, m.global(LISTS), lane * 16 + 4)?))
}

// Both 00B7DE57 and 08211376 resolve pairs in list order.
pub(super) fn pairs(m: &dyn TitleMemory, tls: usize, count: i32) -> Result<Vec<(usize, usize)>> {
    let mut result = Vec::new();
    if count <= 0 {
        return Ok(result);
    }
    let lane = usize::from(read::<1>(m, pointer(m, LANE_OWNER)?, 1)?[0]);
    let entries = usize::from_le_bytes(read(m, m.global(LISTS), lane * 16 + 8)?);
    let worker = is_worker(m, tls)?;
    for i in 0..count as usize {
        let system = u32::from_le_bytes(read(m, entries, i * 8)?);
        let Some(system) = resolve(m, system, worker, Kind::System)? else {
            continue;
        };
        let emitter = u32::from_le_bytes(read(m, entries, i * 8 + 4)?);
        let Some(emitter) = resolve(m, emitter, worker, Kind::Emitter)? else {
            continue;
        };
        result.push((system, emitter));
    }
    Ok(result)
}

pub(super) fn selected(
    m: &dyn TitleMemory,
    tls: usize,
    count: i32,
) -> Result<Vec<(usize, usize, u8, bool)>> {
    let mut result = Vec::new();
    for (system, emitter) in pairs(m, tls, count)? {
        let def = usize::from_le_bytes(read(m, emitter, 0x80)?);
        if read::<1>(m, def, 0x411)?[0] == 0 {
            if read::<1>(m, def, 0x413)?[0] & 2 != 0 || read::<1>(m, emitter, 0x374)?[0] != 0 {
                result.push((system, emitter, 3, false));
            }
            continue;
        }
        let flags = u32::from_le_bytes(read(m, def, 0x180)?);
        let force = if flags & (1 << 28) != 0 {
            // The component array is dense. Rank bit 28 by its lower set bits.
            let rank = (flags & 0x0fff_ffff).count_ones() as usize;
            let array = usize::from_le_bytes(read(m, def, 0x188)?);
            let component = usize::from_le_bytes(read(m, array, rank * 8)?);
            component != 0 && u32::from_le_bytes(read(m, component, 0x54)?) == 1
        } else {
            false
        };
        result.push((system, emitter, if force { 5 } else { 4 }, force));
    }
    Ok(result)
}

// 08210BA8..08210D49 builds the 64-byte CS1124 emitter mask.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Groups {
    Direct(u32),
    // Byte offset in the CS1124-produced CDC6A40 argument buffer.
    Indirect(u32),
}

#[cfg(test)]
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Dispatch {
    pub system: usize,
    pub emitter: usize,
    pub selector: u8,
    pub viewport: u8,
    pub groups: Groups,
}

// 00B80126 and 08211A6E share the same count and slot sources.
// Only the viewport branch can force a single direct workgroup.
pub(crate) fn groups(
    m: &dyn TitleMemory,
    emitter: usize,
    indirect: bool,
    force: bool,
) -> Result<Option<Groups>> {
    let groups = if indirect {
        let lane = usize::from(read::<1>(m, pointer(m, LANE_OWNER)?, 1)?[0]);
        let slot = u32::from_le_bytes(read(m, emitter, 0x2dc + lane * 128)?);
        if slot == 0xffff {
            return Ok(None);
        }
        ensure!(
            slot < 512,
            "particle indirect slot {slot} outside CS1124 argument bank"
        );
        Groups::Indirect(slot * 32)
    } else {
        let index = i32::from_le_bytes(read(m, m.global(0x0ABC_77F8), 0)?);
        let address = emitter
            .checked_add(0x380)
            .and_then(|a| a.checked_add_signed(index as isize * 4))
            .context("particle count overflow")?;
        let particles = u32::from_le_bytes(read(m, address, 0)?);
        let x = if force {
            1
        } else {
            particles.wrapping_add(63) >> 6
        };
        if x == 0 {
            return Ok(None);
        }
        Groups::Direct(x)
    };
    Ok(Some(groups))
}

pub(super) fn enabled_views(
    m: &dyn TitleMemory,
    emitter: usize,
    selector: u8,
) -> Result<[bool; 3]> {
    let def = usize::from_le_bytes(read(m, emitter, 0x80)?);
    Ok([
        selector != 3,
        read::<1>(m, emitter, 0x374)?[0] == 1,
        read::<1>(m, def, 0x413)?[0] & 2 != 0,
    ])
}

#[cfg(test)]
// 082118B6..08211B06. The two optional views share the dispatch shape,
// but each selects its own output and its own per-view constant row.
pub(super) fn dispatches(m: &dyn TitleMemory, tls: usize, count: i32) -> Result<Vec<Dispatch>> {
    let mut out = Vec::new();
    for (system, emitter, selector, force) in selected(m, tls, count)? {
        let views = enabled_views(m, emitter, selector)?;
        let indirect = u32::from_le_bytes(read(m, emitter, 0x370)?) != 0;
        for (viewport, enabled) in views.into_iter().enumerate() {
            if !enabled {
                continue;
            }
            let Some(groups) = groups(m, emitter, indirect, force)? else {
                continue;
            };
            out.push(Dispatch {
                system,
                emitter,
                selector,
                viewport: viewport as u8,
                groups,
            });
        }
    }
    Ok(out)
}

pub(crate) fn select(m: &dyn TitleMemory, tls: usize) -> Result<[u32; 16]> {
    let mut mask = [0; 16];
    let lane = usize::from(read::<1>(m, pointer(m, LANE_OWNER)?, 1)?[0]);
    let list = m
        .global(LISTS)
        .checked_add(lane * 16)
        .context("particle list overflow")?;
    let count = u32::from_le_bytes(read(m, list, 4)?);
    if count == 0 {
        return Ok(mask);
    }
    let entries = usize::from_le_bytes(read(m, list, 8)?);
    let worker = is_worker(m, tls)?;
    for i in 0..count as usize {
        let handle = u32::from_le_bytes(read(m, entries, i * 8 + 4)?);
        let Some(record) = resolve(m, handle, worker, Kind::Emitter)? else {
            continue;
        };
        if u32::from_le_bytes(read(m, record, 0x370)?) != 1 {
            continue;
        }
        let slot = u32::from_le_bytes(read(m, record, 0x2dc + lane * 128)?);
        if slot != 0xffff {
            let word = mask.get_mut((slot >> 5) as usize).with_context(|| {
                format!("particle emitter {handle:#x} slot {slot} exceeds CS1124 mask")
            })?;
            *word |= 1u32 << (slot & 31);
        }
    }
    Ok(mask)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x20000;
    const TABLE: usize = 0x30000;
    const RECORD: usize = 0x50000 + 65 * 0x580;

    fn list(handles: &[u32]) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(LANE_OWNER), 0x10000)?;
        m.put_u8(0x10001, 1)?;
        m.put_u32(m.g(LISTS) + 20, handles.len() as u32)?;
        m.put_u64(m.g(LISTS) + 24, 0x11000)?;
        for (i, &handle) in handles.iter().enumerate() {
            m.put_u32(0x11004 + 8 * i, handle)?;
        }
        m.put_u64(m.g(0x0E77_DFA8), TABLE as u64)?;
        m.put_u64(m.g(0x0E77_DFC0), 0x50000)?;
        m.write(TABLE + 130, &7u16.to_le_bytes())?;
        m.put_u64(TABLE + 0x888, 2)?;
        m.put_u32(RECORD + 0x370, 1)?;
        m.put_u32(RECORD + 0x35c, 31)?;
        Ok(m)
    }

    const SYSTEMS: usize = 0x100000;
    const SYSTEM: usize = SYSTEMS + 2 * 0x10a0;
    const DEF: usize = 0x80000;

    fn pairs(handles: &[u32]) -> Result<FakeMemory> {
        let mut m = list(handles)?;
        m.put_u64(m.g(0x0E77_DFA0), 0x90000)?;
        m.put_u64(m.g(0x0E77_DFB8), SYSTEMS as u64)?;
        m.write(0x90004, &3u16.to_le_bytes())?;
        m.put_u64(0x90440, 4)?;
        for i in 0..handles.len() {
            m.put_u32(0x11000 + i * 8, 0x30002)?;
        }
        m.put_u64(RECORD + 0x80, DEF as u64)?;
        Ok(m)
    }

    #[test]
    fn cascade_systems_empty_lane_needs_no_tls_or_entries() -> Result<()> {
        let mut m = list(&[])?;
        m.put_u64(m.g(0x0E79_96F8), 0x200000)?;
        m.put_u32(0x22974c, 1)?;
        m.put_u32(0x22975c, 0)?;
        assert_eq!(cascade_systems(&m, 0)?, (1, 0, vec![]));
        m.put_u32(0x22975c, 1)?;
        assert!(cascade_systems(&m, TLS).is_err());
        Ok(())
    }

    #[test]
    fn cascade_systems_preserve_handle_order_and_worker_visibility() -> Result<()> {
        let mut m = pairs(&[])?;
        m.put_u64(m.g(0x0E79_96F8), 0x200000)?;
        m.put_u32(0x22975c, 4)?;
        m.put_u64(0x229760, 0x12000)?;
        for (i, handle) in [0x30002, 0x40002, 0x30001, 0x30002].into_iter().enumerate() {
            m.put_u32(0x12000 + i * 4, handle)?;
        }
        m.write(0x90002, &3u16.to_le_bytes())?;
        m.put_u64(0x90440, 6)?;
        m.put_u64(0x90480, 2)?;
        assert_eq!(cascade_systems(&m, TLS)?, (1, 4, vec![SYSTEM, SYSTEM]));
        m.put_u8(TLS - tls::THREAD_FLAGS, 2)?;
        assert_eq!(
            cascade_systems(&m, TLS)?,
            (1, 4, vec![SYSTEM, SYSTEMS + 0x10a0, SYSTEM])
        );
        Ok(())
    }

    #[test]
    fn second_walk_uses_signed_count_and_preserves_pair_order() -> Result<()> {
        assert!(selected(&FakeMemory::default(), 0, -1)?.is_empty());
        assert!(selected(&FakeMemory::default(), 0, 0)?.is_empty());
        let mut m = pairs(&[0x70041, 0x70041, 0x70041, 0x70041, 0x80041])?;
        m.put_u32(0x11008, 0x40002)?; // stale system
        m.put_u32(0x11010, 0x38002)?; // system id includes bit 15
        m.write(0xa0004, &3u16.to_le_bytes())?;
        m.put_u64(0x91440, 4)?;
        m.put_u8(DEF + 0x413, 2)?;
        m.put_u32(RECORD + 0x370, 0)?;
        assert_eq!(select(&m, TLS)?, [0; 16]);
        let first = (SYSTEM, RECORD, 3, false);
        assert_eq!(
            selected(&m, TLS, loop_count(&m)?)?,
            vec![first, (SYSTEMS + 0x8002 * 0x10a0, RECORD, 3, false), first]
        );
        assert_eq!(selected(&m, TLS, 2)?, vec![first]);
        Ok(())
    }

    #[test]
    fn pending_system_and_emitter_override_follow_worker_route() -> Result<()> {
        let mut m = pairs(&[0x70041])?;
        assert!(selected(&m, TLS, 1)?.is_empty());
        m.put_u8(RECORD + 0x374, 1)?;
        m.put_u64(0x90480, 4)?;
        assert!(selected(&m, TLS, 1)?.is_empty());
        m.put_u8(TLS - tls::THREAD_FLAGS, 4)?;
        assert_eq!(selected(&m, TLS, 1)?, vec![(SYSTEM, RECORD, 3, false)]);
        m.put_u64(0x90440, 0)?;
        assert!(selected(&m, TLS, 1)?.is_empty());
        Ok(())
    }

    #[test]
    fn force_single_group_requires_ranked_component_mode_one() -> Result<()> {
        let mut m = pairs(&[0x70041])?;
        m.put_u8(DEF + 0x411, 1)?;
        let normal = vec![(SYSTEM, RECORD, 4, false)];
        assert_eq!(selected(&m, TLS, 1)?, normal);
        m.put_u32(DEF + 0x180, 0x9800_0001)?; // bits 0 and 27 precede bit 28
        m.put_u64(DEF + 0x188, 0x81000)?;
        assert_eq!(selected(&m, TLS, 1)?, normal);
        m.put_u64(0x81010, 0x82000)?;
        m.put_u32(0x82054, 2)?;
        assert_eq!(selected(&m, TLS, 1)?, normal);
        m.put_u32(0x82054, 1)?;
        assert_eq!(selected(&m, TLS, 1)?, vec![(SYSTEM, RECORD, 5, true)]);
        Ok(())
    }

    #[test]
    fn viewport_dispatches_use_gpu_slots_or_rounded_particle_counts() -> Result<()> {
        let mut m = pairs(&[0x70041])?;
        m.put_u8(DEF + 0x413, 2)?;
        m.put_u8(RECORD + 0x374, 1)?;
        let plan = dispatches(&m, TLS, 1)?;
        assert_eq!(plan.iter().map(|d| d.viewport).collect::<Vec<_>>(), [1, 2]);
        assert!(plan.iter().all(|d| d.groups == Groups::Indirect(31 * 32)));
        m.put_u32(RECORD + 0x35c, 0xffff)?;
        assert!(dispatches(&m, TLS, 1)?.is_empty());
        m.put_u32(RECORD + 0x35c, 512)?;
        assert!(dispatches(&m, TLS, 1).is_err());
        m.put_u32(RECORD + 0x370, 0)?;
        m.put_u8(DEF + 0x411, 1)?;
        m.put_u32(m.g(0x0ABC_77F8), 1)?;
        assert!(dispatches(&m, TLS, 1)?.is_empty());
        m.put_u32(RECORD + 0x384, 65)?;
        let plan = dispatches(&m, TLS, 1)?;
        assert_eq!(plan.len(), 3);
        assert!(plan.iter().all(|d| d.groups == Groups::Direct(2)));
        Ok(())
    }

    #[test]
    fn both_banks_lane_one_and_duplicate_entries() -> Result<()> {
        let mut m = list(&[0x70041, 0x9803f, 0x70041])?;
        m.put_u64(m.g(0x0E77_DFB0), 0x40000)?;
        m.put_u64(m.g(0x0E77_DFC8), 0x100000)?;
        m.write(0x40000 + 126, &9u16.to_le_bytes())?;
        m.put_u64(0x40440, 1 << 63)?;
        let record = 0x100000 + 63 * 0x60f0;
        m.put_u32(record + 0x370, 1)?;
        m.put_u32(record + 0x35c, 511)?;
        let mut expected = [0; 16];
        expected[0] = 1 << 31;
        expected[15] = 1 << 31;
        assert_eq!(select(&m, TLS)?, expected);
        Ok(())
    }

    #[test]
    fn pending_visibility_requires_worker_and_present_bit() -> Result<()> {
        let mut m = list(&[0x70041])?;
        m.put_u64(TABLE + 0x908, 2)?;
        assert_eq!(select(&m, TLS)?, [0; 16]);
        for flag in [2, 4] {
            m.put_u8(TLS - tls::THREAD_FLAGS, flag)?;
            assert_eq!(select(&m, TLS)?[0], 1 << 31);
        }
        m.put_u64(TABLE + 0x888, 0)?;
        assert_eq!(select(&m, TLS)?, [0; 16]);
        Ok(())
    }

    #[test]
    fn stale_inactive_and_unassigned_entries_leave_mask_clear() -> Result<()> {
        assert_eq!(select(&list(&[])?, 0)?, [0; 16]);
        assert_eq!(select(&list(&[65, 0x80041])?, TLS)?, [0; 16]);
        let mut m = list(&[0x70041])?;
        m.put_u32(RECORD + 0x370, 2)?;
        assert_eq!(select(&m, TLS)?, [0; 16]);
        m.put_u32(RECORD + 0x370, 1)?;
        m.put_u32(RECORD + 0x35c, 0xffff)?;
        assert_eq!(select(&m, TLS)?, [0; 16]);
        m.put_u32(RECORD + 0x35c, 512)?;
        assert!(select(&m, TLS).is_err());
        m.put_u64(m.g(LISTS) + 24, u64::MAX - 4)?;
        assert!(select(&m, TLS).is_err());
        Ok(())
    }
}
