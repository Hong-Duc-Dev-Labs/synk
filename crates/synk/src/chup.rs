//! Tab Chụp của cửa sổ chính (Capture.svelte + HutMau.svelte, thiết kế lại 07/12 · 09/12):
//! 2 thẻ hành động (Chụp ảnh · Quay màn hình) → Hút màu & thước → Thư viện (lưới ảnh + video theo ngày) → Phím tắt & lưu.
//! Lõi: synk-core capture.rs / rec.rs.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::capture::{self, HistItem};
use synk_core::rec;
use synk_ui::icons::icon;
use synk_ui::theme::{alpha, theme, Palette, FONT_MONO};
use synk_ui::widgets::controls::{Btn, Seg, Toggle};

#[derive(Default)]
struct Cp {
    hist: Vec<HistItem>,
    /// ảnh nhỏ video (đường dẫn → ảnh, thời lượng ms)
    vthumb: HashMap<String, (Arc<Image>, u32)>,
    loaded: bool,
    busy: bool,
    msg: String,
    msg_gen: u64,
    /// lọc thư viện: 0 tất cả · 1 ảnh · 2 video
    filter: usize,
    /// Hút màu: lịch sử (mới nhất đầu) + màu đang xem (None = màu mới nhất) + dạng vừa chép
    cols: Vec<String>,
    sel: Option<String>,
    copied: Option<usize>,
    /// Copy chữ / Dịch: chữ đọc được, bản dịch, ngôn ngữ đích (0 vi · 1 en)
    ocr: String,
    tr: String,
    /// dòng đang chọn trong kết quả OCR (chỉ số dòng, đầu..=cuối) — kéo chuột / bấm để chọn một phần chữ
    ocr_sel: Option<(usize, usize)>,
    /// dòng neo khi kéo chọn (Shift + bấm mở rộng từ dòng này)
    ocr_anchor: Option<usize>,
    to_en: bool,
    was_rec: bool,
    /// 1.0.27: đang chờ bấm tổ hợp phím mới cho khoá cài đặt này
    capturing: Option<String>,
}
impl Global for Cp {}

/// Tạo sẵn trạng thái lúc khởi động — PrtSc / chụp vùng từ khay chạy trước khi tab Chụp từng mở
/// (1.0.4–1.0.5 sập "no state of type synk::chup::Cp exists").
pub fn init(cx: &mut App) {
    let en = synk_core::settings::setting("tr_to").map(|v| v == "en").unwrap_or(false);
    let cp = cx.default_global::<Cp>();
    cp.to_en = en;
}

fn redraw(cx: &mut App) {
    crate::chinh::redraw(cx);
}

pub fn ensure(cx: &mut App) {
    if !cx.default_global::<Cp>().loaded {
        cx.global_mut::<Cp>().loaded = true;
        cx.global_mut::<Cp>().cols = crate::mau::history();
        reload(cx);
        std::thread::spawn(capture::prune);
        // đồng hồ đếm giờ quay + báo "đã lưu video" khi dừng
        cx.spawn(async move |cx| loop {
            cx.background_executor().timer(Duration::from_millis(500)).await;
            let on = rec::is_on();
            cx.update(|cx| {
                let was = cx.global::<Cp>().was_rec;
                cx.global_mut::<Cp>().was_rec = on;
                if was && !on {
                    reload(cx); // câu báo do quay.rs nói (đã lưu / đã bỏ / lỗi)
                } else if on {
                    redraw(cx);
                }
            });
        })
        .detach();
    }
}

/// đọc ảnh nhỏ video (u32 w, h, dur ms + BGRA) → PNG
pub(crate) fn load_vthumb(video: &str) -> Option<(Arc<Image>, u32)> {
    let b = std::fs::read(rec::thumb_of(std::path::Path::new(video))).ok()?;
    if b.len() < 12 {
        return None;
    }
    let u = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let (w, h, dur) = (u(0), u(4), u(8));
    let px = &b[12..];
    if w == 0 || h == 0 || px.len() < (w * h * 4) as usize {
        return None;
    }
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for c in px[..(w * h * 4) as usize].chunks_exact(4) {
        rgba.extend_from_slice(&[c[2], c[1], c[0], 255]);
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().ok()?.write_image_data(&rgba).ok()?;
    }
    Some((Arc::new(Image::from_bytes(ImageFormat::Png, out)), dur))
}

pub fn reload(cx: &mut App) {
    let t = cx.background_spawn(async {
        let h = capture::history();
        let mut v = HashMap::new();
        for it in h.iter().take(30).filter(|i| i.kind == "vid") {
            if let Some(x) = load_vthumb(&it.path) {
                v.insert(it.path.clone(), x);
            }
        }
        (h, v)
    });
    cx.spawn(async move |cx| {
        let (h, v) = t.await;
        cx.update(|cx| {
            let cp = cx.global_mut::<Cp>();
            cp.hist = h;
            cp.vthumb = v;
            redraw(cx);
        });
    })
    .detach();
}

/// Hút màu xong (từ lớp phủ): thêm vào lịch sử, xem màu đó.
pub fn color_picked(cx: &mut App, _hex: String) {
    let cp = cx.default_global::<Cp>();
    cp.cols = crate::mau::history();
    cp.sel = None;
    redraw(cx);
}

/// OCR / dịch xong (từ lớp phủ)
pub fn text_done(cx: &mut App, ocr: String, tr: String) {
    let cp = cx.default_global::<Cp>();
    cp.ocr = ocr;
    cp.tr = tr;
    cp.ocr_sel = None;
    cp.ocr_anchor = None;
    redraw(cx);
}

/// Chữ OCR → các dòng để chọn từng dòng (bỏ dòng trống ở cuối).
fn ocr_lines(text: &str) -> Vec<&str> {
    let mut v: Vec<&str> = text.lines().collect();
    while v.last().is_some_and(|l| l.trim().is_empty()) {
        v.pop();
    }
    v
}

/// Chuẩn hoá vùng chọn dòng về [đầu, cuối] nằm trong `n` dòng; None nếu chưa chọn / rỗng.
fn clamp_sel(sel: Option<(usize, usize)>, n: usize) -> Option<(usize, usize)> {
    let (a, b) = sel?;
    if n == 0 {
        return None;
    }
    let last = n - 1;
    Some((a.min(b).min(last), a.max(b).min(last)))
}

