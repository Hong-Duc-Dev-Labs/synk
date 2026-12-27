//! Tab Dọn dẹp của cửa sổ chính — bản Rust của Clean.svelte (v3, 09/12): bản đồ ổ + vòng trống + thẻ rác + Tăng tốc + App khởi động.
//! Lõi: synk-core cleanup.rs + startup.rs — gọi ở luồng nền, xong thì cập nhật Global rồi vẽ lại.
//! Chưa có (so web): sọc chéo chạy trên mục đang chọn, số đếm lên mượt, cột "Ảnh hưởng khởi động"
//! (lõi chưa đọc được — bản thật của web cũng bỏ trống). 1.0.26: đã có ô "Tìm app…" cho danh sách khởi động.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::{Duration, Instant};
use synk_core::cleanup::{self, Cat, CleanResult, Disk};
use synk_core::startup::{self, Su, TopApp};
use synk_ui::icons::{icon, lin};
use synk_ui::theme::{alpha, theme, FONT_MONO};
use synk_ui::widgets::controls::{Btn, Toggle};
use synk_ui::widgets::dialog::{self, Dialog};

#[derive(Clone)]
enum Dlg {
    Clean,
    Boost,
    Recycle { cat: String, path: String, bytes: u64 },
    Close { name: String, pids: Vec<u32>, count: usize },
    Off(Vec<(String, String, bool)>),
}

#[derive(Default)]
struct Dd {
    disk: Option<Disk>,
    cats: Vec<Cat>,
    /// số thẻ đã "rơi" vào (quét hiện dần như web)
    shown: usize,
    done: Vec<String>,
    scanning: bool,
    scanned: bool,
    cleaning: bool,
    scan_at: Option<Instant>,
    scan_name: String,
    open: Option<String>,
    hov: Option<String>,
    res: Option<CleanResult>,
    msg: String,
    msg_gen: u32,
    dlg: Option<Dlg>,
    su: Vec<Su>,
    su_loaded: bool,
    top: Vec<TopApp>,
    sent: Vec<String>,
    boosting: bool,
    boosted: bool,
    b_step: u8,
    b_before: u64,
    loaded: bool,
    /// 1.0.9: ổ C chia theo loại (cleanup::usage) — rỗng = đang tính
    usage: Vec<(&'static str, u64)>,
    /// 1.0.26: ô tìm app khởi động (tên / nhà phát hành)
    q: String,
    su_focus: Option<FocusHandle>,
}
impl Global for Dd {}

/// 1.0.9 — tên + màu từng loại trên thanh ổ C (web Clean.svelte USE_META)
pub fn use_meta(k: &str) -> (&'static str, Rgba) {
    match k {
        "sys" => ("Hệ thống", rgb(0x8b7cf6)),
        "app" => ("Ứng dụng", rgb(0xff9f43)),
        "game" => ("Game", rgb(0xf5d042)),
        "media" => ("Ảnh & video", rgb(0xff5d73)),
        "docs" => ("Tài liệu & tải về", rgb(0x3ecf8e)),
        "data" => ("Dữ liệu app", rgb(0x4aa8ff)),
        _ => ("Khác", rgb(0x8a8f9c)),
    }
}

const GB: f64 = 1_073_741_824.0;
fn gb(b: u64) -> String {
    gbf(b as f64)
}
fn gbf(b: f64) -> String {
    if b >= GB {
        format!("{:.*} GB", if b >= 100. * GB { 0 } else { 1 }, b / GB).replace('.', ",")
    } else {
        format!("{:.0} MB", b / 1_048_576.0)
    }
}
fn sec_str(s: f32) -> String {
    format!("{s:.1}").replace('.', ",")
}

struct Meta {
    c: Rgba,
    /// 0 nên dọn · 1 cân nhắc · 2 chỉ liệt kê
    g: u8,
    ic: &'static str,
    n: &'static str,
}
const IDS: [&str; 10] = ["adobe", "temp", "wintemp", "wu", "do", "logs", "recycle", "browser", "large", "dups"];
fn meta(id: &str) -> Meta {
    let (c, g, ic, n) = match id {
        "adobe" => (0xd984f7, 0, "palette", "Cache Adobe"),
        "temp" => (0x64d5f0, 0, "clock", "File tạm của bạn"),
        "wintemp" => (0x5d9cff, 0, "gear", "File tạm Windows"),
        "wu" => (0x7c8cff, 0, "repeat", "Cache Windows Update"),
        "do" => (0x9aa7c7, 0, "cloud", "Delivery Optimization"),
        "logs" => (0xf5b544, 0, "log", "Báo lỗi + file dump + ảnh thu nhỏ"),
        "recycle" => (0xff8fb8, 1, "trash", "Thùng rác ổ C:"),
        "browser" => (0x7ee2a0, 1, "ring", "Cache trình duyệt"),
        "large" => (0xffb38a, 2, "stack", "File lớn (> 1 GB)"),
        "dups" => (0xc6ccff, 2, "layers", "File trùng nội dung"),
        _ => (0x9aa7c7, 0, "folder", ""),
    };
    Meta { c: rgb(c), g, ic, n }
}
const GROUPS: [(u8, &str, &str); 3] =
    [(0, "Nên dọn", "an toàn · app tự tạo lại khi cần"), (1, "Cân nhắc", "xoá hẳn hoặc cần đóng app trước"), (2, "Chỉ liệt kê", "S.ynk không tự xoá — bạn xem từng file")];

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    Rgba { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: 1. }
}
fn ink() -> Rgba {
    rgb(0x111111)
}
fn grow(mut d: Div, g: f32) -> Div {
    d.style().flex_grow = Some(g);
    d.style().flex_shrink = Some(1.);
    d.style().flex_basis = Some(px(0.).into());
    d
}

fn redraw(cx: &mut App) {
    crate::chinh::redraw(cx);
}

/// thông báo nổi (toast): tự tắt sau ~3,2 s
fn say(cx: &mut App, m: impl Into<String>, ms: u64) {
    let d = cx.global_mut::<Dd>();
    d.msg = m.into();
    d.msg_gen += 1;
    let g = d.msg_gen;
    redraw(cx);
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(ms)).await;
        cx.update(|cx| {
            let d = cx.global_mut::<Dd>();
            if d.msg_gen == g {
                d.msg.clear();
                redraw(cx);
            }
        });
    })
    .detach();
}

/// tạo sẵn trạng thái rỗng lúc khởi động (tránh panic khi vẽ trước khi ensure chạy)
pub fn init(cx: &mut App) {
    let focus = cx.focus_handle();
    let d = cx.default_global::<Dd>();
    if d.su_focus.is_none() {
        d.su_focus = Some(focus);
    }
}

/// Mở tab lần đầu: đọc ổ + danh sách app khởi động.
pub fn ensure(cx: &mut App) {
    let d = cx.default_global::<Dd>();
    if d.loaded {
        return;
    }
    d.loaded = true;
    let t = cx.background_spawn(async { (cleanup::cl_disk(), startup::su_list()) });
    cx.spawn(async move |cx| {
        let (disk, su) = t.await;
        cx.update(|cx| {
            let d = cx.global_mut::<Dd>();
            d.disk = Some(disk);
            d.su = su;
            d.su_loaded = true;
            redraw(cx);
        });
    })
    .detach();
    // 1.0.9: chia ổ C theo loại — đi cả cây thư mục, chạy nền riêng. 1.0.15: hiện ngay số lần trước, tính lại ở nền
    {
        let c = cleanup::usage_cached();
        if !c.is_empty() && cx.global::<Dd>().usage.is_empty() {
            cx.global_mut::<Dd>().usage = c;
        }
    }
    let u = cx.background_spawn(async { cleanup::usage() });
    cx.spawn(async move |cx| {
        let v = u.await;
        cx.update(|cx| {
            cx.global_mut::<Dd>().usage = v;
            redraw(cx);
        });
    })
    .detach();
}

