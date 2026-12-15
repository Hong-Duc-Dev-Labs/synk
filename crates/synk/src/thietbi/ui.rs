//! Phần tử dùng chung của tab Thiết bị: thẻ `.card.dc`, tiêu đề `.dh`, hàng `.kr`, ghi chú `.hint`, chip, thanh kéo `Track`.
//! Số đo theo Devices.svelte / Dev*.svelte (padding thẻ 14 16, bo 18, hàng cách nhau 9 + đường kẻ).

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_ui::icons::lin;
use synk_ui::theme::{alpha, theme, FONT_MONO};

pub fn ink() -> Rgba {
    rgb(0x111111)
}

/// chữ thường
pub fn t(s: impl Into<SharedString>, size: f32, color: Rgba) -> Div {
    div().text_size(px(size)).text_color(color).child(s.into())
}
/// chữ đơn cách
pub fn mono(s: impl Into<SharedString>, size: f32, color: Rgba) -> Div {
    div().font_family(FONT_MONO).text_size(px(size)).text_color(color).child(s.into())
}
pub fn bold(d: Div) -> Div {
    d.font_weight(FontWeight::SEMIBOLD)
}

/// Thẻ `.card.dc`: nền s2, bo 18, viền line, padding 14 16.
pub fn card(cx: &App) -> Div {
    let p = &theme(cx).css;
    div().flex().flex_col().px(px(16.)).py(px(14.)).rounded(px(18.)).bg(p.s2).border_1().border_color(p.line).min_w_0()
}

/// Hộp con `.now` / `.bat`: nền s1, viền line, bo 10.
pub fn inner(cx: &App) -> Div {
    let p = &theme(cx).css;
    div().rounded(px(10.)).bg(p.s1).border_1().border_color(p.line)
}

/// Tiêu đề thẻ: icon + h3 + (đẩy phải) phần `right`.
pub fn dh(cx: &App, ico: &str, title: &str, right: Option<AnyElement>) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .mb(px(10.))
        .child(lin(ico, 15., p.t2))
        .child(bold(t(title.to_string(), 13., p.t1)))
        .child(div().flex_1())
        .children(right)
}

/// Nhãn nhỏ bên phải tiêu đề (`.lab`).
pub fn lab(cx: &App, s: impl Into<SharedString>) -> Div {
    t(s, 11., theme(cx).css.t3)
}

/// Hàng `.kr`: trái / phải, đường kẻ phía trên (trừ hàng đầu).
pub fn kr(cx: &App, first: bool) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .text_size(px(12.))
        .text_color(p.t2)
        .when(!first, |d| d.mt(px(9.)).pt(px(9.)).border_t_1().border_color(p.line))
}

/// nhãn có icon xám 13 (`.kr > span:first-child`)
pub fn kl(cx: &App, ico: &str, s: impl Into<SharedString>) -> Div {
    let p = &theme(cx).css;
    div().flex().items_center().gap(px(7.)).min_w_0().child(lin(ico, 13., p.t3)).child(t(s, 12., p.t2))
}

/// nhãn 2 dòng `.tx`: tiêu đề có icon + mô tả nhỏ
pub fn kx(cx: &App, ico: &str, s: &str, tip: &str) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .flex_1()
        .min_w_0()
        .child(div().flex().items_center().gap(px(7.)).child(lin(ico, 13., p.t3)).child(t(s.to_string(), 12., p.t2)))
        .child(div().ml(px(20.)).child(t(tip.to_string(), 10.5, p.t3)))
}

/// `.hint`: icon info + chữ nhỏ
pub fn hint(cx: &App, ico: &str, s: impl Into<SharedString>, warn: bool) -> Div {
    let p = &theme(cx).css;
    let c = if warn { p.warn } else { p.t3 };
    div().flex().items_center().gap(px(6.)).mt(px(10.)).child(lin(ico, 12., c)).child(div().flex_1().min_w_0().child(t(s, 11., c)))
}

/// Chip tròn (`.fx button`, `.slot`, `.pg button`…): đang chọn = nền ok, chữ tối.
pub fn chip(cx: &App, id: impl Into<ElementId>, s: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let p = &theme(cx).css;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(11.))
        .h(px(26.))
        .rounded(px(999.))
        .border_1()
        .border_color(if on { gpui_kit::transparent_black().into() } else { p.line2 })
        .bg(if on { p.ok } else { gpui_kit::transparent_black().into() })
        .cursor_pointer()
        .text_size(px(11.))
        .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
        .text_color(if on { ink() } else { p.t2 })
        .child(s.into())
}

