//! Cửa sổ chính (GĐ 4) — tab Trang chủ: bento thẻ ổ + màn chấm, app giữ ổ, chỉ số, ổ khác.
//! Mở từ menu khay "Mở S.ynk" / bấm logo trong khay. Đóng (✕) = ẩn xuống khay (huỷ cửa sổ, app vẫn chạy).
//! Đang mở: vẽ lại 30 hình/giây (sóng màn chấm), quét app giữ ổ mỗi 4 s (eject.svelte.ts startEject).
//! Nút trượt tháo: nhấn núm → hỏi vị trí chuột mỗi 8 ms tới khi nhả; quá 80 % quãng → tháo (Slider.svelte).
//! 09/12: tab Thiết bị (thietbi::pane), Cài đặt (caidat::pane, nút bánh răng), menu chủ đề + bố cục bento (nút bảng màu /
//! bố cục), kéo khe bento đổi cỡ (hỏi chuột 8 ms lúc kéo), Ctrl+Z hoàn tác bố cục, Esc đóng menu.
//! Chưa nối (ghi ở TIEP-TUC): hỏi gom media Premiere / sao lưu trước khi tháo, chip font + sao lưu, tab Chụp / Dọn dẹp.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::eject;
use synk_ui::screens::home::{Blocker, DevAct, Disk, DiskAct, DiskPart, Home, HomeState, Layout, Media, MixAct, MixRow, MixState, Split, PRESETS};
use synk_ui::screens::tray::{Phase, View};
use synk_ui::widgets::dialog::{self, Dialog};
use synk_ui::widgets::menu::menu_box;
use synk_ui::widgets::titlebar::TitleBar;

use crate::khay::CfgG;
use crate::model::{model, Model};
use crate::sys::{self, log};

const FRAME: Duration = Duration::from_millis(33);

#[derive(Default)]
pub struct Chinh {
    win: Option<WindowHandle<MainWin>>,
    opening: bool,
    opening_at: Option<std::time::Instant>,
    root_focus: Option<FocusHandle>,
}
impl Global for Chinh {}

/// Trả focus về khung cửa sổ chính (sau khi đóng form con) để Esc / Ctrl+Z hoạt động ngay.
pub fn focus_root(window: &mut Window, cx: &mut App) {
    if let Some(f) = cx.try_global::<Chinh>().and_then(|g| g.root_focus.clone()) {
        window.focus(&f, cx);
    }
}

/// Bố cục bento đang dùng (+ lịch sử hoàn tác) — lưu ui.json mỗi lần đổi.
struct BentoG {
    preset: String,
    layout: Layout,
    undo: Vec<(String, Layout)>,
}
impl Global for BentoG {}

fn bento_g(cx: &mut App) -> &mut BentoG {
    if cx.try_global::<BentoG>().is_none() {
        let (preset, layout) = cx.global::<CfgG>().0.bento();
        cx.set_global(BentoG { preset, layout, undo: Vec::new() });
    }
    cx.global_mut::<BentoG>()
}

/// (id mẫu hoặc "custom", bố cục)
pub fn bento_now(cx: &App) -> (String, Layout) {
    match cx.try_global::<BentoG>() {
        Some(b) => (b.preset.clone(), b.layout.clone()),
        None => cx.global::<CfgG>().0.bento(),
    }
}

fn set_bento(cx: &mut App, preset: &str, l: Layout, undo_from: Option<(String, Layout)>) {
    let b = bento_g(cx);
    if let Some(u) = undo_from {
        b.undo.push(u);
        if b.undo.len() > 20 {
            b.undo.remove(0);
        }
    }
    b.preset = preset.to_string();
    b.layout = l.clone();
    cx.global_mut::<CfgG>().0.set_bento(preset, &l);
    redraw(cx);
}

pub fn use_preset(id: &str, cx: &mut App) {
    let cur = bento_now(cx);
    log(format!("bento: dung mau {id}"));
    set_bento(cx, id, Layout::preset(id), Some(cur));
}

fn undo_bento(cx: &mut App) {
    if let Some((p, l)) = bento_g(cx).undo.pop() {
        bento_g(cx).preset = p.clone();
        bento_g(cx).layout = l.clone();
        cx.global_mut::<CfgG>().0.set_bento(&p, &l);
        log("bento: hoan tac");
        redraw(cx);
    }
}

pub fn set_theme(id: char, cx: &mut App) {
    if synk_ui::theme::set_theme(id, cx) {
        cx.global_mut::<CfgG>().0.set_theme(id);
        log(format!("chu de: {id}"));
    }
    cx.refresh_windows(); // khay / lớp phủ đang mở cũng đổi màu
}

pub fn set_accent(a: synk_ui::theme::Accent, cx: &mut App) {
    synk_ui::theme::set_accent(a, cx);
    cx.global_mut::<CfgG>().0.set_accent(a);
}

/// Vẽ lại cửa sổ chính nếu đang mở (thiết bị đọc xong, đổi cài đặt…).
pub fn redraw(cx: &mut App) {
    if let Some(w) = cx.try_global::<Chinh>().and_then(|g| g.win) {
        // Luôn hoãn 1 nhịp: có thể đang ở trong cập nhật của chính MainWin (vd kéo khe bento),
        // lúc đó `w.update` ngay sẽ panic "already being updated".
        cx.defer(move |cx| {
            let _ = w.update(cx, |_, _, cx| cx.notify());
        });
    }
}

/// HWND cửa sổ chính (để thu / hiện khi chụp).
pub fn main_hwnd(cx: &mut App) -> Option<windows::Win32::Foundation::HWND> {
    let h = cx.try_global::<Chinh>().and_then(|g| g.win)?;
    h.update(cx, |_, window, _| sys::hwnd_of(window)).ok().flatten()
}

/// Chuyển cửa sổ chính sang tab Hiện phím (nút "Mở tab" trong Cài đặt).
pub fn go_keys(cx: &mut App) {
    go_tab(cx, "keys");
}

