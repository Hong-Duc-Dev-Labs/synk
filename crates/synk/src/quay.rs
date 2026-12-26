//! Quay video (vỏ GPUI): chọn vùng bằng lớp phủ chụp (chế độ video) → `synk_core::rec` quay → thanh nổi
//! (thẻ nhỏ: đồng hồ · sóng âm · mic · Dừng) + viền nét đứt quanh vùng. Hai cửa sổ này đặt WDA_EXCLUDEFROMCAPTURE → không lọt vào video.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::rec;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE};

use crate::sys;

/// Thẻ quay (px logic), tính cả 1 px lề mỗi phía bị vùng cắt bỏ: thu gọn / mở khi rê chuột.
const W_IDLE: f32 = 196.;
const W_OPEN: f32 = 264.;
const BAR_H: f32 = 36.;
/// số cột sóng âm
const WAVE: usize = 14;

/// Lúc bấm "Bỏ video" lần đầu; bấm lại trong 3 giây mới bỏ thật.
static ASK_DROP: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
fn asking_drop() -> bool {
    ASK_DROP.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(3))
}
fn drop_video() {
    if asking_drop() {
        *ASK_DROP.lock().unwrap() = None;
        rec::cancel();
    } else {
        *ASK_DROP.lock().unwrap() = Some(std::time::Instant::now());
    }
}

/// phím Win+Shift+R: đang quay thì dừng, chưa thì quay cả màn đang có con trỏ
pub fn toggle(cx: &mut App) {
    if rec::is_on() {
        rec::stop();
    } else {
        begin_full(cx);
    }
}

/// Quay cả màn có con trỏ: thu cửa sổ chính (nếu đang hiện) rồi quay.
pub fn begin_full(cx: &mut App) {
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible, ShowWindow, SW_MINIMIZE};
    let hw = crate::chinh::main_hwnd(cx);
    let vis = hw.filter(|h| unsafe { IsWindowVisible(*h).as_bool() && !IsIconic(*h).as_bool() });
    if let Some(h) = vis {
        unsafe {
            let _ = ShowWindow(h, SW_MINIMIZE);
        }
    }
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(400)).await;
        cx.update(|cx| begin(cx, None, vis));
    })
    .detach();
}

/// Bắt đầu quay `region` (px vật lý, toạ độ màn ảo; None = cả màn có con trỏ). `restore`: cửa sổ chính hiện lại khi xong.
pub fn begin(cx: &mut App, region: Option<[i32; 4]>, restore: Option<HWND>) {
    if rec::is_on() {
        return;
    }
    *ASK_DROP.lock().unwrap() = None;
    rec::start(region, |_| {});
    sys::log(format!("quay: bat dau {region:?}"));
    // vùng đặt thanh + viền
    let (cxp, cyp) = match region {
        Some(r) => (r[0] + r[2] / 2, r[1] + r[3] / 2),
        None => sys::cursor(),
    };
    let Some(m) = sys::monitor_at(Some((cxp, cyp))) else { return };
    let area = region.unwrap_or([m.full.left, m.full.top, m.full.right - m.full.left, m.full.bottom - m.full.top]);
    let s = m.scale;
    if region.is_some() {
        open_win(cx, Kind::Frame, (area[0] - 4, area[1] - 4, area[0] + area[2] + 4, area[1] + area[3] + 4), s);
    }
    // góc trên bên phải vùng đang quay; cửa sổ luôn rộng bằng lúc mở, mép phải đứng yên
    let (bw, bh, gap) = ((W_OPEN * s).round() as i32, (BAR_H * s).round() as i32, (10. * s) as i32);
    let right = area[0] + area[2] - if region.is_some() { 0 } else { gap };
    let bx = (right - bw).clamp(m.full.left + gap, (m.full.right - bw - gap).max(m.full.left));
    let mut by = area[1] - bh - gap;
    if by < m.full.top {
        by = area[1] + gap;
    }
    open_win(cx, Kind::Bar, (bx, by, bx + bw, by + bh), s);

    // theo dõi: hết quay → dọn, hiện lại cửa sổ chính, báo
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_millis(300)).await;
            if !rec::is_on() {
                break;
            }
        }
        cx.update(|cx| {
            if let Some(h) = restore {
                unsafe {
                    use windows::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_RESTORE};
                    let _ = ShowWindow(h, SW_RESTORE);
                    let _ = SetForegroundWindow(h);
                }
            }
            let st = rec::state();
            if rec::dropped() {
                crate::chup::say_pub(cx, "Đã bỏ video, còn lấy lại được trong Thùng rác");
            } else if st.err.is_empty() {
                crate::chup::say_pub(cx, "Đã quay xong, video nằm trong thư viện");
                if let Some(f) = rec::last_file() {
                    crate::ganday::captured(cx, f);
                }
            } else {
                crate::chup::fail_pub(cx, format!("Không lưu được video: {}", st.err));
            }
            crate::chup::reload(cx);
        });
    })
    .detach();
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Bar,
    Frame,
}

