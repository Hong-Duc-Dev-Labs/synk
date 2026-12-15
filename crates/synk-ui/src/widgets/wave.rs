//! Tốc độ sóng (WaveSpeed.svelte) + thanh đo âm (Vu.svelte).
//! WaveSpeed: nút icon sóng 22×20 chạy đúng tốc độ đang chọn → bảng nổi 260 px có thanh trượt 5 nấc;
//! `inline` = hiện thẳng bảng (trang Cài đặt). Trạng thái mở / nấc do chủ (view) giữ — nối sự kiện ở GĐ 3.

use super::{label, mono_label, ui_text};
use crate::theme::theme;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::sync::LazyLock;
use std::time::Instant;

/// Các nấc (state.svelte.ts WAVES): số điểm hiện, tên, số giây.
pub struct WaveLv {
    pub pts: usize,
    pub label: &'static str,
    pub sec: u32,
}

pub const WAVES: [WaveLv; 5] = [
    WaveLv { pts: 60, label: "Chậm", sec: 30 },
    WaveLv { pts: 44, label: "Vừa", sec: 22 },
    WaveLv { pts: 32, label: "Nhanh", sec: 16 },
    WaveLv { pts: 22, label: "Rất nhanh", sec: 11 },
    WaveLv { pts: 14, label: "Tối đa", sec: 7 },
];

/// Một vòng sóng (giây) theo nấc.
const DUR: [f32; 5] = [2.4, 1.6, 1.05, 0.7, 0.45];

static T0: LazyLock<Instant> = LazyLock::new(Instant::now);

type Pick = Box<dyn Fn(usize, &mut Window, &mut App) + 'static>;
type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Rgba {
    Rgba { r: r as f32 / 255., g: g as f32 / 255., b: b as f32 / 255., a }
}

// ---------------------------------------------------------------- icon sóng

/// Icon sóng: path `M-22 12 q2.75-7 5.5 0 t5.5 0 …` (8 nửa sóng) trong viewBox 24, co dọc quanh y 12 theo
/// amp = 0,55 + nấc·0,12, cắt trong ô 2…22, trượt sang phải 11 đơn vị mỗi vòng. `still` = đứng ở khung đầu
/// (ảnh chuẩn dừng hiệu ứng CSS ở khung đầu; cũng dùng khi tắt chuyển động).
#[derive(IntoElement)]
pub struct WaveIcon {
    size: f32,
    lv: usize,
    color: Rgba,
    still: bool,
}

impl WaveIcon {
    pub fn new(size: f32, lv: usize, color: Rgba) -> Self {
        Self { size, lv: lv.min(4), color, still: false }
    }
    pub fn still(mut self, v: bool) -> Self {
        self.still = v;
        self
    }
}

impl RenderOnce for WaveIcon {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let Self { size: sz, lv, color, still } = self;
        canvas(
            |_, _, _| {},
            move |b, _, window, _| {
                let s = sz / 24.;
                let (ox, oy) = (f32::from(b.origin.x), f32::from(b.origin.y));
                let amp = 0.55 + lv as f32 * 0.12;
                let phase = if still {
                    0.
                } else {
                    window.request_animation_frame();
                    let d = DUR[lv];
                    (T0.elapsed().as_secs_f32() % d) / d * 11.
                };
                let p = |x: f32, y: f32| point(px(ox + (x + phase) * s), px(oy + (12. + (y - 12.) * amp) * s));
                let mut pb = PathBuilder::stroke(px(2. * s)).with_style(PathStyle::Stroke(StrokeOptions {
                    line_width: 2. * s,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    miter_limit: 4.,
                }));
                pb.move_to(p(-22., 12.));
                for k in 0..8 {
                    let x = -22. + k as f32 * 5.5;
                    let cy = if k % 2 == 0 { 5. } else { 19. };
                    pb.curve_to(p(x + 5.5, 12.), p(x + 2.75, cy));
                }
                let clip = Bounds { origin: point(px(ox + 2. * s), px(oy + 2. * s)), size: size(px(20. * s), px(20. * s)) };
                if let Ok(path) = pb.build() {
                    window.with_content_mask(Some(ContentMask { bounds: clip }), |w| w.paint_path(path, color));
                }
            },
        )
        .flex_none()
        .size(px(sz))
    }
}

