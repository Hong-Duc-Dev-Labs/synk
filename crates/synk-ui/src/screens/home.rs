//! Trang chủ cửa sổ chính (GĐ 4 — app/src/lib/Main.svelte tab "drive" + Bento.svelte).
//! Bento 2 cột · hàng · 1–2 ô (bento-core.ts); cửa sổ < 700 px → 1 cột, hàng tự cao, thân cuộn dọc.
//! Ô: thẻ ổ (hero: tên ổ + chip, màn chấm frameMain, dải media Premiere, 4 ô số + nút trượt tháo),
//! danh sách app giữ ổ (blk), 4 ô chỉ số CPU/GPU/RAM/SSD (sen), Mạng, Ổ khác.
//! Số đo theo app.css + ui-standard.css + themes.css (dòng CSS ghi kèm) và cây style chuẩn chuan/main-*.json.
//! Container query (@container hero / blk) tính từ bề rộng ô — bento tự chia nên biết trước bề rộng từng ô.

use super::tray::{cat_ico, stable_max, tcls, TCls, TrayState, View, WAVE_PTS};
use crate::icons::{icon, layered};
use crate::lcd::{
    self,
    chart::{Chart, Series},
    font::{text, text_fit, text_fit_w, text_w},
    Lit,
};
use crate::theme::{alpha, theme, Theme};
use crate::widgets::controls::{Btn, Eject, MBar, Pill, Range, Seg, Tone};
use crate::widgets::titlebar::TitleBar;
use crate::widgets::truot;
use crate::widgets::wave::WaveSpeed;
use crate::widgets::{label, mono_label, mono_text, tip, ui_text};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;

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
    Drives,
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
        }
    }
    /// bento-core.ts MIN_H — cao nhỏ nhất của ô
    pub fn min_h(self) -> f32 {
        match self {
            Self::Hero => 268.,
            // 1.0.22: theo nội dung thật bản Rust — Thiết bị: đầu 42 + 1 hàng thẻ ngang 116 + tiện ích 58 + đệm 22;
            // cột phải: khung giữ ổ (đầu + 1 app + tiến trình nền) + Ổ khác
            Self::Apps => 180., // 1.0.23: hàng tiện ích ra ô riêng → đầu 42 + 1 hàng thẻ 116 + đệm 22
            Self::Tools => 70.,
            Self::Drives => 280.,
            _ => 112., // 1.0.23: ô chỉ số Rust cao ~112 (96 → chữ số bị cắt khi hàng co, mẫu Theo dõi)
        }
    }
}

/// Hàng: 1–2 ô; `h` = 0 tự cao theo nội dung, > 0 trọng số chia phần cao còn lại; `w` tỉ lệ 2 ô.
#[derive(Clone, Debug)]
pub struct Row {
    pub t: Vec<Tile>,
    pub h: f32,
    pub w: Option<[f32; 2]>,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub cols: [f32; 2],
    pub rows: [Vec<Row>; 2],
}

impl Default for Layout {
    /// PRESETS[0] "Mặc định"
    fn default() -> Self {
        let r = |t: &[Tile], h: f32| Row { t: t.to_vec(), h, w: None };
        use Tile::*;
        Self {
            cols: [0.69, 0.31],
            rows: [vec![r(&[Hero], 0.), r(&[Apps], 1.), r(&[Tools], 0.)], vec![r(&[Cpu, Gpu], 0.), r(&[Ram, Ssd], 0.), r(&[Net], 0.), r(&[Drives], 1.)]],
        }
    }
}

/// bento-core.ts PRESETS: (id, tên, gợi ý)
pub const PRESETS: [(&str, &str, &str); 4] = [
    ("def", "Mặc định", "Ổ + màn chấm + app bên trái, chỉ số bên phải"),
    ("big", "Màn chấm to", "Màn chấm sáng cao gấp đôi, cột chỉ số hẹp"),
    ("mon", "Theo dõi", "Ô chỉ số to, chia đôi màn hình"),
    ("ej", "Tháo nhanh", "Danh sách app giữ ổ lên đầu"),
];

