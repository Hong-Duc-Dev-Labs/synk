#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! GĐ 0 — bài thử rủi ro GPUI trên Windows cho S.ynk (docs\ke-hoach-rust-gpui.md).
//!
//! Chạy:  gd0            → icon khay + cửa sổ thử (màn chấm 2 Hz, chữ Be Vietnam Pro, ô nhập thử Unikey, Mica).
//!                         Bấm icon khay = đóng / mở lại cửa sổ (đo thời gian mở, RAM khi chỉ còn khay).
//!        gd0 overlay    → lớp phủ trong suốt toàn màn, luôn trên cùng, ẩn khỏi ảnh chụp (WDA_EXCLUDEFROMCAPTURE). Esc = thoát.
//! Nhật ký: %LOCALAPPDATA%\S.ynk-rs\gd0.log

use std::{
    io::Write as _,
    sync::{mpsc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::*;
use gpui_kit::prelude::FluentBuilder as _;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
    Foundation::HWND,
    System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX},
        Threading::GetCurrentProcess,
    },
    UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, SetWindowPos, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, WDA_EXCLUDEFROMCAPTURE,
    },
};

// ---------- chủ đề B (app/src/lib/theme.ts) ----------
const BG: u32 = 0x0d0d0f;
const S1: u32 = 0x151517;
const S2: u32 = 0x1e1e21;
const LINE: u32 = 0x26262a;
const T1: u32 = 0xf3f3f6;
const T2: u32 = 0xa3a3ad;
const OK: u32 = 0xd7f36b;
const DOT_OFF: u32 = 0x1f1f23;
const LCD_BG: u32 = 0x111113;
const PITCH: f32 = 7.0;

// ---------- nhật ký ----------
static LOG: OnceLock<Mutex<std::fs::File>> = OnceLock::new();
fn log(msg: impl AsRef<str>) {
    let line = format!("{} {}\n", chrono_now(), msg.as_ref());
    eprint!("{line}");
    if let Some(f) = LOG.get() {
        let _ = f.lock().unwrap().write_all(line.as_bytes());
    }
}
fn chrono_now() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    format!("{}.{:03}", t.as_secs(), t.subsec_millis())
}
fn init_log() {
    let dir = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join("S.ynk-rs");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("gd0.log")) {
        let _ = LOG.set(Mutex::new(f));
    }
}

/// (private MB, working set MB) của chính tiến trình.
fn mem_mb() -> (f64, f64) {
    unsafe {
        let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
        let ok = GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        );
        if ok.is_err() {
            return (0.0, 0.0);
        }
        (c.PrivateUsage as f64 / 1048576.0, c.WorkingSetSize as f64 / 1048576.0)
    }
}

fn hwnd_of(window: &Window) -> Option<HWND> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut _)),
        _ => None,
    }
}

// ---------- màn chấm sáng ----------
/// Chữ số 3×5 (giống kiểu chữ số chấm của lcd.ts, bản rút gọn cho bài thử).
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7], [2, 6, 2, 2, 7], [7, 1, 7, 4, 7], [7, 1, 7, 1, 7], [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7], [7, 4, 7, 5, 7], [7, 1, 1, 1, 1], [7, 5, 7, 5, 7], [7, 5, 7, 1, 7],
];

