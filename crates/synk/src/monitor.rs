//! Ô monitor nhỏ nổi luôn trên cùng (bật/tắt trong Cài đặt, kéo được, nhớ vị trí trong ui.json).
//! Hiện CPU / RAM / mạng cập nhật 2 lần/giây từ Model. Cửa sổ PopUp trong suốt, không thanh tác vụ.

use std::time::Duration;

use gpui_kit::*;
use synk_ui::theme::{theme, FONT_MONO};

use crate::khay::CfgG;
use crate::model::model;
use crate::sys;

const W: f32 = 196.;
const H: f32 = 84.;

pub struct MonWin {
    last_pos: (f32, f32),
    hwnd: Option<isize>,
    scale: f32,
}

impl MonWin {
    fn new(window: &mut Window, cx: &mut Context<Self>, px0: f32, py0: f32) -> Self {
        let hwnd = sys::hwnd_of(window).map(|h| h.0 as isize);
        let scale = window.scale_factor();
        // cập nhật số liệu 2 lần/giây + lưu vị trí khi kéo xong
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(500)).await;
                let alive = this
                    .update(cx, |t, cx| {
                        if let Some((x, y)) = t.origin() {
                            if (x - t.last_pos.0).abs() >= 1. || (y - t.last_pos.1).abs() >= 1. {
                                t.last_pos = (x, y);
                                cx.global_mut::<CfgG>().0.set_mini_pos(x, y);
                            }
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
        MonWin { last_pos: (px0, py0), hwnd, scale }
    }

    /// Góc trên-trái cửa sổ (px logic), đọc lại từ Win32 để lưu vị trí sau khi kéo.
    fn origin(&self) -> Option<(f32, f32)> {
        let h = self.hwnd?;
        let (_, wr) = sys::client_and_window_rect(windows::Win32::Foundation::HWND(h as *mut core::ffi::c_void))?;
        Some((wr.left as f32 / self.scale, wr.top as f32 / self.scale))
    }
}
impl Render for MonWin {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &theme(cx).css;
        let m = model(cx);
        let (cpu, ram, nd, nu) = (m.st.cpu.max(0.), m.st.ram.max(0.), m.st.net_d.max(0.), m.net_u.max(0.));
        let num = |v: String, c: Rgba| div().font_family(FONT_MONO).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(c).child(v);
        let lab = |t: &str| div().text_size(px(10.)).text_color(p.t3).child(t.to_string());
        div()
            .id("mini-mon")
            .size_full()
            .flex()
            .flex_col()
            .rounded(px(14.))
            .border_1()
            .border_color(p.line2)
            .bg(p.s2)
            .overflow_hidden()
            // dải kéo cửa sổ
            .child(
                div()
                    .id("mini-drag")
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(20.))
                    .px(px(10.))
                    .bg(p.s3)
                    .window_control_area(WindowControlArea::Drag)
                    .child(div().flex().items_center().gap(px(5.)).child(div().size(px(6.)).rounded(px(3.)).bg(p.ok)).child(div().text_size(px(10.)).text_color(p.t2).child("S.ynk · theo dõi")))
                    .child(
                        div()
                            .id("mini-x")
                            .size(px(16.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(8.))
                            .cursor_pointer()
                            .hover(|s| s.bg(p.s2))
                            .child(div().text_size(px(11.)).text_color(p.t3).child("×"))
                            .on_click(move |_, window, cx| {
                                cx.global_mut::<CfgG>().0.set_mini_mon(false);
                                cx.default_global::<MonG>().win = None;
                                window.remove_window();
                            }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(4.))
                    .px(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .child(div().flex().flex_col().gap(px(1.)).child(lab("CPU")).child(num(format!("{cpu:.0}%"), synk_ui::theme::theme(cx).cat.cpu)))
                            .child(div().flex().flex_col().gap(px(1.)).child(lab("RAM")).child(num(format!("{ram:.0}%"), synk_ui::theme::theme(cx).cat.ram)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .child(lab("Mạng Mb/s"))
                                    .child(num(format!("↓{nd:.1} ↑{nu:.1}"), p.t1)),
                            ),
                    )
                    .child(div().text_size(px(9.5)).text_color(p.t3).child("Kéo dải trên để di chuyển · tắt trong Cài đặt")),
            )
    }
}

#[derive(Default)]
pub struct MonG {
    win: Option<WindowHandle<MonWin>>,
    opening: bool,
}
impl Global for MonG {}

pub fn is_open(cx: &App) -> bool {
    cx.try_global::<MonG>().is_some_and(|g| g.win.is_some())
}

pub fn open(cx: &mut App) {
    if is_open(cx) || cx.default_global::<MonG>().opening {
        return;
    }
    cx.default_global::<MonG>().opening = true;
    let (px0, py0) = match cx.global::<CfgG>().0.mini_pos() {
        Some((x, y)) => (x, y),
        None => {
            let (mx, my) = match sys::monitor_at(None) {
                Some(m) => ((m.work.right as f32 / m.scale) - W - 16., (m.work.bottom as f32 / m.scale) - H - 48.),
                None => (40., 40.),
            };
            (mx.max(0.), my.max(0.))
        }
    };
    let origin = point(px(px0), px(py0));
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds { origin, size: size(px(W), px(H)) })),
        titlebar: None,
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        is_movable: true,
        is_resizable: false,
        is_minimizable: false,
        focus: false,
        show: true,
        ..Default::default()
    };
    let task = cx.open_window(opts, move |window, cx| {
        window.set_window_title("S.ynk · monitor");
        cx.new(move |cx| MonWin::new(window, cx, px0, py0))
    });
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| {
            cx.default_global::<MonG>().opening = false;
            match r {
                Ok(h) => {
                    cx.default_global::<MonG>().win = Some(h);
                    let _ = h.update(cx, |_, window, _| {
                        if let Some(hw) = sys::hwnd_of(window) {
                            sys::flat_corners(hw);
                            sys::round_region(hw, 14., window.scale_factor());
                        }
                    });
                }
                Err(e) => sys::log(format!("monitor noi LOI: {e}")),
            }
        });
    })
    .detach();
}

pub fn close(cx: &mut App) {
    let Some(h) = cx.try_global::<MonG>().and_then(|g| g.win) else { return };
    let _ = h.update(cx, |t, window, cx| {
        if let Some((x, y)) = t.origin() {
            t.last_pos = (x, y);
        }
        cx.global_mut::<CfgG>().0.set_mini_pos(t.last_pos.0, t.last_pos.1);
        window.remove_window();
    });
    cx.default_global::<MonG>().win = None;
}

/// Bật/tắt từ Cài đặt.
pub fn set_enabled(cx: &mut App, on: bool) {
    cx.global_mut::<CfgG>().0.set_mini_mon(on);
    if on {
        open(cx);
    } else {
        close(cx);
    }
}

/// Gọi lúc khởi động: mở nếu đã bật.
pub fn ensure(cx: &mut App) {
    if cx.global::<CfgG>().0.mini_mon() {
        open(cx);
    }
}
