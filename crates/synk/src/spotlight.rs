//! Spotlight của S.ynk — thanh tìm kiếm nhanh nổi, kiểu macOS Spotlight.
//! Mở/đóng bằng phím toàn máy `Alt+Space` (đổi trong tab Chụp › Phím tắt & lưu) hoặc menu khay.
//! Cửa sổ PopUp trong suốt, bo 18 px theo token S.ynk, đặt giữa phía trên màn hình có con trỏ.
//! Gõ để lọc tức thì (máy tính · hành động S.ynk · app Start Menu · đường dẫn/URL · tìm web dự phòng);
//! ↑↓ chọn, Enter mở, Esc hoặc mất focus thì đóng. Lõi tìm kiếm nằm ở `synk_core::spotlight`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::*;
use synk_core::spotlight::clip as spot_clip;
use synk_core::spotlight::confirm;
use synk_core::spotlight::files as spot_files;
use synk_core::spotlight::icons as spot_icons;
use synk_core::spotlight::layout::{self, SnapZone};
use synk_core::spotlight::prefs::{self as spot_prefs, UserPrefs};
use synk_core::spotlight::snippets as spot_snippets;
use synk_core::spotlight::sysact as spot_sysact;
use synk_core::spotlight::uninstall::{self as spot_uninstall, UninstallOutcome};
use synk_core::spotlight::widgets::{self as wcore, SpotWidgetsCfg, WidgetData};
use synk_core::spotlight::window as spot_window;
use synk_core::spotlight::{self as core, Hit, HitKind, RowAction};
use synk_ui::icons::{icon, lin};
use synk_ui::theme::{theme, FONT_MONO, FONT_UI};

use crate::sys::{self, log};

const W: f32 = 680.;
const R: f32 = 18.;
/// Ân hạn ngay sau khi mở: Windows hay báo mất focus giả 1 nhịp.
const GRACE: Duration = Duration::from_millis(180);
/// Giới hạn ảnh icon giữ trong bộ nhớ (48×48×4 ≈ 9 KB mỗi cái).
const ICON_MEM_MAX: usize = 128;

#[derive(Default)]
pub struct Spot {
    win: Option<WindowHandle<SpotWin>>,
    opening: bool,
    /// HWND cửa sổ đang focus trước khi Spotlight mở (đích để dán / xếp cửa sổ)
    prev_hwnd: Option<isize>,
}

impl Global for Spot {}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Ghi nhớ góc trên-trái cửa sổ (px logic, đúng dạng `WindowBounds` để mở lại không trôi):
/// dùng `window_bounds()` của GPUI (bù viền cửa sổ từ `GetWindowPlacement`), không dùng
/// `bounds().origin` hay `GetWindowRect` vì lệch khung bóng DWM sau mỗi lần mở/đóng.
/// Lưu kèm scale + work vật lý của monitor chứa cửa sổ để khôi phục đúng trên multi-DPI.
fn remember_window_pos(window: &Window) {
    let b = window.window_bounds().get_bounds();
    let o = b.origin;
    let pos = spot_window::Pos { x: f32::from(o.x), y: f32::from(o.y) };
    if !pos.x.is_finite() || !pos.y.is_finite() {
        return;
    }
    let scale = window.scale_factor();
    let scale = if scale.is_finite() && scale > 0.1 && scale < 10. { scale } else { 1.0 };
    let cx = ((pos.x + f32::from(b.size.width) / 2.) * scale).round() as i32;
    let cy = ((pos.y + f32::from(b.size.height) / 2.) * scale).round() as i32;
    let work_phys = sys::monitor_at(Some((cx, cy))).map(|m| spot_window::WorkArea {
        left: m.work.left as f32,
        top: m.work.top as f32,
        right: m.work.right as f32,
        bottom: m.work.bottom as f32,
    });
    spot_window::save_placement(spot_window::WindowPlacement { pos, scale: Some(scale), work_phys });
}

/// Quét sẵn danh sách ứng dụng + tiến trình ở luồng nền lúc khởi động (widget Spotlight mở là có số).
/// Nếu lịch sử bộ nhớ tạm đang bật thì bật luồng theo dõi clipboard; nạp/ quét chỉ mục tệp ở nền.
pub fn warm() {
    core::warm_apps();
    let prefs = spot_prefs::load_prefs();
    if prefs.clip_enabled || spot_clip::preview_dir().exists() {
        spot_clip::maintain_previews();
    }
    spot_clip::configure(prefs.clip_enabled);
    spot_files::refresh_if_stale();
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
    // nhớ cửa sổ đang focus TRƯỚC khi Spotlight chiếm focus (để dán / xếp sau khi đóng)
    let prev = sys::foreground_hwnd();
    cx.default_global::<Spot>().prev_hwnd = prev;
    let prefs = spot_prefs::load_prefs();
    let (w, h) = spot_window::window_size(prefs.compact);
    let mon = sys::monitor_at(None);
    let mons = sys::monitors();
    let monitors: Vec<spot_window::MonitorGeom> = mons
        .iter()
        .map(|m| spot_window::MonitorGeom {
            work_phys: spot_window::WorkArea { left: m.work.left as f32, top: m.work.top as f32, right: m.work.right as f32, bottom: m.work.bottom as f32 },
            scale: m.scale,
        })
        .collect();
    let cursor_wa = mon.as_ref().map(|m| {
        let s = m.scale;
        spot_window::WorkArea { left: m.work.left as f32 / s, top: m.work.top as f32 / s, right: m.work.right as f32 / s, bottom: m.work.bottom as f32 / s }
    });
    let display_id_for = |cx: &App, m: &sys::Mon| -> Option<gpui_kit::DisplayId> {
        let s = m.scale;
        cx.displays()
            .into_iter()
            .find(|d| {
                let o = d.bounds().origin;
                (f32::from(o.x) - m.full.left as f32 / s).abs() < 2. && (f32::from(o.y) - m.full.top as f32 / s).abs() < 2.
            })
            .map(|d| d.id())
    };
    let saved = spot_window::load_placement();
    let (pos, display_id) = match spot_window::restore_placement(saved.as_ref(), w, h, &monitors) {
        Some(r) => {
            // `restore_placement` trả luôn monitor đã chọn → display_id cùng đúng một monitor
            let did = mons.get(r.monitor_index).and_then(|m| display_id_for(cx, m));
            (r.pos, did)
        }
        None => match (&mon, cursor_wa) {
            (Some(m), Some(wa)) => (spot_window::center_top(wa, w, h), display_id_for(cx, m)),
            _ => (spot_window::Pos { x: 100., y: 100. }, None),
        },
    };
    let origin = point(px(pos.x), px(pos.y));
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds { origin, size: size(px(w), px(h)) })),
        titlebar: None,
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        is_movable: true,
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
    let _ = h.update(cx, |_, window, _| {
        remember_window_pos(window);
        window.remove_window();
    });
    after_close(cx, why);
}