/// Nhãn "Bản mẫu" (viền vàng, như `.badge`).
pub fn badge(cx: &App, s: &str) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .px(px(9.))
        .py(px(2.))
        .rounded(px(999.))
        .border_1()
        .border_color(alpha(p.warn, 0.4))
        .child(lin("info", 11., p.warn))
        .child(t(s.to_string(), 10., p.warn))
}

pub fn mix(a: Rgba, b: Rgba, k: f32) -> Rgba {
    Rgba { r: a.r + (b.r - a.r) * k, g: a.g + (b.g - a.g) * k, b: a.b + (b.b - a.b) * k, a: a.a + (b.a - a.a) * k }
}

pub fn hex(h: &str) -> Rgba {
    let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap_or(0xffffff);
    rgb(v)
}

thread_local! {
    static TRACK_DRAG: std::cell::RefCell<Option<SharedString>> = const { std::cell::RefCell::new(None) };
}

/// Thanh kéo: `frac` 0…1; kéo → `on_change(frac)` (xem trước), thả → `on_commit` (ghi thật). Rộng cố định `w` hoặc giãn (None).
#[derive(IntoElement)]
pub struct Track {
    id: SharedString,
    frac: f32,
    w: Option<f32>,
    color: Option<Rgba>,
    on_change: Option<std::rc::Rc<dyn Fn(f32, &mut Window, &mut App)>>,
    on_commit: Option<std::rc::Rc<dyn Fn(&mut Window, &mut App)>>,
}

impl Track {
    pub fn new(id: impl Into<SharedString>, frac: f32) -> Self {
        Self { id: id.into(), frac: frac.clamp(0., 1.), w: None, color: None, on_change: None, on_commit: None }
    }
    pub fn w(mut self, w: f32) -> Self {
        self.w = Some(w);
        self
    }
    pub fn color(mut self, c: Rgba) -> Self {
        self.color = Some(c);
        self
    }
    pub fn on_change(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(std::rc::Rc::new(f));
        self
    }
    pub fn on_commit(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_commit = Some(std::rc::Rc::new(f));
        self
    }
}

impl RenderOnce for Track {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = &theme(cx).css;
        let col = self.color.unwrap_or(p.ok);
        let id = self.id.clone();
        let (cb, cm) = (self.on_change.clone(), self.on_commit.clone());
        let last = std::rc::Rc::new(std::cell::Cell::new(f32::NAN));
        let hook = canvas(
            |_, _, _| (),
            move |b, _, window, _| {
                let pick = move |x: Pixels| ((f32::from(x - b.origin.x) - 7.) / (f32::from(b.size.width) - 14.).max(1.)).clamp(0., 1.);
                {
                    let (id, cb, last) = (id.clone(), cb.clone(), last.clone());
                    window.on_mouse_event(move |e: &MouseDownEvent, ph, window, cx| {
                        if ph == DispatchPhase::Bubble && e.button == MouseButton::Left && b.contains(&e.position) {
                            TRACK_DRAG.with(|d| *d.borrow_mut() = Some(id.clone()));
                            let f = pick(e.position.x);
                            last.set(f);
                            if let Some(cb) = &cb {
                                cb(f, window, cx);
                            }
                        }
                    });
                }
                {
                    let (id, cb, last) = (id.clone(), cb.clone(), last.clone());
                    window.on_mouse_event(move |e: &MouseMoveEvent, ph, window, cx| {
                        if ph == DispatchPhase::Bubble && e.dragging() && TRACK_DRAG.with(|d| d.borrow().as_ref() == Some(&id)) {
                            let f = pick(e.position.x);
                            if (f - last.get()).abs() > 0.0005 || last.get().is_nan() {
                                last.set(f);
                                if let Some(cb) = &cb {
                                    cb(f, window, cx);
                                }
                            }
                        }
                    });
                }
                {
                    let id = id.clone();
                    window.on_mouse_event(move |_: &MouseUpEvent, ph, window, cx| {
                        if ph == DispatchPhase::Bubble && TRACK_DRAG.with(|d| d.borrow().as_ref() == Some(&id)) {
                            TRACK_DRAG.with(|d| *d.borrow_mut() = None);
                            if let Some(cm) = &cm {
                                cm(window, cx);
                            }
                        }
                    });
                }
            },
        )
        .absolute()
        .size_full();
        let f = self.frac;
        let body = div()
            .relative()
            .h(px(18.))
            .cursor_pointer()
            .map(|d| match self.w {
                Some(w) => d.w(px(w)).flex_none(),
                None => d.flex_1().min_w_0(),
            })
            .child(
                div()
                    .absolute()
                    .top(px(7.))
                    .left(px(7.))
                    .right(px(7.))
                    .h(px(4.))
                    .rounded(px(2.))
                    .bg(p.line2)
                    .child(div().h_full().w(relative(f)).rounded(px(2.)).bg(col)),
            )
            .child(
                div().absolute().top(px(2.)).left(px(7.)).right(px(7.)).h(px(14.)).child(
                    div().absolute().left(relative(f)).ml(px(-7.)).size(px(14.)).rounded(px(7.)).bg(p.t1).border_2().border_color(col),
                ),
            )
            .child(hook);
        body
    }
}