/// Chuyển cửa sổ chính sang tab theo tên: "home" · "cap" · "clean" · "dev" · "keys" (nút trong Cài đặt).
/// Ổ đang xem và menu loa của Trang chủ.
struct HomeUi {
    disk: char,
    mix_menu: bool,
    /// ổ C chia theo loại (đọc từ lần tính gần nhất) và lúc đọc
    usage: Vec<(&'static str, u64)>,
    usage_at: Option<std::time::Instant>,
    counting: bool,
}
impl Default for HomeUi {
    fn default() -> Self {
        Self { disk: 'C', mix_menu: false, usage: Vec::new(), usage_at: None, counting: false }
    }
}
impl Global for HomeUi {}

/// Phần chia loại của ổ hệ thống. Chưa từng tính thì tính một lần ở nền (đi cả ổ, mất tới một phút).
fn home_usage(cx: &mut App) {
    let u = cx.default_global::<HomeUi>();
    if u.usage_at.is_some_and(|t| t.elapsed() < Duration::from_secs(20)) {
        return;
    }
    u.usage_at = Some(std::time::Instant::now());
    u.usage = synk_core::cleanup::usage_cached();
    if !u.usage.is_empty() || u.counting {
        return;
    }
    u.counting = true;
    let t = cx.background_spawn(async { synk_core::cleanup::usage() });
    cx.spawn(async move |cx| {
        let v = t.await;
        cx.update(|cx| {
            // `counting` giữ nguyên: không ghi được bộ nhớ đệm thì cũng chỉ tính một lần mỗi phiên
            cx.default_global::<HomeUi>().usage = v;
            redraw(cx);
        });
    })
    .detach();
}

fn home_disks(cx: &mut App) -> Vec<Disk> {
    home_usage(cx);
    let u = cx.default_global::<HomeUi>().usage.clone();
    let ssd = synk_ui::theme::theme(cx).cat.ssd;
    let mut v: Vec<Disk> = model(cx)
        .drives
        .iter()
        .filter(|d| d.total > 0)
        .map(|d| {
            let used = d.total.saturating_sub(d.free);
            let key = synk_core::drive_stats::drive_key(d);
            let own = if key.is_empty() { String::new() } else { synk_core::drive_stats::profile(&key).name };
            let name = [own, d.label.clone()].into_iter().find(|n| !n.is_empty()).unwrap_or_else(|| if d.system { "Hệ thống".into() } else { d.bus.clone() });
            let parts = if d.system && !u.is_empty() { split_usage(&u, used) } else { vec![("Đã dùng", used, ssd)] };
            Disk {
                letter: d.letter,
                name: name.into(),
                system: d.system,
                total: d.total,
                free: d.free,
                parts: parts.into_iter().map(|(n, bytes, color)| DiskPart { name: n.into(), bytes, color }).collect(),
            }
        })
        .collect();
    v.sort_by_key(|d| (!d.system, d.letter));
    v
}

/// Loại nào to đứng trước, phần chưa xếp loại là "Khác". Số chia loại cũ hơn dung lượng hiện tại nên có thể vượt:
/// khi đó thu nhỏ đều cho vừa phần đã dùng.
fn split_usage(u: &[(&'static str, u64)], used: u64) -> Vec<(&'static str, u64, Rgba)> {
    let sum: u64 = u.iter().map(|x| x.1).sum();
    let k = if sum > used { used as f64 / sum.max(1) as f64 } else { 1. };
    let mut v: Vec<_> = u.iter().map(|&(key, b)| (key, (b as f64 * k) as u64)).chain([("other", used.saturating_sub(sum))]).filter(|x| x.1 > 0).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    v.into_iter()
        .map(|(key, b)| {
            let (name, color) = crate::dondep::use_meta(key);
            (name, b, color)
        })
        .collect()
}

fn disk_act(cx: &mut App, a: DiskAct) {
    match a {
        DiskAct::Pick(l) => cx.default_global::<HomeUi>().disk = l,
        DiskAct::Scan => go_tab(cx, "clean"),
        DiskAct::Open(l) => {
            let _ = std::process::Command::new("explorer.exe").arg(format!("{l}:\\")).spawn();
        }
    }
    redraw(cx);
}

fn home_mix(cx: &mut App) -> MixState {
    use synk_core::periph::{audio, mixer};
    let m = mixer::monitor();
    let open = cx.default_global::<HomeUi>().mix_menu;
    MixState {
        // danh sách loa chỉ đọc khi menu mở (luồng theo dõi tự nghỉ khi không ai hỏi)
        outs: if open { audio::monitor().into_iter().filter(|d| !d.capture).map(|d| (d.id.into(), d.name.into())).collect() } else { Vec::new() },
        out_id: m.out_id.into(),
        vol: m.vol,
        muted: m.muted,
        levels: m.levels,
        apps: m
            .apps
            .into_iter()
            .map(|a| {
                let sys = a.key == mixer::SYSTEM;
                let (bg, fg) = if sys { (0x2b2b2d, 0xb5b5b0) } else { PAL[(hash(&a.key) % PAL.len() as u32) as usize] };
                MixRow {
                    short: if sys { "♪".into() } else { initials(&a.name).into() },
                    key: a.key.into(),
                    name: a.name.into(),
                    bg: rgb(bg),
                    fg: rgb(fg),
                    vol: a.vol,
                    muted: a.muted,
                    peak: a.peak,
                }
            })
            .collect(),
        open,
    }
}

fn mix_act(cx: &mut App, a: MixAct) {
    use synk_core::periph::{audio, mixer};
    match a {
        MixAct::Vol(k, v) => mixer::send(mixer::Cmd::Vol(k.map(|k| k.to_string()), v)),
        MixAct::Mute(k, on) => mixer::send(mixer::Cmd::Mute(k.map(|k| k.to_string()), on)),
        MixAct::Menu(on) => cx.default_global::<HomeUi>().mix_menu = on,
        MixAct::Out(id) => {
            cx.default_global::<HomeUi>().mix_menu = false;
            cx.background_spawn(async move {
                if let Err(e) = audio::set_default(&id) {
                    log(format!("doi loa mac dinh loi: {e}"));
                }
            })
            .detach();
        }
        MixAct::Windows => {
            cx.default_global::<HomeUi>().mix_menu = false;
            let _ = std::process::Command::new("explorer.exe").arg("ms-settings:sound").spawn();
        }
    }
    redraw(cx);
}

/// Đọc dữ liệu cần cho tab sắp mở (bấm tab, ô tiện ích, Spotlight… đều đi qua đây).
fn load_pane(cx: &mut App, p: Pane) {
    match p {
        Pane::Sys => crate::hethong::ensure(cx),
        Pane::Dev => crate::thietbi::ensure_read(cx),
        Pane::Cap => crate::chup::ensure(cx),
        Pane::Clean => crate::dondep::ensure(cx),
        _ => {}
    }
}

/// Cài đặt là hộp nổi: mở trên tab đang xem, không đổi tab.
pub fn show_set(cx: &mut App, on: bool) {
    cx.defer(move |cx| {
        let Some(w) = cx.try_global::<Chinh>().and_then(|g| g.win) else { return };
        let _ = w.update(cx, |t, window, cx| {
            t.set = on;
            t.menu = None;
            window.focus(&t.focus, cx); // Esc và Ctrl+Z ăn ngay
            cx.notify();
        });
    });
}

pub fn go_tab(cx: &mut App, name: &str) {
    if name == "set" {
        return show_set(cx, true);
    }
    let p = match name {
        "cap" => Pane::Cap,
        "clean" => Pane::Clean,
        "disk" => Pane::Disk,
        "dev" => Pane::Dev,
        "keys" => Pane::Keys,
        "pr" => Pane::Pr,
        "fm" => Pane::Fm,
        "sys" => Pane::Sys,
        _ => Pane::Home,
    };
    // 1.0.17: hoãn 1 nhịp — gọi từ sự kiện của chính cửa sổ chính (nút ✕ Cài đặt, ô tiện ích trang chủ) thì cửa sổ
    // đang bận, `update` trả lỗi và bị bỏ qua → bấm không ăn
    cx.defer(move |cx| {
        load_pane(cx, p);
        if let Some(w) = cx.try_global::<Chinh>().and_then(|g| g.win) {
            if let Err(e) = w.update(cx, |t, _, cx| {
                t.pane = p;
                t.set = false;
                t.menu = None;
                cx.notify();
            }) {
                log(format!("go_tab loi: {e}"));
            }
        }
    });
}

/// Mở (hoặc đưa lên trước) cửa sổ chính.
/// 1.0.7: cửa sổ đang thu nhỏ / bị che → khôi phục + giành foreground thật (trước chỉ `activate_window` = SetActiveWindow,
/// không khôi phục cửa sổ thu nhỏ và bị Windows chặn khi S.ynk đang ở nền → bấm mấy lần cũng không thấy lên).
pub fn open(cx: &mut App) {
    // khay (flyout) đang mở thì đóng — cửa sổ chính thay chỗ nó (hoãn 1 nhịp: có thể đang ở trong sự kiện của chính khay)
    cx.defer(|cx| crate::khay::close(cx, "mo cua so chinh"));
    let g = cx.default_global::<Chinh>();
    if let Some(h) = g.win {
        if h
            .update(cx, |_, window, _| {
                if let Some(hw) = sys::hwnd_of(window) {
                    sys::show_front(hw);
                } else {
                    window.activate_window();
                }
            })
            .is_ok()
        {
            log("mo cua so chinh: da co → khoi phuc + dua len truoc");
            return;
        }
        cx.global_mut::<Chinh>().win = None;
    }
    // đang chờ open_window: chỉ bỏ qua nếu mới bắt đầu < 5 s (task treo thì cho mở lại, không kẹt mãi)
    if cx.global::<Chinh>().opening && cx.global::<Chinh>().opening_at.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
        log("mo cua so chinh: dang mo, bo qua cu bam trung");
        return;
    }
    cx.global_mut::<Chinh>().opening = true;
    cx.global_mut::<Chinh>().opening_at = Some(std::time::Instant::now());
    // cờ dev: SYNK_WIN=800x520 mở cửa sổ cỡ đó (thử bố cục nhỏ)
    let (dw, dh) = std::env::var("SYNK_WIN").ok().and_then(|v| v.split_once('x').and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?)))).unwrap_or((1100., 744.));
    let size = size(px(dw), px(dh));
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size, cx)),
        titlebar: None,
        is_resizable: true,
        window_min_size: Some(gpui_kit::size(px(600.), px(440.))),
        window_background: if std::env::var_os("SYNK_OPAQUE").is_some() { WindowBackgroundAppearance::Opaque } else { WindowBackgroundAppearance::Transparent },
        ..Default::default()
    };
    let task = cx.open_window(opts, |window, cx| {
        window.set_window_title("S.ynk");
        cx.new(|cx| MainWin::new(window, cx))
    });
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| {
            let g = cx.global_mut::<Chinh>();
            g.opening = false;
            match r {
                Ok(h) => {
                    g.win = Some(h);
                    let _ = h.update(cx, |_, window, _| {
                        if let Some(hw) = sys::hwnd_of(window) {
                            sys::fill_client(hw);
                            sys::enable_edge_resize(hw);
                            sys::flat_corners(hw);
                            sys::show_front(hw); // mở từ khay / bản chạy sau: Windows hay để cửa sổ mới nằm sau
                        }
                    });
                    let (pv, ws) = sys::mem_mb();
                    log(format!("mo cua so chinh | private {pv:.1} MB | ws {ws:.1} MB"));
                    if cx.global::<CfgG>().0.update_auto() && matches!(crate::capnhat::state(cx), crate::capnhat::Upd::Idle) {
                        crate::capnhat::check(cx, redraw);
                    }
                    // định kỳ 3 phút: thả bản mới vào ổ cứng là app tự báo. Mở lại cửa sổ không thêm vòng nữa.
                    static LOOP: std::sync::Once = std::sync::Once::new();
                    let mut first = false;
                    LOOP.call_once(|| first = true);
                    if !first {
                        return;
                    }
                    cx.spawn(async move |cx| loop {
                        cx.background_executor().timer(std::time::Duration::from_secs(180)).await;
                        cx.update(|cx| {
                            if cx.global::<CfgG>().0.update_auto() && !matches!(crate::capnhat::state(cx), crate::capnhat::Upd::Checking) {
                                crate::capnhat::check(cx, redraw);
                            }
                        });
                    })
                    .detach();
                }
                Err(e) => log(format!("mo cua so chinh LOI: {e}")),
            }
        });
    })
    .detach();
}

pub fn is_open(cx: &App) -> bool {
    cx.try_global::<Chinh>().is_some_and(|c| c.win.is_some())
}

fn closed(cx: &mut App) {
    cx.default_global::<Chinh>().win = None;
    crate::hienphim::set_preview(cx, false);
    crate::dungluong::closed(cx);
    log("dong cua so chinh (an xuong khay)");
    cx.spawn(async |cx| {
        cx.background_executor().timer(Duration::from_secs(3)).await;
        sys::trim();
    })
    .detach();
}

struct DriveEdit {
    serial: String,
    name: String,
    color: String,
    focus: FocusHandle,
}

