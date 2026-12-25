//! Thanh tiêu đề cửa sổ chính (Main.svelte .titlebar) — logo, chữ S.ynk, phiên bản, 3 tab, nút cửa sổ.
//! Số đo: main-1100-b.json › div.titlebar (cao 54, đệm 0 10 0 16, khe 10).

use super::{label, mono_label};
use crate::icons::{icon, layered};
use crate::theme::{alpha, skin, theme};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;

/// 09/12: thêm tab Thiết bị (chuột, DAC, âm lượng) — chỉ có ở bản Rust
/// 1.0.7: thêm tab Premiere (chuyển .prproj giữa Pr 2022 và Pr 2026 — lõi PrDown)
/// Hệ thống: thông số phần cứng, lịch sử tài nguyên, kết nối/cổng, tiến trình & quy tắc, khởi động & dịch vụ.
pub const TABS: [(&str, &str); 7] =
    [("tab-home", "Trang chủ"), ("tab-cap", "Chụp"), ("tab-clean", "Dọn dẹp"), ("tab-dev", "Thiết bị"), ("tab-keys", "Hiện phím"), ("tab-pr", "Premiere"), ("tab-sys", "Hệ thống")];

#[derive(IntoElement, Clone)]
pub struct TitleBar {
    active: usize,
    ver: SharedString,
    sub: SharedString,
    on_tab: Option<Rc<dyn Fn(usize, &mut Window, &mut App)>>,
    on_btn: Option<Rc<dyn Fn(&'static str, &mut Window, &mut App)>>,
    btn_on: Option<&'static str>,
    turning: bool,
}

impl TitleBar {
    pub fn new(active: usize) -> Self {
        Self { active, ver: concat!("v", env!("CARGO_PKG_VERSION")).into(), sub: SharedString::default(), on_tab: None, on_btn: None, btn_on: None, turning: false }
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
    /// Chữ phụ trước nút cài đặt (tên tiến trình đang giữ ổ…).
    pub fn sub(mut self, s: impl Into<SharedString>) -> Self {
        self.sub = s.into();
        self
    }
}

struct Tip(&'static str);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &theme(cx).css;
        div().px(px(8.)).py(px(4.)).rounded(px(8.)).bg(p.s3).border_1().border_color(p.line2).text_size(px(10.)).text_color(p.t1).child(self.0)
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
        let brand = rgb(0x5cfb78);
        let (on_bg, on_fg, on_ico) = skin::tab_on(th);
        // @container win = nội dung .win (cửa sổ − viền 2): ≤ 820 ẩn chữ phụ · ≤ 680 tab chỉ icon · ≤ 600 ẩn phiên bản
        // (ui-standard.css 174, 225-226)
        let ww = f32::from(window.viewport_size().width) - 2.;
        // 09/12: 5 tab (thêm Thiết bị, Hiện phím) rộng hơn bản 3 tab → ngưỡng nâng: chữ tab ≥ 900 · chip phiên bản ≥ 960 · tên máy ≥ 1080
        // 1.0.7: 6 tab (thêm Premiere, ~105 px) → chữ tab ≥ 1000 · chip phiên bản ≥ 1060 · tên máy ≥ 1200
        let (show_sub, show_lbl, show_ver) = (ww > 1260., ww > 1040., ww > 1140.);
        let on_tab = self.on_tab.clone();
        let on_btn = self.on_btn.clone();
        let btn_on = self.btn_on;
        let turning = self.turning;
        let wb = move |id: &'static str, ico: &'static str, sz: f32, tip: &'static str| {
            let on = btn_on == Some(id);
            let f = on_btn.clone();
            let color = if id == "eco" { rgb(0x32c879) } else if on { p.t1 } else { p.t3 };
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
                .tooltip(move |_, cx| cx.new(|_| Tip(tip)).into())
                .hover(move |s| if id == "close" { s.bg(rgb(0xc42b1c)) } else { s.bg(p.s3) })
                .when_some(f, |d, f| d.on_click(move |_, w, cx| f(id, w, cx)))
        };
        let tabs = TABS.iter().enumerate().map(|(i, (ico, text))| {
            let on = i == self.active;
            let (fg, ico_c) = if on { (on_fg, on_ico) } else { (p.t3, p.t3) };
            div()
                .id(("tab", i))
                .flex()
                .items_center()
                .gap(px(7.))
                .h(px(28.))
                .map(|d| if show_lbl { d.pl(px(10.)).pr(px(13.)) } else { d.px(px(9.)) })
                .rounded(px(999.))
                .when(on, |d| d.bg(on_bg))
                .child(icon(ico, 16., ico_c))
                .when(show_lbl, |d| d.child(label(window, *text, 13., true, 13., fg).pt(px(1.))))
                .when_some(on_tab.clone(), |d, f| d.cursor_pointer().on_click(move |_, w, cx| f(i, w, cx)))
        });
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(54.))
            .pl(px(16.))
            .pr(px(10.))
            .child(layered("logo", 30., 30., &[("c0", crate::theme::logo_bg()), ("c1", crate::theme::logo_off()), ("c2", brand)]))
            .child(div().ml(px(-2.)).child(layered("wordmark", 51.8, 20., &[("cur", p.t1), ("c1", brand)])))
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
            .when(show_sub && !self.sub.is_empty(), |d| d.child(label(window, self.sub, 11., false, 15.95, p.t3)))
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
