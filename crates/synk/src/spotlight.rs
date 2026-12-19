//! Spotlight của S.ynk — thanh tìm kiếm nhanh nổi, kiểu macOS Spotlight.
//! Mở/đóng bằng phím toàn máy `Alt+Space` (đổi trong tab Chụp › Phím tắt & lưu) hoặc menu khay.
//! Cửa sổ PopUp trong suốt, bo 18 px theo token S.ynk, đặt giữa phía trên màn hình có con trỏ.
//! Gõ để lọc tức thì (máy tính · hành động S.ynk · app Start Menu · đường dẫn/URL · tìm web dự phòng);
//! ↑↓ chọn, Enter mở, Esc hoặc mất focus thì đóng. Lõi tìm kiếm nằm ở `synk_core::spotlight`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::*;
use synk_core::spotlight::widgets::{self as wcore, SpotWidgetsCfg, WidgetData};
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

/// Quét sẵn danh sách ứng dụng + tiến trình ở luồng nền lúc khởi động (widget Spotlight mở là có số).
pub fn warm() {
    core::warm_apps();
    std::thread::spawn(|| {
        let _ = synk_core::procs::snapshot();
    });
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
    wcore::set_active(false);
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
    /// chuỗi phím thô (dùng cho máy tính, đường dẫn, URL, tiền tố `=`/`?`, tìm web và chấm điểm app)
    raw: String,
    /// chuỗi hiển thị / đã qua Telex (trùng `raw` khi tắt Telex)
    query: String,
    telex: bool,
    hits: Vec<Hit>,
    selected: usize,
    focus: FocusHandle,
    shown_at: Instant,
    scroll: ScrollHandle,
    apps: Arc<Vec<core::AppEntry>>,
    wcfg: SpotWidgetsCfg,
    wdata: WidgetData,
    /// yêu cầu thu thập widget ngay (vừa xoá hết truy vấn), gộp vào tick để không thu thập chồng nhau
    pending_widgets: bool,
    wscroll: ScrollHandle,
    _subs: Vec<Subscription>,
    _tasks: Vec<Task<()>>,
}

impl SpotWin {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        window.set_window_title("S.ynk · Tìm kiếm nhanh");
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        core::refresh_apps_if_stale();
        let apps = core::apps();
        let raw = std::env::var("SYNK_SPOT_Q").unwrap_or_default();
        let telex = core::telex_enabled();
        let query = if telex { synk_core::telex::typed_from_raw(&raw) } else { raw.clone() };
        let wcfg = SpotWidgetsCfg::load();
        wcore::set_active(true);
        let wdata = if raw.is_empty() && WidgetData::any_enabled(&wcfg) { wcore::collect_fast(&wcfg) } else { WidgetData::default() };
        let mut this = Self {
            raw,
            query,
            telex,
            hits: Vec::new(),
            selected: 0,
            focus: focus.clone(),
            shown_at: Instant::now(),
            scroll: ScrollHandle::new(),
            apps,
            wcfg,
            wdata,
            pending_widgets: false,
            wscroll: ScrollHandle::new(),
            _subs: Vec::new(),
            _tasks: Vec::new(),
        };
        this.recompute();
        // số liệu widget sống ~1 s/lần, chỉ thu thập khi ô tìm kiếm trống + hàng widget bật; task bị huỷ khi đóng
        let tick = cx.spawn_in(window, async move |this, cx| {
            let mut last_collect: Option<Instant> = None;
            loop {
                let lc = last_collect;
                let (cfg, wait_ms) = this
                    .update(cx, |t, cx| {
                        core::refresh_apps_if_stale();
                        // danh sách app nền quét xong thì cập nhật ngay và vẽ lại, giữ lựa chọn theo payload
                        let fresh = core::apps();
                        if !Arc::ptr_eq(&t.apps, &fresh) {
                            t.apps = fresh;
                            t.reload_apps_keep_selection();
                            cx.notify();
                        }
                        if t.raw.is_empty() && WidgetData::any_enabled(&t.wcfg) {
                            let due = t.pending_widgets || lc.is_none_or(|x| x.elapsed() >= Duration::from_secs(1));
                            if due {
                                t.pending_widgets = false;
                                return (Some(t.wcfg.clone()), 1000u64);
                            }
                            let rem = lc.map(|x| 1000u64.saturating_sub(x.elapsed().as_millis() as u64)).unwrap_or(0).max(20);
                            return (None, rem);
                        }
                        t.pending_widgets = false;
                        (None, if t.raw.is_empty() { 500 } else { 120 })
                    })
                    .ok()
                    .unwrap_or((None, 500));
                if let Some(c) = cfg {
                    last_collect = Some(Instant::now());
                    let data = cx.background_spawn(async move { wcore::collect(&c) }).await;
                    let alive = this
                        .update(cx, |t, cx| {
                            if t.raw.is_empty() && WidgetData::any_enabled(&t.wcfg) {
                                t.wdata = data;
                                cx.notify();
                            }
                        })
                        .is_ok();
                    if !alive {
                        break;
                    }
                }
                cx.background_executor().timer(Duration::from_millis(wait_ms)).await;
            }
        });
        this._tasks.push(tick);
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

