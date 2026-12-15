//! Quay video (vỏ GPUI): chọn vùng bằng lớp phủ chụp (chế độ video) → `synk_core::rec` quay → thanh nổi
//! (đồng hồ · Dừng · Huỷ) + viền nét đứt quanh vùng. Hai cửa sổ này đặt WDA_EXCLUDEFROMCAPTURE → không lọt vào video.

use std::time::Duration;

use gpui_kit::*;
use synk_core::rec;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE};

use crate::sys;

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
    let (bw, bh, gap) = ((280. * s) as i32, (46. * s) as i32, (10. * s) as i32);
    let bx = (area[0] + area[2] / 2 - bw / 2).clamp(m.full.left + gap, (m.full.right - bw - gap).max(m.full.left));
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
            crate::chup::say_pub(cx, if st.err.is_empty() { "Đã quay xong, video nằm trong thư viện".to_string() } else { format!("Quay lỗi: {}", st.err) });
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

struct Win(Kind);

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
    let task = cx.open_window(opts, move |_, cx| cx.new(|_| Win(kind)));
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
                }
            });
        });
        // đóng khi hết quay; thanh nổi vẽ lại mỗi 0,5 s cho đồng hồ chạy
        loop {
            cx.background_executor().timer(Duration::from_millis(500)).await;
            if !rec::is_on() {
                let _ = cx.update(|cx| {
                    let _ = w.update(cx, |_, window, _| window.remove_window());
                });
                break;
            }
            let _ = cx.update(|cx| {
                let _ = w.update(cx, |_, _, cx| cx.notify());
            });
        }
    })
    .detach();
}

impl Render for Win {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = cx;
        match self.0 {
            Kind::Frame => div().size_full().border_2().border_dashed().border_color(rgb(0xff4d4d)).rounded(px(4.)).into_any_element(),
            Kind::Bar => {
                let st = rec::state();
                let secs = if st.since > 0 { (std::time::SystemTime::now().duration_since(std::time::SystemTime::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0).saturating_sub(st.since)) / 1000 } else { 0 };
                let btn = |id: &'static str, text: &'static str, bg: u32, f: fn()| {
                    div()
                        .id(id)
                        .px(px(14.))
                        .h(px(30.))
                        .flex()
                        .items_center()
                        .rounded(px(999.))
                        .bg(rgb(bg))
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xffffff))
                        .cursor_pointer()
                        .on_click(move |_, _, _| f())
                        .child(text)
                };
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(12.))
                    .rounded(px(23.))
                    .bg(rgb(0x1c1c1e))
                    .border_1()
                    .border_color(rgb(0x3a3a3c))
                    .child(div().size(px(10.)).rounded(px(5.)).bg(rgb(0xff4d4d)))
                    .child(div().flex_1().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xffffff)).child(format!("{:02}:{:02}", secs / 60, secs % 60)))
                    .child(btn("rb-cancel", "Huỷ", 0x3a3a3c, rec::cancel))
                    .child(btn("rb-stop", "Dừng", 0xd92d20, rec::stop))
                    .into_any_element()
            }
        }
    }
}
