//! Row 180's shadowZCM warmup requires a real wrapper and usable selector rows.
//! This bridge never publishes an effect or claims that the recipe ran.

use crate::startup_output::startup_row180_passtables::skylinevice_row180_passtables_is_effect;

const OWNER_RETURN_RVA: usize = 0x064e_89ab;

fn disposition(
    image: usize,
    caller: usize,
    wrapper: usize,
    effect: usize,
    is_native: impl FnOnce(usize, usize) -> u32,
) -> u32 {
    if image == 0 || caller.checked_sub(image) != Some(OWNER_RETURN_RVA) {
        return 0;
    }
    if wrapper == 0 {
        return 1;
    }
    if effect == 0 {
        return 2;
    }
    if is_native(image, effect) != 0 {
        return 3;
    }
    0
}

/// Returns zero for stock replay; other results identify a missing wrapper,
/// missing effect, or an owned effect whose shadowZCM rows are not lowered.
/// Operands are snapshots; this bridge does not dereference guest pointers.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_p5_shadowzcm_guard(
    image: usize,
    caller: usize,
    wrapper: usize,
    effect: usize,
) -> u32 {
    let status = disposition(image, caller, wrapper, effect, |base, addr| {
        skylinevice_row180_passtables_is_effect(base, addr)
    });
    if status != 0 {
        eprintln!(
            "SkylineVice row180 shadowZCM unavailable: reason={status} wrapper={wrapper:#x} effect={effect:#x}"
        );
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_and_failure_classes_do_not_alias_stock() {
        let image = 0x4000_0000;
        let caller = image + OWNER_RETURN_RVA;
        let no_query = |_, _| panic!("must not query pass tables");
        assert_eq!(disposition(image, caller - 0x10000, 0, 0, no_query), 0);
        assert_eq!(disposition(image, 0, 0, 0, no_query), 0);
        assert_eq!(disposition(image, caller, 0, 0, no_query), 1);
        assert_eq!(disposition(image, caller, 0x111, 0, no_query), 2);
        assert_eq!(
            disposition(image, caller, 0x111, 0x222, |i, p| {
                assert_eq!((i, p), (image, 0x222));
                1
            }),
            3
        );
        assert_eq!(disposition(image, caller, 0x111, 0x222, |_, _| 0), 0);
        assert_eq!(
            skylinevice_row180_p5_shadowzcm_guard(image, caller, 0x111, 0x222),
            0
        );
    }
}
