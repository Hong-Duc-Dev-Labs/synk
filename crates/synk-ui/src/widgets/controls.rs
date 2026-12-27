//! Điều khiển chung, đo theo trang mẫu app/mau-widget.html (ảnh chuẩn mau-widget-<chủ đề>):
//! Btn (.btn / ghost / pri / danger / dlg-danger / wide), Pill, TChip, Seg, Toggle (.tg), MBar, KBar, Eject (Slider.svelte).
//! Chỉ phần hình + sự kiện bấm; kéo nút trượt tháo nối ở GĐ 3.

use super::{label, mono_label};
use crate::theme::{alpha, skin, theme};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Rgba {
    Rgba { r: r as f32 / 255., g: g as f32 / 255., b: b as f32 / 255., a }
}

fn clear() -> Rgba {
    Rgba { r: 0., g: 0., b: 0., a: 0. }
}

// ---------------------------------------------------------------- nút

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BtnKind {
    /// `.btn` nền s3 viền line2
    #[default]
    Normal,
    /// `.btn.ghost` trong suốt, chữ t2
    Ghost,
    /// `.btn.pri` nền nhấn
    Pri,
    /// `.btn.danger` chữ đỏ
    Danger,
    /// `.btn.dlg-danger` nền đỏ (hộp thoại nguy hiểm)
    DlgDanger,
}

#[derive(IntoElement)]
pub struct Btn {
    id: ElementId,
    text: SharedString,
    kind: BtnKind,
    wide: bool,
    disabled: bool,
    min_w: Option<f32>,
    fg: Option<Rgba>,
    on_click: Option<Click>,
}

impl Btn {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self { id: id.into(), text: text.into(), kind: BtnKind::Normal, wide: false, disabled: false, min_w: None, fg: None, on_click: None }
    }
    pub fn kind(mut self, k: BtnKind) -> Self {
        self.kind = k;
        self
    }
    pub fn ghost(self) -> Self {
        self.kind(BtnKind::Ghost)
    }
    pub fn pri(self) -> Self {
        self.kind(BtnKind::Pri)
    }
    pub fn danger(self) -> Self {
        self.kind(BtnKind::Danger)
    }
    /// Nút chính rộng hết khung, cao 32, chữ 13 (`.btn.pri.wide`).
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }
    pub fn disabled(mut self, d: bool) -> Self {
        self.disabled = d;
        self
    }
    pub fn min_w(mut self, w: f32) -> Self {
        self.min_w = Some(w);
        self
    }
    /// Đổi màu chữ (vd. `.btn.ghost.kill` chữ đỏ — app.css `.btn.kill{color:var(--bad)}`).
    pub fn fg(mut self, c: Rgba) -> Self {
        self.fg = Some(c);
        self
    }
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Btn {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let th = theme(cx);
        let p = &th.css;
        let (bg, border, fg) = match self.kind {
            BtnKind::Normal => (p.s3, p.line2, p.t1),
            BtnKind::Ghost => (clear(), clear(), p.t2),
            BtnKind::Pri => skin::btn_pri(th),
            BtnKind::Danger => (p.s3, p.line2, p.bad),
            BtnKind::DlgDanger => (p.bad, p.bad, rgb(0x160a0a)),
        };
        let fg = self.fg.unwrap_or(fg);
        let (h, fs, lh) = if self.wide { (32., 13., 18.85) } else { (26., 11., 15.95) };
        let gap = if self.kind == BtnKind::Pri { 7. } else { 6. };
        let flat = matches!(self.kind, BtnKind::Normal | BtnKind::Ghost | BtnKind::Danger);
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(gap))
            .h(px(h))
            .when(self.wide, |d| d.w_full().mt(px(2.))) // ui-standard.css .btn.wide margin-top:2px
            .when(!self.wide, |d| d.px(px(12.)))
            .when_some(self.min_w, |d, w| d.min_w(px(w)))
            .border_1()
            .border_color(border)
            .rounded(px(999.))
            .bg(bg)
            .when(self.disabled, |d| d.opacity(0.5))
            .child(label(window, self.text, fs, true, lh, fg))
            .when_some(self.on_click.filter(|_| !self.disabled), |d, f| d.cursor_pointer().hover(move |s| if flat { s.bg(p.s1).border_color(p.line2) } else { s.opacity(0.88) }).on_click(f))
    }
}

