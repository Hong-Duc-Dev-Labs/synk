//! Chủ đề: token sinh tự động (tokens.rs) + chủ đề đang dùng (Global) + nạp font nhúng.

mod extra;
mod tokens;
pub mod skin;
pub use tokens::*;

use gpui_kit::{px, App, Global, Pixels, Rgba, WindowAppearance};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// Chủ đề đang dùng — đổi bằng [`set_theme`], đọc bằng [`theme`].
#[derive(Clone, Copy)]
pub struct Active(pub &'static Theme);
impl Global for Active {}

pub fn init(cx: &mut App) {
    load_fonts(cx);
    cx.set_global(Choice { id: DEFAULT_ID, accent: Accent::Default });
    apply(cx);
}

/// Chủ đề của người chưa chọn gì: Studio · Tối.
pub const DEFAULT_ID: char = 'e';
/// "Theo máy": nền Studio tối hoặc sáng theo Windows.
pub const AUTO: char = 'z';
/// Màu nhấn khi chưa chọn gì (chỉ áp cho chủ đề mặc định).
pub const DEFAULT_ACCENT: u32 = 0xd7f36b;
/// Màu nhấn chọn được trong Cài đặt (theme.ts ACCENTS).
pub const ACCENTS: [u32; 8] = [DEFAULT_ACCENT, 0x32c879, 0x44bb77, 0xb8ee8a, 0xd984f7, 0x64d5f0, 0xeb947f, 0xf5ee30];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Accent {
    /// chưa chọn
    #[default]
    Default,
    /// theo màu của chủ đề
    Theme,
    Color(u32),
}

impl Accent {
    pub fn parse(s: Option<&str>) -> Self {
        match s {
            None => Self::Default,
            Some(s) => s.strip_prefix('#').and_then(|h| u32::from_str_radix(h, 16).ok()).map_or(Self::Theme, Self::Color),
        }
    }
    pub fn key(self) -> Option<String> {
        match self {
            Self::Default => None,
            Self::Theme => Some(String::new()),
            Self::Color(c) => Some(format!("#{c:06x}")),
        }
    }
    fn color(self, theme: char) -> Option<u32> {
        match self {
            Self::Default => (theme == DEFAULT_ID).then_some(DEFAULT_ACCENT),
            Self::Theme => None,
            Self::Color(c) => Some(c),
        }
    }
}

#[derive(Clone, Copy)]
struct Choice {
    id: char,
    accent: Accent,
}
impl Global for Choice {}

/// Mọi chủ đề theo thứ tự hiện trong Cài đặt.
pub fn themes() -> &'static [Theme] {
    static ALL: LazyLock<Vec<Theme>> = LazyLock::new(|| {
        let base = THEMES.iter().find(|t| t.id == DEFAULT_ID).unwrap_or(&THEMES[DEFAULT_THEME]);
        let mut all = THEMES.to_vec();
        all.extend(extra::extra(base));
        all
    });
    &ALL
}

fn base(id: char) -> Option<&'static Theme> {
    themes().iter().find(|t| t.id == id)
}

/// Chủ đề đã đổi màu nhấn; mỗi cặp chỉ dựng một lần.
fn tinted(t: &'static Theme, color: u32) -> &'static Theme {
    static MADE: LazyLock<Mutex<HashMap<(char, u32), &'static Theme>>> = LazyLock::new(Default::default);
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    made.entry((t.id, color)).or_insert_with(|| {
        let mut new = *t;
        let c = gpui_kit::rgb(color);
        new.css.ok = c;
        new.c.ok = c;
        new.cat.cpu = c;
        Box::leak(Box::new(new))
    })
}

fn apply(cx: &mut App) {
    let ch = cx.try_global::<Choice>().copied().unwrap_or(Choice { id: DEFAULT_ID, accent: Accent::Default });
    let id = if ch.id == AUTO {
        match cx.window_appearance() {
            WindowAppearance::Light | WindowAppearance::VibrantLight => 'h',
            _ => DEFAULT_ID,
        }
    } else {
        ch.id
    };
    let t = base(id).unwrap_or(&THEMES[DEFAULT_THEME]);
    let t = ch.accent.color(t.id).map_or(t, |c| tinted(t, c));
    cx.set_global(Active(t));
    cx.refresh_windows();
}

/// Lựa chọn đang lưu: (id chủ đề hoặc [`AUTO`], màu nhấn).
pub fn choice(cx: &App) -> (char, Accent) {
    cx.try_global::<Choice>().map_or((DEFAULT_ID, Accent::Default), |c| (c.id, c.accent))
}

pub fn set_accent(accent: Accent, cx: &mut App) {
    let id = choice(cx).0;
    cx.set_global(Choice { id, accent });
    apply(cx);
}

/// Chủ đề hiện tại (mặc định B nếu chưa init — chỉ xảy ra trong test).
pub fn theme(cx: &App) -> &'static Theme {
    cx.try_global::<Active>().map(|a| a.0).unwrap_or(&THEMES[DEFAULT_THEME])
}

/// Đổi chủ đề theo id (kể cả [`AUTO`]); trả false nếu không có.
pub fn set_theme(id: char, cx: &mut App) -> bool {
    if id != AUTO && base(id).is_none() {
        return false;
    }
    let accent = choice(cx).1;
    cx.set_global(Choice { id, accent });
    apply(cx);
    true
}

fn load_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/BeVietnamPro-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/BeVietnamPro-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/JetBrainsMono-SemiBold.ttf")),
    ];
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        eprintln!("synk-ui: nạp font lỗi: {e}");
    }
}

/// Màu CSS kèm độ trong (vd. `alpha(p.t1, 0.5)`).
pub fn alpha(c: Rgba, a: f32) -> Rgba {
    Rgba { a: c.a * a, ..c }
}

/// px từ f32 của thang cỡ.
pub fn sz(v: f32) -> Pixels {
    px(v)
}

/// Logo S.ynk 4 (S.ynk logo 4.svg): nền squircle tối + chấm tắt; chấm sáng theo màu nhấn.
pub fn logo_bg() -> gpui_kit::Rgba {
    gpui_kit::rgb(0x0d0e13)
}
pub fn logo_off() -> gpui_kit::Rgba {
    gpui_kit::rgb(0x2a2d3a)
}