    fn fill_hits(&mut self, keep_selection: bool) {
        let prev = if keep_selection { self.hits.get(self.selected).map(|h| (h.kind, h.payload.clone())) } else { None };
        let path = core::path_hit(&self.raw);
        self.hits = core::search_with_telex(&self.raw, &self.query, &self.apps, path);
        self.selected = prev.and_then(|(k, p)| self.hits.iter().position(|h| h.kind == k && h.payload == p)).unwrap_or(0);
    }

    fn recompute(&mut self) {
        // đọc lại ảnh chụp mới nhất (rẻ: chỉ clone Arc) để thấy kết quả quét nền AppsFolder
        let fresh = core::apps();
        if !Arc::ptr_eq(&self.apps, &fresh) {
            self.apps = fresh;
        }
        self.fill_hits(false);
    }

    fn reload_apps_keep_selection(&mut self) {
        self.fill_hits(true);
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
            "v" if (k.modifiers.control || k.modifiers.platform) && !k.modifiers.alt => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let clean: String = text.chars().filter(|c| !c.is_control()).collect();
                    if !clean.is_empty() {
                        self.raw.push_str(&clean);
                        self.query.push_str(&clean);
                        self.recompute();
                        self.scroll.scroll_to_item(0);
                        cx.notify();
                    }
                }
            }
            "backspace" => {
                if k.modifiers.control || k.modifiers.platform {
                    if !self.raw.is_empty() {
                        self.raw.clear();
                        self.query.clear();
                        self.pending_widgets = true;
                        self.recompute();
                        self.scroll.scroll_to_item(0);
                        cx.notify();
                    }
                } else if self.raw.pop().is_some() {
                    self.query = if self.telex { synk_core::telex::typed_from_raw(&self.raw) } else { self.raw.clone() };
                    if self.raw.is_empty() {
                        self.pending_widgets = true;
                    }
                    self.recompute();
                    self.scroll.scroll_to_item(0);
                    cx.notify();
                }
            }
            "space" => {
                self.raw.push(' ');
                self.query.push(' ');
                self.recompute();
                self.scroll.scroll_to_item(0);
                cx.notify();
            }
            _ => {
                let altgr = k.modifiers.control && k.modifiers.alt && !k.modifiers.platform;
                if !altgr && (k.modifiers.control || k.modifiers.alt || k.modifiers.platform) {
                    return;
                }
                if let Some(c) = &k.key_char {
                    if !c.is_empty() && !c.chars().any(char::is_control) {
                        for cc in c.chars() {
                            self.raw.push(cc);
                            if self.telex {
                                if !synk_core::telex::push(&mut self.query, cc) {
                                    self.query.push(cc);
                                }
                            } else {
                                self.query.push(cc);
                            }
                        }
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
        let empty = self.raw.is_empty();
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
                    .child(if empty { "Tìm ứng dụng, hành động, phép tính hoặc tìm trên web…".to_string() } else { tail_chars(&self.query, 68) })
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
        let mut root = div()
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
            });
        root = root.child(search).child(div().flex_none().h(px(1.)).bg(p.line));
        if empty && WidgetData::any_enabled(&self.wcfg) {
            root = root.child(self.widgets_bar(th));
        }
        root.child(list).child(footer)
    }
}

