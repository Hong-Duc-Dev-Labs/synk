//! Spotlight của S.ynk — thanh tìm kiếm nhanh nổi, kiểu macOS Spotlight.
//! Mở/đóng bằng phím toàn máy `Win+Shift+Space` (đổi trong tab Chụp › Phím tắt & lưu) hoặc menu khay.
//! Cửa sổ PopUp trong suốt, bo 18 px theo token S.ynk, đặt giữa phía trên màn hình có con trỏ.
//! Gõ để lọc tức thì (máy tính · hành động S.ynk · app Start Menu · đường dẫn/URL · tìm web dự phòng);
//! ↑↓ chọn, Enter mở, Esc hoặc mất focus thì đóng. Lõi tìm kiếm nằm ở `synk_core::spotlight`.

use std::time::{Duration, Instant};

use gpui_kit::*;
use synk_core::spotlight::{self as core, Hit, HitKind};
use synk_ui::icons::{icon, lin};
use synk_ui::theme::{theme, FONT_MONO, FONT_UI};

use crate::sys::{self, log};

const W: f32 = 680.;
const H: f32 = 520.;
const R: f32 = 18.;
/// Ân hạn ngay sau khi mở: Windows hay báo mất focus giả 1 nhịp.
const GRACE: Duration = Duration::from_millis(180);

#[derive(Default)]
pub struct Spot {
    win: Option<WindowHandle<SpotWin>>,
    opening: bool,
}

impl Global for Spot {}

/// Quét sẵn danh sách ứng dụng ở luồng nền lúc khởi động.
pub fn warm() {
    core::warm_apps();
}

pub fn is_open(cx: &App) -> bool {
    cx.try_global::<Spot>().is_some_and(|s| s.win.is_some())
}

/// Phím toàn máy / menu khay: đang mở thì đóng, chưa mở thì bật.
pub fn toggle(cx: &mut App) {
    if is_open(cx) {
        close(cx, "phim tat");
        return;
    }
    if cx.default_global::<Spot>().opening {
        return;
    }
    open(cx);
}

pub fn open(cx: &mut App) {
    if is_open(cx) {
        return;
    }
    let mon = sys::monitor_at(None);
    let (display_id, origin) = match &mon {
        Some(m) => {
            let s = m.scale;
            let (wl, wr, wt, wb) = (m.work.left as f32 / s, m.work.right as f32 / s, m.work.top as f32 / s, m.work.bottom as f32 / s);
            let x = ((wl + wr) / 2. - W / 2.).clamp(wl + 8., (wr - W - 8.).max(wl + 8.));
            let y = (wt + (wb - wt) * 0.16).clamp(wt + 24., (wb - H - 8.).max(wt + 24.));
            let did = cx
                .displays()
                .into_iter()
                .find(|d| {
                    let o = d.bounds().origin;
                    (f32::from(o.x) - m.full.left as f32 / s).abs() < 2. && (f32::from(o.y) - m.full.top as f32 / s).abs() < 2.
                })
                .map(|d| d.id());
            (did, point(px(x), px(y)))
        }
        None => (None, point(px(100.), px(100.))),
    };
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds { origin, size: size(px(W), px(H)) })),
        titlebar: None,
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        focus: true,
        show: true,
        display_id,
        ..Default::default()
    };
    cx.default_global::<Spot>().opening = true;
    let t0 = Instant::now();
    let task = cx.open_window(opts, |window, cx| cx.new(|cx| SpotWin::new(window, cx)));
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| {
            cx.default_global::<Spot>().opening = false;
            match r {
                Ok(handle) => {
                    cx.default_global::<Spot>().win = Some(handle);
                    let _ = handle.update(cx, |_, window, _| {
                        if let Some(hw) = sys::hwnd_of(window) {
                            sys::flat_corners(hw);
                            sys::round_region(hw, R, window.scale_factor());
                            window.activate_window();
                            sys::show_front(hw);
                        }
                    });
                    log(format!("spotlight: mo {} ms", t0.elapsed().as_millis()));
                }
                Err(e) => log(format!("spotlight: mo loi: {e}")),
            }
        });
    })
    .detach();
}

pub fn close(cx: &mut App, why: &str) {
    let Some(h) = cx.try_global::<Spot>().and_then(|s| s.win) else { return };
    let _ = h.update(cx, |_, window, _| window.remove_window());
    after_close(cx, why);
}