/// Hàng thanh kéo: Track + số mono bên phải (`.sl`).
pub fn sl(cx: &App, id: &str, frac: f32, w: Option<f32>, text: impl Into<SharedString>, on_change: impl Fn(f32, &mut Window, &mut App) + 'static, on_commit: impl Fn(&mut Window, &mut App) + 'static) -> Div {
    let p = &theme(cx).css;
    let tr = Track::new(id.to_string(), frac).on_change(on_change).on_commit(on_commit);
    let tr = match w {
        Some(w) => tr.w(w),
        None => tr,
    };
    div().flex().items_center().gap(px(8.)).when(w.is_none(), |d| d.flex_1().min_w_0()).child(tr).child(
        div().min_w(px(52.)).flex().justify_end().child(mono(text, 11., p.t2).font_weight(FontWeight::MEDIUM)),
    )
}

/// Công tắc nhỏ gọi nhanh.
#[allow(unused_imports)]
pub use synk_ui::widgets::controls::{Btn, Seg, Toggle};

/// Nhóm chọn trải đều hết bề ngang (`.seg.wide`): viên đồng tâm, mỗi nút flex-1.
pub fn seg_wide(cx: &App, id: &'static str, items: &[String], on: usize, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    let p = &theme(cx).css;
    let pick = std::rc::Rc::new(pick);
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(2.))
        .h(px(30.))
        .p(px(3.))
        .w_full()
        .rounded(px(999.))
        .border_1()
        .border_color(p.line)
        .bg(p.s1)
        .children(items.iter().enumerate().map(|(i, s)| {
            let (on, pick) = (i == on, pick.clone());
            div()
                .id((id, i))
                .flex_1()
                .h(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(999.))
                .cursor_pointer()
                .when(on, |d| d.bg(p.s3))
                .child(mono(s.clone(), 11., if on { p.t1 } else { p.t3 }).font_weight(FontWeight::SEMIBOLD))
                .on_click(move |_, w, cx| pick(i, w, cx))
        }))
}

/// Đường gấp khúc (sparkline / đáp ứng xung): điểm (x, y) đã chuẩn hoá 0…1 (y = 0 ở trên).
pub fn polyline(pts: Vec<(f32, f32)>, color: Rgba, width: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let (ox, oy, w, h) = (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height));
            let mut pb = stroke(width);
            for (i, (x, y)) in pts.iter().enumerate() {
                let pt = point(px(ox + w * x), px(oy + h * y));
                if i == 0 {
                    pb.move_to(pt)
                } else {
                    pb.line_to(pt)
                }
            }
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size_full()
}

/// Đa giác tô (vùng dưới đường EQ): điểm (x, y) chuẩn hoá 0…1, tự khép.
pub fn area(pts: Vec<(f32, f32)>, color: Rgba) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let (ox, oy, w, h) = (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height));
            let pts: Vec<Point<Pixels>> = pts.iter().map(|(x, y)| point(px(ox + w * x), px(oy + h * y))).collect();
            if pts.len() < 3 {
                return;
            }
            let mut pb = PathBuilder::fill();
            pb.add_polygon(&pts, true);
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .size_full()
}

/// Nét vẽ có kiểu đầy đủ (giống wave.rs / dondep.rs — `PathBuilder::stroke` trơn không hiện nét).
pub fn stroke(w: f32) -> PathBuilder {
    PathBuilder::stroke(px(w)).with_style(PathStyle::Stroke(StrokeOptions { line_width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, miter_limit: 4. }))
}
