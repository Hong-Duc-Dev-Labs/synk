//! Màn Cài đặt của cửa sổ chính (nút bánh răng) — bám 1:1 Settings.svelte (.set2: cột 760, thẻ .cp-set, hàng .r):
//! Chung · Hiện phím / chuột · Màn chấm sáng · Ảnh & video · Font đi theo ổ · Sao lưu nhanh · Giới thiệu (+ cập nhật) · Có gì mới.
//! Lõi: synk-core caidat.rs (tự chạy, thư mục lưu, tự xoá), fonts.rs, backup.rs; cập nhật: capnhat.rs.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::spotlight::widgets as sw;
use synk_core::{backup, caidat as core, fonts};
use synk_ui::icons::{icon, layered, lin};
use synk_ui::theme::{alpha, theme, FONT_MONO};
use synk_ui::widgets::controls::{Btn, Seg, Toggle};
use synk_ui::widgets::wave::WaveSpeed;

use crate::capnhat::{self, Upd};
use crate::hienphim;

mod giaodien;
mod gioithieu;
pub use gioithieu::eco_list;

const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// Trạng thái riêng của màn Cài đặt (tiến độ sao lưu, mở rộng danh sách…).
#[derive(Default)]
pub struct Cd {
    tab: Tab,
    /// nút trượt đang kéo thử (px) và nút vừa kéo thử xong
    try_drag: Option<(synk_ui::widgets::truot::Kind, f32)>,
    try_done: Option<synk_ui::widgets::truot::Kind>,
    /// ô tìm và chủ đề ở trang Khám phá
    ex_q: String,
    ex_topic: usize,
    ex_focus: Option<FocusHandle>,
    /// số tài khoản vừa chép
    copied: Option<usize>,
    bk_busy: bool,
    bk_prog: Option<backup::Prog>,
    bk_err: String,
    bk_cancelled: bool,
    picking: bool,
    fam_all: bool,
    news_all: bool,
    // widget Spotlight: form thêm widget tùy biến
    w_open: bool,
    w_name: String,
    w_cmd: String,
    w_shell: usize,
    w_secs: usize,
    w_field: u8,
    w_focus: Option<FocusHandle>,
    // Spotlight: sửa nhiều dòng (quicklink / snippet / lệnh / thư mục gốc tìm tệp)
    sp_open: bool,
    sp_kind: EdKind,
    sp_raw: String,
    sp_focus: Option<FocusHandle>,
}
impl Global for Cd {}

/// Loại ô sửa nhiều dòng trong thẻ Spotlight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum EdKind {
    #[default]
    Quicklinks,
    Snippets,
    Commands,
    FileRoots,
}

fn ed_field(p: &mut synk_core::spotlight::prefs::UserPrefs, kind: EdKind) -> &mut String {
    match kind {
        EdKind::Quicklinks => &mut p.quicklinks,
        EdKind::Snippets => &mut p.snippets,
        EdKind::Commands => &mut p.commands,
        EdKind::FileRoots => &mut p.file_roots,
    }
}

fn ed_raw(p: &synk_core::spotlight::prefs::UserPrefs, kind: EdKind) -> String {
    match kind {
        EdKind::Quicklinks => p.quicklinks.clone(),
        EdKind::Snippets => p.snippets.clone(),
        EdKind::Commands => p.commands.clone(),
        EdKind::FileRoots => p.file_roots.clone(),
    }
}

/// Nút mở/đóng ô sửa nhiều dòng (chỉ mở một ô tại một thời điểm).
fn editor_toggle_btn(id: &'static str, kind: EdKind, open_kind: Option<(bool, EdKind)>) -> Btn {
    let is_open = matches!(open_kind, Some((true, k)) if k == kind);
    Btn::new(id, if is_open { "Đóng" } else { "Sửa…" }).on_click(move |_, window, cx| {
        let now_open = {
            let c = cd_mut(cx);
            if c.sp_open && c.sp_kind == kind {
                c.sp_open = false;
                false
            } else {
                let p = synk_core::spotlight::prefs::load_prefs();
                c.sp_open = true;
                c.sp_kind = kind;
                c.sp_raw = ed_raw(&p, kind);
                true
            }
        };
        if !now_open {
            crate::chinh::focus_root(window, cx);
        }
        crate::chinh::redraw(cx);
        if now_open && cd(cx).sp_focus.is_some() {
            window.on_next_frame(move |window, cx| {
                if cd(cx).sp_open && cd(cx).sp_kind == kind {
                    if let Some(fh) = cd(cx).sp_focus.clone() {
                        window.focus(&fh, cx);
                    }
                }
            });
        }
    })
}

fn cd(cx: &App) -> &Cd {
    static DEF: std::sync::OnceLock<Cd> = std::sync::OnceLock::new();
    cx.try_global::<Cd>().unwrap_or_else(|| DEF.get_or_init(Cd::default))
}
fn cd_mut(cx: &mut App) -> &mut Cd {
    cx.default_global::<Cd>()
}

/// Sự kiện lõi liên quan (main.rs chuyển sang): tiến độ sao lưu, font đổi.
pub fn on_core(cx: &mut App, e: &synk_core::sink::Event) {
    use synk_core::sink::Event;
    match e {
        Event::Backup(p) => cd_mut(cx).bk_prog = Some(p.clone()),
        Event::Fonts(_) => {}
        _ => return,
    }
    crate::chinh::redraw(cx);
}

/// Sao lưu ngay (nút trong Cài đặt + chip sao lưu trên thẻ ổ ở Trang chủ).
pub fn run_backup(cx: &mut App, letter: String, label: String) {
    if cd(cx).bk_busy {
        return;
    }
    let c = cd_mut(cx);
    c.bk_busy = true;
    c.bk_err.clear();
    c.bk_cancelled = false;
    c.bk_prog = None;
    bg(cx, move || backup::bk_run(letter, Some(label)), |cx, r| {
        let c = cd_mut(cx);
        c.bk_busy = false;
        match r {
            Err(e) if e.contains("huỷ") => c.bk_cancelled = true,
            Err(e) => c.bk_err = e,
            Ok(_) => {}
        }
        BK_CACHE.lock().unwrap().0 = None; // đọc lại "lần cuối"
    });
    crate::chinh::redraw(cx);
}

/// đang sao lưu (nút Sao lưu ngay)
pub fn backing_up(cx: &App) -> bool {
    cd(cx).bk_busy
}

/// bấm chip sao lưu trên thẻ ổ: sao lưu ổ đang theo dõi ngay
pub fn backup_now(cx: &mut App) {
    let Some(d) = crate::model::model(cx).st.drive.clone() else { return };
    run_backup(cx, d.1.to_string(), d.0.to_string());
}

/// (lúc đọc, số thư mục nguồn, lần cuối bị thiếu) — cài đặt đọc từ file, không đọc mỗi khung hình
static BK_CACHE: std::sync::Mutex<(Option<std::time::Instant>, usize, bool)> = std::sync::Mutex::new((None, 0, false));

/// Chữ về sao lưu ở ô tháo ổ: phần trăm khi đang chạy, hoặc lần cuối bị lỗi / thiếu. None = không có gì để báo.
pub fn home_backup(cx: &App) -> Option<SharedString> {
    let (n, lack) = {
        let mut g = BK_CACHE.lock().unwrap();
        if g.0.is_none_or(|t| t.elapsed().as_secs() >= 3) {
            let bs = serde_json::to_value(backup::bk_state()).unwrap_or_default();
            g.1 = bs["sources"].as_array().map(|a| a.len()).unwrap_or(0);
            g.2 = serde_json::from_value::<backup::Last>(bs["last"].clone()).is_ok_and(|l| l.problem().is_some());
            g.0 = Some(std::time::Instant::now());
        }
        (g.1, g.2)
    };
    if n == 0 {
        return None;
    }
    let c = cd(cx);
    if c.bk_busy {
        let pc = match &c.bk_prog {
            Some(p) if p.total_bytes > 0 => ((p.bytes as f64 / p.total_bytes as f64) * 100.).round().min(100.) as u32,
            _ => 0,
        };
        return Some(format!("{pc}%").into());
    }
    if !c.bk_err.is_empty() {
        return Some("Sao lưu lỗi".into());
    }
    if lack {
        return Some("Sao lưu thiếu".into());
    }
    None
}

/// Tiến độ sao lưu cho hộp "Đang sao lưu trước khi tháo".
pub fn backup_line(cx: &App) -> String {
    let tail = "Ổ vẫn đang cắm, đừng rút cáp. Xong là S.ynk tháo ngay.";
    match &cd(cx).bk_prog {
        Some(p) if p.status == "copying" && p.total > 0 => {
            let pc = if p.total_bytes > 0 { (p.bytes as f64 / p.total_bytes as f64 * 100.).min(100.) } else { 0. };
            format!("Đã chép {} / {} file · {pc:.0}%\n{tail}", p.done, p.total)
        }
        Some(p) if p.seen > 0 => format!("Đang so file mới với bản đã lưu · {} file\n{tail}", p.seen),
        _ => format!("Đang so file mới với bản đã lưu…\n{tail}"),
    }
}

/// Chạy việc nặng ở luồng nền rồi cập nhật giao diện.
fn bg<T: Send + 'static>(cx: &mut App, work: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(&mut App, T) + 'static) {
    let t = cx.background_spawn(async move { work() });
    cx.spawn(async move |cx| {
        let r = t.await;
        cx.update(|cx| {
            done(cx, r);
            crate::chinh::redraw(cx);
        });
    })
    .detach();
}

/// Icon nét mảnh theo tên hàng / tiêu đề thẻ (Settings.svelte `<Lin>`).
fn ico_for(k: &str) -> Option<&'static str> {
    Some(match k {
        "Chung" => "gear",
        "Tự chạy cùng Windows" | "Bật lớp phủ" | "Tự nạp font khi cắm ổ" | "Tự sao lưu khi trượt tháo" => "power",
        "Phím tắt chụp / quay" => "command",
        "Dịch chữ trong ảnh sang" => "translate",
        "Hiện phím / chuột" => "keyboard",
        "Màn chấm sáng" => "dots",
        "Ảnh & video" => "image",
        "Thư mục lưu" | "Thư mục font trên ổ" | "Thư mục cài đặt" => "folder",
        "Tự xoá sau 30 ngày" => "trash",
        "Font theo ổ" | "Font đã cài trong Windows" => "font",
        "Sao lưu nhanh" | "Nơi lưu" => "backup",
        "Tự kiểm tra khi mở S.ynk" => "cloud",
        "Nhật ký (log)" => "log",
        "Có gì mới" => "sparkle",
        "Khay & monitor" => "gauge",
        "Quy tắc tiến trình" => "chip",
        k if k.starts_with("Thư mục trên ổ") => "folder",
        _ => return None,
    })
}

fn tag(cx: &App, text: &str, warn: bool) -> Div {
    let p = &theme(cx).css;
    div()
        .px(px(7.))
        .py(px(1.))
        .rounded(px(999.))
        .bg(p.s2)
        .border_1()
        .border_color(if warn { alpha(p.warn, 0.4) } else { p.line })
        .text_size(px(9.5))
        .text_color(if warn { p.warn } else { p.t2 })
        .child(text.to_string())
}

/// Một nhóm trong hộp Cài đặt: tiêu đề + các hàng (vạch ngăn giữa các hàng). Hộp đã có nền nên nhóm không có khung riêng.
fn card(cx: &App, title: &str, rows: Vec<AnyElement>) -> Div {
    card_t(cx, title, None, rows)
}

fn card_t(cx: &App, title: &str, tg: Option<(&str, bool)>, rows: Vec<AnyElement>) -> Div {
    let p = &theme(cx).css;
    let mut list = div().flex().flex_col().mt(px(4.));
    for (i, r) in rows.into_iter().enumerate() {
        list = list.child(div().when(i > 0, |d| d.border_t_1().border_color(p.line)).child(r));
    }
    // nhóm trùng tên trang thì khỏi lặp lại tiêu đề
    let same = tg.is_none() && NAV[cd(cx).tab as usize].2 == title;
    div().flex().flex_col().when(!same, |d| d.child(title_bar(cx, title, tg))).child(list)
}

