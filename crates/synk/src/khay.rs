//! Cửa sổ khay (flyout) bản GPUI — thay khay.rs của Tauri (kế hoạch mục 2.5: không tạo sẵn, mở mới mỗi lần bấm).
//! - Bấm icon: chưa mở → mở neo góc dưới phải vùng làm việc của màn có icon (cách 12 px); đang mở → đóng.
//! - Mất focus (bấm ra ngoài) → đóng. Ân hạn 350 ms ngay sau khi mở (Windows hay giật focus) → giành lại.
//!   Vừa tự đóng vì bấm vào icon → cú bấm đó không mở lại (300 ms).
//! - Kéo tay nắm góc trên-trái: góc dưới phải đứng yên, cỡ trong [240…560] × [250…], nhớ vào ui.json.
//! - Đang hiện: vẽ lại 30 hình/giây (sóng trượt giữa 2 nhịp như lcdAction.ts), quét app giữ ổ mỗi 4 s.
//!   Đóng: huỷ cửa sổ, 3 s sau trả bớt RAM (EmptyWorkingSet).
//! Nhật ký đo: %LOCALAPPDATA%\S.ynk-rs\khay.log ("hien … ms" = từ lúc bấm tới khung hình đầu).

use std::time::{Duration, Instant};

use gpui_kit::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER};

use crate::cfg::{self, Cfg};
use crate::model::{model, Model};
use crate::sys::{self, log};
use synk_ui::screens::tray::{need_h, Hold, HoldAct, Phase, Tray, View};
use synk_ui::screens::tray_shots::{self, Act as ShotAct};

const GRACE: Duration = Duration::from_millis(350);
const REOPEN_GUARD: Duration = Duration::from_millis(300);
const MARGIN: f32 = 12.;
const FRAME: Duration = Duration::from_millis(33);
/// bấm lần hai trong khoảng này mới buộc tắt app
const ARM: Duration = Duration::from_secs(4);

pub struct CfgG(pub Cfg);
impl Global for CfgG {}

/// Trạng thái khay ở cấp app.
pub struct Khay {
    win: Option<WindowHandle<TrayWin>>,
    /// đang chờ open_window (bất đồng bộ) — bấm thêm lúc này bỏ qua
    opening: bool,
    hidden_at: Instant,
    opens: u32,
    /// độ lệch GPUI đặt sai (px vật lý) học được ở lần mở trước → bù vào toạ độ lần sau (khỏi giật sau khung đầu)
    fix: (i32, i32),
    /// capture to show large as soon as the tray opens
    want_view: Option<SharedString>,
}
impl Global for Khay {}
impl Default for Khay {
    fn default() -> Self {
        Self { win: None, opening: false, hidden_at: Instant::now() - Duration::from_secs(5), opens: 0, fix: (0, 0), want_view: None }
    }
}

pub fn is_open(cx: &App) -> bool {
    cx.try_global::<Khay>().is_some_and(|k| k.win.is_some())
}

/// Bấm trái icon khay (lúc thả chuột). `pt` = toạ độ bấm (px vật lý), `t0` = lúc nhận sự kiện.
pub fn toggle(cx: &mut App, pt: Option<(i32, i32)>, t0: Instant) {
    if is_open(cx) {
        close(cx, "bam icon");
        return;
    }
    if cx.default_global::<Khay>().opening {
        return;
    }
    if cx.default_global::<Khay>().hidden_at.elapsed() < REOPEN_GUARD {
        return; // vừa tự đóng vì mất focus do chính cú bấm vào icon này → coi như bấm để đóng
    }
    open(cx, pt, t0);
}

pub fn close(cx: &mut App, why: &str) {
    let Some(h) = cx.default_global::<Khay>().win.clone() else { return };
    closed(cx, why);
    // Buttons inside the tray call this while their own window is being updated, where `h.update` fails: remove it one step later.
    cx.defer(move |cx| {
        let _ = h.update(cx, |_, window, _| window.remove_window());
    });
}

