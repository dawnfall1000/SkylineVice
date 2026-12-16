//! Constructor-proved CPU inputs for native world proxies. No guest virtual
//! function, renderer body, renderer TLS, or console context is invoked here.
//!
//! These are input producers, not a complete slot-6 renderer owner. In particular
//! a selected resource key still needs the two native resource consumers and a
//! companion still needs its native pre/body/post operation. Never count either
//! lookup as GPU work. Source: retail 028ACBE5..028ACFDD, 06733030,
//! 06738BD0, 0673A640, 01182F8B..01183421, 0637D208..0637D236.

use anyhow::{Context, Result, bail, ensure};

use super::title_mem::TitleMemory;

const RESOURCE_FLAGS: usize = 0x123;
const RESOURCE_HANDLE: usize = 0x100;
const RECORD_TABLE: u32 = 0x0E75_8058;
const RECORD_STRIDE: u32 = 0x0E75_8060;
const RECORD_OCCUPIED: u32 = 0x0E75_8078;
const EMBEDDED_TABLE: u32 = 0x0E79_9668;
const EMBEDDED_STRIDE: u32 = 0x0E79_9670;
const RESOURCE_TYPE: u32 = 0x0C15_01D4;
const RESOURCE_EXTENSION_VTABLE: u32 = 0x0A1C_60E0;
const RESOURCE_TYPE_GETTER: u32 = 0x0673_A640;
const ROPE_BASE_VTABLE: u32 = 0x0A34_CE18;
const ROPE_VARIANT_VTABLE: u32 = 0x0A34_CE98;

fn at(base: usize, offset: usize) -> Result<usize> {
    ensure!(base != 0, "world proxy: missing native source object");
    base.checked_add(offset)
        .context("world proxy: source address overflow")
}

fn ptr(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    usize::try_from(mem.u64_at(at(base, offset)?)?).context("world proxy: pointer width")
}

/// The exact full-width resource key; zero from a matching extension is a real
/// override, not an instruction to fall back to the record's +60 value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ResourceIdentity {
    pub record: usize,
    pub key: u64,
    pub override_payload: Option<usize>,
}

/// Read the resource choice of 028AC9A0 only when its original flag gate takes
/// this branch. Caller holds the title record/extension publication alive and
/// stable for the entire lookup. The live memory reader alone is not a lease.
///
/// Unknown payload types are a named native-input frontier, NOT a selector miss.
/// The heterogeneous list calls type getters in source order; skipping an
/// unclassified node would incorrectly accept a later duplicate extension.
pub(crate) fn resource_identity(
    mem: &dyn TitleMemory,
    proxy: usize,
) -> Result<Option<ResourceIdentity>> {
    let flags = mem.u32_at(at(proxy, RESOURCE_FLAGS)?)?;
    if flags & 0x0280_0000 == 0 {
        return Ok(None);
    }
    let record = resource_record(mem, proxy)?;
    resource_with_extension(mem, record, flags)
}

// 06348A0D..6D uses the same occupied table and the base key, even
// when 028AC9A0 would subsequently choose a resource extension.
pub(super) fn caster_key(mem: &dyn TitleMemory, proxy: usize) -> Result<Option<u64>> {
    if mem.u32_at(at(proxy, RESOURCE_FLAGS)?)? & 0x0080_0000 == 0 {
        return Ok(None);
    }
    let record = resource_record(mem, proxy)?;
    Ok(Some(if record == 0 {
        0
    } else {
        mem.u64_at(at(record, 0x60)?)?
    }))
}

// 06350E56..0EAC reads the base key unconditionally, without the
// 06348A0D resource flag and without the extension lookup.
pub(super) fn transient_key(mem: &dyn TitleMemory, proxy: usize) -> Result<u64> {
    let record = resource_record(mem, proxy)?;
    if record == 0 { Ok(0) } else { mem.u64_at(at(record, 0x60)?) }
}