fn reload_disk(cx: &mut App) {
    let t = cx.background_spawn(async { cleanup::cl_disk() });
    cx.spawn(async move |cx| {
        let disk = t.await;
        cx.update(|cx| {
            cx.global_mut::<Dd>().disk = Some(disk);
            redraw(cx);
        });
    })
    .detach();
}

fn scan(cx: &mut App) {
    let d = cx.global_mut::<Dd>();
    if d.scanning || d.cleaning {
        return;
    }
    d.scanning = true;
    d.scanned = false;
    d.cats.clear();
    d.shown = 0;
    d.done.clear();
    d.res = None;
    d.open = None;
    d.scan_at = Some(Instant::now());
    d.scan_name = meta(IDS[0]).n.into();
    redraw(cx);
    let t = cx.background_spawn(async { cleanup::cl_scan() });
    // đồng hồ + tên loại đang quét: vẽ lại mỗi 0,7 s cho tới khi quét xong
    cx.spawn(async move |cx| {
        let mut k = 1usize;
        loop {
            cx.background_executor().timer(Duration::from_millis(700)).await;
            let go = cx.update(|cx| {
                let d = cx.global_mut::<Dd>();
                if !d.scanning || d.scanned || !d.cats.is_empty() {
                    return false;
                }
                d.scan_name = meta(IDS[k % IDS.len()]).n.into();
                k += 1;
                redraw(cx);
                true
            });
            if !go {
                break;
            }
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        let cats = t.await;
        let n = cats.len();
        cx.update(|cx| {
            let d = cx.global_mut::<Dd>();
            d.cats = cats;
            d.shown = 0;
            redraw(cx);
        });
        // từng loại rác "rơi" vào bản đồ + thẻ lần lượt
        for i in 0..n {
            cx.background_executor().timer(Duration::from_millis(90)).await;
            cx.update(|cx| {
                let d = cx.global_mut::<Dd>();
                d.shown = i + 1;
                d.scan_name = meta(&d.cats[i].id).n.into();
                redraw(cx);
            });
        }
        cx.update(|cx| {
            let d = cx.global_mut::<Dd>();
            d.scanning = false;
            d.scanned = true;
            d.scan_name.clear();
            redraw(cx);
        });
    })
    .detach();
}

pub fn scan_pub(cx: &mut App) {
    scan(cx)
}

fn vis(d: &Dd) -> &[Cat] {
    &d.cats[..d.shown.min(d.cats.len())]
}
fn is_on(d: &Dd, c: &Cat) -> bool {
    c.on && !c.list && c.blocked.is_empty() && c.bytes > 0 && !d.done.contains(&c.id)
}
fn selected(d: &Dd) -> Vec<&Cat> {
    vis(d).iter().filter(|c| is_on(d, c)).collect()
}

fn toggle_cat(cx: &mut App, id: &str) {
    let d = cx.global_mut::<Dd>();
    let done = d.done.contains(&id.to_string());
    if let Some(c) = d.cats.iter_mut().find(|c| c.id == id) {
        if c.list {
            d.open = if d.open.as_deref() == Some(id) { None } else { Some(id.to_string()) };
        } else if c.blocked.is_empty() && !done && c.bytes > 0 {
            c.on = !c.on;
        }
    }
    redraw(cx);
}

fn pick_group(cx: &mut App, g: u8, on: bool) {
    let d = cx.global_mut::<Dd>();
    let done = d.done.clone();
    for c in d.cats.iter_mut() {
        if meta(&c.id).g == g && !c.list && c.blocked.is_empty() && !done.contains(&c.id) && c.bytes > 0 {
            c.on = on;
        }
    }
    redraw(cx);
}

fn hover(cx: &mut App, id: &str, on: bool) {
    let d = cx.global_mut::<Dd>();
    let now = if on { Some(id.to_string()) } else if d.hov.as_deref() == Some(id) { None } else { d.hov.clone() };
    if now != d.hov {
        d.hov = now;
        redraw(cx);
    }
}

fn clean(cx: &mut App) {
    let d = cx.global_mut::<Dd>();
    let ids: Vec<String> = selected(d).iter().map(|c| c.id.clone()).collect();
    d.dlg = None;
    if ids.is_empty() || d.cleaning {
        return;
    }
    d.cleaning = true;
    redraw(cx);
    let t = cx.background_spawn(async move { cleanup::cl_clean(ids) });
    cx.spawn(async move |cx| {
        let r = t.await;
        let disk = cx.background_spawn(async { cleanup::cl_disk() }).await;
        cx.update(|cx| {
            let mut m = format!("Đã dọn {} · {} file{}", gb(r.freed), r.files, if r.skipped > 0 { format!(" · bỏ qua {} file đang mở", r.skipped) } else { String::new() });
            if !r.notes.is_empty() {
                m.push_str(&format!(" · {}", r.notes.join(" · ")));
            }
            let d = cx.global_mut::<Dd>();
            d.done.extend(r.done.iter().cloned());
            d.res = Some(r);
            d.disk = Some(disk);
            d.cleaning = false;
            say(cx, m, 8000);
        });
    })
    .detach();
}

fn recycle(cx: &mut App, cat: String, path: String) {
    let t = cx.background_spawn({
        let p = path.clone();
        async move { cleanup::cl_recycle(p) }
    });
    cx.spawn(async move |cx| {
        let r = t.await;
        cx.update(|cx| {
            let d = cx.global_mut::<Dd>();
            let m = match r {
                Ok(()) => {
                    if let Some(c) = d.cats.iter_mut().find(|c| c.id == cat) {
                        if let Some(i) = c.items.iter().position(|x| x.path == path) {
                            let it = c.items.remove(i);
                            c.bytes = c.bytes.saturating_sub(it.bytes);
                            c.files = c.items.len() as u64;
                        }
                    }
                    "Đã chuyển vào Thùng rác".to_string()
                }
                Err(e) => e,
            };
            say(cx, m, 3200);
        });
    })
    .detach();
}

fn su_toggle(cx: &mut App, id: String, name: String, on: bool, admin: bool) {
    let t = cx.background_spawn({
        let id = id.clone();
        async move { (startup::su_set(id, on, admin), startup::su_list()) }
    });
    cx.spawn(async move |cx| {
        let (r, list) = t.await;
        cx.update(|cx| {
            cx.global_mut::<Dd>().su = list;
            let m = match r {
                Ok(()) => format!("{name}: {} khi khởi động máy · Task Manager hiện giống vậy", if on { "bật lại" } else { "tắt" }),
                Err(e) => format!("Không đổi được: {e}"),
            };
            say(cx, m, 3200);
        });
    })
    .detach();
}

fn su_off_many(cx: &mut App, list: Vec<(String, String, bool)>) {
    let n = list.len();
    let t = cx.background_spawn(async move {
        for (id, _, admin) in list {
            let _ = startup::su_set(id, false, admin);
        }
        startup::su_list()
    });
    cx.spawn(async move |cx| {
        let l = t.await;
        cx.update(|cx| {
            cx.global_mut::<Dd>().su = l;
            say(cx, format!("Đã tắt {n} app khởi động — máy bật nhanh hơn ở lần sau"), 3200);
        });
    })
    .detach();
}

fn boost(cx: &mut App) {
    let d = cx.global_mut::<Dd>();
    d.dlg = None;
    if d.boosting {
        return;
    }
    d.boosting = true;
    d.b_step = 1;
    d.b_before = d.disk.as_ref().map(|x| x.temp).unwrap_or(0);
    redraw(cx);
    cx.spawn(async move |cx| {
        let _ = cx.background_spawn(async { cleanup::cl_clean(vec!["temp".to_string()]) }).await;
        let disk = cx.background_spawn(async { cleanup::cl_disk() }).await;
        cx.update(|cx| {
            let d = cx.global_mut::<Dd>();
            d.disk = Some(disk);
            d.b_step = 2;
            redraw(cx);
        });
        let tops = cx.background_spawn(async { startup::cl_top() }).await;
        cx.update(|cx| {
            let d = cx.global_mut::<Dd>();
            d.top = tops.into_iter().take(8).collect();
            d.sent.clear();
            d.boosting = false;
            d.boosted = true;
            d.b_step = 0;
            let m = format!("Đã xoá {} file tạm · RAM đang dùng {:.0} %", gb(d.b_before.saturating_sub(d.disk.as_ref().map(|x| x.temp).unwrap_or(0))), ram_pct(cx));
            say(cx, m, 3200);
        });
    })
    .detach();
}

fn ram_pct(cx: &App) -> f32 {
    let m = cx.global::<crate::model::Model>();
    match m.info.as_ref() {
        Some(i) if i.ram_total > 0 => (m.ram_used as f64 / i.ram_total as f64 * 100.) as f32,
        _ => 0.,
    }
}

fn close_app(cx: &mut App, name: String, pids: Vec<u32>) {
    let t = cx.background_spawn(async move { startup::cl_close_app(pids) });
    cx.spawn(async move |cx| {
        let n = t.await;
        cx.update(|cx| {
            cx.global_mut::<Dd>().sent.push(name.clone());
            let m = if n > 0 { format!("Đã gửi lệnh đóng — {name} tự hỏi lưu nếu cần") } else { format!("{name} không có cửa sổ để đóng (chạy nền)") };
            say(cx, m, 3200);
        });
    })
    .detach();
}

/// Hộp xác nhận (Dọn · Boost · Thùng rác · Đóng app · Tắt hàng loạt) — chinh.rs chồng lên cửa sổ như các hộp khác.
pub fn dialog(window: &Window, cx: &mut App) -> Option<Div> {
    let d = cx.try_global::<Dd>()?;
    let dl = d.dlg.clone()?;
    let w = (f32::from(window.viewport_size().width) - 32.).min(400.);
    let dg = match &dl {
        Dlg::Clean => {
            let sel = selected(d);
            let b: u64 = sel.iter().map(|c| c.bytes).sum();
            let mut body = String::new();
            if sel.iter().any(|c| c.id == "recycle") {
                body.push_str("Thùng rác của ổ C: sẽ bị xoá hẳn, không lấy lại được. Thùng rác trên ổ khác giữ nguyên.\n");
            }
            if sel.iter().any(|c| c.admin) {
                body.push_str("Có mục cần quyền admin — Windows sẽ hiện hộp UAC.\n");
            }
            body.push_str("File đang mở được bỏ qua · nhật ký ghi từng file đã xoá.");
            Dialog::new(format!("Dọn {}?", gb(b)))
                .list(sel.iter().map(|c| format!("{} · {}", if c.name.is_empty() { meta(&c.id).n.to_string() } else { c.name.clone() }, gb(c.bytes))))
                .body(body)
                .ok("Dọn")
                .danger(true)
        }
        Dlg::Boost => Dialog::new("Boost: xoá file tạm?")
            .body("Xoá file tạm của bạn (%TEMP%, cũ hơn 1 ngày, file đang mở được bỏ qua) rồi liệt kê app dùng nhiều RAM. Không tự đóng app nào.")
            .ok("Boost"),
        Dlg::Recycle { path, bytes, .. } => Dialog::new("Chuyển vào Thùng rác?").list([format!("{path} · {}", gb(*bytes))]).body("Lấy lại được từ Thùng rác.").ok("Chuyển vào Thùng rác"),
        Dlg::Close { name, count, .. } => Dialog::new(format!("Đóng {name}{}?", if *count > 1 { format!(" ({count} tiến trình)") } else { String::new() }))
            .body("Giống bấm ✕: app tự hỏi lưu nếu có file chưa lưu.")
            .ok("Đóng"),
        Dlg::Off(list) => Dialog::new(format!("Tắt {} app khởi động cùng máy?", list.len()))
            .list(list.iter().map(|x| x.1.clone()))
            .body("App vẫn mở bằng tay được. Bật lại bất cứ lúc nào ở đây hoặc trong Task Manager.")
            .ok(format!("Tắt {} app", list.len())),
    };
    let dg = dg.width(w).on_pick(move |id, _, cx| {
        cx.global_mut::<Dd>().dlg = None;
        if id == "ok" {
            match dl.clone() {
                Dlg::Clean => clean(cx),
                Dlg::Boost => boost(cx),
                Dlg::Recycle { cat, path, .. } => recycle(cx, cat, path),
                Dlg::Close { name, pids, .. } => close_app(cx, name, pids),
                Dlg::Off(l) => su_off_many(cx, l),
            }
        }
        redraw(cx);
    });
    Some(div().absolute().inset_0().child(dialog::backdrop().child(dg)))
}

fn set_dlg(cx: &mut App, d: Dlg) {
    cx.global_mut::<Dd>().dlg = Some(d);
    redraw(cx);
}

// ---------------------------------------------------------------- vẽ cung (vòng trống + vòng chỉ số)

fn stroke_opts(w: f32) -> PathStyle {
    PathStyle::Stroke(StrokeOptions { line_width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, miter_limit: 4. })
}

/// Nửa vòng 160×92 của `.gauge` (r 66, nét 12): mỗi lớp = (tỉ lệ 0…1, màu).
fn gauge(layers: Vec<(f32, Rgba)>, s: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let (ox, oy) = (f32::from(b.origin.x), f32::from(b.origin.y));
            for (f, col) in &layers {
                if *f < 0.004 {
                    continue;
                }
                let mut pb = PathBuilder::stroke(px(12. * s)).with_style(stroke_opts(12. * s));
                let n = (70. * f).ceil().max(2.) as usize;
                for i in 0..=n {
                    let th = std::f32::consts::PI * (1. - f * i as f32 / n as f32);
                    let pt = point(px(ox + (80. + 66. * th.cos()) * s), px(oy + (84. - 66. * th.sin()) * s));
                    if i == 0 {
                        pb.move_to(pt);
                    } else {
                        pb.line_to(pt);
                    }
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, *col);
                }
            }
        },
    )
    .w(px(160. * s))
    .h(px(92. * s))
}