/// Cửa sổ đã gỡ (bởi [`close`] hoặc tự gỡ trong lúc đang cập nhật chính nó): ghi nhận + hẹn trả RAM.
fn closed(cx: &mut App, why: &str) {
    let k = cx.default_global::<Khay>();
    k.win = None;
    k.hidden_at = Instant::now();
    log(format!("an ({why})"));
    crate::ganday::unload(cx);
    // 3 s sau còn đóng → trả bớt RAM, ghi số đo
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_secs(3)).await;
        cx.update(|cx| {
            if !is_open(cx) {
                let (pv, ws) = sys::mem_mb();
                sys::trim();
                let (pv2, ws2) = sys::mem_mb();
                log(format!("chi con khay: private {pv:.1} MB | ws {ws:.1} MB → sau EmptyWorkingSet: private {pv2:.1} | ws {ws2:.1} MB"));
            }
        });
    })
    .detach();
}

/// Visible area of the open tray in physical pixels.
pub fn rect(cx: &mut App) -> Option<windows::Win32::Foundation::RECT> {
    let h = cx.default_global::<Khay>().win.clone()?;
    h.update(cx, |_, window, _| sys::hwnd_of(window).and_then(sys::client_and_window_rect).map(|(c, _)| c)).ok().flatten()
}

/// Open the tray (if needed) with one capture shown large.
pub fn show_preview(cx: &mut App, path: String) {
    let key: SharedString = path.into();
    if let Some(h) = cx.default_global::<Khay>().win.clone() {
        let _ = h.update(cx, |t, window, cx| {
            t.view = Some(key);
            t.menu = None;
            if let Some(hw) = sys::hwnd_of(window) {
                sys::force_front(hw);
            }
            cx.notify();
        });
        return;
    }
    cx.default_global::<Khay>().want_view = Some(key);
    if !cx.default_global::<Khay>().opening {
        open(cx, None, Instant::now());
    }
}

pub fn open(cx: &mut App, pt: Option<(i32, i32)>, t0: Instant) {
    let (w, h) = cx.global::<CfgG>().0.tray_size();
    let fix = cx.default_global::<Khay>().fix;
    let mon = sys::monitor_at(pt);
    let (display_id, origin) = match &mon {
        Some(m) => {
            let s = m.scale;
            let did = cx
                .displays()
                .into_iter()
                .find(|d| {
                    let o = d.bounds().origin;
                    (f32::from(o.x) - m.full.left as f32 / s).abs() < 2. && (f32::from(o.y) - m.full.top as f32 / s).abs() < 2.
                })
                .map(|d| d.id());
            if did.is_none() {
                log("khong khop man hinh GPUI voi man co icon → dat lai vi tri sau khi mo");
            }
            let x = m.work.right as f32 / s - w - MARGIN + fix.0 as f32 / s;
            let y = m.work.bottom as f32 / s - h - MARGIN + fix.1 as f32 / s;
            (did, point(px(x), px(y)))
        }
        None => (None, point(px(100.), px(100.))),
    };
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds { origin, size: size(px(w), px(h)) })),
        titlebar: None,
        kind: WindowKind::PopUp, // WS_EX_TOOLWINDOW | WS_EX_TOPMOST: không có nút thanh tác vụ, luôn trên cùng
        window_background: WindowBackgroundAppearance::Transparent,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        focus: true,
        show: true,
        display_id,
        ..Default::default()
    };
    let n = {
        let k = cx.default_global::<Khay>();
        k.opens += 1;
        k.opens
    };
    cx.default_global::<Khay>().opening = true;
    // GPUI bản này mở cửa sổ bất đồng bộ (open_window trả Task) → chờ rồi ghi nhận
    let task = cx.open_window(opts, move |window, cx| cx.new(|cx| TrayWin::new(window, cx, t0, n)));
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| {
            cx.default_global::<Khay>().opening = false;
            match r {
                Ok(handle) => {
                    cx.default_global::<Khay>().win = Some(handle);
                    let _ = handle.update(cx, |_, window, _| {
                        // 1.0.9: tắt bo góc + bóng vuông của DWM — khay tự bo 24 px; trước đây góc hiện lớp mờ của Windows đè lên
                        if let Some(hw) = sys::hwnd_of(window) {
                            sys::flat_corners(hw);
                            sys::round_region(hw, 24., window.scale_factor());
                        }
                        if let (Some(hw), Some(m)) = (sys::hwnd_of(window), &mon) {
                            let d = snap_corner(hw, m);
                            sys::force_front(hw);
                            d
                        } else {
                            (0, 0)
                        }
                    })
                    .map(|d| {
                        let k = cx.default_global::<Khay>();
                        k.fix = (k.fix.0 + d.0, k.fix.1 + d.1);
                    });
                    // asked for while the window was still being created
                    if let Some(k) = cx.default_global::<Khay>().want_view.take() {
                        let _ = handle.update(cx, |t, _, cx| {
                            t.view = Some(k);
                            cx.notify();
                        });
                    }
                    log(format!("mo #{n}: open_window xong {} ms", t0.elapsed().as_millis()));
                }
                Err(e) => log(format!("mo khay LOI: {e}")),
            }
        });
    })
    .detach();
}

