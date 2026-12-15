//! Hiện phím / chuột (kế hoạch 08/12, mục C) — lớp phủ trong suốt toàn màn, chuột bấm xuyên qua, luôn trên cùng.
//! KHÔNG ẩn khỏi ảnh chụp (khác lớp phủ Chụp): mục đích là hiện trong video quay màn hình.
//!
//! Lõi: `synk_core::inputviz` (hook, trạng thái, cấu hình `%LOCALAPPDATA%\S.ynk\hienphim.json`).
//! Đường dữ liệu: hook (luồng riêng) → kênh → `on_event` trên luồng giao diện → vẽ lại lớp phủ.
//! Di chuột ~1000 lần/giây (chuột 1000 Hz): luồng hook chỉ gửi 1 tin "đã di" khi tin trước đã được xử lý
//! (cờ `MOVE_PENDING`), toạ độ mới nhất để trong atomic → giao diện tự giới hạn theo tốc độ vẽ.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::inputviz::{self, Anchor, Config, Ev, KeyStyle, MouseVariant, State};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::sys::{self, log};

static MOVE_PENDING: AtomicBool = AtomicBool::new(false);
static MX: AtomicI32 = AtomicI32::new(0);
static MY: AtomicI32 = AtomicI32::new(0);

/// Tin từ luồng hook gửi về luồng giao diện.
pub enum In {
    Ev(Ev),
    /// Chuột đã di (toạ độ đọc ở MX/MY).
    Moved,
}

pub struct Hp {
    pub st: State,
    win: Option<WindowHandle<Overlay>>,
    opening: bool,
    /// Màn hình lớp phủ đang phủ: (trái, trên, phải, dưới) px vật lý + tỉ lệ DPI.
    mon: Option<(i32, i32, i32, i32, f32)>,
    tick_gen: u64,
    /// lúc tổ hợp mẫu ở khung xem trước "xuất hiện" (đặt lại = phát lại hiệu ứng)
    pub sample_born: Instant,
}
impl Global for Hp {}

pub fn init(cx: &mut App) {
    cx.set_global(Hp { st: State::new(Config::load()), win: None, opening: false, mon: None, tick_gen: 0, sample_born: Instant::now() });
}

pub fn enabled(cx: &App) -> bool {
    cx.try_global::<Hp>().is_some_and(|h| h.st.cfg.enabled)
}

fn save(cx: &App) {
    if let Err(e) = cx.global::<Hp>().st.cfg.save() {
        log(format!("hienphim: luu cau hinh loi: {e}"));
    }
}

/// Bật / tắt (menu khay). `tx`: gửi tin hook về vòng xử lý của main.rs.
pub fn set_enabled(cx: &mut App, on: bool, tx: &async_channel::Sender<In>) {
    cx.global_mut::<Hp>().st.cfg.enabled = on;
    save(cx);
    if on {
        start(cx, tx);
    } else {
        stop(cx);
    }
}

pub fn change(cx: &mut App, f: impl FnOnce(&mut Config)) {
    f(&mut cx.global_mut::<Hp>().st.cfg);
    save(cx);
    redraw(cx);
}

/// Bật hook + mở lớp phủ (gọi lúc khởi động nếu cấu hình đang bật).
pub fn start(cx: &mut App, tx: &async_channel::Sender<In>) {
    hook_on(cx, tx);
    open(cx);
    log("hienphim: bat");
}

/// Chỉ bật hook phím / chuột (không mở lớp phủ) — dùng chung cho lớp phủ và khung xem trước tab Hiện phím.
fn hook_on(cx: &mut App, tx: &async_channel::Sender<In>) {
    let tx = tx.clone();
    inputviz::hook::start(move |e| match e {
        Ev::Move { x, y } => {
            MX.store(x, Ordering::Relaxed);
            MY.store(y, Ordering::Relaxed);
            if !MOVE_PENDING.swap(true, Ordering::AcqRel) {
                let _ = tx.try_send(In::Moved);
            }
        }
        e => {
            let _ = tx.try_send(In::Ev(e));
        }
    });
    let (x, y) = sys::cursor();
    MX.store(x, Ordering::Relaxed);
    MY.store(y, Ordering::Relaxed);
    cx.global_mut::<Hp>().st.mouse.x = x;
    cx.global_mut::<Hp>().st.mouse.y = y;
}