enum Dlg {
    /// Đóng tất cả (buộc tắt app còn sót sau 8 s) — danh sách tên app
    CloseAllForce(Vec<String>),
    /// 09/12: trượt tháo khi đang có app chủ (Claude, VS Code…) chạy từ ổ — hỏi "Thoát hẳn" trước khi dọn & tháo
    QuitHost(Vec<String>, bool),
    /// tắt hẳn một app (app chủ, app nền đang mở file, app không chịu đóng): pid, tên, file đang mở
    Kill(u32, String, Vec<String>),
    /// 1.0.8: "Xem & gom" media Premiere nằm ngoài ổ (mediachk)
    Media,
    /// 1.0.27: nhắc về nhà lúc 17:30 — hỏi tháo ổ an toàn
    HomeRemind(char),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pane {
    Home,
    Cap,
    Clean,
    /// xem ổ và thư mục nào chiếm chỗ (chỉ đọc)
    Disk,
    Dev,
    Keys,
    /// 1.0.7: chuyển .prproj (lõi PrDown)
    Pr,
    /// 1.0.25: font đã cài trong Windows (mở từ ô tiện ích / Cài đặt)
    Fm,
    /// Thông số phần cứng, lịch sử tài nguyên, kết nối/cổng, tiến trình & quy tắc, khởi động & dịch vụ.
    Sys,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Eco,
    Layout,
}

pub struct MainWin {
    /// núm trượt tháo đang kéo lệch bao nhiêu px
    drag: f32,
    dlg: Option<Dlg>,
    /// bản cập nhật cục bộ đã bấm "Để sau" trong phiên này
    upd_skip: String,
    pane: Pane,
    /// hộp Cài đặt đang mở trên tab hiện tại
    set: bool,
    menu: Option<Menu>,
    /// vừa bấm Tải lại: icon quay một vòng
    reloading: bool,
    /// khe bento đang kéo
    split: Option<Split>,
    /// hộp đổi tên / màu ổ
    drive_edit: Option<DriveEdit>,
    focus: FocusHandle,
    _tasks: Vec<Task<()>>,
}

impl MainWin {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // mọi đường đóng (nút ✕, Alt+F4, thanh tác vụ) đều phải dọn; cửa sổ mới đã mở thì thôi
        let id = window.window_handle().window_id();
        cx.on_release(move |_, cx| {
            if cx.try_global::<Chinh>().and_then(|g| g.win).is_some_and(|w| w.window_id() == id) {
                closed(cx);
            }
        })
        .detach();
        // Vẽ lại theo nhịp: tab động (Trang chủ / Hiện phím) 33 ms; tab tĩnh 250 ms; cửa sổ không được chọn / thu nhỏ 500 ms.
        // (Trước: luôn 33 ms → ~60% một nhân CPU khi để yên, bấm bị trễ.)
        let anim = cx.spawn_in(window, async move |this, cx| {
            let mut wait = FRAME;
            loop {
                cx.background_executor().timer(wait).await;
                let active = cx.update(|w, _| w.is_window_active()).unwrap_or(true);
                let r = this.update(cx, |t, cx| {
                    if active && std::env::var_os("SYNK_NOANIM").is_none() {
                        cx.global_mut::<Model>().tick_blocked();
                        cx.notify();
                    }
                    if matches!(t.pane, Pane::Sys) {
                        crate::hethong::tick(cx);
                    }
                    (t.pane, matches!(t.pane, Pane::Dev) && crate::thietbi::wants_anim(cx))
                });
                let Ok((pane, dev_anim)) = r else { break };
                wait = if !active {
                    Duration::from_millis(500)
                } else if dev_anim {
                    Duration::from_millis(80) // tab Thiết bị: đèn Seiren / TP35
                } else if matches!(pane, Pane::Home | Pane::Keys) {
                    FRAME
                } else {
                    Duration::from_millis(250)
                };
            }
        });
        // Quét app giữ ổ: bỏ qua khi cửa sổ không được chọn; chờ ≥ 8× thời gian quét lần trước (quét nặng → thưa ra).
        let scan = cx.spawn_in(window, async move |this, cx| {
            let mut wait = Duration::from_millis(800);
            loop {
                cx.background_executor().timer(wait).await;
                let ms = synk_core::eject::ej_state().scan_ms;
                if std::env::var_os("SYNK_PROF").is_some() {
                    log(format!("prof: quet app giu o {ms} ms"));
                }
                wait = Duration::from_millis((ms * 8).max(4000));
                let active = cx.update(|w, _| w.is_window_active()).unwrap_or(true);
                if !active {
                    continue;
                }
                let alive = this.update(cx, |_, cx| rescan(cx)).is_ok();
                if !alive {
                    break;
                }
            }
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.global_mut::<Chinh>().root_focus = Some(focus.clone());
        Self { drag: 0., dlg: None, upd_skip: String::new(), pane: Pane::Home, set: false, menu: None, reloading: false, split: None, drive_edit: None, focus, _tasks: vec![anim, scan] }
            .with_dev_pane()
    }

    /// cờ dev: SYNK_PANE=dev|keys|set|clean|cap mở thẳng tab đó
    fn with_dev_pane(mut self) -> Self {
        if let Ok(v) = std::env::var("SYNK_PANE") {
            self.pane = match v.as_str() {
                "dev" => Pane::Dev,
                "keys" => Pane::Keys,
                "clean" => Pane::Clean,
                "disk" => Pane::Disk,
                "cap" => Pane::Cap,
                "pr" => Pane::Pr,
                "fm" => Pane::Fm,
                "sys" => Pane::Sys,
                _ => Pane::Home,
            };
            self.set = v == "set";
        }
        self
    }

    /// Kéo khe bento (Bento.svelte): hỏi chuột 8 ms tới khi nhả, đổi tỉ lệ cột / 2 ô, nhả → lưu + 1 bước hoàn tác.
    fn start_split(&mut self, sp: Split, window: &mut Window, cx: &mut Context<Self>) {
        let start = bento_now(cx);
        let s = window.scale_factor();
        let sx = sys::cursor().0 as f32 / s;
        self.split = Some(sp);
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let mut moved = false;
            loop {
                cx.background_executor().timer(Duration::from_millis(8)).await;
                let up = !sys::lbutton_down();
                let dx = sys::cursor().0 as f32 / s - sx;
                if dx.abs() >= 1. {
                    moved = true;
                }
                let mut l = start.1.clone();
                match sp {
                    Split::Col { free } => {
                        let sum = l.cols[0] + l.cols[1];
                        let f = (l.cols[0] / sum + dx / free.max(1.)).clamp(0.3, 0.8);
                        l.cols = [f, 1. - f];
                    }
                    Split::Row { c, r, inner } => {
                        if let Some(row) = l.rows.get_mut(c).and_then(|x| x.get_mut(r)) {
                            let w = row.w.unwrap_or([0.5, 0.5]);
                            let f = (w[0] / (w[0] + w[1]) + dx / inner.max(1.)).clamp(0.25, 0.75);
                            row.w = Some([f, 1. - f]);
                        }
                    }
                }
                let ok = this
                    .update(cx, |t, cx| {
                        if up {
                            t.split = None;
                        }
                        if moved {
                            if up {
                                log("bento: keo khe doi co");
                                set_bento(cx, "custom", l, Some(start.clone()));
                            } else {
                                let b = bento_g(cx);
                                b.preset = "custom".into();
                                b.layout = l;
                            }
                        }
                        cx.notify();
                    })
                    .is_ok();
                if up || !ok {
                    break;
                }
            }
        })
        .detach();
    }

