//! GPU-free contracts of the r425 terrain VT owner (block cuts of 0354A0F0).
use super::*;

#[test]
fn magenta_clear_colour_is_the_exact_bc1_block() {
    // 0643D8A0 keyed clear colour 09ABCB70 = (1, 0, 1, 1).
    let block = bc1_constant_block([1.0, 0.0, 1.0, 1.0]).unwrap();
    assert_eq!(block, [0x1F, 0xF8, 0x1F, 0xF8, 0, 0, 0, 0]);
    // Decode: color0 = color1 (3-colour mode); index 0 selects color0 = RGB565 0xF81F = (255, 0, 255).
    let c0 = u16::from_le_bytes([block[0], block[1]]);
    let expand = |v: u16, bits: u32| ((u32::from(v) * 255 + ((1 << bits) - 1) / 2) / ((1 << bits) - 1)) as u8;
    assert_eq!((expand(c0 >> 11, 5), expand((c0 >> 5) & 63, 6), expand(c0 & 31, 5)), (255, 0, 255));
    assert_eq!(u32::from_le_bytes(block[4..8].try_into().unwrap()), 0, "all 16 indices select color0");
}

#[test]
fn bc1_constant_block_refuses_inexact_or_translucent_colours() {
    assert!(bc1_constant_block([0.5, 0.0, 1.0, 1.0]).is_err());
    assert!(bc1_constant_block([1.0, 0.0, 1.0, 0.5]).is_err());
    assert_eq!(bc1_constant_block([0.0, 0.0, 0.0, 1.0]).unwrap(), [0; 8]);
}

#[test]
fn warmup_fills_n_by_n_cells_of_264() {
    assert_eq!(warmup_fill_extent(1320, 1320), Some([1320, 1320]));
    assert_eq!(warmup_fill_extent(528, 528), Some([528, 528]));
    // N comes from the width only; a shorter atlas is clipped to its height.
    assert_eq!(warmup_fill_extent(1320, 792), Some([1320, 792]));
    assert_eq!(warmup_fill_extent(200, 1320), None);
}

#[test]
fn ring_state_normalizes_an_older_epoch_and_keeps_the_current_one() {
    // Tagged state of epoch 1, slot 2.
    assert_eq!(ring_slot(0x8000_0012, 2, 1), (2, None));
    // Older epoch: next slot (3 % 3 = 0) through one CAS (0354E6C0..E6E0).
    assert_eq!(ring_slot(0x8000_0012, 2, 2), (0, Some((0x8000_0012, 0))));
    // Untagged state (after a CAS): its low nibble.
    assert_eq!(ring_slot(1, 2, 9), (1, None));
    // Single-slot ring (flags & 8): always slot 0 after a CAS.
    assert_eq!(ring_slot(0x8000_0010, 8, 2), (0, Some((0x8000_0010, 0))));
    assert_eq!(ring_state(2, 7), 0x8000_0072);
}

#[test]
fn lock_keeps_the_cursor_until_the_next_slot_is_two_serials_old() {
    // Serial 10: ready means odd and 2*10 - stamp + 1 >= 6, i.e. stamp <= 15.
    assert_eq!(lock_cursor([15, 17, 21], 0, 0, 10, false).unwrap(), (0, true));
    // Serial 12: slot 1 (17) is ready and newer than slot 0; slot 2 (25) is fresh.
    assert_eq!(lock_cursor([15, 17, 25], 0, 0, 12, false).unwrap(), (1, true));
    // Secondary thread (age 4): slot 1 (17) is ready at serial 10.
    assert_eq!(lock_cursor([15, 17, 21], 0, 0, 10, true).unwrap(), (1, true));
}

#[test]
fn lock_success_falls_back_to_flag_2_for_never_stamped_slots() {
    assert_eq!(lock_cursor([0, 0, 0], 0, 0, 3, false).unwrap(), (0, false));
    // The terrain grid shell has flags 2 (`startup_row181_grid_roots.rs` SHELL_FLAGS).
    assert_eq!(lock_cursor([0, 0, 0], 0, 2, 3, false).unwrap(), (0, true));
    assert!(lock_cursor([0, 0, 0], 0, 8, 3, false).is_err(), "single-slot path is refused, not guessed");
}

#[test]
fn lock_cursor_wraps_like_0133cdc7() {
    // Cursor >= -6: the slot index restarts from cursor % 3 (= 1 for 2^32 - 3).
    assert_eq!(lock_cursor([21, 23, 25], 0xFFFF_FFFD, 2, 20, false).unwrap(), (2, true));
}

#[test]
fn empty_request_set_is_a_zero_grid_with_count_zero() {
    // 0354B0D7 reads the count at grid[511] (0C36C264); 0354E7C6 reads requests from grid[0..].
    assert_eq!(GRID_CPU + 511 * 4, 0x0C36_C264);
    assert_eq!(GRID_BYTES, 512 * 4);
}

#[test]
fn batch_addresses_follow_the_i_block() {
    let image = 0x1000_0000;
    // 0354D6CD..D6FB: rax = 0x808 * [E6B6FEC]; batch = C35A0B0 + rax + 0x14288.
    assert_eq!(batch_address(image, true, 1), image + 0x10000 + 0x0C35_A0B0 + 0x14288 + 0x808);
    // 0354E104..E12E: rax = 0x1008 * [C36C324]; batch = C35A0B0 + rax + 0x12278.
    assert_eq!(batch_address(image, false, 1), image + 0x10000 + 0x0C35_A0B0 + 0x12278 + 0x1008);
}
