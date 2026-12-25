//! Widget tự vẽ theo CSS gốc (số đo lấy từ cây style chuẩn tools/chuan-ui/chuan/*.json).

pub mod controls;
pub mod dialog;
pub mod menu;
pub mod titlebar;
pub mod truot;
pub mod wave;

use crate::theme::{FONT_MONO, FONT_UI};
use gpui_kit::{black, div, font, px, rgb, Div, FontFeatures, FontWeight, ParentElement, Rgba, SharedString, Styled, TextRun, Window};
use std::sync::{Arc, LazyLock};

/// Chú thích nhỏ khi rê chuột, dùng chung: `el.tooltip(tip("Tên chức năng"))`.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static {
    use gpui_kit::AppContext as _;
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}
struct Tip(SharedString);
impl gpui_kit::Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl gpui_kit::IntoElement {
        let p = &crate::theme::theme(cx).css;
        div().px(px(8.)).py(px(4.)).rounded(px(8.)).bg(p.s3).border_1().border_color(p.line2).font_family(FONT_UI).text_size(px(10.)).text_color(p.t1).child(self.0.clone())
    }
}

/// Màu chữ trên nền nhấn (nút/tab đang chọn) — #111 cố định trong CSS gốc.
pub fn ink_on() -> Rgba {
    rgb(0x111111)
}

/// Bật kerning như Chrome. GPUI gắn IDWriteTypography riêng (liga/clig/calt) nên DirectWrite bỏ `kern` mặc định
/// → chữ rộng hơn ~1,7 % ("Trang chủ" 65,5 px thay vì 64,4). Đo: examples/mau.rs SYNK_DO_CHU=kern.
pub fn kern() -> FontFeatures {
    static K: LazyLock<FontFeatures> = LazyLock::new(|| FontFeatures(Arc::new(vec![("kern".into(), 1)])));
    K.clone()
}

/// Khối chữ UI (Be Vietnam Pro): cỡ, đậm (400/600), cao dòng, màu.
pub fn ui_text(size: f32, semibold: bool, line_h: f32, color: Rgba) -> Div {
    div()
        .font_family(FONT_UI)
        .font_features(kern())
        .text_size(px(size))
        .font_weight(if semibold { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .line_height(px(line_h))
        .text_color(color)
        .whitespace_nowrap()
}

/// Khối chữ đơn cách (JetBrains Mono).
pub fn mono_text(size: f32, semibold: bool, line_h: f32, color: Rgba) -> Div {
    ui_text(size, semibold, line_h, color).font_family(FONT_MONO)
}

/// Bề rộng thật của 1 dòng chữ (px lẻ, không làm tròn).
pub fn text_width(window: &Window, text: &SharedString, family: &'static str, size: f32, semibold: bool) -> f32 {
    let mut f = font(family);
    f.weight = if semibold { FontWeight::SEMIBOLD } else { FontWeight::NORMAL };
    f.features = kern();
    let run = TextRun { len: text.len(), font: f, color: black(), background_color: None, underline: None, strikethrough: None };
    f32::from(window.text_system().shape_line(text.clone(), px(size), &[run], None).width)
}

/// Nhãn 1 dòng có bề rộng đúng như Chrome. Phần tử chữ của GPUI làm tròn LÊN bề rộng (text.rs: `.ceil()`),
/// mỗi nhãn dư tới 1 px → hàng tab / chip lệch dồn. Ở đây khung được đặt đúng bề rộng đo được.
pub fn label(window: &Window, text: impl Into<SharedString>, size: f32, semibold: bool, line_h: f32, color: Rgba) -> Div {
    let text = text.into();
    let w = text_width(window, &text, FONT_UI, size, semibold);
    ui_text(size, semibold, line_h, color).w(px(w)).child(text)
}

/// Như [`label`] nhưng font đơn cách.
pub fn mono_label(window: &Window, text: impl Into<SharedString>, size: f32, semibold: bool, line_h: f32, color: Rgba) -> Div {
    let text = text.into();
    let w = text_width(window, &text, FONT_MONO, size, semibold);
    mono_text(size, semibold, line_h, color).w(px(w)).child(text)
}