// ---------------------------------------------------------------- pill + tchip

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Ok,
    Warn,
    Bad,
    /// pill: rảnh (t2 trên s3) · tchip: không có số (t3)
    Idle,
}

/// Viên trạng thái `.pill` (cao 20, chấm 7, chữ 11/600).
#[derive(IntoElement)]
pub struct Pill {
    tone: Tone,
    text: SharedString,
    solid: Option<Rgba>,
    small: bool,
}

impl Pill {
    pub fn new(tone: Tone, text: impl Into<SharedString>) -> Self {
        Self { tone, text: text.into(), solid: None, small: false }
    }
    /// Nền + viền đặc 1 màu (themes.css `.th-a .hero .pill{background:#111;border-color:#111}`).
    pub fn solid(mut self, c: Rgba) -> Self {
        self.solid = Some(c);
        self
    }
    /// Thẻ ổ hẹp ≤ 500 (app.css `@container hero (max-width:500px){.pill{font-size:11px;padding:3px 8px}}` → lề 8).
    pub fn small(mut self, v: bool) -> Self {
        self.small = v;
        self
    }
}

impl RenderOnce for Pill {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = &theme(cx).css;
        // app.css: warn/bad dùng màu viết cứng cho viền + nền; themes.css `.th .pill.ok` theo --ok
        let (fg, border, bg) = match self.tone {
            Tone::Ok => (p.ok, alpha(p.ok, 0.35), alpha(p.ok, 0.08)),
            Tone::Warn => (p.warn, rgba(245, 181, 68, 0.3), rgba(245, 181, 68, 0.07)),
            Tone::Bad => (p.bad, rgba(255, 107, 107, 0.3), rgba(255, 107, 107, 0.07)),
            Tone::Idle => (p.t2, p.line2, p.s3),
        };
        let (border, bg) = match self.solid {
            Some(c) => (c, c),
            None => (border, bg),
        };
        let fg = if self.solid.is_some() && self.tone == Tone::Idle { rgb(0xdddddd) } else { fg };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(7.))
            .h(px(20.))
            .px(px(if self.small { 8. } else { 9. }))
            .border_1()
            .border_color(border)
            .rounded(px(999.))
            .bg(bg)
            .child(div().size(px(7.)).rounded(px(3.5)).bg(fg))
            .child(label(window, self.text, 11., true, 15.95, fg))
    }
}

/// Chip nhiệt độ `.tchip` (mono 10/600, chấm 6).
#[derive(IntoElement)]
pub struct TChip {
    tone: Tone,
    text: SharedString,
}

impl TChip {
    pub fn new(tone: Tone, text: impl Into<SharedString>) -> Self {
        Self { tone, text: text.into() }
    }
}

impl RenderOnce for TChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = &theme(cx).css;
        let fg = match self.tone {
            Tone::Ok => p.ok,
            Tone::Warn => p.warn,
            Tone::Bad => p.bad,
            Tone::Idle => p.t3,
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(5.))
            .child(div().size(px(6.)).rounded(px(3.)).bg(fg))
            .child(mono_label(window, self.text, 10., true, 14.5, fg))
    }
}

// ---------------------------------------------------------------- segmented

/// Nhóm chọn 1 `.seg` (cao 30, hở 3 đồng tâm, nút 22, chữ mono 11/600).
#[derive(IntoElement)]
pub struct Seg {
    id: ElementId,
    items: Vec<SharedString>,
    on: usize,
    on_pick: Option<Box<dyn Fn(usize, &mut Window, &mut App) + 'static>>,
}