/// Chữ của phần dòng đã chọn (nối bằng xuống dòng, giữ đúng nội dung OCR).
fn selected_text(lines: &[&str], sel: Option<(usize, usize)>) -> String {
    let Some((a, b)) = clamp_sel(sel, lines.len()) else { return String::new(); };
    lines[a..=b].join("\n")
}

pub fn target_en(cx: &mut App) -> bool {
    cx.default_global::<Cp>().to_en
}

pub fn say_pub(cx: &mut App, m: impl Into<String>) {
    say(cx, m)
}

/// Báo lỗi chụp / quay: cửa sổ chính đang ẩn thì hiện hộp Windows để người dùng chắc chắn biết là chưa lưu.
pub fn fail_pub(cx: &mut App, m: impl Into<String>) {
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
    let m = m.into();
    let seen = crate::chinh::main_hwnd(cx).is_some_and(|h| unsafe { IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() });
    if !seen {
        let t = m.clone();
        std::thread::spawn(move || crate::sys::tell_user(&t));
    }
    say(cx, m)
}

/// Thông báo nổi (như `toast` của web): tự tắt sau 2,6 giây.
fn say(cx: &mut App, m: impl Into<String>) {
    let cp = cx.global_mut::<Cp>();
    cp.msg = m.into();
    cp.msg_gen += 1;
    let g = cp.msg_gen;
    redraw(cx);
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(2600)).await;
        cx.update(|cx| {
            if cx.global::<Cp>().msg_gen == g {
                cx.global_mut::<Cp>().msg.clear();
                redraw(cx);
            }
        });
    })
    .detach();
}

/// Chụp toàn màn hình đang có con trỏ: thu cửa sổ chính, chờ, chụp, hiện lại cửa sổ.
pub fn shoot_full(cx: &mut App, delay_ms: u64) {
    if cx.default_global::<Cp>().busy {
        return;
    }
    cx.global_mut::<Cp>().busy = true;
    say(cx, if delay_ms > 0 { format!("Chụp sau {} giây…", delay_ms / 1000) } else { "Đang chụp…".to_string() });
    // 1.0.10: không thu cửa sổ S.ynk nữa — ảnh chụp có cả S.ynk (để gửi góp ý)
    let hw: Option<windows::Win32::Foundation::HWND> = None;
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(delay_ms.max(350))).await;
        let r = cx
            .background_spawn(async {
                let s = capture::grab().ok_or("Không chụp được màn hình".to_string())?;
                let (mx, my, mw, mh) = capture::monitor_rect_at_cursor();
                let c = s.crop(mx - s.x, my - s.y, mw, mh);
                let f = c.save_and_copy()?;
                Ok::<_, String>((f, c.w, c.h))
            })
            .await;
        cx.update(|cx| {
            if let Some(h) = hw {
                sys_show(h, true);
            }
            cx.global_mut::<Cp>().busy = false;
            match r {
                Ok((f, w, h)) => {
                    say(cx, format!("Đã chụp {w} × {h}, đã chép vào bộ nhớ đệm"));
                    crate::ganday::captured(cx, f);
                }
                Err(e) => fail_pub(cx, e),
            }
            reload(cx);
        });
    })
    .detach();
}

fn sys_show(h: windows::Win32::Foundation::HWND, show: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_MINIMIZE, SW_RESTORE};
    unsafe {
        let _ = ShowWindow(h, if show { SW_RESTORE } else { SW_MINIMIZE });
        if show {
            let _ = SetForegroundWindow(h);
        }
    }
}

/* ------------------------------------------------------------------ dựng giao diện */

/// `.card` của web: nền s2, viền line, bo 18, đệm 14 × 16.
fn card(p: &Palette) -> Div {
    div().flex().flex_col().px(px(16.)).py(px(14.)).rounded(px(18.)).bg(p.s2).border_1().border_color(p.line)
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    Rgba { r: a.r * t + b.r * (1. - t), g: a.g * t + b.g * (1. - t), b: a.b * t + b.b * (1. - t), a: 1. }
}