pub fn stop(cx: &mut App) {
    if !PREVIEW.load(Ordering::Relaxed) {
        inputviz::hook::stop(); // tab Hiện phím đang mở: giữ hook cho khung xem trước
    }
    if let Some(w) = cx.global_mut::<Hp>().win.take() {
        let _ = w.update(cx, |_, window, _| window.remove_window());
    }
    cx.global_mut::<Hp>().mon = None;
    log("hienphim: tat");
}

pub fn on_input(cx: &mut App, m: In) {
    let now = Instant::now();
    let moved = matches!(m, In::Moved);
    let changed = match m {
        In::Ev(e) => {
            let st = &mut cx.global_mut::<Hp>().st;
            // phím bấm / nút chuột mới → dọn phím "kẹt" (mất sự kiện nhả khi khoá máy, UAC, app quyền admin)
            let fresh = matches!(e, Ev::Key { down: true, .. } | Ev::Button { down: true, .. });
            let a = fresh && st.release_stuck(key_down, now);
            st.apply(e, now) || a
        }
        In::Moved => {
            MOVE_PENDING.store(false, Ordering::Release);
            let (x, y) = (MX.load(Ordering::Relaxed), MY.load(Ordering::Relaxed));
            follow_monitor(cx, x, y);
            cx.global_mut::<Hp>().st.apply(Ev::Move { x, y }, now)
        }
    };
    if changed {
        redraw(cx); // khung xem trước (nếu đang mở tab) cũng vẽ chuột theo con trỏ
        let _ = moved;
        tick(cx);
    }
}

fn redraw_overlay(cx: &mut App) {
    if let Some(w) = cx.global::<Hp>().win {
        let _ = w.update(cx, |_, _, cx| cx.notify());
    }
}

fn redraw(cx: &mut App) {
    redraw_overlay(cx);
    if PREVIEW.load(Ordering::Relaxed) {
        crate::chinh::redraw(cx); // tab Hiện phím đang mở: khung xem trước vẽ theo
    }
}

/// Cửa sổ chính đang ở tab Hiện phím → mỗi lần lớp phủ vẽ lại thì vẽ lại cả khung xem trước.
pub static PREVIEW: AtomicBool = AtomicBool::new(false);

/// Mở / rời tab Hiện phím (chinh.rs gọi khi đổi tab, đóng cửa sổ). Như cửa sổ cài đặt của Keyviz: đang mở tab thì khung
/// xem trước luôn bắt phím / chuột (bật hook riêng), kể cả khi lớp phủ tắt; rời tab mà lớp phủ tắt → tắt hook, xoá phím cũ.
pub fn set_preview(cx: &mut App, on: bool) {
    if PREVIEW.swap(on, Ordering::Relaxed) == on {
        return;
    }
    let enabled = cx.global::<Hp>().st.cfg.enabled;
    if on {
        if !enabled {
            let tx = cx.global::<crate::HpTx>().0.clone();
            hook_on(cx, &tx);
        }
    } else if !enabled {
        inputviz::hook::stop();
        let st = &mut cx.global_mut::<Hp>().st;
        st.groups.clear();
    }
}

thread_local! {
    /// Vùng khung xem trước trên MÀN HÌNH (px logic: trái, trên, rộng) — đo lúc vẽ, dùng để đặt chuột theo con trỏ thật.
    static PREV_AT: std::cell::Cell<Option<(f32, f32, f32)>> = const { std::cell::Cell::new(None) };
}