fn lcd(value: u32, history: Vec<f32>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            window.paint_quad(quad(b, px(8.), rgb(LCD_BG), px(0.), transparent_black(), BorderStyle::default()));
            let w: f32 = b.size.width.into();
            let h: f32 = b.size.height.into();
            let cols = ((w - 8.0) / PITCH).floor().max(0.0) as i32;
            let rows = ((h - 8.0) / PITCH).floor().max(0.0) as i32;
            let ox = (w - cols as f32 * PITCH) / 2.0 + PITCH / 2.0;
            let oy = (h - rows as f32 * PITCH) / 2.0 + PITCH / 2.0;
            // chấm sáng: số bên trái (×2 phóng to), đồ thị cột bên phải
            let mut lit = std::collections::HashSet::new();
            let s = value.to_string();
            let mut cx0 = 2;
            for ch in s.chars() {
                let d = ch.to_digit(10).unwrap_or(0) as usize;
                for (r, bits) in DIGITS[d].iter().enumerate() {
                    for c in 0..3 {
                        if bits & (4 >> c) != 0 {
                            for dy in 0..2 {
                                for dx in 0..2 {
                                    lit.insert((cx0 + c * 2 + dx, 2 + r as i32 * 2 + dy));
                                }
                            }
                        }
                    }
                }
                cx0 += 8;
            }
            let chart_from = cx0 + 2;
            let n = (cols - chart_from).max(0) as usize;
            let hist = &history[history.len().saturating_sub(n)..];
            for (i, v) in hist.iter().enumerate() {
                let hgt = ((v / 100.0) * rows as f32).round() as i32;
                for r in 0..hgt {
                    lit.insert((chart_from + (n - hist.len()) as i32 + i as i32, rows - 1 - r));
                }
            }
            let rad = PITCH * 0.31;
            for r in 0..rows {
                for c in 0..cols {
                    let on = lit.contains(&(c, r));
                    let rr = if on { rad * 1.12 } else { rad };
                    let x = f32::from(b.origin.x) + ox + c as f32 * PITCH;
                    let y = f32::from(b.origin.y) + oy + r as f32 * PITCH;
                    let db = Bounds::new(point(px(x - rr), px(y - rr)), size(px(rr * 2.0), px(rr * 2.0)));
                    let col = if on { rgb(OK) } else { rgb(DOT_OFF) };
                    window.paint_quad(quad(db, px(rr), col, px(0.), transparent_black(), BorderStyle::default()));
                }
            }
        },
    )
    .w_full()
    .h(px(84.))
}

// ---------- cửa sổ thử ----------
struct Probe {
    sys: sysinfo::System,
    cpu: f32,
    history: Vec<f32>,
    renders: u64,
    opened_at: Instant,
    first_frame_logged: bool,
    input: Entity<InputState>,
    _tick: Task<()>,
}

impl Probe {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        window.set_window_title("S.ynk GĐ0");
        let input = cx.new(|cx| InputState::new(window, cx));
        let tick = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(500)).await;
            if this
                .update(cx, |p, cx| {
                    p.sys.refresh_cpu_usage();
                    p.cpu = p.sys.global_cpu_usage();
                    p.history.push(p.cpu);
                    if p.history.len() > 200 {
                        p.history.remove(0);
                    }
                    cx.notify();
                })
                .is_err()
            {
                break;
            }
        });
        let mut sys = sysinfo::System::new();
        sys.refresh_cpu_usage();
        Self {
            sys,
            cpu: 0.0,
            history: Vec::new(),
            renders: 0,
            opened_at: OPEN_REQ.lock().unwrap().take().unwrap_or(*T_START.get().unwrap()),
            first_frame_logged: false,
            input,
            _tick: tick,
        }
    }
}

static OPEN_REQ: Mutex<Option<Instant>> = Mutex::new(None);
static T_START: OnceLock<Instant> = OnceLock::new();
static USE_INPUT: OnceLock<bool> = OnceLock::new();

impl Render for Probe {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.renders += 1;
        if !self.first_frame_logged {
            self.first_frame_logged = true;
            let (pv, ws) = mem_mb();
            log(format!("mo cua so -> khung dau: {} ms | private {pv:.1} MB | ws {ws:.1} MB", self.opened_at.elapsed().as_millis()));
        }
        let (pv, ws) = mem_mb();
        if self.renders % 20 == 0 {
            log(format!("render #{} | private {:.1} MB | working set {:.1} MB | CPU may {:.0}%", self.renders, pv, ws, self.cpu));
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(10.))
            .bg(rgba(BG << 8 | 0xe6)) // hơi trong để thấy Mica
            .text_color(rgb(T1))
            .font_family("Be Vietnam Pro")
            .text_size(px(11.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(10.))
                    .rounded(px(18.))
                    .bg(rgb(S1))
                    .border_1()
                    .border_color(rgb(LINE))
                    .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child("CPU — màn chấm sáng 2 Hz"))
                    .child(lcd(self.cpu.round() as u32, self.history.clone()))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_color(rgb(T2))
                            .child(format!("Private {pv:.1} MB · Working set {ws:.1} MB"))
                            .child(format!("render #{}", self.renders)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(10.))
                    .rounded(px(18.))
                    .bg(rgb(S2))
                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child("Gõ thử tiếng Việt (Unikey / EVKey)"))
                    .child(div().text_color(rgb(T2)).child("Thử: Tháo ổ an toàn — Đường dẫn — Nguyễn Ỷ Ữ ặ ẫ"))
                    .when(*USE_INPUT.get().unwrap_or(&true), |d| d.child(Input::new(&self.input))),
            )
            .child(
                div()
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(rgb(OK))
                    .text_color(rgb(0x111111))
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Nút chính 32 px — bấm icon khay để đóng / mở"),
            )
    }
}