fn title_bar(cx: &App, title: &str, tg: Option<(&str, bool)>) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .when_some(ico_for(title), |d, i| d.child(lin(i, 15., p.t2)))
        .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(title.to_string()))
        .when_some(tg, |d, (t, w)| d.child(tag(cx, t, w)))
}

/// Dòng mô tả: (chữ, là đường dẫn?) — đường dẫn mono, 1 dòng, màu t2.
type Line = (String, bool);

fn desc_lines(cx: &App, lines: &[Line]) -> Vec<AnyElement> {
    let p = &theme(cx).css;
    lines
        .iter()
        .filter(|(t, _)| !t.is_empty())
        .map(|(t, path)| {
            if *path {
                div().w_full().overflow_hidden().whitespace_nowrap().text_ellipsis().font_family(FONT_MONO).text_size(px(10.)).text_color(p.t2).child(t.clone()).into_any_element()
            } else {
                div().text_size(px(10.)).text_color(p.t3).child(t.clone()).into_any_element()
            }
        })
        .collect()
}

fn rowx(cx: &App, k: &str, tg: Option<&str>, lines: &[Line], ctl: impl IntoElement, top: bool) -> AnyElement {
    let p = &theme(cx).css;
    div()
        .flex()
        .when(!top, |d| d.items_center())
        .gap(px(12.))
        .py(px(10.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .when_some(ico_for(k), |d, i| d.child(lin(i, 13., p.t3)))
                        .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(k.to_string()))
                        .when_some(tg, |d, t| d.child(tag(cx, t, false))),
                )
                .children(desc_lines(cx, lines)),
        )
        .child(div().flex_none().flex().items_center().gap(px(8.)).when(top, |d| d.self_start().mt(px(14.))).child(ctl))
        .into_any_element()
}

/// Hàng `.r`: chữ đậm + mô tả xám bên trái, điều khiển bên phải.
fn row(cx: &App, k: &str, desc: impl Into<SharedString>, ctl: impl IntoElement) -> AnyElement {
    let d: SharedString = desc.into();
    rowx(cx, k, None, &[(d.to_string(), false)], ctl, false)
}

fn lnk(cx: &App, id: &'static str, text: &str, f: impl Fn(&mut App) + 'static) -> impl IntoElement {
    let p = &theme(cx).css;
    div().id(id).cursor_pointer().text_size(px(10.)).text_color(p.t2).hover(|d| d.underline()).child(text.to_string()).on_click(move |_, _, cx| f(cx))
}

/// Hàng trạng thái `.r.fst`: chấm màu + dòng đậm + dòng phụ + nút.
fn status_row(cx: &App, tone: Rgba, head: &str, sub: &str, spin: bool, ctl: impl IntoElement) -> AnyElement {
    let p = &theme(cx).css;
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .py(px(10.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(if spin {
                            div().size(px(10.)).rounded(px(5.)).border_2().border_color(p.line2).flex_none()
                        } else {
                            div().size(px(7.)).rounded(px(4.)).bg(tone).flex_none()
                        })
                        .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(head.to_string())),
                )
                .when(!sub.is_empty(), |d| d.child(div().text_size(px(10.)).text_color(p.t3).child(sub.to_string()))),
        )
        .child(div().flex_none().flex().items_center().gap(px(8.)).child(ctl))
        .into_any_element()
}

pub(crate) fn hp_change(cx: &mut App, f: impl FnOnce(&mut synk_core::inputviz::Config)) {
    hienphim::change(cx, f);
    crate::chinh::redraw(cx);
}

fn open_dir(p: std::path::PathBuf) {
    let _ = std::fs::create_dir_all(&p);
    let _ = std::process::Command::new("explorer.exe").arg(p).spawn();
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn ago(t: u64) -> String {
    let m = now_ms().saturating_sub(t) as f64 / 60e3;
    if m < 1. {
        "vừa xong".into()
    } else if m < 60. {
        format!("{} phút trước", m.round())
    } else if m < 1440. {
        format!("{} giờ trước", (m / 60.).round())
    } else {
        format!("{} ngày trước", (m / 1440.).round())
    }
}

fn fsz(b: u64) -> String {
    let b = b as f64;
    if b <= 0. {
        "0 MB".into()
    } else if b >= 1e9 {
        format!("{:.1} GB", b / 1e9).replace('.', ",")
    } else if b >= 1e6 {
        format!("{} MB", (b / 1e6).round())
    } else {
        format!("{} KB", (b / 1e3).round().max(1.))
    }
}

fn dur(ms: u64) -> String {
    if ms < 60_000 {
        format!("{} giây", (ms as f64 / 1e3).round().max(1.))
    } else {
        format!("{} phút", (ms as f64 / 60e3).round())
    }
}

fn grp(n: usize) -> String {
    // 12345 → 12.345 (vi-VN)
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push('.');
        }
        o.push(c);
    }
    o
}

/// "build" = ngày sửa của exe, đổi sang giờ máy (không kéo thêm crate giờ).
fn built_txt() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let Some(m) = std::env::current_exe().ok().and_then(|p| std::fs::metadata(p).ok()).and_then(|m| m.modified().ok()) else { return String::new() };
    let Ok(m) = m.duration_since(std::time::UNIX_EPOCH) else { return String::new() };
    fn days(y: i64, mo: i64, d: i64) -> i64 {
        let y = if mo <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (mo + if mo > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
        era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
    }
    let t = unsafe { GetLocalTime() };
    let local_now = days(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * 86400 + t.wHour as i64 * 3600 + t.wMinute as i64 * 60 + t.wSecond as i64;
    let utc_now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let off = ((local_now - utc_now) as f64 / 900.).round() as i64 * 900;
    let s = m.as_secs() as i64 + off;
    let (dd, rem) = (s.div_euclid(86400), s.rem_euclid(86400));
    let z = dd + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if mo <= 2 { 1 } else { 0 };
    format!("{d}/{mo}/{y} {:02}:{:02}", rem / 3600, rem % 3600 / 60)
}

/// Mục của Cài đặt (cột trái), thứ tự như mock-ui Settings.svelte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Ui,
    Gen,
    Font,
    Backup,
    Eco,
    Explore,
    Keys,
    About,
    Give,
}
const NAV: [(Tab, &str, &str); 9] = [
    (Tab::Ui, "ui", "Giao diện"),
    (Tab::Gen, "gen", "Chung"),
    (Tab::Font, "font", "Font theo ổ"),
    (Tab::Backup, "backup", "Sao lưu"),
    (Tab::Eco, "eco", "Hệ sinh thái"),
    (Tab::Explore, "explore", "Khám phá"),
    (Tab::Keys, "keys", "Phím tắt"),
    (Tab::About, "about", "Thông tin"),
    (Tab::Give, "give", "Ủng hộ"),
];

/// Các màn cho `--chup-chinh`: tên ảnh, mục Cài đặt (None = Trang chủ), chủ đề thử.
pub fn shots() -> Vec<(String, Option<Tab>, Option<char>)> {
    let mut v: Vec<_> = NAV.iter().map(|n| (format!("cai-dat-{}", n.1), Some(n.0), None)).collect();
    for t in ['e', 'f', 'h'] {
        v.push((format!("mau-{t}-cai-dat"), Some(Tab::Ui), Some(t)));
        v.push((format!("mau-{t}-trang-chu"), None, Some(t)));
    }
    v
}

/// Mở Cài đặt đúng mục.
pub fn open(cx: &mut App, tab: Tab) {
    cd_mut(cx).tab = tab;
    crate::chinh::go_tab(cx, "set");
    crate::chinh::redraw(cx);
}

/// Hộp Cài đặt nổi giữa cửa sổ: cột mục bên trái, nội dung cuộn bên phải. Bấm ra ngoài, ✕ hoặc Esc để đóng.
pub fn popup(cx: &mut App, window: &mut Window) -> impl IntoElement {
    let p = &theme(cx).css;
    let tab = cd(cx).tab;
    let (_, key, title) = NAV[tab as usize];
    let vp = window.viewport_size();
    let (w, h) = ((f32::from(vp.width) - 58.).min(930.), (f32::from(vp.height) - 58.).min(660.));
    let nav_w = if w < 700. { 48. } else { 178. };
    // hộp: viền 2, đệm 20, cột mục, khe 10; thân: lề trái 22, lề phải 32 (có chỗ cho thanh cuộn)
    let inner = w - 22. - nav_w - 10. - 54.;
    let rows: Vec<AnyElement> = match tab {
        Tab::Ui => giaodien::page(cx, inner),
        Tab::Gen => page_gen(cx, window),
        Tab::Font => page_font(cx),
        Tab::Backup => page_backup(cx),
        Tab::Eco => gioithieu::eco(cx),
        Tab::Explore => gioithieu::explore(cx, window),
        Tab::Keys => gioithieu::keys(cx),
        Tab::About => page_about(cx),
        Tab::Give => gioithieu::give(cx),
    };
    let full = nav_w > 100.;
    let nav = div()
        .w(px(nav_w))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(2.))
        .p(px(4.))
        .when(full, |d| d.child(div().mt(px(8.)).mx(px(12.)).mb(px(10.)).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Cài đặt")))
        .children(NAV.iter().map(|&(t, k, n)| {
            let on = t == tab;
            let c = if on { p.t1 } else { p.t2 };
            div()
                .id(SharedString::from(format!("nav-{k}")))
                .flex()
                .items_center()
                .gap(px(10.))
                .h(px(38.))
                .px(px(12.))
                .rounded(px(12.))
                .cursor_pointer()
                .when(on, |d| d.bg(p.s2).font_weight(FontWeight::SEMIBOLD))
                .when(!on, |d| d.hover(|s| s.bg(p.s2)))
                .child(icon(&format!("nav-{k}"), 17., c))
                .map(|d| if full { d.child(div().text_size(px(13.)).text_color(c).child(n)) } else { d.tooltip(synk_ui::widgets::tip(n)) })
                .on_click(move |_, _, cx| {
                    cd_mut(cx).tab = t;
                    crate::chinh::redraw(cx);
                })
        }));
    let top = div()
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .h(px(40.))
        .pl(px(14.))
        .pr(px(14.))
        .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(title))
        .child(
            div()
                .id("set-x")
                .cursor_pointer()
                .size(px(28.))
                .rounded(px(14.))
                .bg(p.s3)
                .flex()
                .items_center()
                .justify_center()
                .hover(|d| d.bg(rgb(0xe5484d)))
                .child(icon("close-sm", 13., p.t2))
                .on_click(|_, _, cx| crate::chinh::show_set(cx, false)),
        );
    let n = rows.len();
    let list = rows.into_iter().enumerate().map(|(i, r)| div().pb(px(18.)).when(i > 0, |d| d.pt(px(16.)).border_t_1().border_color(p.line)).when(i + 1 == n, |d| d.pb(px(4.))).child(r));
    // id theo mục: đổi mục là về đầu trang
    let body = div().id(SharedString::from(format!("set-{key}"))).flex_1().min_h_0().overflow_y_scroll().pl(px(22.)).pr(px(32.)).pb(px(16.)).child(div().flex().flex_col().children(list));
    div()
        .id("set-back")
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .font_family(synk_ui::theme::FONT_UI)
        .text_color(p.t1)
        .bg(rgba(0x00000099))
        .on_click(|_, _, cx| crate::chinh::show_set(cx, false))
        .child(
            div()
                .id("set-box")
                .occlude()
                .w(px(w))
                .h(px(h))
                .flex()
                .gap(px(10.))
                .p(px(10.))
                .rounded(px(28.))
                .bg(p.s1)
                .border_1()
                .border_color(p.line2)
                .shadow_lg()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(nav)
                .child(div().flex_1().min_w_0().h_full().flex().flex_col().rounded(px(18.)).bg(p.s2).overflow_hidden().child(top).child(body)),
        )
}