/// `<kbd>`
fn kbd(p: &Palette, t: &str) -> Div {
    div()
        .px(px(6.))
        .h(px(20.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .bg(p.s3)
        .border_1()
        .border_color(p.line2)
        .border_b_2()
        .font_family(FONT_MONO)
        .text_size(px(10.5))
        .text_color(p.t1)
        .child(t.to_string())
}

/// `.kc`: dãy phím nối bằng "+", mờ khi `off`.
fn keys(p: &Palette, ks: &[&str], off: bool) -> Div {
    let mut d = div().flex().items_center().gap(px(3.)).when(off, |d| d.opacity(0.35));
    for (i, k) in ks.iter().enumerate() {
        if i > 0 {
            d = d.child(div().text_size(px(10.)).text_color(p.t3).child("+"));
        }
        d = d.child(kbd(p, k));
    }
    d
}

fn size_str(b: u64) -> String {
    if b >= 1_000_000 {
        format!("{:.1} MB", b as f64 / 1e6).replace('.', ",")
    } else {
        format!("{} KB", (b / 1024).max(1))
    }
}

fn mmss(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// "S.ynk_2026-12-09_11-53-57.png" → (ngày "2026-12-09", giờ "11:53")
fn name_time(name: &str) -> (String, String) {
    let s = name.trim_start_matches("S.ynk_");
    match (s.get(0..10), s.get(11..16)) {
        (Some(d), Some(t)) => (d.to_string(), t.replace('-', ":")),
        _ => (String::new(), String::new()),
    }
}

/// Nhãn nhóm ngày: Hôm nay · Hôm qua · d/m
fn day_label(day: &str, today: &str, yesterday: &str) -> String {
    if day == today {
        "Hôm nay".into()
    } else if day == yesterday {
        "Hôm qua".into()
    } else if day.len() == 10 {
        format!("{}/{}", day[8..10].trim_start_matches('0'), day[5..7].trim_start_matches('0'))
    } else {
        day.to_string()
    }
}

fn today_yesterday() -> (String, String) {
    // cleanup::chrono_now() = "YYYY-MM-DD HH:MM:SS" giờ máy
    let n = synk_core::cleanup::chrono_now();
    let t = n.get(0..10).unwrap_or("").to_string();
    let y = (|| {
        let (yy, mm, dd): (i32, u32, u32) = (t.get(0..4)?.parse().ok()?, t.get(5..7)?.parse().ok()?, t.get(8..10)?.parse().ok()?);
        let dim = |y: i32, m: u32| match m {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            _ => {
                if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                    29
                } else {
                    28
                }
            }
        };
        Some(if dd > 1 {
            format!("{yy:04}-{mm:02}-{:02}", dd - 1)
        } else if mm > 1 {
            format!("{yy:04}-{:02}-{:02}", mm - 1, dim(yy, mm - 1))
        } else {
            format!("{:04}-12-31", yy - 1)
        })
    })()
    .unwrap_or_default();
    (t, y)
}

/// thẻ hành động: ô vuông 38 (icon) + tiêu đề 15 + dòng phụ 10
fn card_head(p: &Palette, ic: &str, ic_col: Rgba, title: &str, sub: String) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .child(div().size(px(38.)).flex_none().rounded(px(8.)).flex().items_center().justify_center().bg(alpha(ic_col, 0.12)).child(icon(ic, 20., ic_col)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(title.to_string()))
                .child(div().text_size(px(10.)).text_color(p.t3).overflow_hidden().whitespace_nowrap().child(sub)),
        )
}

/// nút chế độ chụp (`.md`)
fn mode_btn(p: &Palette, id: &'static str, ic: &str, b: &str, small: &str, pri: bool, f: impl Fn(&mut App) + 'static) -> Stateful<Div> {
    let (bg, bd, fg) = if pri { (mix(p.ok, p.s1, 0.08), alpha(p.ok, 0.35), p.ok) } else { (p.s1, p.line, p.t2) };
    let (hv_bg, hv_bd) = if pri { (mix(p.ok, p.s1, 0.14), alpha(p.ok, 0.35)) } else { (p.s3, p.line2) };
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.))
        .p(px(12.))
        .rounded(px(12.))
        .bg(bg)
        .border_1()
        .border_color(bd)
        .cursor_pointer()
        .hover(move |s| s.bg(hv_bg).border_color(hv_bd))
        .on_click(move |_, _, cx| f(cx))
        .child(div().mb(px(6.)).child(icon(ic, 22., fg)))
        .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).whitespace_nowrap().child(b.to_string()))
        .child(div().text_size(px(10.)).text_color(p.t3).whitespace_nowrap().overflow_hidden().child(small.to_string()))
}

/// công tắc + icon + nhãn (`label.sw`)
fn sw_row(p: &Palette, id: &'static str, on: bool, ic: &str, text: &str, f: impl Fn(bool, &mut App) + 'static) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(11.))
        .text_color(p.t2)
        .child(Toggle::new(id, on).on_toggle(move |v, _, cx| f(v, cx)))
        .child(div().opacity(0.75).child(icon(ic, 15., p.t2)))
        .child(text.to_string())
}

fn set_hotkey(cx: &mut App, on: bool) {
    synk_core::settings::set_setting("hotkey", if on { "1" } else { "0" });
    say(cx, if on { "Phím tắt chụp của S.ynk đang bật" } else { "Đã tắt phím tắt riêng — Win + Shift + S về Snipping Tool" });
}

fn start_capture(cx: &mut App, slot: &'static str) {
    let (tx, rx) = async_channel::unbounded::<String>();
    crate::sys::capture_hotkey(tx);
    cx.global_mut::<Cp>().capturing = Some(slot.to_string());
    say(cx, "Bấm tổ hợp phím mới… (Esc để huỷ)");
    redraw(cx);
    // không bấm gì trong 8 giây: thôi chờ, trả bàn phím lại như thường
    static GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let gen = GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_secs(8)).await;
        cx.update(|cx| {
            if GEN.load(std::sync::atomic::Ordering::SeqCst) == gen && cx.global::<Cp>().capturing.is_some() {
                crate::sys::stop_capture_hotkey();
                cx.global_mut::<Cp>().capturing = None;
                say(cx, "Chưa bấm phím nào, giữ phím tắt cũ");
                redraw(cx);
            }
        });
    })
    .detach();
    cx.spawn(async move |cx| {
        if let Ok(combo) = rx.recv().await {
            cx.update(|cx| {
                cx.global_mut::<Cp>().capturing = None;
                if combo == "cancel" {
                    say(cx, "Đã huỷ đổi phím tắt");
                } else {
                    match crate::sys::valid_hotkey(&combo) {
                        Ok(()) => {
                            let lost = crate::sys::take_hotkey(slot, &combo);
                            let combo = combo.replace('+', " + ");
                            say(cx, if lost.is_empty() { format!("Đã đặt phím tắt: {combo}") } else { format!("Đã đặt {combo}. Phím này trước dùng cho {}, giờ chỗ đó chưa có phím", lost.join(", ")) });
                        }
                        Err(e) => say(cx, e),
                    }
                }
                redraw(cx);
            });
        }
    })
    .detach();
}

