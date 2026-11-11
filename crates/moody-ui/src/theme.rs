//! Colours. Flat, quiet chrome; colour belongs to the content (DESIGN §17). These become
//! a tokens file with the theme work in M2.

use eframe::egui::Color32;

pub const BG: Color32 = Color32::from_rgb(0x13, 0x14, 0x1a);
pub const PANEL: Color32 = Color32::from_rgb(0x1b, 0x1d, 0x25);
pub const LANE: Color32 = Color32::from_rgb(0x18, 0x1a, 0x21);
pub const LINE: Color32 = Color32::from_rgb(0x2d, 0x30, 0x3c);
pub const TEXT: Color32 = Color32::from_rgb(0xe9, 0xea, 0xf1);
pub const DIM: Color32 = Color32::from_rgb(0xa3, 0xa7, 0xb9);
pub const FAINT: Color32 = Color32::from_rgb(0x5a, 0x5e, 0x70);
pub const ACCENT: Color32 = Color32::from_rgb(0xf4, 0xb6, 0x3f);
pub const MUTED: Color32 = Color32::from_rgb(0xe0, 0x6c, 0x5a);
pub const SOLO: Color32 = Color32::from_rgb(0xe3, 0xbd, 0x55);
pub const ARMED: Color32 = Color32::from_rgb(0xe5, 0x48, 0x4d);

/// Track colours, handed out in order to new tracks.
pub const PALETTE: [[u8; 3]; 6] =
    [[0xf0, 0x87, 0x6a], [0x6a, 0xa9, 0xf2], [0xe3, 0xbd, 0x55], [0xa6, 0x90, 0xf2], [0x56, 0xc7, 0xb6], [0xe8, 0x89, 0xb6]];

/// `colour` laid over `over` at `amount` opacity.
pub fn tint(colour: [u8; 3], amount: f32, over: Color32) -> Color32 {
    let mix = |a: u8, b: u8| (a as f32 * amount + b as f32 * (1.0 - amount)) as u8;
    Color32::from_rgb(mix(colour[0], over.r()), mix(colour[1], over.g()), mix(colour[2], over.b()))
}