impl Seg {
    pub fn new(id: impl Into<ElementId>, items: impl IntoIterator<Item = impl Into<SharedString>>, on: usize) -> Self {
        Self { id: id.into(), items: items.into_iter().map(Into::into).collect(), on, on_pick: None }
    }
    pub fn on_pick(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Seg {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = &theme(cx).css;
        let pick = self.on_pick.map(std::rc::Rc::new);
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .h(px(30.))
            .p(px(3.))
            .border_1()
            .border_color(p.line)
            .rounded(px(999.))
            .bg(p.s1)
            .children(self.items.into_iter().enumerate().map(|(i, t)| {
                let on = i == self.on;
                let pick = pick.clone();
                div()
                    .id(("seg-item", i))
                    .flex()
                    .items_center()
                    .h(px(22.))
                    .px(px(10.))
                    .rounded(px(999.))
                    .when(on, |d| d.bg(p.s3))
                    .child(mono_label(window, t, 11., true, 14.52, if on { p.t1 } else { p.t2 }))
                    .when_some(pick, |d, f| d.cursor_pointer().when(!on, |d| d.hover(|s| s.bg(p.s2))).on_click(move |_, w, cx| f(i, w, cx)))
            }))
    }
}

// ---------------------------------------------------------------- công tắc

/// Công tắc `.tg` 34×20: núm 14 cách viền trong 3.
#[derive(IntoElement)]
pub struct Toggle {
    id: ElementId,
    on: bool,
    disabled: bool,
    on_toggle: Option<Box<dyn Fn(bool, &mut Window, &mut App) + 'static>>,
}

impl Toggle {
    pub fn new(id: impl Into<ElementId>, on: bool) -> Self {
        Self { id: id.into(), on, disabled: false, on_toggle: None }
    }
    pub fn disabled(mut self, d: bool) -> Self {
        self.disabled = d;
        self
    }
    pub fn on_toggle(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Toggle {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = &theme(cx).css;
        let (bg, border, knob, x) =
            if self.on { (alpha(p.ok, 0.22), alpha(p.ok, 0.5), p.ok, 17.) } else { (p.s3, p.line2, p.t3, 3.) };
        let on = self.on;
        div()
            .id(self.id)
            .relative()
            .flex_none()
            .w(px(34.))
            .h(px(20.))
            .border_1()
            .border_color(border)
            .rounded(px(999.))
            .bg(bg)
            .when(self.disabled, |d| d.opacity(0.5))
            .child(div().absolute().left(px(x)).top(px(3.)).size(px(14.)).rounded(px(7.)).bg(knob))
            .when_some(self.on_toggle.filter(|_| !self.disabled), |d, f| d.cursor_pointer().hover(|s| s.border_color(p.t2)).on_click(move |_, w, cx| f(!on, w, cx)))
    }
}

// ---------------------------------------------------------------- thanh

/// Thanh chỉ số `.mbar` (ô cảm biến): phần đầy `frac`, vạch mốc `mark` (0…1). Cao / gạch chéo theo chủ đề.
#[derive(IntoElement)]
pub struct MBar {
    frac: f32,
    color: Rgba,
    mark: Option<f32>,
    w: f32,
    fluid: bool,
    track: Option<Rgba>,
    mark_color: Option<Rgba>,
}

impl MBar {
    pub fn new(w: f32, frac: f32, color: Rgba) -> Self {
        Self { frac, color, mark: None, w, fluid: false, track: None, mark_color: None }
    }
    /// Rộng hết khung cha (ô chỉ số trang chủ co giãn theo bento); phần đầy + vạch mốc tính theo %.
    pub fn fluid(frac: f32, color: Rgba) -> Self {
        Self { fluid: true, ..Self::new(0., frac, color) }
    }
    /// Màu rãnh (B ô đang chọn rgba(0,0,0,.15) · D card-l2).
    pub fn track(mut self, c: Rgba) -> Self {
        self.track = Some(c);
        self
    }
    /// Màu vạch mốc (B ô đang chọn rgba(0,0,0,.3) · D #c8c8c0).
    pub fn mark_color(mut self, c: Rgba) -> Self {
        self.mark_color = Some(c);
        self
    }
    pub fn mark(mut self, m: f32) -> Self {
        self.mark = Some(m);
        self
    }
}

impl RenderOnce for MBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let th = theme(cx);
        let (h, stripes, show_mark) = skin::mbar(th);
        let f = self.frac.clamp(0., 1.);
        let fluid = self.fluid;
        div()
            .relative()
            .flex_none()
            .map(|d| if fluid { d.w_full() } else { d.w(px(self.w)) })
            .h(px(h))
            .rounded(px(9.))
            .bg(self.track.unwrap_or(th.css.dot_off))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .map(|d| if fluid { d.w(relative(f)) } else { d.w(px(self.w * f)) })
                    .h(px(h))
                    .rounded(px(9.))
                    .bg(self.color)
                    // B: repeating-linear-gradient(135deg, rgba(0,0,0,.38) 0 2px, transparent 2px 5px)
                    // → pattern_slash: chu kỳ dọc hướng 45° = (rộng + hở)·sin45 = 5 → rộng 2,83, hở 4,24
                    .when(stripes, |d| {
                        d.child(div().size_full().rounded(px(9.)).bg(pattern_slash(rgba(0, 0, 0, 0.38), 2.828, 4.243)))
                    }),
            )
            .when_some(self.mark.filter(|_| show_mark), |d, m| {
                let mc = self.mark_color.unwrap_or(rgb(0x3a3e50));
                d.child(
                    div()
                        .absolute()
                        .map(|d| if fluid { d.left(relative(m)) } else { d.left(px(self.w * m)) })
                        .top(px(-3.))
                        .w(px(1.))
                        .h(px(h + 6.))
                        .bg(mc),
                )
            })
    }
}