fn open_probe(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(420.), px(380.)), cx);
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some("S.ynk GĐ0".into()), appears_transparent: false, traffic_light_position: None }),
        window_background: WindowBackgroundAppearance::MicaBackdrop,
        ..Default::default()
    };
    gpui_kit::open_window(opts, cx, |window, cx| cx.new(|cx| Probe::new(window, cx))).detach_and_log_err(cx);
}

// ---------- lớp phủ ----------
struct Overlay {
    focus: FocusHandle,
    opened_at: Instant,
    logged: bool,
}

impl Render for Overlay {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if !self.logged {
            self.logged = true;
            if let Some(h) = hwnd_of(window) {
                unsafe {
                    let a = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
                    let t = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                    log(format!("overlay hwnd ok | WDA_EXCLUDEFROMCAPTURE {:?} | TOPMOST {:?}", a.is_ok(), t.is_ok()));
                }
            } else {
                log("overlay: KHONG lay duoc HWND");
            }
            let (pv, ws) = mem_mb();
            log(format!("overlay khung dau {} ms | private {pv:.1} MB | ws {ws:.1} MB", self.opened_at.elapsed().as_millis()));
            window.focus(&self.focus, _cx);
        }
        div()
            .track_focus(&self.focus)
            .on_key_down(|e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    cx.quit();
                }
            })
            .size_full()
            .bg(rgba(0x0000_0059)) // phủ tối 35 %
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .px(px(16.))
                    .py(px(10.))
                    .rounded_full()
                    .bg(rgb(S2))
                    .text_color(rgb(T1))
                    .font_family("Be Vietnam Pro")
                    .text_size(px(13.))
                    .child("Lớp phủ trong suốt — Win+Shift+S thử chụp: lớp này phải KHÔNG có trong ảnh. Esc = thoát"),
            )
    }
}

fn open_overlay(cx: &mut App) {
    let Some(d) = cx.primary_display() else {
        log("khong co man hinh");
        return;
    };
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(d.bounds())),
        titlebar: None,
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        is_movable: false,
        is_resizable: false,
        focus: true,
        ..Default::default()
    };
    let t0 = Instant::now();
    gpui_kit::open_window(opts, cx, move |_, cx| cx.new(|cx| Overlay { focus: cx.focus_handle(), opened_at: t0, logged: false }))
        .detach_and_log_err(cx);
}

// ---------- khay ----------
fn tray_icon_rgba() -> Vec<u8> {
    // tròn chanh 32×32 trên nền trong
    let mut v = vec![0u8; 32 * 32 * 4];
    for y in 0..32 {
        for x in 0..32 {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            if dx * dx + dy * dy < 14.0 * 14.0 {
                let i = (y * 32 + x) * 4;
                v[i..i + 4].copy_from_slice(&[0xd7, 0xf3, 0x6b, 0xff]);
            }
        }
    }
    v
}

fn load_fonts(cx: &mut App) {
    let fonts: Vec<std::borrow::Cow<'static, [u8]>> = vec![
        std::borrow::Cow::Borrowed(include_bytes!("../../../mock-ui/src/fonts/BeVietnamPro-Regular.ttf")),
        std::borrow::Cow::Borrowed(include_bytes!("../../../mock-ui/src/fonts/BeVietnamPro-SemiBold.ttf")),
    ];
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        log(format!("nap font loi: {e}"));
    }
}

