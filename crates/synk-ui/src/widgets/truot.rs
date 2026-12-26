//! Nút trượt tháo ổ có hình: khoá kéo, đồng xu, cục tẩy, rút cáp, tên lửa (mock-ui SliderSkin.svelte).
//! Mỗi khung dựng một ảnh SVG theo cỡ thật của rãnh rồi vẽ ra; đứng yên thì dùng lại ảnh cũ.

use super::kern;
use crate::theme::FONT_UI;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use resvg::usvg;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

/// Kiểu nút trượt, lưu trong ui.json (khoá `slider`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Kind {
    Dot,
    Chomp,
    Snake,
    Jump,
    #[default]
    Zip,
    Coin,
    Eraser,
    Usb,
    Rocket,
}

/// (kiểu, tên, câu giải thích) theo thứ tự hiện trong Cài đặt.
pub const KINDS: [(Kind, &str, &str); 9] = [
    (Kind::Dot, "Gốc", "Nút tròn, đổi màu theo chủ đề"),
    (Kind::Chomp, "Ăn chấm", "Nuốt sạch dòng chữ, con bọ đuổi theo"),
    (Kind::Snake, "Rắn săn mồi", "Ăn táo, càng kéo càng dài"),
    (Kind::Jump, "Chạy tới cờ", "Đội gạch ra xu, hạ cờ là tháo xong"),
    (Kind::Zip, "Khoá kéo", "Kéo khoá đóng lại, chữ lộ dần trên vải"),
    (Kind::Coin, "Đồng xu", "Lăn đồng xu vào khe"),
    (Kind::Eraser, "Cục tẩy", "Tẩy sạch dòng chữ"),
    (Kind::Usb, "Rút cáp", "Rút đầu cáp ra khỏi cổng"),
    (Kind::Rocket, "Tên lửa", "Bay từ bệ phóng lên mặt trăng"),
];

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Kind::Dot => "dot",
            Kind::Chomp => "chomp",
            Kind::Snake => "snake",
            Kind::Jump => "jump",
            Kind::Zip => "zip",
            Kind::Coin => "coin",
            Kind::Eraser => "eraser",
            Kind::Usb => "usb",
            Kind::Rocket => "rocket",
        }
    }
    pub fn parse(s: &str) -> Self {
        KINDS.iter().map(|k| k.0).find(|k| k.key() == s).unwrap_or_default()
    }
    /// Quãng nút đi được trên rãnh `w` × `h` (px). Kiểu Gốc tự tính theo núm của nó.
    pub fn span(self, w: f32, h: f32) -> f32 {
        match self {
            Kind::Zip => w - 34.,
            Kind::Coin => w - 44.,
            Kind::Chomp | Kind::Jump => w - h * 1.3,
            Kind::Snake => w - h * 2.15,
            _ => w - h * 1.05,
        }
        .max(1.)
    }
}

/// Động tác thật của từng kiểu: chữ trên rãnh phải nói đúng việc tay đang làm.
pub fn wording(k: Kind, text: &str) -> String {
    let verb = match k {
        Kind::Dot => return text.to_string(),
        Kind::Chomp => "ăn hết",
        Kind::Snake => "lùa rắn",
        Kind::Jump => "chạy",
        Kind::Zip => "kéo khoá",
        Kind::Coin => "lăn xu",
        Kind::Eraser => "tẩy",
        Kind::Usb => "rút cáp",
        Kind::Rocket => "phóng",
    };
    let mut cap = verb.chars();
    let first = cap.next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
    text.replace("Trượt để", &format!("{first}{} để", cap.as_str())).replace("trượt để", &format!("{verb} để"))
}

/// Kiểu đang dùng cho Trang chủ và khay.
#[derive(Clone, Copy, Default)]
struct Chosen(Kind);
impl Global for Chosen {}

pub fn chosen(cx: &App) -> Kind {
    cx.try_global::<Chosen>().copied().unwrap_or_default().0
}
pub fn choose(cx: &mut App, k: Kind) {
    cx.set_global(Chosen(k));
}

const BACK: Duration = Duration::from_millis(380);
const NUDGE: Duration = Duration::from_millis(160);

/// Chuyển động và ảnh đang giữ của một nút trên màn hình.
struct Slot {
    from: f32,
    to: f32,
    at: Instant,
    dur: Duration,
    /// đang nhích nhẹ khi bấm mà không kéo
    nudge: bool,
    sig: String,
    img: Option<Arc<RenderImage>>,
}

impl Default for Slot {
    fn default() -> Self {
        Self { from: 0., to: 0., at: Instant::now(), dur: Duration::ZERO, nudge: false, sig: String::new(), img: None }
    }
}

