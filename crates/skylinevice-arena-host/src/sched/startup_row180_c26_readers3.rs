//! C26 operand handoff to the engine sampled-semantic binder and the original
//! untracked access continuations. These paths never create console records.

use crate::startup_row180_c26::skylinevice_row180_c26_binding;

/// 0: exact stock replay; 1: focused refusal; 2: untracked access arm;
/// for the sampled semantic site, a larger word is an opaque reader token.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_c26_reader3(image: usize, site: u32) -> usize {
    let (selector, access_only) = match site {
        0x0649_1FAC => (0x062F_E0A7, false), // LUT sampled identity
        0x02D7_4551 => (0x062F_E0A7, true),  // LUT legacy descriptor access record
        0x0647_68ED => (0x0647_6AAA, true),  // cube legacy descriptor access record
        _ => return 1,
    };
    let word = unsafe { skylinevice_row180_c26_binding(image, selector, 0) };
    if word > 1 && access_only {
        2
    } else {
        word
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_bank_replays_exact_readers_and_other_sites_are_refused() {
        for site in [0x0649_1FAC, 0x02D7_4551, 0x0647_68ED] {
            assert_eq!(unsafe { skylinevice_row180_c26_reader3(1, site) }, 0);
        }
        assert_eq!(unsafe { skylinevice_row180_c26_reader3(1, 0x0647_2E5D) }, 1);
    }
}