pub fn pane(window: &Window, cx: &App) -> Div {
    let p = &theme(cx).css;
    let cp = cx.global::<Cp>();
    let hk_on = synk_core::settings::setting("hotkey").map(|v| v != "0").unwrap_or(true);
    let rs = rec::state();
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let vw = f32::from(window.viewport_size().width) - 28.;

    // ============ thẻ Chụp ảnh
    let shot = card(p)
        .gap(px(12.))
        .w(relative(0.5556))
        .min_w_0()
        .child(card_head(p, "cp-shot", p.ok, "Chụp ảnh", "ảnh vào bộ nhớ đệm ngay · tự lưu PNG".into()))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(12.))
                .gap_y(px(6.))
                .child(keys(p, &["PrtSc"], !hk_on))
                .child(keys(p, &["Win", "Shift", "S"], !hk_on)),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.))
                .text_size(px(10.))
                .line_height(px(17.))
                .text_color(p.t3)
                .child("Khoanh xong là vẽ ngay: mũi tên, khung, chữ, số 1 2 3, làm mờ thông tin ·")
                .child(kbd(p, "Enter"))
                .child("xong ·")
                .child(kbd(p, "Esc"))
                .child("huỷ"),
        )
        .child(
            div()
                .flex()
                .gap(px(8.))
                .mt_auto()
                .child(mode_btn(p, "cp-vung", "cp-scan", "Chụp vùng", "kéo hoặc bấm", true, |cx| crate::chupvung::start(cx, 0, 5)))
                .child(mode_btn(p, "cp-full", "cp-screen", "Toàn màn", "màn đang có chuột", false, |cx| shoot_full(cx, 0)))
                .child(mode_btn(p, "cp-3s", "cp-timer", "Hẹn 3 giây", "kịp mở menu", false, |cx| crate::chupvung::start(cx, 3000, 5))),
        );

    // ============ thẻ Quay màn hình
    let red = rgb(0xff5d5d);
    let mut recc = card(p).gap(px(12.)).flex_1().min_w_0().child(
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().flex_1().min_w_0().child(card_head(
                p,
                "cp-cam",
                red,
                "Quay màn hình",
                format!("MP4 H.264 · {} fps · {}", rs.fps, if rs.audio { "có tiếng máy" } else { "không tiếng" }),
            )))
            .when(rs.on, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(8.))
                        .py(px(3.))
                        .rounded(px(999.))
                        .bg(alpha(red, 0.12))
                        .child(div().size(px(7.)).rounded(px(4.)).bg(red))
                        .child(div().font_family(FONT_MONO).text_size(px(10.)).text_color(rgb(0xff6b6b)).child("ĐANG QUAY")),
                )
            }),
    );
    if rs.on {
        let el = if rs.since > 0 { now_ms.saturating_sub(rs.since) } else { 0 };
        recc = recc
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().font_family(FONT_MONO).text_size(px(40.)).line_height(px(44.)).text_color(p.t1).child(mmss(el)))
                    .child(div().mt(px(2.)).text_size(px(10.)).text_color(p.t3).child("dừng bằng thanh nổi trên vùng quay, nút dưới đây hoặc phím tắt")),
            )
            .child(
                div()
                    .id("rc-stop")
                    .mt_auto()
                    .h(px(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(9.))
                    .rounded(px(12.))
                    .bg(p.s3)
                    .border_1()
                    .border_color(alpha(red, 0.5))
                    .cursor_pointer()
                    .on_click(|_, _, cx| {
                        rec::stop();
                        redraw(cx);
                    })
                    .child(div().size(px(11.)).rounded(px(2.)).bg(red))
                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Dừng & lưu")),
            )
            .child(div().flex().items_center().gap(px(12.)).child(keys(p, &["Win", "Shift", "R"], !hk_on)).child(div().text_size(px(10.)).text_color(p.t3).child("bấm lại để dừng")));
    } else {
        recc = recc
            .child(div().flex().flex_wrap().items_center().child(keys(p, &["Win", "Shift", "R"], !hk_on)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(14.))
                    .gap_y(px(8.))
                    .child(Seg::new("rc-fps", ["30 fps", "60 fps"], if rs.fps >= 50 { 1 } else { 0 }).on_pick(|i, _, cx| {
                        rec::set_opts(Some(if i == 1 { 60 } else { 30 }), None, None);
                        redraw(cx);
                    }))
                    .child(sw_row(p, "rc-aud", rs.audio, "cp-speaker", "Âm thanh máy", |v, cx| {
                        rec::set_opts(None, Some(v), None);
                        redraw(cx);
                    }))
                    .child(
                        sw_row(p, "rc-mic", rs.mic, "cp-mic", "Micro", |v, cx| {
                            rec::set_opts(None, None, Some(v));
                            redraw(cx);
                        })
                        .when(rs.mic && !rs.mic_err.is_empty(), |d| d.child(div().text_size(px(10.)).text_color(p.warn).child("lỗi"))),
                    ),
            )
            .child(
                div()
                    .id("rc-go")
                    .mt_auto()
                    .h(px(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(9.))
                    .rounded(px(12.))
                    .bg(rgb(0xd94848))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0xe35a5a)))
                    .on_click(|_, _, cx| crate::chupvung::start(cx, 0, 1))
                    .child(div().size(px(11.)).rounded(px(6.)).bg(rgb(0xffffff)))
                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xffffff)).child("Chọn vùng & quay")),
            )
            .when(!rs.err.is_empty(), |d| d.child(div().text_size(px(10.)).text_color(p.warn).child(format!("Lần trước lỗi: {}", rs.err))))
            .when(!rs.mic_err.is_empty() && rs.mic, |d| d.child(div().text_size(px(10.)).text_color(p.warn).child(format!("Micro lỗi: {}", rs.mic_err))));
    }
    let top = div().flex().gap(px(10.)).items_stretch().child(shot).child(recc);

    // ============ Hút màu & thước (HutMau.svelte)
    let cur = cp.sel.clone().filter(|h| cp.cols.contains(h)).or_else(|| cp.cols.first().cloned());
    let cur_rgb = cur.as_deref().and_then(crate::mau::from_hex);
    let hexc = |c: [u8; 3]| rgb(((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32);
    let big = {
        let base = div().id("hm-tile").w(px(132.)).h(px(132.)).flex_none().rounded(px(14.)).cursor_pointer().on_click(|_, _, cx| crate::chupvung::start(cx, 0, 2));
        match cur_rgb {
            Some(c) => {
                let fg = if crate::mau::ink_dark(c) { rgb(0x111111) } else { rgb(0xffffff) };
                base.bg(hexc(c))
                    .border_1()
                    .border_color(alpha(rgb(0xffffff), 0.1))
                    .p(px(10.))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .text_color(fg)
                    .child(div().size(px(28.)).rounded(px(14.)).flex().items_center().justify_center().bg(alpha(fg, 0.14)).child(icon("cp-pipette", 15., fg)))
                    .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).child("Hút màu khác"))
            }
            None => base
                .p(px(3.))
                .bg(linear_gradient(135., linear_color_stop(rgb(0xB8EE8A), 0.), linear_color_stop(rgb(0xD984F7), 1.)))
                .child(
                    div()
                        .size_full()
                        .rounded(px(11.))
                        .bg(p.s2)
                        .p(px(7.))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(div().size(px(28.)).rounded(px(14.)).flex().items_center().justify_center().bg(alpha(p.t1, 0.14)).child(icon("cp-pipette", 15., p.t1)))
                        .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Hút màu")),
                ),
        }
    };
    let mut info = div().flex_1().min_w_0().flex().flex_col().gap(px(10.));
    match cur_rgb {
        Some(c) => {
            let (rw, rb) = (crate::mau::ratio(c, [255, 255, 255]), crate::mau::ratio(c, [0, 0, 0]));
            let pill = |bg: Rgba, ink: Rgba, r: f64| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .pl(px(2.))
                    .pr(px(8.))
                    .py(px(2.))
                    .rounded(px(999.))
                    .border_1()
                    .border_color(p.line2)
                    .font_family(FONT_MONO)
                    .text_size(px(10.))
                    .text_color(p.t2)
                    .child(div().size(px(20.)).rounded(px(10.)).flex().items_center().justify_center().bg(bg).text_color(ink).italic().font_weight(FontWeight::SEMIBOLD).child("Aa"))
                    .child(format!("{:.1}", r))
                    .child(div().text_color(if r < 3. { p.bad } else { p.ok }).child(crate::mau::grade(r)))
            };
            info = info
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_start()
                        .justify_between()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(crate::mau::name_of(c)))
                                .child(div().text_size(px(10.)).text_color(p.t3).child("bấm 1 dạng để chép")),
                        )
                        .child(div().flex().gap(px(6.)).child(pill(hexc(c), rgb(0xffffff), rw)).child(pill(hexc(c), rgb(0x000000), rb))),
                )
                .child({
                    let fm = crate::mau::formats(c);
                    let cell = |i: usize, k: &'static str, v: String| {
                        let v2 = v.clone();
                        let ok = cp.copied == Some(i);
                        div()
                            .id(("hm-fmt", i))
                            .group("hmf")
                            .flex_1()
                            .min_w_0()
                            .h(px(30.))
                            .pl(px(10.))
                            .pr(px(6.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .rounded(px(999.))
                            .bg(p.s3)
                            .cursor_pointer()
                            .hover(|s| s.bg(p.s1))
                            .on_click(move |_, _, cx| {
                                let _ = capture::set_text(&v2);
                                cx.global_mut::<Cp>().copied = Some(i);
                                say(cx, format!("Đã chép {v2}"));
                                cx.spawn(async move |cx| {
                                    cx.background_executor().timer(Duration::from_millis(1200)).await;
                                    cx.update(|cx| {
                                        if cx.global::<Cp>().copied == Some(i) {
                                            cx.global_mut::<Cp>().copied = None;
                                            redraw(cx);
                                        }
                                    });
                                })
                                .detach();
                            })
                            .child(div().w(px(38.)).flex_none().text_size(px(10.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t3).child(k))
                            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().font_family(FONT_MONO).text_size(px(11.)).text_color(p.t1).child(v))
                            .child(
                                div()
                                    .size(px(20.))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .opacity(0.)
                                    .when(ok, |d| d.opacity(1.))
                                    .group_hover("hmf", |s| s.opacity(1.))
                                    .child(if ok { icon("cp-check", 13., p.ok).into_any_element() } else { icon("cp-copy", 13., p.t3).into_any_element() }),
                            )
                    };
                    let mut it = fm.into_iter().enumerate();
                    let mut col = div().flex().flex_col().gap(px(6.));
                    while let Some((i, (k, v))) = it.next() {
                        let mut row = div().flex().gap(px(6.)).child(cell(i, k, v));
                        if let Some((j, (k2, v2))) = it.next() {
                            row = row.child(cell(j, k2, v2));
                        }
                        col = col.child(row);
                    }
                    col
                });
        }
        None => {
            info = info
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Hút màu & thước"))
                        .child(div().text_size(px(10.)).text_color(p.t3).child("kính lúp 11× · Shift + kéo đo pixel · D dò cạnh")),
                )
                .child(div().text_size(px(11.)).line_height(px(17.)).text_color(p.t3).child("Bấm ô bên trái (hoặc nút Màu trên thanh Chụp). 20 màu gần nhất nằm ở đây, đủ HEX · RGB · HSL · OKLCH."))
        }
    }
    let mut hm = card(p).gap(px(12.)).child(div().flex().gap(px(16.)).items_stretch().child(big).child(info));
    if !cp.cols.is_empty() {
        let n = cp.cols.len();
        hm = hm.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .pt(px(10.))
                .border_t_1()
                .border_color(p.line)
                .child(div().flex().flex_1().min_w_0().pl(px(6.)).children(cp.cols.iter().enumerate().map(|(i, h)| {
                    let (hh, on) = (h.clone(), cur.as_deref() == Some(h.as_str()));
                    let c = crate::mau::from_hex(h).unwrap_or([0, 0, 0]);
                    div()
                        .id(("hm-h", i))
                        .size(px(26.))
                        .flex_none()
                        .rounded(px(13.))
                        .bg(hexc(c))
                        .ml(px(-6.))
                        .border_2()
                        .border_color(if on { p.t1 } else { p.s2 })
                        .cursor_pointer()
                        .hover(|s| s.mt(px(-3.)))
                        .on_click(move |_, _, cx| {
                            cx.global_mut::<Cp>().sel = Some(hh.clone());
                            redraw(cx);
                        })
                })))
                .child(div().text_size(px(10.)).font_family(FONT_MONO).text_color(p.t3).child(format!("{n}/20")))
                .child(
                    div().id("hm-clear").text_size(px(10.)).text_color(p.t3).cursor_pointer().hover(|s| s.text_color(p.t1)).on_click(|_, _, cx| {
                        crate::mau::clear_history();
                        let cp = cx.global_mut::<Cp>();
                        cp.cols.clear();
                        cp.sel = None;
                        redraw(cx);
                    }).child("Xoá"),
                ),
        );
    }

    // ============ Chữ trong ảnh: chỉ hiện khi vừa Copy chữ / Dịch từ thanh công cụ lớp phủ (web không có thẻ riêng)
    let txt = (!cp.ocr.is_empty()).then(|| {
        let blk = |title: String, body: String, id: &'static str| {
            let b2 = body.clone();
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .p(px(10.))
                .rounded(px(8.))
                .bg(p.s3)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(div().flex_1().text_size(px(10.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t3).child(title))
                        .child(Btn::new(id, "Chép").ghost().on_click(move |_, _, cx| {
                            let _ = capture::set_text(&b2);
                            say(cx, "Đã chép chữ");
                        })),
                )
                .child(div().text_size(px(12.)).text_color(p.t1).child(body))
        };
        // Chữ đọc được: chọn từng dòng / kéo nhiều dòng (Shift + bấm mở rộng) rồi chép phần chọn;
        // nút "Chép tất cả" giữ nguyên hành vi chép toàn bộ chữ như trước.
        let lines = ocr_lines(&cp.ocr);
        let sel = clamp_sel(cp.ocr_sel, lines.len());
        let picked = selected_text(&lines, cp.ocr_sel);
        let picked_chars = picked.chars().count();
        let picked_lines = sel.map(|(a, b)| b - a + 1).unwrap_or(0);
        let mut rows = div().id("ocr-lines").flex().flex_col().gap(px(1.)).max_h(px(320.)).overflow_y_scroll();
        for (i, line) in lines.iter().enumerate() {
            let on = sel.map(|(a, b)| i >= a && i <= b).unwrap_or(false);
            let text = line.to_string();
            rows = rows.child(
                div()
                    .id(("ocr-line", i))
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .when(on, |d| d.bg(alpha(p.ok, 0.24)))
                    .hover(|s| s.bg(alpha(p.ok, 0.16)))
                    .on_mouse_down(MouseButton::Left, move |e: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        let cp = cx.global_mut::<Cp>();
                        let anchor = if e.modifiers.shift { cp.ocr_anchor.unwrap_or(i) } else { i };
                        cp.ocr_anchor = Some(anchor);
                        cp.ocr_sel = Some((anchor.min(i), anchor.max(i)));
                        redraw(cx);
                    })
                    .on_mouse_move(move |e: &MouseMoveEvent, _, cx| {
                        if e.pressed_button != Some(MouseButton::Left) {
                            return;
                        }
                        let cp = cx.global_mut::<Cp>();
                        if let Some(a) = cp.ocr_anchor {
                            let ns = (a.min(i), a.max(i));
                            if cp.ocr_sel != Some(ns) {
                                cp.ocr_sel = Some(ns);
                                redraw(cx);
                            }
                        }
                    })
                    .child(div().w(px(22.)).flex_none().pt(px(1.)).font_family(FONT_MONO).text_size(px(9.5)).text_color(if on { p.ok } else { p.t3 }).child(format!("{}", i + 1)))
                    .child(div().flex_1().min_w_0().text_size(px(12.)).line_height(px(18.)).text_color(p.t1).child(text)),
            );
        }
        let all = cp.ocr.clone();
        let picked_copy = picked.clone();
        let ocr_blk = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(10.))
            .rounded(px(8.))
            .bg(p.s3)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().flex_1().min_w_0().text_size(px(10.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t3).child(if sel.is_some() {
                        format!("Chữ đọc được · đã chọn {picked_lines} dòng ({picked_chars} ký tự)")
                    } else {
                        "Chữ đọc được · kéo chọn từng dòng để chép một phần".to_string()
                    }))
                    .child(Btn::new("tx-copy-sel", if sel.is_some() { format!("Chép phần chọn ({picked_lines} dòng)") } else { "Chép phần chọn".to_string() }).ghost().disabled(sel.is_none()).on_click(move |_, _, cx| {
                        if !picked_copy.is_empty() {
                            let _ = capture::set_text(&picked_copy);
                            say(cx, format!("Đã chép {} dòng đã chọn", picked_copy.lines().count()));
                        }
                    }))
                    .child(Btn::new("tx-c1", "Chép tất cả").ghost().on_click(move |_, _, cx| {
                        let _ = capture::set_text(&all);
                        say(cx, "Đã chép toàn bộ chữ trong ảnh");
                    })),
            )
            .child(rows);
        let mut c = card(p).gap(px(8.)).child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Chữ trong ảnh")).child(ocr_blk);
        if !cp.tr.is_empty() {
            c = c.child(blk(if cp.to_en { "Bản dịch (Anh)".into() } else { "Bản dịch (Việt)".into() }, cp.tr.clone(), "tx-c2"));
        }
        c
    });

    // ============ Thư viện
    let (n_all, n_img) = (cp.hist.len(), cp.hist.iter().filter(|h| h.kind == "img").count());
    let n_vid = n_all - n_img;
    let chip = |i: usize, t: &str, n: usize| {
        let on = cp.filter == i;
        div()
            .id(("lib-chip", i))
            .flex()
            .items_center()
            .gap(px(3.))
            .px(px(10.))
            .py(px(4.))
            .rounded(px(999.))
            .border_1()
            .border_color(if on { p.t1 } else { p.line })
            .when(on, |d| d.bg(p.t1))
            .text_size(px(11.))
            .text_color(if on { p.s1 } else { p.t2 })
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                cx.global_mut::<Cp>().filter = i;
                redraw(cx);
            })
            .child(t.to_string())
            .child(div().font_family(FONT_MONO).text_color(if on { p.s3 } else { p.t3 }).child(n.to_string()))
    };
    let mut lib = card(p).child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t3).child("THƯ VIỆN"))
            .child(div().flex().gap(px(4.)).ml(px(6.)).child(chip(0, "Tất cả", n_all)).child(chip(1, "Ảnh", n_img)).child(chip(2, "Video", n_vid)))
            .child(div().flex_1())
            .child(Btn::new("cp-folder", "Mở thư mục").ghost().on_click(|_, _, _| capture::open_folder())),
    );
    let (today, yest) = today_yesterday();
    let shown: Vec<&HistItem> = cp.hist.iter().filter(|h| cp.filter == 0 || (cp.filter == 1) == (h.kind == "img")).collect();
    if shown.is_empty() {
        let (t, kb) = (
            match cp.filter {
                2 => "Chưa có video nào",
                1 => "Chưa có ảnh nào",
                _ => "Thư viện trống",
            },
            |s: &str| kbd(p, s),
        );
        lib = lib.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.))
                .py(px(28.))
                .child(div().mb(px(4.)).child(icon("cp-image", 34., p.line2)))
                .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t2).child(t))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(11.))
                        .text_color(p.t3)
                        .child("Bấm")
                        .child(kb("PrtSc"))
                        .child("để chụp,")
                        .child(kb("Win"))
                        .child("+")
                        .child(kb("Shift"))
                        .child("+")
                        .child(kb("R"))
                        .child("để quay."),
                ),
        );
    }
    // lưới auto-fill minmax(150px, 1fr), cách 10
    let inner_w = (vw - 32. - 2.).max(150.);
    let cols_n = (((inner_w + 10.) / 160.).floor() as usize).max(1);
    let tile_w = (inner_w - 10. * (cols_n as f32 - 1.)) / cols_n as f32;
    let mut i = 0;
    while i < shown.len() {
        let day = name_time(&shown[i].name).0;
        let day = if day.is_empty() { today.clone() } else { day };
        let mut j = i;
        while j < shown.len() && {
            let d = name_time(&shown[j].name).0;
            (if d.is_empty() { today.clone() } else { d }) == day
        } {
            j += 1;
        }
        let items = &shown[i..j];
        lib = lib
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .mt(px(14.))
                    .mb(px(8.))
                    .mx(px(2.))
                    .child(div().text_size(px(10.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t2).child(day_label(&day, &today, &yest).to_uppercase()))
                    .child(div().font_family(FONT_MONO).text_size(px(10.)).text_color(p.t3).child(items.len().to_string())),
            )
            .child(div().flex().flex_wrap().gap(px(10.)).children(items.iter().enumerate().map(|(k, h)| tile(p, cp, h, i + k, tile_w))));
        i = j;
    }

    // ============ Phím tắt & lưu
    let bind_row = |id: &'static str, label: &str, slot: &'static str, first: bool| {
        let combo = crate::sys::hotkey_setting(slot);
        let toks = crate::sys::combo_tokens(&combo);
        let refs: Vec<&str> = toks.iter().map(|s| s.as_str()).collect();
        let waiting = cx.global::<Cp>().capturing.as_deref() == Some(slot);
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .py(px(8.))
            .when(!first, |d| d.border_t_1().border_color(p.line))
            .child(div().flex_1().min_w_0().text_size(px(11.)).text_color(p.t2).child(label.to_string()))
            .child(if refs.is_empty() { div().text_size(px(10.)).text_color(p.t3).italic().child("chưa đặt") } else { keys(p, &refs, false) })
            .child(
                Btn::new(id, if waiting { "Đang chờ…" } else if refs.is_empty() { "Đặt phím" } else { "Đổi" })
                    .ghost()
                    .min_w(64.)
                    .on_click(move |_, _, cx| start_capture(cx, slot)),
            )
    };
    let set_row = |first: bool, title: Div, sub: String, right: AnyElement| {
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .py(px(10.))
            .when(!first, |d| d.border_t_1().border_color(p.line))
            .child(div().flex_1().min_w_0().flex().flex_col().child(title).child(div().mt(px(3.)).text_size(px(10.)).text_color(p.t3).child(sub)))
            .child(right)
    };
    let sdir = synk_core::settings::save_dir().display().to_string();
    let prune = synk_core::settings::setting("prune").map(|v| v != "0").unwrap_or(true);
    let ttl = |ks: Div, t: &str| div().flex().items_center().flex_wrap().gap(px(6.)).text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(ks).child(t.to_string());
    let set = card(p)
        .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t3).child("PHÍM TẮT & LƯU"))
        .child(
            div()
                .flex()
                .flex_col()
                .mt(px(6.))
                .child(set_row(
                    true,
                    ttl(keys(p, &["PrtSc"], false), "mở S.ynk chụp"),
                    "Tắt công tắc “PrtSc mở Snipping Tool” của Windows; tắt ở đây là trả lại.".into(),
                    Toggle::new("hk-prt", hk_on).on_toggle(|v, _, cx| set_hotkey(cx, v)).into_any_element(),
                ))
                .child(set_row(
                    false,
                    div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Phím tắt riêng của S.ynk"),
                    "Chặn trước Windows (cả Win + Shift + S của Snipping Tool). Tắt = Windows dùng lại như cũ.".into(),
                    Toggle::new("hk-win", hk_on).on_toggle(|v, _, cx| set_hotkey(cx, v)).into_any_element(),
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .mb(px(6.))
                        .px(px(10.))
                        .py(px(4.))
                        .rounded(px(12.))
                        .bg(p.s1)
                        .border_1()
                        .border_color(p.line)
                        .when(!hk_on, |d| d.opacity(0.45))
                        .child(bind_row("bd-cap", "Chụp vùng", "cap", true))
                        .child(bind_row("bd-full", "Chụp toàn màn", "full", false))
                        .child(bind_row("bd-rec", "Quay / dừng quay", "rec", false))
                        .child(bind_row("bd-hut", "Hút màu", "hut", false))
                        .child(bind_row("bd-home", "Mở màn tháo ổ", "home", false))
                        .child(bind_row("bd-spot", "Tìm kiếm nhanh (Spotlight)", "spot", false))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .pt(px(8.))
                                .pb(px(4.))
                                .border_t_1()
                                .border_color(p.line)
                                .text_size(px(10.))
                                .text_color(p.t3)
                                .child("Cần kèm Ctrl / Alt / Shift / Win — trừ F1–F24, PrtSc. Trùng phím với việc khác thì việc kia được bỏ."),
                        ),
                )
                .child(set_row(
                    false,
                    div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Thư mục lưu"),
                    format!("{sdir}{} — đổi ở Cài đặt (bánh răng góc trên).", if prune { " · tự xoá sau 30 ngày" } else { "" }),
                    Btn::new("set-open", "Mở").ghost().min_w(64.).on_click(|_, _, _| capture::open_folder()).into_any_element(),
                )),
        );

    let toast = (!cp.msg.is_empty()).then(|| {
        div()
            .absolute()
            .bottom(px(14.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(999.))
                    .bg(p.s3)
                    .border_1()
                    .border_color(alpha(p.ok, 0.5))
                    .text_size(px(11.))
                    .text_color(p.t1)
                    .child(div().size(px(7.)).rounded(px(4.)).bg(p.ok))
                    .child(cp.msg.clone()),
            )
    });

    div()
        .relative()
        .flex()
        .flex_col()
        .gap(px(10.))
        .w_full()
        .child(top)
        .child(hm)
        .when_some(txt, |d, t| d.child(t))
        .child(lib)
        .child(set)
        .when_some(toast, |d, t| d.child(t))
}

