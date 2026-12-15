//! synk-ui — nền giao diện GPUI của S.ynk 1.0 (GĐ 2, docs/ke-hoach-rust-gpui.md).
//! Tự vẽ theo CSS gốc của bản Svelte 0.9.0; gpui-kit chỉ dùng phần hành vi (base).

pub mod devimg;
pub mod icons;
pub mod lcd;
pub mod screens;
pub mod shot;
pub mod theme;
pub mod widgets;

use gpui_kit::{App, QuitMode, TextRenderingMode};

/// Gọi đầu tiên trong `run`: init phần base của gpui-kit (không phải bộ component đầy đủ — tốn 1,8 s),
/// không thoát khi đóng cửa sổ cuối (app sống ở khay), nạp font + chủ đề.
pub fn init(cx: &mut App) {
    gpui_kit::base::init(cx);
    cx.set_quit_mode(QuitMode::Explicit);
    // chữ khử răng cưa xám như WebView2 của bản 0.9.0 (cửa sổ trong suốt → Chromium tắt ClearType)
    // (người dùng chọn 08/12; ClearType khớp số đo hơn chút nhưng 0.9.0 thật hiện chữ xám)
    cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
    theme::init(cx);
}