fn after_close(cx: &mut App, why: &str) {
    cx.default_global::<Spot>().win = None;
    log(format!("spotlight: dong ({why})"));
}

/// Thực thi kết quả đã chọn. Máy tính → chép kết quả; app/URL/tệp → mở bằng Windows; hành động → gọi S.ynk.
fn execute(cx: &mut App, kind: HitKind, payload: String) {
    match kind {
        HitKind::Calc => {
            let _ = synk_core::capture::set_text(&payload);
            log(format!("spotlight: da chep ket qua {payload}"));
        }
        HitKind::Action => run_action(cx, &payload),
        HitKind::App | HitKind::Url | HitKind::Path | HitKind::Web => {
            if let Err(e) = core::shell_open(&payload) {
                log(format!("spotlight: mo loi: {e}"));
                sys::tell_user(&e);
            }
        }
    }
}

fn run_action(cx: &mut App, id: &str) {
    match id {
        "cap-region" => crate::chupvung::start(cx, 0, 0),
        "cap-full" => crate::chup::shoot_full(cx, 0),
        "rec" => crate::quay::toggle(cx),
        "pick" => crate::chupvung::start(cx, 0, 2),
        "home" => crate::chinh::open(cx),
        "eject" => crate::chinh::open_home(cx),
        "clean" => open_tab(cx, "clean"),
        "keys" => open_tab(cx, "keys"),
        "fonts" => open_tab(cx, "fm"),
        "premiere" => open_tab(cx, "pr"),
        "devices" => open_tab(cx, "dev"),
        "settings" => open_tab(cx, "set"),
        "save-folder" => synk_core::capture::open_folder(),
        "backup" => crate::caidat::backup_now(cx),
        _ => log(format!("spotlight: hanh dong la: {id}")),
    }
}

/// Mở cửa sổ chính rồi chuyển tab (chờ cửa sổ tạo xong nếu chưa có).
fn open_tab(cx: &mut App, tab: &'static str) {
    if crate::chinh::main_hwnd(cx).is_some() {
        crate::chinh::go_tab(cx, tab);
        return;
    }
    crate::chinh::open(cx);
    cx.spawn(async move |cx| {
        for _ in 0..80 {
            cx.background_executor().timer(Duration::from_millis(25)).await;
            let done = cx.update(|cx| {
                if crate::chinh::main_hwnd(cx).is_some() {
                    crate::chinh::go_tab(cx, tab);
                    true
                } else {
                    false
                }
            });
            if done {
                break;
            }
        }
    })
    .detach();
}

// ---------------------------------------------------------------- cửa sổ

struct SpotWin {
    query: String,
    hits: Vec<Hit>,
    selected: usize,
    focus: FocusHandle,
    shown_at: Instant,
    scroll: ScrollHandle,
    apps: &'static [core::AppEntry],
    _subs: Vec<Subscription>,
}