impl Slot {
    fn pos(&self, now: Instant) -> f32 {
        let t = if self.dur.is_zero() { 1. } else { (now.saturating_duration_since(self.at).as_secs_f32() / self.dur.as_secs_f32()).min(1.) };
        self.from + (self.to - self.from) * (1. - (1. - t).powi(3))
    }
    fn glide(&mut self, to: f32, dur: Duration, now: Instant) {
        self.from = self.pos(now);
        self.to = to;
        self.at = now;
        self.dur = dur;
    }
    /// Vị trí khung này: đang kéo thì theo chuột, không thì trôi về chỗ nghỉ (0, hoặc 1 khi đang tháo / đã ngắt).
    fn step(&mut self, drag: Option<f32>, rest: f32, now: Instant) -> f32 {
        if let Some(p) = drag {
            (self.from, self.to, self.dur, self.nudge) = (p, p, Duration::ZERO, false);
            return p;
        }
        if self.nudge && now.saturating_duration_since(self.at) >= self.dur {
            self.nudge = false;
        }
        if !self.nudge && self.to != rest {
            self.glide(rest, BACK, now);
        }
        self.pos(now)
    }
}

#[derive(Default)]
struct Slots(HashMap<SharedString, Slot>);
impl Global for Slots {}

/// Bấm nhẹ không kéo: nút nhích một chút cho biết là kéo được.
pub fn nudge(cx: &mut App, id: &str) {
    if let Some(s) = cx.default_global::<Slots>().0.get_mut(id) {
        s.glide(0.1, NUDGE, Instant::now());
        s.nudge = true;
    }
}

type OnDown = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App) + 'static>;

/// Nút trượt có hình. `id` phải khác nhau giữa các nút cùng hiện.
#[derive(IntoElement)]
pub struct Skin {
    id: SharedString,
    kind: Kind,
    label: SharedString,
    w: f32,
    h: f32,
    drag: Option<f32>,
    rest: bool,
    done: bool,
    blocked: bool,
    off: bool,
    on_down: Option<OnDown>,
}

impl Skin {
    pub fn new(id: impl Into<SharedString>, kind: Kind, label: impl Into<SharedString>, w: f32, h: f32) -> Self {
        Self { id: id.into(), kind, label: wording(kind, &label.into()).into(), w: w.max(60.).round(), h, drag: None, rest: false, done: false, blocked: false, off: false, on_down: None }
    }
    /// Quãng đang kéo (px); 0 = không kéo.
    pub fn drag(mut self, x: f32) -> Self {
        self.drag = (x > 0.).then(|| (x / self.kind.span(self.w, self.h)).clamp(0., 1.));
        self
    }
    pub fn done(mut self, v: bool) -> Self {
        self.done = v;
        self.rest |= v;
        self
    }
    /// Đang tháo / đang nối lại: nút nằm ở cuối rãnh.
    pub fn busy(mut self, v: bool) -> Self {
        self.rest |= v;
        self
    }
    pub fn blocked(mut self, v: bool) -> Self {
        self.blocked = v;
        self
    }
    pub fn off(mut self, v: bool) -> Self {
        self.off = v;
        self
    }
    pub fn on_down(mut self, f: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_down = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Skin {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (w, h) = (self.w, self.h);
        let scale = window.scale_factor();
        let now = Instant::now();
        let slot = cx.default_global::<Slots>().0.entry(self.id.clone()).or_default();
        let p = slot.step(self.drag, if self.rest { 1. } else { 0. }, now);
        let moving = slot.dur > now.saturating_duration_since(slot.at);
        // làm tròn theo nửa điểm ảnh: đứng yên hoặc nhích quá ít thì khỏi dựng lại
        let q = (p * w * scale * 2.).round();
        // đồng hồ cho các kiểu trò chơi: chỉ chạy khi tay đang kéo / nút đang trôi, đứng yên thì khỏi dựng lại
        static T0: LazyLock<Instant> = LazyLock::new(Instant::now);
        let live = matches!(self.kind, Kind::Chomp | Kind::Snake | Kind::Jump) && (self.drag.is_some() || moving);
        let t = if live { (now.saturating_duration_since(*T0).as_millis() / 30 * 30) as f32 } else { 0. };
        let look = Look { kind: self.kind, w, h, label: self.label.clone(), rest: self.rest, done: self.done, blocked: self.blocked, t };
        let sig = format!("{:?}|{t}|{w}|{h}|{scale}|{q}|{}|{}|{}|{}", self.kind, self.label, self.rest, self.done, self.blocked);
        let mut image = slot.img.clone();
        if slot.sig != sig || image.is_none() {
            if let Some(new) = raster(&look.svg(p), (w * scale).round() as u32, (h * scale).round() as u32) {
                let slot = cx.default_global::<Slots>().0.entry(self.id.clone()).or_default();
                slot.sig = sig;
                if let Some(old) = slot.img.replace(new.clone()) {
                    cx.drop_image(old, Some(window));
                }
                image = Some(new);
            }
        }
        if moving {
            window.request_animation_frame();
        }
        div()
            .id(self.id)
            .relative()
            .w_full()
            .h(px(h))
            .flex_none()
            .rounded(px(h / 2.))
            .overflow_hidden()
            .font_features(kern())
            .when(self.off, |d| d.opacity(0.5))
            .when_some(self.on_down, |d, f| d.cursor(CursorStyle::OpenHand).on_mouse_down(MouseButton::Left, f))
            .when_some(image, |d, i| d.child(img(i).w_full().h(px(h)).rounded(px(h / 2.)).object_fit(ObjectFit::Fill)))
            .child(div().absolute().inset_0().rounded(px(h / 2.)).border_1().border_color(Rgba { r: 1., g: 1., b: 1., a: 0.08 }))
    }
}

/// Dựng SVG ra ảnh. Chỉ nạp font đi kèm app: bộ dựng SVG của GPUI quét mọi font trong máy ở lần đầu, máy nhiều font bị khựng.
fn raster(svg: &str, w: u32, h: u32) -> Option<Arc<RenderImage>> {
    static OPTS: LazyLock<usvg::Options<'static>> = LazyLock::new(|| {
        let mut o = usvg::Options { font_family: FONT_UI.into(), ..Default::default() };
        let db = o.fontdb_mut();
        db.load_font_data(include_bytes!("../../assets/fonts/BeVietnamPro-Regular.ttf").to_vec());
        db.load_font_data(include_bytes!("../../assets/fonts/BeVietnamPro-SemiBold.ttf").to_vec());
        o
    });
    let tree = usvg::Tree::from_str(svg, &OPTS).inspect_err(|e| eprintln!("synk-ui: nút trượt: {e}")).ok()?;
    let mut pm = resvg::tiny_skia::Pixmap::new(w, h)?;
    let fit = resvg::tiny_skia::Transform::from_scale(w as f32 / tree.size().width(), h as f32 / tree.size().height());
    resvg::render(&tree, fit, &mut pm.as_mut());
    // nền kín cả rãnh nên không cần bỏ nhân trước độ trong; GPUI đọc BGRA
    let mut px = pm.take();
    px.chunks_exact_mut(4).for_each(|c| c.swap(0, 2));
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(w, h, px)?)])))
}