/// 1 ô thư viện (`.it`): ảnh nhỏ 16:10, nút phát + thời lượng cho video, hàng giờ · dung lượng
fn tile(p: &Palette, cp: &Cp, h: &HistItem, i: usize, w: f32) -> impl IntoElement {
    let vid = h.kind == "vid";
    let th_h = (w - 2.) * 10. / 16.;
    let (path, p1, p2, p3) = (h.path.clone(), h.path.clone(), h.path.clone(), h.path.clone());
    let hm = name_time(&h.name).1;
    let thumb: AnyElement = if vid {
        match cp.vthumb.get(&h.path) {
            Some((im, _)) => img(im.clone()).w_full().h_full().object_fit(ObjectFit::Cover).into_any_element(),
            None => div().into_any_element(),
        }
    } else {
        img(PathBuf::from(&h.path)).w_full().h_full().object_fit(ObjectFit::Cover).into_any_element()
    };
    let dur = cp.vthumb.get(&h.path).map(|(_, d)| *d).filter(|d| *d > 0);
    let black = |a: f32| rgba(((a * 255.) as u32) | 0x00000000);
    let grp: SharedString = format!("it{i}").into();
    let act = |id: (&'static str, usize), ic: &str, red: bool, f: Box<dyn Fn(&mut App)>| {
        div()
            .id(id)
            .size(px(24.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .justify_center()
            .bg(black(0.65))
            .cursor_pointer()
            .hover(move |s| s.bg(if red { rgb(0xe5484d) } else { black(0.85) }))
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                f(cx)
            })
            .child(icon(ic, 13., rgb(0xffffff)))
    };
    let del: Box<dyn Fn(&mut App)> = Box::new(move |cx| {
        let p = p3.clone();
        let t = cx.background_spawn(async move { synk_core::cleanup::cl_recycle(p) });
        cx.spawn(async move |cx| {
            let r = t.await;
            cx.update(|cx| {
                say(cx, match r {
                    Ok(()) => "Đã chuyển vào Thùng rác".to_string(),
                    Err(e) => e,
                });
                reload(cx);
            });
        })
        .detach();
    });
    let open: Box<dyn Fn(&mut App)> = Box::new(move |cx| {
        if let Err(e) = capture::open_file(&p2) {
            say(cx, e);
        }
    });
    div()
        .id(("lib-it", i))
        .group(grp.clone())
        .w(px(w))
        .flex_none()
        .rounded(px(12.))
        .overflow_hidden()
        .bg(p.s1)
        .border_1()
        .border_color(p.line)
        .cursor_pointer()
        .hover(|s| s.border_color(p.line2))
        .on_click(move |_, _, cx| {
            if vid {
                if let Err(e) = capture::open_file(&path) {
                    say(cx, e);
                }
            } else {
                say(
                    cx,
                    match capture::copy_file(std::path::Path::new(&p1)) {
                        Ok((w, h)) => format!("Đã chép lại ảnh {w} × {h} vào bộ nhớ đệm"),
                        Err(e) => e,
                    },
                );
            }
        })
        .child(
            div()
                .relative()
                .w_full()
                .h(px(th_h))
                .bg(p.s3)
                .overflow_hidden()
                .child(thumb)
                .when(vid, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top(px(th_h / 2. - 18.))
                            .left(px((w - 2.) / 2. - 18.))
                            .size(px(36.))
                            .rounded(px(18.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(black(0.55))
                            .child(div().ml(px(2.)).child(icon("cp-play", 16., rgb(0xffffff)))),
                    )
                    .when_some(dur, |d, ms| {
                        d.child(
                            div()
                                .absolute()
                                .right(px(6.))
                                .bottom(px(6.))
                                .px(px(6.))
                                .rounded(px(5.))
                                .bg(black(0.65))
                                .font_family(FONT_MONO)
                                .text_size(px(10.))
                                .text_color(rgb(0xffffff))
                                .child(mmss(ms as u64)),
                        )
                    })
                })
                .child(
                    div()
                        .absolute()
                        .right(px(5.))
                        .top(px(5.))
                        .flex()
                        .gap(px(4.))
                        .invisible()
                        .group_hover(grp, |s| s.visible())
                        .when(!vid, |d| d.child(act(("it-open", i), "cp-open", false, open)))
                        .child(act(("it-del", i), "cp-trash", true, del)),
                ),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .px(px(8.))
                .py(px(5.))
                .font_family(FONT_MONO)
                .text_size(px(10.))
                .text_color(p.t3)
                .child(hm)
                .child(size_str(h.bytes)),
        )
}

