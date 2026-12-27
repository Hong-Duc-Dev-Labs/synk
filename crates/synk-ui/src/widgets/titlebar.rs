//! Thanh tiêu đề cửa sổ chính (Main.svelte .titlebar) — logo, chữ S.ynk, phiên bản, 3 tab, nút cửa sổ.
//! Số đo: main-1100-b.json › div.titlebar (cao 54, đệm 0 10 0 16, khe 10).

use super::{label, mono_label, tip as tip_of};
use crate::icons::{icon, layered};
use crate::theme::theme;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;

/// 09/12: thêm tab Thiết bị (chuột, DAC, âm lượng) — chỉ có ở bản Rust
/// 1.0.7: thêm tab Premiere (chuyển .prproj giữa Pr 2022 và Pr 2026 — lõi PrDown)
/// Hệ thống: thông số phần cứng, lịch sử tài nguyên, kết nối/cổng, tiến trình & quy tắc, khởi động & dịch vụ.
pub const TABS: [(&str, &str); 8] =
    [("tab-home", "Trang chủ"), ("tab-cap", "Chụp"), ("tab-clean", "Dọn dẹp"), ("tab-disk", "Dung lượng"), ("tab-dev", "Thiết bị"), ("tab-keys", "Hiện phím"), ("tab-pr", "Premiere"), ("tab-sys", "Hệ thống")];

/// Màu riêng từng tab (nền tối, nền sáng).
const TAB_C: [(u32, u32); 8] =
    [(0xb8ee8a, 0x3f8f22), (0x64d5f0, 0x0b7f9e), (0xffc861, 0xa86a00), (0xeb947f, 0xc2503a), (0xd984f7, 0x9a35bd), (0x7fe0b4, 0x14855a), (0xa99bff, 0x5b49d6), (0xff8fb8, 0xb83268)];

#[derive(IntoElement, Clone)]
pub struct TitleBar {
    active: usize,
    ver: SharedString,
    on_tab: Option<Rc<dyn Fn(usize, &mut Window, &mut App)>>,
    on_btn: Option<Rc<dyn Fn(&'static str, &mut Window, &mut App)>>,
    btn_on: Option<&'static str>,
    turning: bool,
}

impl TitleBar {
    pub fn new(active: usize) -> Self {
        Self { active, ver: concat!("v", env!("CARGO_PKG_VERSION")).into(), on_tab: None, on_btn: None, btn_on: None, turning: false }
    }
    /// bấm tab (0 Trang chủ · 1 Chụp · 2 Dọn dẹp · 3 Thiết bị); `active` ngoài 0..4 = không tab nào sáng (đang ở Cài đặt)
    pub fn on_tab(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_tab = Some(Rc::new(f));
        self
    }
    /// bấm nút bên phải: "eco" · "give" · "reload" · "update" · "layout" (chỉ Trang chủ) · "gear" · "min" · "max" · "close"
    pub fn on_btn(mut self, f: impl Fn(&'static str, &mut Window, &mut App) + 'static) -> Self {
        self.on_btn = Some(Rc::new(f));
        self
    }
    /// nút đang mở menu / đang chọn (`.wbtn.on`: nền s3, icon t1)
    pub fn btn_on(mut self, id: Option<&'static str>) -> Self {
        self.btn_on = id;
        self
    }
    /// đang tải lại: icon quay
    pub fn turning(mut self, v: bool) -> Self {
        self.turning = v;
        self
    }
    pub fn ver(mut self, v: impl Into<SharedString>) -> Self {
        self.ver = v.into();
        self
    }
}

fn wbtn(id: &'static str, ico: &'static str, ico_size: f32, color: Rgba) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(26.))
        .h(px(27.))
        .flex_none()
        // Chrome làm tròn vị trí svg lẻ nửa px (866,5 → 867) lên, GPUI xuống → đặt lề bằng ceil thay vì căn giữa
        .pl(px(((26. - ico_size) / 2.).ceil()))
        .pt(px(((27. - ico_size) / 2.).ceil()))
        .rounded(px(6.))
        .child(icon(ico, ico_size, color))
}

