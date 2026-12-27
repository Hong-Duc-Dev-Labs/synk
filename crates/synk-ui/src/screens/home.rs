//! Trang chủ cửa sổ chính (GĐ 4 — app/src/lib/Main.svelte tab "drive" + Bento.svelte).
//! Bento 2 cột · hàng · 1–2 ô (bento-core.ts); cửa sổ < 700 px → 1 cột, hàng tự cao, thân cuộn dọc.
//! Ô: màn chấm (hero), Thiết bị (apps), Tiện ích (tools), Ổ đĩa (sysdisk), Mixer, 4 ô chỉ số CPU/GPU/RAM/SSD (sen), Mạng,
//! nút trượt tháo ổ + app đang giữ ổ (drives).
//! Số đo theo app.css + ui-standard.css + themes.css (dòng CSS ghi kèm) và cây style chuẩn chuan/main-*.json.
//! Container query (@container hero / blk) tính từ bề rộng ô — bento tự chia nên biết trước bề rộng từng ô.

use super::tray::{cat_ico, stable_max, tcls, TCls, TrayState, View, WAVE_PTS};
use crate::icons::icon;
use crate::lcd::{
    self,
    chart::{Chart, Series},
    font::{text, text_fit, text_fit_w, text_w},
    Lit,
};
use crate::theme::{alpha, theme, Theme};
use crate::widgets::controls::{Btn, Eject, MBar, Pill, Range, Tone};
use crate::widgets::titlebar::TitleBar;
use crate::widgets::truot;
use crate::widgets::wave::WaveSpeed;
use crate::widgets::{label, mono_label, mono_text, tip, ui_text};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;

mod tiles;

// ---------------------------------------------------------------- bố cục bento (bento-core.ts)

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Hero,
    Apps,
    /// 1.0.23: hàng tiện ích (Quản lý font · Dọn dẹp · Hiện phím · Chụp màn · Premiere) — ô riêng, tách khỏi thẻ Thiết bị
    Tools,
    Cpu,
    Gpu,
    Ram,
    Ssd,
    Net,
    /// nút trượt tháo ổ + app đang giữ ổ
    Drives,
    /// dung lượng từng ổ
    SysDisk,
    /// âm lượng loa và từng app
    Mixer,
}

impl Tile {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "hero" => Self::Hero,
            "apps" => Self::Apps,
            "tools" => Self::Tools,
            "cpu" => Self::Cpu,
            "gpu" => Self::Gpu,
            "ram" => Self::Ram,
            "ssd" => Self::Ssd,
            "net" => Self::Net,
            "drives" => Self::Drives,
            "sysdisk" => Self::SysDisk,
            "mixer" => Self::Mixer,
            _ => return None,
        })
    }
    /// tên lưu trong ui.json (ngược với [`Tile::parse`])
    pub fn key(self) -> &'static str {
        match self {
            Self::Hero => "hero",
            Self::Apps => "apps",
            Self::Tools => "tools",
            Self::Cpu => "cpu",
            Self::Gpu => "gpu",
            Self::Ram => "ram",
            Self::Ssd => "ssd",
            Self::Net => "net",
            Self::Drives => "drives",
            Self::SysDisk => "sysdisk",
            Self::Mixer => "mixer",
        }
    }
    /// bento-core.ts MIN_H — cao nhỏ nhất của ô
    pub fn min_h(self) -> f32 {
        match self {
            Self::Hero => 160.,
            Self::Apps => 120.,
            Self::Tools => 56.,
            Self::Drives => 190., // nút trượt 52 + đầu 24 + 2 app
            Self::SysDisk | Self::Mixer => 64.,
            _ => 96.,
        }
    }
}

/// Hàng: 1–2 ô; `h` = 0 tự cao theo nội dung, > 0 trọng số chia phần cao còn lại; `w` tỉ lệ 2 ô.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub t: Vec<Tile>,
    pub h: f32,
    pub w: Option<[f32; 2]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub cols: [f32; 2],
    pub rows: [Vec<Row>; 2],
}

impl Default for Layout {
    /// PRESETS[0] "Mặc định"
    fn default() -> Self {
        Self::preset("def")
    }
}

/// bento-core.ts PRESETS: (id, tên, gợi ý)
pub const PRESETS: [(&str, &str, &str); 4] = [
    ("def", "Mặc định", "Màn chấm, thiết bị, tiện ích, ổ đĩa bên trái · chỉ số và tháo ổ bên phải"),
    ("big", "Màn chấm to", "Màn chấm sáng cao hơn, mixer sang cột phải"),
    ("mon", "Theo dõi", "Ô chỉ số to, chia đôi màn hình"),
    ("ej", "Tháo nhanh", "Tháo ổ và app giữ ổ lên đầu cột trái"),
];

impl Layout {
    /// Bố cục mẫu theo id (không biết → Mặc định). `h` là trọng số, lấy đúng của bento-core.ts.
    pub fn preset(id: &str) -> Self {
        use Tile::*;
        let r = |t: &[Tile], h: f32| Row { t: t.to_vec(), h, w: None };
        let disk_mix = |h: f32| Row { t: vec![SysDisk, Mixer], h, w: Some([0.6, 0.4]) };
        match id {
            "big" => Self {
                cols: [0.72, 0.28],
                rows: [
                    vec![r(&[Hero], 300.), r(&[Apps], 170.), r(&[Tools], 0.), r(&[SysDisk], 80.)],
                    vec![r(&[Cpu, Gpu], 112.), r(&[Ram, Ssd], 112.), r(&[Net], 112.), r(&[Mixer], 130.), r(&[Drives], 230.)],
                ],
            },
            "mon" => Self {
                cols: [0.5, 0.5],
                rows: [
                    vec![r(&[Hero], 230.), r(&[Apps], 200.), r(&[Tools], 0.), r(&[SysDisk], 80.)],
                    vec![r(&[Cpu, Gpu], 130.), r(&[Ram, Ssd], 130.), r(&[Net, Mixer], 130.), r(&[Drives], 240.)],
                ],
            },
            "ej" => Self {
                cols: [0.66, 0.34],
                rows: [
                    vec![r(&[Drives], 250.), r(&[Apps], 200.), r(&[Tools], 0.), disk_mix(70.)],
                    vec![r(&[Cpu, Gpu], 112.), r(&[Ram, Ssd], 112.), r(&[Net], 112.), r(&[Hero], 267.)],
                ],
            },
            _ => Self {
                cols: [0.69, 0.31],
                rows: [
                    vec![r(&[Hero], 1.566), r(&[Apps], 1.692), r(&[Tools], 0.346), disk_mix(0.396)],
                    vec![r(&[Cpu, Gpu], 0.612), r(&[Ram, Ssd], 0.612), r(&[Net], 0.612), r(&[Drives], 2.164)],
                ],
            },
        }
    }
}

/// 2 khe cùng chỗ (bỏ qua số đo px)
fn same_slot(a: Split, b: Split) -> bool {
    match (a, b) {
        (Split::Col { .. }, Split::Col { .. }) => true,
        (Split::Row { c, r, .. }, Split::Row { c: c2, r: r2, .. }) => c == c2 && r == r2,
        _ => false,
    }
}

/// Khe bento đang được nhấn để kéo đổi cỡ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Split {
    /// khe giữa 2 cột; `free` = bề rộng 2 cột cộng lại (px)
    Col { free: f32 },
    /// khe giữa 2 ô trong 1 hàng; `inner` = bề rộng 2 ô cộng lại
    Row { c: usize, r: usize, inner: f32 },
}
pub type OnSplit = Rc<dyn Fn(Split, &mut Window, &mut App)>;

// ---------------------------------------------------------------- dữ liệu

/// App đang giữ ổ (eject.svelte.ts Blocker, phần trang chủ hiện).
#[derive(Clone, Debug)]
pub struct Blocker {
    pub id: SharedString,
    pub name: SharedString,
    pub short: SharedString,
    pub bg: Rgba,
    pub fg: Rgba,
    pub why: SharedString,
    pub files: SharedString,
    pub act: SharedString,
    /// > 0,3 → lý do tô vàng (đang ghi)
    pub write: f32,
    pub resolved: bool,
    pub busy: bool,
    pub stuck: bool,
    pub msg: SharedString,
}