struct Win {
    kind: Kind,
    /// mỗi cột = [tiếng máy, micro] của một nhịp đo, cột mới nhất bên phải
    wave: [[f32; 2]; WAVE],
    /// đang rê chuột vào thẻ (hoặc đang chờ bấm lần hai để bỏ video)
    open: bool,
}

fn open_win(cx: &mut App, kind: Kind, rect: (i32, i32, i32, i32), s: f32) {
    let bounds = Bounds {
        origin: point(px(rect.0 as f32 / s), px(rect.1 as f32 / s)),
        size: size(px((rect.2 - rect.0) as f32 / s), px((rect.3 - rect.1) as f32 / s)),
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
    let task = cx.open_window(opts, move |_, cx| cx.new(|_| Win { kind, wave: [[0.; 2]; WAVE], open: false }));
    cx.spawn(async move |cx| {
        let Ok(w) = task.await else { return };
        let _ = cx.update(|cx| {
            let _ = w.update(cx, |_, window, _| {
                if let Some(h) = sys::hwnd_of(window) {
                    unsafe {
                        let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
                    }
                    if kind == Kind::Frame {
                        crate::hienphim::click_through(h);
                    }
                    crate::hienphim::place(h, (rect.0, rect.1, rect.2, rect.3, s));
                    // bỏ viền + bóng vuông của Windows (vạch kẻ thò ra hai đầu thanh), thanh thì cắt đúng hình viên thuốc
                    sys::flat_corners(h);
                    if kind == Kind::Bar {
                        sys::pill_region(h, W_OPEN - W_IDLE, (BAR_H - 2.) / 2., s);
                    }
                }
            });
        });
        // đóng khi hết quay; thẻ nhỏ đo tiếng và xem chuột mỗi 90 ms
        loop {
            cx.background_executor().timer(Duration::from_millis(90)).await;
            if !rec::is_on() {
                let _ = cx.update(|cx| {
                    let _ = w.update(cx, |_, window, _| window.remove_window());
                });
                break;
            }
            if kind != Kind::Bar {
                continue;
            }
            let _ = cx.update(|cx| {
                let _ = w.update(cx, |this, window, cx| {
                    this.wave.rotate_left(1);
                    this.wave[WAVE - 1] = rec::levels();
                    // vùng cắt đổi theo nên hỏi thẳng vị trí chuột, không dựa vào sự kiện rời cửa sổ
                    let (x, y) = sys::cursor();
                    let width = if this.open { W_OPEN } else { W_IDLE };
                    let inside = x >= rect.2 - (width * s) as i32 && x < rect.2 && y >= rect.1 && y < rect.3;
                    let open = inside || asking_drop();
                    if open != this.open {
                        this.open = open;
                        if let Some(h) = sys::hwnd_of(window) {
                            sys::pill_region(h, if open { 0. } else { W_OPEN - W_IDLE }, (BAR_H - 2.) / 2., s);
                        }
                    }
                    cx.notify();
                });
            });
        }
    })
    .detach();
}

impl Render for Win {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if self.kind == Kind::Frame {
            return div().size_full().border_2().border_dashed().border_color(rgb(0xff4d4d)).rounded(px(4.)).into_any_element();
        }
        let st = rec::state();
        let secs = if st.since > 0 { (std::time::SystemTime::now().duration_since(std::time::SystemTime::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0).saturating_sub(st.since)) / 1000 } else { 0 };
        const SYS: u32 = 0x4aa8ff;
        const MIC: u32 = 0xff6fb1;
        // tiếng máy mọc từ giữa lên, micro mọc từ giữa xuống; căn bậc hai cho tiếng nhỏ vẫn thấy
        let bar = |v: f32, on: bool, color: u32| {
            let h = if on { (v.sqrt() * 9.).clamp(1.5, 9.) } else { 1. };
            div().w_full().h(px(h)).rounded(px(1.)).bg(rgb(if on { color } else { 0x4a4a50 }))
        };
        let wave = div().flex().gap(px(1.5)).h(px(18.)).flex_none().children(self.wave.iter().map(|[a, m]| {
            div()
                .w(px(2.))
                .flex()
                .flex_col()
                .child(div().h(px(9.)).flex().items_end().child(bar(*a, st.audio, SYS)))
                .child(div().h(px(9.)).flex().items_start().child(bar(*m, st.mic, MIC)))
        }));
        let round = |id: &'static str, bg: u32| div().id(id).size(px(28.)).flex_none().rounded(px(999.)).flex().items_center().justify_center().bg(rgb(bg)).cursor_pointer().hover(|s| s.opacity(0.8));
        let mic_err = !st.mic_err.is_empty() && st.mic;
        let mic = round("rb-mic", 0x2b2b2f)
            .child(synk_ui::icons::icon(if st.mic { "dq-mic" } else { "dq-mic-off" }, 15., rgb(if mic_err { 0xf5b544 } else if st.mic { MIC } else { 0x8b8d97 })))
            .on_click(move |_, w, _| {
                rec::set_opts(None, None, Some(!st.mic));
                w.refresh();
            });
        let pc = round("rb-pc", 0x2b2b2f)
            .child(synk_ui::icons::icon(if st.audio { "cp-speaker" } else { "au-mute" }, 15., rgb(if st.audio { SYS } else { 0x8b8d97 })))
            .on_click(move |_, w, _| {
                rec::set_opts(None, Some(!st.audio), None);
                w.refresh();
            });
        let asking = asking_drop();
        let drop = round("rb-cancel", if asking { 0xd92d20 } else { 0x2b2b2f }).child(synk_ui::icons::lin("trash", 14., rgb(0xffffff))).on_click(|_, w, _| {
            drop_video();
            w.refresh();
        });
        let stop = round("rb-stop", 0xd92d20).child(div().size(px(9.)).rounded(px(2.)).bg(rgb(0xffffff))).on_click(|_, _, _| rec::stop());
        let pill = div()
            .w(px(if self.open { W_OPEN } else { W_IDLE } - 2.))
            .h_full()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(7.))
            .pl(px(11.))
            .pr(px(2.))
            .rounded(px(999.))
            .bg(rgb(0x121215))
            .border_1()
            .border_color(rgb(0x3a3a3c))
            .child(div().size(px(8.)).flex_none().rounded(px(4.)).bg(rgb(0xff4d4d)))
            .child(div().flex_1().font_family(synk_ui::theme::FONT_MONO).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xffffff)).child(format!("{:02}:{:02}", secs / 60, secs % 60)))
            // đang chờ bấm lần hai: chữ hỏi lại đứng vào chỗ sóng âm
            .child(if asking { div().w(px(47.5)).flex_none().flex().justify_center().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xff8a80)).child("Bỏ?") } else { wave })
            // nút phụ mọc về bên trái: mic và Dừng đứng nguyên chỗ, con trỏ đang nhắm mic không bị thùng rác chui vào
            .when(self.open, |d| d.child(drop).child(pc))
            .child(mic)
            .child(stop);
        div().size_full().p(px(1.)).flex().justify_end().child(pill).into_any_element()
    }
}
