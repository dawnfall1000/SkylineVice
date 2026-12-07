//! A CPU stub of the title attachment: composite over it, don't clear it.
use std::sync::Arc;

use skylinevice_overlay_fixture::soft::Canvas;
use sv_input_remap::{ProfileSet, SharedRemap};
use sv_quality::overlay::headless::Headless;

#[test]
fn mounted_overlay_composites_only_over_covered_stub_pixels() {
    let (width, height) = (1280, 720);
    let mut ui = Headless::new(
        [width, height],
        Arc::new(SharedRemap::new(ProfileSet::default())),
    );
    let mut title = Canvas::new(width, height);
    let stock = title.pixels.clone();
    for _ in 0..3 {
        ui.frame(1.0 / 60.0, &[]);
        title.upload(ui.draw());
    }
    assert!(!ui.draw().calls.is_empty());
    title.paint(ui.draw());
    let changed = title
        .pixels
        .chunks_exact(4)
        .zip(stock.chunks_exact(4))
        .filter(|(overlay, original)| overlay != original)
        .count();
    assert!(changed > 100 && changed < (width * height) as usize);
    // (0, 0) isn't uncovered: it is the open overlay's synthetic cursor tip.
    assert_ne!(&title.pixels[..4], &stock[..4]);
    let far_corner = ((width - 1) * 4) as usize;
    assert_eq!(
        &title.pixels[far_corner..far_corner + 4],
        &stock[far_corner..far_corner + 4],
    );
    // Verify panel coverage separately from the cursor, well inside the sheet.
    let sheet = ((32 * width + 32) * 4) as usize;
    assert_ne!(&title.pixels[sheet..sheet + 4], &stock[sheet..sheet + 4]);

    ui.closed = true;
    ui.frame(1.0 / 60.0, &[]);
    assert!(ui.draw().calls.is_empty());
    let mut next = Canvas::new(width, height).with_textures_of(&title);
    next.draw(ui.draw());
    assert!(next.pixels == stock, "closed overlay changed the title frame");
}