impl Layout {
    /// Bố cục mẫu theo id (không biết → Mặc định).
    pub fn preset(id: &str) -> Self {
        let r = |t: &[Tile], h: f32| Row { t: t.to_vec(), h, w: None };
        use Tile::*;
        let right = |h: f32, d: f32| vec![r(&[Cpu, Gpu], h), r(&[Ram, Ssd], h), r(&[Net], h), r(&[Drives], d)];
        match id {
            "big" => Self { cols: [0.74, 0.26], rows: [vec![r(&[Hero], 2.), r(&[Apps], 1.), r(&[Tools], 0.)], right(0., 1.)] },
            "mon" => Self { cols: [0.5, 0.5], rows: [vec![r(&[Hero], 0.), r(&[Apps], 1.), r(&[Tools], 0.)], right(1., 0.)] },
            "ej" => Self { cols: [0.66, 0.34], rows: [vec![r(&[Apps], 1.), r(&[Tools], 0.), r(&[Hero], 0.)], right(0., 1.)] },
            _ => Self::default(),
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

/// Ổ khác trong thẻ "Ổ khác".
#[derive(Clone, Debug)]
pub struct OtherDrive {
    pub letter: SharedString,
    /// serial (hoặc khoá ổn định) để lưu tên/màu riêng
    pub serial: SharedString,
    pub name: SharedString,
    pub color: SharedString,
    pub usb: bool,
    pub free: u64,
    pub total: u64,
    /// MB/s ghi hiện tại (chỉ ổ USB được PDH theo dõi)
    pub write: f32,
    pub busy: Option<f32>,
}

/// Sức khoẻ + lịch sử ghi của ổ đang chọn (thẻ "Ổ & sức khoẻ").
#[derive(Clone, Debug, Default)]
pub struct DriveHealth {
    pub serial: SharedString,
    pub name: SharedString,
    pub color: SharedString,
    pub policy: SharedString,
    /// true = Quick removal (an toàn để rút), false = Better performance / không rõ
    pub policy_ok: bool,
    /// dòng SMART đã định dạng
    pub smart: SharedString,
    pub today_write: u64,
    pub today_read: u64,
    pub total_write: u64,
    pub total_read: u64,
}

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
    /// nhãn ổ (lchip "G: · T7 Shield")
    pub label: SharedString,
    /// màu riêng của ổ (hex, rỗng = mặc định)
    pub color: SharedString,
    /// sức khoẻ + lịch sử ổ đang chọn; None = chưa có ổ
    pub health: Option<DriveHealth>,
    pub fs: SharedString,
    pub bus: SharedString,
    pub total: u64,
    pub free: u64,
    /// font từ ổ: None = không hiện chip; Some(None) = đang nạp; Some(Some(n))
    pub fonts: Option<Option<usize>>,
    /// 1.0.25: số họ font đã cài trong máy (ô tiện ích Quản lý font); None = chưa quét
    pub fam_may: Option<usize>,
    /// chữ chip sao lưu ("2 giờ trước", "42%", "Sao lưu lỗi"); None = chưa bật sao lưu
    pub backup: Option<SharedString>,
    pub media: Media,
    pub blockers: Vec<Blocker>,
    pub scanned: bool,
    pub scanning: bool,
    pub closing_all: bool,
    pub denied: usize,
    pub self_on_drive: bool,
    pub others: Vec<OtherDrive>,
    pub cpu_sub: SharedString,
    pub gpu_sub: SharedString,
    pub ram_sub: SharedString,
    pub net_u: f32,
    pub net_name: SharedString,
    pub host: SharedString,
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
    /// 1.0.18: thẻ dưới hiện Âm thanh thay cho Thiết bị
    pub hview_au: bool,
    /// 1.0.18: Âm thanh đang xem micro (false = loa / tai nghe)
    pub au_cap: bool,
    pub au: Vec<AuRow>,
    /// thông báo ngắn ("Âm thanh mặc định → TP35 Pro")
    pub au_msg: SharedString,
}

/// 1.0.18 — một nguồn âm thanh của Windows trên trang chủ
#[derive(Clone, Debug, Default)]
pub struct AuRow {
    pub id: SharedString,
    /// tên đầy đủ của Windows: "Headphones (TP35 Pro)"
    pub name: SharedString,
    pub capture: bool,
    /// 0…100
    pub vol: f32,
    pub muted: bool,
    pub def: bool,
    /// mức tiếng lúc này 0…1
    pub peak: f32,
}

/// 1.0.18 — thao tác trên mục Âm thanh
#[derive(Clone)]
pub enum AuAct {
    /// true = xem Âm thanh, false = Thiết bị
    View(bool),
    /// true = micro
    Cap(bool),
    Vol(SharedString, f32),
    Mute(SharedString, bool),
    Default(SharedString),
    OpenWin,
}

/// "Headphones (TP35 Pro)" → ("TP35 Pro", loại icon, tên loại). Màn HDMI: "ASUS PA279 (NVIDIA High Definition Audio)" → "ASUS PA279".
pub fn au_split(name: &str, capture: bool) -> (String, &'static str, &'static str) {
    let n = name.to_lowercase();
    let (outer, inner) = match (name.find('('), name.rfind(')')) {
        (Some(i), Some(j)) if j > i => (name[..i].trim().to_string(), name[i + 1..j].trim().to_string()),
        _ => (name.to_string(), String::new()),
    };
    let gpu = ["nvidia", "amd high", "intel(r) display", "high definition audio"].iter().any(|k| inner.to_lowercase().contains(k));
    let dev = if inner.is_empty() || gpu { outer } else { inner.replace("(R)", "").trim().to_string() };
    let (ico, k) = if capture {
        ("au-mic", "Micro")
    } else if gpu || n.contains("hdmi") || n.contains("displayport") {
        ("au-hdmi", "Màn hình")
    } else if ["bluetooth", "hands-free", "airpods", "buds", "wh-"].iter().any(|k| n.contains(k)) {
        ("au-bt", "Bluetooth")
    } else if ["digital", "spdif", "optical"].iter().any(|k| n.contains(k)) {
        ("au-digital", "Quang / số")
    } else if ["headphone", "headset", "tai nghe"].iter().any(|k| n.contains(k)) {
        ("au-head", "Tai nghe")
    } else {
        ("au-spk", "Loa")
    };
    (dev, ico, k)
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

const GB: f64 = 1073741824.;

/// 1.0.9: chiều cao thẻ Thiết bị đo ở khung trước (như @container của web) → đủ cao (≥ 330) mới hiện hàng tiện ích
static DEV_H: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn hexc(s: &str) -> Rgba {
    let v = u32::from_str_radix(s.trim().trim_start_matches('#'), 16).unwrap_or(0xd4f03c);
    rgb(v)
}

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

/// state.svelte.ts gb(): byte → GB, dấu phẩy thập phân
pub fn gb(b: u64, d: usize) -> String {
    format!("{:.*}", d, b as f64 / GB).replace('.', ",")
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
    on_tool_move: Option<Rc<dyn Fn(SharedString, SharedString, &mut Window, &mut App)>>,
    on_au: Option<Rc<dyn Fn(AuAct, &mut Window, &mut App)>>,
    on_drive_pick: Option<OnId>,
    on_drive_edit: Option<OnId>,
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
            on_au: None,
            on_drive_pick: None,
            on_drive_edit: None,
        }
    }
    /// 1.0.27: chọn ổ USB khác làm ổ đang theo dõi (lưu theo serial)
    pub fn on_drive_pick(mut self, f: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_drive_pick = Some(Rc::new(f));
        self
    }
    /// 1.0.27: đổi tên / màu riêng của ổ
    pub fn on_drive_edit(mut self, f: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_drive_edit = Some(Rc::new(f));
        self
    }
    /// 3 nút chụp nhanh trên thẻ ổ: "vung" (chụp vùng) · "full" (toàn màn) · "vid" (quay)
    /// 1.0.18: thao tác trên mục Âm thanh (đổi mặc định, âm lượng, tắt tiếng…)
    pub fn on_au(mut self, f: impl Fn(AuAct, &mut Window, &mut App) + 'static) -> Self {
        self.on_au = Some(Rc::new(f));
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
                // 09/12: ô "apps" = thẻ Thiết bị to; ô "drives" = cột phải: app giữ ổ (gọn) + Ổ khác
                Tile::Apps => me.devs(w, window, cx).into_any_element(),
                Tile::Drives => div()
                    .id("rcol")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(me.apps(w, window, cx))
                    .child(me.drives(window, cx).flex_none().flex_shrink(1.))
                    .into_any_element(),
                Tile::Net => me.net(window, cx).into_any_element(),
                Tile::Tools => me.tools(cx).into_any_element(),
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
                        .min_h(px(id.min_h()))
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
            // toàn bộ nội dung → hàng tiện ích bị đẩy xuống). Hàng tự cao (h = 0) tính theo cỡ thường gặp.
            let est = |t: Tile| match t {
                Tile::Hero => 350.,
                Tile::Apps | Tile::Drives => 300.,
                Tile::Tools => 70.,
                _ => 112.,
            };
            let need = (0..2)
                .map(|c| {
                    let rows = &l.rows[c];
                    rows.iter().map(|r| r.t.iter().map(|&t| if r.h > 0. { t.min_h() } else { est(t) }).fold(0., f32::max)).sum::<f32>() + 10. * (rows.len().max(1) - 1) as f32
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

        let tb = self.titlebar.take().unwrap_or_else(|| TitleBar::new(0).sub(st.host.clone()).into_any_element());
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
    // ------------------------------------------------------------ thẻ ổ

    fn hero(&self, w: f32, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let th = theme(cx);
        let p = &th.css;
        let sk = hero_skin(th);
        let st = &self.st;
        let s = &st.t;
        let q = w - 2. - 20.; // @container hero = hộp nội dung thẻ
        let (q640, q500, q380) = (q <= 640., q <= 500., q <= 380.);
        let off = matches!(s.phase, super::tray::Phase::Done | super::tray::Phase::Reconnecting);
        let live = s.phase == super::tray::Phase::Live;
        let has = s.drive.is_some() && !off;

        // tên + chữ ổ
        let (d_name, d_letter): (SharedString, Option<SharedString>) = if off {
            (if s.e_name.is_empty() { "Ổ USB".into() } else { s.e_name.clone() }, s.e_letter.clone())
        } else {
            match &s.drive {
                Some((n, l)) => (n.clone(), Some(l.clone())),
                None => ("Chưa cắm ổ USB".into(), None),
            }
        };
        let tb = |b: u64| format!("{:.2}", b as f64 / 1099511627776.).replace('.', ",");
        let meta: SharedString = if off {
            if s.phase == super::tray::Phase::Done { "Đã ngắt khỏi máy · cáp vẫn cắm".into() } else { "Đang kết nối lại…".into() }
        } else if s.drive.is_some() {
            let used = st.total.saturating_sub(st.free);
            let cap = if st.total > 1u64 << 40 { format!("{} / {} TB", tb(used), tb(st.total)) } else { format!("{} / {} GB", gb(used, 2), gb(st.total, 2)) };
            let bus = if st.bus.is_empty() { "USB" } else { &st.bus };
            let fs = if st.fs.is_empty() { "—" } else { &st.fs };
            format!("{bus} · {fs} · {cap}").into()
        } else {
            "Cắm ổ USB (T7 Shield) để S.ynk theo dõi".into()
        };
        let (tone, ptxt): (Tone, SharedString) = match s.phase {
            super::tray::Phase::Done => (Tone::Ok, "Có thể rút cáp".into()),
            super::tray::Phase::Ejecting => (Tone::Warn, "Đang tháo…".into()),
            super::tray::Phase::Reconnecting => (Tone::Warn, "Đang kết nối lại…".into()),
            _ if s.drive.is_none() => (Tone::Idle, "Chưa cắm ổ".into()),
            _ if st.cleaning => (Tone::Warn, "Đang dọn…".into()),
            _ if s.speed > 2. => (Tone::Warn, "Đang ghi".into()),
            _ if s.active > 0 => (Tone::Bad, held_text(st.blockers.len(), st.tools.len()).into()),
            _ if !st.scanned => (Tone::Idle, "Đang kiểm tra…".into()),
            _ => (Tone::Ok, "Sẵn sàng tháo".into()),
        };

        // 09/12 — luật căn chữ trong viên: cao 20, lề ngang = nửa chiều cao (10), chữ Be Vietnam Pro (không mono)
        let lock = |txt: SharedString, lead: Option<AnyElement>| {
            let has_lead = lead.is_some();
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(5.))
                .h(px(20.))
                .pl(px(if has_lead { 2. } else { 10. }))
                .pr(px(10.))
                .border_1()
                .border_color(sk.lock_border)
                .rounded(px(999.))
                .bg(sk.lock_bg)
                .children(lead)
                .child(label(window, txt, 10., false, 14.5, sk.lock_fg))
        };
        // tên ổ gọn 13/600 + chữ ổ nhỏ mờ (Main.svelte .drive-name / .dl)
        let mut name_row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_w_0()
            .h(px(20.))
            .when(!st.color.is_empty(), |d| d.child(div().size(px(8.)).flex_none().rounded(px(4.)).bg(hexc(&st.color))))
            .child(clip(ui_text(13., true, 18.85, sk.name)).flex_shrink(1.).child(d_name))
            .when_some(d_letter.clone(), |d, l| d.child(label(window, format!("{l}:"), 10., false, 14.5, p.t3).flex_none()));
        if has && !q380 {
            // 1.0.8: chip bấm được (web .fchip → Cài đặt mục font; .bkchip → sao lưu ngay, chuột phải → Cài đặt)
            let fq = self.on_quick.clone();
            let chip = |id: &'static str, body: Div, left: &'static str, right: Option<&'static str>| {
                let (fl, fr) = (fq.clone(), fq.clone());
                div()
                    .id(id)
                    .flex_none()
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.85))
                    .child(body)
                    .when_some(fl, move |d, f| d.on_click(move |_, w, cx| f(left, w, cx)))
                    .when_some(fr.zip(right), |d, (f, k)| d.on_mouse_down(MouseButton::Right, move |_, w, cx| f(k, w, cx)))
            };
            if let Some(f) = &st.fonts {
                let t: SharedString = match f {
                    Some(n) => n.to_string().into(),
                    None => "đang nạp".into(),
                };
                name_row = name_row.child(chip("fchip", lock(t, Some(font_key(15.).into_any_element())).when(f.is_none(), |d| d.opacity(0.6)), "fonts", None));
            }
            if let Some(b) = &st.backup {
                let bad = matches!(b.as_ref(), "Sao lưu lỗi" | "Sao lưu thiếu");
                let body = lock(b.clone(), Some(div().pl(px(6.)).child(icon("refresh", 11., if bad { p.bad } else { sk.lock_fg })).into_any_element()))
                    .when(bad, |d| d.border_color(alpha(p.bad, 0.5)));
                name_row = name_row.child(chip("bkchip", body, "backup", Some("backup-set")));
            }
        }
        let top = div()
            .flex()
            .items_center()
            .gap(px(if q380 { 8. } else { 12. }))
            .min_w_0()
            .when(!q500, |d| {
                d.child(
                    div()
                        .flex_none()
                        .size(px(36.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(sk.ic_border)
                        .bg(sk.ic_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(layered("drive", 20., 20., &[("c0", rgb(0x9095a8)), ("c1", if has { rgb(0x5dff7a) } else { rgb(0x5a5f72) })])),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(name_row)
                    .child(clip(ui_text(11., false, 15.95, sk.meta)).child(meta)),
            )
            .when(s.phase == super::tray::Phase::Done, |d| {
                let f = self.on_reconnect.clone();
                d.child(Btn::new("reconnect", if q500 { "" } else { "Kết nối lại" }).pri().when_some(f, |b, f| b.on_click(move |_, w, cx| f(w, cx))))
            })
            // .qa: nền s3 bo tròn, đệm 3, khe 2; nút 28 × 24, icon 15 nét 1,6 (t2 → t1 khi rê); nút quay có chấm đỏ
            .when(!q380, |d| {
                let f = self.on_quick.clone();
                let qb = |id: &'static str, ico: &'static str, rec: bool, what: &'static str| {
                    let f = f.clone();
                    div()
                        .id(id)
                        .relative()
                        .w(px(28.))
                        .h(px(24.))
                        .rounded(px(999.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(p.s1))
                        .tooltip(tip(what))
                        .child(icon(ico, 15., p.t2))
                        .when(rec, |d| d.child(div().absolute().top(px(8.4)).left(px(10.4)).size(px(7.2)).rounded(px(3.6)).bg(rgb(0xff5f57))))
                        .when_some(f, |d, f| {
                            let k: &'static str = match id {
                                "qa-vung" => "vung",
                                "qa-full" => "full",
                                _ => "vid",
                            };
                            d.on_click(move |_, w, cx| f(k, w, cx))
                        })
                };
                d.child(
                    div()
                        .flex()
                        .flex_none()
                        .gap(px(2.))
                        .p(px(3.))
                        .rounded(px(999.))
                        .bg(p.s3)
                        .child(qb("qa-vung", "qa-vung", false, "Chụp vùng"))
                        .child(qb("qa-full", "qa-full", false, "Chụp toàn màn hình"))
                        .child(qb("qa-vid", "qa-rec", true, "Quay màn hình / dừng quay")),
                )
            })
            .child(Pill::new(tone, ptxt).small(q500).when_some(sk.pill, |pl, c| pl.solid(c)));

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
        let fv = self.on_view.clone();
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
                View::Ssd => d.when(!q640, |d| d.child(mono_label(window, lcd_right, 10., false, 14.5, p.t3))),
                View::Cpu => d.child(tchip(window, View::Cpu, s.cpu_t, "nóng nhất ", p.ok, p.t3, None, th)),
                View::Gpu => d.child(tchip(window, View::Gpu, s.gpu_t, "", p.ok, p.t3, None, th)),
                View::Ram => d.child(tchip(window, View::Ram, s.ram_t, "", p.ok, p.t3, None, th)),
                View::Net => d.child(tchip(window, View::Net, s.pch_t, "chipset ", p.ok, p.t3, None, th)),
            })
            .child(WaveSpeed::new("lcd-wave", s.wave).still(true))
            .when(s.view != View::Ssd, |d| {
                d.child(tool_btn("lcd-x").child(icon("close-sm", 11., p.t3)).when_some(fv.clone(), |d, f| d.on_click(move |_, w, cx| f(View::Ssd, w, cx))))
            });
        let lbl_max = q - 2. * sk.lcd_mx - if q500 { 120. } else { 210. };
        let st2 = self.st.clone();
        // app.css:938 `.tile .lcd-wrap{flex:1 1 178px}` đứng sau luật @container (150 / 128) → luôn 178
        let lcd_basis = 178.;
        let _ = q380;
        let lcd = div()
            .relative()
            .flex_grow(1.)
            .flex_shrink(1.)
            .flex_basis(px(lcd_basis))
            .min_h(px(120.))
            .when(sk.lcd_mx > 0., |d| d.mt(px(10.)).mx(px(sk.lcd_mx)))
            .rounded(px(8.))
            .border_1()
            .border_color(if th.id == 'c' { p.line } else { clear() })
            .bg(th.t.lcd_bg)
            .child(
                canvas(
                    |_, _, _| {},
                    move |b, _, window, cx| {
                        let g = lcd::Grid::new(b, 7.2);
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
            .child(div().absolute().left(px(14.)).top(px(9.)).max_w(px(lbl_max.max(0.))).overflow_hidden().child(lcd_left))
            .child(tools);

        // dải media Premiere
        let media = if has && live {
            match &st.media {
                Media::Scanning => Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .w_full()
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(p.line)
                        .bg(p.s2)
                        .child(div().flex_none().size(px(10.)).rounded(px(5.)).border_2().border_color(p.line2))
                        .child(ui_text(11., false, 15.95, p.t2).child("Đang kiểm tra dự án Premiere trên ổ…"))
                        .into_any_element(),
                ),
                Media::Out(np, nf, sz) => {
                    let f = self.on_media.clone();
                    Some(
                        div()
                            .id("mc-strip")
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .w_full()
                            .px(px(10.))
                            .py(px(6.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(rgba(255, 160, 80, 0.35))
                            .bg(rgba(255, 160, 80, 0.08))
                            .cursor_pointer()
                            .child(
                                div()
                                    .flex_none()
                                    .size(px(24.))
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(rgb(0x6b46c1))
                                    .bg(rgb(0x2a1a4a))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(ui_text(11., true, 15.95, rgb(0xc9a2ff)).child("Pr")),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(clip(ui_text(11., true, 15.95, p.t1)).child(format!("{np} dự án dùng {nf} file ngoài ổ")))
                                    .child(clip(ui_text(10., false, 14.5, p.t3)).child(format!("{sz} · về máy kia sẽ báo Media Offline"))),
                            )
                            .child(label(window, "Xem & gom", 11., true, 15.95, rgb(0xffb36b)).flex_none())
                            .when_some(f, |d, f| d.on_click(move |_, w, cx| f(w, cx)))
                            .into_any_element(),
                    )
                }
                Media::Collected(n) => Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .w_full()
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(p.line)
                        .bg(p.s2)
                        .child(div().flex_none().size(px(8.)).rounded(px(4.)).bg(p.ok))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(clip(ui_text(11., true, 15.95, p.t1)).child(format!("Đã gom {n} file vào ổ")))
                                .child(clip(ui_text(10., false, 14.5, p.t3)).child("xem cách mở dự án ở máy kia")),
                        )
                        .into_any_element(),
                ),
                _ => None,
            }
        } else {
            None
        };

        // 4 ô số + nút trượt
        let n = s.h.ssd.len().max(1) as f32;
        let avg = s.h.ssd.iter().sum::<f32>() / n;
        let peak = s.h.ssd.iter().copied().fold(0f32, f32::max);
        let ncol = if q380 { 2. } else { 4. };
        let (sw, ew) = if q640 { ((q - 8. * (ncol - 1.)) / ncol, q) } else { ((q - 32. - 230.) / 4., 230.) };
        let sstat = |k: &str, v: String, unit: &str| {
            div()
                .flex_none()
                .w(px(sw))
                .min_w_0()
                .overflow_hidden()
                .py(px(7.))
                .px(px(10.))
                .rounded(px(8.))
                .bg(sk.st_bg)
                .when(sk.st_inset, |d| {
                    d.shadow(vec![BoxShadow { color: p.line.into(), offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(1.), inset: true }])
                })
                .child(clip(ui_text(10., false, 14.5, sk.st_k)).child(k.to_string()))
                .child(num_unit(window, v, 15., true, sk.st_v, unit.to_string(), 10.5, sk.st_small, 3.).mt(px(1.)))
        };
        let ej: AnyElement = {
            {
                let kind = truot::chosen(cx);
                let fd = self.on_eject_down.clone();
                let has = s.drive.is_some() || off;
                if kind != truot::Kind::Dot {
                    let max = kind.span(ew, 52.);
                    use super::tray::Phase;
                    truot::Skin::new("hero-eject", kind, if has { s.ej_text.clone() } else { "Chưa cắm ổ USB".into() }, ew, 52.)
                        .drag(self.eject_drag)
                        .off(!has)
                        .done(s.phase == Phase::Done)
                        .busy(matches!(s.phase, Phase::Ejecting | Phase::Reconnecting))
                        .blocked(s.active > 0 && live)
                        .when_some(fd.filter(|_| has), |e, f| e.on_down(move |_, w, cx| f(max, w, cx)))
                        .into_any_element()
                } else {
                let max = ew - 2. - 42. - 10.;
                let e = if s.drive.is_some() || off {
                    Eject::new(s.ej_text.clone()).when(th.id != 'a', |e| e.hero()).done(s.phase == super::tray::Phase::Done).blocked(s.active > 0 && live)
                } else {
                    Eject::new("Chưa cắm ổ USB").when(th.id != 'a', |e| e.hero()).off(true)
                };
                e.when_some(sk.eject, |e, (b, l)| e.skin(b, l))
                    .drag(self.eject_drag)
                    .when_some(fd, |e, f| e.on_down(move |_, w, cx| f(max, w, cx)))
                    .into_any_element()
                }
            }
        };
        let foot = div()
            .flex()
            .when(q640, |d| d.flex_wrap())
            .items_center()
            .gap(px(8.)) // ui-standard.css `.hero-foot{gap:var(--gap-row)}` đè app.css `gap:6px 8px`
            .child(sstat("Ghi hiện tại", format!("{:.0}", s.speed), "MB/s"))
            .child(sstat("Trung bình", format!("{avg:.0}"), "MB/s"))
            .child(sstat("Cao nhất", format!("{peak:.0}"), "MB/s"))
            .child(sstat("Đệm toàn máy", format!("{:.0}", s.dirty), "MB"))
            .child(div().flex_none().w(px(ew)).when(q640, |d| d.mt(px(4.))).child(ej));

        let err = (!s.err.is_empty() && !matches!(s.phase, super::tray::Phase::Ejecting | super::tray::Phase::Reconnecting)).then(|| ej_err(s.err.clone(), th));

        // câu trạng thái của việc tháo: bước đang chạy, hoặc vì sao chưa tháo được
        let note: Option<SharedString> = if err.is_some() {
            None
        } else if s.phase == super::tray::Phase::Ejecting {
            s.run_step.clone()
        } else {
            Some(s.note.clone()).filter(|n| !n.is_empty())
        };
        let note = note.map(|n| {
            let a = th.id == 'a';
            div()
                .flex()
                .flex_none()
                .items_start()
                .gap(px(8.))
                .py(px(6.))
                .px(px(10.))
                .rounded(px(8.))
                .bg(if a { rgba(0, 0, 0, 0.85) } else { p.s3 })
                .child(div().flex_none().size(px(7.)).mt(px(5.)).rounded(px(3.5)).bg(if s.phase == super::tray::Phase::Done { p.ok } else { p.warn }))
                .child(ui_text(11., false, 16.5, if a { rgb(0xdddddd) } else { p.t1 }).flex_1().min_w_0().whitespace_normal().child(n))
        });

        div()
            .id("hero")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(10.))
            .rounded(px(18.))
            .border_1()
            .border_color(sk.border)
            .bg(sk.bg)
            .overflow_hidden()
            .child(top)
            .child(lcd)
            .children(media)
            .child(foot)
            .children(err)
            .children(note)
    }

    // ------------------------------------------------------------ app giữ ổ

    fn apps(&self, w: f32, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let th = theme(cx);
        let p = &th.css;
        let st = &self.st;
        let s = &st.t;
        let q = w - 2. - 20.;
        let (q460, q340) = (q <= 460., q <= 340.);
        let live = s.phase == super::tray::Phase::Live;
        let off = matches!(s.phase, super::tray::Phase::Done | super::tray::Phase::Reconnecting);
        let letter = if off { s.e_letter.clone() } else { s.drive.as_ref().map(|d| d.1.clone()) };
        let n_act = st.blockers.iter().filter(|b| !b.resolved).count();

        let mut head = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(10.))
            .gap_y(px(6.))
            .mb(px(8.))
            .child(label(window, format!("Đang giữ ổ {}", letter.map(|l| format!("{l}:")).unwrap_or_default()), 13., true, 18.85, p.t2))
            .when(n_act > 0 && live, |d| d.child(mono_label(window, held_text(n_act, 0), 10., false, 14.5, p.t2)))
            .child(div().flex_1());
        if live && s.drive.is_some() && !q340 {
            let f = self.on_rescan.clone();
            head = head.child(Btn::new("rescan", if st.scanning { "Đang quét…" } else { "Quét lại" }).ghost().when_some(f, |b, f| b.on_click(move |_, w, cx| f(w, cx))));
        }
        if n_act > 0 && live {
            let (f1, f2) = (self.on_close_all_force.clone(), self.on_close_all.clone());
            head = head.child(
                div()
                    .flex()
                    .gap(px(6.))
                    .ml_auto()
                    .when(!q460, |d| {
                        d.child(Btn::new("close-all-force", "Buộc đóng").ghost().fg(p.bad).disabled(st.closing_all).when_some(f1, |b, f| b.on_click(move |_, w, cx| f(w, cx))))
                    })
                    .child(Btn::new("close-all", if st.closing_all { "Đang đóng…" } else { "Đóng tất cả" }).disabled(st.closing_all).when_some(f2, |b, f| b.on_click(move |_, w, cx| f(w, cx)))),
            );
        }

        // dòng tiến trình nền (Main.svelte .tools-row): gộp node / bash / cargo… thành 1 dòng, tự tắt khi trượt
        // 1.0.22: nằm CUỐI danh sách app và cuộn cùng (trước đứng cố định dưới → cửa sổ thấp thì che hết danh sách)
        let mut tools_row = (!st.tools.is_empty() && live).then(|| {
            let f = self.on_kill_tools.clone();
            let names = st.tools.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(", ");
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .mt(px(6.))
                .py(px(7.))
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
        let empty = |child: AnyElement| div().flex().items_center().gap(px(12.)).py(px(16.)).px(px(8.)).child(child);
        let list: AnyElement = if s.phase == super::tray::Phase::Done {
            empty(Pill::new(Tone::Ok, "Ổ đã ngắt — không app nào còn giữ").into_any_element()).into_any_element()
        } else if s.drive.is_none() && live {
            empty(ui_text(11., true, 15.95, p.t3).child("Chưa cắm ổ USB").into_any_element()).into_any_element()
        } else if !st.scanned {
            empty(ui_text(11., true, 15.95, p.t3).child("Đang tìm app giữ ổ…").into_any_element()).into_any_element()
        } else if st.blockers.is_empty() {
            empty(Pill::new(Tone::Ok, "Không còn app nào giữ ổ").into_any_element())
                .when(st.denied > 0, |d| d.child(ui_text(11.5, false, 16.7, p.t3).child(format!("· {} tiến trình hệ thống không xem được", st.denied))))
                .into_any_element()
        } else {
            let ic = if q340 { 28. } else { 34. };
            let gap = if q460 { 10. } else { 12. };
            let mut l = div().id("blk-list").flex().flex_col().gap(px(2.)).flex_1().min_h_0().overflow_y_scroll();
            for (i, b) in st.blockers.iter().enumerate() {
                let fr = self.on_resolve.clone();
                let (ff, fid) = (self.on_focus_app.clone().filter(|_| !b.resolved), b.id.clone());
                let id = b.id.clone();
                let why_c = if b.write > 0.3 { p.warn } else { p.t2 };
                let line1 = div()
                    .flex()
                    .items_end()
                    .min_w_0()
                    .overflow_hidden()
                    .child(label(window, b.name.clone(), 13., true, 18.85, p.t1).flex_none())
                    .when(!q460, |d| d.child(clip(ui_text(11., true, 15.95, why_c)).ml(px(8.)).mb(px(1.)).child(format!("· {}", b.why))));
                let files: SharedString = if !b.msg.is_empty() { b.msg.clone() } else { b.files.replace("  ", " ").into() };
                let row = div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_end()
                    .gap(px(10.))
                    .map(|d| {
                        if b.resolved {
                            d.child(div().min_w(px(92.)).flex().justify_center().child(Pill::new(Tone::Ok, "Đã nhả")))
                        } else {
                            let hard = b.stuck || b.act.contains("hẳn");
                            d.child(
                                Btn::new(("act", i), if b.busy { SharedString::from("Đang đóng…") } else if b.stuck { "Buộc tắt".into() } else { b.act.clone() })
                                    .min_w(92.)
                                    .disabled(b.busy)
                                    .when(hard && !b.busy, |bt| bt.fg(p.bad))
                                    .when_some(fr, |bt, f| bt.on_click(move |_, w, cx| f(id.clone(), w, cx))),
                            )
                        }
                    });
                l = l.child(
                    div()
                        .id(("app", i))
                        .flex()
                        .items_center()
                        .gap(px(gap))
                        .py(px(if q460 { 8. } else { 9. }))
                        .px(px(if q460 { 6. } else { 8. }))
                        .rounded(px(8.))
                        .hover(|s| s.bg(p.s3))
                        .when(b.resolved, |d| d.opacity(0.38))
                        .child(
                            div()
                                .flex_none()
                                .size(px(ic))
                                .rounded(px(6.))
                                .bg(b.bg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(ui_text(if q340 { 11. } else { 13. }, true, 18.85, b.fg).child(b.short.clone())),
                        )
                        .child(
                            div()
                                .id(("app-name", i))
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(line1)
                                .child(clip(mono_text(10., false, 14.5, p.t3)).child(files))
                                .when_some(ff, |d, f| d.cursor_pointer().tooltip(tip("Bấm để mở app này lên trước")).on_click(move |_, w, cx| f(fid.clone(), w, cx))),
                        )
                        .child(row),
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
        div()
            .id("blk")
            .flex_1()
            // còn app giữ ổ thì luôn thấy được ít nhất 2 dòng; thẻ Ổ & sức khoẻ bên dưới co lại và cuộn
            .min_h(px(if st.blockers.is_empty() { 0. } else { 170. }))
            // 1.0.22: có overflow → cao tối thiểu = 0, danh sách app co lại + cuộn bên trong (web .blk.mini .blk-list),
            // không kéo dài cả thân Trang chủ đẩy hàng tiện ích bên trái xuống dưới
            .overflow_hidden()
            .flex()
            .flex_col()
            .p(px(10.))
            .rounded(px(18.))
            .border_1()
            .border_color(card_border(th))
            .bg(p.s2)
            .child(head)
            .when(st.self_on_drive && live, |d| {
                d.child(ej_err("S.ynk đang chạy từ chính ổ này nên tự chặn tháo — chép S.ynk.exe ra ổ C rồi mở lại.".into(), th).mb(px(8.)))
            })
            .child(list)
            .children(tools_row)
            .children(cleaned)
    }

    // ------------------------------------------------------------ 1.0.18: Âm thanh (HomeAudio.svelte)

    fn au_view(&self, window: &mut Window, cx: &mut App) -> Div {
        let p = &theme(cx).css;
        let st = &self.st;
        let fa = self.on_au.clone();
        let n_out = st.au.iter().filter(|a| !a.capture).count();
        let n_in = st.au.len() - n_out;
        let top = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(Seg::new("au-cap", [format!("Loa · tai nghe  {n_out}"), format!("Micro  {n_in}")], st.au_cap as usize).when_some(fa.clone(), |s, f| s.on_pick(move |i, w, cx| f(AuAct::Cap(i == 1), w, cx))))
            .child(div().flex_1())
            .child(if st.au_msg.is_empty() {
                clip(ui_text(10.5, false, 14., p.t3)).child("Bấm tên để dùng làm mặc định · kéo thanh để chỉnh")
            } else {
                clip(ui_text(11., false, 14., p.ok)).child(st.au_msg.clone())
            });
        let mut rows: Vec<&AuRow> = st.au.iter().filter(|a| a.capture == st.au_cap).collect();
        rows.sort_by(|a, b| b.def.cmp(&a.def).then((b.peak > 0.02).cmp(&(a.peak > 0.02))).then(a.name.cmp(&b.name)));
        let mut list = div().id("au-rows").flex_1().min_h_0().flex().flex_col().gap(px(6.)).overflow_y_scroll();
        if rows.is_empty() {
            list = list.child(ui_text(11., false, 15.95, p.t3).py(px(16.)).px(px(8.)).child(if st.au_cap { "Không thấy micro nào trong Windows" } else { "Không thấy loa / tai nghe nào trong Windows" }));
        }
        for (i, a) in rows.into_iter().enumerate() {
            let (dev, ico, kind) = au_split(&a.name, a.capture);
            let live = a.peak > 0.02 && !a.muted;
            let state = if a.muted { " · đã tắt tiếng" } else if live { if a.capture { " · đang thu" } else { " · đang phát" } } else { "" };
            let id = a.id.clone();
            let def = a.def;
            let who = div()
                .id(("au-who", i))
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(10.))
                .when(!def, |d| d.cursor_pointer())
                .child(
                    div()
                        .size(px(32.))
                        .flex_none()
                        .rounded(px(9.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(p.s2)
                        .when(live, |d| d.border_1().border_color(alpha(p.ok, 0.4)))
                        .child(icon(ico, 17., if live { p.ok } else { p.t2 })),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(clip(ui_text(12.5, true, 17., if a.muted { p.t2 } else { p.t1 })).child(dev))
                        .child(clip(ui_text(10., false, 14., p.t3)).child(format!("{kind}{state}"))),
                )
                .when(def, |d| d.child(div().flex_none().px(px(8.)).py(px(2.)).rounded(px(999.)).bg(p.ok).child(ui_text(10., true, 14., rgb(0x111111)).child("Mặc định"))))
                .when(!def, |d| d.child(div().flex_none().px(px(9.)).py(px(2.)).rounded(px(999.)).border_1().border_color(p.line2).child(ui_text(10.5, false, 14., p.t2).child("Dùng"))))
                .when_some(fa.clone().filter(|_| !def), |d, f| {
                    let id = id.clone();
                    d.on_click(move |_, w, cx| f(AuAct::Default(id.clone()), w, cx))
                });
            let muted = a.muted;
            let mbtn = div()
                .id(("au-mute", i))
                .size(px(28.))
                .flex_none()
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(p.s2))
                .child(icon(if muted { "au-mute" } else if a.capture { "au-mic" } else { "au-vol" }, 15., if muted { p.bad } else { p.t2 }))
                .when_some(fa.clone(), |d, f| {
                    let id = id.clone();
                    d.on_click(move |_, w, cx| f(AuAct::Mute(id.clone(), !muted), w, cx))
                });
            let meter = div()
                .h(px(3.))
                .w(px(190.))
                .rounded(px(2.))
                .bg(p.s2)
                .overflow_hidden()
                .child(div().h_full().w(relative(if muted { 0. } else { a.peak.clamp(0., 1.) })).bg(if a.peak > 0.9 { p.bad } else if a.peak > 0.75 { p.warn } else { p.ok }));
            let range = Range::new(SharedString::from(format!("au-vol-{}", a.id)), 0., 100., 1., a.vol.round()).w(190.).bare().when_some(fa.clone(), |r, f| {
                let id = id.clone();
                r.on_change(move |v, w, cx| f(AuAct::Vol(id.clone(), v), w, cx))
            });
            let ctl = div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(mbtn)
                .child(div().flex().flex_col().gap(px(3.)).child(meter).child(range))
                .child(div().w(px(28.)).flex_none().flex().justify_end().child(mono_text(12., true, 17., p.t1).child(if muted { "—".to_string() } else { format!("{}", a.vol.round()) })));
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .pl(px(8.))
                    .pr(px(10.))
                    .py(px(8.))
                    .rounded(px(12.))
                    .bg(p.s3)
                    .border_1()
                    .border_color(if def { alpha(p.ok, 0.35) } else { rgba(0, 0, 0, 0.) })
                    .hover(|s| s.bg(p.s1))
                    .child(who)
                    .child(ctl),
            );
        }
        let _ = window;
        div().flex_1().min_h_0().flex().flex_col().gap(px(8.)).child(top).child(list)
    }

    // ------------------------------------------------------------ thẻ Thiết bị (Main.svelte .hdev2)


    /// 1.0.23 — ô bento Tiện ích (web Main.svelte `id === 'tools'` · .htcard): 5 nút, kéo thả để sắp xếp
    fn tools(&self, cx: &mut App) -> Stateful<Div> {
        let th = theme(cx);
        let p = &th.css;
        let st = &self.st;
        // 1.0.9 (web .htools): Quản lý font (aA) · Dọn dẹp · Hiện phím (công tắc) · Chụp màn · Premiere — chỉ khi thẻ ≥ 330 px
        // 1.0.15: luôn hiện (web Main.svelte .htools), 5 cột đều, kéo thả để sắp xếp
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
                    .flex_1()
                    .min_w_0()
                    .h(px(48.))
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
                    .gap(px(10.))
                    .px(px(12.))
                    .rounded(px(12.))
                    .bg(p.s3)
                    .border_1()
                    .border_color(rgba(0, 0, 0, 0.))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.s1).border_color(p.line2))
                    .child(ic)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .min_w_0()
                            .flex_1()
                            .child(clip(ui_text(12., true, 17.4, p.t1)).child(t))
                            .child(clip(ui_text(10., false, 14.5, p.t3)).child(sub)),
                    )
                    .when_some(f, move |d, f| d.on_click(move |_, w, cx| f(k, w, cx)))
            };
            let hi = |name: &'static str, c: Rgba| div().size(px(28.)).flex_none().rounded(px(8.)).flex().items_center().justify_center().bg(alpha(c, 0.16)).child(icon(name, 16., c)).into_any_element();
            let fonts_sub: SharedString = match st.fam_may {
                Some(n) => format!("{n} họ").into(),
                None => "font máy".into(),
            };
            let on = st.keys_on;
            let fk = self.on_quick.clone();
            let knob = div()
                .id("ht-keys-sw")
                .w(px(34.))
                .h(px(20.))
                .flex_none()
                .relative()
                .rounded(px(999.))
                .bg(if on { alpha(p.ok, 0.22) } else { p.s3 })
                .border_1()
                .border_color(if on { alpha(p.ok, 0.5) } else { p.line2 })
                .cursor_pointer()
                .child(div().absolute().top(px(2.)).left(px(if on { 15. } else { 2. })).size(px(14.)).rounded(px(7.)).bg(if on { p.ok } else { p.t3 }))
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
                .p(px(10.))
                .rounded(px(18.))
                .border_1()
                .border_color(card_border(th))
                .bg(p.s2)
                .overflow_hidden()
                .child(row)
    }

    fn devs(&self, w: f32, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let th = theme(cx);
        let p = &th.css;
        let st = &self.st;
        let fo = self.on_dev_open.clone();
        let head = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .mb(px(8.))
            // 1.0.18: Thiết bị | Âm thanh
            .child({
                let fa = self.on_au.clone();
                let n_out = st.au.iter().filter(|a| !a.capture).count();
                Seg::new("hview", [format!("Thiết bị  {}", st.devices.len()), format!("Âm thanh  {n_out}")], st.hview_au as usize)
                    .when_some(fa, |s, f| s.on_pick(move |i, w, cx| f(AuAct::View(i == 1), w, cx)))
            })
            .child(div().flex_1())
            .when(!st.hview_au, |d| d.child(Btn::new("dev-open", "Mở tab Thiết bị ›").ghost().when_some(fo.clone(), |b, f| b.on_click(move |_, w, cx| f("".into(), w, cx)))))
            .when(st.hview_au, |d| {
                let fa = self.on_au.clone();
                d.child(Btn::new("au-win", "Cài đặt âm thanh Windows ›").ghost().when_some(fa, |b, f| b.on_click(move |_, w, cx| f(AuAct::OpenWin, w, cx))))
            });
        // 1.0.7 — khớp web (app.css .hdev2): lưới auto-fit ≥ 130, khe 10, thẻ canh trái nền s3 (rê → s1), ảnh 96 nền sáng mờ,
        // tên 13/600 + dòng hãng 10 t3, trạng thái mono 11 (pin 18 / chấm đèn), nút nhanh cỡ "big" (DevQuick.svelte)
        // 1.0.21 (web: thẻ NẰM NGANG) — lưới auto-fit minmax(250, 1fr), hàng cao theo nội dung, xếp từ trên
        let iw = (w - 22.).max(120.); // thẻ .hdev2: đệm 10 × 2 + viền 1 × 2
        // từ 3 thiết bị: thẻ gọn, 3 thẻ một hàng để không thẻ nào bị cắt
        let n = st.devices.len();
        let many = n > 2 && iw >= 560.;
        let cols = if many { 3 } else { (((iw + 10.) / 260.).floor() as usize).max(1) };
        let wide_of = |k: usize| ((iw - 10. * (k as f32 - 1.)) / k as f32 - 0.5).floor();
        let mut grid = div().id("dgrid").flex().flex_wrap().items_start().content_start().gap(px(10.)).flex_1().min_h_0().overflow_y_scroll();
        if st.devices.is_empty() {
            grid = grid.child(ui_text(11., false, 15.95, p.t3).py(px(16.)).px(px(8.)).child("Chưa cắm thiết bị S.ynk hỗ trợ — cắm dây / đầu thu rồi chờ vài giây"));
        }
        for (i, d) in st.devices.iter().enumerate() {
            let id = d.id.clone();
            let f = fo.clone();
            let pic = div()
                .id(("dpic", i))
                .size(px(if many { 52. } else { 96. }))
                .flex_none()
                .overflow_hidden()
                .rounded(px(10.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .bg(Rgba { r: 1., g: 1., b: 1., a: 0.03 })
                .when_some(crate::devimg::dev_card(&d.id), |e, im| e.child(img(im).w(relative(0.84)).h(relative(0.84)).object_fit(ObjectFit::Contain)))
                .when(crate::devimg::dev_card(&d.id).is_none(), |e| e.child(icon(if d.id.starts_with("bt:") { "au-bt" } else { "tab-dev" }, 34., p.t3)));
            let name = div()
                .id(("dname", i))
                .flex()
                .flex_col()
                .gap(px(1.))
                .min_w_0()
                .max_w_full()
                .cursor_pointer()
                .child(clip(ui_text(if many { 12. } else { 13. }, true, if many { 16. } else { 18.85 }, p.t1)).child(d.name.clone()))
                .when(!many && !d.brand.is_empty(), |e| e.child(ui_text(10., false, 14.5, p.t3).child(d.brand.clone())));
            let st_col = if d.low { p.warn } else { p.t2 };
            let status = div()
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(18.))
                .when_some(d.battery, |e, (b, c)| e.child(crate::widgets::controls::pin(cx, b, c, 12.)))
                .when_some(d.led, |e, c| {
                    e.child(div().size(px(8.)).rounded(px(4.)).bg(c).shadow(vec![BoxShadow {
                        color: c.into(),
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(3.),
                        spread_radius: px(0.),
                        inset: false,
                    }]))
                })
                .map(|e| match d.gauge {
                    Some((u, t, full, hot)) => {
                        let (h, fs) = if many { (13., 10.) } else { (18., 11.) };
                        e.child(crate::widgets::controls::drive_gauge(window, cx, u, t, full, hot, h, fs))
                    }
                    None => e.child(mono_label(window, d.status.clone(), 11., false, 15.95, st_col)),
                });
            let fa = self.on_dev_act.clone();
            // .seg (big): nền s3 bo tròn đệm 2 khe 1, nút tròn 22 mono 11; đang chọn nền ok chữ đen 500; khoá mờ .3
            let seg = |items: Vec<(bool, SharedString)>, on: Option<usize>, mk: fn(usize) -> DevAct, base: usize| {
                let mut r = div().flex().flex_none().gap(px(1.)).p(px(2.)).rounded(px(999.)).bg(p.s3);
                for (k, (en, _tip)) in items.into_iter().enumerate() {
                    let a = fa.clone();
                    let sel = on == Some(k);
                    r = r.child(
                        div()
                            .id(("dq", base + i * 16 + k))
                            .size(px(22.))
                            .rounded(px(11.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(sel, |e| e.bg(p.ok))
                            .when(!en, |e| e.opacity(0.3))
                            .when(en, |e| e.cursor_pointer())
                            .when(en && !sel, |e| e.hover(|s| s.bg(p.s1)))
                            .child(mono_label(window, (k + 1).to_string(), 11., sel, 15.95, if sel { rgb(0x000000) } else { p.t2 }))
                            .when_some(a.filter(|_| en), |e, a| e.on_click(move |_, w, cx| a(mk(k), w, cx))),
                    );
                }
                r.into_any_element()
            };
            let quick: Option<AnyElement> = match &d.quick {
                DevQuick::Dpi(v, on) if !v.is_empty() => Some(seg(v.iter().map(|x| (true, SharedString::from(format!("{x} DPI")))).collect(), *on, DevAct::Dpi, 0)),
                DevQuick::Switch(ch, on) if !ch.is_empty() => Some(seg(ch.clone(), *on, DevAct::Switch, 1000)),
                DevQuick::Mute(m) => {
                    let m = *m;
                    let (bg, fg) = if m { (alpha(p.bad, 0.22), p.bad) } else { (p.s3, p.t1) };
                    Some(
                        div()
                            .id(("mute", i))
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(4.))
                            .h(px(26.))
                            .pl(px(6.))
                            .pr(px(8.))
                            .rounded(px(999.))
                            .bg(bg)
                            .cursor_pointer()
                            .child(icon(if m { "dq-mic-off" } else { "dq-mic" }, 12., fg))
                            .child(label(window, if m { "Tắt" } else { "Bật" }, 11., false, 15.95, fg))
                            .when_some(fa, |e, a| e.on_click(move |_, w, cx| a(DevAct::Mute(!m), w, cx)))
                            .into_any_element(),
                    )
                }
                DevQuick::Eq { cur, groups, open } => {
                    let open = *open;
                    let a = fa.clone();
                    let (okb, ok) = (alpha(p.ok, 0.45), p.ok);
                    let btn = div()
                        .id(("eqb", i))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(6.))
                        .h(px(28.))
                        .max_w(px(150.))
                        .pl(px(9.))
                        .pr(px(6.))
                        .rounded(px(999.))
                        .bg(if open { p.s1 } else { p.s3 })
                        .border_1()
                        .border_color(if open { okb } else { p.line2 })
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.s1).border_color(okb))
                        .child(icon("dq-eq", 13., ok))
                        .child(clip(ui_text(11., false, 15.95, p.t1)).child(if cur.is_empty() { SharedString::from("EQ") } else { cur.clone() }))
                        .child(icon("dq-caret", 14., p.t3))
                        .when_some(a, |e, a| e.on_click(move |_, w, cx| a(DevAct::EqMenu(!open), w, cx)));
                    let mut wrap = div().relative().flex_none().child(btn);
                    if open {
                        let a_out = fa.clone();
                        let mut m = crate::widgets::menu::menu_box(cx).min_w(px(190.)).max_h(px(420.));
                        for (g, items) in groups {
                            m = m.child(ui_text(10., true, 14.5, p.t3).px(px(9.)).pt(px(6.)).pb(px(2.)).child(g.to_uppercase()));
                            for (k, (n, _why)) in items.iter().enumerate() {
                                let on = n == cur;
                                let a = fa.clone();
                                let n2 = n.clone();
                                m = m.child(
                                    div()
                                        .id(SharedString::from(format!("eqm-{g}-{k}")))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(10.))
                                        .py(px(6.))
                                        .px(px(9.))
                                        .rounded(px(9.))
                                        .cursor_pointer()
                                        .when(on, |e| e.bg(alpha(p.ok, 0.14)))
                                        .hover(|s| s.bg(p.s3))
                                        .child(label(window, n.clone(), 11., on, 15.95, if on { p.t1 } else { p.t2 }))
                                        .when(on, |e| e.child(icon("check", 12., p.ok)))
                                        .when_some(a, |e, a| e.on_click(move |_, w, cx| a(DevAct::EqPick(n2.clone()), w, cx))),
                                );
                            }
                        }
                        wrap = wrap.child(
                            deferred(
                                div()
                                    .id(("eqm", i))
                                    .absolute()
                                    .bottom(px(32.))
                                    .left_0()
                                    .occlude()
                                    .on_mouse_down_out(move |_, w, cx| {
                                        if let Some(a) = &a_out {
                                            a(DevAct::EqMenu(false), w, cx)
                                        }
                                    })
                                    .child(m.id("eqm-list").overflow_y_scroll()),
                            )
                            .with_priority(10),
                        );
                    }
                    Some(wrap.into_any_element())
                }
                DevQuick::Drive(l, b) => Some(b.view(("ddrv", i), *l, 26., window, cx, fa.clone()).into_any_element()),
                _ => None,
            };
            let cw = wide_of(if many && n == 5 && i >= 3 { 2 } else { cols });
            let quick = quick.map(|q| div().id(("dquick", i)).flex_none().on_click(|_, _, cx| cx.stop_propagation()).child(q));
            // 1.0.21: ảnh vuông 96 bên trái · tên / trạng thái / nút nhanh bên phải (web .dcard row + .dinfo)
            grid = grid.child(
                div()
                    .id(("dcard", i))
                    .w(px(cw))
                    .flex_none()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(if many { 10. } else { 12. }))
                    .p(px(if many { 6. } else { 10. }))
                    .rounded(px(14.))
                    .bg(p.s3)
                    .hover(|s| s.bg(p.s1))
                    // bấm chỗ nào trên thẻ cũng mở trang thiết bị (trừ các nút nhanh)
                    .cursor_pointer()
                    .when_some(f, |e, f| e.on_click(move |_, w, cx| f(id.clone(), w, cx)))
                    .child(pic)
                    .child(div().flex_1().min_w_0().flex().flex_col().items_start().gap(px(if many { 3. } else { 6. })).child(name).map(|e| {
                        if many {
                            e.child(div().flex().when(d.gauge.is_some(), |e| e.flex_wrap()).items_center().gap(px(8.)).max_w_full().child(status).children(quick))
                        } else {
                            e.child(status).children(quick)
                        }
                    })),
            );
        }
        div()
            .id("hdev")
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .p(px(10.))
            .rounded(px(18.))
            .border_1()
            .border_color(card_border(th))
            .bg(p.s2)
            .overflow_hidden()
            .child(head)
            .when(!st.hview_au, |d| d.child(grid))
            .when(st.hview_au, |d| d.child(self.au_view(window, cx)))
            .child(
                canvas(
                    |b, _, _| DEV_H.store(f32::from(b.size.height).to_bits(), std::sync::atomic::Ordering::Relaxed),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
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
            .p(px(10.))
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
            .child(num_unit(window, format!("{val:.0}"), 22., sk.v_semibold, sk.v, unit.to_string(), 12., sk.small, 0.).mt(px(2.)).mb(px(6.)))
            .child(div().py(px(3.)).mb(px(6.)).child(bar))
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
                    .mt(px(2.))
                    .mb(px(6.))
                    .min_w_0()
                    .overflow_hidden()
                    .child(num_unit(window, format!("↓ {nd}"), 22., sk.v_semibold, sk.v, "Mb/s", 12., sk.small, 0.).flex_none())
                    // &nbsp; + 1 dấu cách giữa 2 cụm (cỡ 22, đơn cách: 2 × 0,6 em)
                    .child(div().flex_none().w(px(22. * 0.6 * 2.)))
                    .child(num_unit(window, format!("↑ {nu}"), 22., sk.v_semibold, sk.v, "Mb/s", 12., sk.small, 0.).flex_none()),
            )
            .child(div().py(px(3.)).mb(px(6.)).child(bar))
            .child(clip(mono_text(10., false, 14.5, sk.sub)).mt_auto().child(format!("{name} · card mạng không có cảm biến nhiệt")))
    }

    // ------------------------------------------------------------ ổ khác

    fn drives(&self, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let th = theme(cx);
        let p = &th.css;
        let st = &self.st;
        let edit_btn = |serial: SharedString| -> Option<AnyElement> {
            let f = self.on_drive_edit.clone()?;
            Some(
                div()
                    .id(SharedString::from(format!("ed-{serial}")))
                    .flex_none()
                    .cursor_pointer()
                    .text_size(px(9.5))
                    .text_color(p.t2)
                    .hover(|s| s.underline())
                    .child("Đổi")
                    .on_click(move |_, w, cx| f(serial.clone(), w, cx))
                    .into_any_element(),
            )
        };
        let mut list = div().id("other-list").flex_1().flex().flex_col().gap(px(8.)).mt(px(8.)).min_h_0().overflow_y_scroll();
        if let Some(h) = &st.health {
            let col = hexc(&h.color);
            let mut blk = div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .pb(px(8.))
                .border_b_1()
                .border_color(p.line)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .min_w_0()
                        .child(div().size(px(8.)).flex_none().rounded(px(4.)).bg(col))
                        .child(clip(ui_text(11., true, 15.95, p.t1)).flex_1().child(h.name.clone()))
                        .children(edit_btn(h.serial.clone())),
                )
                .child(clip(mono_text(10., false, 14.5, if h.policy_ok { p.ok } else { p.warn })).child(h.policy.clone()))
                .child(clip(mono_text(10., false, 14.5, p.t2)).child(h.smart.clone()))
                .child(clip(mono_text(10., false, 14.5, p.t3)).child(format!("Ghi hôm nay {} · tổng {}", human_bytes(h.today_write), human_bytes(h.total_write))));
            if h.today_read > 0 {
                blk = blk.child(clip(mono_text(10., false, 14.5, p.t3)).child(format!("Đọc hôm nay {} · tổng {}", human_bytes(h.today_read), human_bytes(h.total_read))));
            }
            list = list.child(blk);
        } else {
            list = list.child(ui_text(10., false, 14.5, p.t3).child("Chưa cắm ổ USB để xem sức khoẻ"));
        }
        if !st.others.is_empty() {
            let mut others = div().flex().flex_col().gap(px(8.));
            for o in &st.others {
                let pct = if o.total > 0 { (100. * (o.total - o.free.min(o.total)) as f64 / o.total as f64).round() as i64 } else { 0 };
                let hi = pct >= 90;
                let fr_d = if o.free < 10 * (1u64 << 30) { 1 } else { 0 };
                let fpick = self.on_drive_pick.clone().filter(|_| o.usb);
                let ser = o.serial.clone();
                let name_row = div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .when(!o.color.is_empty(), |d| d.child(div().size(px(7.)).flex_none().rounded(px(4.)).bg(hexc(&o.color))))
                    .child(mono_label(window, format!("{}:", o.letter), 11., false, 15.95, p.t2).flex_none())
                    .child(clip(ui_text(11., false, 15.95, p.t1)).flex_1().child(o.name.clone()))
                    .children(edit_btn(o.serial.clone()))
                    .child(mono_label(window, format!("{pct}%"), 11., false, 15.95, if hi { p.bad } else { p.t2 }).flex_none());
                let row = div()
                    .id(SharedString::from(format!("odrv-{}", o.letter)))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .when(o.usb && fpick.is_some(), |d| d.cursor_pointer().hover(|s| s.opacity(0.85)))
                    .when_some(fpick, move |d, f| d.on_click(move |_, w, cx| f(ser.clone(), w, cx)))
                    .child(name_row)
                    .child(
                        div()
                            .h(px(5.))
                            .rounded(px(9.))
                            .bg(p.dot_off)
                            .overflow_hidden()
                            .child(div().h_full().w(relative(pct as f32 / 100.)).rounded(px(9.)).bg(if hi { p.bad } else { p.t2 })),
                    )
                    .child(mono_text(10., false, 14.5, p.t3).child(if o.usb {
                        let mut s = format!("USB · {}", if o.write >= 0.05 { format!("ghi {:.1} MB/s", o.write) } else if o.busy.unwrap_or(0.) >= 2. { format!("bận {:.0}%", o.busy.unwrap_or(0.)) } else { "trống".into() });
                        s.push_str(&format!(" · {} / {} GB · bấm để chọn", gb(o.free, fr_d), gb(o.total, 0)));
                        s
                    } else {
                        format!("trống {} / {} GB", gb(o.free, fr_d), gb(o.total, 0))
                    }));
                others = others.child(row);
            }
            list = list.child(ui_text(9.5, false, 14., p.t3).child("Ổ KHÁC").mt(px(2.)));
            list = list.child(others);
        }
        div()
            .id("other")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .p(px(10.))
            .rounded(px(18.))
            .border_1()
            .border_color(card_border(th))
            .bg(p.s2)
            .overflow_hidden()
            .child(label(window, "Ổ & sức khoẻ", 13., true, 18.85, p.t2))
            .child(list)
    }
}

/// "2 app + 3 tiến trình nền" (bỏ phần bằng 0).
fn held_text(apps: usize, tools: usize) -> String {
    match (apps, tools) {
        (a, 0) => format!("{a} app giữ ổ"),
        (0, t) => format!("{t} tiến trình nền giữ ổ"),
        (a, t) => format!("{a} app + {t} tiến trình nền"),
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