/// 063433F7..0634349F selects the embedded owner and its +18 drawable.
/// The cold checks at 0634366B..8A lead to INT41 on invalid record state.
pub(crate) fn embedded_drawable(
    mem: &dyn TitleMemory,
    proxy: usize,
    tls: usize,
) -> Result<Option<(usize, usize)>> {
    let record = resource_record(mem, proxy)?;
    if record == 0 {
        return Ok(None);
    }
    let flags = mem.u16_at(at(record, 0x84)?)?;
    ensure!(
        flags & 7 == 1,
        "world proxy 06343448: embedded record {record:#x} has invalid kind ({flags:#x})"
    );
    if flags & 8 == 0 {
        let gate = tls.checked_sub(0x420).context("world proxy: missing embedded TLS")?;
        ensure!(
            mem.u8_at(gate)? != 0,
            "world proxy 0634366B: embedded record {record:#x} requires TLS override"
        );
    }
    let handle = mem.u32_at(at(record, 0x58)?)? & 0x003F_FFFF;
    ensure!(handle != 0x003F_FFFF, "world proxy 0634346B: embedded handle sentinel");
    let stride = mem.u32_at(mem.global(EMBEDDED_STRIDE))?;
    let offset = handle.wrapping_mul(stride) as usize;
    let owner = ptr(mem, mem.global_ptr(EMBEDDED_TABLE)?, offset)?;
    ensure!(owner != 0, "world proxy 0634349F: null embedded owner for {handle:#x}");
    let drawable = ptr(mem, owner, 0x18)?;
    Ok((drawable != 0).then_some((owner, drawable)))
}

/// 00324443..00324479 and 0032601C..0032603B select a model only after
/// an ordered positive comparison. The caller handles the separate +25 gate.
pub(crate) fn embedded_model(
    mem: &dyn TitleMemory,
    owner: usize,
    drawable: usize,
    block: usize,
) -> Result<Option<usize>> {
    if drawable == 0 {
        return Ok(None);
    }
    let value = mem.f32_at(at(drawable, 0x2C)?)?;
    if value.is_nan() || value <= 0.0 {
        let members = mem.u16_at(at(owner, 0x34)?)? as i16;
        ensure!(
            members <= 0,
            "world proxy 00326768: embedded child traversal required for {members} members"
        );
        return Ok(None);
    }
    if mem.u8_at(at(block, 0x24)?)? != 0 {
        let index = mem.u16_at(at(owner, 0xD8)?)?;
        if index != u16::MAX {
            return Ok(Some(at(drawable, usize::from(index) * 0x110)?));
        }
    }
    Ok(Some(drawable))
}

/// 00324479..00324533. The first matching key ends only its record's
/// search. A later record may still enable the table for pass zero.
pub(crate) fn embedded_uses_table(
    mem: &dyn TitleMemory,
    proxy: usize,
    block: usize,
    pass: u64,
) -> Result<bool> {
    if mem.u8_at(at(block, 0x25)?)? == 0 {
        return Ok(true);
    }
    let outer = ptr(mem, proxy, 8)?;
    let list = ptr(mem, outer, 0x10)?;
    if list == 0 {
        return Ok(pass != 0);
    }
    let count = mem.u16_at(at(list, 0x18)?)?;
    if count == 0 {
        return Ok(pass != 0);
    }
    let entries = ptr(mem, list, 0x10)?;
    for i in 0..usize::from(count) {
        let entry = ptr(mem, entries, i * 8)?;
        let record = ptr(mem, ptr(mem, entry, 0)?, 0xC98)?;
        let keys = mem.u8_at(at(record, 0xB)?)?;
        if keys == 0 {
            continue;
        }
        let offset = mem.u16_at(at(record, 0x16)?)?;
        let start = at(record, 8 + usize::from(offset))?;
        for j in 0..usize::from(keys) {
            let pair = at(start, j * 8)?;
            let key = mem.u32_at(pair)?;
            if key & !3 == 0xA18F_B8B8 {
                if key & 3 == 0 && mem.u32_at(at(pair, 4)?)? != u32::MAX {
                    return Ok(true);
                }
                break;
            }
        }
    }
    Ok(pass != 0)
}