fn page_gen(cx: &mut App, window: &mut Window) -> Vec<AnyElement> {
    let p = &theme(cx).css;
    let st = core::set_get();
    // ---------------- Chung
    let tr_en = crate::chup::tr_en(cx);
    let home_remind = synk_core::settings::setting("home_remind").map(|v| v == "1").unwrap_or(false);
    let spot_telex = synk_core::spotlight::telex_enabled();
    let chung = card_t(
        cx,
        "Chung",
        None,
        vec![
            row(
                cx,
                "Tự chạy cùng Windows",
                "Mở máy là S.ynk chạy ẩn dưới khay (không mở cửa sổ) — phím chụp và theo dõi ổ sẵn sàng ngay.",
                Toggle::new("set-auto", st.autostart).on_toggle(|on, _, cx| {
                    if let Err(e) = core::set_autostart(on) {
                        crate::sys::log(format!("tu chay loi: {e}"));
                    }
                    crate::chinh::redraw(cx);
                }),
            ),
            row(
                cx,
                "Phím tắt chụp / quay",
                "PrtSc, Win + Shift + S, Win + Shift + R, Win + Shift + C (hút màu), Win + Shift + E (mở màn tháo ổ), Alt + Space (tìm kiếm nhanh Spotlight) — đổi tổ hợp ở tab Chụp.",
                Btn::new("set-keys", "Mở").on_click(|_, _, cx| crate::chinh::go_tab(cx, "cap")),
            ),
            row(
                cx,
                "Tìm kiếm nhanh (Spotlight)",
                format!(
                    "Thanh tìm kiếm nổi: {} — mở app, chạy công cụ S.ynk, tính nhanh hoặc tìm web. Đổi phím ở tab Chụp › Phím tắt & lưu.",
                    crate::sys::hotkey_setting("spot").replace('+', " + ")
                ),
                Btn::new("set-spot", "Mở").on_click(|_, _, cx| crate::spotlight::toggle(cx)),
            ),
            row(
                cx,
                "Gõ Telex trong ô tìm Spotlight",
                "Tắt mặc định để gõ tiếng Anh, đường dẫn, máy tính bình thường (đa số đã dùng Unikey / EVKey). Bật thì chữ gõ trong Spotlight được bỏ dấu kiểu Telex; máy tính, đường dẫn, URL và tìm web vẫn dùng chuỗi phím thô.",
                Toggle::new("set-spot-telex", spot_telex).on_toggle(|on, _, cx| {
                    synk_core::spotlight::set_telex(on);
                    crate::chinh::redraw(cx);
                }),
            ),
            row(
                cx,
                &format!("Nhắc tháo ổ lúc {}", synk_core::settings::remind_at()),
                "Đến giờ mà ổ USB vẫn cắm: mở Trang chủ và hỏi tháo an toàn trước khi về. Đổi giờ ở tab Thiết bị, trang của ổ. App có dữ liệu chưa lưu vẫn hỏi bạn trước khi đóng.",
                Toggle::new("set-home-remind", home_remind).on_toggle(|on, _, cx| {
                    synk_core::settings::set_setting("home_remind", if on { "1" } else { "0" });
                    crate::chinh::redraw(cx);
                }),
            ),
            row(
                cx,
                "Dịch chữ trong ảnh sang",
                "Mặc định cho nút Dịch ở lớp phủ chụp — dùng Google Lens (ảnh gửi lên Google khi bấm Dịch / Copy chữ); vẫn đổi được ở menu ▾ cạnh nút.",
                Seg::new("set-tr", ["Tiếng Việt", "English"], tr_en as usize).on_pick(|i, _, cx| {
                    crate::chup::set_tr_en(cx, i == 1);
                    crate::chinh::redraw(cx);
                }),
            ),
        ],
    );

    // ---------------- Hiện phím / chuột
    let enabled = cx.global::<hienphim::Hp>().st.cfg.enabled;
    let hp = card_t(
        cx,
        "Hiện phím / chuột",
        Some(("mới", false)),
        vec![row(
            cx,
            "Bật lớp phủ",
            "Hiện phím tắt và chuột khi quay màn hình hướng dẫn. Vị trí, kiểu phím, màu, chuột… chỉnh ở tab Hiện phím.",
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(Btn::new("hp-open", "Mở tab").on_click(|_, _, cx| crate::chinh::go_keys(cx)))
                .child(Toggle::new("hp-on", enabled).on_toggle(|on, _, cx| {
                    let tx = cx.global::<crate::HpTx>().0.clone();
                    hienphim::set_enabled(cx, on, &tx);
                    crate::chinh::redraw(cx);
                })),
        )],
    );

    // ---------------- Ảnh & video
    let picking = cd(cx).picking;
    let save_row = rowx(
        cx,
        "Thư mục lưu",
        st.default_dir.then_some("mặc định"),
        &[
            (st.save_dir.clone(), true),
            ("Nên để ở ổ C — lưu vào ổ USB thì lúc đang quay S.ynk giữ ổ, không tháo được. Ảnh cũ vẫn ở thư mục cũ.".into(), false),
        ],
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(Btn::new("sv-open", "Mở").ghost().on_click(|_, _, _| core::set_open("save".into())))
            .child(Btn::new("sv-pick", if picking { "Đang chọn…" } else { "Đổi…" }).disabled(picking).on_click(|_, _, cx| {
                cd_mut(cx).picking = true;
                bg(cx, core::set_pick_dir, |cx, r| {
                    cd_mut(cx).picking = false;
                    if let Err(e) = r {
                        crate::sys::log(format!("doi thu muc luu loi: {e}"));
                    }
                    crate::chup::reload(cx);
                });
            }))
            .when(!st.default_dir, |d| {
                d.child(lnk(cx, "sv-reset", "Về mặc định", |cx| {
                    core::set_reset_dir();
                    crate::chup::reload(cx);
                    crate::chinh::redraw(cx);
                }))
            }),
        false,
    );
    let media = card_t(
        cx,
        "Ảnh & video",
        None,
        vec![
            save_row,
            row(
                cx,
                "Tự xoá sau 30 ngày",
                "Chỉ xoá ảnh / video do S.ynk đặt tên (S.ynk_….png, .mp4), không đụng file khác trong thư mục.",
                Toggle::new("set-prune", st.prune).on_toggle(|on, _, cx| {
                    core::set_prune(on);
                    crate::chinh::redraw(cx);
                }),
            ),
        ],
    );

    // ---------------- Khay & monitor
    let cfg = &cx.global::<crate::khay::CfgG>().0;
    let tmode = cfg.tray_monitor();
    let tmode_i = match tmode.as_str() {
        "cpu" => 1,
        "ram" => 2,
        _ => 0,
    };
    let ttip = cfg.tray_tip();
    let mmon = cfg.mini_mon();
    let khay_card = card_t(
        cx,
        "Khay & monitor",
        None,
        vec![
            row(
                cx,
                "Icon khay hiển thị",
                "Chọn số hiển thị ngay trên icon khay thay vì logo: % CPU hoặc % RAM cập nhật thời gian thực (xanh ≤60 %, vàng ≤85 %, đỏ >85 %).",
                Seg::new("set-tmon", ["Logo", "CPU", "RAM"], tmode_i).on_pick(|i, _, cx| {
                    crate::trayicon::set_mode(cx, ["off", "cpu", "ram"][i.min(2)]);
                    crate::chinh::redraw(cx);
                }),
            ),
            row(
                cx,
                "Tooltip khay",
                "Rê chuột vào icon khay: CPU %, RAM %, tốc độ mạng xuống / lên.",
                Toggle::new("set-ttip", ttip).on_toggle(|on, _, cx| {
                    crate::trayicon::set_tip(cx, on);
                    crate::chinh::redraw(cx);
                }),
            ),
            row(
                cx,
                "Ô monitor nổi",
                "Ô nhỏ luôn nằm trên cùng hiện CPU / RAM / mạng (cập nhật 2 lần/giây). Kéo dải trên để di chuyển — vị trí nhớ trong ui.json; nút × trên ô cũng tắt mục này.",
                Toggle::new("set-mmon", mmon).on_toggle(|on, _, cx| {
                    crate::monitor::set_enabled(cx, on);
                    crate::chinh::redraw(cx);
                }),
            ),
        ],
    );

    // ---------------- Quy tắc tiến trình
    let rules = synk_core::procrules::list_rules();
    let mut rrows: Vec<AnyElement> = Vec::new();
    if rules.is_empty() {
        rrows.push(div().py(px(10.)).text_size(px(10.5)).text_color(p.t3).child("Chưa có quy tắc — mở tab Hệ thống › Tiến trình, bấm Đặt… và bật “Lưu thành quy tắc theo tên exe”.").into_any_element());
    } else {
        for (i, r) in rules.iter().enumerate() {
            let exe = r.exe.clone();
            let desc = format!(
                "Ưu tiên: {}{}",
                synk_core::procrules::prio_label(&r.priority),
                match r.eco {
                    Some(true) => " · EcoQoS bật",
                    Some(false) => " · EcoQoS tắt",
                    None => "",
                }
            );
            rrows.push(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .py(px(7.))
                    .child(lin("chip", 13., p.t3))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().font_family(FONT_MONO).text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(r.exe.clone()))
                            .child(div().text_size(px(10.)).text_color(p.t3).child(desc)),
                    )
                    .child(Btn::new(("rule-x", i), "Xoá").danger().on_click(move |_, _, cx| {
                        synk_core::procrules::remove_rule(&exe);
                        crate::chinh::redraw(cx);
                    }))
                    .into_any_element(),
            );
        }
    }
    rrows.push(div().pt(px(8.)).text_size(px(10.)).text_color(p.t3).child("Quy tắc tự áp dụng khi tiến trình khởi động (theo dõi nền 3 giây/lần, chỉ khi có quy tắc).").into_any_element());
    let rules_card = card_t(cx, "Quy tắc tiến trình", Some((&format!("{} quy tắc", rules.len()), false)), rrows);

    vec![
        chung.into_any_element(),
        spot_card(cx, window).into_any_element(),
        widgets_card(cx, window).into_any_element(),
        hp.into_any_element(),
        media.into_any_element(),
        khay_card.into_any_element(),
        rules_card.into_any_element(),
    ]
}