impl SpotWin {
    /// Hàng widget hệ thống dưới ô tìm kiếm (chỉ hiện khi chưa gõ gì): cuộn gọn nhiều dòng khi bật nhiều widget.
    fn widgets_bar(&self, th: &synk_ui::theme::Theme) -> impl IntoElement {
        let p = &th.css;
        let d = &self.wdata;
        let mut cards: Vec<(f32, AnyElement)> = Vec::new();
        let push = |w: f32, el: AnyElement, cards: &mut Vec<(f32, AnyElement)>| cards.push((w, el));
        for it in self.wcfg.items.iter().filter(|i| i.on) {
            if it.is_custom() {
                let out = d.custom.get(&it.id);
                let (text, err, running) = match out {
                    Some(o) => (if o.text.is_empty() { "—".to_string() } else { o.text.clone() }, o.err, o.running),
                    None => ("Đang chạy…".to_string(), false, true),
                };
                let accent = if err { p.bad } else { p.acc };
                let sub = if err { "Lỗi".to_string() } else if running && out.is_none() { String::new() } else { format!("mỗi {}", wcore::fmt_interval(it.secs)) };
                push(132., w_simple(th, &it.label(), text, sub, accent, 132.), &mut cards);
                continue;
            }
            match it.id.as_str() {
                "cpu" => {
                    let v = if d.has_metrics { wcore::fmt_pct(d.cpu) } else { "—".into() };
                    push(80., w_simple(th, "CPU", v, "sử dụng".into(), th.cat.cpu, 80.), &mut cards);
                }
                "ram" => {
                    if d.has_metrics {
                        let pct = if d.ram_total > 0 { d.ram_used as f64 / d.ram_total as f64 * 100.0 } else { 0.0 };
                        push(92., w_simple(th, "Bộ nhớ", wcore::fmt_gb(d.ram_used), format!("đang dùng · {pct:.0}%"), th.cat.ram, 92.), &mut cards);
                    } else {
                        push(92., w_simple(th, "Bộ nhớ", "—".into(), "đang dùng".into(), th.cat.ram, 92.), &mut cards);
                    }
                }
                "disk" => {
                    let letter = if d.disk_letter == '\0' { 'C' } else { d.disk_letter };
                    push(98., w_simple(th, "Ổ đĩa trống", wcore::fmt_gb(d.disk_free), format!("ổ {letter}:"), th.cat.ssd, 98.), &mut cards);
                }
                "top_cpu" => {
                    let rows: Vec<(String, String, Option<String>)> =
                        d.top_cpu.iter().take(3).map(|x| (x.name.clone(), wcore::fmt_pct(x.cpu), None)).collect();
                    push(170., w_rows(th, "Top CPU", rows, "Chưa có tiến trình", th.cat.cpu, 170., false), &mut cards);
                }
                "top_mem" => {
                    let rows: Vec<(String, String, Option<String>)> =
                        d.top_mem.iter().take(3).map(|x| (x.name.clone(), wcore::fmt_mb(x.ram), Some(initials(&x.name)))).collect();
                    push(170., w_rows(th, "Top bộ nhớ", rows, "Chưa có tiến trình", th.cat.ram, 170., true), &mut cards);
                }
                "clock" => push(96., w_simple(th, "Giờ", if d.time.is_empty() { "—".into() } else { d.time.clone() }, d.date.clone(), p.t2, 96.), &mut cards),
                "battery" => match d.battery {
                    Some((pct, charging, plugged)) => {
                        let sub = if charging { "Đang sạc" } else if plugged { "Đã cắm sạc" } else { "Dùng pin" };
                        push(92., w_simple(th, "Pin", format!("{pct}%"), sub.into(), if charging || plugged { p.ok } else { p.warn }, 92.), &mut cards);
                    }
                    None => push(98., w_simple(th, "Pin", "—".into(), "Không có pin".into(), p.t3, 98.), &mut cards),
                },
                "net" => {
                    let name = if d.net_name.is_empty() { "Mạng".into() } else { d.net_name.clone() };
                    push(126., w_simple(th, &name, format!("↓ {}", wcore::fmt_speed(d.net_down)), format!("↑ {}", wcore::fmt_speed(d.net_up)), th.cat.net, 126.), &mut cards);
                }
                "gpu" => push(86., w_simple(th, "GPU", d.gpu.map(|g| format!("{g}%")).unwrap_or_else(|| "—".into()), "sử dụng".into(), th.cat.gpu, 86.), &mut cards),
                "temp" => {
                    let (val, sub) = match (d.cpu_temp, d.ssd_temp) {
                        (Some(c), Some(s)) => (format!("{c:.0}°C"), format!("ước lượng · SSD {s:.0}°C")),
                        (Some(c), None) => (format!("{c:.0}°C"), "CPU · ước lượng".into()),
                        (None, Some(s)) => (format!("{s:.0}°C"), "SSD".into()),
                        (None, None) => ("—".into(), "Không đo được".into()),
                    };
                    push(96., w_simple(th, "Nhiệt độ", val, sub, p.temp, 96.), &mut cards);
                }
                "uptime" => push(112., w_simple(th, "Uptime", wcore::fmt_uptime(d.uptime_secs), "máy đã chạy".into(), p.t2, 112.), &mut cards),
                "bt" => {
                    let rows: Vec<(String, String, Option<String>)> = d.bt.iter().take(2).map(|(n, b)| (n.clone(), b.map(|v| format!("{v}%")).unwrap_or_else(|| "—".into()), None)).collect();
                    push(158., w_rows(th, "Pin Bluetooth", rows, "Không có thiết bị", th.cat.net, 158., false), &mut cards);
                }
                "drives" => {
                    let rows: Vec<(String, String, Option<String>)> =
                        d.ext_drives.iter().take(2).map(|(l, free, _)| (format!("Ổ {l}:"), wcore::fmt_gb(*free), None)).collect();
                    push(148., w_rows(th, "Ổ ngoài", rows, "Chưa cắm ổ USB", th.cat.ssd, 148., false), &mut cards);
                }
                _ => {}
            }
        }
        // ước lượng số hàng theo bề rộng thẻ để biết có cần gợi ý cuộn không (2 hàng = 200 px)
        let avail = W - 22.;
        let (mut x, mut rows) = (0f32, 1usize);
        for (w, _) in &cards {
            let next = if x > 0. { x + 8. + *w } else { *w };
            if x > 0. && next > avail {
                rows += 1;
                x = *w;
            } else {
                x = next;
            }
        }
        let many = rows > 2;
        let bar = div()
            .id("spot-wbar")
            .flex_none()
            .max_h(px(208.))
            .overflow_y_scroll()
            .track_scroll(&self.wscroll)
            .px(px(10.))
            .py(px(8.))
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .children(cards.into_iter().map(|(_, e)| e));
        let mut outer = div().flex_none().flex().flex_col().border_b_1().border_color(p.line).child(bar);
        if many {
            outer = outer.child(div().px(px(12.)).pb(px(3.)).text_size(px(9.)).text_color(p.t3).child("↕ Cuộn xuống để xem thêm widget"));
        }
        outer
    }
}