/// Thanh mảnh `.kb` 4 px (thẻ KPI Dọn dẹp).
#[derive(IntoElement)]
pub struct KBar {
    w: f32,
    frac: f32,
    color: Rgba,
}

impl KBar {
    pub fn new(w: f32, frac: f32, color: Rgba) -> Self {
        Self { w, frac, color }
    }
}

impl RenderOnce for KBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = &theme(cx).css;
        div()
            .flex_none()
            .w(px(self.w))
            .h(px(4.))
            .rounded(px(999.))
            .bg(p.dot_off)
            .child(div().w(px(self.w * self.frac.clamp(0., 1.))).h_full().rounded(px(999.)).bg(self.color))
    }
}

// ---------------------------------------------------------------- nút trượt tháo

/// Nút trượt tháo ổ (Slider.svelte `.eject`): cao 52, núm 42 cách 5. `done` = đã tháo (núm sang phải, chữ trái).
#[derive(IntoElement)]
pub struct Eject {
    text: SharedString,
    done: bool,
    blocked: bool,
    fly: bool,
    hero: bool,
    off: bool,
    skin: Option<(Rgba, Rgba)>,
    drag: f32,
    on_down: Option<Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App) + 'static>>,
}

impl Eject {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into(), done: false, blocked: false, fly: false, hero: false, off: false, skin: None, drag: 0., on_down: None }
    }
    /// Trong thẻ ổ trang chủ: chữ 15 (ui-standard.css `.hero .eject .track-text{font-size:var(--fs-lg)}`).
    pub fn hero(mut self) -> Self {
        self.hero = true;
        self
    }
    /// Chưa cắm ổ (`.eject.off`): mờ 55 %, núm s3 + chấm t3.
    pub fn off(mut self, v: bool) -> Self {
        self.off = v;
        self
    }
    /// Đang kéo: núm lệch `x` px sang phải (Slider.svelte move: knob.left = pad + x, fill = x + pad + kw).
    pub fn drag(mut self, x: f32) -> Self {
        self.drag = x;
        self
    }
    /// Nhấn chuột lên nút (vỏ bắt đầu theo dõi kéo).
    pub fn on_down(mut self, f: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_down = Some(Box::new(f));
        self
    }
    /// Nền + viền riêng (themes.css `.th-a .hero .eject{background:#111;border-color:#111}`).
    pub fn skin(mut self, bg: Rgba, border: Rgba) -> Self {
        self.skin = Some((bg, border));
        self
    }
    /// Cỡ trong khay (ui-standard.css `.flyout .eject`): cao 46, núm 36 cách 4, chữ đã tháo lề trái 16.
    pub fn fly(mut self) -> Self {
        self.fly = true;
        self
    }
    pub fn done(mut self, d: bool) -> Self {
        self.done = d;
        self
    }
    pub fn blocked(mut self, b: bool) -> Self {
        self.blocked = b;
        self
    }
}