/// Đảm bảo góc dưới phải VÙNG VẼ (client) đúng chỗ (px vật lý). Cửa sổ PopUp của GPUI có khung ẩn (style 0 = WS_OVERLAPPED
/// → Windows thêm khung, GPUI cắt bằng WM_NCCALCSIZE) nên GetWindowRect lớn hơn phần thấy được → so bằng client.
fn snap_corner(hw: HWND, m: &sys::Mon) -> (i32, i32) {
    let Some((cr, wr)) = sys::client_and_window_rect(hw) else { return (0, 0) };
    let mg = (MARGIN * m.scale).round() as i32;
    let (dx, dy) = (m.work.right - mg - cr.right, m.work.bottom - mg - cr.bottom);
    log(format!(
        "vi tri: client ({},{})-({},{}) | window ({},{})-({},{}) | lech {dx},{dy} | scale {}",
        cr.left, cr.top, cr.right, cr.bottom, wr.left, wr.top, wr.right, wr.bottom, m.scale
    ));
    if dx != 0 || dy != 0 {
        unsafe {
            let _ = SetWindowPos(hw, None, wr.left + dx, wr.top + dy, 0, 0, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE);
        }
    }
    (dx, dy)
}

// ---------------------------------------------------------------- cửa sổ

pub struct TrayWin {
    t0: Instant,
    n: u32,
    shown_at: Instant,
    first: bool,
    grip_hover: bool,
    dragging: bool,
    /// 1.0.13: quãng đang kéo nút trượt tháo (px)
    ej_drag: f32,
    hold_open: bool,
    /// app đang chờ bấm lần hai để buộc tắt, và lúc bấm lần đầu
    armed: Option<(SharedString, Instant)>,
    /// chiều cao đã đặt lần gần nhất (px)
    fit_h: f32,
    /// recent captures: open context menu, item shown large, delete pressed once
    menu: Option<(SharedString, Point<Pixels>)>,
    view: Option<SharedString>,
    armed_del: Option<(SharedString, Instant)>,
    focus: FocusHandle,
    _tasks: Vec<Task<()>>,
    _subs: Vec<Subscription>,
}

