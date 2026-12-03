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
    assert_eq!(&title.pixels[..4], &stock[..4]);
}