fn page_font(cx: &mut App) -> Vec<AnyElement> {
    let p = &theme(cx).css;
    let drive = crate::model::model(cx).st.drive.clone();
    let letter = drive.as_ref().map(|d| d.1.to_string());
    // ---------------- Font đi theo ổ
    let fs = fonts::fn_state();
    let fdir = match &letter {
        Some(l) => format!("{l}:\\{}", fs.dir_name_or()),
        None => fonts::dir_name(),
    };
    let nfam = fs.fams.len();
    let (fh, fsub): (String, String) = match fs.status {
        "off" => ("Đang tắt".into(), "Bật để dùng font trong ổ như đã cài.".into()),
        "nodrive" => ("Chưa cắm ổ USB".into(), "Cắm ổ có thư mục font — S.ynk nạp ngay.".into()),
        "nodir" => (format!("Chưa có thư mục {fdir}"), "Bấm Mở để tạo thư mục, rồi chép font .ttf / .otf vào.".into()),
        "empty" => (format!("{fdir} chưa có font"), "Chép font .ttf / .otf / .ttc vào (thư mục con cũng được) rồi bấm Nạp lại.".into()),
        "loading" => ("Đang nạp font…".into(), fdir.clone()),
        "loaded" => (
            format!("Đang dùng {} font · {} họ", fs.count, nfam),
            format!("từ {fdir}{}", if fs.skipped > 0 { format!(" · bỏ qua {} file lỗi", fs.skipped) } else { String::new() }),
        ),
        "unloaded" => ("Đã gỡ font".into(), "Bấm Nạp lại để dùng tiếp.".into()),
        _ => ("Không nạp được font".into(), fs.err.clone()),
    };
    let ftone = match fs.status {
        "loaded" => p.ok,
        "error" => p.bad,
        _ => p.t3,
    };
    let (f_on, f_status, f_has_drive) = (fs.on, fs.status, letter.is_some());
    let (l1, l2, l3) = (letter.clone(), letter.clone(), letter.clone());
    let mut frows: Vec<AnyElement> = vec![
        row(
            cx,
            "Font đã cài trong Windows",
            "Xem toàn bộ họ font trong máy: tìm theo tên, xem đủ kiểu, mở thư mục, chép đường dẫn file.",
            Btn::new("set-fm", "Quản lý font").on_click(|_, _, cx| crate::chinh::go_tab(cx, "fm")),
        ),
        row(
            cx,
            "Tự nạp font khi cắm ổ",
            "Font trong thư mục dưới đây dùng được ngay như đã cài — không cài vào Windows: rút ổ hay khởi động lại máy là hết. Trước khi tháo, S.ynk tự gỡ.",
            Toggle::new("set-font-on", f_on).on_toggle(move |on, _, cx| {
                let dir = fonts::dir_name();
                bg(cx, move || fonts::fn_set(on, dir), |_, _| {});
            }),
        ),
        rowx(
            cx,
            "Thư mục font trên ổ",
            None,
            &[(fdir.clone(), true), ("Tính theo ổ, không theo chữ cái — máy nhà G:, máy công ty E: đều tìm đúng.".into(), false)],
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(Btn::new("fd-open", "Mở").ghost().disabled(!f_has_drive).on_click(move |_, _, _| {
                    if let Some(l) = l1.clone() {
                        let _ = fonts::fn_open(l, fonts::dir_name());
                    }
                }))
                .child(Btn::new("fd-pick", "Đổi…").disabled(!f_has_drive).on_click(move |_, _, cx| {
                    let Some(l) = l2.clone() else { return };
                    bg(
                        cx,
                        move || {
                            let start = std::path::PathBuf::from(format!("{l}:\\"));
                            let picked = std::thread::spawn(move || core::pick_folder(synk_core::sink::owner(), &start, "Chọn thư mục font trên ổ")).join().ok()?.ok()??;
                            let s = picked.display().to_string();
                            let rel = backup::clean_rel(&s);
                            (s.to_ascii_uppercase().starts_with(&format!("{}:", l.to_ascii_uppercase())) && !rel.is_empty()).then(|| fonts::fn_set(true, rel))
                        },
                        |_, _| {},
                    );
                })),
            false,
        ),
        status_row(
            cx,
            ftone,
            &fh,
            &fsub,
            f_status == "loading",
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .when(f_status == "loaded", |d| {
                    d.child(Btn::new("fl-unload", "Gỡ hết").ghost().on_click(|_, _, cx| bg(cx, fonts::fn_unload, |_, _| {})))
                })
                .when(f_on && f_has_drive, |d| {
                    d.child(Btn::new("fl-reload", "Nạp lại").disabled(f_status == "loading").on_click(move |_, _, cx| {
                        if let Some(l) = l3.clone() {
                            let dir = fonts::dir_name();
                            bg(cx, move || fonts::fn_load(l, dir), |_, _| {});
                        }
                    }))
                }),
        ),
    ];
    if nfam > 0 {
        let all = cd(cx).fam_all;
        let shown: Vec<&fonts::Fam> = if all { fs.fams.iter().collect() } else { fs.fams.iter().take(12).collect() };
        let mut grid = div().flex().flex_col().gap(px(6.));
        for chunk in shown.chunks(3) {
            let mut r = div().flex().gap(px(6.));
            for f in chunk {
                r = r.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(8.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .bg(p.s1)
                        .child(div().w(px(34.)).flex_none().flex().justify_center().font_family(SharedString::from(f.name.clone())).text_size(px(20.)).text_color(p.t1).child("Aa"))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(div().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(f.name.clone()))
                                .child(div().text_size(px(10.)).text_color(p.t3).child(format!("{} kiểu", f.styles.len()))),
                        ),
                );
            }
            for _ in chunk.len()..3 {
                r = r.child(div().flex_1());
            }
            grid = grid.child(r);
        }
        frows.push(
            div()
                .my(px(6.))
                .p(px(10.))
                .rounded(px(8.))
                .bg(p.s2)
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(div().text_size(px(10.)).text_color(p.t3).child(format!("{nfam} họ")))
                .child(grid)
                .when(nfam > 12, |d| {
                    d.child(lnk(cx, "fl-more", &if all { "Thu gọn".to_string() } else { format!("Xem cả {nfam} họ") }, |cx| {
                        let c = cd_mut(cx);
                        c.fam_all = !c.fam_all;
                        crate::chinh::redraw(cx);
                    }))
                })
                .into_any_element(),
        );
    }
    frows.push(
        div()
            .my(px(8.))
            .p(px(10.))
            .rounded(px(8.))
            .bg(p.s1)
            .text_size(px(10.))
            .text_color(p.t3)
            .child("Mở Illustrator / Photoshop / Premiere sau khi cắm ổ — Adobe chỉ đọc danh sách font lúc khởi động. App đang mở thì tắt đi mở lại để thấy font mới.")
            .into_any_element(),
    );
    let fonts_card = card_t(cx, "Font theo ổ", None, frows);

    vec![fonts_card.into_any_element()]
}

fn page_backup(cx: &mut App) -> Vec<AnyElement> {
    let p = &theme(cx).css;
    let drive = crate::model::model(cx).st.drive.clone();
    let letter = drive.as_ref().map(|d| d.1.to_string());
    let dname = drive.as_ref().map(|d| d.0.to_string()).unwrap_or_default();
    // ---------------- Sao lưu nhanh
    let bs = serde_json::to_value(backup::bk_state()).unwrap_or_default();
    let b_on = bs["on"].as_bool().unwrap_or(true);
    let b_src: Vec<String> = bs["sources"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let b_dest_cfg = bs["dest"].as_str().unwrap_or("").to_string();
    let b_dest = backup::dest_for(letter.as_deref().and_then(|s| s.chars().next()).unwrap_or('X'), &dname).display().to_string();
    let b_prob = serde_json::from_value::<backup::Last>(bs["last"].clone()).ok().and_then(|l| l.problem());
    let b_last = bs["last"].as_object().map(|o| {
        let g = |k: &str| o.get(k).and_then(|v| v.as_u64()).unwrap_or(0);
        (g("at"), g("copied") as usize, g("bytes"), g("same") as usize, g("failed") as usize, g("ms"))
    });
    let c = cd(cx);
    let (busy, prog, berr, cancelled) = (c.bk_busy, c.bk_prog.clone(), c.bk_err.clone(), c.bk_cancelled);
    let (bh, bsub, btone, bspin): (String, String, Rgba, bool) = if busy {
        match &prog {
            Some(pr) if pr.status == "copying" => {
                let pc = if pr.total_bytes > 0 { ((pr.bytes as f64 / pr.total_bytes as f64) * 100.).round().min(100.) } else { 0. };
                (format!("Đang chép {} / {} file · {pc}%", pr.done, pr.total), format!("{} / {} · {}", fsz(pr.bytes), fsz(pr.total_bytes), pr.cur), p.ok, true)
            }
            Some(pr) => ("Đang so file…".into(), format!("{} file đã xem", grp(pr.seen)), p.ok, true),
            None => ("Đang so file…".into(), String::new(), p.ok, true),
        }
    } else if !berr.is_empty() {
        ("Sao lưu lỗi".into(), berr, p.bad, false)
    } else if cancelled {
        ("Đã dừng".into(), "Phần đã chép vẫn giữ ở nơi lưu — lần sau chép tiếp phần còn lại.".into(), p.t3, false)
    } else if let Some((at, copied, bytes, same, failed, ms)) = b_last {
        (
            match &b_prob {
                Some(w) => format!("Lần cuối {} chưa đủ: {w}", ago(at)),
                None => format!("Lần cuối {}", ago(at)),
            },
            format!("chép {copied} file · {} · {} file không đổi{} · {}", fsz(bytes), grp(same), if failed > 0 { format!(" · {failed} file lỗi") } else { String::new() }, dur(ms)),
            if b_prob.is_some() { p.warn } else { p.ok },
            false,
        )
    } else {
        (
            "Chưa sao lưu lần nào".into(),
            if b_src.is_empty() { "Chọn thư mục ở trên trước.".into() } else { "Bấm Sao lưu ngay, hoặc trượt tháo khi đã bật tự sao lưu.".into() },
            p.t3,
            false,
        )
    };
    let nsrc = b_src.len();
    let prefix = letter.as_ref().map(|l| format!("{l}:\\")).unwrap_or_default();
    // hàng "Thư mục trên ổ": danh sách + nút ✕ từng dòng
    let mut src_col = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(3.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(lin("folder", 13., p.t3))
                .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(format!("Thư mục trên ổ ({nsrc} / {})", backup::MAX_SRC))),
        );
    if b_src.is_empty() {
        src_col = src_col.child(div().text_size(px(10.)).text_color(p.t3).child(format!("Chưa chọn thư mục nào — chọn tối đa {} thư mục quan trọng (dự án, tài liệu…).", backup::MAX_SRC)));
    }
    for (i, s) in b_src.iter().enumerate() {
        let (on2, rest, dd) = (b_on, b_src.clone(), b_dest_cfg.clone());
        src_col = src_col.child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().font_family(FONT_MONO).text_size(px(10.)).text_color(p.t2).child(format!("{prefix}{s}")))
                .child(
                    div()
                        .id(("bk-x", i))
                        .cursor_pointer()
                        .size(px(20.))
                        .flex_none()
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(|d| d.bg(p.s3))
                        .child(icon("close-sm", 11., p.t3))
                        .when(!busy, |d| {
                            d.on_click(move |_, _, cx| {
                                let mut v = rest.clone();
                                v.remove(i);
                                backup::bk_set(on2, v, dd.clone());
                                crate::chinh::redraw(cx);
                            })
                        }),
                ),
        );
    }
    src_col = src_col.child(div().text_size(px(10.)).text_color(p.t3).child("Tính theo ổ, không theo chữ cái."));
    let l4 = letter.clone();
    let can_add = letter.is_some() && nsrc < backup::MAX_SRC && !busy;
    let src_row = div()
        .flex()
        .gap(px(12.))
        .py(px(10.))
        .child(src_col)
        .child(
            div().flex_none().self_start().mt(px(14.)).child(Btn::new("bk-add", "Thêm…").disabled(!can_add).on_click(move |_, _, cx| {
                let Some(l) = l4.clone() else { return };
                bg(cx, move || backup::bk_pick_src(l), |cx, r| {
                    if let Err(e) = r {
                        cd_mut(cx).bk_err = e;
                    }
                });
            })),
        )
        .into_any_element();
    let (l5, n5) = (letter.clone(), dname.clone());
    let (l6, n6) = (letter.clone(), dname.clone());
    let (l7, n7) = (letter.clone(), dname.clone());
    let dest_row = rowx(
        cx,
        "Nơi lưu",
        None,
        &[(b_dest.clone(), true), ("Cùng cây thư mục với ổ, chỉ chép file mới / đã sửa. File bị thay được giữ lại một bản trước trong thư mục _ban-cu; file xoá trên ổ vẫn còn ở đây.".into(), false)],
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(Btn::new("bkd-open", "Mở").ghost().on_click(move |_, _, _| {
                let _ = backup::bk_open(l5.clone(), Some(n5.clone()));
            }))
            .child(Btn::new("bkd-pick", "Đổi…").disabled(busy).on_click(move |_, _, cx| {
                let l = l6.clone();
                bg(cx, move || backup::bk_pick_dest(l), |cx, r| {
                    if let Err(e) = r {
                        cd_mut(cx).bk_err = e;
                    }
                });
                let _ = &n6;
            })),
        false,
    );
    let run_btn: AnyElement = if busy {
        Btn::new("bk-stop", "Dừng").ghost().on_click(|_, _, _| backup::bk_cancel()).into_any_element()
    } else {
        Btn::new("bk-run", "Sao lưu ngay").disabled(letter.is_none() || nsrc == 0).on_click(move |_, _, cx| {
            let Some(l) = l7.clone() else { return };
            run_backup(cx, l, n7.clone());
        })
        .into_any_element()
    };
    let bk_card = card_t(
        cx,
        "Sao lưu nhanh",
        None,
        vec![
            row(
                cx,
                "Tự sao lưu khi trượt tháo",
                "Trước khi tháo, S.ynk chép phần mới / đã sửa sang nơi lưu rồi mới tháo. Đang sao lưu có nút Bỏ qua (tháo luôn) và Huỷ tháo.",
                Toggle::new("set-bk-on", b_on).on_toggle(move |on, _, cx| {
                    let (s, d) = (b_src.clone(), b_dest_cfg.clone());
                    backup::bk_set(on, s, d);
                    crate::chinh::redraw(cx);
                }),
            ),
            src_row,
            dest_row,
            status_row(cx, btone, &bh, &bsub, bspin, run_btn),
        ],
    );

    vec![bk_card.into_any_element()]
}

