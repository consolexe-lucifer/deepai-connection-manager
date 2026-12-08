//! Design tokens (logical pixels) for the compact Liquid Glass surface.

use crate::ui::paint::argb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub mode: Mode,
    pub text: u32,
    pub text_secondary: u32,
    pub text_tertiary: u32,
    pub hairline: u32,
    pub card: u32,
    pub card_hover: u32,
    pub card_border: u32,
    pub field: u32,
    pub field_border: u32,
    pub field_focus: u32,
    pub accent: u32,
    pub success: u32,
    pub error: u32,
    pub warning: u32,
    pub neutral: u32,
    pub primary_from: u32,
    pub primary_to: u32,
    pub primary_text: u32,
    pub ghost_text: u32,
    pub hover_ghost: u32,
    pub icon_button: u32,
    pub icon_button_hover: u32,
    pub scrim: u32,
    pub sheet: u32,
    pub shadow: f32,
    pub panel_top: [f32; 4],
    pub panel_bottom: [f32; 4],
    pub panel_border: u32,
}

pub fn light() -> Palette {
    Palette {
        mode: Mode::Light,
        text: argb(0x14, 0x17, 0x1C, 255),
        text_secondary: argb(0x5E, 0x67, 0x75, 255),
        text_tertiary: argb(0x8B, 0x93, 0xA0, 255),
        hairline: argb(0x14, 0x17, 0x1C, 22),
        card: argb(255, 255, 255, 150),
        card_hover: argb(255, 255, 255, 220),
        card_border: argb(0x14, 0x17, 0x1C, 16),
        field: argb(255, 255, 255, 210),
        field_border: argb(0x14, 0x17, 0x1C, 34),
        field_focus: argb(0x1F, 0x8F, 0x6F, 255),
        accent: argb(0x17, 0x77, 0x4A, 255),
        success: argb(0x17, 0x77, 0x46, 255),
        error: argb(0xB2, 0x34, 0x34, 255),
        warning: argb(0x9A, 0x67, 0x00, 255),
        neutral: argb(0x8B, 0x93, 0xA0, 255),
        primary_from: argb(0x1B, 0x20, 0x28, 255),
        primary_to: argb(0x11, 0x14, 0x18, 255),
        primary_text: argb(255, 255, 255, 255),
        ghost_text: argb(0x3A, 0x42, 0x4E, 255),
        hover_ghost: argb(0x14, 0x17, 0x1C, 16),
        icon_button: argb(0x14, 0x17, 0x1C, 20),
        icon_button_hover: argb(0x14, 0x17, 0x1C, 42),
        scrim: argb(0x0B, 0x0D, 0x10, 96),
        sheet: argb(0xFC, 0xFD, 0xFF, 255),
        shadow: 0.5,
        panel_top: [255.0, 255.0, 255.0, 0.945],
        panel_bottom: [0xF2 as f32, 0xF4 as f32, 0xF7 as f32, 0.965],
        panel_border: argb(0x14, 0x17, 0x1C, 34),
    }
}

pub fn dark() -> Palette {
    Palette {
        mode: Mode::Dark,
        text: argb(0xF2, 0xF4, 0xF8, 255),
        text_secondary: argb(0xA9, 0xB2, 0xBF, 255),
        text_tertiary: argb(0x7C, 0x86, 0x95, 255),
        hairline: argb(0xFF, 0xFF, 0xFF, 20),
        card: argb(255, 255, 255, 15),
        card_hover: argb(255, 255, 255, 28),
        card_border: argb(255, 255, 255, 12),
        field: argb(255, 255, 255, 14),
        field_border: argb(255, 255, 255, 30),
        field_focus: argb(0x6F, 0xE3, 0xC4, 255),
        accent: argb(0x5F, 0xD7, 0x9A, 255),
        success: argb(0x5F, 0xD7, 0x9A, 255),
        error: argb(0xFF, 0x6B, 0x6B, 255),
        warning: argb(0xE8, 0xB9, 0x4E, 255),
        neutral: argb(0x7C, 0x86, 0x95, 255),
        primary_from: argb(0xFB, 0xFC, 0xFE, 255),
        primary_to: argb(0xE6, 0xEA, 0xF0, 255),
        primary_text: argb(0x0D, 0x11, 0x16, 255),
        ghost_text: argb(0xD5, 0xDB, 0xE4, 255),
        hover_ghost: argb(255, 255, 255, 18),
        icon_button: argb(255, 255, 255, 20),
        icon_button_hover: argb(255, 255, 255, 44),
        scrim: argb(0x00, 0x00, 0x00, 140),
        sheet: argb(0x1A, 0x1F, 0x27, 255),
        shadow: 0.75,
        panel_top: [0x24 as f32, 0x29 as f32, 0x33 as f32, 0.955],
        panel_bottom: [0x0E as f32, 0x11 as f32, 0x16 as f32, 0.975],
        panel_border: argb(255, 255, 255, 28),
    }
}

impl Palette {
    pub fn for_mode(mode: Mode) -> Self {
        match mode {
            Mode::Light => light(),
            Mode::Dark => dark(),
        }
    }

    pub fn with_alpha(color: u32, alpha: f32) -> u32 {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
        (color & 0x00FF_FFFF) | (a << 24)
    }

    pub fn is_dark(&self) -> bool {
        self.mode == Mode::Dark
    }
}