/// Vòng 38 px của `.rng` (r 16 trong khung 40, nét 4,5, bắt đầu từ đỉnh).
fn ring(frac: f32, col: Rgba, track: Rgba) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let s = 38. / 40.;
            let (ox, oy) = (f32::from(b.origin.x), f32::from(b.origin.y));
            for (f, c) in [(1.0f32, track), (frac.clamp(0., 1.), col)] {
                if f < 0.01 {
                    continue;
                }
                let mut pb = PathBuilder::stroke(px(4.5 * s)).with_style(stroke_opts(4.5 * s));
                let n = (60. * f).ceil().max(2.) as usize;
                for i in 0..=n {
                    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * f * i as f32 / n as f32;
                    let pt = point(px(ox + (20. + 16. * a.cos()) * s), px(oy + (20. + 16. * a.sin()) * s));
                    if i == 0 {
                        pb.move_to(pt);
                    } else {
                        pb.line_to(pt);
                    }
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, c);
                }
            }
        },
    )
    .size(px(38.))
    .flex_none()
}

// ---------------------------------------------------------------- mảnh giao diện

fn card(cx: &App) -> Div {
    let p = &theme(cx).css;
    div().flex().flex_col().gap(px(8.)).p(px(16.)).rounded(px(18.)).bg(p.s2).border_1().border_color(p.line)
}