// ---------------------------------------------------------------- WaveSpeed

#[derive(IntoElement)]
pub struct WaveSpeed {
    id: ElementId,
    lv: usize,
    inline: bool,
    open: bool,
    still: bool,
    on_toggle: Option<Click>,
    on_pick: Option<Pick>,
}

impl WaveSpeed {
    pub fn new(id: impl Into<ElementId>, lv: usize) -> Self {
        Self { id: id.into(), lv: lv.min(4), inline: false, open: false, still: false, on_toggle: None, on_pick: None }
    }
    /// Hiện thẳng bảng (trang Cài đặt).
    pub fn inline(mut self) -> Self {
        self.inline = true;
        self
    }
    /// Bảng nổi đang mở (nút sáng chữ t1).
    pub fn open(mut self, v: bool) -> Self {
        self.open = v;
        self
    }
    pub fn still(mut self, v: bool) -> Self {
        self.still = v;
        self
    }
    pub fn on_toggle(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Box::new(f));
        self
    }
    pub fn on_pick(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Box::new(f));
        self
    }
}

/// Thanh trượt `.wv-range`: cao 20, rãnh 6 bo tròn (ok tới p, s3 sau p), núm trắng 16 có bóng 0 1 4 .4.
fn range(w: f32, p: f32, ok: Rgba, s3: Rgba) -> Div {
    let split = (w * p).round();
    let knob = p * (w - 16.);
    div()
        .relative()
        .w(px(w))
        .h(px(20.))
        .child(div().absolute().left_0().top(px(7.)).w(px(w)).h(px(6.)).rounded(px(3.)).bg(s3))
        .child(div().absolute().left_0().top(px(7.)).w(px(split)).h(px(6.)).rounded_l(px(3.)).bg(ok))
        .child(
            div()
                .absolute()
                .left(px(knob))
                .top(px(2.))
                .size(px(16.))
                .rounded(px(8.))
                .bg(rgb(0xffffff))
                .shadow(vec![BoxShadow { color: rgba(0, 0, 0, 0.4).into(), offset: point(px(0.), px(1.)), blur_radius: px(2.), spread_radius: px(0.), inset: false }]),
        )
}

fn panel(window: &mut Window, cx: &mut App, lv: usize, w: f32, inline: bool, still: bool, on_pick: Option<std::rc::Rc<Pick>>) -> Div {
    let p = theme(cx).css;
    let cur = &WAVES[lv];
    let inner = if inline { w } else { w - 22. };
    let small = format!("Biểu đồ hiện {} giây gần nhất, trục tự giãn theo dữ liệu → sóng cao, nhịp dày. Áp cho màn chấm và khay.", cur.sec);
    let ticks = WAVES.iter().enumerate().map(|(i, x)| {
        let on = i == lv;
        let f = on_pick.clone();
        div()
            .id(("wv-tick", i))
            .px(px(2.))
            .rounded(px(4.))
            .child(label(window, x.label, 10., on, 14.5, if on { p.t1 } else { p.t3 }))
            .when_some(f, |d, f| d.on_click(move |_, win, cx| f(i, win, cx)))
    });
    let base = div().flex().flex_col().gap(px(8.)).w(px(w));
    let base = if inline {
        base
    } else {
        base.p(px(10.))
            .rounded(px(14.))
            .border_1()
            .border_color(p.line2)
            .bg(p.s2)
            .shadow(vec![BoxShadow { color: rgba(0, 0, 0, 0.5).into(), offset: point(px(0.), px(18.)), blur_radius: px(20.), spread_radius: px(0.), inset: false }])
    };
    base.child(
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(18.85))
            .child(WaveIcon::new(18., lv, p.ok).still(still))
            .child(label(window, "Tốc độ sóng", 13., true, 18.85, p.t1))
            .child(div().ml_auto().child(mono_label(window, format!("{} · {} s", cur.label, cur.sec), 11., false, 15.95, p.t2))),
    )
    .child(range(inner, lv as f32 / (WAVES.len() - 1) as f32, p.ok, p.s3))
    .child(div().flex().justify_between().gap(px(2.)).children(ticks))
    .child(ui_text(10., false, 14., p.t3).whitespace_normal().w(px(inner)).child(small))
}