/// Một ổ trong ô "Ổ đĩa".
#[derive(Clone, Debug)]
pub struct Disk {
    pub letter: char,
    pub name: SharedString,
    pub system: bool,
    pub total: u64,
    pub free: u64,
    /// phần đã dùng chia theo loại; ổ chưa chia thì chỉ có một phần "Đã dùng"
    pub parts: Vec<DiskPart>,
}
#[derive(Clone, Debug)]
pub struct DiskPart {
    pub name: SharedString,
    pub bytes: u64,
    pub color: Rgba,
}
impl Disk {
    fn pct(&self) -> u32 {
        (100. * self.total.saturating_sub(self.free) as f64 / self.total.max(1) as f64).round() as u32
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DiskAct {
    Pick(char),
    /// quét rác ổ hệ thống
    Scan,
    /// mở ổ trong Explorer
    Open(char),
}
pub type OnDisk = Rc<dyn Fn(DiskAct, &mut Window, &mut App)>;

/// Ô Mixer: loa mặc định + từng app đang có tiếng.
#[derive(Clone, Debug, Default)]
pub struct MixState {
    /// loa mặc định
    pub out_id: SharedString,
    /// loa / tai nghe chọn được: (id, tên)
    pub outs: Vec<(SharedString, SharedString)>,
    pub vol: f32,
    pub muted: bool,
    pub levels: Vec<f32>,
    pub apps: Vec<MixRow>,
    /// menu chọn loa đang mở
    pub open: bool,
}
#[derive(Clone, Debug)]
pub struct MixRow {
    pub key: SharedString,
    pub name: SharedString,
    pub short: SharedString,
    pub bg: Rgba,
    pub fg: Rgba,
    pub vol: f32,
    pub muted: bool,
    pub peak: f32,
}
/// `None` = âm lượng tổng, còn lại là [`MixRow::key`]
#[derive(Clone, Debug, PartialEq)]
pub enum MixAct {
    Vol(Option<SharedString>, f32),
    Mute(Option<SharedString>, bool),
    Menu(bool),
    /// đổi loa mặc định theo id
    Out(SharedString),
    /// mở Cài đặt âm thanh của Windows
    Windows,
}
pub type OnMix = Rc<dyn Fn(MixAct, &mut Window, &mut App)>;

/// 09/12 — 1 thiết bị trên thẻ "Thiết bị" ở Trang chủ (Main.svelte .hdev2 · DevQuick.svelte).
#[derive(Clone, Debug)]
pub struct DevCard {
    /// "viper" · "tp35" · "seiren" · "mx" (khớp ảnh devimg)
    pub id: SharedString,
    pub name: SharedString,
    /// 1.0.7: dòng hãng dưới tên (Logitech · Razer · EPZ) — `.dn span`
    pub brand: SharedString,
    pub status: SharedString,
    pub battery: Option<(u8, bool)>,
    /// 1.0.7: chấm đèn trước trạng thái (TP35: màu đèn theo luồng phát) — `.dst .ld`
    pub led: Option<Rgba>,
    /// 1.0.7: trạng thái cần chú ý (pin yếu / mic tắt) → chữ màu cảnh báo — `.dst.low`
    pub low: bool,
    pub quick: DevQuick,
    /// ổ cứng đang cắm: (% đầy, nhiệt °C nếu đọc được, mức báo đầy %, mức báo nóng °C) — vẽ icon thay chữ `status`
    pub gauge: Option<(u8, Option<i32>, u8, i32)>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum DevQuick {
    None,
    /// mức DPI lưu trong chuột (giá trị), mức đang dùng (0-based)
    Dpi(Vec<u16>, Option<usize>),
    /// mic đang tắt tiếng?
    Mute(bool),
    /// 1.0.7: MX Easy-Switch — (kênh có máy đã ghép, mô tả) từng kênh + kênh đang dùng (0-based)
    Switch(Vec<(bool, SharedString)>, Option<usize>),
    /// 1.0.7: TP35 chọn mẫu EQ (EqPick.svelte) — mẫu đang dùng, nhóm (tên nhóm, [(tên mẫu, vì sao)]), menu đang mở
    Eq { cur: SharedString, groups: Vec<(SharedString, Vec<(SharedString, SharedString)>)>, open: bool },
    /// ổ cắm ngoài: nút Theo dõi / Nối lại (tháo thì chỉ có nút trượt)
    Drive(char, DriveBtn),
}
/// Nút nhanh của một ổ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveBtn {
    /// chuyển S.ynk sang theo dõi ổ này
    Pick,
    /// ổ này đang tháo hoặc đang nối lại
    Busy,
    /// đang bận với ổ khác
    Wait,
    Reconnect,
}
impl DriveBtn {
    pub fn text(self) -> &'static str {
        match self {
            Self::Pick | Self::Wait => "Theo dõi",
            Self::Busy => "Đang chạy",
            Self::Reconnect => "Nối lại",
        }
    }
    /// Nút tròn nhỏ, cao `h`, dùng chung thẻ Trang chủ, khay và trang ổ.
    pub fn view(self, id: impl Into<ElementId>, l: char, h: f32, window: &Window, cx: &App, act: Option<OnDevAct>) -> Stateful<Div> {
        let p = &theme(cx).css;
        let (bg, fg) = if self == Self::Reconnect { (rgb(0x32c879), rgb(0x06140c)) } else { (p.s1, p.t1) };
        let act = act.filter(|_| matches!(self, Self::Pick | Self::Reconnect));
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .h(px(h))
            .px(px(11.))
            .rounded(px(h / 2.))
            .bg(bg)
            .border_1()
            .border_color(p.line2)
            .when(act.is_none(), |d| d.opacity(0.5))
            .child(label(window, self.text(), if h > 22. { 11. } else { 10. }, true, 14.5, fg))
            .when_some(act, |d, a| d.cursor_pointer().hover(|s| s.border_color(p.ok)).on_click(move |_, w, cx| a(DevAct::Drive(l, self), w, cx)))
    }
}
/// điều khiển nhanh trên thẻ thiết bị
#[derive(Clone, Debug, PartialEq)]
pub enum DevAct {
    Dpi(usize),
    Mute(bool),
    /// 1.0.7: bấm kênh Easy-Switch (0-based)
    Switch(usize),
    /// 1.0.7: mở / đóng menu mẫu EQ
    EqMenu(bool),
    /// 1.0.7: chọn mẫu EQ theo tên
    EqPick(SharedString),
    /// bấm nút của ổ: tháo hoặc nối lại
    Drive(char, DriveBtn),
}
pub type OnDevAct = Rc<dyn Fn(DevAct, &mut Window, &mut App)>;

/// Dải kiểm tra media Premiere (media.svelte.ts M).
#[derive(Clone, Debug, PartialEq)]
pub enum Media {
    None,
    Scanning,
    /// (số dự án, số file ngoài ổ, dung lượng đã định dạng)
    Out(usize, usize, SharedString),
    Collected(usize),
}

/// Trạng thái trang chủ: phần chung với khay ([`TrayState`]; `view` = S.view của cửa sổ chính) + phần riêng.
#[derive(Clone, Debug)]
pub struct HomeState {
    pub t: TrayState,
    /// chữ ngắn về sao lưu ("42%", "Sao lưu lỗi"); None = không có gì để báo
    pub backup: Option<SharedString>,
    pub media: Media,
    pub blockers: Vec<Blocker>,
    pub scanned: bool,
    pub scanning: bool,
    pub closing_all: bool,
    pub denied: usize,
    pub self_on_drive: bool,
    /// ô Ổ đĩa: mọi ổ, ổ đang xem
    pub disks: Vec<Disk>,
    pub disk: char,
    pub mix: MixState,
    /// 1.0.25: số họ font đã cài trong máy (ô tiện ích Quản lý font); None = chưa quét
    pub fam_may: Option<usize>,
    pub cpu_sub: SharedString,
    pub gpu_sub: SharedString,
    pub ram_sub: SharedString,
    pub net_u: f32,
    pub net_name: SharedString,
    pub layout: Layout,
    /// 09/12: công cụ / tiến trình nền đang giữ ổ (node, bash, cargo…) — gộp 1 dòng, tự tắt khi trượt
    pub tools: Vec<SharedString>,
    /// tên đã tự tắt ở lần dọn & tháo gần nhất
    pub cleaned: Vec<SharedString>,
    /// đang tự dọn app giữ ổ rồi tháo
    pub cleaning: bool,
    pub devices: Vec<DevCard>,
    /// 1.0.9: hiện phím đang bật (công tắc trên hàng tiện ích dưới thẻ Thiết bị)
    pub keys_on: bool,
    /// 1.0.15: thứ tự ô tiện ích (kéo thả để sắp xếp) — khoá: font, clean, keys, cap, pr
    pub tool_order: Vec<SharedString>,
}

/// 1.0.15: ô tiện ích đang kéo (giá trị kéo + hình đi theo chuột)
#[derive(Clone)]
pub struct ToolDrag(pub SharedString);

impl Render for ToolDrag {
    fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &theme(cx).css;
        div().px(px(12.)).py(px(8.)).rounded(px(10.)).bg(p.s1).border_1().border_color(p.line2).opacity(0.9).child(ui_text(12., true, 17.4, p.t1).child(match self.0.as_ref() {
            "font" => "Quản lý font",
            "clean" => "Dọn dẹp",
            "keys" => "Hiện phím",
            "cap" => "Chụp màn",
            _ => "Premiere",
        }))
    }
}

pub const TOOL_KEYS: [&str; 5] = ["font", "clean", "keys", "cap", "pr"];

/// byte → chuỗi gọn có đơn vị (B / KB / MB / GB / TB)
pub fn human_bytes(b: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0usize;
    while v >= 1024. && i + 1 < units.len() {
        v /= 1024.;
        i += 1;
    }
    let s = if i == 0 { format!("{v:.0}") } else if v >= 100. { format!("{v:.0}") } else { format!("{v:.1}").replace('.', ",") };
    format!("{s} {}", units[i])
}