impl SpotWin {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        window.set_window_title("S.ynk · Tìm kiếm nhanh");
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let apps = core::apps();
        let query = std::env::var("SYNK_SPOT_Q").unwrap_or_default();
        let mut this = Self { query, hits: Vec::new(), selected: 0, focus: focus.clone(), shown_at: Instant::now(), scroll: ScrollHandle::new(), apps, _subs: Vec::new() };
        this.recompute();
        // mất focus (bấm ra ngoài / Alt+Tab) → đóng; ân hạn ngay sau khi mở để tránh đóng oan
        let sub = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                return;
            }
            if this.shown_at.elapsed() < GRACE {
                if let Some(hw) = sys::hwnd_of(window) {
                    sys::force_front(hw);
                    window.focus(&this.focus, cx);
                }
                return;
            }
            window.remove_window();
            after_close(cx, "mat focus");
        });
        this._subs.push(sub);
        this
    }

    fn recompute(&mut self) {
        let path = core::path_hit(&self.query);
        self.hits = core::search_with(&self.query, self.apps, path);
        self.selected = 0;
    }

    fn move_sel(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.hits.len();
        if n == 0 {
            return;
        }
        self.selected = ((self.selected as isize + delta).rem_euclid(n as isize)) as usize;
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }

    fn run_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hit) = self.hits.get(self.selected).cloned() else { return };
        window.remove_window();
        after_close(cx, "chon");
        // hoãn 1 nhịp để cửa sổ ẩn hẳn rồi mới mở app / chụp / hiện cửa sổ chính
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(Duration::from_millis(40)).await;
            cx.update(|cx| execute(cx, hit.kind, hit.payload));
        })
        .detach();
    }

    fn on_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        match k.key.as_str() {
            "escape" => {
                window.remove_window();
                after_close(cx, "esc");
            }
            "up" => self.move_sel(-1, cx),
            "down" => self.move_sel(1, cx),
            "tab" => self.move_sel(if k.modifiers.shift { -1 } else { 1 }, cx),
            "enter" => self.run_selected(window, cx),
            "v" if k.modifiers.control || k.modifiers.platform => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let clean: String = text.chars().filter(|c| !c.is_control()).collect();
                    if !clean.is_empty() {
                        self.query.push_str(&clean);
                        self.recompute();
                        self.scroll.scroll_to_item(0);
                        cx.notify();
                    }
                }
            }
            "backspace" => {
                if k.modifiers.control || k.modifiers.platform {
                    if !self.query.is_empty() {
                        self.query.clear();
                        self.recompute();
                        self.scroll.scroll_to_item(0);
                        cx.notify();
                    }
                } else if self.query.pop().is_some() {
                    self.recompute();
                    self.scroll.scroll_to_item(0);
                    cx.notify();
                }
            }
            "space" => {
                self.query.push(' ');
                self.recompute();
                self.scroll.scroll_to_item(0);
                cx.notify();
            }
            _ => {
                if k.modifiers.control || k.modifiers.alt || k.modifiers.platform {
                    return;
                }
                if let Some(c) = &k.key_char {
                    if !c.is_empty() && !c.chars().any(char::is_control) {
                        self.query.push_str(c);
                        self.recompute();
                        self.scroll.scroll_to_item(0);
                        cx.notify();
                    }
                }
            }
        }
    }
}

impl Render for SpotWin {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = theme(cx);
        let p = &th.css;
        let clear = synk_ui::theme::alpha(p.s3, 0.);
        let me = cx.entity();