fn w_head(th: &synk_ui::theme::Theme, title: &str, accent: Rgba) -> Div {
    let p = &th.css;
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .flex_none()
        .child(div().size(px(5.)).rounded(px(3.)).bg(accent))
        .child(div().text_size(px(9.5)).font_weight(FontWeight::SEMIBOLD).text_color(p.t3).whitespace_nowrap().overflow_hidden().child(title.to_string()))
}

fn w_simple(th: &synk_ui::theme::Theme, title: &str, value: String, sub: String, accent: Rgba, width: f32) -> AnyElement {
    let p = &th.css;
    div()
        .flex_none()
        .w(px(width))
        .h(px(88.))
        .px(px(9.))
        .py(px(7.))
        .rounded(px(10.))
        .bg(p.s2)
        .border_1()
        .border_color(p.line)
        .flex()
        .flex_col()
        .gap(px(4.))
        .overflow_hidden()
        .child(w_head(th, title, accent))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(1.))
                .child(div().font_family(FONT_MONO).text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).whitespace_nowrap().overflow_hidden().child(value))
                .child(div().text_size(px(9.)).text_color(p.t3).whitespace_nowrap().overflow_hidden().child(sub)),
        )
        .into_any_element()
}

fn w_rows(th: &synk_ui::theme::Theme, title: &str, rows: Vec<(String, String, Option<String>)>, empty: &str, accent: Rgba, width: f32, badge: bool) -> AnyElement {
    let p = &th.css;
    let mut body = div().flex_1().min_h_0().flex().flex_col().justify_center().gap(px(1.5)).overflow_hidden();
    if rows.is_empty() {
        body = body.child(div().text_size(px(9.5)).text_color(p.t3).whitespace_nowrap().overflow_hidden().child(empty.to_string()));
    }
    for (name, value, mono) in rows {
        let mut row = div().flex().items_center().gap(px(4.)).min_w_0().h(px(15.));
        if badge {
            if let Some(c) = mono.as_deref().and_then(|s| s.chars().next()) {
                let pal = [th.cat.cpu, th.cat.gpu, th.cat.ram, th.cat.ssd, th.cat.net];
                let sum: usize = name.bytes().map(|b| b as usize).sum();
                let bc = pal[sum % pal.len()];
                row = row.child(
                    div()
                        .flex_none()
                        .size(px(13.))
                        .rounded(px(4.))
                        .bg(synk_ui::theme::alpha(bc, 0.22))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(7.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(bc)
                        .child(c.to_uppercase().to_string()),
                );
            }
        }
        row = row
            .child(div().flex_1().min_w_0().text_size(px(9.5)).text_color(p.t2).whitespace_nowrap().overflow_hidden().child(name))
            .child(div().flex_none().font_family(FONT_MONO).text_size(px(9.5)).text_color(p.t1).child(value));
        body = body.child(row);
    }
    div()
        .flex_none()
        .w(px(width))
        .h(px(88.))
        .px(px(9.))
        .py(px(7.))
        .rounded(px(10.))
        .bg(p.s2)
        .border_1()
        .border_color(p.line)
        .flex()
        .flex_col()
        .gap(px(4.))
        .overflow_hidden()
        .child(w_head(th, title, accent))
        .child(body)
        .into_any_element()
}

/// Giữ phần cuối chuỗi khi dài để caret/lệnh mới gõ không bị che.
fn tail_chars(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        s.to_string()
    } else {
        let skip = n - max + 1;
        format!("…{}", s.chars().skip(skip).collect::<String>())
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