/// Khung xem trước của tab Hiện phím (KeyPane.svelte `.kp-stage`): "màn hình" 16:9 rộng `w`, vẽ ĐÚNG lớp phủ thật
/// (neo / lề / kiểu / màu / chuột / chấm click) thu theo `scale`. Phím bấm thật hiện ngay (hook bật khi mở tab — `set_preview`);
/// chưa bấm gì → tổ hợp mẫu. Chuột đi theo con trỏ thật khi con trỏ nằm trong khung.
pub fn preview(window: &Window, cx: &App, w: f32, scale: f32) -> Div {
    let now = Instant::now();
    let hp = cx.global::<Hp>();
    let st = &hp.st;
    let sample_born = hp.sample_born;
    let mut cfg = st.cfg.clone();
    cfg.key_size *= scale;
    cfg.mouse_size *= scale;
    let h = w * 9. / 16.;
    let sample: Vec<inputviz::Group> = [
        vec![("Ctrl", true), ("C", false)],
        vec![("Ctrl", true), ("Shift", true), ("S", false)],
        vec![("Alt", true), ("Drag", false)],
    ]
    .into_iter()
    .zip([1u32, 2, 1])
    .map(|(k, count)| inputviz::Group { keys: k.into_iter().map(|(a, b)| (a.to_string(), b)).collect(), count, last: now, held: true, born: sample_born })
    .collect();
    let live = !st.groups.is_empty();
    let groups: Vec<&inputviz::Group> = if live { st.groups.iter().collect() } else { sample.iter().skip(3usize.saturating_sub(st.cfg.max_history)).collect() };

    let mut stack = div().flex().flex_col().gap(px(cfg.key_size * 0.45));
    stack = match cfg.anchor {
        Anchor::TopLeft | Anchor::MiddleLeft | Anchor::BottomLeft => stack.items_start(),
        Anchor::TopRight | Anchor::MiddleRight | Anchor::BottomRight => stack.items_end(),
        _ => stack.items_center(),
    };
    for g in groups {
        let op = if live { st.opacity(g, now) } else { 1. };
        if op > 0.01 {
            stack = stack.child(group_row(g, &cfg, op));
        }
    }
    let (mx, my) = (st.cfg.margin_x * scale, st.cfg.margin_y * scale);
    let mut keys = div().absolute().flex().left(px(mx)).top(px(my)).w(px((w - 2. * mx).max(0.))).h(px((h - 2. * my).max(0.)));
    keys = match cfg.anchor {
        Anchor::TopLeft => keys.items_start().justify_start(),
        Anchor::TopCenter => keys.items_start().justify_center(),
        Anchor::TopRight => keys.items_start().justify_end(),
        Anchor::MiddleLeft => keys.items_center().justify_start(),
        Anchor::Center => keys.items_center().justify_center(),
        Anchor::MiddleRight => keys.items_center().justify_end(),
        Anchor::BottomLeft => keys.items_end().justify_start(),
        Anchor::BottomCenter => keys.items_end().justify_center(),
        Anchor::BottomRight => keys.items_end().justify_end(),
    };
    // đo vị trí khung trên màn hình (px logic) cho lần vẽ sau
    let wo = window.bounds().origin;
    let (wx, wy) = (f32::from(wo.x), f32::from(wo.y));
    let probe = canvas(
        move |b, _, _| PREV_AT.with(|c| c.set(Some((wx + f32::from(b.origin.x), wy + f32::from(b.origin.y), f32::from(b.size.width))))),
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();
    let mut d = div()
        .relative()
        .w(px(w))
        .h(px(h))
        .rounded(px(10.))
        .overflow_hidden()
        // 09/12: nền lưới chấm (chấm trắng mờ cách 16 px trên nền gần đen) thay cho nền tím
        .bg(Rgba { r: 0.043, g: 0.043, b: 0.047, a: 1. })
        .child(
            canvas(
                |_, _, _| {},
                |b, _, window, _| {
                    let c = Rgba { r: 1., g: 1., b: 1., a: 0.13 };
                    let (x0, y0) = (f32::from(b.origin.x), f32::from(b.origin.y));
                    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                    let mut y = 8.;
                    while y < h {
                        let mut x = 8.;
                        while x < w {
                            window.paint_quad(fill(Bounds::new(point(px(x0 + x - 1.), px(y0 + y - 1.)), size(px(2.), px(2.))), c).corner_radii(px(1.)));
                            x += 16.;
                        }
                        y += 16.;
                    }
                },
            )
            .absolute()
            .size_full(),
        )
        .child(probe)
        .child(
            div()
                .absolute()
                .left(px(14.))
                .top(px(9.))
                .text_size(px(10.))
                .text_color(white(0.4))
                .child(format!("XEM TRƯỚC · cỡ {:.0} %{}", scale * 100., if live { "" } else { " · tổ hợp mẫu" })),
        )
        .child(
            div()
                .absolute()
                .right(px(12.))
                .top(px(9.))
                .text_size(px(10.5))
                .text_color(white(0.4))
                .child("Gõ Ctrl+C, Ctrl+Shift+S, giữ Alt kéo chuột… — hiện y như lúc quay"),
        )
        .child(keys.child(stack));
    if cfg.show_mouse {
        // con trỏ thật → toạ độ trong khung; ngoài khung thì để chuột ở 40 % / 35 % cho thấy hình
        let s = window.scale_factor();
        let (cx_, cy_) = (st.mouse.x as f32 / s, st.mouse.y as f32 / s);
        let inside = PREV_AT.with(|c| c.get()).and_then(|(l, t, pw)| {
            let (x, y) = ((cx_ - l) * w / pw.max(1.), (cy_ - t) * w / pw.max(1.));
            (x >= 0. && y >= 0. && x <= w && y <= h).then_some((x, y))
        });
        let (px_, py_) = inside.unwrap_or((w * 0.4, h * 0.35));
        let (ox, oy) = st.cfg.offset();
        let disc = cfg.mouse_size * 1.45;
        if inside.is_none() {
            d = d
                .child(div().absolute().left(px(px_ - 1.)).top(px(py_ - 8.)).w(px(2.)).h(px(16.)).bg(white(0.9)))
                .child(div().absolute().left(px(px_ - 8.)).top(px(py_ - 1.)).w(px(16.)).h(px(2.)).bg(white(0.9)));
        }
        d = d.child(div().absolute().left(px(px_ + ox * scale - disc / 2.)).top(px(py_ + oy * scale - disc / 2.)).child(mouse_widget(&cfg, &st.mouse, now)));
    }
    d
}

/// Vẽ lại theo `State::next_frame`: 60 hình/giây khi đang mờ dần / click / cuộn, ngủ khi chờ, dừng khi hết (0 % CPU khi đứng yên).
fn tick(cx: &mut App) {
    // mỗi sự kiện mới khởi động lại vòng (vòng cũ có thể đang ngủ dài tới lúc mờ dần, mà click cần vẽ ngay)
    let gen = {
        let h = cx.global_mut::<Hp>();
        h.tick_gen += 1;
        h.tick_gen
    };
    cx.spawn(async move |cx| {
        let mut wait = Duration::from_millis(16);
        loop {
            cx.background_executor().timer(wait).await;
            let next = cx.update(|cx| {
                if cx.global::<Hp>().tick_gen != gen {
                    return None; // đã có vòng mới thay
                }
                let now = Instant::now();
                let h = cx.global_mut::<Hp>();
                h.st.expire(now);
                let next = h.st.next_frame(now);
                redraw(cx);
                next
            });
            match next {
                Some(d) => wait = d,
                None => break,
            }
        }
    })
    .detach();
}

/// Con trỏ sang màn khác → dời lớp phủ theo.
fn follow_monitor(cx: &mut App, x: i32, y: i32) {
    let Some((l, t, r, b, _)) = cx.global::<Hp>().mon else { return };
    if x >= l && x < r && y >= t && y < b {
        return;
    }
    let Some(m) = sys::monitor_at(Some((x, y))) else { return };
    let Some(w) = cx.global::<Hp>().win else { return };
    let rect = (m.full.left, m.full.top, m.full.right, m.full.bottom, m.scale);
    cx.global_mut::<Hp>().mon = Some(rect);
    let _ = w.update(cx, |_, window, _| {
        if let Some(h) = sys::hwnd_of(window) {
            place(h, rect);
        }
    });
}

/// Đặt cửa sổ sao cho VÙNG VẼ phủ đúng màn hình (cửa sổ PopUp có khung ẩn — bẫy GPUI 13).
pub(crate) fn place(h: HWND, (l, t, r, b, _): (i32, i32, i32, i32, f32)) {
    let (dl, dt, dr, db) = match sys::client_and_window_rect(h) {
        Some((c, w)) => (c.left - w.left, c.top - w.top, w.right - c.right, w.bottom - c.bottom),
        None => (0, 0, 0, 0),
    };
    unsafe {
        let _ = SetWindowPos(
            h,
            Some(HWND_TOPMOST),
            l - dl,
            t - dt,
            (r - l) + dl + dr,
            (b - t) + dt + db,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

/// Chuột bấm xuyên qua + không nhận focus + không hiện trên thanh tác vụ.
pub(crate) fn click_through(h: HWND) {
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let want = ex | (WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0) as isize;
        SetWindowLongPtrW(h, GWL_EXSTYLE, want);
        // WS_EX_LAYERED cần đặt độ mờ 1 lần, không thì cửa sổ không hiện. 255 = giữ nguyên alpha của GPUI.
        let _ = SetLayeredWindowAttributes(h, windows::Win32::Foundation::COLORREF(0), 255, LWA_ALPHA);
    }
}

fn open(cx: &mut App) {
    let h = cx.global::<Hp>();
    if h.win.is_some() || h.opening {
        return;
    }
    let (x, y) = sys::cursor();
    let Some(m) = sys::monitor_at(Some((x, y))) else {
        log("hienphim: khong tim thay man hinh");
        return;
    };
    let rect = (m.full.left, m.full.top, m.full.right, m.full.bottom, m.scale);
    let s = m.scale;
    let bounds = Bounds {
        origin: point(px(m.full.left as f32 / s), px(m.full.top as f32 / s)),
        size: size(px((m.full.right - m.full.left) as f32 / s), px((m.full.bottom - m.full.top) as f32 / s)),
    };
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        focus: false,
        show: true,
        ..Default::default()
    };
    cx.global_mut::<Hp>().opening = true;
    let task = cx.open_window(opts, |_, cx| cx.new(|_| Overlay));
    cx.spawn(async move |cx| {
        let r = task.await;
        let _ = cx.update(|cx| {
            cx.global_mut::<Hp>().opening = false;
            match r {
                Ok(w) => {
                    let _ = w.update(cx, |_, window, _| {
                        if let Some(h) = sys::hwnd_of(window) {
                            click_through(h);
                            place(h, rect);
                        }
                    });
                    let hp = cx.global_mut::<Hp>();
                    hp.win = Some(w);
                    hp.mon = Some(rect);
                    if !hp.st.cfg.enabled {
                        stop(cx); // bị tắt trong lúc đang mở
                    }
                }
                Err(e) => log(format!("hienphim: mo lop phu loi: {e}")),
            }
        });
    })
    .detach();
}

// ------------------------------------------------------------------ vẽ

pub struct Overlay;

fn col(hex: &str, fallback: u32, opacity: f32) -> Hsla {
    let (r, g, b, a) = inputviz::parse_hex(hex).unwrap_or((
        (fallback >> 24) as u8,
        (fallback >> 16) as u8,
        (fallback >> 8) as u8,
        fallback as u8,
    ));
    Rgba { r: r as f32 / 255., g: g as f32 / 255., b: b as f32 / 255., a: a as f32 / 255. * opacity }.into()
}

fn white(a: f32) -> Hsla {
    Rgba { r: 1., g: 1., b: 1., a }.into()
}

fn green(a: f32) -> Hsla {
    Rgba { r: 0.36, g: 0.98, b: 0.47, a }.into()
}

fn keycap(label: &str, modifier: bool, cfg: &Config, op: f32) -> Div {
    let fs = cfg.key_size;
    let bg = if modifier { col(&cfg.modifier_color, 0x2b2440f0, op) } else { col(&cfg.key_color, 0x1c1c1ef0, op) };
    let border = col(&cfg.border_color, 0xffffff33, op);
    let mut d = div()
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(fs * 1.9))
        .h(px(fs * 2.0))
        .px(px(fs * 0.6))
        .text_size(px(fs))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(col(&cfg.text_color, 0xffffffff, op))
        .bg(bg)
        .child(label.to_string());
    d = match cfg.key_style {
        KeyStyle::Minimal => d.rounded(px(fs * 0.35)),
        KeyStyle::Keycap => d.rounded(px(fs * 0.3)).border_1().border_b_4().border_color(border),
        KeyStyle::Flat => d.rounded(px(fs * 0.18)).border_1().border_color(border),
        // phím trắng chữ đen, đáy dày như keycap thật (Keyviz)
        KeyStyle::Paper => d
            .rounded(px(fs * 0.3))
            .bg(white(if modifier { 0.93 * op } else { 0.98 * op }))
            .text_color(Rgba { r: 0.07, g: 0.07, b: 0.07, a: op })
            .border_1()
            .border_b_4()
            .border_color(Rgba { r: 0.1, g: 0.1, b: 0.1, a: op }),
    };
    d
}

fn group_row(g: &inputviz::Group, cfg: &Config, op: f32) -> Div {
    // 09/12: hiệu ứng xuất hiện — e chạy 0 → 1 trong anim_ms kể từ lúc tổ hợp hiện
    let e = if cfg.anim == inputviz::Anim::None || cfg.anim_ms == 0 { 1. } else { (g.born.elapsed().as_secs_f32() * 1000. / cfg.anim_ms as f32).clamp(0., 1.) };
    let ease = 1. - (1. - e).powi(3);
    let mut c2 = cfg.clone();
    let mut op = op;
    let mut dy = 0.;
    match cfg.anim {
        inputviz::Anim::Fade => op *= ease,
        inputviz::Anim::Wham => {
            // to 1,5 lần rồi đập về, nảy nhẹ
            let k = if e < 1. { 1. + 0.5 * (1. - ease) - 0.06 * (std::f32::consts::PI * e).sin() } else { 1. };
            c2.key_size *= k;
            op *= ease.max(0.2);
        }
        inputviz::Anim::Grow => {
            c2.key_size *= 0.3 + 0.7 * ease;
            op *= ease;
        }
        inputviz::Anim::Slide => {
            dy = (1. - ease) * cfg.key_size * 1.2;
            op *= ease;
        }
        inputviz::Anim::None => {}
    }
    group_row_in(g, &c2, op).relative().top(px(dy))
}

fn group_row_in(g: &inputviz::Group, cfg: &Config, op: f32) -> Div {
    let mut row = div().flex().flex_row().items_center().gap(px(cfg.key_size * 0.3));
    for (i, (label, m)) in g.keys.iter().enumerate() {
        if i > 0 && cfg.key_style == KeyStyle::Minimal {
            row = row.child(div().text_size(px(cfg.key_size * 0.8)).text_color(white(0.7 * op)).child("+"));
        }
        row = row.child(keycap(label, *m, cfg, op));
    }
    if cfg.show_press_count && g.count > 1 {
        row = row.child(
            div()
                .ml(px(cfg.key_size * 0.2))
                .text_size(px(cfg.key_size * 0.8))
                .font_weight(FontWeight::BOLD)
                .text_color(col(&cfg.text_color, 0xffffffff, op))
                .child(format!("×{}", g.count)),
        );
    }
    row
}

/// Chỉ báo chuột vẽ bằng khối bo góc (không cần ảnh): nền tròn tối + thân chuột theo kiểu + chấm xanh khi bấm.
fn mouse_widget(cfg: &Config, m: &inputviz::MouseState, now: Instant) -> Div {
    let s = cfg.mouse_size;
    let (bw, bh) = (s * 0.56, s * 0.86);
    let line = px((s / 22.).max(2.));
    let recent = |t: Instant| now.duration_since(t) < Duration::from_millis(450);
    let wheel_dir = m.wheel.filter(|w| recent(w.0)).map(|w| w.1);
    let left = m.left || (cfg.show_clicks && m.click.is_some_and(|c| recent(c.0)) && !m.right);

    let mut body = div().relative().w(px(bw)).h(px(bh)).border(line).border_color(white(0.95));
    body = match cfg.mouse_variant {
        MouseVariant::Shield => body.rounded_t(px(bw * 0.5)).rounded_b(px(bw * 0.62)).bg(Rgba { r: 0., g: 0., b: 0., a: 0.35 }),
        _ => body.rounded(px(bw * 0.5)),
    };
    // nút trái / phải (kiểu Split tô cả nửa trên; kiểu khác chỉ tô khi đang bấm)
    let half = |right: bool, on: bool| {
        let mut h = div().absolute().top_0().w(px(bw / 2.)).h(px(bh * 0.42)).when(right, |d| d.right_0()).when(!right, |d| d.left_0());
        h = if right { h.rounded_tr(px(bw * 0.5)) } else { h.rounded_tl(px(bw * 0.5)) };
        if on {
            h = h.bg(green(0.85));
        }
        if cfg.mouse_variant == MouseVariant::Split {
            h = h.border_b(line).border_color(white(0.95)).when(!right, |d| d.border_r(line));
        }
        h
    };
    body = body.child(half(false, left)).child(half(true, m.right));
    // bánh xe
    if matches!(cfg.mouse_variant, MouseVariant::Wheel | MouseVariant::Shield | MouseVariant::Split) {
        body = body.child(
            div()
                .absolute()
                .top(px(bh * 0.14))
                .left(px(bw / 2. - s / 26.))
                .w(px(s / 13.))
                .h(px(bh * 0.2))
                .rounded_full()
                .bg(if m.middle { green(1.) } else { white(0.95) }),
        );
    }
    // mũi tên cuộn
    if let Some(d) = wheel_dir {
        body = body.child(
            div()
                .absolute()
                .bottom(px(bh * 0.08))
                .w_full()
                .flex()
                .justify_center()
                .text_size(px(s * 0.34))
                .font_weight(FontWeight::BOLD)
                .text_color(green(1.))
                .child(if d > 0 { "↑" } else { "↓" }),
        );
    }
    let disc = s * 1.45;
    let mut w = div()
        .relative()
        .w(px(disc))
        .h(px(disc))
        .rounded_full()
        .bg(Rgba { r: 0., g: 0., b: 0., a: 0.45 })
        .flex()
        .items_center()
        .justify_center()
        .child(body);
    // chấm xanh kiểu ảnh tham khảo: bấm trái = góc trên-trái, phải = trên-phải
    let dot = |right: bool| {
        div()
            .absolute()
            .top(px(disc * 0.1))
            .when(!right, |d| d.left(px(disc * 0.1)))
            .when(right, |d| d.right(px(disc * 0.1)))
            .w(px(s * 0.28))
            .h(px(s * 0.28))
            .rounded_full()
            .border(px(s / 14.))
            .border_color(green(1.))
    };
    if left && cfg.show_clicks {
        w = w.child(dot(false));
    }
    if m.right && cfg.show_clicks {
        w = w.child(dot(true));
    }
    w
}

impl Render for Overlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let hp = cx.global::<Hp>();
        let st = &hp.st;
        let cfg = &st.cfg;
        let vp = window.viewport_size();
        let (vw, vh) = (f32::from(vp.width), f32::from(vp.height));

        // dải phím: các tổ hợp xếp dọc, neo theo cfg.anchor
        let mut stack = div().flex().flex_col().gap(px(cfg.key_size * 0.45));
        stack = match cfg.anchor {
            Anchor::TopLeft | Anchor::MiddleLeft | Anchor::BottomLeft => stack.items_start(),
            Anchor::TopRight | Anchor::MiddleRight | Anchor::BottomRight => stack.items_end(),
            _ => stack.items_center(),
        };
        for g in &st.groups {
            let op = st.opacity(g, now);
            if op > 0.01 {
                stack = stack.child(group_row(g, cfg, op));
            }
        }
        let (mx, my) = (cfg.margin_x, cfg.margin_y);
        let mut keys = div().absolute().flex().w(px(vw - 2. * mx)).h(px(vh - 2. * my)).left(px(mx)).top(px(my));
        keys = match cfg.anchor {
            Anchor::TopLeft => keys.items_start().justify_start(),
            Anchor::TopCenter => keys.items_start().justify_center(),
            Anchor::TopRight => keys.items_start().justify_end(),
            Anchor::MiddleLeft => keys.items_center().justify_start(),
            Anchor::Center => keys.items_center().justify_center(),
            Anchor::MiddleRight => keys.items_center().justify_end(),
            Anchor::BottomLeft => keys.items_end().justify_start(),
            Anchor::BottomCenter => keys.items_end().justify_center(),
            Anchor::BottomRight => keys.items_end().justify_end(),
        };
        let mut root = div().size_full().relative().child(keys.child(stack));

        if cfg.show_mouse {
            if let Some((l, t, _, _, s)) = hp.mon {
                let (ox, oy) = cfg.offset();
                let disc = cfg.mouse_size * 1.45;
                let x = (st.mouse.x - l) as f32 / s + ox - disc / 2.;
                let y = (st.mouse.y - t) as f32 / s + oy - disc / 2.;
                root = root.child(div().absolute().left(px(x)).top(px(y)).child(mouse_widget(cfg, &st.mouse, now)));
            }
        }
        root
    }
}