/// Cài đặt chung: đọc / đặt ngôn ngữ đích của nút Dịch (Settings.svelte trTo).
pub fn tr_en(cx: &App) -> bool {
    cx.try_global::<Cp>().map_or(false, |c| c.to_en)
}
pub fn set_tr_en(cx: &mut App, en: bool) {
    cx.default_global::<Cp>().to_en = en;
    synk_core::settings::set_setting("tr_to", if en { "en" } else { "vi" });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn ocr_lines_drops_trailing_blank_only() {
        assert_eq!(ocr_lines("một\nhai\n\nba\n\n"), vec!["một", "hai", "", "ba"]);
        assert!(ocr_lines("").is_empty());
        assert!(ocr_lines("\n \n").is_empty());
    }

    #[::core::prelude::v1::test]
    fn clamp_sel_orders_and_bounds() {
        assert_eq!(clamp_sel(None, 5), None);
        assert_eq!(clamp_sel(Some((1, 2)), 0), None);
        assert_eq!(clamp_sel(Some((3, 1)), 5), Some((1, 3)));
        assert_eq!(clamp_sel(Some((2, 99)), 4), Some((2, 3)));
        assert_eq!(clamp_sel(Some((99, 99)), 4), Some((3, 3)));
    }

    #[::core::prelude::v1::test]
    fn selected_text_joins_only_picked_lines() {
        let lines = ocr_lines("dòng một\ndòng hai\ndòng ba");
        assert_eq!(selected_text(&lines, None), "");
        assert_eq!(selected_text(&lines, Some((1, 1))), "dòng hai");
        assert_eq!(selected_text(&lines, Some((2, 0))), "dòng một\ndòng hai\ndòng ba");
        assert_eq!(selected_text(&lines, Some((0, 99))), "dòng một\ndòng hai\ndòng ba");
        // Chép tất cả vẫn là toàn bộ chữ OCR gốc
        assert_eq!(selected_text(&lines, clamp_sel(Some((0, lines.len() - 1)), lines.len())), "dòng một\ndòng hai\ndòng ba");
    }
}