fn sec_row(cx: &App, title: &str, right: impl Into<SharedString>) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .items_baseline()
        .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(title.to_string()))
        .child(div().flex_1())
        .child(div().text_size(px(10.)).text_color(p.t3).child(right.into()))
}

fn group_head(cx: &App, title: &str, sub: &str, link: Option<(String, u8, bool)>) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .items_baseline()
        .gap(px(8.))
        .mt(px(4.))
        .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(title.to_string()))
        .child(div().text_size(px(10.)).text_color(p.t3).child(sub.to_string()))
        .child(div().flex_1())
        .when_some(link, |d, (t, g, on)| {
            d.child(
                div()
                    .id(SharedString::from(format!("dd-grp-{g}")))
                    .cursor_pointer()
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ok)
                    .child(t)
                    .on_click(move |_, _, cx| pick_group(cx, g, on)),
            )
        })
}

fn tile(cx: &App, d: &Dd, c: &Cat, max_cat: u64) -> Stateful<Div> {
    let p = &theme(cx).css;
    let m = meta(&c.id);
    let done = d.done.contains(&c.id);
    let on = is_on(d, c);
    let open = d.open.as_deref() == Some(c.id.as_str());
    let hov = d.hov.as_deref() == Some(c.id.as_str());
    let empty = c.bytes == 0 && !c.list;
    let blocked = !c.blocked.is_empty();
    let (bg, bd) = if on {
        (mix(p.s1, m.c, 0.08), alpha(m.c, 0.55))
    } else if open || hov {
        (p.s3, p.line2)
    } else {
        (p.s1, p.line)
    };
    let id = c.id.clone();
    let id_h = c.id.clone();
    let ck = div()
        .ml_auto()
        .flex_none()
        .size(px(18.))
        .rounded(px(9.))
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(if on { m.c } else if done { p.ok } else { p.line2 })
        .when(on, |d| d.bg(m.c))
        .when(done, |d| d.bg(p.ok))
        .child(if c.list {
            div().text_size(px(12.)).text_color(p.t2).child(if open { "−" } else { "+" }).into_any_element()
        } else if on || done {
            icon("check", 11., ink()).into_any_element()
        } else {
            div().into_any_element()
        });
    let top = div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(div().size(px(30.)).flex_none().rounded(px(9.)).flex().items_center().justify_center().bg(alpha(m.c, 0.15)).child(lin(m.ic, 16., m.c)))
        .when(c.admin, |d| d.child(div().px(px(5.)).rounded(px(999.)).border_1().border_color(p.line2).font_family(FONT_MONO).text_size(px(9.)).text_color(p.t3).child("admin")))
        .child(ck);
    let val = if done {
        div().flex().items_baseline().gap(px(4.)).child(div().font_family(FONT_MONO).text_size(px(13.)).text_color(p.t3).line_through().child(gb(c.bytes))).child(div().text_size(px(10.)).text_color(p.ok).child("đã dọn"))
    } else {
        div().font_family(FONT_MONO).text_size(px(17.)).text_color(if on { m.c } else { p.t2 }).child(if c.bytes > 0 { gb(c.bytes) } else { "trống".to_string() })
    };
    let frac = if done || max_cat == 0 { 0. } else { c.bytes as f32 / max_cat as f32 };
    let small = format!("{}{}", if blocked { format!("⚠ {}", c.blocked) } else { c.desc.clone() }, if c.files > 0 && !done { format!(" · {} file", c.files) } else { String::new() });
    div()
        .id(SharedString::from(format!("dd-tile-{id}")))
        .flex()
        .flex_col()
        .gap(px(4.))
        .min_w(px(150.))
        .flex_basis(px(170.))
        .flex_grow(1.)
        .p(px(10.))
        .rounded(px(12.))
        .bg(bg)
        .border_1()
        .border_color(bd)
        .when(done || empty, |d| d.opacity(0.5))
        .when(!done && !empty, |d| d.cursor_pointer())
        .on_hover(move |h, _, cx| hover(cx, &id_h, *h))
        .on_click(move |_, _, cx| toggle_cat(cx, &id))
        .child(top)
        .child(div().mt(px(4.)).text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).whitespace_nowrap().overflow_hidden().text_ellipsis().child(if m.n.is_empty() { c.name.clone() } else { m.n.to_string() }))
        .child(val)
        .child(div().h(px(4.)).w_full().rounded(px(2.)).bg(p.dot_off).overflow_hidden().child(div().h_full().w(relative(frac.clamp(0., 1.))).rounded(px(2.)).bg(m.c)))
        .child(div().text_size(px(10.)).line_height(px(13.5)).text_color(if blocked { p.warn } else { p.t3 }).line_clamp(2).child(small))
}

fn ghost_tile(cx: &App, id: &str, scanning: bool) -> Div {
    let p = &theme(cx).css;
    let m = meta(id);
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .min_w(px(150.))
        .flex_basis(px(170.))
        .flex_grow(1.)
        .p(px(10.))
        .rounded(px(12.))
        .bg(p.s1)
        .border_1()
        .border_color(p.line)
        .opacity(if scanning { 0.7 } else { 0.55 })
        .child(div().size(px(30.)).rounded(px(9.)).flex().items_center().justify_center().bg(alpha(p.t3, 0.15)).child(lin(m.ic, 16., p.t3)))
        .child(div().mt(px(4.)).text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).whitespace_nowrap().overflow_hidden().text_ellipsis().child(m.n))
        .child(div().h(px(16.)).w(relative(0.6)).rounded(px(8.)).bg(p.s3).mt(px(3.)).mb(px(22.)))
}