fn resource_record(mem: &dyn TitleMemory, proxy: usize) -> Result<usize> {
    let encoded = mem.u32_at(at(proxy, RESOURCE_HANDLE)?)? & 0x003F_FFFF;
    // Stock maps this sentinel to FFFFFFFF before its unchecked bitmap read.
    // It is not a valid native registry entry and cannot be treated as a miss.
    ensure!(
        encoded != 0x003F_FFFF,
        "world proxy 028AC9A0: resource handle sentinel has no native record proof"
    );
    let occupied = mem.global_ptr(RECORD_OCCUPIED)?;
    ensure!(
        occupied != 0,
        "world proxy: resource occupancy publication absent"
    );
    let live = mem.u8_at(at(occupied, (encoded >> 3) as usize)?)? & (1u8 << (encoded & 7)) != 0;
    let table = if live {
        mem.global_ptr(RECORD_TABLE)?
    } else {
        0
    };
    let record = if table != 0 {
        // 028ACC37 IMUL is 32-bit; widening before multiplying changes the ABI.
        let stride = mem.u32_at(mem.global(RECORD_STRIDE))?;
        let offset = encoded.wrapping_mul(stride) as usize;
        ptr(mem, table, offset)?
    } else {
        0
    };
    Ok(record)
}

fn resource_with_extension(
    mem: &dyn TitleMemory,
    record: usize,
    flags: u32,
) -> Result<Option<ResourceIdentity>> {
    let mut result = ResourceIdentity {
        record,
        key: if record != 0 {
            mem.u64_at(at(record, 0x60)?)?
        } else {
            0
        },
        override_payload: None,
    };
    if flags & 0x0200_0000 == 0 {
        return Ok(Some(result));
    }
    let kind = mem.u32_at(mem.global(RESOURCE_TYPE))?;
    if kind > 0x3D {
        return Ok(Some(result));
    }
    // Stock dereferences this record on the gated path. Absence is an invalid
    // producer join, not evidence that the typed extension lookup missed.
    ensure!(
        record != 0,
        "world proxy 028ACFD0: gated resource override has no live record"
    );
    let mask = mem.u32_at(at(record, 0x18 + 4 * (kind >> 5) as usize)?)?;
    if mask & (1u32 << (kind & 31)) == 0 {
        return Ok(Some(result));
    }
    let node = ptr(mem, record, 0x10)?;
    if node != 0 {
        let payload = ptr(mem, node, 0)?;
        let vptr = ptr(mem, payload, 0)?;
        ensure!(
            vptr == mem.global(RESOURCE_EXTENSION_VTABLE),
            "world proxy 028ACFD0: unjoined extension vptr {vptr:#x}"
        );
        let getter = ptr(mem, vptr, 0x10)?;
        if getter != mem.global(RESOURCE_TYPE_GETTER) {
            bail!(
                "world proxy 028ACFD0: unjoined extension vptr {vptr:#x}, type getter {getter:#x}"
            );
        }
        // 06733030 publishes this address point; 0673A640 returns the same
        // RESOURCE_TYPE global. 06738BD0 writes exactly source+10 -> payload+8.
        result.key = mem.u64_at(at(payload, 8)?)?;
        result.override_payload = Some(payload);
        return Ok(Some(result));
    }
    Ok(Some(result))
}

