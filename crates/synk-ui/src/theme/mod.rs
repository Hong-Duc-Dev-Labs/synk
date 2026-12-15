//! Chủ đề: token sinh tự động (tokens.rs) + chủ đề đang dùng (Global) + nạp font nhúng.

mod tokens;
pub mod skin;
pub use tokens::*;

use gpui_kit::{px, App, Global, Pixels, Rgba};
use std::borrow::Cow;

/// Chủ đề đang dùng — đổi bằng [`set_theme`], đọc bằng [`theme`].
#[derive(Clone, Copy)]
pub struct Active(pub &'static Theme);
impl Global for Active {}

pub fn init(cx: &mut App) {
    load_fonts(cx);
    cx.set_global(Active(&THEMES[DEFAULT_THEME]));
}

/// Chủ đề hiện tại (mặc định B nếu chưa init).
pub fn theme(cx: &App) -> &'static Theme {
    cx.try_global::<Active>().map(|a| a.0).unwrap_or(&THEMES[DEFAULT_THEME])
}

/// Đổi chủ đề theo id 'a'…'d'; trả false nếu không có.
pub fn set_theme(id: char, cx: &mut App) -> bool {
    match THEMES.iter().find(|t| t.id == id) {
        Some(t) => {
            cx.set_global(Active(t));
            cx.refresh_windows();
            true
        }
        None => false,
    }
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