fn file_list(cx: &App, c: &Cat) -> Div {
    let p = &theme(cx).css;
    let m = meta(&c.id);
    let first = c.items.first().map(|i| i.bytes).unwrap_or(1).max(1);
    let mut l = div().w_full().flex().flex_col().gap(px(2.)).p(px(8.)).rounded(px(12.)).bg(p.s1).border_1().border_color(p.line);
    if c.items.is_empty() {
        l = l.child(div().p(px(8.)).text_size(px(10.)).text_color(p.t3).child("Không có file nào."));
    }
    for (i, it) in c.items.iter().enumerate() {
        let (p1, p2, cid, by) = (it.path.clone(), it.path.clone(), c.id.clone(), it.bytes);
        l = l.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .py(px(3.))
                .when(it.group % 2 == 0 && it.group > 0, |d| d.bg(alpha(p.t1, 0.03)))
                .when(it.group > 0, |d| d.child(div().flex_none().font_family(FONT_MONO).text_size(px(10.)).text_color(p.t3).child(format!("#{}", it.group))))
                .child(div().flex_none().w(px(44.)).h(px(6.)).rounded(px(3.)).bg(p.dot_off).overflow_hidden().child(div().h_full().w(relative((it.bytes as f32 / first as f32).clamp(0., 1.))).rounded(px(3.)).bg(m.c)))
                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(11.)).text_color(p.t2).child(it.path.clone()))
                .child(div().flex_none().font_family(FONT_MONO).text_size(px(11.)).text_color(p.t3).child(gb(it.bytes)))
                .child(Btn::new(("dd-rv", i), "Mở thư mục").ghost().on_click(move |_, _, _| cleanup::cl_reveal(p1.clone())))
                .child(Btn::new(("dd-rc", i), "Vào Thùng rác").ghost().fg(p.bad).on_click(move |_, _, cx| set_dlg(cx, Dlg::Recycle { cat: cid.clone(), path: p2.clone(), bytes: by }))),
        );
    }
    l
}

fn initial(n: &str) -> String {
    let mut s = n;
    for pre in ["Microsoft ", "Adobe ", "Windows ", "Google ", "NVIDIA "] {
        if s.len() > pre.len() && s[..pre.len()].eq_ignore_ascii_case(pre) {
            s = &s[pre.len()..];
            break;
        }
    }
    s.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into())
}

fn avatar(cx: &App, n: &str) -> Div {
    let p = &theme(cx).css;
    div().flex_none().size(px(28.)).rounded(px(8.)).bg(p.s3).flex().items_center().justify_center().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t2).child(initial(n))
}

// ---------------------------------------------------------------- tab

