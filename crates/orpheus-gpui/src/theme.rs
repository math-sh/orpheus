//! Design tokens from `design/tokens.css` and `design/README.md`.
//! Dark theme only; amber (`TURN`) is reserved strictly for "your turn".

use gpui::{App, Hsla, SharedString, rgb, rgba};

pub const BG: u32 = 0x0a0a0a;
pub const S1: u32 = 0x111111;
pub const S2: u32 = 0x171717;
pub const S3: u32 = 0x202020;
pub const SUNKEN: u32 = 0x080808;
pub const LINE: u32 = 0x262626;
pub const LINE2: u32 = 0x3a3a3a;

pub const TEXT: u32 = 0xededed;
pub const MUTED: u32 = 0xa1a1a1;
pub const FAINT: u32 = 0x8a8a8a;
pub const CODE: u32 = 0xd4d4d4;

pub const TURN: u32 = 0xff8a3d;
pub const TURN_INK: u32 = 0x1a0d00;
pub const DONE: u32 = 0x5fd38d;
pub const DEL: u32 = 0xf87171;
pub const DEL_INK: u32 = 0x1f0505;

pub fn bg() -> Hsla {
    rgb(BG).into()
}
pub fn s1() -> Hsla {
    rgb(S1).into()
}
pub fn s2() -> Hsla {
    rgb(S2).into()
}
pub fn s3() -> Hsla {
    rgb(S3).into()
}
pub fn sunken() -> Hsla {
    rgb(SUNKEN).into()
}
pub fn line() -> Hsla {
    rgb(LINE).into()
}
pub fn line2() -> Hsla {
    rgb(LINE2).into()
}
pub fn text() -> Hsla {
    rgb(TEXT).into()
}
pub fn muted() -> Hsla {
    rgb(MUTED).into()
}
pub fn faint() -> Hsla {
    rgb(FAINT).into()
}
pub fn code() -> Hsla {
    rgb(CODE).into()
}
pub fn turn() -> Hsla {
    rgb(TURN).into()
}
pub fn turn_soft() -> Hsla {
    rgba(0xff8a3d1f).into()
}
pub fn turn_ink() -> Hsla {
    rgb(TURN_INK).into()
}
pub fn done() -> Hsla {
    rgb(DONE).into()
}
pub fn done_soft() -> Hsla {
    rgba(0x5fd38d17).into()
}
pub fn del() -> Hsla {
    rgb(DEL).into()
}
pub fn del_soft() -> Hsla {
    rgba(0xf8717117).into()
}
pub fn del_ink() -> Hsla {
    rgb(DEL_INK).into()
}
pub fn scrim() -> Hsla {
    rgba(0x030303b8).into()
}

/// Picks the best available sans and mono families from the system font list.
#[derive(Clone)]
pub struct Fonts {
    pub sans: SharedString,
    pub mono: SharedString,
}

impl gpui::Global for Fonts {}

pub fn init_fonts(cx: &mut App) {
    let available = cx.text_system().all_font_names();
    let has = |name: &str| available.iter().any(|f| f.eq_ignore_ascii_case(name));

    let sans = ["Instrument Sans", "Inter", "Noto Sans", ".SystemUIFont"]
        .into_iter()
        .find(|n| *n == ".SystemUIFont" || has(n))
        .unwrap_or(".SystemUIFont");

    let mono = [
        "JetBrains Mono",
        "JetBrainsMono Nerd Font Mono",
        "JetBrainsMonoNL Nerd Font Mono",
        "IBM Plex Mono",
        "DejaVu Sans Mono",
        "Menlo",
        "Consolas",
        "monospace",
    ]
    .into_iter()
    .find(|n| *n == "monospace" || has(n))
    .unwrap_or("monospace");

    cx.set_global(Fonts {
        sans: SharedString::from(sans),
        mono: SharedString::from(mono),
    });
}

pub fn font_sans(cx: &App) -> SharedString {
    cx.global::<Fonts>().sans.clone()
}

pub fn font_mono(cx: &App) -> SharedString {
    cx.global::<Fonts>().mono.clone()
}
