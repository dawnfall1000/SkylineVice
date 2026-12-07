//! SR (Stochastic Reflections) master-enable option for the retail menu milestone.
//!
//! The title has no user or capability option for SR. Its only master enable is
//! `byte_B3F3DD4`, written exactly once by `DeclareRetailSrDenoisingEffects`
//! (ELF 06325480) as `mov word [B3F3DD4], 0x0101` at 063254DF. The immediate's
//! low byte lives at ELF 063254E6 (PE RVA 063354E6). Every SR entry point and the
//! resource creator `sub_63263F0` test `cmp byte [B3F3DD4], 1` first, so storing
//! 0 there skips SR resource creation and every SR pass. `B3F3DD5` stays 1.
//!
//! This module is the single published source of the option. The installer
//! (`attach_ps5_sr_enable.py`) parses `SR_ENABLED_DEFAULT` below (or the
//! `SKYLINEVICE_SR_ENABLED` override at attach time) and writes the one byte.
//! Nothing here touches Vulkan, the BVH owner or the eight SR recipe guards;
//! see `target/handoff-sr-enable.md` for the audit, the companion gates and the
//! sites that still fail with SR off.
#![allow(dead_code)]

/// Menu milestone default: SR off. Flip to `true` once the RT owner is wired;
/// the same byte then keeps the stock value 1.
pub(crate) const SR_ENABLED_DEFAULT: bool = false;

/// Attach-time override. Accepts `0/1/true/false/on/off`, case-insensitive.
pub(crate) const SR_ENABLED_ENV: &str = "SKYLINEVICE_SR_ENABLED";

/// ELF VA of the immediate byte inside `mov word [B3F3DD4], 0x0101`.
#[allow(dead_code)]
pub(crate) static SR_MASTER_ENABLE_IMMEDIATE_VA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SrEnableMasterEnableImmediate"));
/// ELF VA of `byte_B3F3DD4` itself, the cell the immediate initializes.
#[allow(dead_code)]
pub(crate) static SR_MASTER_ENABLE_CELL_VA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SrEnableSrGlobal2"));
/// PE RVA = ELF VA + 0x10000.
pub(crate) const PE_SHIFT: u32 = 0x1_0000;

/// Stock immediate, and the byte to store for a given option.
pub(crate) const STOCK_IMMEDIATE: u8 = 0x01;

pub(crate) const fn master_enable_immediate(enabled: bool) -> u8 {
    if enabled { STOCK_IMMEDIATE } else { 0x00 }
}

pub(crate) fn parse_option(value: Option<&str>) -> Result<bool, String> {
    match value.map(|v| v.trim().to_ascii_lowercase()) {
        None => Ok(SR_ENABLED_DEFAULT),
        Some(v) if v.is_empty() => Ok(SR_ENABLED_DEFAULT),
        Some(v) => match v.as_str() {
            "1" | "true" | "on" | "yes" => Ok(true),
            "0" | "false" | "off" | "no" => Ok(false),
            other => Err(format!("{SR_ENABLED_ENV}: unrecognised value {other:?}")),
        },
    }
}

/// The option as the runtime and the installer both see it.
pub(crate) fn sr_enabled() -> bool {
    parse_option(std::env::var(SR_ENABLED_ENV).ok().as_deref()).unwrap_or(SR_ENABLED_DEFAULT)
}

/// Runtime cross-check for a later RT owner: given the byte actually present in
/// the staged image at `SR_MASTER_ENABLE_IMMEDIATE_VA + PE_SHIFT`, verify it
/// matches the option. A mismatch means the staged PE was built with a
/// different option than the runtime is running with.
pub(crate) fn check_staged_immediate(byte: u8, enabled: bool) -> Result<(), String> {
    let want = master_enable_immediate(enabled);
    if byte == want {
        Ok(())
    } else {
        Err(format!(
            "SR master-enable immediate is {byte:#04x} but the option expects {want:#04x}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_off_for_the_menu_milestone() {
        assert!(!SR_ENABLED_DEFAULT);
        assert_eq!(parse_option(None), Ok(false));
        assert_eq!(master_enable_immediate(SR_ENABLED_DEFAULT), 0);
    }

    #[test]
    fn option_values() {
        for on in ["1", "true", "ON", " yes "] {
            assert_eq!(parse_option(Some(on)), Ok(true), "{on}");
        }
        for off in ["0", "false", "Off", "no"] {
            assert_eq!(parse_option(Some(off)), Ok(false), "{off}");
        }
        assert_eq!(parse_option(Some("")), Ok(SR_ENABLED_DEFAULT));
        assert!(parse_option(Some("maybe")).is_err());
    }

    #[test]
    fn immediate_matches_the_stock_store() {
        // mov word [rip+disp], 0x0101: low byte is B3F3DD4, high byte B3F3DD5.
        assert_eq!(master_enable_immediate(true), 0x01);
        assert_eq!(master_enable_immediate(false), 0x00);
        assert_eq!(*SR_MASTER_ENABLE_IMMEDIATE_VA, sv_core::sym!("SrEnableSrSite1") + 7);
        assert_eq!(check_staged_immediate(0x00, false), Ok(()));
        assert_eq!(check_staged_immediate(0x01, true), Ok(()));
        assert!(check_staged_immediate(0x01, false).is_err());
    }
}