impl TrayWin {
    fn new(window: &mut Window, cx: &mut Context<Self>, t0: Instant, n: u32) -> Self {
        window.set_window_title("S.ynk · khay");
        crate::ganday::opened(cx);
        let view = cx.default_global::<Khay>().want_view.take();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // bấm ra ngoài → đóng
        let act = cx.observe_window_activation(window, |this, window, cx| {
            let shooting = std::env::args().any(|a| a == "--chup"); // tự chụp: không đóng khi mất tiêu điểm
            if window.is_window_active() || this.dragging || shooting {
                return;
            }
            if this.shown_at.elapsed() < GRACE {
                log("mat focus gia → giu khay, gianh lai focus");
                if let Some(h) = sys::hwnd_of(window) {
                    sys::force_front(h);
                }
                return;
            }
            window.remove_window(); // đang ở trong cập nhật của chính cửa sổ → gỡ trực tiếp, không qua handle
            closed(cx, "mat focus");
        });
        // vẽ lại 30 hình/giây khi đang hiện (sóng trượt giữa 2 nhịp số liệu)
        let anim = cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(FRAME).await;
            if this
                .update_in(cx, |t, window, cx| {
                    t.fit(window, cx);
                    cx.notify()
                })
                .is_err()
            {
                break;
            }
        });
        // quét app giữ ổ: 0,8 s sau khi mở rồi mỗi 4 s (eject.svelte.ts startEject)
        let scan = cx.spawn_in(window, async move |this, cx| {
            let mut wait = Duration::from_millis(800);
            loop {
                cx.background_executor().timer(wait).await;
                wait = Duration::from_secs(4);
                let alive = this
                    .update(cx, |_, cx| {
                        let m = model(cx);
                        if m.st.phase == Phase::Live {
                            if let Some(l) = m.target {
                                synk_core::eject::ej_scan(l.to_string());
                            }
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        });
        Self { t0, n, shown_at: Instant::now(), first: true, grip_hover: false, dragging: false, ej_drag: 0., hold_open: false, armed: None, fit_h: 0., menu: None, view, armed_del: None, focus, _tasks: vec![anim, scan], _subs: vec![act] }
    }

    fn hold(&self, cx: &App) -> Hold {
        let (apps, tools) = crate::chinh::holders(model(cx));
        let armed = self.armed.as_ref().filter(|(_, at)| at.elapsed() < ARM).map(|(id, _)| id.clone());
        Hold { open: self.hold_open, apps, tools, armed }
    }

    /// Khay cao đủ cho số hàng đang có (thiết bị, app giữ ổ), góc dưới phải đứng yên; không thấp hơn cỡ người dùng đã kéo.
    fn fit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dragging {
            return;
        }
        let devs = crate::thietbi::home_devs(cx, false).len();
        let m = model(cx);
        let hold = if m.st.phase == Phase::Live { self.hold(cx) } else { Hold::default() };
        let recent = tray_shots::height(f32::from(window.viewport_size().width));
        let want = need_h(devs, &hold, m.st.phase == Phase::Done, recent).max(cx.global::<CfgG>().0.tray_size().1).ceil();
        if (want - self.fit_h).abs() < 0.5 {
            return;
        }
        self.fit_h = want;
        let Some(hw) = sys::hwnd_of(window) else { return };
        let Some((cr, _)) = sys::client_and_window_rect(hw) else { return };
        let s = window.scale_factor();
        let top = sys::monitor_at(Some(((cr.left + cr.right) / 2, (cr.top + cr.bottom) / 2))).map_or(0, |m| m.work.top);
        let h = ((want * s).round() as i32).min(cr.bottom - top - (MARGIN * s) as i32);
        let grow = h - (cr.bottom - cr.top);
        if grow != 0 {
            let hwi = hw.0 as isize;
            // SetWindowPos calls straight back into GPUI: from a task of its own, so the app is not borrowed and
            // the new size is not dropped (`cx.defer` still runs inside an update).
            cx.spawn(async move |_, _| unsafe {
                let hw = HWND(hwi as *mut _);
                // read the position again: it may have been moved since this was decided
                let Some((cr, wr)) = sys::client_and_window_rect(hw) else { return };
                let grow = h - (cr.bottom - cr.top);
                let _ = SetWindowPos(hw, None, wr.left, wr.top - grow, wr.right - wr.left, wr.bottom - wr.top + grow, SWP_NOZORDER | SWP_NOACTIVATE);
                sys::round_region(hw, 24., s);
            })
            .detach();
        }
    }

    /// the item whose delete button is in front of the user
    fn delete_armed(&self) -> bool {
        let target = self.menu.as_ref().map(|m| &m.0).or(self.view.as_ref());
        self.armed_del.as_ref().is_some_and(|(k, at)| Some(k) == target && at.elapsed() < ARM)
    }

    fn on_shot(&mut self, a: ShotAct, cx: &mut Context<Self>) {
        let armed = self.armed_del.take();
        match a {
            ShotAct::Copy(k) => {
                self.menu = None;
                crate::ganday::copy(cx, k.to_string());
            }
            ShotAct::Menu(k, at) => self.menu = Some((k, at)),
            ShotAct::CloseMenu => self.menu = None,
            ShotAct::View(k) => {
                self.menu = None;
                self.view = Some(k);
            }
            ShotAct::CloseView => self.view = None,
            ShotAct::Open(k) => {
                self.menu = None;
                // the shell may pump messages: call it outside any app update
                cx.spawn(async move |_, cx| {
                    if let Err(e) = synk_core::capture::open_file(&k) {
                        cx.update(|cx| crate::ganday::announce(cx, k.to_string(), e));
                    }
                })
                .detach();
            }
            ShotAct::Reveal(k) => {
                self.menu = None;
                cx.spawn(async move |_, cx| {
                    if let Err(e) = synk_core::capture::reveal(&k) {
                        cx.update(|cx| crate::ganday::announce(cx, k.to_string(), e));
                    }
                })
                .detach();
            }
            ShotAct::Delete(k) => {
                if armed.is_some_and(|(x, at)| x == k && at.elapsed() < ARM) {
                    log("khay: chuyen anh / video vao thung rac");
                    self.menu = None;
                    self.view = None;
                    crate::ganday::delete(cx, k.to_string());
                } else {
                    self.armed_del = Some((k, Instant::now()));
                }
            }
            ShotAct::All => cx.defer(|cx| {
                crate::chinh::open(cx);
                crate::chinh::go_tab(cx, "cap");
            }),
        }
        cx.notify();
    }

    fn on_hold(&mut self, a: HoldAct, cx: &mut Context<Self>) {
        let Some(l) = model(cx).target.map(|l| l.to_string()) else { return };
        let armed = self.armed.take();
        match a {
            HoldAct::Toggle => self.hold_open = !self.hold_open,
            HoldAct::KillTools => {
                log("khay: tat tien trinh nen giu o");
                synk_core::eject::ej_kill_tools(l);
            }
            HoldAct::CloseAll => {
                log("khay: dong het app giu o");
                synk_core::eject::ej_kill_tools(l.clone());
                // app chủ (Claude, VS Code…) đóng lịch sự chỉ thu xuống khay → để người dùng tự bấm Thoát hẳn
                for b in model(cx).ej.blockers.iter().filter(|b| !b.stuck && !b.closing && !matches!(b.h.kind, "tool" | "bg" | "host")) {
                    synk_core::eject::ej_close(l.clone(), b.h.pid);
                }
                self.hold_open = true;
            }
            HoldAct::Close(id) => {
                if let Ok(pid) = id.parse() {
                    log(format!("khay: dong app giu o pid {pid}"));
                    synk_core::eject::ej_close(l, pid);
                }
            }
            HoldAct::Kill(id) => {
                if armed.is_some_and(|(x, at)| x == id && at.elapsed() < ARM) {
                    if let Ok(pid) = id.parse() {
                        log(format!("khay: buoc tat pid {pid}"));
                        synk_core::eject::ej_kill(l, pid);
                    }
                } else {
                    self.armed = Some((id, Instant::now()));
                }
            }
        }
        cx.notify();
    }

    /// 1.0.13: kéo nút trượt tháo — hỏi chuột mỗi 8 ms tới khi nhả (như Trang chủ); quá 80 % quãng → tháo.
    fn start_eject_drag(&mut self, max: f32, window: &mut Window, cx: &mut Context<Self>) {
        let m = model(cx);
        if m.st.phase != Phase::Live || m.st.drive.is_none() {
            return;
        }
        self.dragging = true; // giữ khay mở trong lúc kéo
        let s = window.scale_factor();
        let sx = sys::cursor().0 as f32 / s;
        cx.spawn_in(window, async move |this, cx| {
            let mut x = 0f32;
            loop {
                cx.background_executor().timer(Duration::from_millis(8)).await;
                if !sys::lbutton_down() {
                    break;
                }
                x = (sys::cursor().0 as f32 / s - sx).clamp(0., max.max(1.));
                if this
                    .update(cx, |t, cx| {
                        t.ej_drag = x;
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
            }
            let _ = this.update(cx, |t, cx| {
                t.ej_drag = 0.;
                t.dragging = false;
                if x < max * 0.03 {
                    synk_ui::widgets::truot::nudge(cx, "fly-eject");
                }
                cx.notify();
            });
            if x > max * 0.8 {
                let _ = cx.update(|_, cx| crate::chinh::tray_eject(cx));
            }
        })
        .detach();
    }

    /// Kéo tay nắm góc trên-trái: hỏi vị trí chuột mỗi 8 ms tới khi nhả nút (chỉ trong lúc kéo), góc dưới phải đứng yên.
    fn start_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hw) = sys::hwnd_of(window) else { return };
        // tính theo VÙNG VẼ (client): khung cửa sổ PopUp có phần ẩn (trái/phải/dưới) — lưu theo khung sẽ phình dần mỗi lần kéo
        let Some((cr, wr)) = sys::client_and_window_rect(hw) else { return };
        let s = window.scale_factor();
        let (ex_w, ex_h) = ((wr.right - wr.left) - (cr.right - cr.left), (wr.bottom - wr.top) - (cr.bottom - cr.top));
        let (ex_r, ex_b) = (wr.right - cr.right, wr.bottom - cr.bottom); // phần khung bên phải / dưới vùng vẽ
        let work_top = sys::monitor_at(Some(((cr.left + cr.right) / 2, (cr.top + cr.bottom) / 2))).map(|m| m.work.top).unwrap_or(0);
        let (sx, sy) = sys::cursor();
        let (right, bottom) = (cr.right, cr.bottom); // góc dưới phải vùng vẽ đứng yên
        let (w0, h0) = (cr.right - cr.left, cr.bottom - cr.top);
        let (min_w, min_h) = ((cfg::TRAY_MIN.0 * s).round() as i32, (cfg::TRAY_MIN.1 * s).round() as i32);
        let max_w = (cfg::TRAY_MAX_W * s).round() as i32;
        let max_h = (bottom - work_top).max(min_h);
        self.dragging = true;
        cx.notify();
        let hwi = hw.0 as isize;
        cx.spawn_in(window, async move |this, cx| {
            let hw = HWND(hwi as *mut _);
            let mut last = (w0, h0);
            loop {
                cx.background_executor().timer(Duration::from_millis(8)).await;
                if !sys::lbutton_down() {
                    break;
                }
                let (x, y) = sys::cursor();
                let w = (w0 - (x - sx)).clamp(min_w, max_w);
                let h = (h0 - (y - sy)).clamp(min_h, max_h);
                if (w, h) != last {
                    last = (w, h);
                    // khung = vùng vẽ + phần ẩn; góc dưới phải khung = góc vùng vẽ + phần ẩn phải / dưới
                    let (fw, fh) = (w + ex_w, h + ex_h);
                    unsafe {
                        let _ = SetWindowPos(hw, None, right + ex_r - fw, bottom + ex_b - fh, fw, fh, SWP_NOZORDER | SWP_NOACTIVATE);
                        sys::round_region(hw, 24., s);
                    }
                }
            }
            let _ = this.update(cx, |t, cx| {
                t.dragging = false;
                let (w, h) = (last.0 as f32 / s, last.1 as f32 / s);
                cx.global_mut::<CfgG>().0.set_tray_size(w, h);
                log(format!("doi co khay: {w:.0} × {h:.0}"));
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for TrayWin {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.first {
            self.first = false;
            let (pv, ws) = sys::mem_mb();
            log(format!("hien #{} {} ms (bam → khung dau) | private {pv:.1} MB | ws {ws:.1} MB", self.n, self.t0.elapsed().as_millis()));
        }
        let m: &Model = model(cx);
        let mut st = m.st.clone();
        st.shift = (m.last_tick.elapsed().as_secs_f32() * 1000. / st.step_ms.max(1.)).clamp(0., 1.);
        let me = cx.entity();
        let me2 = me.clone();
        let me3 = me.clone();
        let me4 = me.clone();
        let devs = crate::thietbi::home_devs(cx, false);
        // SYNK_ANHMAU: chụp ảnh giới thiệu mà không lộ ảnh riêng của người dùng
        let mut recents = if std::env::var_os("SYNK_ANHMAU").is_some() { Default::default() } else { crate::ganday::recents(cx) };
        recents.menu = self.menu.clone();
        recents.view = self.view.clone();
        recents.armed = self.delete_armed();
        let me5 = cx.entity();
        let tray = Tray::new(st)
            .recents(recents, move |a, _, cx| me5.update(cx, |t, cx| t.on_shot(a, cx)))
            .hold(self.hold(cx), move |a, _, cx| me4.update(cx, |t, cx| t.on_hold(a, cx)))
            .devices(devs)
            .on_dev_open(|id, _, cx| {
                crate::chinh::open(cx);
                crate::chinh::go_tab(cx, "dev");
                crate::thietbi::pick_dev(cx, &id);
            })
            .on_dev_act(|a, _, cx| {
                if crate::thietbi::dev_act(cx, a) {
                    crate::chinh::open(cx);
                    crate::chinh::go_tab(cx, "dev");
                }
            })
            .on_view(|v: View, _, cx| {
                cx.global_mut::<Model>().st.view = v;
                let id = match v {
                    View::Cpu => "cpu",
                    View::Gpu => "gpu",
                    View::Ram => "ram",
                    View::Net => "net",
                    View::Ssd => "ssd",
                };
                cx.global_mut::<CfgG>().0.set_tray_view(id);
            })
            .on_open(|_, cx| crate::chinh::open(cx))
            // 1.0.9: chụp / quay vùng từ khay (ẩn khay trước, lớp phủ chờ ≥ 350 ms) · Tăng tốc → tab Dọn dẹp
            .on_cap(|_, cx| {
                close(cx, "chup tu khay");
                crate::chupvung::start(cx, 0, 0);
            })
            .on_rec(|_, cx| {
                close(cx, "quay tu khay");
                crate::chupvung::start(cx, 0, 1);
            })
            .on_boost(|_, cx| {
                crate::chinh::open(cx);
                crate::chinh::go_tab(cx, "clean");
            })
            .on_expand(|_, cx| crate::chinh::open(cx))
            .on_hide(|_, cx| close(cx, "nut dong"))
            .on_grip(move |_, window, cx| me.update(cx, |t, cx| t.start_drag(window, cx)))
            .on_grip_hover(move |on, _, cx| {
                me2.update(cx, |t, cx| {
                    t.grip_hover = on;
                    cx.notify();
                })
            })
            .grip_on(self.grip_hover || self.dragging)
            .eject_drag(self.ej_drag)
            .on_eject_down(move |max, window, cx| me3.update(cx, |t, cx| t.start_eject_drag(max, window, cx)))
            .on_reconnect(|_, _| crate::chinh::tray_reconnect());
        // Esc closes the menu, then the large view
        div()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|t, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    if t.menu.take().is_none() {
                        t.view = None;
                    }
                    cx.notify();
                }
            }))
            .child(tray)
    }
}

/// `--tu-thu`: mở / đóng khay 5 lần bằng đúng đường mở thật (không giả lập chuột) để đo thời gian bật + RAM, rồi thoát.
pub fn self_test(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_secs(2)).await;
        for _ in 0..5 {
            cx.update(|cx| open(cx, None, Instant::now()));
            cx.background_executor().timer(Duration::from_millis(1500)).await;
            cx.update(|cx| close(cx, "tu thu"));
            cx.background_executor().timer(Duration::from_millis(1000)).await;
        }
        cx.background_executor().timer(Duration::from_secs(4)).await;
        log("tu thu xong");
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// `--chup <file.png>`: mở khay, chờ số liệu thật chạy 4 s, chụp vùng vẽ (PrintWindow) ra PNG rồi thoát — xem bằng mắt.
pub fn shot_test(cx: &mut App, out: std::path::PathBuf) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(500)).await;
        cx.update(|cx| open(cx, None, Instant::now()));
        cx.background_executor().timer(Duration::from_secs(4)).await;
        cx.update(|cx| {
            let h = cx.default_global::<Khay>().win;
            if let Some(h) = h {
                let _ = h.update(cx, |_, window, _| {
                    let r = synk_ui::shot::hwnd_of(window).ok_or("khong co HWND".to_string()).and_then(|hw| synk_ui::shot::capture(hw, &out));
                    log(format!("chup khay: {r:?} → {}", out.display()));
                });
            }
            cx.quit();
        });
    })
    .detach();
}