fn after_close(cx: &mut App, why: &str) {
    cx.default_global::<Spot>().win = None;
    cx.default_global::<Spot>().prev_hwnd = None;
    wcore::set_active(false);
    log(format!("spotlight: dong ({why})"));
}

/// Gửi Ctrl+V sau khi đã kiểm tra lại đích còn hợp lệ và vẫn là foreground (tránh dán nhầm cửa sổ).
fn send_paste_checked(t: isize) {
    if !sys::can_send_paste(sys::valid_target(t), sys::is_foreground(t)) {
        log("spotlight: dich dan khong con la foreground → chi chep clipboard");
        sys::tell_user("Không dán được — cửa sổ đích đã đổi. Nội dung đã được chép vào bộ nhớ tạm.");
        return;
    }
    if !sys::send_ctrl_v() {
        log("spotlight: SendInput Ctrl+V that bai");
        sys::tell_user("Không gửi được tổ hợp dán — nội dung đã được chép vào bộ nhớ tạm.");
    }
}

/// Dán văn bản vào cửa sổ đích (nếu còn hợp lệ): đưa cửa sổ lên trước, đặt clipboard, gửi Ctrl+V.
/// Không có đích hợp lệ → chỉ chép vào clipboard.
fn paste_text_to_target(target: Option<isize>, text: String) {
    let valid = target.filter(|t| sys::valid_target(*t));
    if let Some(t) = valid {
        sys::show_front_raw(t);
        std::thread::sleep(Duration::from_millis(70));
        if let Err(e) = synk_core::capture::set_text(&text) {
            log(format!("spotlight: dat clipboard loi: {e}"));
            return;
        }
        std::thread::sleep(Duration::from_millis(70));
        send_paste_checked(t);
    } else if let Err(e) = synk_core::capture::set_text(&text) {
        log(format!("spotlight: chep loi: {e}"));
    }
}

/// Dán một mục lịch sử bộ nhớ tạm (văn bản / tệp / ảnh) vào cửa sổ đích; không có đích → chỉ đặt clipboard.
fn paste_clip_entry_to_target(target: Option<isize>, entry: spot_clip::ClipEntry) {
    let valid = target.filter(|t| sys::valid_target(*t));
    if let Some(t) = valid {
        sys::show_front_raw(t);
        std::thread::sleep(Duration::from_millis(70));
        if let Err(e) = spot_clip::write_entry_to_clipboard(&entry) {
            log(format!("spotlight: dat clipboard loi: {e}"));
            return;
        }
        std::thread::sleep(Duration::from_millis(70));
        send_paste_checked(t);
    } else if let Err(e) = spot_clip::write_entry_to_clipboard(&entry) {
        log(format!("spotlight: dat clipboard loi: {e}"));
    }
}

/// Thực thi kết quả đã chọn. Máy tính → chép kết quả; app/URL/tệp → mở bằng Windows; hành động → gọi S.ynk;
/// bộ nhớ tạm / thao tác nhanh / snippet / emoji → dán vào cửa sổ trước đó; lệnh → chạy ẩn ở nền.
fn execute(cx: &mut App, kind: HitKind, payload: String, prev: Option<isize>) {
    match kind {
        HitKind::Calc => {
            let _ = synk_core::capture::set_text(&payload);
            log(format!("spotlight: da chep ket qua {payload}"));
        }
        HitKind::Action => run_action(cx, &payload, prev),
        HitKind::App | HitKind::Url | HitKind::Path | HitKind::Web | HitKind::File => {
            if let Err(e) = core::shell_open(&payload) {
                log(format!("spotlight: mo loi: {e}"));
                sys::tell_user(&e);
            }
        }
        HitKind::Clip => {
            let entry = spot_clip::snapshot().find(&payload).cloned();
            match entry {
                Some(e) => {
                    std::thread::spawn(move || paste_clip_entry_to_target(prev, e));
                }
                None => {
                    sys::tell_user("Mục lịch sử bộ nhớ tạm không còn tồn tại.");
                }
            }
        }
        HitKind::Quick | HitKind::Snippet | HitKind::Emoji => {
            std::thread::spawn(move || paste_text_to_target(prev, payload));
        }
        HitKind::Command => {
            match spot_snippets::decode_command_payload(&payload) {
                Some((shell, expanded)) => {
                    std::thread::spawn(move || {
                        if let Err(e) = spot_snippets::run_expanded(shell, &expanded) {
                            log(format!("spotlight: lenh loi: {e}"));
                            sys::tell_user(&e);
                        }
                    });
                }
                None => log("spotlight: payload lenh khong hop le"),
            }
        }
    }
}

fn run_action(cx: &mut App, id: &str, prev: Option<isize>) {
    if spot_sysact::supports(id) {
        // không gọi Win32 hệ thống (khoá/ngủ/dọn thùng rác/…) trên luồng UI
        let id = id.to_string();
        std::thread::spawn(move || {
            if let Err(e) = spot_sysact::run(&id) {
                log(format!("spotlight: hanh dong he thong {id} loi: {e}"));
                sys::tell_user(&e);
            }
        });
        return;
    }
    if let Some(zone) = SnapZone::from_id(id) {
        let target = prev.filter(|t| sys::valid_target(*t));
        match target {
            Some(t) => {
                if let Err(e) = layout::snap_window(t, zone) {
                    log(format!("spotlight: xep cua so {id} loi: {e}"));
                    sys::tell_user(&e);
                }
            }
            None => {
                let msg = "Không có cửa sổ để xếp — hãy bấm vào cửa sổ cần xếp trước khi mở Spotlight.";
                log(format!("spotlight: {id}: {msg}"));
                sys::tell_user(msg);
            }
        }
        return;
    }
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

/// Menu hành động đang mở cho dòng đang chọn.
struct MenuState {
    /// khoá mục (loại:payload) mà menu gắn với
    hit_key: String,
    items: Vec<core::MenuItem>,
    sel: usize,
    alias_edit: bool,
    alias_buf: String,
    /// xác nhận gỡ cài đặt trong menu (Enter lần nữa mới chạy; Esc / phím khác đóng)
    confirm: Option<confirm::ConfirmState>,
    /// tên app để hiện trong lời nhắc xác nhận gỡ
    app_title: String,
    /// payload của đúng app đã bật xác nhận gỡ (không đọc lại theo dòng đang chọn)
    confirm_payload: Option<String>,
}

/// Tooltip nhỏ kiểu tối (giống lớp phủ chụp).
struct Tip(SharedString);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(6.))
            .bg(rgb(0x1c1c1e))
            .border_1()
            .border_color(rgba(0xffffff2e))
            .text_size(px(11.))
            .line_height(px(16.))
            .text_color(rgb(0xf2f2f5))
            .whitespace_nowrap()
            .child(self.0.clone())
    }
}

fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let t: SharedString = text.into();
    move |_, cx| AnyView::from(cx.new(|_| Tip(t.clone())))
}

/// Giải mã PNG icon (RGBA) → `RenderImage` BGRA dựng sẵn (vẽ ngay, không nháy).
fn decode_icon_png(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let rgba = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut bgra = rgba.into_raw();
    for p in bgra.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    let buf = image::RgbaImage::from_raw(w, h, bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buf)])))
}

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
    prefs: UserPrefs,
    /// icon app thật theo khoá cache (chỉ giữ trong bộ nhớ có giới hạn)
    icons: HashMap<String, Arc<RenderImage>>,
    icon_pending: HashSet<String>,
    icon_miss: HashSet<String>,
    /// ảnh xem trước nhỏ của mục lịch sử bộ nhớ tạm (theo id mục, tối đa vài chục ảnh)
    clip_thumbs: HashMap<String, Arc<RenderImage>>,
    clip_thumb_pending: HashSet<String>,
    menu: Option<MenuState>,
    /// xác nhận trong dòng cho hành động phá huỷ (đăng xuất / khởi động lại / tắt máy / dọn thùng rác)
    confirm: Option<confirm::ConfirmState>,
    /// đúng hit đã bật xác nhận (Enter lần nữa thực thi hit này, không phụ thuộc dòng đang chọn)
    confirm_hit: Option<Hit>,
    /// chế độ cửa sổ gọn (680×360, dòng thấp hơn, ẩn hàng widget)
    compact: bool,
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
        spot_files::refresh_if_stale();
        let apps = core::apps();
        let raw = std::env::var("SYNK_SPOT_Q").unwrap_or_default();
        let telex = core::telex_enabled();
        let query = if telex { synk_core::telex::typed_from_raw(&raw) } else { raw.clone() };
        let prefs = spot_prefs::load_prefs();
        let compact = prefs.compact;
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
            prefs,
            icons: HashMap::new(),
            icon_pending: HashSet::new(),
            icon_miss: HashSet::new(),
            clip_thumbs: HashMap::new(),
            clip_thumb_pending: HashSet::new(),
            menu: None,
            confirm: None,
            confirm_hit: None,
            compact,
            wcfg,
            wdata,
            pending_widgets: false,
            wscroll: ScrollHandle::new(),
            _subs: Vec::new(),
            _tasks: Vec::new(),
        };
        this.recompute(cx);
        // số liệu widget sống ~1 s/lần, chỉ thu thập khi ô tìm kiếm trống + hàng widget bật; task bị huỷ khi đóng
        let tick = cx.spawn_in(window, async move |this, cx| {
            let mut last_collect: Option<Instant> = None;
            loop {
                let lc = last_collect;
                let (cfg, wait_ms) = this
                    .update(cx, |t, cx| {
                        core::refresh_apps_if_stale();
                        // hết hạn xác nhận trong dòng / trong menu gỡ cài đặt thì tự huỷ
                        let now = now_ms();
                        let mut expired = false;
                        if t.confirm.as_ref().is_some_and(|c| !c.alive(now)) {
                            t.clear_confirm();
                            expired = true;
                        }
                        if t.menu.as_ref().and_then(|m| m.confirm.as_ref()).is_some_and(|c| !c.alive(now)) {
                            t.menu = None;
                            expired = true;
                        }
                        if expired {
                            cx.notify();
                        }
                        // danh sách app nền quét xong thì cập nhật ngay và vẽ lại, giữ lựa chọn theo payload
                        let fresh = core::apps();
                        if !Arc::ptr_eq(&t.apps, &fresh) {
                            t.apps = fresh;
                            t.reload_apps_keep_selection(cx);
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
            remember_window_pos(window);
            window.remove_window();
            after_close(cx, "mat focus");
        });
        this._subs.push(sub);
        this
    }

    fn fill_hits(&mut self, keep_selection: bool, cx: &mut Context<Self>) {
        self.clear_confirm();
        let prev = if keep_selection { self.hits.get(self.selected).map(|h| (h.kind, h.payload.clone())) } else { None };
        let path = core::path_hit(&self.raw);
        let now = spot_prefs::now_secs();
        // chỉ đọc clipboard khi truy vấn thật sự cần (thao tác nhanh từ khoá đơn / snippet, lệnh dùng {clip})
        let clip_text: Option<String> = if core::query_needs_clipboard(&self.raw, &self.prefs) {
            cx.read_from_clipboard().and_then(|it| it.text())
        } else {
            None
        };
        let clip_store = if self.prefs.clip_enabled { Some(spot_clip::snapshot()) } else { None };
        let files_snap = if self.prefs.files_enabled { Some(spot_files::snapshot()) } else { None };
        self.hits = core::search_full(
            &self.raw,
            &self.query,
            &self.apps,
            path,
            &self.prefs,
            clip_store.as_deref(),
            files_snap.as_deref().map(|a| a.as_slice()),
            clip_text.as_deref(),
            now,
        );
        self.selected = prev.and_then(|(k, p)| self.hits.iter().position(|h| h.kind == k && h.payload == p)).unwrap_or(0);
        // menu gắn với một dòng cụ thể — dòng biến mất/đổi thì đóng menu
        if let Some(m) = &self.menu {
            let still = self
                .hits
                .get(self.selected)
                .is_some_and(|h| spot_prefs::entry_key(h.kind, &h.payload) == m.hit_key);
            if !still {
                self.menu = None;
            }
        }
    }

    /// Xếp hàng trích icon app thật + ảnh xem trước lịch sử bộ nhớ tạm ở luồng nền (không chặn UI).
    fn request_icons(&mut self, cx: &mut Context<Self>) {
        let mut req: Vec<(String, String)> = Vec::new();
        for h in &self.hits {
            if h.kind != HitKind::App {
                continue;
            }
            let key = spot_icons::icon_key(&h.payload);
            if self.icons.contains_key(&key) || self.icon_miss.contains(&key) || self.icon_pending.contains(&key) {
                continue;
            }
            self.icon_pending.insert(key.clone());
            req.push((h.payload.clone(), key));
        }
        for (target, key) in req {
            cx.spawn(async move |this, cx| {
                let bytes = cx.background_spawn(async move { spot_icons::load_or_extract_png(&target) }).await;
                let _ = this.update(cx, |t, cx| {
                    t.icon_pending.remove(&key);
                    match bytes.as_deref().and_then(decode_icon_png) {
                        Some(img) => {
                            if t.icons.len() >= ICON_MEM_MAX {
                                if let Some(old) = t.icons.keys().next().cloned() {
                                    t.icons.remove(&old);
                                }
                            }
                            t.icons.insert(key, img);
                            cx.notify();
                        }
                        None => {
                            t.icon_miss.insert(key);
                        }
                    }
                });
            })
            .detach();
        }
        // ảnh xem trước cho mục bộ nhớ tạm dạng ảnh
        let image_hits: Vec<String> = self.hits.iter().filter(|h| h.kind == HitKind::Clip && h.icon == "clip-image").map(|h| h.payload.clone()).collect();
        if image_hits.is_empty() {
            return;
        }
        let store = spot_clip::snapshot();
        let mut treq: Vec<(String, String)> = Vec::new();
        for id in image_hits {
            if self.clip_thumbs.contains_key(&id) || self.clip_thumb_pending.contains(&id) {
                continue;
            }
            let Some(entry) = store.find(&id) else { continue };
            if !spot_clip::is_safe_preview_name(&entry.image) {
                continue;
            }
            self.clip_thumb_pending.insert(id.clone());
            treq.push((id, spot_clip::preview_dir().join(&entry.image).display().to_string()));
        }
        for (id, path) in treq {
            cx.spawn(async move |this, cx| {
                let bytes = cx.background_spawn(async move { std::fs::read(path).ok() }).await;
                let _ = this.update(cx, |t, cx| {
                    t.clip_thumb_pending.remove(&id);
                    if let Some(img) = bytes.as_deref().and_then(decode_icon_png) {
                        if t.clip_thumbs.len() >= 32 {
                            if let Some(old) = t.clip_thumbs.keys().next().cloned() {
                                t.clip_thumbs.remove(&old);
                            }
                        }
                        t.clip_thumbs.insert(id, img);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    fn recompute(&mut self, cx: &mut Context<Self>) {
        // đọc lại ảnh chụp mới nhất (rẻ: chỉ clone Arc) để thấy kết quả quét nền AppsFolder + chỉ mục tệp
        let fresh = core::apps();
        if !Arc::ptr_eq(&self.apps, &fresh) {
            self.apps = fresh;
        }
        self.fill_hits(false, cx);
        self.request_icons(cx);
    }

    fn reload_apps_keep_selection(&mut self, cx: &mut Context<Self>) {
        self.fill_hits(true, cx);
        self.request_icons(cx);
    }

    fn clear_confirm(&mut self) {
        self.confirm = None;
        self.confirm_hit = None;
    }

    /// Hit đang chờ xác nhận còn hạn (đúng khoá); Enter phải thực thi hit này, không phải dòng đang chọn.
    fn pending_confirm_hit(&self) -> Option<Hit> {
        let hit = self.confirm_hit.as_ref()?;
        let key = spot_prefs::entry_key(hit.kind, &hit.payload);
        confirm::pending_target(self.confirm.as_ref(), Some(&key), now_ms())?;
        Some(hit.clone())
    }

    fn clear_query(&mut self, cx: &mut Context<Self>) {
        self.raw.clear();
        self.query.clear();
        self.menu = None;
        self.clear_confirm();
        self.pending_widgets = true;
        self.recompute(cx);
        self.scroll.scroll_to_item(0);
        cx.notify();
    }

    fn move_sel(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.hits.len();
        if n == 0 {
            return;
        }
        self.clear_confirm();
        self.selected = ((self.selected as isize + delta).rem_euclid(n as isize)) as usize;
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }

    fn record_use(&mut self, hit: &Hit) {
        let now = spot_prefs::now_secs();
        if self.prefs.record_use(hit.kind, &hit.payload, now) {
            spot_prefs::save_prefs(&self.prefs);
        }
    }

    fn run_hit(&mut self, hit: Hit, window: &mut Window, cx: &mut Context<Self>) {
        let prev = cx.try_global::<Spot>().and_then(|s| s.prev_hwnd);
        remember_window_pos(window);
        self.menu = None;
        self.clear_confirm();
        window.remove_window();
        after_close(cx, "chon");
        // hoãn 1 nhịp để cửa sổ ẩn hẳn rồi mới mở app / chụp / dán / hiện cửa sổ chính
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(Duration::from_millis(40)).await;
            cx.update(|cx| execute(cx, hit.kind, hit.payload, prev));
        })
        .detach();
    }

    fn run_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Enter khi đang chờ xác nhận (kể cả mục ghim không nằm trong danh sách → Ctrl+1..0):
        // thực thi đúng hit đã lưu trong confirm_hit, không phải hits[selected].
        if let Some(hit) = self.pending_confirm_hit() {
            self.activate_hit(hit, window, cx);
            return;
        }
        let Some(hit) = self.hits.get(self.selected).cloned() else { return };
        self.activate_hit(hit, window, cx);
    }

    /// Kích hoạt một kết quả (Enter / menu / phím tắt yêu thích). Hành động phá huỷ luôn phải
    /// qua xác nhận: lần kích hoạt đầu chỉ bật trạng thái chờ (lưu confirm_hit), lần nữa trong
    /// thời hạn mới chạy đúng hit đã lưu.
    fn activate_hit(&mut self, mut hit: Hit, window: &mut Window, cx: &mut Context<Self>) {
        if hit.kind == HitKind::Action {
            if let Some(a) = core::ACTIONS.iter().find(|a| a.id == hit.payload) {
                if a.destructive || confirm::needs_action_confirm(a.id) {
                    let key = spot_prefs::entry_key(hit.kind, &hit.payload);
                    let now = now_ms();
                    let prompt = confirm::action_confirm_prompt(a.title);
                    match confirm::decide_confirm(self.confirm.as_ref(), &key, &prompt, now, confirm::ACTION_CONFIRM_MS) {
                        confirm::ConfirmDecision::Start(state) => {
                            self.confirm = Some(state);
                            self.confirm_hit = Some(hit);
                            self.menu = None;
                            cx.notify();
                            return;
                        }
                        confirm::ConfirmDecision::Execute => {
                            if let Some(stored) = self.confirm_hit.take() {
                                if spot_prefs::entry_key(stored.kind, &stored.payload) == key {
                                    hit = stored;
                                }
                            }
                            self.confirm = None;
                        }
                    }
                }
            }
        }
        self.menu = None;
        self.clear_confirm();
        self.record_use(&hit);
        self.run_hit(hit, window, cx);
    }

    fn close_with(&mut self, window: &mut Window, cx: &mut Context<Self>, f: impl FnOnce(&mut App) + 'static) {
        self.menu = None;
        self.clear_confirm();
        remember_window_pos(window);
        window.remove_window();
        after_close(cx, "chon");
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(Duration::from_millis(40)).await;
            cx.update(|cx| f(cx));
        })
        .detach();
    }

    fn open_menu(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(hit) = self.hits.get(idx).cloned() else { return };
        let key = spot_prefs::entry_key(hit.kind, &hit.payload);
        let has_alias = self.prefs.alias_for_key(&key).is_some();
        let favorite = if hit.kind == HitKind::Clip { spot_clip::snapshot().find(&hit.payload).is_some_and(|e| e.pinned) } else { self.prefs.is_favorite_key(&key) };
        let items = core::menu::menu_items(hit.kind, &hit.payload, favorite, has_alias);
        if items.is_empty() {
            return;
        }
        let app_title = hit.title.clone();
        self.selected = idx;
        self.clear_confirm();
        self.menu = Some(MenuState { hit_key: key, items, sel: 0, alias_edit: false, alias_buf: String::new(), confirm: None, app_title, confirm_payload: None });
        self.scroll.scroll_to_item(idx);
        cx.notify();
    }

    fn menu_sel(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(m) = self.menu.as_mut() {
            let n = m.items.len();
            if n > 0 {
                m.sel = ((m.sel as isize + delta).rem_euclid(n as isize)) as usize;
            }
            cx.notify();
        }
    }

    fn save_alias(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.menu.as_ref() else { return };
        let key = m.hit_key.clone();
        let buf = m.alias_buf.clone();
        self.prefs.set_alias_key(&key, &buf);
        spot_prefs::save_prefs(&self.prefs);
        self.menu = None;
        self.fill_hits(true, cx);
        self.request_icons(cx);
        cx.notify();
    }

    fn do_row_action(&mut self, action: RowAction, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hit) = self.hits.get(self.selected).cloned() else { return };
        let key = spot_prefs::entry_key(hit.kind, &hit.payload);
        match action {
            RowAction::Open | RowAction::Paste => {
                self.menu = None;
                self.activate_hit(hit, window, cx);
            }
            RowAction::Reveal => {
                let payload = hit.payload.clone();
                self.close_with(window, cx, move |_| {
                    if let Err(e) = core::menu::shell_reveal(&payload) {
                        log(format!("spotlight: mo thu muc loi: {e}"));
                        sys::tell_user(&e);
                    }
                });
            }
            RowAction::CopyPath => {
                let text = hit.payload.clone();
                self.copy_and_close(text, window, cx);
            }
            RowAction::CopyName => {
                let text = core::menu::target_file_name(&hit.payload);
                self.copy_and_close(text, window, cx);
            }
            RowAction::CopyLink => {
                let text = hit.payload.clone();
                self.copy_and_close(text, window, cx);
            }
            RowAction::CopyResult => match hit.kind {
                HitKind::Clip => {
                    let id = hit.payload.clone();
                    self.close_with(window, cx, move |_| {
                        if let Some(e) = spot_clip::snapshot().find(&id).cloned() {
                            if let Err(err) = spot_clip::write_entry_to_clipboard(&e) {
                                log(format!("spotlight: chep lai clip loi: {err}"));
                            }
                        }
                    });
                }
                HitKind::Command => {
                    let text = spot_snippets::decode_command_payload(&hit.payload).map(|(_, c)| c).unwrap_or_else(|| hit.payload.clone());
                    self.copy_and_close(text, window, cx);
                }
                _ => {
                    let text = hit.payload.clone();
                    self.copy_and_close(text, window, cx);
                }
            },
            RowAction::RunAsAdmin => {
                let payload = hit.payload.clone();
                self.close_with(window, cx, move |_| {
                    if let Err(e) = core::menu::shell_run_as_admin(&payload) {
                        log(format!("spotlight: chay admin loi: {e}"));
                        sys::tell_user(&e);
                    }
                });
            }
            RowAction::Pin | RowAction::Unpin => {
                let on = self.prefs.toggle_favorite_key(&key);
                let _ = on;
                spot_prefs::save_prefs(&self.prefs);
                self.menu = None;
                self.fill_hits(true, cx);
                self.request_icons(cx);
                cx.notify();
            }
            RowAction::Hide => {
                self.prefs.hide_key(&key);
                spot_prefs::save_prefs(&self.prefs);
                self.menu = None;
                self.fill_hits(false, cx);
                self.request_icons(cx);
                cx.notify();
            }
            RowAction::SetAlias => {
                if let Some(m) = self.menu.as_mut() {
                    m.alias_edit = true;
                    m.alias_buf = self.prefs.alias_for_key(&key).unwrap_or("").to_string();
                }
                cx.notify();
            }
            RowAction::ClearAlias => {
                self.prefs.clear_alias_key(&key);
                spot_prefs::save_prefs(&self.prefs);
                self.menu = None;
                self.fill_hits(true, cx);
                self.request_icons(cx);
                cx.notify();
            }
            RowAction::ClipPin | RowAction::ClipUnpin => {
                let id = hit.payload.clone();
                let _ = spot_clip::toggle_pin_runtime(&id);
                self.menu = None;
                self.fill_hits(true, cx);
                self.request_icons(cx);
                cx.notify();
            }
            RowAction::ClipDelete => {
                let id = hit.payload.clone();
                let _ = spot_clip::remove_runtime(&id);
                self.menu = None;
                self.fill_hits(false, cx);
                self.request_icons(cx);
                cx.notify();
            }
            RowAction::Uninstall => {
                // bật xác nhận trong menu; Enter lần nữa mới gỡ, Esc / phím khác đóng
                let prompt = confirm::uninstall_confirm_prompt(&hit.title);
                let ckey = format!("uninstall:{}", hit.payload);
                if let Some(m) = self.menu.as_mut() {
                    m.confirm = Some(confirm::ConfirmState::start(&ckey, &prompt, now_ms(), confirm::UNINSTALL_CONFIRM_MS));
                    m.app_title = hit.title.clone();
                    m.confirm_payload = Some(hit.payload.clone());
                }
                cx.notify();
            }
        }
    }

    fn run_uninstall(&mut self, app_name: String, payload: String, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.clear_confirm();
        remember_window_pos(window);
        window.remove_window();
        after_close(cx, "go cai dat");
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(Duration::from_millis(40)).await;
            cx.update(|_| {
                std::thread::spawn(move || match spot_uninstall::uninstall_app(&app_name, &payload) {
                    Ok(UninstallOutcome::Launched(name)) => log(format!("spotlight: da mo trinh go cai dat cho {name}")),
                    Ok(UninstallOutcome::OpenedSettings) => {
                        log(format!("spotlight: khong tim thay go cai dat cho {app_name} → mo Cai dat Ung dung"));
                        sys::tell_user("Không tìm thấy trình gỡ cài đặt cho ứng dụng này.\n\nĐã mở Cài đặt › Ứng dụng — hãy gỡ tại đó.");
                    }
                    Err(e) => {
                        log(format!("spotlight: go cai dat loi: {e}"));
                        sys::tell_user(&e);
                    }
                });
            });
        })
        .detach();
    }

    fn copy_and_close(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.close_with(window, cx, move |_| {
            if let Err(e) = synk_core::capture::set_text(&text) {
                log(format!("spotlight: chep loi: {e}"));
            }
        });
    }

    fn favorite_by_digit(&self, ch: char) -> Option<Hit> {
        let idx = if ch == '0' { 9 } else { ch.to_digit(10)? as usize - 1 };
        let key = self.prefs.favorites.get(idx)?;
        core::favorite_hit(key, &self.apps, &self.prefs, spot_prefs::now_secs())
    }

    fn on_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let ctrl = k.modifiers.control || k.modifiers.platform;
        let alt = k.modifiers.alt;

        // Auto-repeat (giữ phím) không được xác nhận/bắt đầu xác nhận phá huỷ; đang chờ xác nhận
        // thì bỏ mọi phím lặp để Enter giữ tay không thể xác nhận thay người dùng.
        let awaiting = self.confirm.is_some() || self.menu.as_ref().is_some_and(|m| m.confirm.is_some());
        if confirm::should_ignore_repeat(e.is_held, awaiting, &k.key, ctrl) {
            return;
        }

        // 0. xác nhận gỡ cài đặt trong menu: Enter lần nữa (còn hạn) mới gỡ; Esc / phím khác đóng menu
        if self.menu.as_ref().is_some_and(|m| m.confirm.is_some()) {
            match k.key.as_str() {
                "enter" => {
                    let now = now_ms();
                    let alive = self.menu.as_ref().and_then(|m| m.confirm.as_ref()).is_some_and(|c| c.alive(now));
                    if alive {
                        let (title, payload) = self
                            .menu
                            .as_ref()
                            .map(|m| (m.app_title.clone(), m.confirm_payload.clone().unwrap_or_default()))
                            .unwrap_or_default();
                        if !payload.is_empty() {
                            self.run_uninstall(title, payload, window, cx);
                        } else {
                            self.menu = None;
                            cx.notify();
                        }
                    } else {
                        self.menu = None;
                        cx.notify();
                    }
                }
                _ => {
                    self.menu = None;
                    cx.notify();
                }
            }
            return;
        }

        // 1. đang nhập bí danh: nhận chữ, Enter lưu, Esc huỷ (đóng menu)
        if self.menu.as_ref().is_some_and(|m| m.alias_edit) {
            if k.key == "escape" {
                self.menu = None;
                cx.notify();
                return;
            }
            if k.key == "enter" {
                self.save_alias(cx);
                return;
            }
            if k.key == "backspace" {
                if let Some(m) = self.menu.as_mut() {
                    if ctrl {
                        m.alias_buf.clear();
                    } else {
                        m.alias_buf.pop();
                    }
                }
                cx.notify();
                return;
            }
            if ctrl && !alt && k.key.eq_ignore_ascii_case("v") {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    if let Some(m) = self.menu.as_mut() {
                        for cc in text.chars() {
                            if !cc.is_control() && m.alias_buf.chars().count() < 48 {
                                m.alias_buf.push(cc);
                            }
                        }
                    }
                    cx.notify();
                }
                return;
            }
            let altgr = k.modifiers.control && k.modifiers.alt && !k.modifiers.platform;
            if !altgr && (k.modifiers.control || k.modifiers.alt || k.modifiers.platform) {
                return;
            }
            if let Some(m) = self.menu.as_mut() {
                if k.key == "space" {
                    if m.alias_buf.chars().count() < 48 {
                        m.alias_buf.push(' ');
                    }
                } else if let Some(c) = &k.key_char {
                    for cc in c.chars() {
                        if !cc.is_control() && m.alias_buf.chars().count() < 48 {
                            m.alias_buf.push(cc);
                        }
                    }
                }
            }
            cx.notify();
            return;
        }

        // 2. Ctrl+K: mở / đóng menu hành động cho dòng đang chọn
        if ctrl && !alt && k.key.eq_ignore_ascii_case("k") {
            if self.menu.is_some() {
                self.menu = None;
                cx.notify();
            } else if !self.hits.is_empty() {
                self.open_menu(self.selected, cx);
            }
            return;
        }

        // 3. menu đang mở: ↑↓ chọn mục, Enter chạy, Esc đóng menu (giữ nguyên truy vấn / kết quả)
        if self.menu.is_some() {
            match k.key.as_str() {
                "escape" => {
                    self.menu = None;
                    cx.notify();
                }
                "up" => self.menu_sel(-1, cx),
                "down" => self.menu_sel(1, cx),
                "enter" => {
                    if let Some(action) = self.menu.as_ref().and_then(|m| m.items.get(m.sel)).map(|i| i.action) {
                        self.do_row_action(action, window, cx);
                    }
                }
                _ => {}
            }
            return;
        }

        // 4. Ctrl+1…9 / Ctrl+0 mở mục yêu thích tương ứng
        if ctrl && !alt && k.key.len() <= 1 {
            if let Some(ch) = k.key.chars().next().filter(|c| c.is_ascii_digit()) {
                if let Some(hit) = self.favorite_by_digit(ch) {
                    self.activate_hit(hit, window, cx);
                    return;
                }
            }
        }

        match k.key.as_str() {
            "escape" => {
                // Đang chờ xác nhận hành động phá huỷ → Esc chỉ huỷ xác nhận, giữ nguyên truy vấn.
                if self.confirm.is_some() {
                    self.clear_confirm();
                    cx.notify();
                    return;
                }
                // Truy vấn còn chữ → xoá về trạng thái gốc; đã trống mới đóng cửa sổ.
                if !self.raw.is_empty() {
                    self.clear_query(cx);
                } else {
                    remember_window_pos(window);
                    window.remove_window();
                    after_close(cx, "esc");
                }
            }
            "up" => self.move_sel(-1, cx),
            "down" => self.move_sel(1, cx),
            "tab" => self.move_sel(if k.modifiers.shift { -1 } else { 1 }, cx),
            "enter" => self.run_selected(window, cx),
            "v" if ctrl && !alt => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let clean: String = text.chars().filter(|c| !c.is_control()).collect();
                    if !clean.is_empty() {
                        self.raw.push_str(&clean);
                        self.query.push_str(&clean);
                        self.recompute(cx);
                        self.scroll.scroll_to_item(0);
                        cx.notify();
                    }
                }
            }
            "backspace" => {
                if ctrl {
                    if !self.raw.is_empty() {
                        self.clear_query(cx);
                    }
                } else if self.raw.pop().is_some() {
                    self.query = if self.telex { synk_core::telex::typed_from_raw(&self.raw) } else { self.raw.clone() };
                    if self.raw.is_empty() {
                        self.pending_widgets = true;
                    }
                    self.recompute(cx);
                    self.scroll.scroll_to_item(0);
                    cx.notify();
                }
            }
            "space" => {
                self.raw.push(' ');
                self.query.push(' ');
                self.recompute(cx);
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
                        self.recompute(cx);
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

        // ---------------- thanh tìm kiếm (có dải kéo cửa sổ bên trái)
        let empty = self.raw.is_empty();
        let compact = self.compact;
        let search = div()
            .flex_none()
            .h(px(if compact { 46. } else { 58. }))
            .pl(px(8.))
            .pr(px(if compact { 12. } else { 16. }))
            .flex()
            .items_center()
            .gap(px(if compact { 8. } else { 10. }))
            .child(
                div()
                    .id("spot-drag")
                    .flex_none()
                    .w(px(20.))
                    .h(px(if compact { 34. } else { 42. }))
                    .rounded(px(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|d| d.bg(p.s2))
                    .tooltip(tip("Kéo để di chuyển cửa sổ"))
                    .window_control_area(WindowControlArea::Drag)
                    .child(lin("drag", 13., p.t3)),
            )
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
        let mut prev_section: Option<String> = None;
        for (i, hit) in self.hits.iter().enumerate() {
            let section = if empty && hit.favorite && hit.kind != HitKind::Clip { "Yêu thích".to_string() } else { hit.kind.label().to_string() };
            let first_of_kind = prev_section.as_deref() != Some(section.as_str());
            prev_section = Some(section.clone());
            let selected = i == self.selected;
            // hành động phá huỷ đang chờ Enter lần nữa: chính dòng đang chọn hiện lời nhắc xác nhận
            let confirming = self.confirm.as_ref().is_some_and(|c| c.key == spot_prefs::entry_key(hit.kind, &hit.payload) && c.alive(now_ms()));
            let row_subtitle = if confirming { self.confirm.as_ref().map(|c| c.prompt.clone()).unwrap_or_default() } else { hit.subtitle.clone() };
            let row_sub_color = if confirming { p.bad } else { p.t3 };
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
                        .child(section.to_uppercase()),
                );
            }
            let fg = if selected { p.t1 } else { p.t2 };
            let glyph: AnyElement = match hit.kind {
                HitKind::Calc => div().font_family(FONT_MONO).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.ok).child("=").into_any_element(),
                HitKind::App => {
                    let ikey = spot_icons::icon_key(&hit.payload);
                    if let Some(im) = self.icons.get(&ikey) {
                        img(im.clone()).w(px(20.)).h(px(20.)).object_fit(ObjectFit::Contain).into_any_element()
                    } else {
                        let pal = [th.cat.cpu, th.cat.gpu, th.cat.ram, th.cat.ssd, th.cat.net];
                        let sum: usize = hit.title.bytes().map(|b| b as usize).sum();
                        let c = pal[sum % pal.len()];
                        div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(c).child(initials(&hit.title)).into_any_element()
                    }
                }
                HitKind::Clip => match hit.icon.as_str() {
                    "clip-color" => {
                        let c = spot_clip::detect_color_hex(&hit.title).map(|[r, g, b]| rgb(((r as u32) << 16) | ((g as u32) << 8) | b as u32)).unwrap_or(p.s2);
                        div().size(px(16.)).rounded(px(4.)).bg(c).border_1().border_color(p.line2).into_any_element()
                    }
                    "clip-files" => lin("folder", 16., fg).into_any_element(),
                    "clip-image" => match self.clip_thumbs.get(&hit.payload) {
                        Some(im) => img(im.clone()).w(px(24.)).h(px(22.)).object_fit(ObjectFit::Contain).into_any_element(),
                        None => lin("image", 16., fg).into_any_element(),
                    },
                    _ => lin("stack", 16., fg).into_any_element(),
                },
                HitKind::File => lin(if hit.icon == "folder" { "folder" } else { "log" }, 16., fg).into_any_element(),
                HitKind::Quick => div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.ok).child("⚡").into_any_element(),
                HitKind::Snippet => div().font_family(FONT_MONO).text_size(px(15.)).text_color(fg).child("≡").into_any_element(),
                HitKind::Command => div().font_family(FONT_MONO).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(p.ok).child(">_").into_any_element(),
                HitKind::Emoji => div().text_size(px(22.)).line_height(px(24.)).child(hit.payload.clone()).into_any_element(),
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
            let me_right = me.clone();
            let me_more = me.clone();
            let title_font = if hit.kind == HitKind::Calc { FONT_MONO } else { FONT_UI };
            // dòng tiêu đề: tên + thẻ bí danh + sao yêu thích
            let mut title_row = div().flex().items_center().gap(px(6.)).min_w_0().child(
                div()
                    .min_w_0()
                    .font_family(title_font)
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(18.))
                    .text_color(p.t1)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .child(hit.title.clone()),
            );
            if let Some(al) = &hit.alias {
                title_row = title_row.child(
                    div()
                        .flex_none()
                        .h(px(15.))
                        .px(px(5.))
                        .rounded(px(4.))
                        .bg(p.s3)
                        .border_1()
                        .border_color(p.line2)
                        .flex()
                        .items_center()
                        .text_size(px(9.))
                        .line_height(px(11.))
                        .text_color(p.t2)
                        .child(format!("↪ {al}")),
                );
            }
            if hit.favorite {
                title_row = title_row.child(div().flex_none().text_size(px(11.)).line_height(px(14.)).text_color(p.warn).child("★"));
            }
            let mut right = div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(10.))
                        .text_color(if selected { p.t2 } else { p.t3 })
                        .whitespace_nowrap()
                        .child(if selected { format!("{} · Enter", hit.kind.label()) } else { hit.kind.label().to_string() }),
                );
            if selected {
                right = right.child(
                    div()
                        .id(SharedString::from(format!("spot-more-{i}")))
                        .size(px(24.))
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(14.))
                        .line_height(px(14.))
                        .text_color(p.t2)
                        .hover(|d| d.bg(p.s2))
                        .tooltip(tip("Hành động khác (Ctrl+K)"))
                        .child("…")
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            me_more.update(cx, |t, cx| t.open_menu(idx, cx));
                        }),
                );
            }
            let row = div()
                .id(SharedString::from(format!("spot-row-{i}")))
                .h(px(if compact { 38. } else { 48. }))
                .px(px(10.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .gap(px(if compact { 8. } else { 10. }))
                .cursor_pointer()
                .bg(if selected { p.s3 } else { clear })
                .border_1()
                .border_color(if selected { p.line2 } else { clear })
                .child(
                    div()
                        .flex_none()
                        .size(px(if compact { 26. } else { 30. }))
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
                        .child(title_row)
                        .child(
                            div()
                                .text_size(px(if compact { 10. } else { 11. }))
                                .line_height(px(if compact { 13. } else { 15. }))
                                .text_color(row_sub_color)
                                .font_weight(if confirming { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(row_subtitle),
                        ),
                )
                .child(right)
                .on_mouse_move(move |_, _, cx| {
                    me_hover.update(cx, |t, cx| {
                        if t.menu.is_none() && t.selected != idx {
                            t.selected = idx;
                            t.clear_confirm();
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Right, move |_, _, cx| {
                    cx.stop_propagation();
                    me_right.update(cx, |t, cx| t.open_menu(idx, cx));
                })
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    me_click.update(cx, |t, cx| {
                        if t.selected != idx {
                            t.clear_confirm();
                        }
                        t.selected = idx;
                        t.run_selected(window, cx);
                    });
                });
            item = item.child(row);
            list = list.child(item);
        }

        // ---------------- chân: gợi ý phím + số kết quả
        let hints = if self.menu.as_ref().is_some_and(|m| m.alias_edit) {
            "Nhập bí danh · Enter lưu · Esc huỷ".to_string()
        } else if self.menu.as_ref().is_some_and(|m| m.confirm.is_some()) {
            "Enter xác nhận gỡ · Esc / phím khác huỷ".to_string()
        } else if self.menu.is_some() {
            "↑↓ chọn · Enter chạy · Esc đóng menu".to_string()
        } else if let Some(c) = &self.confirm {
            format!("{} · Enter xác nhận", c.prompt)
        } else if empty {
            if self.prefs.favorites.is_empty() {
                "↑↓ chọn · Enter mở · Ctrl+K hành động · Esc đóng".to_string()
            } else {
                "↑↓ chọn · Enter mở · Ctrl+K hành động · Ctrl+1–9 yêu thích · Esc đóng".to_string()
            }
        } else {
            "↑↓ chọn · Enter mở · Ctrl+K hành động · Esc xoá".to_string()
        };
        let footer = div()
            .flex_none()
            .h(px(if compact { 24. } else { 30. }))
            .px(px(14.))
            .border_t_1()
            .border_color(p.line)
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(10.))
            .text_color(p.t3)
            .child(hints)
            .child(format!("S.ynk Spotlight · {} kết quả", self.hits.len()));

        let focus = self.focus.clone();
        let mut root = div()
            .id("spot-root")
            .relative()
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
        if empty && !compact && WidgetData::any_enabled(&self.wcfg) {
            root = root.child(self.widgets_bar(th));
        }
        root = root.child(list).child(footer);
        if let Some(menu) = self.render_menu(th, &me) {
            root = root.child(menu);
        }
        root
    }
}

impl SpotWin {
    /// Menu hành động trong cửa sổ (nổi bên phải, dưới thanh tìm) cho dòng đang chọn.
    fn render_menu(&self, th: &synk_ui::theme::Theme, me: &Entity<Self>) -> Option<AnyElement> {
        let m = self.menu.as_ref()?;
        let p = &th.css;
        let clear = synk_ui::theme::alpha(p.s3, 0.);
        let title = self.hits.get(self.selected).map(|h| h.title.clone()).unwrap_or_default();
        let mut panel = div()
            .id("spot-menu")
            .absolute()
            .top(px(if self.compact { 52. } else { 66. }))
            .right(px(10.))
            .w(px(252.))
            .p(px(5.))
            .rounded(px(12.))
            .bg(p.s2)
            .border_1()
            .border_color(p.line2)
            .flex()
            .flex_col()
            .gap(px(1.))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px(px(8.))
                    .pt(px(4.))
                    .pb(px(3.))
                    .text_size(px(9.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.t3)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .child(format!("HÀNH ĐỘNG · {}", title.to_uppercase())),
            );
        if let Some(c) = &m.confirm {
            panel = panel.child(
                div()
                    .px(px(8.))
                    .pb(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(div().text_size(px(11.)).line_height(px(16.)).font_weight(FontWeight::SEMIBOLD).text_color(p.bad).child(c.prompt.clone()))
                    .child(div().text_size(px(9.5)).text_color(p.t3).child("Enter xác nhận gỡ · Esc hoặc phím khác huỷ")),
            );
        } else if m.alias_edit {
            panel = panel.child(
                div()
                    .px(px(8.))
                    .pb(px(6.))
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(div().text_size(px(10.)).text_color(p.t2).child("Bí danh (Enter lưu · Esc huỷ)"))
                    .child(
                        div()
                            .id("spot-alias-input")
                            .h(px(28.))
                            .px(px(8.))
                            .rounded(px(7.))
                            .bg(p.s1)
                            .border_1()
                            .border_color(p.ok)
                            .flex()
                            .items_center()
                            .gap(px(1.))
                            .font_family(FONT_MONO)
                            .text_size(px(11.))
                            .text_color(p.t1)
                            .child(if m.alias_buf.is_empty() { "nhập bí danh…".to_string() } else { m.alias_buf.clone() })
                            .child(div().flex_none().w(px(1.)).h(px(14.)).bg(p.ok)),
                    )
                    .child(div().text_size(px(9.)).text_color(p.t3).child("Để trống rồi Enter để xoá. Bí danh chỉ khớp đúng hoặc phần đầu.")),
            );
        } else {
            for (j, it) in m.items.iter().enumerate() {
                let on = j == m.sel;
                let action = it.action;
                let me_hover = me.clone();
                let me_click = me.clone();
                panel = panel.child(
                    div()
                        .id(SharedString::from(format!("spot-mi-{j}")))
                        .h(px(28.))
                        .px(px(9.))
                        .rounded(px(7.))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .bg(if on { p.s3 } else { clear })
                        .text_size(px(11.))
                        .text_color(if on { p.t1 } else { p.t2 })
                        .child(div().flex_none().size(px(4.)).rounded(px(2.)).bg(if on { p.ok } else { p.t3 }))
                        .child(it.label.clone())
                        .on_mouse_move(move |_, _, cx| {
                            me_hover.update(cx, |t, cx| {
                                if let Some(m) = t.menu.as_mut() {
                                    if m.sel != j {
                                        m.sel = j;
                                        cx.notify();
                                    }
                                }
                            });
                        })
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            me_click.update(cx, |t, cx| t.do_row_action(action, window, cx));
                        }),
                );
            }
        }
        Some(panel.into_any_element())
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