impl RenderOnce for Eject {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = &theme(cx).css;
        let (bg, border, fg) = if self.done { (alpha(p.ok, 0.14), alpha(p.ok, 0.4), p.ok) } else { (p.s3, p.line2, p.t2) };
        let (bg, border) = self.skin.unwrap_or((bg, border));
        let (knob_bg, dot) = if self.off { (p.s3, p.t3) } else { (p.ok, rgb(0x0d0e13)) };
        let fs = if self.hero { 15. } else { 13. };
        // ui-standard.css:109 — chấm núm luôn #0d0e13 14 px, kể cả khi bị chặn (`blocked` chỉ còn rung khi thả)
        let _ = self.blocked;
        let (h, knob, gap) = if self.fly { (46., 36., 4.) } else { (52., 42., 5.) };
        let x = self.drag.max(0.);
        let ok = p.ok;
        div()
            .id("eject")
            .relative()
            .w_full()
            .h(px(h))
            .overflow_hidden()
            .when_some(self.on_down, |d, f| d.cursor(CursorStyle::OpenHand).on_mouse_down(MouseButton::Left, f))
            .border_1()
            .border_color(border)
            .rounded(px(999.))
            .bg(bg)
            .flex()
            .items_center()
            .map(|d| if self.done { d.justify_start().pl(px(if self.fly { 16. } else { 22. })) } else { d.justify_end().pr(px(20.)) })
            // khay: chữ GPUI cao hơn Chrome 1 px (đo tâm khối chữ −0,98)
            .when(self.off, |d| d.opacity(0.55))
            // vệt sáng sau núm khi kéo (`.th .eject .fill`: gradient trong suốt → ok 22 %)
            .when(x > 0., |d| {
                d.child(
                    div().absolute().left_0().top_0().bottom_0().w(px(x + gap + knob)).rounded(px(999.)).bg(linear_gradient(
                        90.,
                        linear_color_stop(alpha(ok, 0.), 0.),
                        linear_color_stop(alpha(ok, 0.22), 1.),
                    )),
                )
            })
            .child(label(window, self.text, fs, false, fs * 1.45, fg).when(self.fly, |d| d.relative().top(px(1.))))
            .child(
                div()
                    .absolute()
                    .top(px(gap))
                    .map(|d| if self.done { d.right(px(gap)) } else { d.left(px(gap + x)) })
                    .size(px(knob))
                    .rounded(px(knob / 2.))
                    .bg(knob_bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().size(px(14.)).rounded(px(7.)).bg(dot)),
            )
    }
}

// ---------------------------------------------------------------- thanh trượt chọn số

thread_local! {
    /// Thanh trượt đang được kéo (id) — phần tử dựng lại mỗi khung hình nên trạng thái kéo để ngoài.
    static RANGE_DRAG: std::cell::RefCell<Option<SharedString>> = const { std::cell::RefCell::new(None) };
}

/// Thanh trượt `input[type=range]` (KeyPane.svelte `.sl`): rãnh 4 px, phần đã chọn màu ok, núm 14; chữ số mono bên phải.
/// Bấm hoặc kéo trên rãnh → `on_change(giá trị đã làm tròn theo step)`.
#[derive(IntoElement)]
pub struct Range {
    id: SharedString,
    min: f32,
    max: f32,
    step: f32,
    val: f32,
    w: f32,
    text: SharedString,
    bare: bool,
    plain: bool,
    on_change: Option<std::rc::Rc<dyn Fn(f32, &mut Window, &mut App) + 'static>>,
}