    /// Slider.svelte down/move/up bằng cách hỏi chuột (GPUI không bắt chuột ra ngoài phần tử khi kéo).
    fn start_eject_drag(&mut self, max: f32, window: &mut Window, cx: &mut Context<Self>) {
        let m = model(cx);
        if m.st.phase != Phase::Live {
            return;
        }
        if m.st.drive.is_none() {
            return;
        }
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
                        t.drag = x;
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
            }
            let _ = this.update(cx, |t, cx| {
                t.drag = 0.;
                if x < max * 0.03 {
                    synk_ui::widgets::truot::nudge(cx, "hero-eject");
                }
                if x > max * 0.8 {
                    if let Some(hosts) = try_eject(cx, false) {
                        t.dlg = Some(Dlg::QuitHost(hosts, false));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

/// 1.0.26: mở cửa sổ chính thẳng Trang chủ (phím Win+Shift+E — màn tháo ổ).
pub fn open_home(cx: &mut App) {
    if let Some(h) = cx.try_global::<Chinh>().and_then(|g| g.win) {
        if h.update(cx, |t, window, cx| {
            t.pane = Pane::Home;
            t.set = false;
            t.menu = None;
            if let Some(hw) = sys::hwnd_of(window) {
                sys::show_front(hw);
            } else {
                window.activate_window();
            }
            cx.notify();
        })
        .is_ok()
        {
            return;
        }
    }
    open(cx);
    cx.spawn(async move |cx| {
        for _ in 0..60 {
            cx.background_executor().timer(Duration::from_millis(50)).await;
            let done = cx.update(|cx| {
                let Some(w) = cx.try_global::<Chinh>().and_then(|g| g.win) else { return false };
                w.update(cx, |t, _, cx| {
                    t.pane = Pane::Home;
                    t.set = false;
                    t.menu = None;
                    cx.notify();
                })
                .is_ok()
            });
            if done {
                break;
            }
        }
    })
    .detach();
}

/// 1.0.27: nhắc về nhà 17:30 — mở Trang chủ và hỏi tháo an toàn nếu đang cắm ổ USB.
pub fn home_remind(cx: &mut App) {
    let l = model(cx).target.or_else(|| synk_core::drives::list().into_iter().find(|d| d.usb && d.total > 0).map(|d| d.letter));
    let Some(l) = l else { return };
    open(cx);
    cx.spawn(async move |cx| {
        for _ in 0..60 {
            cx.background_executor().timer(Duration::from_millis(50)).await;
            let done = cx
                .update(|cx| {
                    let Some(w) = cx.try_global::<Chinh>().and_then(|g| g.win) else { return false };
                    w.update(cx, |t, _, cx| {
                        t.pane = Pane::Home;
                        t.set = false;
                        t.menu = None;
                        t.dlg = Some(Dlg::HomeRemind(l));
                        cx.notify();
                    })
                    .is_ok()
                });
            if done {
                break;
            }
        }
    })
    .detach();
}

/// 1.0.13: trượt tháo trong khay — cùng đường với Trang chủ. Còn app chủ (Claude, VS Code…) chạy từ ổ thì mở cửa sổ
/// chính và hiện hộp thoại hỏi thoát (khay không có chỗ cho hộp thoại).
pub fn tray_eject(cx: &mut App) {
    let Some(hosts) = try_eject(cx, false) else { return };
    open(cx);
    cx.spawn(async move |cx| {
        for _ in 0..60 {
            cx.background_executor().timer(Duration::from_millis(50)).await;
            let done = cx
                .update(|cx| {
                    let Some(w) = cx.try_global::<Chinh>().and_then(|g| g.win) else { return false };
                    w.update(cx, |t, _, cx| {
                        t.pane = Pane::Home;
                        t.set = false;
                        t.dlg = Some(Dlg::QuitHost(hosts.clone(), false));
                        cx.notify();
                    })
                    .is_ok()
                });
            if done {
                break;
            }
        }
    })
    .detach();
}

/// Mở hộp đổi tên / màu của ổ (từ tab Thiết bị).
pub fn edit_drive(cx: &mut App, serial: String) {
    cx.defer(move |cx| {
        let Some(w) = cx.try_global::<Chinh>().and_then(|g| g.win) else { return };
        let _ = w.update(cx, |t, window, cx| {
            let p = synk_core::drive_stats::profile(&serial);
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            t.drive_edit = Some(DriveEdit { serial, name: p.name, color: p.color, focus });
            cx.notify();
        });
    });
}

/// Nút "Kết nối lại ổ" ở khay.
pub fn tray_reconnect() {
    log("ket noi lai o (khay)");
    eject::ej_reconnect();
}

fn letter(cx: &App) -> Option<String> {
    model(cx).target.map(|l| l.to_string())
}

fn rescan(cx: &mut App) {
    let m = model(cx);
    if m.st.phase == Phase::Live {
        if let Some(l) = m.target {
            eject::ej_scan(l.to_string());
        }
    }
}

/// 09/12 — Trượt để dọn & tháo: còn app giữ ổ → tự tắt tiến trình nền / công cụ, đóng lịch sự app còn lại rồi tháo
/// (eject::ej_clean_eject). Có app chủ (Claude, VS Code, Cursor…) chạy từ ổ → trả về tên để vỏ hỏi "Thoát hẳn" trước.
/// App nền đang mở file trên ổ (có thể đang render / chép) cũng phải hỏi. `skip` = tháo mà không sao lưu trước.
fn try_eject(cx: &mut App, skip: bool) -> Option<Vec<String>> {
    let m = model(cx);
    if m.st.phase != Phase::Live || m.ej.cleaning {
        return None;
    }
    let l = m.target?;
    if m.st.active > 0 {
        let hosts: Vec<String> = m.ej.blockers.iter().filter(|b| b.h.kind == "host" || eject::needs_ask(&b.h)).map(|b| b.h.name.clone()).collect();
        if !hosts.is_empty() {
            return Some(hosts);
        }
        log(format!("truot don & thao o {l}:"));
        eject::ej_clean_eject(l.to_string(), false, skip);
        return None;
    }
    log(format!("truot thao o {l}:"));
    eject::ej_eject(l.to_string(), skip);
    None
}

// ---------------------------------------------------------------- Model → HomeState

const PAL: [(u32, u32); 6] = [(0x2a1a4a, 0xc8a6ff), (0x0f2a44, 0x6cc4ff), (0x33290f, 0xffd166), (0x12301f, 0x7ee2a0), (0x3a1a22, 0xff9db0), (0x1d2230, 0x9aa7c7)];

/// eject.svelte.ts hash: (a·31 + mã ký tự) >>> 0, gốc 7 — theo đơn vị UTF-16 như JS
fn hash(s: &str) -> u32 {
    s.encode_utf16().fold(7u32, |a, c| a.wrapping_mul(31).wrapping_add(c as u32))
}

/// eject.svelte.ts initials: bỏ tiền tố hãng, 2 chữ đầu ("Adobe Photoshop" → "Ph", "Claude Code" → "CC")
fn initials(n: &str) -> String {
    let mut t = n.trim_start();
    for pre in ["Microsoft", "Adobe", "Windows", "Google"] {
        // `get`: tên có dấu hoặc chữ Hán thì vị trí cắt có thể rơi giữa một ký tự
        let (Some(head), Some(rest)) = (t.get(..pre.len()), t.get(pre.len()..)) else { continue };
        if head.eq_ignore_ascii_case(pre) && rest.starts_with(char::is_whitespace) {
            t = rest.trim_start();
            break;
        }
    }
    let w: Vec<&str> = t.split(|c: char| c.is_whitespace() || c == '.' || c == '_' || c == '-').filter(|x| !x.is_empty()).collect();
    let a = w.first().and_then(|x| x.chars().next());
    let b = w.get(1).and_then(|x| x.chars().next()).or_else(|| w.first().and_then(|x| x.chars().nth(1)));
    match (a, b) {
        (Some(a), Some(b)) => format!("{}{}", a.to_uppercase(), b.to_lowercase()),
        (Some(a), None) => a.to_string(),
        _ => "?".into(),
    }
}

/// Main.svelte shortCpu
fn short_cpu(n: &str) -> String {
    let mut x = n.to_string();
    for pat in ["Intel ", "AMD ", "Core ", "Processor", "CPU", "(R)", "(TM)"] {
        x = x.replace(pat, "");
    }
    if let Some(i) = x.find(" Gen ") {
        let pre = &x[..i];
        if pre.ends_with("st") || pre.ends_with("nd") || pre.ends_with("rd") || pre.ends_with("th") {
            let start = pre.rfind(|c: char| !c.is_ascii_alphanumeric()).map(|k| k + 1).unwrap_or(0);
            x = format!("{}{}", &x[..start], &x[i + 5..]);
        }
    }
    if let Some(i) = x.find('@') {
        x.truncate(i);
    }
    x.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn gbf(b: f64, d: usize) -> String {
    format!("{:.*}", d, b / 1073741824.).replace('.', ",")
}

/// App giữ ổ và tiến trình nền giữ ổ, dùng chung cho Trang chủ và khay.
/// Công cụ / tiến trình nền (node, bash, cargo…) gộp một dòng, tự tắt khi trượt.
pub fn holders(m: &Model) -> (Vec<Blocker>, Vec<SharedString>) {
    let tools: Vec<SharedString> = m.ej.blockers.iter().filter(|b| matches!(b.h.kind, "tool" | "bg") && !eject::needs_ask(&b.h)).map(|b| SharedString::from(b.h.name.clone())).collect();
    let blockers = m
        .ej
        .blockers
        .iter()
        .filter(|b| !matches!(b.h.kind, "tool" | "bg") || eject::needs_ask(&b.h))
        .map(|b| {
            let h = &b.h;
            let (bg, fg) = if h.kind == "explorer" { PAL[2] } else { PAL[(hash(&h.exe) % PAL.len() as u32) as usize] };
            let more = if h.paths.len() > 1 { format!("  +{} mục", h.paths.len() - 1) } else { String::new() };
            Blocker {
                id: h.pid.to_string().into(),
                name: h.name.clone().into(),
                short: if h.kind == "explorer" { "Ex".into() } else { initials(&h.name).into() },
                bg: rgb(bg),
                fg: rgb(fg),
                why: h.why.clone().into(),
                files: format!("{}{more}", h.paths.first().cloned().unwrap_or_default()).into(),
                act: match h.kind {
                    "explorer" => "Đóng cửa sổ",
                    "host" => "Thoát hẳn",
                    "bg" => "Tắt hẳn",
                    _ => "Đóng", // đóng như bấm ✕: app tự hỏi lưu
                }
                .into(),
                write: if h.files > 0 { 1. } else { 0. },
                resolved: false,
                busy: b.closing,
                stuck: b.stuck,
                msg: b.msg.clone().into(),
            }
        })
        .collect();
    (blockers, tools)
}

fn home_state(m: &Model, layout: Layout) -> HomeState {
    let mut t = m.st.clone();
    t.shift = (m.last_tick.elapsed().as_secs_f32() * 1000. / t.step_ms.max(1.)).clamp(0., 1.);
    let (blockers, tools) = holders(m);
    let info = m.info.as_ref();
    let gpu_sub: SharedString = match (info.and_then(|i| i.gpu_name.clone()), m.vram_used) {
        (Some(n), Some(v)) => format!(
            "{} · VRAM {}/{} GB",
            n.replace("NVIDIA ", "").replace("GeForce ", ""),
            gbf(v as f64, 1),
            gbf(info.and_then(|i| i.vram_total).unwrap_or(0) as f64, 0)
        )
        .into(),
        _ => "Không thấy GPU NVIDIA".into(),
    };
    HomeState {
        t,
        fam_may: None,
        backup: None,
        media: Media::None,
        blockers,
        scanned: m.ej.scanned,
        scanning: m.ej.scanning,
        closing_all: m.ej.closing_all,
        denied: m.ej.denied,
        self_on_drive: m.ej.self_on_drive,
        disks: Vec::new(),
        disk: 'C',
        mix: MixState::default(),
        cpu_sub: match info {
            Some(i) => format!("{} · {} luồng", short_cpu(&i.cpu_name), i.threads).into(),
            None => "—".into(),
        },
        gpu_sub,
        ram_sub: format!("{} / {} GB", gbf(m.ram_used as f64, 1), gbf(info.map(|i| i.ram_total).unwrap_or(0) as f64, 0)).into(),
        net_u: m.net_u,
        net_name: m.net_name.clone().into(),
        layout,
        tools,
        cleaning: m.ej.cleaning,
        cleaned: m.ej.cleaned.iter().map(|c| SharedString::from(c.clone())).collect(),
        devices: Vec::new(),
        keys_on: false,
        tool_order: vec![],
    }
}

impl Render for MainWin {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::env::var_os("SYNK_PROF").is_some() {
            use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
            static N: AtomicU64 = AtomicU64::new(0);
            static T: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
            let n = N.fetch_add(1, Relaxed) + 1;
            let mut t = T.lock().unwrap();
            let t0 = t.get_or_insert_with(std::time::Instant::now);
            if t0.elapsed().as_secs() >= 3 {
                log(format!("prof: {} render/3s", n));
                N.store(0, Relaxed);
                *t = Some(std::time::Instant::now());
            }
        }
        dialog::begin(cx);
        let th = synk_ui::theme::theme(cx);
        let p = th.css;
        let (_, layout) = bento_now(cx);
        let mut st = home_state(model(cx), layout);
        st.devices = crate::thietbi::home_devs(cx, true);
        // dải media Premiere, tiến độ sao lưu
        let tgt = model(cx).target;
        crate::mediachk::track(cx, tgt);
        st.media = crate::mediachk::home_media(cx);
        st.backup = crate::caidat::home_backup(cx);
        st.disks = home_disks(cx);
        st.disk = cx.default_global::<HomeUi>().disk;
        if self.pane == Pane::Home {
            st.mix = home_mix(cx);
        }
        st.keys_on = cx.try_global::<crate::hienphim::Hp>().is_some_and(|h| h.st.cfg.enabled);
        st.tool_order = cx.global::<CfgG>().0.home_tools().into_iter().map(Into::into).collect();
        // 1.0.25: dòng phụ ô tiện ích "Quản lý font" = số họ font đã cài trong máy (None = chưa quét)
        st.fam_may = Some(synk_core::fontmay::brief()).filter(|(_, n)| *n > 0).map(|(_, n)| n);
        let maxed = window.is_maximized();
        let me = cx.entity();
        let me2 = me.clone();
        let pane = self.pane;
        if crate::hienphim::PREVIEW.load(std::sync::atomic::Ordering::Relaxed) != (pane == Pane::Keys) {
            crate::hienphim::set_preview(cx, pane == Pane::Keys); // khung xem trước bắt phím khi đang mở tab
        }
        let active = match pane {
            Pane::Home => 0,
            Pane::Cap => 1,
            Pane::Clean => 2,
            Pane::Disk => 3,
            Pane::Dev => 4,
            Pane::Keys => 5,
            Pane::Pr => 6,
            Pane::Sys => 7,
            Pane::Fm => usize::MAX,
        };
        let btn_on = match self.menu {
            Some(Menu::Eco) => Some("eco"),
            Some(Menu::Layout) => Some("layout"),
            None if self.set => Some("gear"),
            None => None,
        };
        let me_tab = cx.entity();
        let me_btn = cx.entity();
        let tb = TitleBar::new(active)
            .btn_on(btn_on)
            .turning(self.reloading)
            .on_tab(move |i, _, cx| {
                let p = [Pane::Home, Pane::Cap, Pane::Clean, Pane::Disk, Pane::Dev, Pane::Keys, Pane::Pr, Pane::Sys][i.min(7)];
                load_pane(cx, p);
                me_tab.update(cx, |t, cx| {
                    t.pane = p;
                    t.menu = None;
                    cx.notify();
                });
            })
            .on_btn(move |id, window, cx| match id {
                "min" => window.minimize_window(),
                "max" if window.is_maximized() => {
                    // GPUI trên Windows chỉ phóng to khi gọi zoom_window().
                    use windows::Win32::UI::WindowsAndMessaging::{ShowWindowAsync, SW_RESTORE};
                    if let Some(hwnd) = sys::hwnd_of(window) {
                        unsafe { let _ = ShowWindowAsync(hwnd, SW_RESTORE); }
                    }
                }
                "max" => window.zoom_window(),
                "close" => {
                    window.remove_window();
                    closed(cx);
                }
                "gear" => crate::caidat::open(cx, crate::caidat::Tab::Ui),
                "give" => crate::caidat::open(cx, crate::caidat::Tab::Give),
                "update" => crate::caidat::open(cx, crate::caidat::Tab::About),
                "reload" => {
                    rescan(cx);
                    crate::thietbi::refresh(cx);
                    me_btn.update(cx, |t, cx| {
                        t.reloading = true;
                        cx.notify();
                        cx.spawn(async move |this, cx| {
                            cx.background_executor().timer(Duration::from_millis(900)).await;
                            let _ = this.update(cx, |t, cx| {
                                t.reloading = false;
                                cx.notify();
                            });
                        })
                        .detach();
                    });
                }
                "eco" | "layout" => me_btn.update(cx, |t, cx| {
                    let m = if id == "eco" { Menu::Eco } else { Menu::Layout };
                    t.menu = if t.menu == Some(m) { None } else { Some(m) };
                    if m == Menu::Layout {
                        t.pane = Pane::Home; // bố cục chỉ có ở Trang chủ
                    }
                    cx.notify();
                }),
                other => log(format!("bam nut '{other}' tren thanh tieu de: chua co o ban Rust")),
            });
        let me_split = cx.entity();
        let home = Home::new(st)
            .titlebar(tb.clone())
            .split_on(self.split)
            .on_split(move |sp, window, cx| me_split.update(cx, |t, cx| t.start_split(sp, window, cx)))
            .eject_drag(self.drag)
            .on_eject_down(move |max, window, cx| me.update(cx, |t, cx| t.start_eject_drag(max, window, cx)))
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
            .on_resolve({
                let me = cx.entity();
                move |id, _, cx| {
                    let (Some(l), Ok(pid)) = (letter(cx), id.parse::<u32>()) else { return };
                    // app chủ, app nền đang mở file, app không chịu đóng: tắt cả cây tiến trình nên hỏi trước
                    let ask = model(cx).ej.blockers.iter().find(|b| b.h.pid == pid && (b.stuck || b.h.kind == "host" || eject::needs_ask(&b.h))).map(|b| (b.h.name.clone(), b.h.paths.clone()));
                    if let Some((name, files)) = ask {
                        me.update(cx, |t, cx| {
                            t.dlg = Some(Dlg::Kill(pid, name, files));
                            cx.notify();
                        });
                    } else {
                        log(format!("dong app giu o pid {pid}"));
                        eject::ej_close(l, pid);
                    }
                }
            })
            .on_focus_app(|id, _, _| {
                if let Ok(pid) = id.parse::<u32>() {
                    eject::ej_focus(pid);
                }
            })
            .on_kill_tools(|_, cx| {
                if let Some(l) = letter(cx) {
                    log("tat tien trinh nen giu o");
                    eject::ej_kill_tools(l);
                }
            })
            .on_dev_open({
                let me = cx.entity();
                move |id: SharedString, _, cx| {
                    me.update(cx, |t, cx| {
                        t.pane = Pane::Dev;
                        cx.notify();
                    });
                    crate::thietbi::ensure_read(cx);
                    // 1.0.11: bấm thẻ nào mở đúng thiết bị đó (id rỗng = nút "Mở tab Thiết bị" → giữ thiết bị đang chọn)
                    if !id.is_empty() {
                        crate::thietbi::pick_dev(cx, &id);
                    }
                }
            })
            .on_dev_act(|a: DevAct, _, cx| {
                if crate::thietbi::dev_act(cx, a) {
                    go_tab(cx, "dev");
                }
            })
            .on_disk(|a, _, cx| disk_act(cx, a))
            .on_mix(|a, _, cx| mix_act(cx, a))
            .on_tool_move(|from, to, _, cx| {
                // 1.0.15: kéo ô tiện ích thả lên ô khác → chèn vào chỗ ô đó, lưu ui.json
                let c = &mut cx.global_mut::<CfgG>().0;
                let mut o = c.home_tools();
                if let (Some(i), Some(j)) = (o.iter().position(|x| *x == from.as_ref()), o.iter().position(|x| *x == to.as_ref())) {
                    let k = o.remove(i);
                    o.insert(j, k);
                    c.set_home_tools(&o);
                }
                cx.refresh_windows();
            })
            .on_quick(|k, _, cx| match k {
                "fonts" => go_tab(cx, "fm"),
                "backup-set" => crate::caidat::open(cx, crate::caidat::Tab::Backup),
                // 1.0.9: hàng tiện ích dưới thẻ Thiết bị
                "go-sys" => go_tab(cx, "sys"),
                "go-clean" => go_tab(cx, "clean"),
                "go-keys" => go_tab(cx, "keys"),
                "go-cap" => go_tab(cx, "cap"),
                "go-pr" => go_tab(cx, "pr"),
                "keys-toggle" => {
                    let on = cx.try_global::<crate::hienphim::Hp>().is_some_and(|h| h.st.cfg.enabled);
                    let tx = cx.global::<crate::HpTx>().0.clone();
                    crate::hienphim::set_enabled(cx, !on, &tx);
                    cx.refresh_windows();
                }
                _ => {}
            })
            .on_media({
                let me = cx.entity();
                move |_, cx| {
                    me.update(cx, |t, cx| {
                        t.dlg = Some(Dlg::Media);
                        cx.notify();
                    })
                }
            })
            .on_close_all(|_, cx| {
                // eject.svelte.ts closeAll: đóng lịch sự từng app chưa kẹt / chưa đang đóng
                let Some(l) = letter(cx) else { return };
                // app chủ và app nền đang mở file: để người dùng tự bấm tắt từng cái (có hỏi)
                let pids: Vec<u32> = model(cx).ej.blockers.iter().filter(|b| !b.stuck && !b.closing && !matches!(b.h.kind, "tool" | "bg" | "host")).map(|b| b.h.pid).collect();
                eject::ej_kill_tools(l.clone());
                for pid in pids {
                    eject::ej_close(l.clone(), pid);
                }
            })
            .on_close_all_force(move |_, cx| {
                let names: Vec<String> = model(cx).ej.blockers.iter().map(|b| b.h.name.clone()).collect();
                me2.update(cx, |t, cx| {
                    t.dlg = Some(Dlg::CloseAllForce(names));
                    cx.notify();
                });
            })
            .on_rescan(|_, cx| rescan(cx))
            .on_reconnect(|_, _| {
                log("ket noi lai o");
                eject::ej_reconnect();
            });

        let dlg = self.dlg.as_ref().map(|d| match d {
            Dlg::Media => {
                let me = cx.entity();
                let w = (f32::from(window.viewport_size().width) - 32.).min(440.);
                let (title, list, sz) = crate::mediachk::dialog_data(cx).unwrap_or_else(|| ("Không còn file ngoài ổ".into(), Vec::new(), "0 MB".into()));
                let has = !list.is_empty();
                div().absolute().inset_0().child(
                    dialog::backdrop().child(
                        Dialog::new(title)
                            .list(list)
                            .body(if has {
                                format!("Các file này nằm trên máy này, không có trên ổ — mang ổ sang máy khác Premiere sẽ báo Media Offline.\nS.ynk chép ({sz}) vào thư mục _media-ngoai cạnh từng dự án; bản gốc và file .prproj giữ nguyên. Ở máy kia: Link Media → trỏ tới _media-ngoai.")
                            } else {
                                "Mọi dự án Premiere trên ổ đã đủ file.".to_string()
                            })
                            .ok(if has { "Gom vào ổ" } else { "Đóng" })
                            .width(w)
                            .on_pick(move |id, _, cx| {
                                if id == "ok" && has {
                                    crate::mediachk::collect_all(cx);
                                }
                                me.update(cx, |t, cx| {
                                    t.dlg = None;
                                    cx.notify();
                                });
                            }),
                    ),
                )
            }
            Dlg::CloseAllForce(names) => {
                let me = cx.entity();
                let w = (f32::from(window.viewport_size().width) - 32.).min(400.);
                div().absolute().inset_0().child(
                    dialog::backdrop().child(
                        Dialog::new(format!("Buộc đóng {} app đang giữ ổ?", names.len()))
                            .list(names.clone())
                            .body("S.ynk bấm ✕ cho từng app (app tự hỏi lưu). App nào chưa thoát sau 8 giây sẽ bị buộc tắt — phần chưa lưu sẽ mất.\nExplorer chỉ đóng cửa sổ thư mục, không bị tắt.")
                            .ok("Buộc đóng")
                            .danger(true)
                            .width(w)
                            .on_pick(move |id, _, cx| {
                                if id == "ok" {
                                    if let Some(l) = letter(cx) {
                                        log("dong tat ca app giu o (buoc tat sau 8 s)");
                                        eject::ej_close_all(l);
                                    }
                                }
                                me.update(cx, |t, cx| {
                                    t.dlg = None;
                                    cx.notify();
                                });
                            }),
                    ),
                )
            }
            Dlg::HomeRemind(l) => {
                let l = *l;
                let me = cx.entity();
                let me2 = me.clone();
                let w = (f32::from(window.viewport_size().width) - 32.).min(420.);
                div().absolute().inset_0().child(
                    dialog::backdrop().child(
                        Dialog::new("Tháo ổ trước khi về?")
                            .body(format!("Ổ {l}: đang cắm. Tháo an toàn trước khi về để không mất dữ liệu đang ghi.\nS.ynk đóng app đang giữ ổ (app tự hỏi lưu nếu cần), ghi nốt dữ liệu rồi tháo."))
                            .ok("Tháo an toàn")
                            .width(w)
                            .on_pick(move |id, _, cx| {
                                me.update(cx, |t, cx| {
                                    t.dlg = None;
                                    cx.notify();
                                });
                                if id == "ok" {
                                    if let Some(hosts) = try_eject(cx, false) {
                                        me2.update(cx, |t, cx| {
                                            t.dlg = Some(Dlg::QuitHost(hosts, false));
                                            cx.notify();
                                        });
                                    }
                                }
                            }),
                    ),
                )
            }
            Dlg::Kill(pid, name, files) => {
                let me = cx.entity();
                let pid = *pid;
                let w = (f32::from(window.viewport_size().width) - 32.).min(400.);
                div().absolute().inset_0().child(
                    dialog::backdrop().child(
                        Dialog::new(format!("Tắt hẳn {name}?"))
                            .list(files.iter().take(4).cloned())
                            .body("Việc app đang làm (render, chép, xuất file…) dừng ngay, phần chưa lưu sẽ mất.")
                            .ok("Tắt hẳn")
                            .danger(true)
                            .width(w)
                            .on_pick(move |id, _, cx| {
                                if let ("ok", Some(l)) = (id, letter(cx)) {
                                    log(format!("tat han app giu o pid {pid}"));
                                    eject::ej_kill(l, pid);
                                }
                                me.update(cx, |t, cx| {
                                    t.dlg = None;
                                    cx.notify();
                                });
                            }),
                    ),
                )
            }
            Dlg::QuitHost(hosts, skip) => {
                let me = cx.entity();
                let skip = *skip;
                let w = (f32::from(window.viewport_size().width) - 32.).min(400.);
                div().absolute().inset_0().child(
                    dialog::backdrop().child(
                        Dialog::new(format!("Thoát hẳn {} để tháo ổ?", hosts.join(", ")))
                            .list(hosts.clone())
                            .body("App này chạy từ ổ hoặc đang mở file trên ổ nên phải thoát hẳn mới tháo được. Việc đang chạy sẽ dừng, phần chưa lưu sẽ mất.\nS.ynk tắt luôn tiến trình nền đi kèm (node, bash, cargo…), đóng các app còn lại (app tự hỏi lưu) rồi tháo.")
                            .ok("Thoát hẳn & tháo")
                            .danger(true)
                            .width(w)
                            .on_pick(move |id, _, cx| {
                                if id == "ok" {
                                    if let Some(l) = letter(cx) {
                                        log("thoat han app chu + don & thao");
                                        eject::ej_clean_eject(l, true, skip);
                                    }
                                }
                                me.update(cx, |t, cx| {
                                    t.dlg = None;
                                    cx.notify();
                                });
                            }),
                    ),
                )
            }
        });

        let dlg = backup_dialog(window, cx).or(dlg);

        // 1.0.27: hộp đổi tên / màu riêng của ổ (lưu theo serial)
        let drive_dlg = self.drive_edit.as_ref().map(|de| {
            let th = synk_ui::theme::theme(cx);
            let dp = &th.css;
            let w = (f32::from(window.viewport_size().width) - 32.).min(420.);
            let focus = de.focus.clone();
            let focused = focus.is_focused(window);
            let name_now = de.name.clone();
            let color_now = de.color.clone();
            let serial_now = de.serial.clone();
            let me_esc = cx.entity();
            let me_in = cx.entity();
            let me_save = cx.entity();
            let me_save_key = me_save.clone();
            let focus_click = focus.clone();
            let focus_sw = focus.clone();
            let mut sw = div().flex().flex_wrap().gap(px(8.));
            for c in synk_core::drive_stats::COLORS {
                let on = c.eq_ignore_ascii_case(&color_now);
                let c2 = c.to_string();
                let me = cx.entity();
                let foc = focus_sw.clone();
                let v = u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0xd4f03c);
                sw = sw.child(
                    div()
                        .id(SharedString::from(format!("de-c-{c}")))
                        .size(px(26.))
                        .rounded(px(13.))
                        .bg(rgb(v))
                        .border_2()
                        .border_color(if on { dp.t1 } else { gpui_kit::transparent_black().into() })
                        .cursor_pointer()
                        .on_click(move |_, window, cx| {
                            me.update(cx, |t, cx| {
                                if let Some(d) = &mut t.drive_edit {
                                    d.color = c2.clone();
                                }
                                cx.notify();
                            });
                            window.focus(&foc, cx);
                        }),
                );
            }
            let saved_serial = serial_now.clone();
            div().absolute().inset_0().child(
                dialog::backdrop().child(
                    div()
                        .id("de-panel")
                        .w(px(w))
                        .p(px(18.))
                        .rounded(px(18.))
                        .bg(dp.s2)
                        .border_1()
                        .border_color(dp.line2)
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(div().flex().items_center().gap(px(8.)).child(synk_ui::icons::lin("drive", 16., dp.t2)).child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(dp.t1).child("Đổi tên / màu ổ")))
                        .child(div().text_size(px(10.5)).text_color(dp.t3).child(format!("Lưu theo serial ổ: {saved_serial}")))
                        .child(
                            div()
                                .id("de-input")
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .h(px(34.))
                                .px(px(10.))
                                .rounded(px(10.))
                                .bg(dp.s1)
                                .border_1()
                                .border_color(if focused { synk_ui::theme::alpha(dp.ok, 0.6) } else { dp.line })
                                .cursor_text()
                                .track_focus(&focus)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_size(px(12.))
                                        .text_color(if name_now.is_empty() { dp.t3 } else { dp.t1 })
                                        .child(if name_now.is_empty() { "Đặt tên cho ổ (trống = tên mặc định)…".to_string() } else { name_now.clone() }),
                                )
                                .when(focused, |d| d.child(div().w(px(1.)).h(px(15.)).bg(dp.ok)))
                                .on_click(move |_, window, cx| {
                                    window.focus(&focus_click, cx);
                                })
                                .on_key_down(move |e, _, cx| {
                                    let k = &e.keystroke;
                                    if k.key == "escape" {
                                        me_esc.update(cx, |t, cx| {
                                            t.drive_edit = None;
                                            cx.notify();
                                        });
                                        return;
                                    }
                                    if k.key == "enter" {
                                        me_save_key.update(cx, |t, cx| {
                                            if let Some(d) = t.drive_edit.take() {
                                                synk_core::drive_stats::set_profile(&d.serial, &d.name, &d.color);
                                            }
                                            cx.notify();
                                        });
                                        return;
                                    }
                                    me_in.update(cx, |t, cx| {
                                        if let Some(d) = &mut t.drive_edit {
                                            match k.key.as_str() {
                                                "backspace" => {
                                                    d.name.pop();
                                                }
                                                _ => {
                                                    if !k.modifiers.control && !k.modifiers.platform && !k.modifiers.alt {
                                                        if let Some(ch) = &k.key_char {
                                                            if !ch.is_empty() && !ch.chars().any(char::is_control) {
                                                                for cc in ch.chars() {
                                                                    if !synk_core::telex::push(&mut d.name, cc) {
                                                                        d.name.push(cc);
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(div().text_size(px(11.)).text_color(dp.t2).child("Màu riêng"))
                        .child(sw)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .id("de-cancel")
                                        .px(px(12.))
                                        .h(px(30.))
                                        .rounded(px(999.))
                                        .bg(dp.s3)
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .child(div().text_size(px(11.5)).text_color(dp.t2).child("Huỷ"))
                                        .on_click({
                                            let me = cx.entity();
                                            move |_, _, cx| {
                                                me.update(cx, |t, cx| {
                                                    t.drive_edit = None;
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                )
                                .child(div().flex_1())
                                .child(
                                    div()
                                        .id("de-save")
                                        .px(px(14.))
                                        .h(px(30.))
                                        .rounded(px(999.))
                                        .bg(dp.ok)
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .child(div().text_size(px(11.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0x111111)).child("Lưu"))
                                        .on_click(move |_, _, cx| {
                                            me_save.update(cx, |t, cx| {
                                                if let Some(d) = t.drive_edit.take() {
                                                    synk_core::drive_stats::set_profile(&d.serial, &d.name, &d.color);
                                                }
                                                cx.notify();
                                            });
                                        }),
                                ),
                        ),
                ),
            )
        });
        let dlg = dlg.or_else(|| crate::dondep::dialog(window, cx));
        let dlg = dlg.or_else(|| if self.pane == Pane::Disk { crate::dungluong::dialog(window, cx) } else { None });
        let dlg = dlg.or_else(|| crate::hethong::dialog(window, cx));
        let dlg = dlg.or_else(|| crate::fontmay::dialog(window, cx));
        let dlg = dlg.or_else(|| {
            use crate::capnhat::Upd;
            let Upd::Newer { ver, url, asset, sum, .. } = crate::capnhat::state(cx) else { return None };
            let local = crate::capnhat::is_local(&url);
            let remote = asset.clone().zip(sum.clone());
            if (!local && remote.is_none()) || self.upd_skip == ver || synk_core::settings::setting(crate::capnhat::SKIP).is_some_and(|s| s == ver) {
                return None;
            }
            let me = cx.entity();
            let w = (f32::from(window.viewport_size().width) - 32.).min(400.);
            let v2 = ver.clone();
            let title = if local { format!("Có bản S.ynk {ver} trên ổ cứng") } else { format!("Có bản S.ynk {ver} trên GitHub") };
            let body = if local {
                format!("Đang dùng {}. Cài ngay: S.ynk tự tắt, thay bản mới rồi mở lại (cài đặt của bạn giữ nguyên).", crate::capnhat::CUR)
            } else {
                format!("Đang dùng {}. Tải và cài bản mới từ GitHub Releases (xác thực SHA256): S.ynk tự tắt, thay bản mới rồi mở lại (cài đặt của bạn giữ nguyên).", crate::capnhat::CUR)
            };
            let url2 = url.clone();
            let remote2 = remote.clone();
            Some(
                div().absolute().inset_0().child(
                    dialog::backdrop().child(
                        Dialog::new(title)
                            .body(body)
                            .ok("Cài ngay")
                            .width(w)
                            .on_pick(move |id, _, cx| {
                                if id == "ok" {
                                    if local {
                                        crate::capnhat::install_now(cx, &url2, &v2);
                                    } else if let Some((a, s)) = remote2.clone() {
                                        crate::capnhat::download(cx, &a, &s, &v2, true, redraw);
                                    }
                                    // lỗi hoặc đang bận: hộp này không bật lại ngay, vẫn cài được ở Cài đặt › Giới thiệu
                                    let v = v2.clone();
                                    me.update(cx, |t, cx| {
                                        t.upd_skip = v;
                                        cx.notify();
                                    });
                                } else {
                                    let v = v2.clone();
                                    me.update(cx, |t, cx| {
                                        t.upd_skip = v;
                                        cx.notify();
                                    });
                                }
                            }),
                    ),
                ),
            )
        });

        // câu báo của tab Hệ thống / Quản lý font: nổi ở đáy cửa sổ, cuộn tới đâu cũng thấy
        let toast = match pane {
            Pane::Fm => crate::fontmay::toast(cx),
            Pane::Disk => crate::dungluong::toast(cx),
            Pane::Sys => crate::hethong::toast(cx).map(|m| (m, false)),
            _ => None,
        }
        .map(|(m, bad)| {
            div().absolute().left_0().right_0().bottom(px(18.)).px(px(24.)).flex().justify_center().child(
                div()
                    .max_w(px(560.))
                    .px(px(14.))
                    .py(px(9.))
                    .rounded(px(14.))
                    .bg(p.s3)
                    .border_1()
                    .border_color(if bad { p.bad } else { p.line2 })
                    .shadow_lg()
                    .text_size(px(11.))
                    .text_color(p.t1)
                    .whitespace_normal()
                    .child(m),
            )
        });

        let body: AnyElement = match pane {
            Pane::Home => home.into_any_element(),
            // tab Dung lượng tự cuộn từng danh sách: thân cao cố định, không bọc vùng cuộn
            Pane::Disk => div()
                .size_full()
                .flex()
                .flex_col()
                .font_family(synk_ui::theme::FONT_UI)
                .text_color(p.t1)
                .child(tb)
                .child(div().flex_1().min_h_0().px(px(10.)).pb(px(10.)).child(crate::dungluong::pane(window, cx)))
                .into_any_element(),
            other => {
                let inner: AnyElement = match other {
                    Pane::Dev => crate::thietbi::pane(cx, window).into_any_element(),
                    Pane::Keys => crate::tabphim::pane(window, cx).into_any_element(),
                    Pane::Clean => crate::dondep::pane(window, cx).into_any_element(),
                    Pane::Cap => crate::chup::pane(window, cx).into_any_element(),
                    Pane::Pr => crate::chuyenpr::pane(window, cx).into_any_element(),
                    Pane::Fm => crate::fontmay::pane(window, cx).into_any_element(),
                    Pane::Sys => crate::hethong::pane(cx).into_any_element(),
                    _ => placeholder(cx, if other == Pane::Cap { "Chụp & quay màn hình" } else { "Dọn dẹp sâu · tăng tốc" }).into_any_element(),
                };
                // Home tự dựng thanh tiêu đề; tab khác: thanh tiêu đề + thân cuộn
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .font_family(synk_ui::theme::FONT_UI)
                    .text_color(p.t1)
                    .child(tb)
                    // 1.0.21: lề 14 nằm NGOÀI vùng cuộn → nội dung không chạm mép / góc bo cửa sổ khi cuộn
                    .child(div().flex_1().min_h_0().flex().flex_col().p(px(14.)).child(div().id("pane-body").flex_1().min_h_0().overflow_y_scroll().child(inner)))
                    .into_any_element()
            }
        };
        let on_disk = pane == Pane::Disk && !self.set && self.menu.is_none();
        let menu = self.menu.map(|m| {
            let me = cx.entity();
            let me2 = cx.entity();
            let close = move |cx: &mut App| {
                me.update(cx, |t, cx| {
                    t.menu = None;
                    cx.notify();
                })
            };
            let panel: AnyElement = match m {
                Menu::Eco => menu_box(cx)
                    .id("eco-pop")
                    .font_family(synk_ui::theme::FONT_UI)
                    .w(px(376.))
                    .max_h(px(620.))
                    .overflow_y_scroll()
                    .p(px(14.))
                    .rounded(px(18.))
                    .child(div().mx(px(6.)).mb(px(6.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Hệ sinh thái SCCTLM"))
                    .children(crate::caidat::eco_list(cx))
                    .into_any_element(),
                Menu::Layout => layout_menu(cx, move |cx| {
                    me2.update(cx, |t, cx| {
                        t.menu = None;
                        cx.notify();
                    })
                })
                .into_any_element(),
            };
            div()
                .id("menu-layer")
                .absolute()
                .inset_0()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| close(cx))
                .child(
                    div()
                        .id("menu-panel")
                        .absolute()
                        .top(px(50.))
                        .right(px(match (m, self.pane) {
                            (Menu::Layout, _) => 114.,
                            (Menu::Eco, Pane::Home) => 218.,
                            (Menu::Eco, _) => 192.,
                        }))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(panel),
                )
        });
        let me_key = cx.entity();
        let me_drop = cx.entity();

        // khung .win: bo 28, viền 1 line2 (ui-standard.css 97-99); phóng to → góc vuông, bỏ viền
        div()
            .id("win-root")
            .size_full()
            .track_focus(&self.focus)
            .capture_key_down(|e, window, cx| {
                if dialog::key(&e.keystroke.key, e.is_held, window, cx) {
                    cx.stop_propagation();
                }
            })
            // 1.0.7: thả file .prproj vào bất kỳ đâu trong cửa sổ → sang tab Premiere và mở file đó
            .on_drop(move |paths: &ExternalPaths, _, cx| {
                if crate::chuyenpr::drop_paths(cx, paths.paths()) {
                    me_drop.update(cx, |t, cx| {
                        t.pane = Pane::Pr;
                        t.menu = None;
                        cx.notify();
                    });
                }
            })
            .on_key_down(move |e, window, cx| {
                let k = &e.keystroke;
                if on_disk && crate::dungluong::key(k, e.is_held, window, cx) {
                    return;
                }
                if k.key == "escape" {
                    me_key.update(cx, |t, cx| {
                        // Esc đóng Cài đặt, trừ khi đang gõ trong một ô
                        if t.menu.is_none() && t.focus.is_focused(window) {
                            t.set = false;
                        }
                        t.menu = None;
                        cx.notify();
                    });
                } else if k.key == "z" && k.modifiers.control && !k.modifiers.shift {
                    undo_bento(cx);
                }
            })
            .child(
            div()
                .relative()
                .size_full()
                .bg(p.bg)
                .when(!maxed, |d| d.rounded(px(28.)).border_1().border_color(p.line2))
                .overflow_hidden()
                .child(body)
                .children(menu)
                .children(self.set.then(|| crate::caidat::popup(cx, window)))
                .children(toast)
                .children(drive_dlg)
                .children(dlg),
        )
    }
}

/// Tháo ổ đang chờ sao lưu (tiến độ), hoặc sao lưu chưa đủ và chờ người dùng quyết.
fn backup_dialog(window: &Window, cx: &mut Context<MainWin>) -> Option<Div> {
    let ej = &model(cx).ej;
    let w = (f32::from(window.viewport_size().width) - 32.).min(400.);
    let d = if ej.backing {
        Dialog::new("Đang sao lưu trước khi tháo")
            .body(crate::caidat::backup_line(cx))
            .cancel(Some("Huỷ tháo".into()))
            .ok("Bỏ qua, tháo luôn")
            .enter(false)
            .on_pick(|id, _, _| eject::ej_backup_stop(id == "ok"))
    } else if !ej.bk_fail.is_empty() {
        let me = cx.entity();
        Dialog::new("Sao lưu chưa đủ, vẫn tháo ổ?")
            .body(format!("{}.\nBản sao lưu trên máy đang thiếu so với ổ. Ổ vẫn đang cắm.", ej.bk_fail))
            .ok("Tháo không sao lưu")
            .danger(true)
            .on_pick(move |id, _, cx| {
                eject::ej_backup_dismiss();
                if id == "ok" {
                    if let Some(hosts) = try_eject(cx, true) {
                        me.update(cx, |t, cx| {
                            t.dlg = Some(Dlg::QuitHost(hosts, true));
                            cx.notify();
                        });
                    }
                }
            })
    } else {
        return None;
    };
    Some(div().absolute().inset_0().child(dialog::backdrop().child(d.width(w))))
}

/// Menu bố cục (BentoMenu.svelte): 4 mẫu, Tuỳ chỉnh (nếu đang kéo tay), Hoàn tác, mẹo.
fn layout_menu(cx: &App, close: impl Fn(&mut App) + Clone + 'static) -> Div {
    let p = &synk_ui::theme::theme(cx).css;
    let (cur, _) = bento_now(cx);
    let can_undo = cx.try_global::<BentoG>().is_some_and(|b| !b.undo.is_empty());
    let item = |id: SharedString, name: &str, on: bool| {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(10.))
            .py(px(7.))
            .px(px(9.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(|s| s.bg(p.s3))
            .child(div().flex_1().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(if on { p.t1 } else { p.t2 }).child(name.to_string()))
            .when(on, |d| d.child(synk_ui::icons::icon("check", 12., p.ok)))
    };
    let mut m = menu_box(cx).child(div().px(px(9.)).pt(px(4.)).pb(px(2.)).text_size(px(10.)).text_color(p.t3).child("BỐ CỤC MẪU"));
    for (id, name, _tip) in PRESETS {
        let close = close.clone();
        m = m.child(item(SharedString::from(format!("bm-{id}")), name, cur == id).on_click(move |_, _, cx| {
            use_preset(id, cx);
            close(cx);
        }));
    }
    if !PRESETS.iter().any(|x| x.0 == cur) {
        m = m.child(item("bm-custom".into(), "Tuỳ chỉnh", true));
    }
    let close2 = close.clone();
    m.child(div().h(px(1.)).my(px(4.)).bg(p.line))
        .child(
            div()
                .id("bm-undo")
                .flex()
                .items_center()
                .py(px(7.))
                .px(px(9.))
                .rounded(px(8.))
                .when(can_undo, |d| d.cursor_pointer().hover(|s| s.bg(p.s3)).on_click(move |_, _, cx| {
                    undo_bento(cx);
                    close2(cx);
                }))
                .when(!can_undo, |d| d.opacity(0.45))
                .child(div().flex_1().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(p.t2).child("Hoàn tác"))
                .child(div().text_size(px(10.5)).text_color(p.t3).child("Ctrl+Z")),
        )
        .child(div().max_w(px(220.)).px(px(9.)).py(px(4.)).text_size(px(10.)).text_color(p.t3).child("Kéo khe giữa 2 cột hoặc giữa 2 ô cùng hàng để đổi cỡ."))
}

/// Tab chưa chuyển sang bản Rust.
fn placeholder(cx: &App, what: &str) -> Div {
    let p = &synk_ui::theme::theme(cx).css;
    div().size_full().flex().items_center().justify_center().child(
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .px(px(28.))
            .py(px(22.))
            .rounded(px(18.))
            .bg(p.s2)
            .border_1()
            .border_color(p.line)
            .child(div().text_size(px(14.)).font_weight(FontWeight::BOLD).child(what.to_string()))
            .child(div().text_size(px(11.5)).text_color(p.t3).child("Chưa chuyển sang bản Rust — vẫn dùng ở S.ynk 0.9.x.")),
    )
}

/// `--chup-chinh <thư mục>` (dev): mở cửa sổ chính, chụp lần lượt Trang chủ, menu bố cục, mẫu "Theo dõi", menu chủ đề,
/// tab Thiết bị, Cài đặt → PNG, rồi thoát. Không ghi bố cục / chủ đề vào ui.json.
pub fn shot_test(cx: &mut App, dir: std::path::PathBuf) {
    let _ = std::fs::create_dir_all(&dir);
    open(cx);
    cx.spawn(async move |cx| {
        let wait = |ms: u64| cx.background_executor().timer(Duration::from_millis(ms));
        wait(9000).await; // đủ lâu để quét xong app giữ ổ
        let steps: [(&str, u64); 24] = [("1-trang-chu", 0), ("2-menu-bo-cuc", 600), ("3-mau-theo-doi", 600), ("4-he-sinh-thai", 600), ("5-thiet-bi", 5000), ("6-cai-dat", 800), ("7-don-dep", 4000), ("7b-dung-luong", 1200), ("7c-dung-luong-ban-do", 4000), ("7d-dung-luong-danh-sach", 700), ("7e-dung-luong-file-lon", 900), ("7f-dung-luong-bao-cao", 900), ("7g-dung-luong-tim", 1200), ("7h-dung-luong-xoa", 1500), ("8-chup", 1500), ("9-hien-phim", 1500), ("10-chuyen-pr", 1000), ("11-quan-ly-font", 2000), ("12-font-tim", 700), ("13-he-thong-phan-cung", 2500), ("14-he-thong-lich-su", 1500), ("15-he-thong-ket-noi", 1500), ("16-he-thong-tien-trinh", 1500), ("17-he-thong-khoi-dong", 3500)];
        let saved = cx.update(|cx| bento_now(cx));
        // SYNK_CHUP=caidat: chỉ phần Cài đặt; SYNK_CHUP=nha: chỉ Trang chủ (thử cỡ cửa sổ)
        let only = std::env::var("SYNK_CHUP").unwrap_or_default();
        let (only_set, only_home) = (only == "caidat", only == "nha");
        for (name, ms) in steps.into_iter().filter(|_| !only_set).take(if only_home { 3 } else { usize::MAX }) {
            cx.update(|cx| {
                let Some(h) = cx.try_global::<Chinh>().and_then(|g| g.win) else { return };
                let _ = h.update(cx, |t, _, cx| {
                    match name {
                        "2-menu-bo-cuc" => t.menu = Some(Menu::Layout),
                        "3-mau-theo-doi" => {
                            t.menu = None;
                            let b = bento_g(cx);
                            b.preset = "mon".into();
                            b.layout = Layout::preset("mon");
                        }
                        "4-he-sinh-thai" => t.menu = Some(Menu::Eco),
                        "5-thiet-bi" => {
                            t.menu = None;
                            t.pane = Pane::Dev;
                        }
                        "6-cai-dat" => t.set = true,
                        "7-don-dep" => {
                            t.set = false;
                            t.pane = Pane::Clean;
                        }
                        n if n.contains("dung-luong") => t.pane = Pane::Disk,
                        "8-chup" => t.pane = Pane::Cap,
                        "9-hien-phim" => t.pane = Pane::Keys,
                        "10-chuyen-pr" => t.pane = Pane::Pr,
                        "11-quan-ly-font" => t.pane = Pane::Fm,
                        // 1.0.25: lọc + mở rộng một họ (kiểm bố cục dòng chi tiết)
                        "12-font-tim" => {
                            t.pane = Pane::Fm;
                            crate::fontmay::dev_open(cx, "cambria", Some("Cambria"));
                        }
                        "13-he-thong-phan-cung" | "14-he-thong-lich-su" | "15-he-thong-ket-noi" | "16-he-thong-tien-trinh" | "17-he-thong-khoi-dong" => {
                            t.pane = Pane::Sys;
                            let tab = match name {
                                "14-he-thong-lich-su" => crate::hethong::Tab::Hist,
                                "15-he-thong-ket-noi" => crate::hethong::Tab::Conn,
                                "16-he-thong-tien-trinh" => crate::hethong::Tab::Proc,
                                "17-he-thong-khoi-dong" => crate::hethong::Tab::Boot,
                                _ => crate::hethong::Tab::Hw,
                            };
                            cx.global_mut::<crate::hethong::SysUi>().tab = tab;
                        }
                        _ => {}
                    }
                    cx.notify();
                });
                if name == "5-thiet-bi" {
                    crate::thietbi::ensure_read(cx);
                }
                if name == "7-don-dep" {
                    crate::dondep::ensure(cx);
                }
                if name.contains("dung-luong") {
                    crate::dungluong::dev(cx, name);
                }
                if name == "8-chup" {
                    crate::chup::ensure(cx); // không chụp thật (khỏi thêm ảnh vào thư viện của người dùng)
                }
            });
            wait(ms.max(400)).await;
            let out = dir.join(format!("{name}.png"));
            cx.update(|cx| {
                let Some(h) = cx.try_global::<Chinh>().and_then(|g| g.win) else { return };
                let _ = h.update(cx, |_, window, _| {
                    let r = synk_ui::shot::hwnd_of(window).inspect(|h| sys::unminimize(*h)).ok_or("khong co HWND".to_string()).and_then(|hw| synk_ui::shot::capture(hw, &out));
                    log(format!("chup chinh: {r:?} → {}", out.display()));
                });
            });
        }
        cx.update(crate::dungluong::closed);
        // từng mục Cài đặt, rồi hai màu Studio (không ghi vào cài đặt)
        let old = cx.update(|cx| synk_ui::theme::theme(cx).id);
        for (i, (name, tab, th)) in crate::caidat::shots().into_iter().filter(|_| !only_home).enumerate() {
            cx.update(|cx| {
                synk_ui::theme::set_theme(th.unwrap_or(old), cx);
                match tab {
                    Some(t) => crate::caidat::open(cx, t),
                    None => go_tab(cx, "home"),
                }
                cx.refresh_windows();
            });
            wait(900).await;
            let out = dir.join(format!("{}-{name}.png", 18 + i));
            cx.update(|cx| {
                let Some(h) = cx.try_global::<Chinh>().and_then(|g| g.win) else { return };
                let _ = h.update(cx, |_, window, _| {
                    let r = synk_ui::shot::hwnd_of(window).inspect(|h| sys::unminimize(*h)).ok_or("khong co HWND".to_string()).and_then(|hw| synk_ui::shot::capture(hw, &out));
                    log(format!("chup chinh: {r:?} → {}", out.display()));
                });
            });
        }
        cx.update(|cx| {
            let b = bento_g(cx);
            b.preset = saved.0;
            b.layout = saved.1;
            cx.quit();
        });
    })
    .detach();
}

#[cfg(test)]
mod test_initials {
    use super::initials;

    #[::core::prelude::v1::test]
    fn ten_co_dau_va_chu_han_khong_lam_sap() {
        assert_eq!(initials("Cốc Cốc"), "Cc");
        assert_eq!(initials("网易云音乐"), "网易");
        assert_eq!(initials("QQ音乐"), "Qq");
        assert_eq!(initials("Đĩa Nhạc"), "Đn");
        assert_eq!(initials("Adobe Photoshop"), "Ph");
        assert_eq!(initials("Adobe"), "Ad");
        assert_eq!(initials(""), "?");
    }
}