/// Kiểm tra bấm xuyên: cửa sổ dưới điểm giữa màn có phải lớp phủ không (WindowFromPoint bỏ qua cửa sổ
/// WS_EX_TRANSPARENT | WS_EX_LAYERED → đúng thì KHÔNG phải lớp phủ).
pub fn self_check(cx: &mut App) -> Option<bool> {
    let w = cx.global::<Hp>().win?;
    let (l, t, r, b, _) = cx.global::<Hp>().mon?;
    let mut ours = None;
    let _ = w.update(cx, |_, window, _| ours = sys::hwnd_of(window));
    let ours = ours?;
    let under = unsafe { WindowFromPoint(POINT { x: (l + r) / 2, y: (t + b) / 2 }) };
    Some(under != ours)
}

/// `--hien-phim-thu`: bật lớp phủ (không lưu cấu hình), giả lập Ctrl+Shift+S + bấm chuột trái, ghi kết quả kiểm tra
/// bấm xuyên + CPU lúc đứng yên vào khay.log, giữ 25 s để chụp màn hình rồi thoát.
pub fn self_test(cx: &mut App, tx: async_channel::Sender<In>) {
    cx.spawn(async move |cx| {
        let wait = |ms| cx.background_executor().timer(Duration::from_millis(ms));
        wait(500).await;
        cx.update(|cx| {
            cx.global_mut::<Hp>().st.cfg.enabled = true;
            start(cx, &tx);
        });
        wait(1500).await;
        let ok = cx.update(|cx| self_check(cx));
        log(format!("hienphim thu: bam xuyen = {ok:?} (Some(true) = dung)"));
        cx.update(|cx| {
            let (x, y) = sys::cursor();
            for e in [
                Ev::Key { vk: 0xA2, down: true, injected: false },
                Ev::Key { vk: 0xA0, down: true, injected: false },
                Ev::Key { vk: 0x53, down: true, injected: false },
                Ev::Key { vk: 0x53, down: false, injected: false },
                Ev::Button { button: inputviz::Button::Left, down: true, x, y },
            ] {
                cx.global_mut::<Hp>().st.apply(e, Instant::now()); // bỏ qua dọn phím kẹt: phím giả không có thật
            }
            redraw(cx);
            tick(cx);
        });
        wait(4000).await;
        let (c0, w0) = (sys::cpu_time(), Instant::now());
        wait(10_000).await;
        let c = sys::cpu_pct(c0, w0);
        log(format!("hienphim thu: CPU 10 s (giu Ctrl+Shift, chuot trai) {:.2} % / {:.3} % ca may", c.0, c.1));
        wait(9_000).await;
        cx.update(|cx| {
            stop(cx);
            cx.quit();
        });
    })
    .detach();
}

/// Hệ điều hành có đang thấy phím `vk` (đã gộp trái/phải) được giữ không.
fn key_down(vk: u16) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let d = |v: u16| unsafe { GetAsyncKeyState(v as i32) } as u16 & 0x8000 != 0;
    if vk == 0x5B { d(0x5B) || d(0x5C) } else { d(vk) }
}