/// `--do-cpu`: đo CPU của chính tiến trình — 20 s khay mở (vẽ 30 hình/giây) rồi 20 s chỉ còn icon khay; ghi khay.log rồi thoát.
pub fn cpu_test(cx: &mut App) {
    cx.spawn(async move |cx| {
        let t = Duration::from_secs(20);
        cx.background_executor().timer(Duration::from_secs(2)).await;
        cx.update(|cx| open(cx, None, Instant::now()));
        cx.background_executor().timer(Duration::from_secs(2)).await;
        let (c0, w0) = (sys::cpu_time(), Instant::now());
        cx.background_executor().timer(t).await;
        let mo = sys::cpu_pct(c0, w0);
        let con = cx.update(|cx| is_open(cx));
        cx.update(|cx| close(cx, "do cpu"));
        cx.background_executor().timer(Duration::from_secs(5)).await;
        let (c1, w1) = (sys::cpu_time(), Instant::now());
        cx.background_executor().timer(t).await;
        let an = sys::cpu_pct(c1, w1);
        log(format!("CPU tien trinh (% cua 1 luong / % ca may): khay mo {:.2} / {:.3}{} | chi con khay {:.2} / {:.3}",
            mo.0, mo.1, if con { "" } else { " (khay da tu dong giua chung!)" }, an.0, an.1));
        cx.update(|cx| cx.quit());
    })
    .detach();
}