/// state.svelte.ts vn()
pub fn vn(v: f32, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

// ---------------------------------------------------------------- màn chấm (frames.ts frameMain)

/// bigLayout: số to lấp khung — chừa 4 hàng trên (nhãn), 2 hàng dưới; ≤ 42 % bề ngang. → (h, r0, numCols, gx0)
fn big_layout(cols: i32, rows: i32, digits: usize) -> (i32, i32, i32, i32) {
    let z = "0".repeat(digits);
    let mut h = rows - 6;
    while h > 7 && text_fit_w(&z, h) as f32 > cols as f32 * 0.42 {
        h -= 1;
    }
    let w = text_fit_w(&z, h);
    (h, 4, w + 4, w + 7)
}

fn frame_main(cx: &mut App, th: &'static Theme, st: &HomeState, cols: i32, rows: i32) -> (Lit, Option<Chart>) {
    let s = &st.t;
    let (c, cat, cat2, t) = (th.c, th.cat, th.cat2, th.t);
    let mut lit = Lit::default();
    let live = WAVE_PTS[s.wave.min(4)];
    let mk = |from: i32, series: Vec<Series>, axes: bool| {
        let mut ch = Chart::new(from, series);
        ch.top = Some(22.);
        ch.bottom = Some(6.);
        ch.axes = axes;
        ch.live = Some(live);
        ch.tag = "lcd".into();
        ch.shift = s.shift;
        ch.step_ms = s.step_ms;
        ch
    };
    let sep = |lit: &mut Lit, num_cols: i32| {
        let mut r = 2;
        while r < rows - 1 {
            lit.set(num_cols + 2, r, t.sep);
            r += 2;
        }
    };
    if s.view != View::Ssd {
        let v = s.view;
        let val = match v {
            View::Cpu => s.cpu,
            View::Gpu => s.gpu,
            View::Ram => s.ram,
            _ => s.net_d,
        };
        let digits = (if v == View::Net { 3 } else { 2 }).max(format!("{}", val.round() as i64).len());
        let (h, r0, num_cols, gx0) = big_layout(cols, rows, digits);
        let pct = |x: f32, base: Rgba| if x > 85. { c.bad } else { t.digit.unwrap_or(base) };
        let mut big = |x: f32, col: Rgba| {
            text_fit(&mut lit, &format!("{:>digits$}", x.round() as i64), 2, r0, h, col);
        };
        let mut series = Vec::new();
        let mut axes = true;
        match v {
            View::Cpu => {
                big(s.cpu, pct(s.cpu, cat.cpu));
                series.push(Series::new(s.h.cpu_p.clone(), 100., cat.cpu, "%").label(if s.hybrid { "nhân P" } else { "CPU" }).warn_at(0.65));
                if s.hybrid {
                    series.push(Series::new(s.h.cpu_e.clone(), 100., cat2.cpu, "%").label("nhân E").no_fill());
                }
                if s.cpu_t.is_some() {
                    series.push(Series::new(s.h.cpu_t.clone(), 100., c.temp, "°C").min(30.).label("nhiệt").no_fill());
                }
            }
            View::Gpu => {
                big(s.gpu, pct(s.gpu, cat.gpu));
                series.push(Series::new(s.h.gpu.clone(), 100., cat.gpu, "%").label("GPU").warn_at(0.65));
                series.push(Series::new(s.h.enc.clone(), 100., cat2.gpu, "%").label("Encode").no_fill());
                if s.gpu_t.is_some() {
                    series.push(Series::new(s.h.gpu_t.clone(), 100., c.temp, "°C").min(30.).label("nhiệt").no_fill());
                }
            }
            View::Ram => {
                big(s.ram, pct(s.ram, cat.ram));
                series.push(Series::new(s.h.ram.clone(), 100., cat.ram, "%").label("RAM").warn_at(0.85));
                if s.ram_t.is_some() {
                    series.push(Series::new(s.h.ram_t.clone(), 90., c.temp, "°C").min(20.).label("nhiệt").no_fill());
                }
            }
            _ => {
                big(s.net_d, t.digit.unwrap_or(cat.net));
                let m1 = stable_max(cx, "net", &s.h.net, 10.);
                let m2 = stable_max(cx, "netU", &s.h.net_u, 2.);
                series.push(Series::new(s.h.net.clone(), m1, cat.net, "Mb/s").label("xuống"));
                series.push(Series::new(s.h.net_u.clone(), m2, cat2.net, "Mb/s").label("lên"));
                axes = false;
            }
        }
        sep(&mut lit, num_cols);
        return (lit, Some(mk(gx0, series, axes)));
    }
    if s.phase == super::tray::Phase::Done {
        crate::lcd::font::done_mark(&mut lit, cols, rows, c.ok);
        return (lit, None);
    }
    if s.drive.is_none() {
        let sc = if cols >= 72 && rows >= 17 { 2 } else { 1 };
        text(&mut lit, "---", (cols - text_w("---", sc)).div_euclid(2), (rows - 7 * sc).div_euclid(2), sc, t.idle);
        return (lit, None);
    }
    let str = format!("{:>2}", s.speed.round() as i64);
    let (h, r0, num_cols, gx0) = big_layout(cols, rows, str.len());
    let col = if s.speed > 140. { c.warn } else { t.digit.unwrap_or(cat.ssd) };
    text_fit(&mut lit, &str, 2, r0, h, col);
    sep(&mut lit, num_cols);
    let mx = stable_max(cx, "ssd", &s.h.ssd, 20.);
    (lit, Some(mk(gx0, vec![Series::new(s.h.ssd.clone(), mx, cat.ssd, "MB/s").label("ghi").warn_at(140. / mx)], true)))
}

// ---------------------------------------------------------------- màu riêng chủ đề

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Rgba {
    Rgba { r: r as f32 / 255., g: g as f32 / 255., b: b as f32 / 255., a }
}
fn clear() -> Rgba {
    rgba(0, 0, 0, 0.)
}
fn ink() -> Rgba {
    rgb(0x111111)
}
fn mix(a: Rgba, b: Rgba, k: f32) -> Rgba {
    Rgba { r: a.r * k + b.r * (1. - k), g: a.g * k + b.g * (1. - k), b: a.b * k + b.b * (1. - k), a: 1. }
}
/// viền thẻ `.card` / `.sen`: A, B, D trong suốt (themes.css 23, 45, 76) — C giữ --line
/// 10/12 — icon font "aA" đúng theo `icon aA.svg`: phím trắng bo tròn, đáy cầu vồng cam → xanh lá → ngọc → tím.
/// Cao `sz`, rộng ~1,17 × `sz` như bản vẽ; chữ canh giữa phần mặt phím (không tính gờ đáy), nhích lên 1 chút cho cân.
pub fn font_key(sz: f32) -> Div {
    let w = sz * 1.17;
    let lip = sz * 0.18;
    let r = sz * 0.24;
    let seg = |a: u32, b: u32| {
        div().flex_1().h_full().bg(linear_gradient(90., linear_color_stop(rgb(a), 0.), linear_color_stop(rgb(b), 1.)))
    };
    div()
        .relative()
        .flex_none()
        .w(px(w))
        .h(px(sz))
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(lip))
                .bottom_0()
                .rounded(px(r))
                .overflow_hidden()
                .flex()
                .child(seg(0xffca94, 0xb3ff88))
                .child(seg(0xb3ff88, 0x00fff5))
                .child(seg(0x00fff5, 0xb367ff)),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top_0()
                .bottom(px(lip))
                .rounded(px(r))
                .bg(rgb(0xffffff))
                .flex()
                .items_center()
                .justify_center()
                .pb(px(sz * 0.07))
                .child(ui_text(sz * 0.56, true, sz * 0.7, rgb(0x110e11)).child("aA")),
        )
}

pub fn card_border(th: &Theme) -> Rgba {
    if th.id == 'c' {
        th.css.line
    } else {
        clear()
    }
}

/// Màu thẻ ổ: A tô nền chanh chữ tối (themes.css 26-43), còn lại theo .card.
pub struct HeroSkin {
    pub bg: Rgba,
    pub border: Rgba,
    pub name: Rgba,
    pub meta: Rgba,
    pub ic_bg: Rgba,
    pub ic_border: Rgba,
    pub lock_bg: Rgba,
    pub lock_border: Rgba,
    pub lock_fg: Rgba,
    pub pill: Option<Rgba>,
    pub st_bg: Rgba,
    pub st_inset: bool,
    pub st_k: Rgba,
    pub st_v: Rgba,
    pub st_small: Rgba,
    pub eject: Option<(Rgba, Rgba)>,
    /// lề ngang thêm của màn chấm (A: margin 10 12 0 thay vì 0)
    pub lcd_mx: f32,
}