fn circle(s: &mut String, x: f32, y: f32, r: f32, fill: &str) {
    let _ = write!(s, r##"<circle cx="{x}" cy="{y}" r="{r}" fill="{fill}"/>"##);
}

fn rect(s: &mut String, x: f32, y: f32, w: f32, h: f32, fill: &str) {
    let _ = write!(s, r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{fill}"/>"##);
}

/// Mọi thứ quyết định hình vẽ, trừ vị trí nút.
struct Look {
    kind: Kind,
    w: f32,
    h: f32,
    label: SharedString,
    rest: bool,
    done: bool,
    blocked: bool,
    /// ms; 0 khi đứng yên
    t: f32,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

impl Look {
    fn words(&self, fill: &str, t: &str, x: f32) -> String {
        let fs = if self.h >= 46. { 13. } else { 11. };
        let dot = if self.blocked && t == self.label.as_ref() { format!(r##"<tspan fill="#ff5a5a" font-size="{}">● </tspan>"##, fs - 3.) } else { String::new() };
        format!(r#"<text x="{x}" y="{}" text-anchor="middle" font-size="{fs}" font-weight="600" fill="{fill}">{dot}{}</text>"#, self.h / 2. + fs * 0.35, esc(t))
    }

    fn svg(&self, p: f32) -> String {
        let (w, h) = (self.w, self.h);
        let mut s = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="{FONT_UI}">"#);
        match self.kind {
            Kind::Dot => {}
            Kind::Chomp => self.chomp(&mut s, p),
            Kind::Snake => self.snake(&mut s, p),
            Kind::Jump => self.jump(&mut s, p),
            Kind::Zip => self.zip(&mut s, p),
            Kind::Coin => self.coin(&mut s, p),
            Kind::Eraser => self.eraser(&mut s, p),
            Kind::Usb => self.usb(&mut s, p),
            Kind::Rocket => self.rocket(&mut s, p),
        }
        s.push_str("</svg>");
        s
    }

    /// "Ăn chấm": con chip xanh nuốt chữ, con bọ đuổi theo (hình vẽ riêng, như GameSkin.svelte).
    fn chomp(&self, s: &mut String, p: f32) {
        let (w, h, c, t) = (self.w, self.h, self.h / 2., self.t);
        let (end, r) = (self.rest, h * 0.3);
        let x = h * 0.6 + p * self.kind.span(w, h);
        let _ = write!(s, r##"<rect width="{w}" height="{h}" fill="#070a1f"/>"##);
        for k in [2.5, 6.5] {
            let _ = write!(s, r##"<rect x="{k}" y="{k}" width="{}" height="{}" rx="{}" fill="none" stroke="#2f45e8" stroke-width="2"/>"##, w - k * 2., h - k * 2., c - k);
        }
        let mut i = h * 1.1;
        while !end && i < w - h {
            if i > x + r {
                circle(s, i, h * 0.78, 2., "#ffd9a8");
            }
            i += 15.;
        }
        if !end {
            circle(s, w - h * 0.55, c, h * 0.14 + (t / 160.).sin() * 1.5, "#ffd9a8");
        }
        let from = if end { 0. } else { x + r * 0.4 };
        let _ = write!(s, r##"<clipPath id="e"><rect x="{from}" width="{}" height="{h}"/></clipPath><g clip-path="url(#e)">{}</g>"##, (w - from).max(0.), self.words("#fff", &self.label, w / 2.));
        let scared = p > 0.55 || end;
        let (bx, k) = (x - h * if scared { 1.3 } else { 0.86 }, h * 0.15);
        if bx > -k && p > 0.04 {
            let col = if scared { "#6f86ff" } else { "#ff6a8b" };
            for d in [-1., 0., 1.] {
                for v in [-1., 1.] {
                    let _ = write!(s, r##"<path d="M{} {c}L{} {}" stroke="{col}" stroke-width="2"/>"##, bx + d * k * 0.7, bx + d * k * 1.2 + (t / 70. + d * 2. + v).sin() * 2., c + v * k * 1.5);
                }
            }
            let _ = write!(s, r##"<ellipse cx="{bx}" cy="{c}" rx="{}" ry="{k}" fill="{col}"/>"##, k * 1.25);
            for v in [-0.4, 0.4] {
                circle(s, bx + k * 0.65, c + v * k, k * 0.3, "#fff");
                circle(s, bx + k * 0.75, c + v * k, k * 0.14, "#101433");
            }
        }
        let m = if end { 0. } else { ((t / 55.).sin().abs()) * r * 0.55 + 1. };
        for d in [-0.5, 0., 0.5] {
            rect(s, x + d * r - 1.5, c - r - 3., 3., 4., "#ffd83d");
            rect(s, x + d * r - 1.5, c + r - 1., 3., 4., "#ffd83d");
        }
        let _ = write!(s, r##"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="#32c879"/>"##, x - r, c - r, r * 2., r * 2., r * 0.45);
        let m = m.max(r * 0.12);
        let _ = write!(s, r##"<path d="M{} {}L{} {}L{} {}Z" fill="#070a1f"/>"##, x - r * 0.15, c + 1., x + r + 1., c + 1. - m, x + r + 1., c + 1. + m);
        circle(s, x + r * 0.12, c - r * 0.45, r * 0.2, "#fff");
        circle(s, x + r * 0.2, c - r * 0.45, r * 0.1, "#101433");
    }

    /// "Rắn săn mồi": nền màn LCD, ăn táo đỏ thì dài thêm.
    fn snake(&self, s: &mut String, p: f32) {
        let (w, h, c, t) = (self.w, self.h, self.h / 2., self.t);
        let end = self.rest;
        let u = (h / 8.).round().max(5.);
        let (x0, span) = (h * 1.45, self.kind.span(w, h));
        let x = x0 + p * span;
        let _ = write!(s, r##"<defs><pattern id="px" width="{u}" height="{u}" patternUnits="userSpaceOnUse"><rect width="{}" height="{}" fill="#142f0a" fill-opacity="0.07"/></pattern></defs><rect width="{w}" height="{h}" fill="#a4c400"/><rect width="{w}" height="{h}" fill="url(#px)"/><rect x="3" y="3" width="{}" height="{}" rx="{}" fill="none" stroke="#1d3310" stroke-width="2"/>"##, u - 1., u - 1., w - 6., h - 6., c - 3.);
        let apples = [0.2, 0.4, 0.6, 0.8].map(|k| x0 + k * span);
        let dip = |at: f32| if end { 0. } else { apples.iter().fold(0f32, |m, a| m.max(1. - (at - a).abs() / (h * 0.45))) * h * 0.22 };
        let got = if end { 4 } else { apples.iter().filter(|a| x >= **a).count() };
        let from = if end { 0. } else { x + u };
        let tx = w / 2. + if end { 0. } else { h * 0.42 };
        let _ = write!(s, r##"<clipPath id="e"><rect x="{from}" width="{}" height="{h}"/></clipPath><g clip-path="url(#e)">{}</g>"##, (w - from).max(0.), self.words("#16290b", &self.label, tx));
        for a in apples {
            if a > x + u && !end {
                let (ay, q) = (h * 0.78, u * 0.48);
                circle(s, a - q * 0.7, ay, q, "#c8321e");
                circle(s, a + q * 0.7, ay, q, "#c8321e");
                circle(s, a, ay + q * 0.5, q, "#c8321e");
                rect(s, a, ay - q * 2.1, q * 1.3, q * 0.8, "#1d5c14");
            }
        }
        let step = u - 1.;
        for i in (0..7 + got * 2).rev() {
            let bx = x - i as f32 * step;
            if bx < -u {
                continue;
            }
            let by = c + dip(bx) + (bx / 9. - t / 260.).sin() * u * 0.75 * (i as f32 / 2.).min(1.);
            rect(s, (bx - u / 2.).round(), (by - u / 2.).round(), u - 1., u - 1., "#16290b");
        }
        let y = c + dip(x);
        let _ = write!(s, r##"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="#16290b"/>"##, x - u * 0.8, y - u * 0.9, u * 1.8, u * 1.8, u * 0.6);
        rect(s, x + u * 0.2, y - u * 0.55, u * 0.35, u * 0.35, "#a4c400");
        rect(s, x + u * 0.2, y + u * 0.2, u * 0.35, u * 0.35, "#a4c400");
    }

    /// "Chạy tới cờ": chiếc ổ cứng có chân chạy trên nền gạch, tới đích thì cờ tụt.
    fn jump(&self, s: &mut String, p: f32) {
        const HERO: [&str; 7] = ["..kkkkkk..", ".kggggggk.", ".kgwkgwkk.", ".kgkkgkkk.", ".kggggggk.", ".kgrrrrgk.", ".kkkkkkkk."];
        let (w, h, t) = (self.w, self.h, self.t);
        let end = self.rest;
        let ground = h - (h * 0.17).round();
        let u = ((h * 0.045 * 2.).floor() / 2.).max(2.);
        let (x0, span) = (h * 0.6, self.kind.span(w, h));
        let x = x0 + p * span;
        let _ = write!(s, r##"<defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4a86f0"/><stop offset="1" stop-color="#8fc3ff"/></linearGradient></defs><rect width="{w}" height="{h}" fill="url(#sky)"/>"##);
        for (k, y) in [(0.3, 0.2), (0.72, 0.14)] {
            let cx = (k * w - p * 26. + w) % w;
            for (dx, r) in [(-7., 4.), (0., 6.), (8., 4.)] {
                circle(s, cx + dx, h * y, r * (h / 52.), "#dbe9ff");
            }
        }
        rect(s, 0., ground, w, h - ground, "#c8602c");
        rect(s, 0., ground, w, 1.5, "#5a2410");
        let mut i = -((p * 60.) % 12.);
        while i < w {
            rect(s, i, ground, 1., h - ground, "#5a2410");
            i += 12.;
        }
        s.push_str(&self.words("#0a1e50", &self.label, w / 2. + 1.));
        s.push_str(&self.words("#fff", &self.label, w / 2.));
        let fx = w - h * 0.42;
        let fy = h * 0.14 + if end { 1. } else { ((p - 0.8) / 0.2).max(0.) } * (ground - h * 0.45);
        rect(s, fx, h * 0.12, 2., ground - h * 0.12, "#eef3f7");
        circle(s, fx + 1., h * 0.12, 2.5, "#ffd83d");
        let _ = write!(s, r##"<path d="M{fx} {fy}L{} {}L{fx} {}Z" fill="#32c879"/>"##, fx - h * 0.28, fy + h * 0.09, fy + h * 0.18);
        let mut hop = 0f32;
        for k in [0.16, 0.7] {
            let bx = x0 + k * span;
            let near = if end { 0. } else { (1. - (x - bx).abs() / (h * 0.5)).max(0.) };
            hop = hop.max((near * std::f32::consts::FRAC_PI_2).sin());
            let hit = end || x > bx;
            let (side, by) = (h * 0.24, h * 0.1 - near * 4.);
            let _ = write!(s, r##"<rect x="{}" y="{by}" width="{side}" height="{side}" fill="{}" stroke="#5a2410" stroke-width="1.2"/>"##, bx - side / 2., if hit { "#9a7350" } else { "#ffb62e" });
            if !hit {
                let _ = write!(s, r##"<text x="{bx}" y="{}" text-anchor="middle" font-size="{}" font-weight="600" fill="#5a2410">?</text>"##, by + side * 0.8, side * 0.85);
            }
            if !end && x > bx && x < bx + h {
                let q = (x - bx) / h;
                circle(s, bx + side, by + side * (1. - q), h * 0.07 * (1. - q * 0.5), "#ffd83d");
            }
        }
        let (hw, hh) = (HERO[0].len() as f32 * u, HERO.len() as f32 * u);
        let (ox, oy) = (x - hw / 2., ground - hh - u * 2. - hop * h * 0.3);
        for (j, row) in HERO.iter().enumerate() {
            for (i, ch) in row.chars().enumerate() {
                let col = match ch {
                    'k' => "#14181f",
                    'g' => "#c9d2dc",
                    'w' => "#ffffff",
                    'r' => "#32c879",
                    _ => continue,
                };
                rect(s, ox + i as f32 * u, oy + j as f32 * u, u + 0.4, u + 0.4, col);
            }
        }
        let leg = hop < 0.1 && (t / 90.) as u32 % 2 == 1;
        rect(s, ox + u * if leg { 1. } else { 2. }, oy + hh, u * 2., u * 2., "#14181f");
        rect(s, ox + u * if leg { 7. } else { 6. }, oy + hh, u * 2., u * 2., "#14181f");
    }

    fn zip(&self, s: &mut String, p: f32) {
        let (w, h, c) = (self.w, self.h, self.h / 2.);
        let zx = 14. + p * self.kind.span(w, h);
        let far = (zx + w * 0.36).max(w + 8.);
        let gape = format!(
            "M{zx} {c} C{} {} {} 4 {far} 4 L{far} {} C{} {} {} {} {zx} {c}Z",
            zx + w * 0.08, h * 0.16, zx + w * 0.2, h - 4., zx + w * 0.2, h - 4., zx + w * 0.08, h * 0.84
        );
        let _ = write!(
            s,
            r##"<defs><clipPath id="g"><path d="{gape}"/></clipPath><clipPath id="l"><rect width="{zx}" height="{h}"/></clipPath>
<linearGradient id="m" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="#f4f4f1"/><stop offset=".5" stop-color="#a9aaa6"/><stop offset="1" stop-color="#6d6e6b"/></linearGradient>
<pattern id="f" width="4" height="4" patternUnits="userSpaceOnUse"><path d="M0 4L4 0" stroke="#000" stroke-opacity=".13"/></pattern></defs>
<rect width="{w}" height="{h}" fill="#5b7440"/><rect width="{w}" height="{h}" fill="url(#f)"/>"##
        );
        for (i, f) in [0.17, 0.42, 0.66, 0.88].into_iter().enumerate() {
            let i = i as f32;
            let _ = write!(
                s,
                r##"<path d="M{} 0q{} {} {} {}M{} {h}q{} {} {} {}" stroke="#2c3b1c" stroke-opacity=".35" stroke-width="2.5" fill="none" stroke-linecap="round"/>"##,
                w * f, 6. + i * 2., h * 0.22, -4. + i * 3., h * 0.4, w * f + 14., -8. + i, -h * 0.2, 5. - i * 2., -h * 0.38
            );
        }
        let big = h * 0.5;
        let _ = write!(
            s,
            r##"<g clip-path="url(#l)"><text x="{}" y="{}" text-anchor="middle" font-size="{big}" font-weight="600" letter-spacing="1" fill="#e6e2c6" opacity=".92">ĐÃ NGẮT</text></g>
<path d="{gape}" fill="#e2501c"/><g clip-path="url(#g)"><rect width="{w}" height="{}" fill="#8f2a08" opacity=".35"/>{}</g>
<path d="{gape}" fill="none" stroke="#33421f" stroke-width="4.5"/><path d="{gape}" fill="none" stroke="#e9e9e4" stroke-width="3.4" stroke-dasharray="1.7 1.7"/>
<path d="M0 {c}H{zx}" stroke="#33421f" stroke-width="5.5"/><path d="M0 {c}H{zx}" stroke="#dcdcd7" stroke-width="4" stroke-dasharray="1.8 1.5"/>
<g transform="translate({zx} {c})"><path d="M-13 -4L3 -8.5Q8 -9 8 -4V4Q8 9 3 8.5L-13 4Z" fill="url(#m)" stroke="#4b4c49" stroke-width=".8"/><path d="M-8 -1.5H2" stroke="#fff" stroke-opacity=".7"/>
<rect x="1" y="-3.5" width="21" height="7" rx="3.5" fill="url(#m)" stroke="#4b4c49" stroke-width=".8"/><rect x="13" y="-1.5" width="6" height="3" rx="1.5" fill="#e2501c"/></g>"##,
            w / 2., c + big * 0.36, h * 0.24, self.words("#fff", &self.label, w / 2. + 8.)
        );
    }

    fn coin(&self, s: &mut String, p: f32) {
        let (w, h, c) = (self.w, self.h, self.h / 2.);
        let r = h * 0.36;
        let slot = w - h * 0.42;
        let cx = h * 0.12 + r + p * (slot + r - h * 0.12 - r);
        let _ = write!(
            s,
            r##"<defs><clipPath id="s"><rect width="{slot}" height="{h}"/></clipPath><clipPath id="a"><rect width="{cx}" height="{h}"/></clipPath><clipPath id="b"><rect x="{cx}" width="{w}" height="{h}"/></clipPath>
<linearGradient id="t" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="#1c2670"/><stop offset=".35" stop-color="#2a3794"/><stop offset="1" stop-color="#3243a8"/></linearGradient>
<radialGradient id="c" cx=".35" cy=".3"><stop offset="0" stop-color="#ffeeb0"/><stop offset=".5" stop-color="#d9b04c"/><stop offset="1" stop-color="#8a6420"/></radialGradient></defs>
<rect width="{w}" height="{h}" fill="url(#t)"/><rect x="1.5" y="1.5" width="{}" height="{}" rx="{c}" fill="none" stroke="#5a6bd6" stroke-opacity=".5" stroke-width="2"/>
<g clip-path="url(#b)">{}</g><g clip-path="url(#a)">{}</g>
<rect x="{}" y="{}" width="6" height="{}" rx="3" fill="#0a0d24" stroke="#c9a64a" stroke-width="1.2"/>
<g clip-path="url(#s)"><circle cx="{}" cy="{}" r="{r}" opacity=".35"/><g transform="translate({cx} {c}) rotate({})">
<circle r="{r}" fill="url(#c)" stroke="#7b5a1c"/><circle r="{}" fill="none" stroke="#7b5a1c" stroke-width="1.6" stroke-dasharray="1 1.4" opacity=".6"/><circle r="{}" fill="none" stroke="#fff0b8" stroke-opacity=".7"/>
<text y="{}" text-anchor="middle" font-size="{}" font-weight="600" fill="#765318">S</text></g></g>"##,
            w - 3., h - 3.,
            self.words("#fff", if self.rest { "" } else { &self.label }, w / 2.), self.words("#ffdf8a", &self.label, w / 2.),
            slot - 3., h * 0.16, h * 0.68, cx + 1.5, c + 2.5, (cx / r).to_degrees(), r * 0.95, r * 0.72, r * 0.38, r * 1.05
        );
    }

    fn eraser(&self, s: &mut String, p: f32) {
        let (w, h, c) = (self.w, self.h, self.h / 2.);
        let (ew, eh) = (h * 0.78, h * 0.5);
        let ex = h * 0.16 + p * (w - h * 0.32 - ew);
        let words = self.words("#4a4a45", &self.label, w / 2.);
        let _ = write!(
            s,
            r##"<defs><linearGradient id="b" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="#e4e2d8"/><stop offset=".3" stop-color="#f6f5ee"/></linearGradient>
<linearGradient id="w" gradientUnits="userSpaceOnUse" x1="{}" x2="{}" y1="0" y2="0"><stop offset="0" stop-color="#000"/><stop offset="1" stop-color="#fff"/></linearGradient>
<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="{w}" height="{h}"><rect width="{w}" height="{h}" fill="url(#w)"/></mask></defs><rect width="{w}" height="{h}" fill="url(#b)"/>"##,
            ex + ew * 0.3, ex + ew * 0.95
        );
        if self.rest {
            s.push_str(&words);
        } else {
            let _ = write!(s, r#"<g mask="url(#m)">{words}</g>"#);
            for i in 0..26 {
                let x = (i as f32 + 0.5) / 26. * (w - h) + 8.;
                if x < ex {
                    let _ = write!(s, r##"<circle cx="{x}" cy="{}" r="{}" fill="#c96a78"/>"##, h * 0.2 + (i * 37 % 23) as f32 / 23. * h * 0.64, 0.7 + (i * 13 % 5) as f32 / 5.);
                }
            }
        }
        let rot = -4. + if p > 0. && p < 1. { (p * 34.).sin() * 8. } else { 0. };
        let _ = write!(
            s,
            r##"<g transform="translate({ex} {}) rotate({rot} {} {})"><path d="M4 {}H{}q3 0 3 -3V6" stroke="#000" stroke-opacity=".18" stroke-width="5" fill="none"/>
<path d="M{} 2l5 3v{}l-5 3zM2 {}l5 5H{}l-3 -5z" fill="#a94a5b"/><rect width="{ew}" height="{eh}" rx="3.5" fill="#e5808f"/><path d="M3 1.5H{}" stroke="#ffc3cb" stroke-width="1.6" stroke-linecap="round"/>
<text x="{}" y="{}" text-anchor="middle" font-size="{}" font-weight="600" fill="#a94a5b">tẩy</text></g>"##,
            c - eh / 2., ew / 2., eh / 2., eh + 3., ew + 2., ew - 1., eh - 3., eh - 1., ew + 2., ew - 3., ew / 2., eh / 2. + h * 0.082, h * 0.24
        );
    }

    fn usb(&self, s: &mut String, p: f32) {
        let (w, h, c) = (self.w, self.h, self.h / 2.);
        let ux = h * 0.72 + p * (w - h * 1.75);
        let sag = h * 0.34 * (1. - p);
        let cable = format!("M{} {c} C{} {} {} {} {} {c}", ux + h * 0.6, ux + h * 1.1, c + sag, w - h * 0.9, c - sag, w + 4.);
        let _ = write!(
            s,
            r##"<defs><linearGradient id="p" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="#f1f3f4"/><stop offset=".5" stop-color="#b4babf"/><stop offset="1" stop-color="#7d848a"/></linearGradient>
<linearGradient id="h" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="#55585f"/><stop offset="1" stop-color="#1f2126"/></linearGradient></defs>
<rect width="{w}" height="{h}" fill="#17302d"/><path d="M0 1H{w}" stroke="#000" stroke-opacity=".5" stroke-width="3"/>
<path d="{cable}" stroke="#0b1716" stroke-width="7" fill="none"/><path d="{cable}" stroke="#3a4a48" stroke-width="4" fill="none"/>
<g paint-order="stroke" stroke="#17302d" stroke-width="7" stroke-linejoin="round">{}</g>
<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="#2c3035" stroke="#4d535a"/><rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="#050607"/><circle cx="{}" cy="{c}" r="3" fill="{}"/>"##,
            self.words("#eafff4", &self.label, if self.rest { w * 0.47 } else { w / 2. + h * 0.4 }),
            -h * 0.3, h * 0.12, h * 0.86, h * 0.76, h * 0.16,
            h * 0.36, c - h * 0.17, h * 0.22, h * 0.34, h * 0.08,
            h * 0.2, if p > 0.12 { "#ff6b57" } else { "#32c879" }
        );
        if p > 0.03 && p < 0.3 {
            for k in [-5., 0., 5.] {
                let _ = write!(s, r##"<path d="M{} {}l{} {k}" stroke="#ffd76a" stroke-width="1.6" stroke-linecap="round" opacity="{}"/>"##, h * 0.62, c + k, 5. + p * 20., 1. - p * 3.);
            }
        }
        let (a, b) = (-h * 0.1, h * 0.2);
        let _ = write!(
            s,
            r##"<g transform="translate({ux} {c})"><rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="url(#p)"/><rect y="{}" width="{}" height="{}" rx="{}" fill="url(#h)" stroke="#0b0c0e"/>
<path d="M{} {a}v{b}M{} {a}v{b}M{} {a}v{b}" stroke="#8b9098" stroke-width="1.4" stroke-linecap="round"/></g>"##,
            -h * 0.3, -h * 0.13, h * 0.34, h * 0.26, h * 0.08, -h * 0.24, h * 0.56, h * 0.48, h * 0.12, h * 0.2, h * 0.28, h * 0.36
        );
    }

    fn rocket(&self, s: &mut String, p: f32) {
        let (w, h, c) = (self.w, self.h, self.h / 2.);
        let rx = h * 0.5 + p * (w - h * 1.32);
        let _ = write!(
            s,
            r##"<defs><linearGradient id="n" x1="0" x2="1" y1="0" y2="0"><stop offset="0" stop-color="#171335"/><stop offset=".6" stop-color="#2b2061"/><stop offset="1" stop-color="#4a2f80"/></linearGradient>
<linearGradient id="j" x1="1" x2="0" y1="0" y2="0"><stop offset="0" stop-color="#fff3b0"/><stop offset=".25" stop-color="#ff9a3d"/><stop offset="1" stop-color="#ff4d6d" stop-opacity="0"/></linearGradient>
<radialGradient id="o" cx=".35" cy=".35"><stop offset="0" stop-color="#fffbe8"/><stop offset="1" stop-color="#d3c9a6"/></radialGradient></defs><rect width="{w}" height="{h}" fill="url(#n)"/>"##
        );
        for i in 0..22 {
            let _ = write!(
                s,
                r##"<circle cx="{}" cy="{}" r="{}" fill="#fff" opacity="{}"/>"##,
                (i * 61 % 97) as f32 / 97. * w, 3. + (i * 29 % 19) as f32 / 19. * (h - 6.), 0.5 + (i * 7 % 4) as f32 / 4., 0.35 + (i % 5) as f32 * 0.14
            );
        }
        let _ = write!(
            s,
            r##"<g transform="translate({} {c})"><circle r="{}" fill="url(#o)"/><circle cx="{}" cy="{}" r="{}" fill="#b9ad86"/><circle cx="{}" cy="{}" r="{}" fill="#b9ad86"/><circle cx="{}" cy="{}" r="{}" fill="#b9ad86"/></g>"##,
            w - h * 0.5, h * 0.33, -h * 0.1, -h * 0.1, h * 0.07, h * 0.11, h * 0.06, h * 0.1, -h * 0.07, h * 0.15, h * 0.04
        );
        let _ = write!(
            s,
            r##"<path d="M{} {c}L{} {}V{}Z" fill="url(#j)" opacity="{}"/>{}<g transform="translate({rx} {c}) scale({})">
<path d="M-9 -7L-17 -13V-3zM-9 7L-17 13V3z" fill="#ff5d73"/><path d="M-13 -7H4Q15 -6 20 0Q15 6 4 7H-13Z" fill="#f5f6fb"/><path d="M8 -6.5Q15.5 -5 20 0Q15.5 5 8 6.5Z" fill="#ff5d73"/>
<circle cx="1" r="3.6" fill="#64d5f0" stroke="#5b5f86" stroke-width="1.3"/><rect x="-16" y="-4" width="3.5" height="8" rx="1" fill="#5b5f86"/></g>"##,
            (rx - 16. - p * w * 0.55).max(-20.), rx - h * 0.22, c - h * 0.13, c + h * 0.13,
            if self.done { 0. } else { (p * 5.).min(1.) },
            self.words("#fff", &self.label, if self.rest { w * 0.42 } else { w / 2. }), h / 52.
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Duration, Instant, Kind, Look, Slot, BACK, KINDS};

    #[test]
    fn keys_round_trip_and_unknown_falls_back() {
        for (k, _, _) in KINDS {
            assert_eq!(Kind::parse(k.key()), k);
        }
        assert_eq!(Kind::parse("la"), Kind::Zip);
    }

    #[test]
    fn slot_follows_drag_then_returns() {
        let t = Instant::now();
        let mut s = Slot::default();
        assert_eq!(s.step(Some(0.6), 0., t), 0.6);
        let mid = s.step(None, 0., t + Duration::from_millis(1));
        assert!(mid > 0.5, "vừa thả thì chưa về ngay: {mid}");
        assert_eq!(s.step(None, 0., t + BACK * 2), 0.);
        s.step(None, 1., t + BACK * 2);
        assert_eq!(s.step(None, 1., t + BACK * 4), 1.);
    }

    /// Mọi kiểu ra SVG đọc được ở cả hai cỡ, không lọt NaN và nhãn được thoát ký tự.
    #[test]
    fn svg_is_well_formed() {
        for (kind, _, _) in KINDS {
            for (w, h) in [(250., 52.), (264., 40.)] {
                for p in [0., 0.15, 0.6, 1.] {
                    let l = Look { kind, w, h, label: "Trượt để dọn & tháo".into(), rest: p == 1., done: p == 1., blocked: true, t: 300. };
                    let s = l.svg(p);
                    assert!(!s.contains("NaN") && !s.contains("inf"), "{kind:?}");
                    assert!(!s.contains("dọn & tháo"), "{kind:?}");
                    let im = super::raster(&s, w as u32, h as u32).unwrap_or_else(|| panic!("{kind:?}: SVG hỏng"));
                    let px = im.as_bytes(0).expect("có 1 khung");
                    assert!(kind == Kind::Dot || px.iter().skip(3).step_by(4).all(|a| *a == 255), "{kind:?}: hở nền");
                }
            }
        }
    }
}