/// Nút theo từng bước cập nhật; bước chính đứng cuối.
fn upd_buttons(upd: &Upd, skipped: &str) -> Vec<Btn> {
    let check = |off: bool| Btn::new("upd-check", "Kiểm tra").disabled(off).on_click(|_, _, cx| capnhat::check(cx, crate::chinh::redraw));
    match upd {
        Upd::Newer { ver, .. } if ver == skipped => vec![check(false)],
        Upd::Newer { ver, url, asset, sum, .. } => {
            let (v, v2) = (ver.clone(), ver.clone());
            let skip = Btn::new("upd-skip", "Bỏ qua").on_click(move |_, _, cx| {
                synk_core::settings::set_setting(capnhat::SKIP, &v);
                crate::chinh::redraw(cx);
            });
            let go = if capnhat::is_local(url) {
                let u = url.clone();
                Btn::new("upd-go", "Cập nhật").on_click(move |_, _, cx| capnhat::install_now(cx, &u, &v2))
            } else if let (Some(a), Some(s)) = (asset.clone(), sum.clone()) {
                Btn::new("upd-go", "Cập nhật").on_click(move |_, _, cx| capnhat::download(cx, &a, &s, &v2, false, crate::chinh::redraw))
            } else {
                let u = url.clone();
                Btn::new("upd-go", "Mở trang tải").on_click(move |_, _, cx| cx.open_url(&u))
            };
            vec![skip, go.pri()]
        }
        Upd::Loading { .. } => vec![Btn::new("upd-stop", "Huỷ").on_click(|_, _, _| capnhat::cancel())],
        Upd::Ready { ver, pkg } => {
            let (v, k) = (ver.clone(), pkg.clone());
            vec![
                Btn::new("upd-later", "Khi thoát app").on_click(|_, _, cx| capnhat::queue(cx, crate::chinh::redraw)),
                Btn::new("upd-now", "Cài ngay").pri().on_click(move |_, _, cx| capnhat::install_now(cx, &k, &v)),
            ]
        }
        Upd::Queued { .. } => vec![],
        Upd::Checking => vec![check(true)],
        _ => vec![check(false)],
    }
}

fn page_about(cx: &mut App) -> Vec<AnyElement> {
    let p = &theme(cx).css;
    // ---------------- Giới thiệu + cập nhật
    let cfg = &cx.global::<crate::khay::CfgG>().0;
    let auto = cfg.update_auto();
    let upd = capnhat::state(cx);
    let skipped = synk_core::settings::setting(capnhat::SKIP).unwrap_or_default();
    let (head, sub, tone): (String, String, Rgba) = match &upd {
        Upd::Idle => ("Chưa kiểm tra".into(), "Bấm Kiểm tra để hỏi GitHub.".into(), p.t3),
        Upd::Checking => ("Đang kiểm tra…".into(), "Hỏi GitHub".into(), p.t3),
        Upd::Latest { at } => ("Đang là bản mới nhất".into(), format!("Kiểm tra lúc {at}"), p.ok),
        Upd::Newer { ver, .. } if *ver == skipped => (format!("Đã bỏ qua bản {ver}"), "S.ynk sẽ báo khi có bản sau.".into(), p.t3),
        Upd::Newer { ver, .. } => (format!("Có bản {ver}"), "Tải về rồi cài đè, giữ nguyên cài đặt của bạn.".into(), p.warn),
        Upd::Loading { ver, pct } => (format!("Đang tải bản {ver}"), if *pct > 0 { format!("{pct}%") } else { "Đang kết nối…".into() }, p.warn),
        Upd::Ready { ver, .. } => (format!("Bản {ver} đã tải xong"), "Cài ngay, hoặc để S.ynk cài khi bạn thoát app. Cài xong S.ynk tự mở lại.".into(), p.ok),
        Upd::Queued { ver, .. } => (format!("Sẽ cài bản {ver} khi thoát app"), "Bạn cứ làm tiếp.".into(), p.ok),
        Upd::Err(e) => ("Không kiểm tra được".into(), e.clone(), p.bad),
        Upd::Fail(e) => ("Không tải được bản mới".into(), format!("{e}. Bấm Kiểm tra để thử lại."), p.bad),
    };
    let bar = if let Upd::Loading { pct, .. } = &upd { Some(*pct as f32 / 100.) } else { None };
    let acts = upd_buttons(&upd, &skipped);
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()));
    let appdata = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default());
    let ab_head = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .pb(px(10.))
        .child(layered("logo", 36., 36., &[("c0", synk_ui::theme::logo_bg()), ("c1", synk_ui::theme::logo_off()), ("c2", p.ok)]))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("S.ynk"))
                .child(div().text_size(px(10.)).text_color(p.t3).child("Tháo ổ an toàn · theo dõi máy · chụp & quay màn hình · dọn dẹp")),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_end()
                .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.ok).child(format!("Phiên bản {}", capnhat::CUR)))
                .child(div().text_size(px(10.)).text_color(p.t3).child(format!("build {}", built_txt()))),
        );
    let upd_row = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .py(px(10.))
        .child(div().size(px(8.)).rounded(px(4.)).flex_none().bg(tone))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(head))
                .when(!sub.is_empty(), |d| d.child(div().text_size(px(10.)).text_color(p.t3).child(sub)))
                .when_some(bar, |d, f| d.child(div().mt(px(5.)).h(px(4.)).rounded(px(2.)).bg(p.s3).overflow_hidden().child(div().h_full().w(relative(f)).rounded(px(2.)).bg(rgb(0x32c879))))),
        )
        .children(acts)
        .into_any_element();
    let logd = appdata.join("S.ynk-rs");
    let rows_ab: Vec<AnyElement> = vec![
        upd_row,
        row(
            cx,
            "Tự kiểm tra khi mở S.ynk",
            "Khi mở cửa sổ chính, rồi 3 phút một lần khi S.ynk còn chạy. Chỉ hỏi GitHub, không gửi thông tin máy.",
            Toggle::new("upd-auto", auto).on_toggle(|on, _, cx| {
                cx.global_mut::<crate::khay::CfgG>().0.set_update_auto(on);
                crate::chinh::redraw(cx);
            }),
        ),
        rowx(
            cx,
            "Thư mục cài đặt",
            None,
            &[(exe_dir.as_ref().map(|d| d.display().to_string()).unwrap_or_default(), true)],
            Btn::new("open-exe", "Mở").on_click(move |_, _, _| {
                if let Some(d) = exe_dir.clone() {
                    open_dir(d)
                }
            }),
            false,
        ),
        row(cx, "Nhật ký (log)", "khay.log — gửi kèm khi báo lỗi.", Btn::new("open-log", "Mở").on_click(move |_, _, _| open_dir(logd.clone()))),
        row(cx, "Nguồn mở", "Tab Dung lượng theo bố cục và cách chia ô của Gridisk (giấy phép MIT, © 2026 Dring).", Btn::new("open-gridisk", "Xem").on_click(|_, _, cx| cx.open_url("https://github.com/dringz/gridisk"))),
    ];
    let mut list = div().flex().flex_col().border_t_1().border_color(p.line).mt(px(0.));
    for (i, r) in rows_ab.into_iter().enumerate() {
        list = list.child(div().when(i > 0, |d| d.border_t_1().border_color(p.line)).child(r));
    }
    let about = div().flex().flex_col().pt(px(6.)).child(ab_head).child(list);

    let mut v = vec![about.into_any_element(), news(cx).into_any_element()];
    v.extend(gioithieu::team(cx));
    v
}

/// Tên hiển thị cho khoá tuỳ chọn (app / hành động / đường dẫn).
fn pref_entry_label(key: &str, apps: &[synk_core::spotlight::AppEntry]) -> String {
    use synk_core::spotlight::prefs::{entry_key, split_key};
    use synk_core::spotlight::{HitKind, ACTIONS};
    let Some((kind, payload)) = split_key(key) else { return key.to_string() };
    match kind {
        "app" => apps
            .iter()
            .find(|a| entry_key(HitKind::App, &a.path) == key)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| format!("Ứng dụng đã gỡ: {payload}")),
        "action" => ACTIONS
            .iter()
            .find(|a| entry_key(HitKind::Action, a.id) == key)
            .map(|a| a.title.to_string())
            .unwrap_or_else(|| format!("Hành động: {payload}")),
        "path" | "url" => payload.to_string(),
        _ => key.to_string(),
    }
}

/// Một khối danh sách trong thẻ Spotlight (yêu thích / bí danh / mục ẩn) kèm nút bỏ.
fn pref_list_box(
    cx: &App,
    title: String,
    empty: &str,
    entries: Vec<(String, String)>,
    btn: &'static str,
    kind: u8,
) -> AnyElement {
    let p = &theme(cx).css;
    let mut b = div()
        .py(px(8.))
        .flex()
        .flex_col()
        .gap(px(3.))
        .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(title));
    if entries.is_empty() {
        b = b.child(div().text_size(px(10.)).text_color(p.t3).child(empty.to_string()));
    }
    for (label, key) in entries {
        let k2 = key.clone();
        b = b.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .py(px(3.))
                .child(div().flex_1().min_w_0().text_size(px(10.5)).text_color(p.t2).whitespace_nowrap().overflow_hidden().child(label))
                .child(
                    Btn::new(SharedString::from(format!("sp-rm-{kind}-{key}")), btn).ghost().on_click(move |_, _, cx| {
                        let mut prefs = synk_core::spotlight::prefs::load_prefs();
                        match kind {
                            0 => prefs.unpin_key(&k2),
                            1 => prefs.clear_alias_key(&k2),
                            _ => prefs.unhide_key(&k2),
                        }
                        synk_core::spotlight::prefs::save_prefs(&prefs);
                        crate::chinh::redraw(cx);
                    }),
                ),
        );
    }
    b.into_any_element()
}

/// Kết quả phân loại một phím trong ô sửa quicklink (tách thuần để test AltGr/tiếng Việt).
#[derive(Debug, PartialEq, Eq)]
enum QlKeyAction {
    Close,
    Paste,
    Newline,
    Backspace,
    Tab,
    Insert(String),
    Ignore,
}

fn quicklink_key_action(key: &str, key_char: Option<&str>, control: bool, alt: bool, platform: bool) -> QlKeyAction {
    if key == "escape" {
        return QlKeyAction::Close;
    }
    let ctrl = control || platform;
    if ctrl && !alt && key.eq_ignore_ascii_case("v") {
        return QlKeyAction::Paste;
    }
    // AltGr trên Windows tới dưới dạng Ctrl+Alt (không kèm phím platform): phải cho ký tự đi qua
    // để gõ được @ { } [ ] ~ \ (kể cả placeholder {q}) trên các layout dùng AltGr.
    let altgr = control && alt && !platform;
    if !altgr && (ctrl || alt) {
        return QlKeyAction::Ignore;
    }
    match key {
        "enter" => QlKeyAction::Newline,
        "backspace" => QlKeyAction::Backspace,
        "tab" => QlKeyAction::Tab,
        "space" => QlKeyAction::Insert(" ".into()),
        _ => match key_char {
            Some(ch) if !ch.is_empty() && !ch.chars().any(char::is_control) => QlKeyAction::Insert(ch.to_string()),
            _ => QlKeyAction::Ignore,
        },
    }
}