impl RenderOnce for WaveSpeed {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = theme(cx).css;
        let on_pick = self.on_pick.map(std::rc::Rc::new);
        if self.inline {
            return div().id(self.id).size_full().child(panel(window, cx, self.lv, 280., true, self.still, on_pick)).into_any_element();
        }
        let fg = if self.open { p.t1 } else { p.t3 };
        let pop = self.open.then(|| panel(window, cx, self.lv, 260., false, self.still, on_pick));
        let tip: SharedString = format!("Tốc độ sóng: {} ({} giây) — bấm để chỉnh", WAVES[self.lv].label, WAVES[self.lv].sec).into();
        let btn = div()
            .id("wv-btn")
            .flex()
            .items_center()
            .justify_center()
            .w(px(24.))
            .h(px(22.))
            .rounded(px(6.))
            .border_1()
            .border_color(p.line2)
            .bg(p.lcd_bg)
            .child(WaveIcon::new(14., self.lv, fg).still(self.still))
            .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
            .when_some(self.on_toggle, |d, f| d.on_click(f));
        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_none()
            // span.wv rộng đúng nút (24) dù ô cha hẹp hơn → bảng nổi canh phải theo mép nút, như CSS
            .w(px(24.))
            .child(btn)
            .when_some(pop, |d, pop| d.child(div().absolute().right_0().top(px(28.)).child(pop)))
            .into_any_element()
    }
}

// ---------------------------------------------------------------- Vu

/// Thanh đo âm nhỏ (Vu.svelte): `bars` cột rộng 3, khe 2, cao 14; cột i cao 35 → 100 %. Cột sáng khi mức > (i + .5)/bars:
/// xanh #7ee787, 2 cột cuối vàng #f2cc60, cột cuối đỏ #ff6b6b; cột tắt = màu chữ (currentColor) độ đục .18 (`off` → .1).
#[derive(IntoElement)]
pub struct Vu {
    level: f32,
    bars: usize,
    off: bool,
    color: Option<Rgba>,
}

impl Vu {
    pub fn new(level: f32) -> Self {
        Self { level, bars: 7, off: false, color: None }
    }
    pub fn bars(mut self, n: usize) -> Self {
        self.bars = n.max(2);
        self
    }
    pub fn off(mut self, v: bool) -> Self {
        self.off = v;
        self
    }
    /// màu chữ của khung chứa (mặc định t2)
    pub fn color(mut self, c: Rgba) -> Self {
        self.color = Some(c);
        self
    }
}

impl RenderOnce for Vu {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let cur = self.color.unwrap_or(theme(cx).css.t2);
        let n = self.bars;
        div().flex().flex_none().items_end().gap(px(2.)).h(px(14.)).children((0..n).map(|i| {
            let lit = !self.off && self.level > (i as f32 + 0.5) / n as f32;
            let c = if !lit {
                Rgba { a: cur.a * if self.off { 0.1 } else { 0.18 }, ..cur }
            } else if i == n - 1 {
                rgb(0xff6b6b)
            } else if i + 2 >= n {
                rgb(0xf2cc60)
            } else {
                rgb(0x7ee787)
            };
            div().w(px(3.)).h(px(14. * (35. + i as f32 / (n - 1) as f32 * 65.) / 100.)).rounded(px(1.5)).bg(c)
        }))
    }
}
