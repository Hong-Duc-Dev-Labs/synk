//! Khay hệ thống (app/src/lib/Tray.svelte, GĐ 3): đầu khay (logo + 3 nút), tên ổ + dòng trạng thái, màn chấm nhỏ
//! (frames.ts frameTray / frameView tray), 5 ô chỉ số bấm để đổi màn chấm, nút trượt tháo.
//! Số đo theo cây style chuẩn tools/chuan-ui/chuan/tray-*.json (cỡ mặc định 296×330, container ≤ 360 px:
//! ẩn chữ nhãn ô chỉ số + chấm của chip nhiệt, nhãn nổi màn chấm chỉ hiện khi rê chuột).

use crate::icons::{icon, layered};
use crate::lcd::{
    self,
    chart::{Chart, Series},
    font::{text, text_fit, text_fit_w, text_w},
    Lit,
};
use crate::theme::{skin, theme, Theme};
use super::tray_shots::{self, OnShot, Recents};
use crate::widgets::controls::Eject;
use crate::widgets::truot;
use crate::widgets::{label, mono_label, mono_text, tip, ui_text};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::collections::HashMap;
use std::rc::Rc;

/// Nội dung màn chấm khay (S.trayView).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Ssd,
    Cpu,
    Gpu,
    Ram,
    Net,
}

impl View {
    pub fn parse(s: &str) -> Self {
        match s {
            "cpu" => Self::Cpu,
            "gpu" => Self::Gpu,
            "ram" => Self::Ram,
            "net" => Self::Net,
            _ => Self::Ssd,
        }
    }
}

/// Giai đoạn tháo ổ (eject.svelte.ts Phase).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Live,
    Ejecting,
    Done,
    Reconnecting,
}

/// Lịch sử số liệu (state.svelte.ts H) — 60 điểm, mới nhất ở cuối.
#[derive(Clone, Default, Debug)]
pub struct Hist {
    pub cpu_p: Vec<f32>,
    pub cpu_e: Vec<f32>,
    pub cpu_t: Vec<f32>,
    pub gpu: Vec<f32>,
    /// D.eng[2].h (Video Encode)
    pub enc: Vec<f32>,
    pub gpu_t: Vec<f32>,
    pub ram: Vec<f32>,
    pub ram_t: Vec<f32>,
    pub ssd: Vec<f32>,
    pub net: Vec<f32>,
    pub net_u: Vec<f32>,
}

/// Trạng thái khay (S + E của bản Svelte, phần khay đọc).
#[derive(Clone, Debug)]
pub struct TrayState {
    pub cpu: f32,
    pub gpu: f32,
    pub ram: f32,
    pub busy: f32,
    pub net_d: f32,
    pub speed: f32,
    pub read: f32,
    pub dirty: f32,
    pub cpu_t: Option<f32>,
    pub gpu_t: Option<f32>,
    pub ram_t: Option<f32>,
    pub ssd_t: Option<f32>,
    pub pch_t: Option<f32>,
    pub hybrid: bool,
    /// (tên ổ = driveName, chữ ổ)
    pub drive: Option<(SharedString, SharedString)>,
    pub view: View,
    pub h: Hist,
    pub phase: Phase,
    pub e_name: SharedString,
    pub e_letter: Option<SharedString>,
    pub note: SharedString,
    pub err: SharedString,
    pub ej_text: SharedString,
    /// số app đang giữ ổ (active().length)
    pub active: usize,
    /// bước tháo đang chạy (E.steps st = 'run')
    pub run_step: Option<SharedString>,
    /// nấc tốc độ sóng (WV.lv)
    pub wave: usize,
    /// độ trượt giữa 2 nhịp 0…1
    pub shift: f32,
    pub step_ms: f32,
}

/// Số điểm hiện của từng nấc sóng (state.svelte.ts WAVES.pts).
pub(crate) const WAVE_PTS: [usize; 5] = [60, 44, 32, 22, 14];