fn main() {
    init_log();
    let t_start = *T_START.get_or_init(Instant::now);
    let mode = std::env::args().nth(1).unwrap_or_default();
    log(format!("=== gd0 khoi dong, che do '{}' ===", if mode.is_empty() { "cua so + khay" } else { &mode }));

    let stage = move |name: &str| {
        let (pv, ws) = mem_mb();
        log(format!("[{:>5} ms] {name}: private {pv:.1} MB | ws {ws:.1} MB", t_start.elapsed().as_millis()));
    };
    stage("truoc application()");
    let app = gpui_kit::application();
    stage("sau application()");
    app.with_assets(gpui_kit::assets::Assets).run(move |cx| {
        stage("vao run()");
        cx.set_quit_mode(QuitMode::Explicit);
        let init = std::env::var("GD0_INIT").unwrap_or_else(|_| "kit".into());
        match init.as_str() {
            "bare" => {}
            "base" => gpui_kit::base::init(cx),
            _ => gpui_kit::init(cx),
        }
        let _ = USE_INPUT.set(init == "kit");
        stage(&format!("sau init '{init}'"));
        load_fonts(cx);
        stage("sau nap font");

        if mode == "overlay" {
            open_overlay(cx);
            return;
        }

        // icon khay: sự kiện đến trên luồng giao diện (vòng GetMessageW của GPUI), chuyển qua kênh
        let (txc, rxc) = mpsc::channel::<Instant>();
        tray_icon::TrayIconEvent::set_event_handler(Some(move |e: tray_icon::TrayIconEvent| {
            if let tray_icon::TrayIconEvent::Click {
                button: tray_icon::MouseButton::Left,
                button_state: tray_icon::MouseButtonState::Up,
                ..
            } = e
            {
                let _ = txc.send(Instant::now());
            }
        }));
        let tray = tray_icon::TrayIconBuilder::new()
            .with_icon(tray_icon::Icon::from_rgba(tray_icon_rgba(), 32, 32).expect("icon"))
            .with_tooltip("S.ynk GĐ0 — bấm để đóng / mở cửa sổ")
            .build();
        match &tray {
            Ok(_) => log("icon khay: OK"),
            Err(e) => log(format!("icon khay LOI: {e}")),
        }
        // giữ icon sống suốt đời app
        std::mem::forget(tray);

        open_probe(cx);

        // GD0_REOPEN=1: tự đóng rồi mở lại 3 lần (giả lập bấm icon khay) để đo thời gian mở trong tiến trình đang chạy
        if std::env::var("GD0_REOPEN").is_ok() {
            cx.spawn(async move |cx| {
                for _ in 0..3 {
                    cx.background_executor().timer(Duration::from_secs(3)).await;
                    let _ = cx.update(|cx| {
                        for w in cx.windows() {
                            let _ = w.update(cx, |_, window, _| window.remove_window());
                        }
                    });
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                    let _ = cx.update(|cx| {
                        *OPEN_REQ.lock().unwrap() = Some(Instant::now());
                        open_probe(cx);
                    });
                }
            })
            .detach();
        }

        // bài thử: hỏi kênh 30 lần/giây (bản thật sẽ đánh thức bằng thông điệp, không hỏi vòng)
        cx.spawn(async move |cx| loop {
            cx.background_executor().timer(Duration::from_millis(33)).await;
            while let Ok(t) = rxc.try_recv() {
                let _ = cx.update(|cx| {
                    let wins = cx.windows();
                    if wins.is_empty() {
                        *OPEN_REQ.lock().unwrap() = Some(t);
                        open_probe(cx);
                    } else {
                        for w in wins {
                            let _ = w.update(cx, |_, window, _| window.remove_window());
                        }
                        let c = cx.background_executor().clone();
                        cx.spawn(async move |_| {
                            c.timer(Duration::from_secs(3)).await;
                            let (pv, ws) = mem_mb();
                            log(format!("chi con khay (sau 3 s): private {pv:.1} MB | working set {ws:.1} MB"));
                        })
                        .detach();
                    }
                });
            }
        })
        .detach();
    });
}