pub fn hero_skin(th: &Theme) -> HeroSkin {
    let p = &th.css;
    if th.id == 'a' {
        let dim = rgba(0, 0, 0, 0.55);
        return HeroSkin {
            bg: p.ok,
            border: clear(),
            name: ink(),
            meta: dim,
            ic_bg: ink(),
            ic_border: ink(),
            lock_bg: rgba(0, 0, 0, 0.08),
            lock_border: clear(),
            lock_fg: rgba(0, 0, 0, 0.65),
            pill: Some(ink()),
            st_bg: rgba(0, 0, 0, 0.07),
            st_inset: false,
            st_k: dim,
            st_v: ink(),
            st_small: dim,
            eject: Some((ink(), ink())),
            lcd_mx: 12.,
        };
    }
    HeroSkin {
        bg: p.s2,
        border: card_border(th),
        name: p.t1,
        meta: p.t2,
        ic_bg: p.s3,
        ic_border: p.line2,
        lock_bg: p.s3,
        lock_border: p.line2,
        lock_fg: p.t2,
        pill: None,
        st_bg: p.s1,
        st_inset: true,
        st_k: p.t3,
        st_v: p.t1,
        st_small: p.t2,
        eject: None,
        lcd_mx: 0.,
    }
}

/// Màu ô chỉ số `.sen` (app.css 153-167 + themes.css A 22 · B 49-54 · C 64-65 · D 80-91).
pub struct SenSkin {
    pub bg: Rgba,
    pub border: Rgba,
    pub inset: Option<Rgba>,
    pub name: Rgba,
    pub ico: Rgba,
    pub v: Rgba,
    pub v_semibold: bool,
    pub small: Rgba,
    pub sub: Rgba,
    pub track: Option<Rgba>,
    pub fill: Option<Rgba>,
    pub mark: Option<Rgba>,
    pub chip: Option<Rgba>,
    pub chip_ok: Rgba,
    pub chip_na: Rgba,
}

pub fn sen_skin(th: &Theme, c: Rgba, on: bool) -> SenSkin {
    let p = &th.css;
    let mut s = SenSkin {
        bg: p.s2,
        border: if th.id == 'c' { p.line } else { clear() },
        inset: None,
        name: p.t3,
        ico: c,
        v: p.t1,
        v_semibold: th.id != 'c',
        small: p.t2,
        sub: p.t3,
        track: None,
        fill: None,
        mark: None,
        chip: None,
        chip_ok: p.ok,
        chip_na: p.t3,
    };
    if th.id == 'd' {
        let (ink_, ink2, ink3) = (p.ink.unwrap_or(rgb(0x141414)), p.ink2.unwrap_or(rgb(0x55554f)), p.ink3.unwrap_or(rgb(0x6b6b65)));
        s.bg = p.card_l.unwrap_or(rgb(0xf2f2ec));
        s.name = ink3;
        s.v = ink_;
        s.small = ink2;
        s.sub = ink3;
        s.track = p.card_l2;
        s.mark = Some(rgb(0xc8c8c0));
        s.chip_ok = rgb(0x1f7a38);
        s.chip_na = ink3;
        if on {
            s.bg = rgb(0xffffff);
            s.inset = Some(c);
            s.name = ink_;
        }
        return s;
    }
    if !on {
        return s;
    }
    match th.id {
        'b' => {
            let dim = rgba(0, 0, 0, 0.6);
            s.bg = c;
            s.border = c;
            s.name = ink();
            s.ico = ink();
            s.v = ink();
            s.small = dim;
            s.sub = dim;
            s.track = Some(rgba(0, 0, 0, 0.15));
            s.fill = Some(ink());
            s.mark = Some(rgba(0, 0, 0, 0.3));
            s.chip = Some(ink());
        }
        'a' => {
            s.border = c;
            s.bg = mix(c, p.s2, 0.07);
            s.name = c;
        }
        'c' => {
            s.border = alpha(c, 0.7);
            s.name = c;
        }
        _ => {
            s.border = alpha(c, 0.55);
            s.bg = mix(c, p.s2, 0.06);
            s.name = c;
        }
    }
    s
}

// ---------------------------------------------------------------- mẩu chữ

/// Số to + đơn vị nhỏ thẳng chân chữ (`.v` + `<small>`), font đơn cách. GPUI chưa có căn baseline trong flex
/// → đặt 2 khối đáy bằng nhau rồi nâng chữ nhỏ bằng chênh phần dưới chân chữ (JetBrains Mono: ascent 1,02 · descent 0,30).
pub fn num_unit(window: &Window, v: impl Into<SharedString>, vs: f32, semi: bool, vc: Rgba, unit: impl Into<SharedString>, us: f32, uc: Rgba, ml: f32) -> Div {
    let below = |lh: f32, s: f32| (lh - s * 1.32) / 2. + s * 0.30;
    let (vl, ul) = (vs * 1.45, us * 1.45);
    let unit = unit.into();
    div()
        .flex()
        .items_end()
        .min_w_0()
        .overflow_hidden()
        .child(mono_label(window, v, vs, semi, vl, vc).flex_none())
        .when(!unit.is_empty(), |d| d.child(mono_label(window, unit, us, false, ul, uc).flex_none().ml(px(ml)).mb(px(below(vl, vs) - below(ul, us)))))
}

