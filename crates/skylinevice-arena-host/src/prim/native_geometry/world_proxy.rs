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
