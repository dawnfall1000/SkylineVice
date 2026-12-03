//! Visual constants for the SkylineVice overlay.
//!
//! Style source: the user's own first-party ReScaleFrame overlay, `ui/overlay` in
//! `external/ReScaleFrame` (MIT): its dark sheet palette, 18/15.5/13/11.5 pt type scale, 12 pt
//! control radii, 48 pt touch targets, 540 pt sheet with header, status strip, tab rail and
//! footer. The values below are a re-statement of that look for SkylineVice's own panel;
//! no RSF code is used or linked.

use egui::{Color32, Context};

pub const TEXT: Color32 = Color32::from_rgb(0xee, 0xf1, 0xf4);
pub const SECTION: Color32 = Color32::from_rgb(0xd6, 0xdb, 0xe1);
/// Detail that is true but not load bearing.
pub const MUTED: Color32 = Color32::from_rgb(0xa9, 0xb1, 0xbc);
pub const DISABLED: Color32 = Color32::from_rgb(0x5d, 0x65, 0x70);
pub const GREY_DOT: Color32 = Color32::from_rgb(0x5a, 0x62, 0x6e);
pub const LINE: Color32 = Color32::from_rgb(0x23, 0x28, 0x31);

/// Sheet background (translucent) and its border.
pub const SHEET: Color32 = Color32::from_rgba_premultiplied(15, 17, 21, 242);
pub const SHEET_LINE: Color32 = Color32::from_rgb(0x2a, 0x30, 0x39);
/// Recessed areas: value boxes, segmented-control wells, graphs.
pub const WELL: Color32 = Color32::from_rgb(0x0b, 0x0d, 0x11);
pub const WELL_LINE: Color32 = Color32::from_rgb(0x26, 0x2c, 0x35);
pub const BUTTON: Color32 = Color32::from_rgb(0x1d, 0x22, 0x2b);
pub const BUTTON_LINE: Color32 = Color32::from_rgb(0x2e, 0x35, 0x40);
pub const PRESSED: Color32 = Color32::from_rgb(0x2a, 0x31, 0x3c);
pub const TAB_ON: Color32 = Color32::from_rgb(0x22, 0x32, 0x4a);

/// Confirmed / healthy.
pub const BLUE: Color32 = Color32::from_rgb(0x4f, 0xa8, 0xff);
pub const BLUE_TEXT: Color32 = Color32::from_rgb(0x8c, 0xc4, 0xff);
pub const SELECTED: Color32 = Color32::from_rgb(0x2b, 0x5b, 0x94);
pub const SELECTED_DIM: Color32 = Color32::from_rgb(0x26, 0x33, 0x45);
pub const SWITCH_ON: Color32 = Color32::from_rgb(0x3d, 0x8f, 0xe6);
pub const SWITCH_OFF: Color32 = Color32::from_rgb(0x35, 0x3c, 0x47);
pub const KNOB: Color32 = Color32::from_rgb(0xcf, 0xd5, 0xdc);

/// Something to read before believing the rest of the panel.
pub const AMBER: Color32 = Color32::from_rgb(0xf5, 0xc8, 0x62);
pub const AMBER_DOT: Color32 = Color32::from_rgb(0xf0, 0xb4, 0x3c);
pub const AMBER_FILL: Color32 = Color32::from_rgb(0x4a, 0x3a, 0x14);
pub const AMBER_TEXT: Color32 = Color32::from_rgb(0xff, 0xe2, 0xa3);
pub const WARN_FILL: Color32 = Color32::from_rgb(0x2e, 0x25, 0x10);
pub const WARN_LINE: Color32 = Color32::from_rgb(0x6b, 0x54, 0x20);
pub const GOOD: Color32 = Color32::from_rgb(0x7f, 0xd9, 0x9a);

// Metrics, in points.
pub const TARGET: f32 = 48.0;
pub const SHEET_WIDTH: f32 = 540.0;
pub const MARGIN: f32 = 12.0;
pub const HEADER: f32 = 64.0;
pub const STRIP: f32 = 76.0;
pub const FOOTER: f32 = 44.0;
pub const RAIL: f32 = 84.0;
pub const SHEET_RADIUS: f32 = 18.0;
pub const CONTROL_RADIUS: f32 = 12.0;

// Type scale.
pub const FONT_TITLE: f32 = 18.0;
pub const FONT_ROW: f32 = 15.5;
pub const FONT_HEADING: f32 = 13.5;
pub const FONT_NOTE: f32 = 13.0;
pub const FONT_TAB: f32 = 11.5;
pub const FONT_CELL_LABEL: f32 = 10.5;
pub const FONT_CELL_VALUE: f32 = 15.0;
pub const FONT_MONO: f32 = 14.0;

/// egui style used by every SkylineVice overlay frame.
pub fn apply(ctx: &Context) {
    ctx.options_mut(|options| {
        options.max_passes = std::num::NonZeroUsize::new(1).expect("1 is not zero");
        // A finger wobbles more than a mouse.
        options.input_options.max_click_dist = 12.0;
    });
    ctx.all_styles_mut(|style| {
        style.visuals = egui::Visuals::dark();
        style.interaction.selectable_labels = false;
        style.visuals.selection.bg_fill = SWITCH_ON;
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x2e, 0x35, 0x40);
        style.visuals.widgets.inactive.fg_stroke.color = Color32::WHITE;
        style.visuals.widgets.hovered.fg_stroke.color = Color32::WHITE;
        style.visuals.widgets.active.fg_stroke.color = Color32::WHITE;
        style.spacing.slider_rail_height = 8.0;
        style.spacing.scroll.bar_width = 8.0;
    });
}