/// Ngưỡng nhiệt vàng / đỏ (frames.ts TH).
pub(crate) fn th(kind: View) -> (f32, f32) {
    match kind {
        View::Cpu => (80., 90.),
        View::Gpu => (78., 85.),
        View::Ram => (55., 65.),
        View::Ssd => (55., 70.),
        View::Net => (60., 75.),
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum TCls {
    Ok,
    Warn,
    Bad,
    Na,
}

pub(crate) fn tcls(kind: View, t: Option<f32>) -> TCls {
    match t {
        None => TCls::Na,
        Some(t) => {
            let (w, b) = th(kind);
            if t >= b {
                TCls::Bad
            } else if t >= w {
                TCls::Warn
            } else {
                TCls::Ok
            }
        }
    }
}

// ---------------------------------------------------------------- thang ổn định (lcd.ts niceMax / stableMax)

fn nice_max(v: f32, floor: f32) -> f32 {
    let x = (v * 1.05).max(floor);
    let p = 10f32.powf(x.log10().floor());
    for k in [1., 2., 2.5, 5., 10.] {
        if k * p >= x {
            return k * p;
        }
    }
    10. * p
}

#[derive(Default)]
struct MaxCache(HashMap<&'static str, f32>);
impl Global for MaxCache {}

pub(crate) fn stable_max(cx: &mut App, key: &'static str, data: &[f32], floor: f32) -> f32 {
    let peak = data.iter().copied().fold(0f32, f32::max);
    let want = nice_max(peak, floor);
    let m = &mut cx.default_global::<MaxCache>().0;
    let v = match m.get(key) {
        Some(&cur) if !(peak * 1.05 > cur || want < cur * 0.4) => cur,
        _ => want,
    };
    m.insert(key, v);
    v
}

// ---------------------------------------------------------------- màn chấm khay (frames.ts frameTray)

fn tray_scale(cols: i32, rows: i32) -> i32 {
    if rows >= 17 && cols >= 52 {
        2
    } else {
        1
    }
}

/// numLayout(cols, rows, digits, sc) → (numCols, r0, gx0)
fn num_layout(rows: i32, digits: usize, sc: i32) -> (i32, i32, i32) {
    let num_cols = text_w(&"0".repeat(digits), sc) + if sc == 2 { 4 } else { 2 };
    let r0 = (rows - 7 * sc).div_euclid(2) + if sc == 2 { 1 } else { 0 };
    (num_cols, r0, num_cols + if sc == 2 { 5 } else { 3 })
}

/// trayBig: số lấp chiều cao (chừa 1 hàng trên/dưới), ≤ 40 % bề ngang; màn quá thấp → None. → (h, r0, numCols, gx0)
fn tray_big(cols: i32, rows: i32, digits: usize) -> Option<(i32, i32, i32, i32)> {
    let mut h = rows - 2;
    if h < 9 {
        return None;
    }
    let z = "0".repeat(digits);
    while h > 7 && text_fit_w(&z, h) as f32 > cols as f32 * 0.4 {
        h -= 1;
    }
    let w = text_fit_w(&z, h);
    Some((h, (rows - h).div_euclid(2), w + 2, w + 4))
}

/// Dựng chấm sáng + biểu đồ cho màn chấm khay (cols × rows).
fn frame_tray(cx: &mut App, th: &'static Theme, st: &TrayState, cols: i32, rows: i32) -> (Lit, Option<Chart>) {
    let (c, cat, cat2, t) = (th.c, th.cat, th.cat2, th.t);
    let mut lit = Lit::default();
    let live = WAVE_PTS[st.wave.min(4)];
    let mk = |from: i32, series: Vec<Series>| {
        let mut ch = Chart::new(from, series);
        ch.top = Some(3.);
        ch.bottom = Some(3.);
        ch.axes = false;
        ch.live = Some(live);
        ch.tag = "lcd2".into();
        ch.shift = st.shift;
        ch.step_ms = st.step_ms;
        ch
    };
    if st.view != View::Ssd {
        // frameView(lit, cols, rows, v, tray = true)
        let v = st.view;
        let val = match v {
            View::Cpu => st.cpu,
            View::Gpu => st.gpu,
            View::Ram => st.ram,
            _ => st.net_d,
        };
        let digits = (if v == View::Net { 3 } else { 2 }).max(format!("{}", val.round() as i64).len());
        let sc = tray_scale(cols, rows);
        let nl = num_layout(rows, digits, sc);
        let bl = tray_big(cols, rows, digits);
        let (num_cols, gx0) = match bl {
            Some((_, _, n, g)) => (n, g),
            None => (nl.0, nl.2),
        };
        let pct = |x: f32, base: Rgba| if x > 85. { c.bad } else { t.digit.unwrap_or(base) };
        let mut big = |x: f32, col: Rgba| {
            let s = format!("{}", x.round() as i64);
            match bl {
                Some((h, r0, _, _)) => {
                    text_fit(&mut lit, &format!("{s:>digits$}"), 2, r0, h, col);
                }
                None => {
                    text(&mut lit, &s, 2, nl.1, sc, col);
                }
            }
        };
        let mut series = Vec::new();
        match v {
            View::Cpu => {
                big(st.cpu, pct(st.cpu, cat.cpu));
                series.push(Series::new(st.h.cpu_p.clone(), 100., cat.cpu, "%").label(if st.hybrid { "nhân P" } else { "CPU" }).warn_at(0.65));
                if st.hybrid {
                    series.push(Series::new(st.h.cpu_e.clone(), 100., cat2.cpu, "%").label("nhân E").no_fill());
                }
                if st.cpu_t.is_some() {
                    series.push(Series::new(st.h.cpu_t.clone(), 100., c.temp, "°C").min(30.).label("nhiệt").no_fill());
                }
            }
            View::Gpu => {
                big(st.gpu, pct(st.gpu, cat.gpu));
                series.push(Series::new(st.h.gpu.clone(), 100., cat.gpu, "%").label("GPU").warn_at(0.65));
                series.push(Series::new(st.h.enc.clone(), 100., cat2.gpu, "%").label("Encode").no_fill());
                if st.gpu_t.is_some() {
                    series.push(Series::new(st.h.gpu_t.clone(), 100., c.temp, "°C").min(30.).label("nhiệt").no_fill());
                }
            }
            View::Ram => {
                big(st.ram, pct(st.ram, cat.ram));
                series.push(Series::new(st.h.ram.clone(), 100., cat.ram, "%").label("RAM").warn_at(0.85));
                if st.ram_t.is_some() {
                    series.push(Series::new(st.h.ram_t.clone(), 90., c.temp, "°C").min(20.).label("nhiệt").no_fill());
                }
            }
            _ => {
                big(st.net_d, t.digit.unwrap_or(cat.net));
                let m1 = stable_max(cx, "nett", &st.h.net, 10.);
                let m2 = stable_max(cx, "netUt", &st.h.net_u, 2.);
                series.push(Series::new(st.h.net.clone(), m1, cat.net, "Mb/s").label("xuống"));
                series.push(Series::new(st.h.net_u.clone(), m2, cat2.net, "Mb/s").label("lên"));
            }
        }
        let mut r = 2;
        while r < rows - 1 {
            lit.set(num_cols + 2, r, t.sep);
            r += 2;
        }
        return (lit, Some(mk(gx0, series)));
    }
    let sc = tray_scale(cols, rows);
    if st.phase == Phase::Done {
        crate::lcd::font::done_mark(&mut lit, cols, rows, c.ok);
        return (lit, None);
    }
    if st.drive.is_none() {
        text(&mut lit, "---", (cols - text_w("---", sc)).div_euclid(2), (rows - 7 * sc).div_euclid(2), sc, t.idle);
        return (lit, None);
    }
    let s = format!("{:>2}", st.speed.round() as i64);
    let col = t.digit.unwrap_or(cat.ssd);
    let gx0 = match tray_big(cols, rows, s.len()) {
        Some((h, r0, _, g)) => {
            text_fit(&mut lit, &s, 1, r0, h, col);
            g
        }
        None => {
            text(&mut lit, &s, 1, (rows - 7 * sc).div_euclid(2), sc, col);
            text_w(&"0".repeat(s.len()), sc) + 1 + if sc == 2 { 4 } else { 2 }
        }
    };
    let mx = stable_max(cx, "ssdT", &st.h.ssd, 20.);
    let ch = mk(gx0, vec![Series::new(st.h.ssd.clone(), mx, cat.ssd, "MB/s").label("ghi").warn_at(140. / mx)]);
    (lit, Some(ch))
}

// ---------------------------------------------------------------- khay

pub type OnView = Rc<dyn Fn(View, &mut Window, &mut App)>;
pub type OnAct = Rc<dyn Fn(&mut Window, &mut App)>;

/// Khay: `Tray::new(state)` + các thao tác (mở cửa sổ chính, chụp, quay, dọn dẹp, đổi màn chấm).
#[derive(IntoElement)]
pub struct Tray {
    st: TrayState,
    on_view: Option<OnView>,
    on_open: Option<OnAct>,
    on_cap: Option<OnAct>,
    on_rec: Option<OnAct>,
    on_boost: Option<OnAct>,
    /// 1.0.9: nút phóng to (mở Trang chủ) + nút ✕ (ẩn khay)
    on_expand: Option<OnAct>,
    on_hide: Option<OnAct>,
    backdrop: Option<Rgba>,
    on_grip: Option<OnGrip>,
    on_grip_hover: Option<OnHover>,
    grip_on: bool,
    /// 09/12: thiết bị đang cắm (TrayDevs.svelte) — ảnh nhỏ, pin, điều khiển nhanh
    devs: Vec<super::home::DevCard>,
    on_dev_act: Option<super::home::OnDevAct>,
    /// bấm thẻ thiết bị: mở cửa sổ chính đúng thiết bị đó
    on_dev_open: Option<Rc<dyn Fn(SharedString, &mut Window, &mut App)>>,
    /// 1.0.13: khay tháo được ổ thật (trước chỉ vẽ nút trượt) + nút "Kết nối lại ổ" khi đã tháo (Tray.svelte)
    on_eject_down: Option<Rc<dyn Fn(f32, &mut Window, &mut App)>>,
    eject_drag: f32,
    on_reconnect: Option<OnAct>,
    hold: Hold,
    on_hold: Option<OnHold>,
    /// recent captures (strip, menu, preview); None = not drawn
    recents: Option<(Recents, OnShot)>,
}

/// App và tiến trình nền đang giữ ổ, hiện ngay trong khay (mock-ui TrayHold.svelte).
#[derive(Clone, Default)]
pub struct Hold {
    pub open: bool,
    pub apps: Vec<super::home::Blocker>,
    pub tools: Vec<SharedString>,
    /// app đang chờ bấm lần hai để buộc tắt
    pub armed: Option<SharedString>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum HoldAct {
    Toggle,
    /// tắt tiến trình nền, đóng lịch sự các app còn lại
    CloseAll,
    KillTools,
    /// đóng lịch sự, app tự hỏi lưu
    Close(SharedString),
    /// buộc tắt hoặc thoát hẳn: bấm lần đầu chỉ đổi chữ, bấm lần hai mới làm
    Kill(SharedString),
}
pub type OnHold = Rc<dyn Fn(HoldAct, &mut Window, &mut App)>;

const HOLD_ROW: f32 = 34.;
const HOLD_LIST: f32 = 170.;

impl Hold {
    fn count(&self) -> usize {
        self.apps.len() + self.tools.len()
    }
    /// chiều cao khối, chưa tính khe
    fn height(&self) -> f32 {
        let rows = self.apps.len() + usize::from(!self.tools.is_empty());
        if rows == 0 {
            return 0.;
        }
        36. + if self.open { (rows as f32 * HOLD_ROW).min(HOLD_LIST) } else { 0. }
    }
}

/// Thẻ thiết bị trong lưới 2 cột, và thẻ lẻ cuối nằm ngang cả hàng.
const DEV_CARD: f32 = 107.;
const DEV_FLAT: f32 = 48.;

/// Chiều cao lưới thiết bị (khe 6).
fn grid_h(devs: usize) -> f32 {
    let rows = devs / 2;
    let odd = devs % 2;
    rows as f32 * DEV_CARD + odd as f32 * DEV_FLAT + (rows + odd).saturating_sub(1) as f32 * 6.
}

/// Khối giữa khay (thiết bị + app giữ ổ), chưa tính khe.
fn mid_h(devs: usize, hold: &Hold) -> f32 {
    let d = grid_h(devs);
    let h = hold.height();
    d + h + if d > 0. && h > 0. { 10. } else { 0. }
}

/// Khay cần cao bao nhiêu để không hàng nào bị cắt (px).
pub fn need_h(devs: usize, hold: &Hold, reconnect: bool, recent: f32) -> f32 {
    let mid = mid_h(devs, hold);
    270. + 64. + if mid > 0. { mid + 10. } else { 0. } + if reconnect { 42. } else { 0. } + if recent > 0. { recent + 10. } else { 0. }
}

pub type OnGrip = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;
pub type OnHover = Rc<dyn Fn(bool, &mut Window, &mut App)>;

impl Tray {
    pub fn devices(mut self, v: Vec<super::home::DevCard>) -> Self {
        self.devs = v;
        self
    }
    pub fn on_dev_open(mut self, f: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_dev_open = Some(Rc::new(f));
        self
    }
    pub fn on_dev_act(mut self, f: impl Fn(super::home::DevAct, &mut Window, &mut App) + 'static) -> Self {
        self.on_dev_act = Some(Rc::new(f));
        self
    }
    pub fn new(st: TrayState) -> Self {
        Self {
            st,
            on_view: None,
            on_open: None,
            on_cap: None,
            on_rec: None,
            on_boost: None,
            on_expand: None,
            on_hide: None,
            backdrop: None,
            devs: Vec::new(),
            on_dev_act: None,
            on_dev_open: None,
            on_grip: None,
            on_grip_hover: None,
            grip_on: false,
            on_eject_down: None,
            eject_drag: 0.,
            on_reconnect: None,
            hold: Hold::default(),
            on_hold: None,
            recents: None,
        }
    }
    pub fn recents(mut self, r: Recents, f: impl Fn(tray_shots::Act, &mut Window, &mut App) + 'static) -> Self {
        self.recents = Some((r, Rc::new(f)));
        self
    }
    pub fn hold(mut self, h: Hold, f: impl Fn(HoldAct, &mut Window, &mut App) + 'static) -> Self {
        self.hold = h;
        self.on_hold = Some(Rc::new(f));
        self
    }

    /// Dòng "N app đang giữ ổ" + danh sách mở ra được.
    fn hold_view(&self, window: &Window, p: &'static crate::theme::Palette) -> Option<Div> {
        let h = &self.hold;
        if h.count() == 0 || self.st.phase != Phase::Live {
            return None;
        }
        let btn = |id: SharedString, text: SharedString, bad: bool, act: Option<HoldAct>| {
            let f = self.on_hold.clone().zip(act);
            div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .h(px(22.))
                .px(px(10.))
                .rounded(px(11.))
                .bg(p.s3)
                .child(label(window, text, 10., true, 14.5, if bad { p.bad } else { p.t1 }))
                .map(|d| match f {
                    Some((f, a)) => d.cursor_pointer().hover(|s| s.bg(rgb(0xc42b1c))).on_click(move |_, w, cx| f(a.clone(), w, cx)),
                    None => d.opacity(0.5),
                })
        };
        let row = |short: SharedString, bg: Rgba, fg: Rgba, name: SharedString, sub: SharedString| {
            div()
                .h(px(HOLD_ROW))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.))
                .pl(px(6.))
                .pr(px(4.))
                .rounded(px(10.))
                .hover(|s| s.bg(p.s1))
                .child(div().size(px(22.)).flex_none().rounded(px(7.)).bg(bg).flex().items_center().justify_center().child(ui_text(9., true, 13., fg).child(short)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(ui_text(11., true, 15., p.t1).overflow_hidden().text_ellipsis().child(name))
                        .child(ui_text(10., false, 13., p.t3).overflow_hidden().text_ellipsis().child(sub)),
                )
        };
        let toggle = self.on_hold.clone();
        let head = div()
            .h(px(28.))
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .id("hold-who")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .pl(px(6.))
                    .cursor_pointer()
                    .child(icon(if h.open { "cb-caret" } else { "hold-right" }, 12., p.t2))
                    .child(ui_text(11., true, 16., p.t1).child(format!("{} app đang giữ ổ", h.count())))
                    .when_some(toggle, |d, f| d.on_click(move |_, w, cx| f(HoldAct::Toggle, w, cx))),
            )
            .child(btn("hold-all".into(), "Đóng hết".into(), false, Some(HoldAct::CloseAll)));
        let mut col = div().flex().flex_col().p(px(4.)).rounded(px(14.)).bg(p.s2).child(head);
        if h.open {
            let mut list = div().id("hold-list").flex().flex_col().max_h(px(HOLD_LIST)).overflow_y_scroll();
            if !h.tools.is_empty() {
                let names = h.tools.iter().map(|t| t.as_ref()).collect::<Vec<_>>().join(", ");
                list = list.child(
                    row(">_".into(), rgb(0x1d2230), rgb(0x9aa7c7), format!("{} tiến trình nền", h.tools.len()).into(), names.into())
                        .child(btn("hold-tools".into(), "Tắt".into(), false, Some(HoldAct::KillTools))),
                );
            }
            for b in &h.apps {
                let host = b.act.contains("hẳn"); // app chủ / app nền đang mở file: tắt hẳn, phải bấm hai lần
                let (text, bad, act): (SharedString, bool, _) = if b.busy {
                    ("Đang đóng".into(), false, None)
                } else if b.stuck || host {
                    let again = h.armed.as_ref() == Some(&b.id);
                    let word: SharedString = if b.stuck { "Buộc tắt".into() } else { b.act.clone() };
                    (if again { "Bấm lần nữa".into() } else { word }, true, Some(HoldAct::Kill(b.id.clone())))
                } else {
                    ("Đóng".into(), false, Some(HoldAct::Close(b.id.clone())))
                };
                let sub = if b.msg.is_empty() { b.why.clone() } else { b.msg.clone() };
                list = list.child(row(b.short.clone(), b.bg, b.fg, b.name.clone(), sub).child(btn(format!("hold-{}", b.id).into(), text, bad, act)));
            }
            col = col.child(list);
        }
        Some(col)
    }
    /// Nhấn lên nút trượt tháo; tham số = quãng kéo tối đa (px). Vỏ theo dõi chuột rồi gọi [`Tray::eject_drag`].
    pub fn on_eject_down(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_eject_down = Some(Rc::new(f));
        self
    }
    pub fn eject_drag(mut self, x: f32) -> Self {
        self.eject_drag = x;
        self
    }
    /// Nút "Kết nối lại ổ" dưới nút trượt khi đã tháo (cáp vẫn cắm).
    pub fn on_reconnect(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_reconnect = Some(Rc::new(f));
        self
    }
    /// Tay nắm đổi cỡ góc trên-trái (`.fly-grip` 22×22, Tray.svelte `grip` → startResizeDragging NorthWest).
    /// Không đặt → không vẽ tay nắm (trang mẫu so ảnh chuẩn: tay nắm trong suốt khi chuột không ở trên khay).
    pub fn on_grip(mut self, f: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_grip = Some(Rc::new(f));
        self
    }
    /// rê chuột vào / ra tay nắm (vỏ giữ trạng thái, truyền lại bằng [`Tray::grip_on`])
    pub fn on_grip_hover(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_grip_hover = Some(Rc::new(f));
        self
    }
    /// `.fly-grip:hover` / `.fly-grip.on` (đang kéo) → dấu góc hiện rõ
    pub fn grip_on(mut self, on: bool) -> Self {
        self.grip_on = on;
        self
    }
    /// Màu phía sau khay: nền khay = s1 94 % trộn lên màu này, ĐẶC (themes.css `.th .flyout{background:color-mix(s1 94%,
    /// transparent)}` + blur 30 px). Không đặt → s1 đặc (kế hoạch mục 4: nền mờ → màu đặc / Mica của Windows).
    /// Trang mẫu đặt trắng = nền trang Edge khi chụp ảnh chuẩn. Phải đặc: GPUI vẽ bóng đổ cả dưới nền, CSS thì không.
    pub fn backdrop(mut self, c: Rgba) -> Self {
        self.backdrop = Some(c);
        self
    }
    pub fn on_view(mut self, f: impl Fn(View, &mut Window, &mut App) + 'static) -> Self {
        self.on_view = Some(Rc::new(f));
        self
    }
    pub fn on_open(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }
    pub fn on_cap(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cap = Some(Rc::new(f));
        self
    }
    pub fn on_rec(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_rec = Some(Rc::new(f));
        self
    }
    pub fn on_boost(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_boost = Some(Rc::new(f));
        self
    }
    /// 1.0.9: nút phóng to đầu khay → mở Trang chủ (cửa sổ lớn)
    pub fn on_expand(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_expand = Some(Rc::new(f));
        self
    }
    /// 1.0.9: nút ✕ đầu khay → ẩn khay
    pub fn on_hide(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_hide = Some(Rc::new(f));
        self
    }

    /// Dòng trạng thái dưới tên ổ (Tray.svelte `meta`).
    fn meta(&self) -> SharedString {
        let st = &self.st;
        if !st.note.is_empty() {
            return st.note.clone();
        }
        match st.phase {
            Phase::Done => "Đã ngắt · có thể rút cáp, hoặc bấm Kết nối lại".into(),
            Phase::Reconnecting => "Đang kết nối lại…".into(),
            Phase::Ejecting => st.run_step.clone().unwrap_or_else(|| "Đang tháo…".into()),
            Phase::Live if st.drive.is_none() => "Cắm ổ USB để theo dõi".into(),
            Phase::Live if !st.err.is_empty() => st.err.clone(),
            Phase::Live if st.active > 0 => format!("{} app đang giữ ổ, trượt để dọn rồi tháo", st.active).into(),
            Phase::Live => format!("ghi {:.0} · đọc {:.0} MB/s · đệm {:.0} MB", st.speed, st.read, st.dirty).into(),
        }
    }

    /// Nhãn màn chấm `.lcd2-tag` (app.css + ui-standard.css): góc trên phải cách 6, nền rgba(9,10,14,.85) bo tròn,
    /// [chữ "CPU · %" mono 9,5 / 14 màu t3, lề trái 5 — chỉ khi ≥ 400] + nút ✕ 20×20 tròn nền s3 (icon 11 nét 1,7).
    /// Khay ≤ 360: mờ hẳn, rê vào màn chấm mới hiện. Bấm ✕ → về tốc độ ổ.
    fn tag(&self, th: &'static Theme, wide: bool, text: bool) -> Stateful<Div> {
        let p = &th.css;
        let t: &'static str = match self.st.view {
            View::Cpu => "CPU · %",
            View::Gpu => "GPU · %",
            View::Ram => "RAM · %",
            _ => "Mạng · Mb/s",
        };
        let f = self.on_view.clone();
        div()
            .id("lcd2-tag")
            .absolute()
            .top(px(6.))
            .right(px(6.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded_full()
            .bg(Rgba { r: 9. / 255., g: 10. / 255., b: 14. / 255., a: 0.85 })
            .when(!wide, |d| d.opacity(0.).group_hover("lcd2", |s| s.opacity(1.)))
            .when(text, |d| d.child(mono_text(9.5, false, 14., p.t3).pl(px(5.)).child(t)))
            .child(
                div()
                    .id("lcd2-x")
                    .size(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(p.s3)
                    .cursor_pointer()
                    .child(icon("close-sm", 11., p.t3))
                    .when_some(f, |d, f| d.on_click(move |_, w, cx| f(View::Ssd, w, cx))),
            )
    }

    fn drive_name(&self) -> SharedString {
        let st = &self.st;
        if matches!(st.phase, Phase::Done | Phase::Reconnecting) {
            let n = if st.e_name.is_empty() { "Ổ USB".to_string() } else { st.e_name.to_string() };
            return match &st.e_letter {
                Some(l) => format!("{n}\u{a0}({l}:)").into(),
                None => n.into(),
            };
        }
        match &st.drive {
            Some((n, l)) => format!("{n}\u{a0}({l}:)").into(),
            None => "Chưa cắm ổ USB".into(),
        }
    }
}

/// Nút icon đầu khay `.fly-ic` 30×30, icon 20 màu t2 (1.0.11: 34 → 30 để đủ chỗ 5 nút ở khay hẹp).
fn fly_ic(id: &'static str, ico: &'static str, color: Rgba, f: Option<OnAct>) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(30.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(9.))
        .cursor_pointer()
        .hover(|s| s.bg(Rgba { r: 1., g: 1., b: 1., a: 0.06 }))
        .child(icon(ico, if ico.starts_with("fly-max") || ico.starts_with("fly-x") { 17. } else { 20. }, color))
        .when_some(f, |d, f| d.on_click(move |_, w, cx| f(w, cx)))
}

/// Icon loại chỉ số (CatIco solid, 11 px) — khung đứng (ảnh chuẩn đóng băng ở khung đầu của hiệu ứng).
pub(crate) fn cat_ico(kind: View, size: f32, color: Rgba) -> AnyElement {
    match kind {
        View::Cpu => icon("cat-cpu", size, color).into_any_element(),
        View::Gpu => layered("cat-gpu", size, size, &[("c0", color)]).into_any_element(),
        View::Ram => layered("cat-ram", size, size, &[("c0", color)]).into_any_element(),
        View::Ssd => layered("cat-ssd", size, size, &[("c0", color)]).into_any_element(),
        View::Net => layered("cat-net", size, size, &[("c0", color)]).into_any_element(),
    }
}

impl RenderOnce for Tray {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // hàng thiết bị: mỗi hàng 30, cách 4, cả khối cách 10 → màn chấm co lại đúng phần đó
        let hold = if self.st.phase == Phase::Live { self.hold.clone() } else { Hold::default() };
        let mid = mid_h(self.devs.len(), &hold);
        // nút trượt có hình thấp hơn kiểu Gốc 6 px; đã tháo thì có thêm nút Kết nối lại
        let devs_h = if mid > 0. { mid + 10. } else { 0. } - if truot::chosen(cx) == truot::Kind::Dot { 0. } else { 6. } + if self.st.phase == Phase::Done { 42. } else { 0. }
            + if self.recents.is_some() { tray_shots::height(f32::from(window.viewport_size().width)) + 10. } else { 0. };
        let th = theme(cx);
        let p = &th.css;
        let brand = rgb(0x5cfb78);
        let st = Rc::new(self.st.clone());
        let meta = self.meta();
        let name = self.drive_name();
        // container query `fly` (app.css: container:fly / inline-size trên .flyout) = bề rộng nội dung khay
        // = cửa sổ − 2 × (lùi 1 + viền 1 + đệm 14) = cửa sổ − 32
        let cw = f32::from(window.viewport_size().width) - 32.;
        let dots = cw > 270.; // ≤ 270: .mini-sens .tchip i{display:none}
        let wide = cw > 360.; // ≤ 360: ẩn .kt, nút ✕ màn chấm chỉ hiện khi rê
        let tag_text = cw >= 400.; // ≥ 400: .lcd2-tag span hiện

        // đầu khay
        // 1.0.11: khay hẹp (< 300) ẩn chữ Synk, giữ logo — hàng 5 nút không bị tràn mất nút ✕
        let brand_txt = cw >= 300.;
        let head = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .h(px(34.))
            .pl(px(2.))
            .child(
                div()
                    .id("fly-brand")
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .p(px(2.))
                    .rounded(px(6.))
                    .child(layered("logo-fly", 26., 26., &[("c0", crate::theme::logo_bg()), ("c1", crate::theme::logo_off()), ("c2", brand)]))
                    .when(brand_txt, |d| d.child(div().ml(px(-2.)).child(layered("wordmark", 44., 17., &[("cur", p.t1), ("c1", brand)]))))
                    .when_some(self.on_open.clone(), |d, f| d.on_click(move |_, w, cx| f(w, cx))),
            )
            .child(div().flex_1().min_w(px(4.)))
            .child(fly_ic("fly-cap", "fly-1", p.t2, self.on_cap.clone()).tooltip(tip("Chụp vùng")))
            .child(fly_ic("fly-rec", "fly-2", p.t2, self.on_rec.clone()).tooltip(tip("Quay màn hình / dừng quay")))
            .child(fly_ic("fly-boost", "fly-boost", p.t2, self.on_boost.clone()).tooltip(tip("Dọn nhanh bộ nhớ và file tạm")))
            .when(self.on_expand.is_some(), |d| d.child(fly_ic("fly-max", "fly-max", p.t2, self.on_expand.clone()).tooltip(tip("Mở cửa sổ chính"))))
            .when(self.on_hide.is_some(), |d| d.child(fly_ic("fly-x", "fly-x", p.t2, self.on_hide.clone()).tooltip(tip("Ẩn khay"))));

        // tên ổ + trạng thái
        let drive = div()
            .flex()
            .flex_col()
            // chân chữ GPUI làm tròn thấp hơn Chrome 1 px ở cao dòng 1,45 (đo tâm khối chữ: +0,97 … +1,06) → kéo lên 1 px, không đổi bố cục
            .child(ui_text(15., true, 21.75, p.t1).relative().top(px(-1.)).child(name))
            .child(mono_text(11., false, 15.95, p.t2).relative().top(px(-1.)).w_full().overflow_hidden().text_ellipsis().child(meta));

        // màn chấm
        let st2 = st.clone();
        let lcd_box = div()
            .relative()
            .flex_grow(1.)
            .flex_basis(px(64.))
            .min_h(px(52.))
            .group("lcd2")
            .rounded(px(12.))
            .border_1()
            .border_color(p.line)
            .bg(th.t.lcd_bg)
            .overflow_hidden()
            .child(
                canvas(
                    |_, _, _| {},
                    move |b, _, window, cx| {
                        // Chrome: khối màn chấm = phần còn lại của khay sau các hàng cố định, cao lẻ theo 1/64 px
                        // (tên ổ 21,75 + 15,9375 · ô chỉ số 72,6875) → canvas = cao cửa sổ − 264,375
                        // khay rộng (> 360): hàng nhãn ô chỉ số cao 15,9375 thay vì 11 → ô chỉ số 77,625 → trừ thêm 4,9375
                        let vh = f32::from(window.viewport_size().height);
                        let fixed = if wide { 269.3125 } else { 264.375 } + devs_h;
                        let g = lcd::Grid::new(b, 6.).css_h((vh - fixed).max(52.));
                        if g.cols == 0 || g.rows == 0 {
                            return;
                        }
                        let (lit, ch) = frame_tray(cx, th, &st2, g.cols, g.rows);
                        lcd::paint_dots(window, cx, &g, &lit, ch.as_ref(), th.c.off);
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .when(st.view != View::Ssd, |d| d.child(self.tag(th, wide, tag_text)));

        // 5 ô chỉ số
        let cells = [
            (View::Cpu, "CPU", format!("{:.0}%", st.cpu), st.cpu_t),
            (View::Gpu, "GPU", format!("{:.0}%", st.gpu), st.gpu_t),
            (View::Ram, "RAM", format!("{:.0}%", st.ram), st.ram_t),
            (View::Ssd, "SSD", format!("{:.0}%", st.busy), st.ssd_t),
            (View::Net, "Mạng", format!("{:.0}", st.net_d), st.pch_t),
        ];
        let mini = div().flex().gap(px(6.)).children(cells.into_iter().enumerate().map(|(i, (kind, kt, v, t))| {
            let c = match kind {
                View::Cpu => th.cat.cpu,
                View::Gpu => th.cat.gpu,
                View::Ram => th.cat.ram,
                View::Ssd => th.cat.ssd,
                View::Net => th.cat.net,
            };
            let on = st.view == kind;
            let sk = skin::mini_cell(th, c, on);
            let tc = tcls(kind, t);
            let chip_c = match tc {
                TCls::Ok => sk.chip_ok,
                TCls::Warn => sk.chip_warn,
                TCls::Bad => sk.chip_bad,
                TCls::Na => sk.chip_na,
            };
            let chip: SharedString = match t {
                Some(t) => format!("{t:.0}°C").into(),
                None => "—".into(),
            };
            let f = self.on_view.clone();
            div()
                .id(("mini", i))
                .flex_1()
                .flex_basis(px(0.))
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .pt(px(8.))
                .pb(px(8.))
                .px(px(9.))
                .border_1()
                .border_color(sk.border)
                .rounded(px(12.))
                .bg(sk.bg)
                .when_some(sk.inset, |d, ic| {
                    d.shadow(vec![BoxShadow { color: ic.into(), offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(2.), inset: true }])
                })
                .overflow_hidden()
                // .k: icon 11 + (khay rộng) chữ nhãn .kt 11 px, cách 5; không có chữ thì hàng cao bằng icon
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .h(px(if wide { 15.9375 } else { 11. }))
                        .overflow_hidden()
                        .child(cat_ico(kind, 11., if on { sk.k } else { c }))
                        .when(wide, |d| d.child(label(window, kt, 11., false, 15.95, sk.k).relative().top(px(-1.)))),
                )
                .child(mono_label(window, v, 15., true, 21.75, sk.v).relative().top(px(-1.)))
                // .tchip: chấm 6 px màu chữ + cách 5 (ẩn chấm khi khay ≤ 270)
                .child(
                    div().h(px(15.9)).pt(px(1.)).child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .h(px(13.775))
                            .when(dots, |d| d.child(div().flex_none().size(px(6.)).rounded(px(3.)).bg(chip_c)))
                            .child(mono_label(window, chip, 9.5, true, 13.775, chip_c)),
                    ),
                )
                .when_some(f, |d, f| d.on_click(move |_, w, cx| f(if on { View::Ssd } else { kind }, w, cx)))
        }));

        // hàng thiết bị (TrayDevs.svelte)
        let devs_el = (!self.devs.is_empty()).then(|| {
            use super::home::{DevAct, DevQuick};
            let mut col = div().flex().flex_col().flex_none().gap(px(6.));
            let mut pair: Option<Stateful<Div>> = None;
            for (i, d) in self.devs.iter().enumerate() {
                let fa = self.on_dev_act.clone();
                let quick: Option<AnyElement> = match &d.quick {
                    q @ (DevQuick::Dpi(..) | DevQuick::Switch(..)) => {
                        // 1.0.7: Easy-Switch MX dùng chung kiểu nút tròn với mức DPI (kênh chưa ghép → mờ, không bấm)
                        let (en, on, mk): (Vec<bool>, Option<usize>, fn(usize) -> DevAct) = match q {
                            DevQuick::Dpi(v, on) => (vec![true; v.len()], *on, DevAct::Dpi),
                            DevQuick::Switch(c, on) => (c.iter().map(|x| x.0).collect(), *on, DevAct::Switch),
                            _ => unreachable!(),
                        };
                        let base = if matches!(q, DevQuick::Switch(..)) { 1000 } else { 0 };
                        (!en.is_empty()).then(|| {
                            let mut r = div().flex().gap(px(3.));
                            for (k, en) in en.into_iter().enumerate() {
                                let a = fa.clone().filter(|_| en);
                                let sel = on == Some(k);
                                r = r.child(
                                    div()
                                        .id(("tdpi", base + i * 16 + k))
                                        .size(px(18.))
                                        .rounded(px(9.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when(en, |e| e.cursor_pointer())
                                        .when(!en, |e| e.opacity(0.3))
                                        .bg(if sel { p.ok } else { p.s3 })
                                        .child(label(window, (k + 1).to_string(), 9.5, true, 13.8, if sel { rgb(0x111111) } else { p.t2 }))
                                        .when_some(a, |e, a| e.on_click(move |_, w, cx| a(mk(k), w, cx))),
                                );
                            }
                            r.into_any_element()
                        })
                    }
                    DevQuick::Mute(m) => {
                        let m = *m;
                        Some(
                            div()
                                .id(("tmute", i))
                                .h(px(20.))
                                .px(px(10.))
                                .rounded(px(10.))
                                .flex()
                                .items_center()
                                .cursor_pointer()
                                .bg(if m { Rgba { r: 1., g: 0.42, b: 0.42, a: 0.15 } } else { p.s3 })
                                .child(label(window, if m { "Đang tắt tiếng" } else { "Tắt tiếng" }, 10., false, 14.5, if m { p.bad } else { p.t2 }))
                                .when_some(fa, |e, a| e.on_click(move |_, w, cx| a(DevAct::Mute(!m), w, cx)))
                                .into_any_element(),
                        )
                    }
                    DevQuick::Drive(l, b) => Some(b.view(("tdrv", i), *l, 22., window, cx, fa.clone()).into_any_element()),
                    // mẫu EQ đang dùng; bấm để mở trang thiết bị mà đổi (khay hẹp, không đủ chỗ cho danh sách mẫu)
                    DevQuick::Eq { cur, .. } => {
                        let (fo, id) = (self.on_dev_open.clone(), d.id.clone());
                        Some(
                            div()
                                .id(("teq", i))
                                .h(px(20.))
                                .max_w(px(96.))
                                .px(px(8.))
                                .rounded(px(10.))
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .cursor_pointer()
                                .bg(p.s3)
                                .child(crate::icons::icon("dq-eq", 11., p.t2))
                                .child(ui_text(10., false, 14.5, p.t2).min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(cur.clone()))
                                .when_some(fo, |e, f| e.on_click(move |_, w, cx| f(id.clone(), w, cx)))
                                .into_any_element(),
                        )
                    }
                    _ => None,
                };
                // lưới 2 cột: ảnh trên, tên + pin giữa, nút nhanh dưới; lẻ ô thì ô cuối nằm ngang hết hàng
                let plain = quick.is_none();
                let flat = i + 1 == self.devs.len() && i % 2 == 0;
                let wide = crate::devimg::dev_card(&d.id, true).is_some();
                let pic = match crate::devimg::dev_card(&d.id, wide) {
                    Some(im) => img(im).w(px(80.)).h(px(if wide { 34. } else { 36. })).object_fit(ObjectFit::Contain).into_any_element(),
                    None => crate::icons::icon(if d.id.starts_with("bt:") { "au-bt" } else { "tab-dev" }, 20., p.t3).into_any_element(),
                };
                let stat = div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .h(px(14.5))
                    .when_some(d.battery, |e, (b, c)| e.child(crate::widgets::controls::pin(cx, b, c, 10.)))
                    .when_some(d.led, |e, c| e.child(div().size(px(6.)).rounded(px(3.)).bg(c)))
                    .map(|e| match d.gauge {
                        Some((u, t, full, hot)) => e.child(crate::widgets::controls::drive_gauge(window, cx, u, t, full, hot, 11., 10.)),
                        None => e.child(mono_label(window, d.status.clone(), 10., false, 14.5, if d.low { p.warn } else { p.t3 })),
                    });
                let name = ui_text(11., true, 15.95, p.t1).max_w_full().overflow_hidden().whitespace_nowrap().text_ellipsis().child(d.name.clone());
                let words = div().flex().flex_col().min_w_0().max_w_full().when(!flat, |e| e.items_center()).when(flat, |e| e.flex_1()).child(name).child(stat);
                let fo = self.on_dev_open.clone();
                let id = d.id.clone();
                let card = div()
                    .id(("tdev", i))
                    .min_w_0()
                    .p(px(6.))
                    .flex()
                    .items_center()
                    .rounded(px(14.))
                    .bg(p.s2)
                    .hover(|s| s.bg(p.s3))
                    .cursor_pointer()
                    .when_some(fo, |e, f| e.on_click(move |_, w, cx| f(id.clone(), w, cx)))
                    .child(div().w(px(80.)).h(px(36.)).flex_none().flex().items_center().justify_center().child(pic))
                    .child(words)
                    // nút nhanh nằm trong thẻ bấm được: chặn để không mở trang thiết bị
                    .children(quick.map(|q| div().id(("tdq", i)).flex_none().on_click(|_, _, cx| cx.stop_propagation()).child(q)));
                if flat {
                    col = col.child(card.h(px(DEV_FLAT)).gap(px(10.)));
                } else {
                    let card = card.flex_1().flex_basis(px(0.)).flex_col().h(px(DEV_CARD)).when_else(plain, |e| e.justify_center().gap(px(6.)), |e| e.justify_between());
                    match pair.take() {
                        Some(a) => col = col.child(div().flex().flex_none().gap(px(6.)).child(a).child(card)),
                        None => pair = Some(card),
                    }
                }
            }
            col
        });

        // nút trượt tháo
        let live = st.phase == Phase::Live;
        let kind = truot::chosen(cx);
        let has = st.drive.is_some() || !live;
        let eject = if kind != truot::Kind::Dot {
            let w = f32::from(window.viewport_size().width) - 32.;
            let max = kind.span(w, 40.);
            let fd = self.on_eject_down.clone().filter(|_| live && has);
            truot::Skin::new("fly-eject", kind, if has { st.ej_text.clone() } else { "Chưa cắm ổ USB".into() }, w, 40.)
                .drag(self.eject_drag)
                .off(!has)
                .done(st.phase == Phase::Done)
                .busy(matches!(st.phase, Phase::Ejecting | Phase::Reconnecting))
                .blocked(st.active > 0 && live)
                .when_some(fd, |e, f| e.on_down(move |_, w, cx| f(max, w, cx)))
                .into_any_element()
        } else if has {
            // .flyout .eject: rộng = khay − 2×14 lề − 2 viền ngoài; quãng kéo = rộng − 2 viền − núm 36 − 2×4
            let max = f32::from(window.viewport_size().width) - 32. - 2. - 36. - 8.;
            let fd = self.on_eject_down.clone();
            Eject::new(st.ej_text.clone())
                .fly()
                .done(st.phase == Phase::Done)
                .blocked(st.active > 0 && live)
                .drag(self.eject_drag)
                .when(live, |e| e.when_some(fd, |e, f| e.on_down(move |_, w, cx| f(max, w, cx))))
                .into_any_element()
        } else {
            Eject::new("Chưa cắm ổ USB").fly().off(true).into_any_element()
        };
        let reconnect = (st.phase == Phase::Done).then(|| {
            let f = self.on_reconnect.clone();
            div().flex().flex_col().child(
                crate::widgets::controls::Btn::new("fly-reconnect", "Kết nối lại ổ").pri().when_some(f, |b, f| b.on_click(move |_, w, cx| f(w, cx))),
            )
        });

        // tay nắm đổi cỡ (app.css .fly-grip): ô 22×22 góc trên-trái, dấu góc 14×14 viền trái + trên 2 px màu t2,
        // bo trên-trái max(4, 24 − 4) = 20 → CSS co về cạnh 14; mờ 0 · rê khay 0,45 · rê tay nắm / đang kéo 1
        let grip = self.on_grip.clone().map(|f| {
            let hov = self.on_grip_hover.clone();
            let mark = div()
                .absolute()
                .left(px(3.))
                .top(px(3.))
                .size(px(14.))
                .border_l_2()
                .border_t_2()
                .border_color(p.t2)
                .rounded_tl(px(14.))
                .map(|d| if self.grip_on { d.opacity(1.) } else { d.opacity(0.).group_hover("fly", |s| s.opacity(0.45)) });
            div()
                .id("fly-grip")
                .absolute()
                .left_0()
                .top_0()
                .size(px(22.))
                .rounded_tl(px(24.))
                .cursor(CursorStyle::ResizeUpLeftDownRight)
                .child(mark)
                .on_mouse_down(MouseButton::Left, move |e, w, cx| {
                    cx.stop_propagation();
                    f(e, w, cx)
                })
                .when_some(hov, |d, h| d.on_hover(move |on, w, cx| h(*on, w, cx)))
        });

        div()
            .size_full()
            .relative()
            .font_family(crate::theme::FONT_UI)
            .font_features(crate::widgets::kern())
            .child(
                div()
                    .group("fly")
                    .absolute()
                    .inset(px(1.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(14.))
                    .border_1()
                    .border_color(p.line2)
                    .rounded(px(24.))
                    .bg(match self.backdrop {
                        Some(b) => Rgba { r: p.s1.r * 0.94 + b.r * 0.06, g: p.s1.g * 0.94 + b.g * 0.06, b: p.s1.b * 0.94 + b.b * 0.06, a: 1. },
                        None => p.s1,
                    })
                    // 1.0.11: bỏ bóng đổ tự vẽ — cửa sổ chỉ lùi 1 px nên bóng bị cắt ở mép, thành vệt mờ ở 4 góc
                    .child(head)
                    .child(drive)
                    .child(lcd_box)
                    .child(mini)
                    .children(self.recents.as_ref().map(|(r, on)| tray_shots::strip(r, on, window, cx)))
                    .when(mid > 0., |d| {
                        let hold_el = self.hold_view(window, p);
                        d.child(div().id("fly-mid").min_h_0().flex().flex_col().gap(px(10.)).overflow_y_scroll().children(devs_el).children(hold_el))
                    })
                    .child(eject)
                    .children(reconnect)
                    .children(grip),
            )
            .children(self.recents.as_ref().map(|(r, on)| tray_shots::overlays(r, on, window, cx)).unwrap_or_default())
    }
}