        // ---------------- thanh tìm kiếm
        let empty = self.query.is_empty();
        let search = div()
            .flex_none()
            .h(px(58.))
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(icon("cb-search", 17., p.t2))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .flex()
                    .items_center()
                    .gap(px(1.))
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .text_color(if empty { p.t3 } else { p.t1 })
                    .child(if empty { "Tìm ứng dụng, hành động, phép tính hoặc tìm trên web…".to_string() } else { self.query.clone() })
                    .child(div().flex_none().w(px(1.5)).h(px(19.)).bg(p.ok)),
            )
            .child(
                div()
                    .flex_none()
                    .h(px(20.))
                    .px(px(7.))
                    .rounded(px(999.))
                    .bg(p.s2)
                    .border_1()
                    .border_color(p.line2)
                    .flex()
                    .items_center()
                    .font_family(FONT_MONO)
                    .text_size(px(10.))
                    .text_color(p.t3)
                    .child("Esc"),
            );

        // ---------------- danh sách kết quả (có nhãn nhóm theo loại)
        let mut list = div()
            .id("spot-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(8.))
            .py(px(4.))
            .flex()
            .flex_col();
        if self.hits.is_empty() {
            list = list.child(
                div()
                    .py(px(54.))
                    .flex()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(p.t3)
                    .child("Không có kết quả — gõ tên app, phép tính (vd 2+2), hoặc ? để tìm trên web"),
            );
        }
        let mut prev_kind: Option<HitKind> = None;
        for (i, hit) in self.hits.iter().enumerate() {
            let first_of_kind = prev_kind != Some(hit.kind);
            prev_kind = Some(hit.kind);
            let selected = i == self.selected;
            let mut item = div().flex().flex_col().flex_none();
            if first_of_kind {
                item = item.child(
                    div()
                        .px(px(10.))
                        .pt(px(if i == 0 { 4. } else { 8. }))
                        .pb(px(4.))
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.t3)
                        .whitespace_nowrap()
                        .child(hit.kind.label().to_uppercase()),
                );
            }
            let fg = if selected { p.t1 } else { p.t2 };
            let glyph: AnyElement = match hit.kind {
                HitKind::Calc => div().font_family(FONT_MONO).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.ok).child("=").into_any_element(),
                HitKind::App => {
                    let pal = [th.cat.cpu, th.cat.gpu, th.cat.ram, th.cat.ssd, th.cat.net];
                    let sum: usize = hit.title.bytes().map(|b| b as usize).sum();
                    let c = pal[sum % pal.len()];
                    div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(c).child(initials(&hit.title)).into_any_element()
                }
                _ => {
                    if hit.icon.starts_with("cb-") {
                        icon(&hit.icon, 16., fg).into_any_element()
                    } else {
                        lin(&hit.icon, 16., fg).into_any_element()
                    }
                }
            };
            let idx = i;
            let me_click = me.clone();
            let me_hover = me.clone();
            let title_font = if hit.kind == HitKind::Calc { FONT_MONO } else { FONT_UI };
            let row = div()
                .id(SharedString::from(format!("spot-row-{i}")))
                .h(px(48.))
                .px(px(10.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .gap(px(10.))
                .cursor_pointer()
                .bg(if selected { p.s3 } else { clear })
                .border_1()
                .border_color(if selected { p.line2 } else { clear })
                .child(
                    div()
                        .flex_none()
                        .size(px(30.))
                        .rounded(px(8.))
                        .bg(if selected { p.s2 } else { p.s3 })
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(glyph),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(
                            div()
                                .font_family(title_font)
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(px(18.))
                                .text_color(p.t1)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(hit.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .line_height(px(15.))
                                .text_color(p.t3)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(hit.subtitle.clone()),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(10.))
                        .text_color(if selected { p.t2 } else { p.t3 })
                        .whitespace_nowrap()
                        .child(if selected { format!("{} · Enter", hit.kind.label()) } else { hit.kind.label().to_string() }),
                )
                .on_mouse_move(move |_, _, cx| {
                    me_hover.update(cx, |t, cx| {
                        if t.selected != idx {
                            t.selected = idx;
                            cx.notify();
                        }
                    });
                })
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    me_click.update(cx, |t, cx| {
                        t.selected = idx;
                        t.run_selected(window, cx);
                    });
                });
            item = item.child(row);
            list = list.child(item);
        }

        // ---------------- chân: gợi ý phím + số kết quả
        let footer = div()
            .flex_none()
            .h(px(30.))
            .px(px(14.))
            .border_t_1()
            .border_color(p.line)
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(10.))
            .text_color(p.t3)
            .child("↑↓ chọn · Enter mở · Esc đóng")
            .child(format!("S.ynk Spotlight · {} kết quả", self.hits.len()));

        let focus = self.focus.clone();
        div()
            .id("spot-root")
            .size_full()
            .font_family(FONT_UI)
            .text_color(p.t1)
            .bg(p.s1)
            .rounded(px(R))
            .border_1()
            .border_color(p.line2)
            .overflow_hidden()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .cursor_text()
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.on_key(e, window, cx)))
            .on_click(move |_, window, cx| {
                window.focus(&focus, cx);
            })
            .child(search)
            .child(div().flex_none().h(px(1.)).bg(p.line))
            .child(list)
            .child(footer)
    }
}

fn initials(name: &str) -> String {
    let mut out = String::new();
    for w in name.split_whitespace() {
        if let Some(c) = w.chars().next() {
            if c.is_alphanumeric() {
                out.extend(c.to_uppercase());
                if out.chars().count() >= 2 {
                    break;
                }
            }
        }
    }
    if out.is_empty() {
        out.push('?');
    }
    out
}

/// `--chup-spot <file.png>`: mở Spotlight, chờ vẽ xong, chụp vùng vẽ ra PNG rồi thoát (dev, xem bằng mắt).
pub fn shot_test(cx: &mut App, out: std::path::PathBuf) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(400)).await;
        cx.update(|cx| open(cx));
        cx.background_executor().timer(Duration::from_millis(900)).await;
        cx.update(|cx| {
            let h = cx.try_global::<Spot>().and_then(|s| s.win);
            if let Some(h) = h {
                let _ = h.update(cx, |_, window, _| {
                    let r = synk_ui::shot::hwnd_of(window).ok_or("khong co HWND".to_string()).and_then(|hw| synk_ui::shot::capture(hw, &out));
                    log(format!("chup spotlight: {r:?} → {}", out.display()));
                });
            }
            cx.quit();
        });
    })
    .detach();
}