/// Chip nhiệt `.tchip` (mono 10/600, chấm 6, cách 5) — `label` = chữ trước số ("nóng nhất ", "chipset ").
fn tchip(window: &Window, kind: View, t: Option<f32>, lbl: &str, ok: Rgba, na: Rgba, over: Option<Rgba>, th: &Theme) -> Div {
    let p = &th.css;
    let cream = th.id == 'd' && ok != p.ok; // ô nền kem của chủ đề D: vàng / đỏ phải đậm mới đọc được
    let col = over.unwrap_or(match tcls(kind, t) {
        TCls::Ok => ok,
        TCls::Warn => if cream { rgb(0x8a5a00) } else { p.warn },
        TCls::Bad => if cream { rgb(0xc62828) } else { p.bad },
        TCls::Na => na,
    });
    let txt: SharedString = match t {
        Some(t) => format!("{lbl}{t:.0}°C").into(),
        None if !lbl.is_empty() => "nhiệt —".into(),
        None => "—".into(),
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .child(div().flex_none().size(px(6.)).rounded(px(3.)).bg(col))
        .child(mono_label(window, txt, 10., true, 14.5, col))
}

/// Chữ 1 dòng co được, cắt "…" (white-space:nowrap; overflow:hidden; text-overflow:ellipsis).
fn clip(d: Div) -> Div {
    d.min_w_0().overflow_hidden().text_ellipsis()
}

// ---------------------------------------------------------------- trang chủ

pub type OnView = Rc<dyn Fn(View, &mut Window, &mut App)>;
pub type OnAct = Rc<dyn Fn(&mut Window, &mut App)>;
pub type OnId = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;
pub type OnTab = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Cửa sổ chính, tab Trang chủ: thanh tiêu đề + bento.
#[derive(IntoElement)]
pub struct Home {
    st: Rc<HomeState>,
    on_view: Option<OnView>,
    on_resolve: Option<OnId>,
    on_close_all: Option<OnAct>,
    on_close_all_force: Option<OnAct>,
    on_rescan: Option<OnAct>,
    on_media: Option<OnAct>,
    on_reconnect: Option<OnAct>,
    on_eject_down: Option<OnDown>,
    eject_drag: f32,
    titlebar: Option<AnyElement>,
    on_split: Option<OnSplit>,
    /// khe đang kéo (tô sáng)
    split_on: Option<Split>,
    on_kill_tools: Option<OnAct>,
    on_dev_open: Option<OnId>,
    on_dev_act: Option<OnDevAct>,
    /// 1.0.7 — 3 nút nhanh trên thẻ ổ (Main.svelte .hero-top .qa): "vung" · "full" · "vid"
    on_quick: Option<Rc<dyn Fn(&'static str, &mut Window, &mut App)>>,
    on_focus_app: Option<Rc<dyn Fn(SharedString, &mut Window, &mut App)>>,
    on_disk: Option<OnDisk>,
    on_mix: Option<OnMix>,
    on_tool_move: Option<Rc<dyn Fn(SharedString, SharedString, &mut Window, &mut App)>>,
}

/// nhấn chuột lên nút trượt: tham số = quãng kéo tối đa của núm (px)
pub type OnDown = Rc<dyn Fn(f32, &mut Window, &mut App)>;

impl Home {
    pub fn new(st: HomeState) -> Self {
        Self {
            st: Rc::new(st),
            on_view: None,
            on_resolve: None,
            on_close_all: None,
            on_close_all_force: None,
            on_rescan: None,
            on_media: None,
            on_reconnect: None,
            on_eject_down: None,
            eject_drag: 0.,
            titlebar: None,
            on_split: None,
            split_on: None,
            on_kill_tools: None,
            on_dev_open: None,
            on_dev_act: None,
            on_quick: None,
            on_focus_app: None,
            on_tool_move: None,
            on_disk: None,
            on_mix: None,
        }
    }
    /// ô Ổ đĩa: chọn ổ xem, quét rác, mở ổ
    pub fn on_disk(mut self, f: impl Fn(DiskAct, &mut Window, &mut App) + 'static) -> Self {
        self.on_disk = Some(Rc::new(f));
        self
    }
    /// ô Mixer: âm lượng, tắt tiếng, đổi loa
    pub fn on_mix(mut self, f: impl Fn(MixAct, &mut Window, &mut App) + 'static) -> Self {
        self.on_mix = Some(Rc::new(f));
        self
    }

    /// 1.0.15: kéo ô tiện ích `from` thả lên ô `to`
    pub fn on_tool_move(mut self, f: impl Fn(SharedString, SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_tool_move = Some(Rc::new(f));
        self
    }

    /// bấm tên app đang giữ ổ → đưa app đó lên trước
    pub fn on_focus_app(mut self, f: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_focus_app = Some(Rc::new(f));
        self
    }
    pub fn on_quick(mut self, f: impl Fn(&'static str, &mut Window, &mut App) + 'static) -> Self {
        self.on_quick = Some(Rc::new(f));
        self
    }
    /// nút "Tắt ngay" trên dòng tiến trình nền
    pub fn on_kill_tools(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_kill_tools = Some(Rc::new(f));
        self
    }
    /// bấm thẻ thiết bị → mở tab Thiết bị (id rỗng = mở tab)
    pub fn on_dev_open(mut self, f: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_dev_open = Some(Rc::new(f));
        self
    }
    pub fn on_dev_act(mut self, f: impl Fn(DevAct, &mut Window, &mut App) + 'static) -> Self {
        self.on_dev_act = Some(Rc::new(f));
        self
    }
    /// bấm ô chỉ số / nút ✕ màn chấm → đổi màn chấm (bấm lại ô đang chọn → về tốc độ ổ)
    pub fn on_view(mut self, f: impl Fn(View, &mut Window, &mut App) + 'static) -> Self {
        self.on_view = Some(Rc::new(f));
        self
    }
    /// nút chính của 1 app giữ ổ (Lưu & đóng / Đóng cửa sổ / Tạm dừng …)
    pub fn on_resolve(mut self, f: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_resolve = Some(Rc::new(f));
        self
    }
    pub fn on_close_all(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close_all = Some(Rc::new(f));
        self
    }
    pub fn on_close_all_force(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close_all_force = Some(Rc::new(f));
        self
    }
    pub fn on_rescan(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_rescan = Some(Rc::new(f));
        self
    }
    pub fn on_media(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_media = Some(Rc::new(f));
        self
    }
    /// Nhấn lên nút trượt tháo — vỏ theo dõi chuột rồi gọi [`Home::eject_drag`] mỗi khung.
    pub fn on_eject_down(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_eject_down = Some(Rc::new(f));
        self
    }
    /// Núm đang kéo lệch x px.
    pub fn eject_drag(mut self, x: f32) -> Self {
        self.eject_drag = x;
        self
    }
    /// Nút "Kết nối lại" (đã ngắt, cáp vẫn cắm).
    pub fn on_reconnect(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_reconnect = Some(Rc::new(f));
        self
    }
    /// Nhấn khe giữa 2 cột / 2 ô → vỏ theo dõi chuột rồi đổi `layout` (Bento.svelte kéo khe).
    pub fn on_split(mut self, f: impl Fn(Split, &mut Window, &mut App) + 'static) -> Self {
        self.on_split = Some(Rc::new(f));
        self
    }
    pub fn split_on(mut self, s: Option<Split>) -> Self {
        self.split_on = s;
        self
    }
    /// Thanh tiêu đề do vỏ dựng (nút cửa sổ, menu); không đặt → [`TitleBar`] mặc định.
    pub fn titlebar(mut self, t: impl IntoElement) -> Self {
        self.titlebar = Some(t.into_any_element());
        self
    }
}

/// Bề rộng phần thân bento: cửa sổ − viền 2 − đệm 2 × 10 − khe thanh cuộn 10
/// (Chrome giữ chỗ thanh cuộn `scrollbar-width:thin` vì thân luôn tràn — ảnh chuẩn: bento 1068 ở cửa sổ 1100).
pub fn bento_w(vw: f32) -> f32 {
    vw - 2. - 20. - 10.
}

impl RenderOnce for Home {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let th = theme(cx);
        let p = &th.css;
        let vw = f32::from(window.viewport_size().width);
        let bw = bento_w(vw);
        let compact = bw + 10. < 700.; // Bento.svelte: compact = clientWidth < 700 (clientWidth không tính thanh cuộn)
        let st = self.st.clone();
        let l = st.layout.clone();

        let mut eject: Option<AnyElement> = None;
        let tile = |me: &Self, id: Tile, w: f32, window: &mut Window, cx: &mut App, _eject: &mut Option<AnyElement>| -> AnyElement {
            match id {
                Tile::Hero => me.hero(w, window, cx).into_any_element(),
                Tile::Apps => me.devs(w, window, cx).into_any_element(),
                Tile::SysDisk => me.sysdisk(w, window, cx).into_any_element(),
                Tile::Mixer => me.mixer(w, window, cx).into_any_element(),
                Tile::Drives => me.drives(w, window, cx).into_any_element(),
                Tile::Net => me.net(window, cx).into_any_element(),
                Tile::Tools => me.tools(w, cx).into_any_element(),
                k => me.sen(k, window, cx).into_any_element(),
            }
        };
        let gutter = |me: &Self, id: ElementId, sp: Split, vertical: bool| -> Stateful<Div> {
            let on = me.split_on.is_some_and(|s| same_slot(s, sp));
            let f = me.on_split.clone();
            let line = alpha(p.t2, if on { 0.55 } else { 0. });
            div()
                .id(id)
                .flex_none()
                .relative()
                .map(|d| if vertical { d.w(px(10.)).h_full() } else { d.h(px(10.)).w_full() })
                .when_some(f, move |d, f| {
                    d.cursor(if vertical { CursorStyle::ResizeLeftRight } else { CursorStyle::ResizeUpDown })
                        .child(
                            div()
                                .absolute()
                                .map(|d| if vertical { d.left(px(4.)).top(px(24.)).bottom(px(24.)).w(px(2.)) } else { d.top(px(4.)).left(px(24.)).right(px(24.)).h(px(2.)) })
                                .rounded(px(1.))
                                .bg(line)
                                .hover(|s| s.bg(alpha(p.t2, 0.35))),
                        )
                        .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                            cx.stop_propagation();
                            f(sp, w, cx)
                        })
                })
        };
        let row_el = |me: &Self, row: &Row, cw: f32, cr: Option<(usize, usize)>, window: &mut Window, cx: &mut App, eject: &mut Option<AnyElement>| -> Div {
            let n = row.t.len();
            let ws = row.w.unwrap_or([0.5, 0.5]);
            let inner = cw - 10. * (n as f32 - 1.);
            // 1.0.22: hàng co giãn có cao tối thiểu RÕ RÀNG (= ô cao nhất) — không thì tối thiểu tự động = cả nội dung
            // (vd. danh sách app giữ ổ dài) → hàng không co, đẩy thân dài ra
            let rmin = row.t.iter().map(|t| t.min_h()).fold(0., f32::max);
            let mut d = div().flex().min_w_0().map(|d| if row.h > 0. && !compact { d.flex_grow(row.h).flex_shrink(1.).flex_basis(px(0.)).min_h(px(rmin)) } else { d.flex_none() });
            for (k, &id) in row.t.iter().enumerate() {
                if k == 1 {
                    d = d.child(match cr {
                        Some((c, r)) => gutter(me, ("g-row", c * 32 + r).into(), Split::Row { c, r, inner }, true).into_any_element(),
                        None => div().flex_none().w(px(10.)).into_any_element(),
                    });
                }
                let fw = if n == 2 { ws[k] } else { 1. };
                let tw = if n == 2 { inner * ws[k] / (ws[0] + ws[1]) } else { inner };
                d = d.child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .flex_grow(fw)
                        .flex_shrink(1.)
                        .flex_basis(px(0.))
                        .map(|d| if compact { d.h(px(me.stack_h(id, tw))) } else { d.min_h(px(id.min_h())) })
                        .child(tile(me, id, tw, window, cx, eject)),
                );
            }
            d
        };

        let body = if compact {
            let mut col = div().flex().flex_col().gap(px(10.)).w(px(bw));
            for c in 0..2 {
                for row in &l.rows[c] {
                    col = col.child(row_el(&self, row, bw, None, window, cx, &mut eject));
                }
            }
            div().flex().child(col)
        } else {
            let free = bw - 10.;
            let sum = l.cols[0] + l.cols[1];
            // 1.0.22: cao BẰNG khung (các hàng co giãn lấp đầy) nhưng không thấp hơn tổng tối thiểu của cột cao nhất → cửa sổ thấp
            // thì thân dài ra và CUỘN (1.0.20: cao cố định → thẻ tràn ra ngoài bị cắt sát góc bo; 1.0.21 min_h_full: cao theo
            // toàn bộ nội dung → hàng tiện ích bị đẩy xuống). 
            let need = (0..2)
                .map(|c| {
                    let rows = &l.rows[c];
                    rows.iter().map(|r| r.t.iter().map(|&t| t.min_h()).fold(0., f32::max)).sum::<f32>() + 10. * (rows.len().max(1) - 1) as f32
                })
                .fold(0., f32::max);
            let mut b = div().flex().h_full().min_h(px(need));
            for c in 0..2 {
                if c == 1 {
                    b = b.child(gutter(&self, "g-col".into(), Split::Col { free }, true));
                }
                let cw = free * l.cols[c] / sum;
                let mut col = div().flex().flex_col().min_w_0().min_h_0().flex_grow(l.cols[c]).flex_shrink(1.).flex_basis(px(0.));
                for (r, row) in l.rows[c].iter().enumerate() {
                    if r > 0 {
                        col = col.child(div().flex_none().h(px(10.)));
                    }
                    col = col.child(row_el(&self, row, cw, Some((c, r)), window, cx, &mut eject));
                }
                b = b.child(col);
            }
            b.w(px(bw))
        };

        let tb = self.titlebar.take().unwrap_or_else(|| TitleBar::new(0).into_any_element());
        div()
            .size_full()
            .flex()
            .flex_col()
            .font_family(crate::theme::FONT_UI)
            .font_features(crate::widgets::kern())
            .text_color(p.t1)
            .child(tb)
            // 1.0.21: vùng cuộn lùi vào 10 px mỗi phía (ngoài) → nội dung cuộn bị cắt ở đường thẳng nằm TRONG khung bo 28,
            // không bao giờ đè góc bo. Tổng lề ngang giữ nguyên 10 + 20 (bento_w không đổi).
            .child(
                div().flex_1().min_h_0().flex().flex_col().p(px(10.)).child(
                    div()
                        .id("home-body")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pr(px(10.))
                        .child(body),
                ),
            )
    }
}