/// Thẻ "Spotlight": công cụ tìm web mặc định, quicklink tự định nghĩa, yêu thích / bí danh / mục đã ẩn.
fn spot_card(cx: &mut App, window: &mut Window) -> Div {
    use synk_core::spotlight::bangs::{parse_quicklinks, SearchEngine};
    use synk_core::spotlight::clip as sclip;
    use synk_core::spotlight::files as sfiles;
    use synk_core::spotlight::prefs::{self as sprefs};
    use synk_core::spotlight::snippets as ssnippets;
    let p = &theme(cx).css;
    let mut prefs = sprefs::load_prefs();
    // dọn mục ẩn trỏ tới app đã gỡ / hành động không còn tồn tại — chỉ dọn app khi danh sách
    // đã gồm đủ nguồn AppsFolder (cache còn hạn hoặc quét nền hoàn tất), tránh xoá oan app Store.
    let (apps, apps_complete) = synk_core::spotlight::apps_snapshot();
    if prefs.prune_hidden(apps.as_slice(), apps_complete) {
        sprefs::save_prefs(&prefs);
    }

    let fh = match cd(cx).sp_focus.clone() {
        Some(h) => h,
        None => {
            let h = cx.focus_handle();
            cd_mut(cx).sp_focus = Some(h.clone());
            h
        }
    };
    let focused = fh.is_focused(window);
    let (sp_open, sp_kind, sp_raw) = {
        let c = cd(cx);
        (c.sp_open, c.sp_kind, c.sp_raw.clone())
    };
    let open_kind = sp_open.then_some((true, sp_kind));

    let eng_labels = ["Google", "Bing", "DuckDuckGo", "Cốc Cốc"];
    let eng_cur = SearchEngine::ALL.iter().position(|e| *e == prefs.engine).unwrap_or(0);
    let n_ql = parse_quicklinks(&prefs.quicklinks).len();
    let n_sn = ssnippets::parse_snippets(&prefs.snippets).len();
    let n_cmd = ssnippets::parse_commands(&prefs.commands).len();
    let clip_count = if prefs.clip_enabled || sclip::store_file().exists() { sclip::snapshot().len() } else { 0 };
    let (files_enabled, files_count, files_scanning, _) = sfiles::status();
    let roots_now = sfiles::effective_roots(&prefs);
    let mut rows: Vec<AnyElement> = Vec::new();
    rows.push(row(
        cx,
        "Công cụ tìm web mặc định",
        "Dùng cho tiền tố ? và kết quả web dự phòng. Gõ g / yt / gh / w / ddg / bing + nội dung để tìm thẳng trên từng site.",
        Seg::new("set-spot-engine", eng_labels, eng_cur).on_pick(|i, _, cx| {
            let mut p = sprefs::load_prefs();
            p.engine = SearchEngine::ALL[i.min(SearchEngine::ALL.len() - 1)];
            sprefs::save_prefs(&p);
            crate::chinh::redraw(cx);
        }),
    ));
    rows.push(row(
        cx,
        "Quicklink tùy chỉnh",
        format!(
            "Mỗi dòng: từkhoá = https://…%s (hoặc {{q}}) cho phần cần tìm. Dòng sai bị bỏ qua, # là chú thích. Hiện có {n_ql} quicklink."
        ),
        editor_toggle_btn("sp-q-edit", EdKind::Quicklinks, open_kind),
    ));
    rows.push(row(
        cx,
        "Đoạn ghi nhanh (snippet)",
        format!(
            "Mỗi dòng: từkhoá = văn bản · hỗ trợ \\n \\t \\\\ và {{date}} (dd/mm/yyyy), {{time}} (HH:MM), {{clip}}, {{arg}}/%s · # chú thích · trùng từ khoá: dòng đầu thắng. Hiện có {n_sn} đoạn. Gõ đúng từ khoá (hoặc từ khoá + đối số) trong Spotlight rồi Enter để dán."
        ),
        editor_toggle_btn("sp-sn-edit", EdKind::Snippets, open_kind),
    ));
    rows.push(row(
        cx,
        "Lệnh tùy chỉnh",
        format!(
            "Mỗi dòng: từkhoá = [cmd:|ps:]lệnh (mặc định cmd.exe /C; ps: dùng PowerShell -NoProfile -Command) · {{arg}}/%s và {{clip}} được trích dẫn an toàn · gõ từ khoá trong Spotlight rồi Enter để chạy ẩn tại thư mục người dùng. Hiện có {n_cmd} lệnh. Chỉ lệnh bạn tự viết mới chạy."
        ),
        editor_toggle_btn("sp-cmd-edit", EdKind::Commands, open_kind),
    ));
    rows.push(row(
        cx,
        "Lịch sử bộ nhớ tạm",
        "Mặc định TẮT. Bật để ghi lại văn bản (≤ 200 KB), danh sách tệp (≤ 20) và ảnh xem trước (≤ 256 px) mỗi khi sao chép, kể cả lúc S.ynk chạy ẩn — lưu cục bộ trong %LOCALAPPDATA%\\S.ynk\\spot-clip.json (ảnh ở spot-clip\\), không ghi log nội dung. Bỏ qua mục bị Windows đánh dấu ẩn khỏi lịch sử. Tắt sẽ dừng theo dõi nhưng vẫn giữ dữ liệu đã lưu tới khi bấm Xoá. Trong Spotlight: gõ `cb ` để chỉ tìm lịch sử.",
        Toggle::new("sp-clip", prefs.clip_enabled).on_toggle(|on, _, cx| {
            let mut p = sprefs::load_prefs();
            p.clip_enabled = on;
            sprefs::save_prefs(&p);
            sclip::configure(on);
            if on {
                sclip::maintain_previews();
            }
            crate::chinh::redraw(cx);
        }),
    ));
    rows.push(row(
        cx,
        "Xoá lịch sử bộ nhớ tạm",
        format!("Đang lưu {clip_count} mục (kể cả đã ghim). Xoá chỉ xoá lịch sử của S.ynk và ảnh xem trước, không đụng bộ nhớ tạm hiện tại của Windows."),
        Btn::new("sp-clip-clear", "Xoá lịch sử").disabled(clip_count == 0).on_click(|_, _, cx| {
            sclip::clear_runtime();
            crate::chinh::redraw(cx);
        }),
    ));
    rows.push(row(
        cx,
        "Tìm tệp theo tên",
        "Bật (mặc định): lập chỉ mục tên tệp/thư mục trong 6 thư mục cá nhân (Desktop, Documents, Downloads, Pictures, Videos, Music) ở luồng nền, không quét cả ổ, không theo junction/symlink; bỏ qua mục ẩn, .git, node_modules, target, AppData… Gõ `f ` trong Spotlight để chỉ tìm tệp. Tắt sẽ xoá cache chỉ mục.",
        Toggle::new("sp-files", prefs.files_enabled).on_toggle(|on, _, cx| {
            let mut p = sprefs::load_prefs();
            p.files_enabled = on;
            sprefs::save_prefs(&p);
            if on {
                sfiles::clear_cache();
                sfiles::rescan();
            } else {
                sfiles::clear_cache();
            }
            crate::chinh::redraw(cx);
        }),
    ));
    let roots_desc = if !files_enabled {
        "Chỉ mục tệp đang tắt. Bật để dùng danh sách thư mục gốc.".to_string()
    } else {
        format!(
            "{} · {} thư mục gốc đang dùng (tối đa 12; mỗi dòng hoặc `;` một thư mục; để trống = 6 thư mục cá nhân). Từ chối gốc ổ và thư mục hệ thống (Windows, Program Files, AppData…).",
            if files_scanning { "Đang quét…".to_string() } else { format!("{files_count} mục đã lập chỉ mục") },
            roots_now.len()
        )
    };
    rows.push(row(
        cx,
        "Thư mục tìm tệp",
        roots_desc,
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(editor_toggle_btn("sp-roots-edit", EdKind::FileRoots, open_kind))
            .child(Btn::new("sp-files-rescan", "Quét lại").ghost().disabled(!files_enabled).on_click(|_, _, cx| {
                sfiles::clear_cache();
                sfiles::rescan();
                crate::chinh::redraw(cx);
            })),
    ));
    rows.push(row(
        cx,
        "Cửa sổ Spotlight gọn",
        "Bật: cửa sổ thấp hơn (680×360 thay vì 680×520), thanh tìm kiếm và dòng kết quả thấp hơn, ẩn hàng widget; mọi tính năng và cuộn danh sách giữ nguyên (áp dụng lần mở Spotlight kế tiếp).",
        Toggle::new("sp-compact", prefs.compact).on_toggle(|on, _, cx| {
            let mut p = sprefs::load_prefs();
            p.compact = on;
            sprefs::save_prefs(&p);
            crate::chinh::redraw(cx);
        }),
    ));

    if sp_open {
        let fh_click = fh.clone();
        let lines_all: Vec<&str> = sp_raw.split('\n').collect();
        let start = lines_all.len().saturating_sub(10);
        let mut lines: Vec<String> = Vec::new();
        if start > 0 {
            lines.push("…".to_string());
        }
        lines.extend(lines_all[start..].iter().map(|l| if l.is_empty() { " ".to_string() } else { l.to_string() }));
        let ed_title = match sp_kind {
            EdKind::Quicklinks => "Quicklink — mỗi dòng: từkhoá = https://…%s (hoặc {q})",
            EdKind::Snippets => "Đoạn ghi nhanh — mỗi dòng: từkhoá = văn bản  (\\n \\t \\\\ · {date} {time} {clip} {arg} / %s)",
            EdKind::Commands => "Lệnh tùy chỉnh — mỗi dòng: từkhoá = [cmd:|ps:]lệnh  ({arg} / %s và {clip} được trích dẫn an toàn)",
            EdKind::FileRoots => "Thư mục gốc tìm tệp — mỗi dòng hoặc ; một thư mục (trống = 6 thư mục cá nhân)",
        };
        let summary = match sp_kind {
            EdKind::Quicklinks => format!("Nhận {} quicklink hợp lệ · dòng sai bị bỏ qua · lưu xong dùng ngay lần mở Spotlight kế tiếp.", parse_quicklinks(&sp_raw).len()),
            EdKind::Snippets => format!(
                "Nhận {} đoạn ghi nhanh hợp lệ · # chú thích · trùng từ khoá: dòng đầu thắng · lưu xong dùng ngay lần mở Spotlight kế tiếp.",
                ssnippets::parse_snippets(&sp_raw).len()
            ),
            EdKind::Commands => format!(
                "Nhận {} lệnh hợp lệ · # chú thích · trùng từ khoá: dòng đầu thắng · lệnh chạy ẩn, không chờ, không ghi log đầu ra.",
                ssnippets::parse_commands(&sp_raw).len()
            ),
            EdKind::FileRoots => format!(
                "Nhận {} thư mục gốc hợp lệ (tối đa 12) · từ chối gốc ổ và thư mục hệ thống · lưu xong xoá cache chỉ mục và quét lại ở nền.",
                sfiles::normalize_root_list(&sp_raw, &sfiles::userprofile(), &sfiles::system_dirs(), false).len()
            ),
        };
        let editor = div()
            .id("sp-q-form")
            .track_focus(&fh)
            .mt(px(8.))
            .p(px(10.))
            .rounded(px(12.))
            .bg(p.s3)
            .border_1()
            .border_color(p.line2)
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().text_size(px(10.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t2).child(ed_title))
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_key_down(move |e, window, cx| {
                cx.stop_propagation();
                let k = &e.keystroke;
                match quicklink_key_action(
                    &k.key,
                    k.key_char.as_deref(),
                    k.modifiers.control,
                    k.modifiers.alt,
                    k.modifiers.platform,
                ) {
                    QlKeyAction::Close => {
                        cd_mut(cx).sp_open = false;
                        crate::chinh::focus_root(window, cx);
                        crate::chinh::redraw(cx);
                    }
                    QlKeyAction::Paste => {
                        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                            let clean: String = text
                                .replace("\r\n", "\n")
                                .replace('\r', "\n")
                                .chars()
                                .map(|c| if c == '\t' { ' ' } else { c })
                                .filter(|c| !c.is_control() || *c == '\n')
                                .collect();
                            cd_mut(cx).sp_raw.push_str(&clean);
                            crate::chinh::redraw(cx);
                        }
                    }
                    QlKeyAction::Newline => {
                        cd_mut(cx).sp_raw.push('\n');
                        crate::chinh::redraw(cx);
                    }
                    QlKeyAction::Backspace => {
                        cd_mut(cx).sp_raw.pop();
                        crate::chinh::redraw(cx);
                    }
                    QlKeyAction::Tab => {
                        cd_mut(cx).sp_raw.push_str("  ");
                        crate::chinh::redraw(cx);
                    }
                    QlKeyAction::Insert(ch) => {
                        cd_mut(cx).sp_raw.push_str(&ch);
                        crate::chinh::redraw(cx);
                    }
                    QlKeyAction::Ignore => {}
                }
            })
            .child(
                div()
                    .id("sp-q-box")
                    .min_h(px(92.))
                    .max_h(px(176.))
                    .overflow_hidden()
                    .p(px(8.))
                    .rounded(px(8.))
                    .bg(p.s1)
                    .border_1()
                    .border_color(if focused { alpha(p.ok, 0.6) } else { p.line })
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .font_family(FONT_MONO)
                    .text_size(px(10.5))
                    .line_height(px(15.))
                    .text_color(p.t1)
                    .cursor_text()
                    .children(lines.into_iter().map(|l| div().whitespace_nowrap().overflow_hidden().child(l)))
                    .child(div().flex().items_center().child(div().w(px(1.)).h(px(13.)).bg(p.ok)))
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        window.focus(&fh_click, cx);
                        crate::chinh::redraw(cx);
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(div().text_size(px(9.5)).text_color(p.t3).child(summary))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(Btn::new("sp-q-cancel", "Huỷ").ghost().on_click(|_, window, cx| {
                                cd_mut(cx).sp_open = false;
                                crate::chinh::focus_root(window, cx);
                                crate::chinh::redraw(cx);
                            }))
                            .child(Btn::new("sp-q-save", "Lưu").pri().on_click(|_, window, cx| {
                                let raw = cd(cx).sp_raw.clone();
                                let kind = cd(cx).sp_kind;
                                let mut p = sprefs::load_prefs();
                                *ed_field(&mut p, kind) = raw;
                                let files_on = p.files_enabled;
                                sprefs::save_prefs(&p);
                                if kind == EdKind::FileRoots {
                                    sfiles::clear_cache();
                                    if files_on {
                                        sfiles::rescan();
                                    }
                                }
                                cd_mut(cx).sp_open = false;
                                crate::chinh::focus_root(window, cx);
                                crate::chinh::redraw(cx);
                            })),
                    ),
            );
        rows.push(editor.into_any_element());
    }

    let app_slice = apps.as_slice();
    let favs: Vec<(String, String)> =
        prefs.favorites.iter().map(|k| (pref_entry_label(k, app_slice), k.clone())).collect();
    rows.push(pref_list_box(cx, format!("Đã ghim ({})", favs.len()), "Chưa ghim mục nào — bấm Ctrl+K trên một kết quả trong Spotlight để ghim.", favs, "Bỏ ghim", 0));

    let aliases: Vec<(String, String)> = prefs
        .aliases
        .iter()
        .map(|(k, a)| (format!("{} → {a}", pref_entry_label(k, app_slice)), k.clone()))
        .collect();
    rows.push(pref_list_box(cx, format!("Bí danh ({})", aliases.len()), "Chưa đặt bí danh — Ctrl+K › Đặt bí danh trong Spotlight.", aliases, "Xoá", 1));

    let hidden: Vec<(String, String)> =
        prefs.hidden.iter().map(|k| (pref_entry_label(k, app_slice), k.clone())).collect();
    rows.push(pref_list_box(cx, format!("Đã ẩn khỏi tìm kiếm ({})", hidden.len()), "Chưa ẩn mục nào.", hidden, "Bỏ ẩn", 2));

    card_t(cx, "Spotlight", Some(("tìm kiếm & yêu thích", false)), rows)
}