impl Range {
    /// Không vẽ ô chữ bên phải (người dùng tự đặt số bên cạnh).
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }
    /// Thanh trắng mảnh, núm 12 không viền, không ô chữ (Mixer).
    pub fn plain(mut self) -> Self {
        (self.bare, self.plain) = (true, true);
        self
    }
    pub fn new(id: impl Into<SharedString>, min: f32, max: f32, step: f32, val: f32) -> Self {
        Self { id: id.into(), min, max, step, val, w: 130., text: format!("{val}").into(), bare: false, plain: false, on_change: None }
    }
    pub fn w(mut self, w: f32) -> Self {
        self.w = w;
        self
    }
    /// Chữ hiện bên phải (mặc định = giá trị).
    pub fn text(mut self, t: impl Into<SharedString>) -> Self {
        self.text = t.into();
        self
    }
    pub fn on_change(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(std::rc::Rc::new(f));
        self
    }
}

impl RenderOnce for Range {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = &theme(cx).css;
        let (min, max, step, w) = (self.min, self.max, self.step.max(f32::EPSILON), self.w);
        let frac = ((self.val - min) / (max - min).max(f32::EPSILON)).clamp(0., 1.);
        let knob = if self.plain { 12. } else { 14. };
        let (track, fill) = if self.plain { (p.s3, p.t1) } else { (p.line2, p.ok) };
        let x = (w - knob) * frac;
        let id = self.id.clone();
        let cb = self.on_change.clone();
        let last = std::rc::Rc::new(std::cell::Cell::new(self.val));
        let hook = canvas(
            |_, _, _| (),
            move |b, _, window, _| {
                let Some(cb) = cb else { return };
                let pick = move |px_x: Pixels, b: Bounds<Pixels>| {
                    let f = ((f32::from(px_x - b.origin.x) - knob / 2.) / (f32::from(b.size.width) - knob).max(1.)).clamp(0., 1.);
                    ((min + f * (max - min)) / step).round() * step
                };
                let set = {
                    let cb = cb.clone();
                    let last = last.clone();
                    move |v: f32, window: &mut Window, cx: &mut App| {
                        if (v - last.get()).abs() > f32::EPSILON {
                            last.set(v);
                            cb(v, window, cx);
                        }
                    }
                };
                {
                    let (id, set) = (id.clone(), set.clone());
                    window.on_mouse_event(move |e: &MouseDownEvent, ph, window, cx| {
                        if ph == DispatchPhase::Bubble && e.button == MouseButton::Left && b.contains(&e.position) {
                            RANGE_DRAG.with(|d| *d.borrow_mut() = Some(id.clone()));
                            set(pick(e.position.x, b), window, cx);
                        }
                    });
                }
                {
                    let id = id.clone();
                    window.on_mouse_event(move |e: &MouseMoveEvent, ph, window, cx| {
                        if ph == DispatchPhase::Bubble && e.dragging() && RANGE_DRAG.with(|d| d.borrow().as_ref() == Some(&id)) {
                            set(pick(e.position.x, b), window, cx);
                        }
                    });
                }
                window.on_mouse_event(move |_: &MouseUpEvent, ph, _, _| {
                    if ph == DispatchPhase::Bubble {
                        RANGE_DRAG.with(|d| {
                            if d.borrow().as_ref() == Some(&id) {
                                *d.borrow_mut() = None;
                            }
                        });
                    }
                });
            },
        )
        .absolute()
        .size_full();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .relative()
                    .w(px(w))
                    .h(px(18.))
                    .cursor_pointer()
                    .child(div().absolute().top(px(7.)).left_0().w_full().h(px(4.)).rounded(px(2.)).bg(track))
                    .child(div().absolute().top(px(7.)).left_0().w(px(x + knob / 2.)).h(px(4.)).rounded(px(2.)).bg(fill))
                    .child(div().absolute().top(px(9. - knob / 2.)).left(px(x)).size(px(knob)).rounded(px(knob / 2.)).bg(p.t1).when(!self.plain, |d| d.border_2().border_color(p.ok)))
                    .child(hook),
            )
            .when(!self.bare, |d| d.child(div().min_w(px(46.)).flex().justify_end().child(mono_label(window, self.text, 11., true, 14.52, p.t2))))
    }
}

// ---------------------------------------------------------------- pin