impl Home {
    /// Cao của ô khi cửa sổ hẹp, các ô xếp 1 cột rồi cuộn.
    fn stack_h(&self, t: Tile, w: f32) -> f32 {
        match t {
            Tile::Hero => 230.,
            Tile::Apps => self.devs_h(w),
            Tile::Drives => 330.,
            t => t.min_h(),
        }
    }

    // ------------------------------------------------------------ thẻ ổ

    fn hero(&self, w: f32, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let th = theme(cx);
        let p = &th.css;
        let s = &self.st.t;
        let q = w - 2. - 44.;
        let narrow = q <= 460.;

        // màn chấm + nhãn + công cụ
        let lcd_left: Div = {
            let base = |t: &str| mono_label(window, t.to_string(), 10., false, 14.5, p.t3);
            let b = |t: &str, c: Rgba| mono_label(window, t.to_string(), 10., true, 14.5, c);
            let sp = || mono_label(window, " ".to_string(), 10., false, 14.5, p.t3);
            let row = div().flex().items_center().overflow_hidden();
            match s.view {
                View::Ssd => row.child(base("Tốc độ ghi · MB/s")),
                View::Cpu if s.hybrid => row.child(base("CPU · % · ")).child(b("nhân P", th.cat.cpu)).child(sp()).child(b("nhân E", th.cat2.cpu)),
                View::Cpu => row.child(base("CPU · %")),
                View::Gpu => row.child(base("GPU · % · ")).child(b("Encode", th.cat2.gpu)).child(sp()).child(b("nhiệt", p.temp)),
                View::Ram => row.child(base("RAM · % đang dùng")),
                View::Net => row.child(base("Mạng · ")).child(b("xuống", th.cat.net)).child(sp()).child(b("lên", th.cat2.net)).child(base(" · Mb/s")),
            }
        };
        let tool_btn = |id: &'static str| {
            div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .gap(px(5.))
                .h(px(20.))
                .px(px(10.))
                .border_1()
                .border_color(p.line2)
                .rounded(px(4.))
                .bg(th.t.lcd_bg)
                .cursor_pointer()
        };
        let (fv, fd) = (self.on_view.clone(), self.on_quick.clone());
        let lcd_right: SharedString = match s.phase {
            super::tray::Phase::Done => "đã ngắt khỏi máy".into(),
            super::tray::Phase::Reconnecting => "đang kết nối lại…".into(),
            _ => "30 giây gần nhất".into(),
        };
        let tools = div()
            .absolute()
            .right(px(10.))
            .top(px(5.))
            .flex()
            .items_center()
            .gap(px(10.))
            .map(|d| match s.view {
                View::Ssd => d.when(!narrow, |d| d.child(mono_label(window, lcd_right, 10., false, 14.5, p.t3))),
                View::Cpu => d.child(tchip(window, View::Cpu, s.cpu_t, "nóng nhất ", p.ok, p.t3, None, th)),
                View::Gpu => d.child(tchip(window, View::Gpu, s.gpu_t, "", p.ok, p.t3, None, th)),
                View::Ram => d.child(tchip(window, View::Ram, s.ram_t, "", p.ok, p.t3, None, th)),
                View::Net => d.child(tchip(window, View::Net, s.pch_t, "chipset ", p.ok, p.t3, None, th)),
            })
            .child(WaveSpeed::new("lcd-wave", s.wave).still(true))
            .when(!narrow, |d| {
                d.child(
                    tool_btn("lcd-more")
                        .tooltip(tip("Mở tab Hệ thống: phần cứng, lịch sử, tiến trình"))
                        .child(label(window, "chi tiết", 10., false, 14.5, p.t2))
                        .child(icon("expand", 11., p.t3))
                        .when_some(fd, |d, f| d.on_click(move |_, w, cx| f("go-sys", w, cx))),
                )
            })
            .when(s.view != View::Ssd, |d| {
                d.child(tool_btn("lcd-x").px(px(4.)).tooltip(tip("Về tốc độ ổ")).child(icon("close-sm", 11., p.t3)).when_some(fv, |d, f| d.on_click(move |_, w, cx| f(View::Ssd, w, cx))))
            });
        let st2 = self.st.clone();
        let lcd = div()
            .relative()
            .flex_1()
            .min_h(px(100.))
            .rounded(px(8.))
            .border_1()
            .border_color(p.line)
            .bg(th.t.lcd_bg)
            .child(
                canvas(
                    |_, _, _| {},
                    move |b, _, window, cx| {
                        let g = lcd::Grid::new(b, 9.6);
                        if g.cols == 0 || g.rows == 0 {
                            return;
                        }
                        let (lit, ch) = frame_main(cx, th, &st2, g.cols, g.rows);
                        lcd::paint_dots(window, cx, &g, &lit, ch.as_ref(), th.c.off);
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .child(div().absolute().left(px(14.)).top(px(9.)).max_w(px((q - if narrow { 130. } else { 270. }).max(0.))).overflow_hidden().child(lcd_left))
            .child(tools);
        div()
            .id("hero")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .p(px(22.))
            .rounded(px(18.))
            .border_1()
            .border_color(card_border(th))
            .bg(p.s2)
            .overflow_hidden()
            .child(lcd)
    }

    // ------------------------------------------------------------ app giữ ổ

    fn drives(&self, w: f32, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let th = theme(cx);
        let st = &self.st;
        let s = &st.t;
        let q = w - 2. - 20.;
        let roomy = q > 460.;
        let live = s.phase == super::tray::Phase::Live;
        let off = matches!(s.phase, super::tray::Phase::Done | super::tray::Phase::Reconnecting);
        let letter = if off { s.e_letter.clone() } else { s.drive.as_ref().map(|d| d.1.clone()) };
        let n_act = st.blockers.iter().filter(|b| !b.resolved).count();
        let slider = self.eject_box(w, window, cx);
        let p = &th.css;

        let count = match (n_act, st.tools.len()) {
            (0, 0) => String::new(),
            (a, 0) => format!("{a} app"),
            (a, t) => format!("{a} app · {t} nền"),
        };
        // app đứng yên không chịu đóng → thêm nút buộc đóng cả loạt
        let stuck = st.blockers.iter().any(|b| b.stuck && !b.resolved);
        let small = |id: &'static str, t: &'static str, fg: Rgba, f: Option<OnAct>| {
            div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .h(px(24.))
                .px(px(11.))
                .rounded(px(12.))
                .border_1()
                .border_color(p.line2)
                .bg(p.s3)
                .child(label(window, t, 11., true, 15.95, fg))
                .map(|d| match f {
                    Some(f) => d.cursor_pointer().hover(|s| s.bg(p.s1)).on_click(move |_, w, cx| f(w, cx)),
                    None => d.opacity(0.5),
                })
        };
        let idle = |f: &Option<OnAct>| f.clone().filter(|_| !st.closing_all);
        let rescan = self.on_rescan.clone();
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .min_h(px(24.))
            .child(label(window, format!("Đang giữ ổ {}", letter.map(|l| format!("{l}:")).unwrap_or_default()), 13., true, 18.85, p.t2).flex_none())
            .child(div().flex_1().min_w_0().overflow_hidden().when(live && w > 280., |d| d.child(mono_label(window, count, 10., false, 14.5, p.t2))))
            .when(live && s.drive.is_some(), |d| {
                d.child(
                    div()
                        .id("rescan")
                        .size(px(24.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(12.))
                        .cursor_pointer()
                        .hover(|s| s.bg(p.s3))
                        .tooltip(tip("Quét lại app đang mở file trên ổ (tự quét mỗi 4 giây)"))
                        .child(icon("refresh", 12., if st.scanning { p.ok } else { p.t3 }))
                        .when_some(rescan, |d, f| d.on_click(move |_, w, cx| f(w, cx))),
                )
            })
            .when(n_act > 0 && live, |d| {
                d.when(stuck || roomy, |d| {
                    d.child(small("close-all-force", "Buộc đóng", p.bad, idle(&self.on_close_all_force)).tooltip(tip("Đóng lịch sự; app nào chưa thoát sau 8 giây sẽ bị buộc tắt")))
                })
                .child(small("close-all", if st.closing_all { "Đang đóng…" } else { "Đóng hết" }, p.t1, idle(&self.on_close_all)).tooltip(tip("Đóng lịch sự mọi app đang giữ ổ; app còn việc chưa lưu sẽ tự hỏi")))
            });

        // dòng tiến trình nền (Main.svelte .tools-row): gộp node / bash / cargo… thành 1 dòng, tự tắt khi trượt
        // 1.0.22: nằm CUỐI danh sách app và cuộn cùng (trước đứng cố định dưới → cửa sổ thấp thì che hết danh sách)
        let mut tools_row = (!st.tools.is_empty() && live).then(|| {
            let f = self.on_kill_tools.clone();
            let names = st.tools.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(", ");
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .mt(px(4.))
                .py(px(6.))
                .px(px(10.))
                .rounded(px(10.))
                .bg(p.s1)
                .border_1()
                .border_color(p.line)
                .child(div().flex_1().min_w_0().flex().flex_col().child(label(window, format!("Tiến trình chạy nền · {}", st.tools.len()), 11., true, 15.95, p.t2)).child(
                    clip(ui_text(10., false, 14.5, p.t3)).child(format!("tự tắt khi trượt · {names}")),
                ))
                .child(Btn::new("kill-tools", "Tắt ngay").ghost().when_some(f, |b, f| b.on_click(move |_, w, cx| f(w, cx))))
        });
        let empty = |child: AnyElement| div().flex().items_center().gap(px(12.)).py(px(10.)).px(px(6.)).child(child);
        let list: AnyElement = if s.phase == super::tray::Phase::Done {
            empty(Pill::new(Tone::Ok, "Ổ đã ngắt, không app nào còn giữ").into_any_element()).into_any_element()
        } else if s.drive.is_none() && live {
            empty(ui_text(11., true, 15.95, p.t3).child("Chưa cắm ổ USB").into_any_element()).into_any_element()
        } else if !st.scanned {
            empty(ui_text(11., true, 15.95, p.t3).child("Đang tìm app giữ ổ…").into_any_element()).into_any_element()
        } else if st.blockers.is_empty() {
            empty(Pill::new(Tone::Ok, "Không còn app nào giữ ổ").into_any_element())
                .when(st.denied > 0, |d| d.child(ui_text(11.5, false, 16.7, p.t3).child(format!("· {} tiến trình hệ thống không xem được", st.denied))))
                .into_any_element()
        } else {
            let mut l = div().id("blk-list").flex().flex_col().gap(px(2.)).flex_1().min_h_0().overflow_y_scroll();
            for (i, b) in st.blockers.iter().enumerate() {
                let fr = self.on_resolve.clone().filter(|_| !b.busy);
                let (ff, fid) = (self.on_focus_app.clone().filter(|_| !b.resolved), b.id.clone());
                let id = b.id.clone();
                let why_c = if b.write > 0.3 { p.warn } else { p.t3 };
                let why: SharedString = if !b.msg.is_empty() { b.msg.clone() } else { b.why.clone() };
                let hard = b.stuck || b.act.contains("hẳn");
                let act: AnyElement = if b.resolved {
                    Pill::new(Tone::Ok, "Đã nhả").into_any_element()
                } else {
                    let text: SharedString = if b.busy { "Đang đóng…".into() } else if b.stuck { "Buộc tắt".into() } else { b.act.clone() };
                    div()
                        .id(("act", i))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .h(px(24.))
                        .min_w(px(82.))
                        .px(px(11.))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(p.line2)
                        .bg(p.s3)
                        .child(label(window, text, 11., true, 15.95, if hard && !b.busy { p.bad } else { p.t1 }))
                        .map(|d| match fr {
                            Some(f) => d.cursor_pointer().hover(|s| s.bg(p.s1)).on_click(move |_, w, cx| f(id.clone(), w, cx)),
                            None => d.opacity(0.5),
                        })
                        .into_any_element()
                };
                l = l.child(
                    div()
                        .id(("app", i))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(8.))
                        .py(px(5.))
                        .px(px(4.))
                        .rounded(px(10.))
                        .hover(|s| s.bg(alpha(p.s3, 0.6)))
                        .when(b.resolved, |d| d.opacity(0.38))
                        .child(
                            div()
                                .flex_none()
                                .size(px(26.))
                                .rounded(px(7.))
                                .bg(b.bg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(ui_text(11., true, 15.95, b.fg).child(b.short.clone())),
                        )
                        .child(
                            div()
                                .id(("app-name", i))
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(clip(ui_text(11.5, true, 16.7, p.t1)).child(b.name.clone()))
                                .child(clip(ui_text(10., b.write > 0.3, 14.5, why_c)).child(why))
                                .tooltip(tip(if b.files.is_empty() { b.name.clone() } else { b.files.replace("  ", " ").into() }))
                                .when_some(ff, |d, f| d.cursor_pointer().on_click(move |_, w, cx| f(fid.clone(), w, cx))),
                        )
                        .child(act),
                );
            }
            if let Some(t) = tools_row.take() {
                l = l.child(t.flex_none());
            }
            l.into_any_element()
        };

        let cleaned = (!st.cleaned.is_empty()).then(|| {
            clip(ui_text(10., false, 14.5, p.t3)).mt(px(6.)).child(format!("Đã tự tắt: {}", st.cleaned.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(", ")))
        });
        self.card("blk", th)
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(10.))
            .child(slider)
            .child(head)
            .when(st.self_on_drive && live, |d| {
                d.child(ej_err("S.ynk đang chạy từ chính ổ này nên tự chặn tháo. Chép S.ynk.exe ra ổ C rồi mở lại.".into(), th))
            })
            .child(list)
            .children(tools_row)
            .children(cleaned)
    }

    /// 1.0.23 — ô bento Tiện ích (web Main.svelte `id === 'tools'` · .htcard): 5 nút, kéo thả để sắp xếp
    fn tools(&self, w: f32, cx: &mut App) -> Stateful<Div> {
        let th = theme(cx);
        let p = &th.css;
        let st = &self.st;
        // 1.0.9 (web .htools): Quản lý font (aA) · Dọn dẹp · Hiện phím (công tắc) · Chụp màn · Premiere — chỉ khi thẻ ≥ 330 px
        // 1.0.15: luôn hiện (web Main.svelte .htools), 5 cột đều, kéo thả để sắp xếp
            let slim = w < 620.; // hẹp: chỉ còn icon, tên ở tooltip
            let fq = self.on_quick.clone();
            let fm = self.on_tool_move.clone();
            let tool = |id: &'static str, k: &'static str, ic: AnyElement, t: &'static str, sub: SharedString| {
                let f = fq.clone();
                let fm = fm.clone();
                let key: SharedString = match id {
                    "ht-font" => "font",
                    "ht-clean" => "clean",
                    "ht-keys" => "keys",
                    "ht-cap" => "cap",
                    _ => "pr",
                }
                .into();
                let ok = p.ok;
                div()
                    .id(id)
                    // ô có công tắc rộng hơn một chút cho đủ tên
                    .flex_grow(if id == "ht-keys" { 1.12 } else { 1. })
                    .flex_shrink(1.)
                    .flex_basis(px(0.))
                    .min_w_0()
                    .h(px(38.))
                    .on_drag(ToolDrag(key.clone()), |d, _, _, cx| cx.new(|_| d.clone()))
                    .drag_over::<ToolDrag>(move |s, _, _, _| s.border_color(ok).bg(alpha(ok, 0.08)))
                    .when_some(fm, move |d, fm| {
                        let key = key.clone();
                        d.on_drop(move |from: &ToolDrag, w, cx| {
                            if from.0 != key {
                                fm(from.0.clone(), key.clone(), w, cx)
                            }
                        })
                    })
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(8.))
                    .rounded(px(10.))
                    .bg(p.s3)
                    .border_1()
                    .border_color(rgba(0, 0, 0, 0.))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.s1).border_color(p.line2))
                    .child(ic)
                    .map(|d| {
                        if slim {
                            return d.justify_center().tooltip(tip(t));
                        }
                        d.child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .flex_1()
                                .child(clip(ui_text(12., true, 17.4, p.t1)).child(t))
                                .child(clip(ui_text(10., false, 14.5, p.t3)).child(sub)),
                        )
                    })
                    .when_some(f, move |d, f| d.on_click(move |_, w, cx| f(k, w, cx)))
            };
            let hi = |name: &'static str, c: Rgba| div().size(px(26.)).flex_none().rounded(px(8.)).flex().items_center().justify_center().bg(alpha(c, 0.16)).child(icon(name, 16., c)).into_any_element();
            let fonts_sub: SharedString = match st.fam_may {
                Some(n) => format!("{n} họ").into(),
                None => "font máy".into(),
            };
            let on = st.keys_on;
            let fk = self.on_quick.clone();
            let knob = div()
                .id("ht-keys-sw")
                .w(px(28.))
                .h(px(16.))
                .flex_none()
                .relative()
                .rounded(px(999.))
                .bg(if on { alpha(p.ok, 0.22) } else { p.s1 })
                .border_1()
                .border_color(if on { alpha(p.ok, 0.5) } else { p.line2 })
                .cursor_pointer()
                .child(div().absolute().top(px(2.)).left(px(if on { 14. } else { 2. })).size(px(10.)).rounded(px(5.)).bg(if on { p.ok } else { p.t3 }))
                .when_some(fk, |d, f| {
                    d.on_click(move |_, w, cx| {
                        cx.stop_propagation();
                        f("keys-toggle", w, cx)
                    })
                });
            let pr = div()
                .size(px(28.))
                .flex_none()
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(0x6b46c1))
                .bg(rgb(0x2a1a4a))
                .flex()
                .items_center()
                .justify_center()
                .child(ui_text(11., true, 15.95, rgb(0xc9a2ff)).child("Pr"))
                .into_any_element();
            let mut items: Vec<(SharedString, Stateful<Div>)> = vec![
                ("font".into(), tool("ht-font", "fonts", div().w(px(28.)).flex_none().flex().justify_center().child(font_key(22.)).into_any_element(), "Quản lý font", fonts_sub)),
                ("clean".into(), tool("ht-clean", "go-clean", hi("ht-boost", rgb(0xff9f43)), "Dọn dẹp", "rác · tăng tốc".into())),
                ("keys".into(), tool("ht-keys", "go-keys", hi("ht-keys", rgb(0x64d5f0)), "Hiện phím", if on { "đang bật".into() } else { "đang tắt".into() }).child(knob)),
                ("cap".into(), tool("ht-cap", "go-cap", hi("ht-cap", rgb(0xd984f7)), "Chụp màn", "ảnh · video · thư viện".into())),
                ("pr".into(), tool("ht-pr", "go-pr", pr, "Premiere", "chuyển .prproj".into())),
            ];
            let rank = |k: &SharedString| st.tool_order.iter().position(|x| x == k).unwrap_or(99);
            items.sort_by_key(|(k, _)| rank(k));
            let row = div().flex().gap(px(8.)).flex_none().children(items.into_iter().map(|(_, d)| d));
            // thẻ ô bento (như .card): bo 18, viền, nền s2, đệm 10 — web .htcard
            div()
                .id("htcard")
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .justify_center()
                .p(px(8.))
                .rounded(px(18.))
                .border_1()
                .border_color(card_border(th))
                .bg(p.s2)
                .overflow_hidden()
                .child(row)
    }

    // ------------------------------------------------------------ ô chỉ số

    fn sen_box(&self, id: &'static str, kind: View, on: bool, cx: &App) -> (Stateful<Div>, SenSkin, Rgba) {
        let th = theme(cx);
        let c = match kind {
            View::Cpu => th.cat.cpu,
            View::Gpu => th.cat.gpu,
            View::Ram => th.cat.ram,
            View::Ssd => th.cat.ssd,
            View::Net => th.cat.net,
        };
        let sk = sen_skin(th, c, on);
        let f = self.on_view.clone();
        let cur = self.st.t.view;
        let d = div()
            .id(id)
            .flex_1()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .pt(px(9.))
            .px(px(10.))
            .pb(px(4.))
            .rounded(px(18.))
            .border_1()
            .border_color(sk.border)
            .bg(sk.bg)
            .when_some(sk.inset, |d, ic| {
                d.shadow(vec![BoxShadow { color: ic.into(), offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(2.), inset: true }])
            })
            .overflow_hidden()
            .cursor_pointer()
            .when_some(f, |d, f| {
                // Main.svelte setView: bấm ô đang chọn (≠ ssd) → về ssd
                d.on_click(move |_, w, cx| f(if kind == cur && kind != View::Ssd { View::Ssd } else { kind }, w, cx))
            });
        (d, sk, c)
    }

    /// hàng `.k`: icon 14 + tên (11/600) · chip nhiệt bên phải
    fn sen_k(&self, window: &Window, th: &Theme, sk: &SenSkin, kind: View, name: SharedString, t: Option<f32>, lbl: &str) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.))
            .min_w_0()
            .h(px(15.95))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .overflow_hidden()
                    .child(cat_ico(kind, 14., sk.ico))
                    // `.kn` cắt "…" trong CSS nhưng Chrome chỉ thiếu < 1 px ở ô hẹp (giãn chữ .1px) → cắt gọn, không thêm "…"
                    .child(ui_text(11., true, 15.95, sk.name).min_w_0().overflow_hidden().child(name)),
            )
            .child(tchip(window, kind, t, lbl, sk.chip_ok, sk.chip_na, sk.chip, th))
    }

    fn sen(&self, id: Tile, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let th = theme(cx);
        let st = &self.st;
        let s = &st.t;
        let (kind, eid, k, val, unit, temp, sub): (View, &'static str, SharedString, f32, &str, Option<f32>, SharedString) = match id {
            Tile::Cpu => (View::Cpu, "sen-cpu", "CPU".into(), s.cpu, "%", s.cpu_t, st.cpu_sub.clone()),
            Tile::Gpu => (View::Gpu, "sen-gpu", "GPU".into(), s.gpu, "%", s.gpu_t, st.gpu_sub.clone()),
            Tile::Ram => (View::Ram, "sen-ram", "RAM".into(), s.ram, "%", s.ram_t, st.ram_sub.clone()),
            _ => {
                let (k, sub): (SharedString, SharedString) = match &s.drive {
                    Some((_, l)) => (format!("SSD · {l}:").into(), format!("ghi {:.0} · đọc {:.0} MB/s", s.speed, s.read).into()),
                    None => ("SSD".into(), "chưa cắm ổ USB".into()),
                };
                (View::Ssd, "sen-ssd", k, s.busy, "% bận", s.ssd_t, sub)
            }
        };
        let on = s.view == kind;
        let (d, sk, c) = self.sen_box(eid, kind, on, cx);
        let f = (val / 100.).clamp(0., 1.);
        let fill = sk.fill.unwrap_or(if f > 0.85 { th.c.bad } else { c });
        let bar = MBar::fluid(f, fill).mark(0.85).when_some(sk.track, |b, t| b.track(t)).when_some(sk.mark, |b, m| b.mark_color(m));
        d.child(self.sen_k(window, th, &sk, kind, k, temp, ""))
            .child(num_unit(window, format!("{val:.0}"), 22., sk.v_semibold, sk.v, unit.to_string(), 12., sk.small, 0.).mb(px(4.)))
            .child(div().py(px(2.)).child(bar))
            .child(clip(mono_text(10., false, 14.5, sk.sub)).mt_auto().child(sub))
    }

    fn net(&self, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let th = theme(cx);
        let st = &self.st;
        let s = &st.t;
        let on = s.view == View::Net;
        let (d, sk, c) = self.sen_box("sen-net", View::Net, on, cx);
        let f = (s.net_d / 1000.).clamp(0., 1.);
        let fill = sk.fill.unwrap_or(c);
        let bar = MBar::fluid(f, fill).when_some(sk.track, |b, t| b.track(t));
        let nd = vn(s.net_d, if s.net_d < 10. { 1 } else { 0 });
        let nu = vn(st.net_u, if st.net_u < 10. { 1 } else { 0 });
        let name: SharedString = if st.net_name.is_empty() { "—".into() } else { st.net_name.clone() };
        d.child(self.sen_k(window, th, &sk, View::Net, "Mạng".into(), s.pch_t, "chipset "))
            .child(
                div()
                    .flex()
                    .items_end()
                    .mb(px(4.))
                    .min_w_0()
                    .overflow_hidden()
                    .child(num_unit(window, format!("↓ {nd}"), 22., sk.v_semibold, sk.v, "Mb/s", 12., sk.small, 0.).flex_none())
                    // &nbsp; + 1 dấu cách giữa 2 cụm (cỡ 22, đơn cách: 2 × 0,6 em)
                    .child(div().flex_none().w(px(22. * 0.6 * 2.)))
                    .child(num_unit(window, format!("↑ {nu}"), 22., sk.v_semibold, sk.v, "Mb/s", 12., sk.small, 0.).flex_none()),
            )
            .child(div().py(px(2.)).child(bar))
            .child(clip(mono_text(10., false, 14.5, sk.sub)).mt_auto().child(format!("{name} · card mạng không có cảm biến nhiệt")))
    }
}

/// Hộp lỗi `.ej-err` (app.css 474-476): nền đỏ 8 %, viền đỏ 25 %, chữ #ffb3b3 12/1,45, chấm 7.
fn ej_err(msg: SharedString, th: &Theme) -> Div {
    let a = th.id == 'a';
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .py(px(8.))
        .px(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(if a { clear() } else { rgba(255, 107, 107, 0.25) })
        .bg(if a { rgba(0, 0, 0, 0.85) } else { rgba(255, 107, 107, 0.08) })
        .child(div().flex_none().size(px(7.)).mt(px(5.)).rounded(px(3.5)).bg(th.css.bad))
        .child(ui_text(12., false, 17.4, rgb(0xffb3b3)).whitespace_normal().child(msg))
}