/// Thẻ "Widget Spotlight": bật/tắt cả hàng, bật/tắt + sắp xếp từng widget, thêm widget tùy biến (lệnh chạy theo chu kỳ).
fn widgets_card(cx: &mut App, window: &mut Window) -> Div {
    let p = &theme(cx).css;
    let cfg = sw::SpotWidgetsCfg::load();
    let fh = match cd(cx).w_focus.clone() {
        Some(h) => h,
        None => {
            let h = cx.focus_handle();
            cd_mut(cx).w_focus = Some(h.clone());
            h
        }
    };
    let form_focused = fh.is_focused(window);
    let (w_open, w_name, w_cmd, w_shell, w_secs, w_field) = {
        let c = cd(cx);
        (c.w_open, c.w_name.clone(), c.w_cmd.clone(), c.w_shell.min(1), c.w_secs.min(sw::INTERVALS.len() - 1), c.w_field)
    };

    let mut rows: Vec<AnyElement> = vec![row(
        cx,
        "Hiện hàng widget",
        "Hàng thẻ số liệu dưới ô tìm kiếm khi Spotlight chưa gõ gì (CPU, RAM, ổ trống, top tiến trình…). Ẩn khi bạn gõ truy vấn.",
        Toggle::new("sw-bar", cfg.bar).on_toggle(move |on, _, cx| {
            let mut c = sw::SpotWidgetsCfg::load();
            c.bar = on;
            c.save();
            crate::chinh::redraw(cx);
        }),
    )];

    let n = cfg.items.len();
    for (idx, it) in cfg.items.iter().enumerate() {
        let id = it.id.clone();
        let label = it.label();
        let desc = it.desc();
        let is_custom = it.is_custom();
        let mut ctl = div().flex().items_center().gap(px(6.));
        if idx > 0 {
            let id_up = id.clone();
            ctl = ctl.child(Btn::new(SharedString::from(format!("sw-up-{}", it.id)), "↑").ghost().on_click(move |_, _, cx| move_widget(cx, &id_up, -1)));
        }
        if idx + 1 < n {
            let id_dn = id.clone();
            ctl = ctl.child(Btn::new(SharedString::from(format!("sw-dn-{}", it.id)), "↓").ghost().on_click(move |_, _, cx| move_widget(cx, &id_dn, 1)));
        }
        if is_custom {
            let id_del = id.clone();
            ctl = ctl.child(
                Btn::new(SharedString::from(format!("sw-del-{}", it.id)), "Xoá").ghost().fg(p.bad).on_click(move |_, _, cx| {
                    let mut c = sw::SpotWidgetsCfg::load();
                    c.items.retain(|x| x.id != id_del);
                    c.save();
                    crate::chinh::redraw(cx);
                }),
            );
        }
        let id_t = id.clone();
        ctl = ctl.child(Toggle::new(SharedString::from(format!("sw-on-{}", it.id)), it.on).on_toggle(move |on, _, cx| {
            let mut c = sw::SpotWidgetsCfg::load();
            if let Some(x) = c.items.iter_mut().find(|x| x.id == id_t) {
                x.on = on;
            }
            c.save();
            crate::chinh::redraw(cx);
        }));
        rows.push(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .py(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(label))
                        .child(div().text_size(px(10.)).text_color(p.t3).whitespace_nowrap().overflow_hidden().child(desc)),
                )
                .child(ctl.flex_none())
                .into_any_element(),
        );
    }

    // nút mở form thêm widget tùy biến
    let add_ctl = if w_open {
        Btn::new("sw-add-close", "Đóng").ghost().on_click(|_, window, cx| {
            cd_mut(cx).w_open = false;
            crate::chinh::focus_root(window, cx);
            crate::chinh::redraw(cx);
        })
    } else {
        Btn::new("sw-add", "＋ Widget tùy biến").on_click(|_, window, cx| {
            let focus = {
                let c = cd_mut(cx);
                c.w_open = true;
                c.w_name.clear();
                c.w_cmd.clear();
                c.w_shell = 0;
                c.w_secs = 2;
                c.w_field = 0;
                c.w_focus.clone()
            };
            crate::chinh::redraw(cx);
            if let Some(fh) = focus {
                window.focus(&fh, cx);
                // form vừa mở chưa mount track_focus trong khung này → focus lại ngay sau khung kế tiếp
                window.on_next_frame(move |window, cx| {
                    if cd(cx).w_open {
                        if let Some(fh) = cd(cx).w_focus.clone() {
                            window.focus(&fh, cx);
                            crate::chinh::redraw(cx);
                        }
                    }
                });
            }
        })
    };
    rows.push(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .py(px(8.))
            .child(div().flex_1().min_w_0().text_size(px(10.)).text_color(p.t3).child("Tự thêm thẻ từ PowerShell / cmd: chạy nền theo chu kỳ, tối đa 8 giây, hiện dòng đầu kết quả."))
            .child(add_ctl)
            .into_any_element(),
    );

    if w_open {
        let name_focus = form_focused && w_field == 0;
        let cmd_focus = form_focused && w_field == 1;
        let can_save = !w_cmd.trim().is_empty();
        let field_style = |active: bool| {
            div()
                .flex()
                .items_center()
                .h(px(30.))
                .px(px(9.))
                .rounded(px(8.))
                .bg(p.s1)
                .border_1()
                .border_color(if active { alpha(p.ok, 0.6) } else { p.line })
                .cursor_text()
        };
        let input_name = field_style(name_focus)
            .id("sw-f-name")
            .flex_1()
            .min_w(px(120.))
            .gap(px(2.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_size(px(11.))
                    .text_color(if w_name.is_empty() { p.t3 } else { p.t1 })
                    .child(if w_name.is_empty() { "Tên widget (vd. Thời tiết)".to_string() } else { tail_text(&w_name, 28) }),
            )
            .when(name_focus, |d| d.child(div().w(px(1.)).h(px(14.)).bg(p.ok)))
            .on_click(|_, window, cx| {
                cx.stop_propagation();
                let c = cd_mut(cx);
                c.w_field = 0;
                if let Some(fh) = c.w_focus.clone() {
                    window.focus(&fh, cx);
                }
                crate::chinh::redraw(cx);
            });
        let input_cmd = field_style(cmd_focus)
            .id("sw-f-cmd")
            .flex_1()
            .min_w(px(180.))
            .gap(px(2.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .font_family(FONT_MONO)
                    .text_size(px(10.5))
                    .text_color(if w_cmd.is_empty() { p.t3 } else { p.t1 })
                    .child(if w_cmd.is_empty() { r"Lệnh, vd. (Get-Date).ToString('HH:mm')".to_string() } else { tail_text(&w_cmd, 42) }),
            )
            .when(cmd_focus, |d| d.child(div().w(px(1.)).h(px(14.)).bg(p.ok)))
            .on_click(|_, window, cx| {
                cx.stop_propagation();
                let c = cd_mut(cx);
                c.w_field = 1;
                if let Some(fh) = c.w_focus.clone() {
                    window.focus(&fh, cx);
                }
                crate::chinh::redraw(cx);
            });
        let secs_items: Vec<String> = sw::INTERVALS.iter().map(|s| sw::fmt_interval(*s)).collect();
        let form = div()
            .id("sw-form")
            .track_focus(&fh)
            .flex()
            .flex_col()
            .gap(px(8.))
            .mt(px(8.))
            .p(px(10.))
            .rounded(px(12.))
            .bg(p.s3)
            .border_1()
            .border_color(p.line2)
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_key_down(move |e, window, cx| {
                cx.stop_propagation();
                let k = &e.keystroke;
                if k.key == "escape" {
                    cd_mut(cx).w_open = false;
                    crate::chinh::focus_root(window, cx);
                    crate::chinh::redraw(cx);
                    return;
                }
                if k.key == "enter" {
                    save_custom_widget(cx, window);
                    return;
                }
                if k.key == "tab" {
                    let c = cd_mut(cx);
                    c.w_field = if k.modifiers.shift { 1 - c.w_field.min(1) } else { (c.w_field + 1) % 2 };
                    crate::chinh::redraw(cx);
                    return;
                }
                if (k.modifiers.control || k.modifiers.platform) && !k.modifiers.alt && k.key.eq_ignore_ascii_case("v") {
                    let text = cx.read_from_clipboard().and_then(|item| item.text());
                    if let Some(text) = text {
                        let clean: String = text
                            .chars()
                            .map(|c| if matches!(c, '\r' | '\n' | '\t') { ' ' } else { c })
                            .filter(|c| !c.is_control())
                            .collect();
                        let field = cd(cx).w_field;
                        let c = cd_mut(cx);
                        let buf = if field == 0 { &mut c.w_name } else { &mut c.w_cmd };
                        buf.push_str(&clean);
                        crate::chinh::redraw(cx);
                    }
                    return;
                }
                let field = cd(cx).w_field;
                {
                    let c = cd_mut(cx);
                    let buf = if field == 0 { &mut c.w_name } else { &mut c.w_cmd };
                    match k.key.as_str() {
                        "backspace" => {
                            if k.modifiers.control || k.modifiers.platform {
                                buf.clear();
                            } else {
                                buf.pop();
                            }
                        }
                        "space" => buf.push(' '),
                        _ => {
                            let altgr = k.modifiers.control && k.modifiers.alt && !k.modifiers.platform;
                            if !altgr && (k.modifiers.control || k.modifiers.alt || k.modifiers.platform) {
                                return;
                            }
                            if let Some(ch) = &k.key_char {
                                if !ch.is_empty() && !ch.chars().any(char::is_control) {
                                    for cc in ch.chars() {
                                        if field == 0 {
                                            if !synk_core::telex::push(buf, cc) {
                                                buf.push(cc);
                                            }
                                        } else {
                                            buf.push(cc);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                crate::chinh::redraw(cx);
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(input_name)
                    .child(input_cmd),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().text_size(px(10.)).text_color(p.t3).child("Chạy bằng"))
                    .child(
                        Seg::new("sw-shell", ["PowerShell", "cmd"], w_shell).on_pick(|i, _, cx| {
                            cd_mut(cx).w_shell = i.min(1);
                            crate::chinh::redraw(cx);
                        }),
                    )
                    .child(div().text_size(px(10.)).text_color(p.t3).child("Mỗi"))
                    .child(
                        Seg::new("sw-secs", secs_items, w_secs).on_pick(|i, _, cx| {
                            cd_mut(cx).w_secs = i.min(sw::INTERVALS.len() - 1);
                            crate::chinh::redraw(cx);
                        }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(div().text_size(px(9.5)).text_color(p.t3).child("Hiện dòng đầu của stdout · lỗi / quá 8 giây báo gọn trên thẻ."))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(Btn::new("sw-cancel", "Huỷ").ghost().on_click(|_, window, cx| {
                                cd_mut(cx).w_open = false;
                                crate::chinh::focus_root(window, cx);
                                crate::chinh::redraw(cx);
                            }))
                            .child(Btn::new("sw-save", "Thêm").pri().disabled(!can_save).on_click(move |_, window, cx| {
                                save_custom_widget(cx, window);
                            })),
                    ),
            );
        rows.push(form.into_any_element());
    }

    card_t(cx, "Widget Spotlight", None, rows)
}

/// Lưu widget tùy biến từ form (nút Thêm / Enter).
fn save_custom_widget(cx: &mut App, window: &mut Window) -> bool {
    let (name, cmd, shell, secs) = {
        let c = cd(cx);
        (c.w_name.trim().to_string(), c.w_cmd.trim().to_string(), c.w_shell, sw::INTERVALS[c.w_secs.min(sw::INTERVALS.len() - 1)])
    };
    if cmd.is_empty() {
        return false;
    }
    let mut cfg = sw::SpotWidgetsCfg::load();
    let id = format!("custom-{}", now_ms());
    cfg.items.push(sw::WidgetItem {
        id,
        on: true,
        name: if name.is_empty() { "Widget".into() } else { name },
        cmd,
        shell: if shell == 1 { "cmd".into() } else { "powershell".into() },
        secs,
    });
    cfg.save();
    let c = cd_mut(cx);
    c.w_open = false;
    c.w_name.clear();
    c.w_cmd.clear();
    crate::chinh::focus_root(window, cx);
    crate::chinh::redraw(cx);
    true
}

/// Giữ phần cuối chuỗi để caret / lệnh vừa gõ không bị che khi chuỗi dài.
fn tail_text(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        s.to_string()
    } else {
        let skip = n - max + 1;
        format!("…{}", s.chars().skip(skip).collect::<String>())
    }
}

fn move_widget(cx: &mut App, id: &str, delta: isize) {
    let mut cfg = sw::SpotWidgetsCfg::load();
    let Some(i) = cfg.items.iter().position(|x| x.id == id) else { return };
    let j = i as isize + delta;
    if j < 0 || j as usize >= cfg.items.len() {
        return;
    }
    cfg.items.swap(i, j as usize);
    cfg.save();
    crate::chinh::redraw(cx);
}

trait DirName {
    fn dir_name_or(&self) -> String;
}
impl DirName for fonts::State {
    fn dir_name_or(&self) -> String {
        if self.dir.is_empty() {
            fonts::dir_name()
        } else {
            self.dir.clone()
        }
    }
}

fn fmt_date(d: &str) -> String {
    let p: Vec<&str> = d.split('-').collect();
    if p.len() == 3 && p[0].len() == 4 {
        if let (Ok(y), Ok(m), Ok(dd)) = (p[0].parse::<u32>(), p[1].parse::<u32>(), p[2].get(..2).unwrap_or(p[2]).parse::<u32>()) {
            return format!("{dd}/{m}/{y}");
        }
    }
    d.to_string()
}

/// Một phiên bản trong CHANGELOG.md; nhóm không có tên khi bản đó chỉ ghi gạch đầu dòng, không có `### mục`.
struct Rel {
    v: String,
    date: String,
    groups: Vec<(String, Vec<String>)>,
}

/// Đọc CHANGELOG.md: ## [x] — ngày / ### mục / - dòng, dòng thụt lề nối vào dòng trước. Bỏ BOM ở đầu file.
fn parse_changelog(md: &str) -> Vec<Rel> {
    let mut rels: Vec<Rel> = Vec::new();
    for line in md.trim_start_matches('\u{feff}').lines() {
        if let Some(h) = line.strip_prefix("## [") {
            if let Some((v, rest)) = h.split_once(']') {
                rels.push(Rel { v: v.into(), date: rest.trim_start_matches([' ', '—', '-']).trim().into(), groups: vec![] });
            }
            continue;
        }
        let Some(r) = rels.last_mut() else { continue };
        if let Some(g) = line.strip_prefix("### ") {
            let g = match g.trim() {
                "Added" => "Thêm",
                "Changed" => "Thay đổi",
                "Fixed" => "Sửa lỗi",
                "Removed" => "Bỏ",
                "Security" => "Bảo mật",
                "Deprecated" => "Sắp bỏ",
                x => x,
            };
            r.groups.push((g.into(), vec![]));
        } else if let Some(it) = line.strip_prefix("- ") {
            if r.groups.is_empty() {
                r.groups.push((String::new(), vec![]));
            }
            if let Some(g) = r.groups.last_mut() {
                g.1.push(it.trim().into());
            }
        } else if line.starts_with("  ") && !line.trim().is_empty() {
            if let Some(last) = r.groups.last_mut().and_then(|g| g.1.last_mut()) {
                last.push(' ');
                last.push_str(line.trim());
            }
        }
    }
    rels
}

/// "Có gì mới": 2 bản đầu trong CHANGELOG.md, "Xem cả N phiên bản".
fn news(cx: &App) -> Div {
    let p = &theme(cx).css;
    let rels = parse_changelog(CHANGELOG);
    let clean = |s: &str| s.replace("**", "").replace('`', "");
    let all = cd(cx).news_all;
    let in_log = rels.iter().any(|r| r.v == capnhat::CUR);
    let miss = format!("thiếu mục {}", capnhat::CUR);
    let mut d = div()
        .flex()
        .flex_col()
        .child(title_bar(cx, "Có gì mới", (!in_log).then_some((miss.as_str(), true))));
    let n = rels.len();
    for (i, r) in rels.iter().enumerate().take(if all { n } else { 2 }) {
        let cur = r.v == capnhat::CUR;
        let mut b = div()
            .flex()
            .flex_col()
            .py(px(10.))
            .when(i > 0, |d| d.border_t_1().border_color(p.line))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(if cur { p.ok } else { p.t1 }).child(r.v.clone()))
                    .when(cur, |d| d.child(tag(cx, "đang dùng", false)))
                    .child(div().ml_auto().text_size(px(10.)).text_color(p.t3).child(fmt_date(&r.date))),
            );
        for (h, items) in &r.groups {
            let mut g = div()
                .flex()
                .flex_col()
                .mt(px(6.))
                .when(!h.is_empty(), |d| d.child(div().text_size(px(10.)).text_color(p.t3).child(h.clone())));
            for it in items {
                g = g.child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .pl(px(4.))
                        .mt(px(2.))
                        .child(div().text_size(px(10.5)).text_color(p.t2).child("•"))
                        .child(div().flex_1().min_w_0().text_size(px(10.5)).line_height(px(16.)).text_color(p.t2).child(clean(it))),
                );
            }
            b = b.child(g);
        }
        d = d.child(b);
    }
    if n > 2 {
        d = d.child(div().mt(px(6.)).child(lnk(cx, "news-more", &if all { "Thu gọn".to_string() } else { format!("Xem cả {n} phiên bản") }, |cx| {
            let c = cd_mut(cx);
            c.news_all = !c.news_all;
            crate::chinh::redraw(cx);
        })));
    }
    d
}

#[cfg(test)]
mod tests {
    // Không dùng `use super::*` để tránh kéo `gpui_kit::*` (có macro `test` của GPUI) che `#[test]`.
    use super::{parse_changelog, quicklink_key_action, QlKeyAction, CHANGELOG};

    #[test]
    fn changelog_reads_bom_and_ungrouped_items() {
        let r = parse_changelog("\u{feff}## [2.0.0] — 2026-12-20\r\n\r\n- a\r\n  b\r\n\r\n## [1.0.0] — 01/12/2026\r\n### Fixed\r\n- c\r\n");
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].v.as_str(), r[0].date.as_str()), ("2.0.0", "2026-12-20"));
        assert_eq!(r[0].groups, vec![(String::new(), vec!["a b".to_string()])]);
        assert_eq!(r[1].groups, vec![("Sửa lỗi".to_string(), vec!["c".to_string()])]);
    }

    #[test]
    fn changelog_has_content_for_every_release() {
        let r = parse_changelog(CHANGELOG);
        assert!(r.iter().any(|r| r.v == crate::capnhat::CUR), "thiếu mục {}", crate::capnhat::CUR);
        for r in &r {
            assert!(r.groups.iter().any(|g| !g.1.is_empty()), "bản {} không có nội dung", r.v);
        }
    }

    #[test]
    fn quicklink_editor_keeps_altgr_symbols() {
        for (key, ch) in [("q", "@"), ("7", "{"), ("8", "["), ("9", "]"), ("0", "}"), ("ß", "\\"), ("+", "~")] {
            assert_eq!(
                quicklink_key_action(key, Some(ch), true, true, false),
                QlKeyAction::Insert(ch.to_string()),
                "AltGr+{key} phải chèn ký tự"
            );
        }
        // AltGr+V không bị nhận nhầm thành dán clipboard nếu layout sinh ra ký tự.
        assert_eq!(quicklink_key_action("v", Some("…"), true, true, false), QlKeyAction::Insert("…".into()));
        // Ctrl+V thường vẫn dán; Ctrl/Alt đơn hoặc platform không chèn ký tự.
        assert_eq!(quicklink_key_action("v", None, true, false, false), QlKeyAction::Paste);
        assert_eq!(quicklink_key_action("a", Some("a"), true, false, false), QlKeyAction::Ignore);
        assert_eq!(quicklink_key_action("a", Some("a"), false, true, false), QlKeyAction::Ignore);
        assert_eq!(quicklink_key_action("2", Some("@"), true, true, true), QlKeyAction::Ignore);
        // Phím thường và chữ tiếng Việt.
        assert_eq!(quicklink_key_action("space", Some(" "), false, false, false), QlKeyAction::Insert(" ".into()));
        assert_eq!(quicklink_key_action("enter", None, false, false, false), QlKeyAction::Newline);
        assert_eq!(quicklink_key_action("backspace", None, false, false, false), QlKeyAction::Backspace);
        assert_eq!(quicklink_key_action("tab", None, false, false, false), QlKeyAction::Tab);
        assert_eq!(quicklink_key_action("a", Some("á"), false, false, false), QlKeyAction::Insert("á".into()));
        assert_eq!(quicklink_key_action("escape", None, false, false, false), QlKeyAction::Close);
        assert_eq!(quicklink_key_action("x", Some("\u{0007}"), false, false, false), QlKeyAction::Ignore);
    }
}