pub fn pane(window: &mut Window, cx: &App) -> Div {
    let p = &theme(cx).css;
    let d = cx.global::<Dd>();
    let cats = vis(d);
    let busy = d.scanning || d.cleaning;
    let (total, free) = d.disk.as_ref().map(|x| (x.total, x.free)).unwrap_or((0, 0));
    let tot = total as f32;
    let used = total.saturating_sub(free);
    let sel = selected(d);
    let sel_b: u64 = sel.iter().map(|c| c.bytes).sum();
    let admin = sel.iter().any(|c| c.admin);
    let free_pct = if total > 0 { free as f32 / tot } else { 0. };
    let after_pct = if total > 0 { ((free + sel_b) as f32 / tot).min(1.) } else { 0. };
    let used_col = if total > 0 && free_pct < 0.1 { p.bad } else if total > 0 && free_pct < 0.2 { p.warn } else { p.ok };
    let can_b: u64 = cats.iter().filter(|c| !c.list && !d.done.contains(&c.id)).map(|c| c.bytes).sum();
    let max_cat = cats.iter().map(|c| c.bytes).max().unwrap_or(0);

    // ---------- bản đồ ổ: khối rác · đã dùng · trống
    struct Seg {
        id: String,
        c: Rgba,
        w: f32,
        sel: bool,
        name: String,
        b: u64,
    }
    let junk: Vec<Seg> = cats
        .iter()
        .filter(|c| !c.list && c.bytes > 0)
        .map(|c| {
            let done = d.done.contains(&c.id);
            Seg { id: c.id.clone(), c: meta(&c.id).c, w: if done { 0. } else if total > 0 { c.bytes as f32 / tot } else { 0. }, sel: c.on && c.blocked.is_empty() && !done, name: meta(&c.id).n.to_string(), b: c.bytes }
        })
        .collect();
    let junk_w: f32 = junk.iter().map(|s| s.w).sum();
    let rest = if total > 0 { (used as f32 / tot - junk_w).max(0.) } else { 0. };
    let junk_b: u64 = junk.iter().map(|s| (s.w * tot) as u64).sum();
    let hov = d.hov.clone();

    let mut map = div().flex().items_center().gap(px(2.)).h(px(26.)).p(px(4.)).rounded(px(999.)).bg(p.dot_off).overflow_hidden();
    for s in junk.iter().filter(|s| s.w > 0.) {
        let (id1, id2) = (s.id.clone(), s.id.clone());
        let h = hov.as_deref() == Some(s.id.as_str());
        map = map.child(
            grow(div(), s.w)
                .id(SharedString::from(format!("dd-seg-{}", s.id)))
                .min_w(px(6.))
                .h_full()
                .rounded(px(999.))
                .bg(if s.sel { s.c } else { alpha(s.c, 0.38) })
                .when(h, |d| d.opacity(0.85))
                .cursor_pointer()
                .on_hover(move |h, _, cx| hover(cx, &id1, *h))
                .on_click(move |_, _, cx| toggle_cat(cx, &id2)),
        );
    }
    // 1.0.9: phần đã dùng còn lại chia theo loại (co tỉ lệ nếu tổng các loại > phần còn lại — rác nằm trong AppData / Windows)
    let kinds: Vec<(&'static str, &'static str, Rgba, u64)> = if d.usage.is_empty() || total == 0 {
        Vec::new()
    } else {
        let rest_b = rest * tot;
        let sum: u64 = d.usage.iter().map(|x| x.1).sum();
        let k = if sum as f32 > rest_b && sum > 0 { rest_b / sum as f32 } else { 1. };
        let mut v: Vec<(&'static str, &'static str, Rgba, u64)> = d.usage.iter().map(|(id, b)| { let (n, c) = use_meta(id); (*id, n, c, (*b as f32 * k) as u64) }).collect();
        let other = (rest_b - sum as f32 * k).max(0.) as u64;
        let (n, c) = use_meta("other");
        v.push(("other", n, c, other));
        v.retain(|x| x.3 > 0);
        v
    };
    if kinds.is_empty() {
        map = map.child(grow(div(), rest).h_full().rounded(px(999.)).bg(alpha(p.t3, 0.55)));
    } else {
        for (id, _n, c, b) in &kinds {
            let key = format!("u-{id}");
            let k1 = key.clone();
            let dim = hov.as_deref().is_some_and(|h| h.starts_with("u-") && h != key);
            map = map.child(
                grow(div(), *b as f32 / tot)
                    .id(SharedString::from(format!("dd-use-{id}")))
                    .min_w(px(3.))
                    .h_full()
                    .rounded(px(999.))
                    .bg(*c)
                    .when(dim, |d| d.opacity(0.35))
                    .on_hover(move |h, _, cx| hover(cx, &k1, *h)),
            );
        }
    }
    map = map.child(grow(div(), free_pct).h_full().rounded(px(999.)).border_1().border_color(p.line2));
    if total == 0 {
        map = map.child(div());
    }

    let leg = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(14.))
        .gap_y(px(4.))
        .mt(px(7.))
        .mb(px(10.))
        .text_size(px(10.))
        .text_color(p.t3)
        .children(kinds.iter().map(|(id, n, c, b)| {
            let on = hov.as_deref() == Some(format!("u-{id}").as_str());
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(4.))
                .mx(px(-4.))
                .rounded(px(6.))
                .when(on, |d| d.bg(p.s3).text_color(p.t1))
                .child(div().size(px(8.)).rounded(px(4.)).bg(*c))
                .child(*n)
                .child(div().font_family(FONT_MONO).text_color(p.t2).child(gb(*b)))
        }))
        .when(kinds.is_empty(), |l| {
            l.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().size(px(8.)).rounded(px(4.)).bg(alpha(p.t3, 0.55)))
                    .child("đã dùng")
                    .child(div().font_family(FONT_MONO).text_color(p.t2).child(gb((rest * tot) as u64)))
                    .when(d.usage.is_empty() && total > 0, |e| e.child(div().text_color(p.t3).child("· đang tính theo loại…"))),
            )
        })
        .child(div().flex().items_center().gap(px(6.)).child(div().size(px(8.)).rounded(px(4.)).bg(p.warn)).child("rác").child(div().font_family(FONT_MONO).text_color(p.t2).child(gb(junk_b))))
        .child(div().flex().items_center().gap(px(6.)).child(div().size(px(8.)).rounded(px(4.)).border_1().border_color(p.line2)).child("trống").child(div().font_family(FONT_MONO).text_color(p.t2).child(gb(free))))
        .when(d.scanning, |l| {
            let secs = d.scan_at.map(|t| t.elapsed().as_secs()).unwrap_or(0);
            l.child(div().ml_auto().flex().items_center().gap(px(7.)).text_color(p.t2).child(div().size(px(7.)).rounded(px(4.)).bg(p.ok)).child("đang quét").child(div().text_color(p.t1).font_weight(FontWeight::SEMIBOLD).child(if d.scan_name.is_empty() { "…".to_string() } else { d.scan_name.clone() })).child(format!("· {secs} giây")))
        });

    let mut jmap = div().flex().gap(px(4.)).h(px(58.)).p(px(4.)).rounded(px(14.)).bg(p.dot_off).overflow_hidden().mt(px(4.));
    let mut any = false;
    for s in junk.iter().filter(|s| s.w > 0.) {
        any = true;
        let (id1, id2) = (s.id.clone(), s.id.clone());
        let h = hov.as_deref() == Some(s.id.as_str());
        let (nc, vc) = if s.sel { (ink(), ink()) } else { (p.t1, p.t1) };
        jmap = jmap.child(
            grow(div(), s.b as f32)
                .id(SharedString::from(format!("dd-jb-{}", s.id)))
                .min_w(px(24.))
                .flex()
                .flex_col()
                .justify_end()
                .gap(px(1.))
                .px(px(8.))
                .py(px(6.))
                .rounded(px(10.))
                .overflow_hidden()
                .border_1()
                .border_color(if s.sel { s.c } else { alpha(s.c, 0.30) })
                .bg(if s.sel { s.c } else { alpha(s.c, if h { 0.30 } else { 0.22 }) })
                .cursor_pointer()
                .on_hover(move |h, _, cx| hover(cx, &id1, *h))
                .on_click(move |_, _, cx| toggle_cat(cx, &id2))
                .child(div().text_size(px(10.)).font_weight(FontWeight::SEMIBOLD).text_color(nc).whitespace_nowrap().overflow_hidden().text_ellipsis().child(s.name.clone()))
                .child(div().font_family(FONT_MONO).text_size(px(12.)).text_color(vc).whitespace_nowrap().overflow_hidden().child(gb(s.b))),
        );
    }
    if !any {
        jmap = jmap.child(div().self_center().px(px(10.)).text_size(px(10.)).text_color(p.t3).child(if d.scanning { "đang tìm rác…" } else { "Quét để thấy rác chiếm bao nhiêu trong ổ — mất 10–40 giây, chưa xoá gì." }));
    }

    let pill_col = used_col;
    let head = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t2).child("Ổ hệ thống C:"))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(20.))
                .px(px(8.))
                .rounded(px(999.))
                .bg(alpha(pill_col, 0.14))
                .border_1()
                .border_color(alpha(pill_col, 0.35))
                .child(div().size(px(7.)).rounded(px(4.)).bg(pill_col))
                .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(pill_col).child(format!("trống {}", gb(free)))),
        );
    let big = div()
        .flex()
        .items_baseline()
        .gap(px(6.))
        .mt(px(6.))
        .child(div().font_family(FONT_MONO).text_size(px(28.)).text_color(p.t1).child(gb(used)))
        .child(div().font_family(FONT_MONO).text_size(px(11.)).text_color(p.t3).child(format!("/ {}", gb(total))))
        .when(sel_b > 0, |r| r.child(div().ml(px(6.)).text_size(px(11.)).text_color(p.t3).child(format!("→ trống {} sau khi dọn", gb(free + sel_b)))));

    // ---------- vòng trống + nút
    let gs = 96. / 92.;
    let layers = vec![(1.0, p.dot_off), (after_pct, alpha(p.ok, 0.35)), (free_pct, used_col)];
    let (gk, gv, gok): (&str, String, bool) = if d.res.is_some() {
        ("đã giải phóng", gb(d.res.as_ref().map(|r| r.freed).unwrap_or(0)), true)
    } else if d.scanning {
        ("tìm thấy", gb(can_b), false)
    } else if !cats.is_empty() {
        ("có thể dọn", gb(can_b), true)
    } else {
        ("trống", format!("{:.0}%", free_pct * 100.), false)
    };
    let gauge_box = div()
        .relative()
        .w_full()
        .h(px(96.))
        .flex()
        .justify_center()
        .child(gauge(layers, gs))
        .child(div().absolute().left_0().right_0().bottom_0().flex().flex_col().items_center().child(div().text_size(px(10.)).text_color(p.t3).child(gk)).child(div().font_family(FONT_MONO).text_size(px(24.)).text_color(if gok { p.ok } else { p.t1 }).child(gv)));
    let gsub = if let Some(r) = &d.res {
        format!("trống {:.0} % · {} file{}", free_pct * 100., r.files, if r.skipped > 0 { format!(" · bỏ qua {}", r.skipped) } else { String::new() })
    } else if sel_b > 0 {
        format!("trống {:.0} % → {:.0} %{}", free_pct * 100., after_pct * 100., if admin { " · cần admin" } else { "" })
    } else if !cats.is_empty() && !d.scanning {
        "chọn mục trên bản đồ hoặc thẻ bên dưới".to_string()
    } else {
        "quét trước · bạn chọn rồi mới xoá".to_string()
    };
    let acts = if d.scanning {
        Btn::new("dd-scan", "Đang quét…").pri().wide().disabled(true).into_any_element()
    } else if d.scanned {
        div()
            .flex()
            .gap(px(8.))
            .child(Btn::new("dd-rescan", "Quét lại").ghost().disabled(d.cleaning).on_click(|_, _, cx| scan(cx)))
            .child(grow(div(), 1.).child(Btn::new("dd-clean", if d.cleaning { "Đang dọn…".to_string() } else if sel.is_empty() { "Chọn mục để dọn".to_string() } else { format!("Dọn {}", gb(sel_b)) }).pri().wide().disabled(sel.is_empty() || d.cleaning).on_click(|_, _, cx| set_dlg(cx, Dlg::Clean))))
            .into_any_element()
    } else {
        Btn::new("dd-scan", "Quét ổ C:").pri().wide().disabled(busy).on_click(|_, _, cx| scan(cx)).into_any_element()
    };

    let hero = card(cx)
        .flex_row()
        .flex_wrap()
        .gap(px(20.))
        .child(grow(div(), 1.).min_w(px(360.)).flex().flex_col().child(head).child(big).child(div().mt(px(8.)).child(map)).child(leg).child(jmap))
        .child(
            div()
                .flex_none()
                .w(px(230.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .justify_between()
                .pl(px(20.))
                .border_l_1()
                .border_color(p.line)
                .child(gauge_box)
                .child(div().w_full().flex().justify_center().text_size(px(10.)).text_color(p.t3).child(gsub))
                .child(acts),
        );

    // ---------- kết quả quét: thẻ theo nhóm
    let n_total = IDS.len();
    let mut res = card(cx).child(sec_row(cx, "Kết quả quét", if d.scanning { format!("{} / {} loại", cats.len(), n_total) } else if !cats.is_empty() { "bấm thẻ để chọn / bỏ".to_string() } else { "chưa quét".to_string() }));
    for (g, title, sub) in GROUPS {
        let list: Vec<&Cat> = cats.iter().filter(|c| meta(&c.id).g == g).collect();
        let pend: Vec<&str> = IDS.iter().copied().filter(|id| meta(id).g == g && !cats.iter().any(|c| c.id == *id)).collect();
        let pickable: Vec<&&Cat> = list.iter().filter(|c| c.blocked.is_empty() && !d.done.contains(&c.id) && c.bytes > 0).collect();
        let all_on = pickable.iter().all(|c| c.on);
        let link = if g != 2 && !list.is_empty() && !d.scanning { Some((if all_on { "bỏ chọn" } else { "chọn hết" }.to_string(), g, !all_on)) } else { None };
        res = res.child(group_head(cx, title, sub, link));
        let mut tiles = div().flex().flex_wrap().gap(px(8.));
        for c in &list {
            tiles = tiles.child(tile(cx, d, c, max_cat));
            if c.list && d.open.as_deref() == Some(c.id.as_str()) {
                tiles = tiles.child(file_list(cx, c));
            }
        }
        for id in pend {
            tiles = tiles.child(ghost_tile(cx, id, d.scanning));
        }
        res = res.child(tiles);
    }
    res = res.child(div().mt(px(4.)).text_size(px(10.)).text_color(p.t3).child(match &d.res {
        Some(r) => format!("Nhật ký: {}", r.log),
        None => "Ghi nhật ký từng file đã xoá · file đang mở được bỏ qua · cache trình duyệt chỉ dọn khi trình duyệt đã đóng".to_string(),
    }));
    if let Some(r) = &d.res {
        for n in &r.notes {
            res = res.child(div().flex().items_center().gap(px(6.)).text_size(px(10.)).text_color(p.warn).child(div().size(px(6.)).rounded(px(3.)).bg(p.warn)).child(n.clone()));
        }
    }

    // ---------- tăng tốc
    let su_on = d.su.iter().filter(|s| s.on).count();
    let ram = ram_pct(cx);
    let temp = d.disk.as_ref().map(|x| x.temp).unwrap_or(0);
    let temp_s = gb(temp);
    let (tn, tu) = temp_s.split_once(' ').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((temp_s.clone(), String::new()));
    let rings = [
        ("RAM đang dùng", format!("{ram:.0}"), "%".to_string(), ram / 100., alpha(theme(cx).cat.ram, 1.)),
        ("File tạm > 1 ngày", tn, tu, (temp as f64 / (2. * GB)).min(1.) as f32, theme(cx).cat.ssd),
        ("Khởi động cùng máy", su_on.to_string(), format!("/ {}", d.su.len()), if d.su.is_empty() { 0. } else { su_on as f32 / d.su.len() as f32 }, p.warn),
    ];
    let mut rings_row = div().flex().gap(px(8.));
    for (k, v, u, f, c) in rings {
        rings_row = rings_row.child(
            grow(div(), 1.)
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .p(px(8.))
                .rounded(px(12.))
                .bg(p.s1)
                .border_1()
                .border_color(p.line)
                .child(ring(f, c, p.dot_off))
                .child(div().min_w_0().flex().flex_col().child(div().text_size(px(10.)).text_color(p.t3).whitespace_nowrap().overflow_hidden().text_ellipsis().child(k)).child(div().flex().items_baseline().gap(px(2.)).child(div().font_family(FONT_MONO).text_size(px(17.)).text_color(p.t1).child(v)).child(div().text_size(px(10.)).text_color(p.t3).child(u)))),
        );
    }
    let pr = match d.b_step {
        0 => 0.,
        1 => 0.45,
        _ => 0.9,
    };
    let (bf, _, bfg) = synk_ui::theme::skin::btn_pri(theme(cx));
    let boost_lbl = if d.boosting { if d.b_step == 1 { "Đang xoá file tạm…" } else { "Đang đọc app nặng…" } } else if d.boosted { "Boost lại" } else { "Boost — xoá file tạm + xem app nặng" };
    let boost_btn = div()
        .id("dd-boost")
        .relative()
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.))
        .w_full()
        .mt(px(2.))
        .rounded(px(999.))
        .bg(bf)
        .when(d.boosting, |b| b.opacity(0.6))
        .when(!d.boosting, |b| b.cursor_pointer().on_click(|_, _, cx| set_dlg(cx, Dlg::Boost)))
        .child(div().absolute().left_0().top_0().bottom_0().w(relative(pr)).bg(Rgba { r: 0., g: 0., b: 0., a: 0.14 }))
        .child(div().relative().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(bfg).child(boost_lbl));
    let mut boostc = card(cx).child(sec_row(cx, "Tăng tốc", "trung thực · không ép RAM")).child(rings_row).child(boost_btn);
    if d.boosted {
        let now = temp;
        boostc = boostc.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(10.))
                .py(px(7.))
                .rounded(px(999.))
                .bg(alpha(p.ok, 0.08))
                .border_1()
                .border_color(alpha(p.ok, 0.25))
                .text_size(px(10.))
                .text_color(p.t2)
                .child("File tạm")
                .child(div().font_family(FONT_MONO).text_size(px(11.)).text_color(p.t1).child(gb(d.b_before)))
                .child(div().text_color(p.t3).child("→"))
                .child(div().font_family(FONT_MONO).text_size(px(11.)).text_color(p.ok).child(gb(now)))
                .child(div().flex_1())
                .child(format!("RAM {ram:.0} %")),
        );
        let maxr = d.top.iter().map(|t| t.ram).max().unwrap_or(1).max(1);
        let mut tops = div().flex().flex_col().gap(px(6.)).child(group_head(cx, "App dùng nhiều RAM nhất", "đóng thì app tự hỏi lưu", None));
        for (i, a) in d.top.iter().enumerate() {
            let sent = d.sent.contains(&a.name);
            let prot = synk_core::closeapp::protected(&a.exe);
            let (name, pids, count) = (a.name.clone(), a.pids.clone(), a.count);
            tops = tops.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(avatar(cx, &a.name))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(div().flex().items_baseline().gap(px(6.)).child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).whitespace_nowrap().overflow_hidden().text_ellipsis().child(a.name.clone())).child(div().text_size(px(10.)).text_color(p.t3).whitespace_nowrap().child(format!("{}{:.0} % CPU", if a.count > 1 { format!("{} tiến trình · ", a.count) } else { String::new() }, a.cpu))))
                            .child(div().h(px(4.)).w_full().rounded(px(2.)).bg(p.dot_off).overflow_hidden().child(div().h_full().w(relative(a.ram as f32 / maxr as f32)).rounded(px(2.)).bg(theme(cx).cat.ram))),
                    )
                    .child(div().flex_none().font_family(FONT_MONO).text_size(px(11.)).text_color(p.t2).child(gb(a.ram)))
                    .child(Btn::new(("dd-cl", i), if sent { "Đã gửi" } else { "Đóng" }).ghost().disabled(sent || prot).on_click(move |_, _, cx| set_dlg(cx, Dlg::Close { name: name.clone(), pids: pids.clone(), count }))),
            );
        }
        boostc = boostc.child(tops);
    }

    // ---------- app khởi động
    let sugg: Vec<&Su> = d.su.iter().filter(|s| s.on && s.hint == "safe" && !s.admin).collect();
    let rank = |s: &Su| if s.on && s.hint == "safe" { 0 } else if s.on { if s.hint == "warn" { 2 } else { 1 } } else { 3 };
    let q = d.q.to_lowercase();
    let mut view: Vec<&Su> = d
        .su
        .iter()
        .filter(|s| q.is_empty() || s.name.to_lowercase().contains(&q) || s.publisher.to_lowercase().contains(&q))
        .collect();
    view.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    let mut suc = card(cx).child(sec_row(cx, "App khởi động cùng máy", format!("{su_on} / {} bật", d.su.len())));
    if let Some(focus) = d.su_focus.clone() {
        let focused = focus.is_focused(window);
        let q_on = !d.q.is_empty();
        let search = div()
            .id("dd-su-q")
            .flex()
            .items_center()
            .gap(px(7.))
            .h(px(26.))
            .px(px(10.))
            .rounded(px(999.))
            .bg(p.s1)
            .border_1()
            .border_color(if focused { alpha(p.ok, 0.5) } else { p.line })
            .cursor_text()
            .track_focus(&focus)
            .child(icon("cb-search", 13., p.t3))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .flex()
                    .items_center()
                    .gap(px(1.))
                    .text_size(px(11.))
                    .text_color(if q_on { p.t1 } else { p.t3 })
                    .child(if q_on { d.q.clone() } else { "Tìm app khởi động theo tên hoặc nhà phát hành…".to_string() })
                    .when(focused, |d| d.child(div().w(px(1.)).h(px(13.)).bg(p.ok))),
            )
            .when(q_on, |d| {
                d.child(
                    div()
                        .id("dd-su-qclear")
                        .size(px(16.))
                        .rounded(px(8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|d| d.bg(p.s3))
                        .child(icon("close-sm", 9., p.t2))
                        .on_click(|_, _, cx| {
                            cx.global_mut::<Dd>().q.clear();
                            redraw(cx);
                        }),
                )
            })
            .on_click({
                let focus = focus.clone();
                move |_, window, cx| {
                    window.focus(&focus, cx);
                    redraw(cx);
                }
            })
            .on_key_down(move |e, _, cx| {
                let k = &e.keystroke;
                {
                    let g = cx.global_mut::<Dd>();
                    match k.key.as_str() {
                        "escape" => g.q.clear(),
                        "backspace" => {
                            g.q.pop();
                        }
                        _ => {
                            if !k.modifiers.control && !k.modifiers.platform && !k.modifiers.alt {
                                if let Some(c) = &k.key_char {
                                    if !c.is_empty() && !c.chars().any(char::is_control) {
                                        for cc in c.chars() {
                                            if !synk_core::telex::push(&mut g.q, cc) {
                                                g.q.push(cc);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                redraw(cx);
            });
        suc = suc.child(search);
    }
    if !sugg.is_empty() {
        let list: Vec<(String, String, bool)> = sugg.iter().map(|s| (s.id.clone(), s.name.clone(), s.admin)).collect();
        let n = list.len();
        suc = suc.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(12.))
                .bg(alpha(p.ok, 0.08))
                .border_1()
                .border_color(alpha(p.ok, 0.25))
                .child(div().flex_1().min_w_0().text_size(px(11.)).text_color(p.t2).child(format!("{n} app an toàn để tắt — máy bật nhanh hơn, app vẫn mở bằng tay được.")))
                .child(Btn::new("dd-off", format!("Tắt {n} app")).on_click(move |_, _, cx| set_dlg(cx, Dlg::Off(list.clone())))),
        );
    }
    let mut rows = div().flex().flex_col().gap(px(2.));
    if !d.su_loaded {
        rows = rows.child(div().p(px(8.)).text_size(px(10.)).text_color(p.t3).child("Đang đọc…"));
    } else if d.su.is_empty() {
        rows = rows.child(div().p(px(8.)).text_size(px(10.)).text_color(p.t3).child("Không có app khởi động nào."));
    } else if view.is_empty() {
        rows = rows.child(div().p(px(8.)).text_size(px(10.)).text_color(p.t3).child(format!("Không có app khớp “{}”.", d.q)));
    }
    for (i, s) in view.iter().enumerate() {
        let (id, name, admin, on) = (s.id.clone(), s.name.clone(), s.admin, s.on);
        let tag = if s.hint == "safe" { Some(("an toàn để tắt", p.ok)) } else if s.hint == "warn" { Some(("driver / bảo mật — nên giữ", p.warn)) } else { None };
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .py(px(5.))
                .when(!s.on, |r| r.opacity(0.55))
                .child(avatar(cx, &s.name))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).whitespace_nowrap().overflow_hidden().text_ellipsis().child(s.name.clone()))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .text_size(px(10.))
                                .text_color(p.t3)
                                .child(if s.publisher.is_empty() { "—".to_string() } else { s.publisher.clone() })
                                .when_some(tag, |r, (t, c)| r.child("·").child(div().text_color(c).child(t)))
                                .when(s.admin, |r| r.child("·").child(div().px(px(5.)).rounded(px(999.)).border_1().border_color(p.line2).font_family(FONT_MONO).text_size(px(9.)).child("admin"))),
                        ),
                )
                .child(Toggle::new(("dd-su", i), on).on_toggle(move |v, _, cx| su_toggle(cx, id.clone(), name.clone(), v, admin))),
        );
    }
    suc = suc.child(rows);

    // ---------- toast
    let toast = (!d.msg.is_empty()).then(|| {
        div().absolute().bottom(px(12.)).left_0().right_0().flex().justify_center().child(
            div().flex().items_center().gap(px(6.)).h(px(24.)).px(px(12.)).rounded(px(999.)).bg(mix(p.s3, p.ok, 0.12)).border_1().border_color(alpha(p.ok, 0.4)).child(div().size(px(7.)).rounded(px(4.)).bg(p.ok)).child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(d.msg.clone())),
        )
    });

    div()
        .relative()
        .flex()
        .flex_col()
        .gap(px(12.))
        .w_full()
        .child(hero)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap(px(12.))
                .child(grow(res, 1.35).min_w(px(380.)))
                .child(grow(div(), 1.).min_w(px(300.)).flex().flex_col().gap(px(12.)).child(boostc).child(suc)),
        )
        .children(toast)
}