impl RenderOnce for TitleBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let th = theme(cx);
        let p = &th.css;
        let brand = p.ok;
        // tab đang mở = icon + chữ, tab khác chỉ còn icon. Cửa sổ hẹp bỏ dần: số bản, chữ của tab, chữ S.ynk
        // → nút thu nhỏ / đóng luôn nằm trong cửa sổ (hẹp nhất 600)
        let ww = f32::from(window.viewport_size().width) - 2.;
        let (show_ver, show_lbl, show_word) = (ww > 860., ww > 790., ww > 700.);
        let pad = if ww > 950. { 15. } else if show_word { 9. } else { 7. };
        let light = th.id == 'h';
        let on_tab = self.on_tab.clone();
        let on_btn = self.on_btn.clone();
        let btn_on = self.btn_on;
        let turning = self.turning;
        let wb = move |id: &'static str, ico: &'static str, sz: f32, tip: &'static str| {
            let on = btn_on == Some(id);
            let f = on_btn.clone();
            let color = if on { p.t1 } else { p.t2 };
            let b = if id == "reload" && turning {
                let spin = svg().path("synk/tb-reload.svg").size(px(sz)).text_color(p.t1);
                div().id(id).w(px(26.)).h(px(27.)).flex_none().flex().items_center().justify_center().rounded(px(6.)).child(
                    spin.with_animation("tb-spin", Animation::new(std::time::Duration::from_millis(900)).repeat(), |s, t| s.with_transformation(Transformation::rotate(percentage(t)))),
                )
            } else {
                wbtn(id, ico, sz, color)
            };
            b.when(id == "eco", |d| d.rounded(px(14.)).bg(p.s2))
                .when(on, |d| d.bg(p.s3))
                .tooltip(tip_of(tip))
                .hover(move |s| if id == "close" { s.bg(rgb(0xc42b1c)) } else { s.bg(p.s3) })
                .when_some(f, |d, f| d.on_click(move |_, w, cx| f(id, w, cx)))
        };
        let tabs = TABS.iter().enumerate().map(|(i, (ico, text))| {
            let on = i == self.active;
            let c = rgb(if light { TAB_C[i].1 } else { TAB_C[i].0 });
            let fg = if light { rgb(0xffffff) } else { rgb(0x111111) };
            div()
                .id(("tab", i))
                .flex()
                .items_center()
                .gap(px(7.))
                .h(px(28.))
                .map(|d| if on && show_lbl { d.pl(px(11.)).pr(px(14.)) } else { d.px(px(pad)) })
                .rounded(px(999.))
                .when(on, |d| d.bg(c))
                .when(!on, |d| d.hover(|s| s.bg(p.s3)))
                .when(!on || !show_lbl, |d| d.tooltip(tip_of(*text)))
                .child(icon(ico, 16., if on { fg } else { c }))
                .when(on && show_lbl, |d| d.child(label(window, *text, 13., true, 13., fg).pt(px(1.))))
                .when_some(on_tab.clone(), |d, f| d.cursor_pointer().on_click(move |_, w, cx| f(i, w, cx)))
        });
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(54.))
            .pl(px(16.))
            .pr(px(10.))
            .child(
                div()
                    .flex_none()
                    .size(px(30.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(if light { gpui_kit::rgba(0x00000000) } else { p.line2 })
                    .child(div().mt(px(-1.)).ml(px(-1.)).child(layered("logo", 30., 30., &[("c0", crate::theme::logo_bg()), ("c1", crate::theme::logo_off()), ("c2", if light { rgb(0xd4f76a) } else { brand })]))),
            )
            .when(show_word, |d| d.child(div().ml(px(-2.)).child(layered("wordmark", 51.8, 20., &[("cur", p.t1), ("c1", brand)]))))
            .when(show_ver, |d| d.child(
                div()
                    .flex_none()
                    .ml(px(2.))
                    .px(px(7.))
                    .py(px(1.))
                    .border_1()
                    .border_color(p.line2)
                    .rounded(px(999.))
                    .child(mono_label(window, self.ver, 10., false, 14.5, p.t3)),
            ))
            .child(
                div()
                    .ml(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .p(px(4.))
                    .border_1()
                    .border_color(transparent_black())
                    .rounded(px(999.))
                    .bg(p.s2)
                    .children(tabs),
            )
            // khoảng trống giữa tab và nút = vùng kéo cửa sổ (Windows: HTCAPTION → kéo + nhấp đúp phóng to)
            .child(div().id("tb-drag").flex_1().h_full().window_control_area(WindowControlArea::Drag))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .child(wb("eco", "nav-eco", 15., "Hệ sinh thái SCCTLM"))
                    .child(wb("give", "nav-give", 15., "Ủng hộ nhóm làm app"))
                    .child(wb("reload", "tb-reload", 15., "Tải lại thiết bị và app đang giữ ổ"))
                    .child(wb("update", "tb-update", 15., "Phiên bản và cập nhật"))
                    .when(self.active == 0, |d| d.child(wb("layout", "layout", 15., "Bố cục Trang chủ")))
                    .child(wb("gear", "gear", 15., "Cài đặt"))
                    .child(wb("min", "win-min", 14., "Thu nhỏ"))
                    .child(wb("max", "win-max", 14., "Phóng to / thu lại"))
                    .child(wb("close", "win-close", 14., "Ẩn xuống khay, S.ynk vẫn chạy")),
            )
    }
}