/// Icon pin (Pin.svelte): vỏ + núm, ruột đầy theo `pct`; màu theo mức (≤ 15 đỏ, ≤ 35 vàng, còn lại xanh), đang sạc = tia sét.
/// `h` = cao (rộng = 1,6 × cao).
pub fn pin(cx: &App, pct: u8, charging: bool, h: f32) -> Div {
    let p = &theme(cx).css;
    let pct = pct.min(100) as f32;
    let c = if charging || pct > 35. { p.ok } else if pct > 15. { p.warn } else { p.bad };
    let k = h / 20.; // khung gốc 32 × 20
    div()
        .relative()
        .flex_none()
        .w(px(32. * k))
        .h(px(h))
        .child(div().absolute().left(px(1. * k)).top(px(3. * k)).w(px(26. * k)).h(px(14. * k)).rounded(px(3.5 * k)).border(px((1.6 * k).max(1.))).border_color(c))
        .child(div().absolute().left(px(28. * k)).top(px(7.5 * k)).w(px(2.4 * k)).h(px(5. * k)).rounded(px(1. * k)).bg(c))
        .child(
            div()
                .absolute()
                .left(px(3.2 * k))
                .top(px(5.2 * k))
                .w(px(21.6 * k * pct / 100.))
                .h(px(9.6 * k))
                .rounded(px(2. * k))
                .bg(alpha(c, if charging { 0.35 } else { 0.85 })),
        )
        .when(charging, |d| {
            d.child(div().absolute().left(px(8. * k)).top(px(2. * k)).child(crate::icons::lin("bolt", 16. * k, p.t1)))
        })
}

/// Ổ cứng trên thẻ thiết bị (SsdStat.svelte): icon ổ đầy theo % + nhiệt kế đổi màu theo mức báo nóng.
/// `temp` = None khi ổ không trả nhiệt độ → "—". `h` = cao icon.
pub fn drive_gauge(window: &Window, cx: &App, used: u8, temp: Option<i32>, full: u8, hot: i32, h: f32, fs: f32) -> Div {
    let p = &theme(cx).css;
    let k = h / 20.; // khung gốc ổ 32 × 20, nhiệt kế 13 × 20
    let dc = if used >= full { p.warn } else { p.ok };
    let tc = match temp {
        Some(t) if t >= hot => p.bad,
        Some(t) if t >= hot - 10 => p.warn,
        Some(_) => p.ok,
        None => p.t3,
    };
    let line = px((1.6 * k).max(1.));
    let abs = |x: f32, y: f32, w: f32, h: f32| div().absolute().left(px(x * k)).top(px(y * k)).w(px(w * k)).h(px(h * k));
    let disk = div()
        .relative()
        .flex_none()
        .w(px(32. * k))
        .h(px(h))
        .child(abs(1., 3., 30., 14.).rounded(px(3.5 * k)).border(line).border_color(dc))
        .child(abs(3.2, 5.2, 20. * used.min(100) as f32 / 100., 9.6).rounded(px(2. * k)).bg(alpha(dc, 0.85)))
        .child(abs(25., 8.4, 3.2, 3.2).rounded(px(1.6 * k)).bg(dc));
    let level = temp.map_or(0., |t| ((t - 20) as f32 / (hot - 20).max(1) as f32 * 8.).clamp(1.5, 8.));
    let thermo = div()
        .relative()
        .flex_none()
        .w(px(13. * k))
        .h(px(h))
        .child(abs(3.5, 1.5, 6., 13.).rounded(px(3. * k)).border(line).border_color(tc))
        .child(abs(1.5, 10., 10., 10.).rounded(px(5. * k)).border(line).border_color(tc).bg(p.s3))
        .child(abs(4., 12.5, 5., 5.).rounded(px(2.5 * k)).bg(tc))
        .child(abs(5.6, 14. - level, 1.8, level).bg(tc));
    let text = |t: String, c: Rgba| label(window, t, fs, false, fs * 1.45, c);
    let pair = |icon: Div, t: Div| div().flex().flex_none().items_center().gap(px(4.)).child(icon).child(t);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .child(pair(disk, text(format!("{used}%"), p.t2)))
        .child(pair(thermo, text(temp.map_or("—".to_string(), |t| format!("{t}°C")), if temp.is_some() { p.t2 } else { p.t3 })))
}