/// Source row selected by the attached rope-config object, not by proxy type or
/// constructor defaults. No unchecked +50 vcall and no row-zero fallback.
pub(crate) fn attached_config_row(mem: &dyn TitleMemory, proxy: usize) -> Result<i32> {
    let config = ptr(mem, proxy, 0x150)?;
    let vptr = ptr(mem, config, 0)?;
    if vptr == mem.global(ROPE_BASE_VTABLE) {
        // 030CC420 -> 0A34CE18, slot +50 -> 00011550 (xor eax,eax; ret).
        Ok(0)
    } else if vptr == mem.global(ROPE_VARIANT_VTABLE) {
        // 03820BE0 -> 0A34CE98, slot +50 -> 0617AFC0.
        Ok(1 + i32::from(mem.u8_at(at(config, 0x70)?)?))
    } else {
        bail!("world proxy 0637D224: unjoined attached config vptr {vptr:#x}")
    }
}

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::*;

    const PROXY: usize = 0x20000;
    const RECORD: usize = 0x30000;
    const BITMAP: usize = 0x40000;
    const TABLE: usize = 0x50000;
    const NODE: usize = 0x60000;
    const PAYLOAD: usize = 0x70000;

    fn fixture(flags: u32) -> FakeMemory {
        let mut m = FakeMemory::default();
        m.put_u32(PROXY + RESOURCE_FLAGS, flags).unwrap();
        m.put_u32(PROXY + RESOURCE_HANDLE, 9).unwrap();
        m.put_u64(m.g(RECORD_OCCUPIED), BITMAP as u64).unwrap();
        m.put_u8(BITMAP + 1, 2).unwrap();
        m.put_u64(m.g(RECORD_TABLE), TABLE as u64).unwrap();
        m.put_u32(m.g(RECORD_STRIDE), 16).unwrap();
        m.put_u64(TABLE + 9 * 16, RECORD as u64).unwrap();
        m.put_u64(RECORD + 0x60, 0x1122_3344_5566_7788).unwrap();
        m.put_u32(m.g(RESOURCE_TYPE), 0x30).unwrap();
        m.put_u32(RECORD + 0x1C, 1 << 16).unwrap();
        m.put_u64(RECORD + 0x10, NODE as u64).unwrap();
        m.put_u64(NODE, PAYLOAD as u64).unwrap();
        m.put_u64(PAYLOAD, m.g(RESOURCE_EXTENSION_VTABLE) as u64)
            .unwrap();
        m.put_u64(
            m.g(RESOURCE_EXTENSION_VTABLE) + 0x10,
            m.g(RESOURCE_TYPE_GETTER) as u64,
        )
        .unwrap();
        m
    }

    #[test]
    fn embedded_model_requires_positive_drawable_before_block_selection() {
        let mut m = FakeMemory::default();
        assert_eq!(embedded_model(&m, 0, 0, 0).unwrap(), None);
        for value in [f32::NAN, -1.0, -0.0, 0.0] {
            m.put_f32(PAYLOAD + 0x2C, value).unwrap();
            for count in [0, 0xFFFF] {
                m.put_u32(NODE + 0x34, count).unwrap();
                assert_eq!(embedded_model(&m, NODE, PAYLOAD, 0).unwrap(), None);
            }
            m.put_u32(NODE + 0x34, 3).unwrap();
            let err = embedded_model(&m, NODE, PAYLOAD, 0).unwrap_err();
            assert!(err.to_string().contains("3 members"));
        }
    }

    #[test]
    fn embedded_table_gate_and_empty_list_fallback() {
        let mut m = FakeMemory::default();
        m.put_u8(BITMAP + 0x25, 0).unwrap();
        assert!(embedded_uses_table(&m, 0, BITMAP, 0).unwrap());
        m.put_u8(BITMAP + 0x25, 1).unwrap();
        m.put_u64(PROXY + 8, NODE as u64).unwrap();
        m.put_u64(NODE + 0x10, 0).unwrap();
        assert!(!embedded_uses_table(&m, PROXY, BITMAP, 0).unwrap());
        assert!(embedded_uses_table(&m, PROXY, BITMAP, 1 << 40).unwrap());
        m.put_u64(NODE + 0x10, u64::MAX).unwrap();
        assert!(embedded_uses_table(&m, PROXY, BITMAP, 1).is_err());
    }

    #[test]
    fn embedded_table_first_match_stops_only_the_current_record() {
        let mut m = FakeMemory::default();
        m.put_u8(BITMAP + 0x25, 1).unwrap();
        m.put_u64(PROXY + 8, NODE as u64).unwrap();
        m.put_u64(NODE + 0x10, PAYLOAD as u64).unwrap();
        m.put_u64(PAYLOAD + 0x10, TABLE as u64).unwrap();
        m.put_u32(PAYLOAD + 0x18, 1).unwrap();
        for i in 0..2 {
            let entry = TABLE + 0x100 + i * 8;
            let object = TABLE + 0x1000 * (i + 1);
            let record = RECORD + i * 0x100;
            m.put_u64(TABLE + i * 8, entry as u64).unwrap();
            m.put_u64(entry, object as u64).unwrap();
            m.put_u64(object + 0xC98, record as u64).unwrap();
            m.put_u8(record + 0xB, 2).unwrap();
            m.put_u32(record + 0x16, 0x20).unwrap();
            m.put_u32(record + 0x28, 0x1234).unwrap();
            m.put_u32(record + 0x30, 0xA18F_B8B8).unwrap();
            m.put_u32(record + 0x34, 0).unwrap();
        }
        assert!(embedded_uses_table(&m, PROXY, BITMAP, 0).unwrap());
        m.put_u32(RECORD + 0x28, 0xA18F_B8B9).unwrap();
        assert!(!embedded_uses_table(&m, PROXY, BITMAP, 0).unwrap());
        m.put_u32(RECORD + 0x28, 0xA18F_B8B8).unwrap();
        m.put_u32(RECORD + 0x2C, u32::MAX).unwrap();
        assert!(!embedded_uses_table(&m, PROXY, BITMAP, 0).unwrap());
        assert!(embedded_uses_table(&m, PROXY, BITMAP, 1).unwrap());
        m.put_u32(PAYLOAD + 0x18, 2).unwrap();
        assert!(embedded_uses_table(&m, PROXY, BITMAP, 0).unwrap());
    }

    #[test]
    fn embedded_model_uses_only_block_24_and_non_sentinel_owner_index() {
        let mut m = FakeMemory::default();
        m.put_f32(PAYLOAD + 0x2C, 1.0).unwrap();
        m.put_u8(PROXY + 0x24, 0).unwrap();
        m.put_u8(PROXY + 0x25, 1).unwrap();
        assert_eq!(embedded_model(&m, 0, PAYLOAD, PROXY).unwrap(), Some(PAYLOAD));
        m.put_u8(PROXY + 0x24, 0x80).unwrap();
        m.put_u8(PROXY + 0x25, 0).unwrap();
        m.put_u32(NODE + 0xD8, 0xFFFF).unwrap();
        assert_eq!(embedded_model(&m, NODE, PAYLOAD, PROXY).unwrap(), Some(PAYLOAD));
        m.put_u32(NODE + 0xD8, 0xFFFF_0003).unwrap();
        assert_eq!(
            embedded_model(&m, NODE, PAYLOAD, PROXY).unwrap(),
            Some(PAYLOAD + 3 * 0x110)
        );
    }

    fn embedded_fixture() -> FakeMemory {
        let mut m = fixture(0);
        m.put_u32(RECORD + 0x84, 0xFF09).unwrap();
        m.put_u32(RECORD + 0x58, 0xFFC0_0002).unwrap();
        m.put_u32(m.g(EMBEDDED_STRIDE), 0x8000_0008).unwrap();
        m.put_u64(m.g(EMBEDDED_TABLE), TABLE as u64).unwrap();
        m.put_u64(TABLE + 16, NODE as u64).unwrap();
        m.put_u64(NODE + 0x18, PAYLOAD as u64).unwrap();
        m
    }

    #[test]
    fn embedded_masks_handle_wraps_stride_and_short_circuits_tls() {
        let mut m = embedded_fixture();
        let expected = Some((NODE, PAYLOAD));
        assert_eq!(embedded_drawable(&m, PROXY, 0).unwrap(), expected);
        let tls = 0x80000;
        m.put_u32(RECORD + 0x84, 1).unwrap();
        m.put_u8(tls - 0x420, 0).unwrap();
        assert!(embedded_drawable(&m, PROXY, tls).is_err());
        m.put_u8(tls - 0x420, 0x80).unwrap();
        assert_eq!(embedded_drawable(&m, PROXY, tls).unwrap(), expected);
        m.put_u32(RECORD + 0x84, 0x0B).unwrap();
        assert!(embedded_drawable(&m, PROXY, tls).is_err());
    }

    #[test]
    fn embedded_distinguishes_absent_record_and_drawable_from_invalid_owner() {
        let mut m = embedded_fixture();
        m.put_u64(NODE + 0x18, 0).unwrap();
        assert_eq!(embedded_drawable(&m, PROXY, 0).unwrap(), None);
        m.put_u64(TABLE + 16, 0).unwrap();
        assert!(embedded_drawable(&m, PROXY, 0).is_err());
        m.put_u32(RECORD + 0x58, u32::MAX).unwrap();
        assert!(embedded_drawable(&m, PROXY, 0).unwrap_err().to_string().contains("sentinel"));
        m.put_u8(BITMAP + 1, 0).unwrap();
        assert_eq!(embedded_drawable(&m, PROXY, 0).unwrap(), None);
    }

    #[test]
    fn original_gate_and_base_identity_do_not_read_extensions() {
        let m = FakeMemory::default();
        assert_eq!(resource_identity(&m, PROXY).unwrap(), None);
        let m = fixture(0x0080_0000);
        assert_eq!(
            resource_identity(&m, PROXY).unwrap().unwrap(),
            ResourceIdentity {
                record: RECORD,
                key: 0x1122_3344_5566_7788,
                override_payload: None,
            }
        );
    }

    #[test]
    fn caster_key_distinguishes_unselected_from_zero_and_ignores_extensions() {
        let mut m = fixture(0x0200_0000);
        assert_eq!(caster_key(&m, PROXY).unwrap(), None);
        m.put_u32(PROXY + RESOURCE_FLAGS, 0x0280_0000).unwrap();
        m.put_u64(PAYLOAD + 8, 0).unwrap();
        assert_eq!(caster_key(&m, PROXY).unwrap(), Some(0x1122_3344_5566_7788));
        m.put_u8(BITMAP + 1, 0).unwrap();
        assert_eq!(caster_key(&m, PROXY).unwrap(), Some(0));
    }

    #[test]
    fn extension_zero_overrides_nonzero_base_and_first_duplicate_wins() {
        let mut m = fixture(0x0200_0000);
        m.put_u64(PAYLOAD + 8, 0).unwrap();
        m.put_u64(NODE + 8, (NODE + 0x100) as u64).unwrap();
        m.put_u64(NODE + 0x100, (PAYLOAD + 0x100) as u64).unwrap();
        m.put_u64(PAYLOAD + 0x100, m.g(RESOURCE_EXTENSION_VTABLE) as u64)
            .unwrap();
        m.put_u64(PAYLOAD + 0x108, u64::MAX).unwrap();
        let selected = resource_identity(&m, PROXY).unwrap().unwrap();
        assert_eq!(
            (selected.key, selected.override_payload),
            (0, Some(PAYLOAD))
        );
    }

    #[test]
    fn unmatched_bitmap_retains_base_but_unknown_earlier_node_is_not_a_miss() {
        let mut m = fixture(0x0200_0000);
        m.put_u32(RECORD + 0x1C, 0).unwrap();
        assert_eq!(
            resource_identity(&m, PROXY).unwrap().unwrap().key,
            0x1122_3344_5566_7788
        );
        m.put_u32(RECORD + 0x1C, 1 << 16).unwrap();
        m.put_u64(PAYLOAD, 0xDEAD_0000).unwrap();
        assert!(
            resource_identity(&m, PROXY)
                .unwrap_err()
                .to_string()
                .contains("028ACFD0")
        );
    }

    #[test]
    fn gated_missing_record_is_not_a_legitimate_extension_miss() {
        let mut m = fixture(0x0200_0000);
        m.put_u8(BITMAP + 1, 0).unwrap();
        assert!(
            resource_identity(&m, PROXY)
                .unwrap_err()
                .to_string()
                .contains("no live record")
        );
        m.put_u32(PROXY + RESOURCE_FLAGS, 0x0080_0000).unwrap();
        assert_eq!(resource_identity(&m, PROXY).unwrap().unwrap().key, 0);
    }

    #[test]
    fn registry_stride_is_u32_wrapping_not_usize_multiplication() {
        let mut m = fixture(0x0080_0000);
        m.put_u32(PROXY + RESOURCE_HANDLE, 2).unwrap();
        m.put_u8(BITMAP, 4).unwrap();
        m.put_u32(m.g(RECORD_STRIDE), 0x8000_0008).unwrap();
        m.put_u64(TABLE + 16, RECORD as u64).unwrap();
        assert_eq!(
            resource_identity(&m, PROXY).unwrap().unwrap().record,
            RECORD
        );
    }

    #[test]
    fn sentinel_type_limit_null_head_and_modified_getter_are_not_conflated() {
        let mut m = fixture(0x0200_0000);
        m.put_u32(PROXY + RESOURCE_HANDLE, 0x3F_FFFF).unwrap();
        assert!(
            resource_identity(&m, PROXY)
                .unwrap_err()
                .to_string()
                .contains("sentinel")
        );
        m.put_u32(PROXY + RESOURCE_HANDLE, 9).unwrap();
        m.put_u32(m.g(RESOURCE_TYPE), 0x3E).unwrap();
        assert_eq!(
            resource_identity(&m, PROXY)
                .unwrap()
                .unwrap()
                .override_payload,
            None
        );
        m.put_u32(m.g(RESOURCE_TYPE), 0x30).unwrap();
        m.put_u64(RECORD + 0x10, 0).unwrap();
        assert_eq!(
            resource_identity(&m, PROXY).unwrap().unwrap().key,
            0x1122_3344_5566_7788
        );
        m.put_u64(RECORD + 0x10, NODE as u64).unwrap();
        m.put_u64(m.g(RESOURCE_EXTENSION_VTABLE) + 0x10, 0xDEAD_0000)
            .unwrap();
        assert!(
            resource_identity(&m, PROXY)
                .unwrap_err()
                .to_string()
                .contains("type getter")
        );
    }

    #[test]
    fn rope_variant_reads_live_row_byte_and_never_defaults_unknown_configs() {
        let mut m = FakeMemory::default();
        let config = 0x80000;
        m.put_u64(PROXY + 0x150, config as u64).unwrap();
        m.put_u64(config, m.g(ROPE_BASE_VTABLE) as u64).unwrap();
        assert_eq!(attached_config_row(&m, PROXY).unwrap(), 0);
        m.put_u64(config, m.g(ROPE_VARIANT_VTABLE) as u64).unwrap();
        m.put_u8(config + 0x70, 255).unwrap();
        assert_eq!(attached_config_row(&m, PROXY).unwrap(), 256);
        m.put_u64(config, 0xDEAD_0000).unwrap();
        assert!(
            attached_config_row(&m, PROXY)
                .unwrap_err()
                .to_string()
                .contains("0637D224")
        );
    }
}
