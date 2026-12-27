//! Tab Thiết bị (09/12, viết lại bám app/src/lib/Devices.svelte): cột trái luôn hiện thiết bị đang cắm + hàng chip mục + 1 trang cuộn.
//! Mục nào đọc / ghi được thật thì nối thật (Razer DPI / tần số, âm lượng Windows, EQ và tiền khuếch đại TP35, Logitech chỉ đọc);
//! mục còn lại dựng đủ UI như web nhưng chỉ đổi trong bộ nhớ và gắn nhãn "Bản mẫu" (thietbi/mau.rs).
//!
//! Mọi thao tác với thiết bị chạy ở luồng nền (HID / Core Audio có thể chặn vài chục ms) rồi cập nhật Global `Tb`.

mod dac;
mod drive;
mod mau;
mod mx;
mod seiren;
mod ui;
mod viper;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::periph::{self, audio, razer, tp35, tp35_eq::EqBand, Kind};
use synk_ui::icons::lin;
use synk_ui::theme::{alpha, theme};
use synk_ui::widgets::controls::pin;

use crate::sys::log;
use ui::{bold, card, dh, hint, inner, lab, mono, t};

#[derive(Default)]
pub struct Tb {
    win: Option<WindowHandle<TbWin>>,
    busy: bool,
    /// Thao tác bấm trong lúc đang bận → xếp hàng, chạy lần lượt (không bỏ qua cú bấm nào).
    queue: std::collections::VecDeque<Box<dyn FnOnce(&mut App)>>,
    msg: String,
    mouse_pid: Option<u16>,
    /// chuột Logitech qua đầu thu: (pid đầu thu, kết quả)
    logi: Option<Result<periph::logitech::LogiInfo, String>>,
    mouse: Option<Result<razer::MouseInfo, String>>,
    dac: Option<Result<tp35::DacInfo, String>>,
    /// 1.0.29: đang cắm EPZ TP35 bản thường (2FC6:F092) — không có kênh Walkplay HID, chỉ âm lượng Windows
    tp35_plain: bool,
    /// (tên thiết bị, các loa / mic của nó)
    audio: Vec<(String, Vec<audio::Endpoint>)>,
    /// thiết bị đang chọn ở cột trái ("mx" · "viper" · "seiren" · "tp35"; rỗng = cái đầu tiên)
    pub sel: String,
    preamp_initialized: bool,
    /// 1.0.28: đã lấy bộ lọc / gain mic / ENC đọc thật làm giá trị ban đầu
    dac_seeded: bool,
    /// trạng thái "bản mẫu" + giao diện (mau.rs)
    mau: mau::Mau,
    /// đã áp giá trị đọc thật của MX vào bản mẫu chưa
    mx_seeded: bool,
    /// 1.0.7: menu chọn mẫu EQ trên thẻ TP35 ở Trang chủ đang mở
    eq_menu: bool,
    /// 1.0.27: thiết bị Bluetooth đang kết nối + pin (từ bluetooth::sample)
    bt: Vec<synk_core::bluetooth::BtDevice>,
    /// 1.0.27: địa chỉ thiết bị Bluetooth đang xem (None = xem thiết bị USB)
    bt_sel: Option<String>,
    /// 1.0.32: ổ lưu trữ ngoài đang cắm (đọc lại khi có sự kiện cắm/rút)
    drives: Vec<synk_core::drives::Drive>,
    /// ổ lưu trữ đang xem (None = xem thiết bị USB / Bluetooth)
    drv_sel: Option<char>,
    /// chữ cái các ổ ngoài ở nhịp trước (None = chưa đọc lần nào)
    plugged: Option<Vec<char>>,
    /// đang gom thông báo cắm/rút dồn dập rồi mới đọc lại
    dev_debounce: bool,
    /// đã đọc thiết bị lần đầu (để không báo "đã nhận" cho danh sách sẵn có lúc mở app)
    loaded: bool,
    /// đang đọc ngầm pin / sạc (không đổi giao diện, chỉ giữ chỗ để lệnh ghi xếp hàng)
    polling: bool,
    /// còn nợ một lần đọc lại (cắm / rút đúng lúc đang bận)
    reread_pending: bool,
    /// thiết bị đang cắm theo lần quét USB, không phụ thuộc đọc được hay không
    has_dac: bool,
    has_seiren: bool,
    logi_pid: Option<u16>,
}
impl Global for Tb {}

/// Tạo sẵn trạng thái rỗng lúc khởi động — khay / Trang chủ đọc `Tb` trước khi tab Thiết bị từng mở (từng sập vì panic "no state of type Tb").
pub fn on_bluetooth(cx: &mut App, devs: Vec<synk_core::bluetooth::BtDevice>) {
    if cx.try_global::<Tb>().is_none() {
        return;
    }
    let tb = cx.global_mut::<Tb>();
    let old: Vec<(String, String)> = tb.bt.iter().map(|d| (d.addr.clone(), d.name.clone())).collect();
    tb.bt = devs;
    if tb.loaded {
        reconcile_sel(tb);
        if let Some(m) = bt_change_msg(&old, &tb.bt) {
            tb.msg = m;
        }
    }
    redraw(cx);
}

/// Sổ lưu trữ từ `metrics` (0,5 s/lần): cập nhật ngay danh sách ổ khi cắm/rút, kể cả khi
/// thông báo thiết bị của Windows đến chậm hoặc không có.
pub fn on_drives(cx: &mut App, drives: &[synk_core::drives::Drive]) {
    if cx.try_global::<Tb>().is_none() {
        return;
    }
    let changed = {
        let tb = cx.global_mut::<Tb>();
        let before = drive_sig(&tb.drives);
        // ổ cắm thêm từ sau lần đọc đầu (kể cả khi tab Thiết bị chưa từng mở)
        let now = synk_core::drives::storage(drives);
        if let Some(old) = tb.plugged.replace(now.iter().map(|d| d.letter).collect()) {
            now.iter().filter(|d| !old.contains(&d.letter)).for_each(drive::plugged);
        }
        let msg = set_drives(tb, drives.to_vec());
        let changed = drive_sig(&tb.drives) != before || msg.is_some();
        if let Some(m) = msg {
            tb.msg = m;
        }
        changed
    };
    if changed {
        redraw(cx);
    }
}

/// Windows báo thiết bị/ổ vừa cắm hoặc rút (từ `devwatch`, tương đương WM_DEVICECHANGE):
/// gom các thông báo dồn dập trong ~250 ms rồi đọc lại toàn bộ danh sách.
pub fn on_device_change(cx: &mut App) {
    if cx.try_global::<Tb>().is_none() {
        return;
    }
    {
        let tb = cx.global_mut::<Tb>();
        if tb.dev_debounce {
            return;
        }
        tb.dev_debounce = true;
    }
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(250)).await;
        cx.update(|cx| {
            if cx.try_global::<Tb>().is_some() {
                cx.global_mut::<Tb>().dev_debounce = false;
                refresh(cx);
            }
        });
        // thiết bị khởi động chậm (HID / âm thanh chưa sẵn) → đọc lại lặng lẽ thêm một lần
        cx.background_executor().timer(std::time::Duration::from_secs(2)).await;
        cx.update(reread_quiet);
    })
    .detach();
}

fn bt_change_msg(old: &[(String, String)], new: &[synk_core::bluetooth::BtDevice]) -> Option<String> {
    let new_v: Vec<(String, String)> = new.iter().map(|d| (d.addr.clone(), d.name.clone())).collect();
    if let Some((_, name)) = new_v.iter().find(|(a, _)| !old.iter().any(|(oa, _)| oa == a)) {
        return Some(format!("Đã kết nối Bluetooth: {name}"));
    }
    old.iter().find(|(a, _)| !new_v.iter().any(|(na, _)| na == a)).map(|(_, name)| format!("Đã ngắt Bluetooth: {name}"))
}

fn drive_name(d: &synk_core::drives::Drive) -> String {
    let label = d.label.trim();
    if !label.is_empty() {
        return label.to_string();
    }
    let product = d.product.trim();
    if !product.is_empty() {
        return product.to_string();
    }
    "Ổ USB".into()
}

fn drive_sig(list: &[synk_core::drives::Drive]) -> Vec<(char, String, u64, Option<u32>)> {
    synk_core::drives::storage(list).into_iter().map(|d| (d.letter, drive_name(&d), d.total, d.policy)).collect()
}

fn gb_text(b: u64) -> String {
    let gb = b as f64 / (1024. * 1024. * 1024.);
    if b >= 1_000_000_000 {
        if gb >= 100. {
            format!("{gb:.0} GB")
        } else {
            format!("{gb:.1} GB").replace('.', ",")
        }
    } else if b >= 1_000_000 {
        format!("{:.0} MB", b as f64 / (1024. * 1024.))
    } else {
        format!("{} KB", b / 1024)
    }
}

/// Đổi danh sách ổ lưu trữ; trả thông báo cắm/rút nếu danh sách chữ cái ổ đổi.
fn set_drives(tb: &mut Tb, drives: Vec<synk_core::drives::Drive>) -> Option<String> {
    let old = synk_core::drives::storage(&tb.drives);
    let new = synk_core::drives::storage(&drives);
    let old_l: Vec<char> = old.iter().map(|d| d.letter).collect();
    let new_l: Vec<char> = new.iter().map(|d| d.letter).collect();
    tb.drives = drives;
    if old_l == new_l {
        return None;
    }
    if !tb.loaded {
        return None;
    }
    reconcile_sel(tb);
    if let Some(d) = new.iter().find(|d| !old_l.contains(&d.letter)) {
        Some(format!("Đã nhận ổ {}: {} · đã kết nối", d.letter, drive_name(d)))
    } else {
        old_l.iter().find(|l| !new_l.contains(l)).map(|l| format!("Đã rút ổ {l}:"))
    }
}

fn device_change_msg(old_rows: &[(String, String)], new_rows: &[(String, String)], old_bt: &[(String, String)], new_bt: &[synk_core::bluetooth::BtDevice]) -> Option<String> {
    if let Some((_, name)) = new_rows.iter().find(|(id, _)| !old_rows.iter().any(|(oid, _)| oid == id)) {
        return Some(format!("Đã kết nối thiết bị: {name}"));
    }
    if let Some((_, name)) = old_rows.iter().find(|(id, _)| !new_rows.iter().any(|(nid, _)| nid == id)) {
        return Some(format!("Đã ngắt thiết bị: {name}"));
    }
    bt_change_msg(old_bt, new_bt)
}

/// Giữ lựa chọn hợp lệ sau khi danh sách đổi: thiết bị đang xem còn cắm thì giữ nguyên;
/// mất thì bỏ chọn rồi rơi về thiết bị còn cắm đầu tiên (USB → Bluetooth → ổ lưu trữ).
fn reconcile_sel(tb: &mut Tb) {
    let usb_ids: Vec<&'static str> = rows(tb).into_iter().map(|r| r.id).collect();
    let storage = synk_core::drives::storage(&tb.drives);
    if let Some(a) = &tb.bt_sel {
        if !tb.bt.iter().any(|d| &d.addr == a) {
            tb.bt_sel = None;
        }
    }
    if let Some(l) = tb.drv_sel {
        if !storage.iter().any(|d| d.letter == l) {
            tb.drv_sel = None;
        }
    }
    if !tb.sel.is_empty() && !usb_ids.contains(&tb.sel.as_str()) {
        tb.sel.clear();
    }
    if tb.bt_sel.is_some() {
        tb.sel.clear();
        tb.drv_sel = None;
    } else if tb.drv_sel.is_some() {
        tb.sel.clear();
    }
    if tb.bt_sel.is_none() && tb.drv_sel.is_none() && tb.sel.is_empty() {
        if let Some(r) = rows(tb).first() {
            tb.sel = r.id.to_string();
        } else if let Some(d) = tb.bt.first() {
            tb.bt_sel = Some(d.addr.clone());
        } else if let Some(d) = storage.first() {
            tb.drv_sel = Some(d.letter);
        }
    }
}

pub fn init(cx: &mut App) {
    spawn_poll(cx);
    let tb = cx.default_global::<Tb>();
    // cờ dev cho `--chup-chinh`: SYNK_TB=tp35:1 → mở sẵn thiết bị tp35, cuộn tới mục thứ 2
    if let Ok(v) = std::env::var("SYNK_TB") {
        let (d, s) = v.split_once(':').unwrap_or((v.as_str(), "0"));
        // ổ viết cả chữ ổ: SYNK_TB=t7s:G
        if s.parse::<usize>().is_ok() {
            tb.sel = d.to_string();
        } else {
            tb.drv_sel = s.chars().next();
        }
        tb.mau.ui.sec = s.parse().unwrap_or(0);
        tb.mau.ui.scroll.scroll_to_item(tb.mau.ui.sec);
    }
    // cờ dev: SYNK_TB_Y=200 → cuộn sẵn xuống 200 px (kiểm phần vẽ bị cắt theo khung cuộn)
    if let Some(y) = std::env::var("SYNK_TB_Y").ok().and_then(|v| v.parse::<f32>().ok()) {
        tb.mau.ui.scroll.set_offset(point(px(0.), px(-y)));
    }
    if std::env::var_os("SYNK_GIA_MX").is_some() {
        tb.logi = Some(Ok(periph::logitech::LogiInfo { name: "MX Master 3S".into(), battery: Some(80), hosts: Some((3, 1)), shift: Some((2, 12)), idx: 1, ..Default::default() }));
    }
}

pub fn open(cx: &mut App) {
    if let Some(w) = cx.default_global::<Tb>().win {
        if w.update(cx, |_, window, _| window.activate_window()).is_ok() {
            return;
        }
    }
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(720.)), cx)),
        titlebar: Some(TitlebarOptions { title: Some("S.ynk — Thiết bị (bản thử)".into()), ..Default::default() }),
        focus: true,
        show: true,
        ..Default::default()
    };
    let task = cx.open_window(opts, |_, cx| cx.new(|_| TbWin));
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| match r {
            Ok(w) => {
                cx.global_mut::<Tb>().win = Some(w);
                refresh(cx);
            }
            Err(e) => log(format!("thiet bi: mo cua so loi: {e}")),
        });
    })
    .detach();
}

fn redraw(cx: &mut App) {
    if let Some(w) = cx.global::<Tb>().win {
        if w.update(cx, |_, _, cx| cx.notify()).is_err() {
            cx.global_mut::<Tb>().win = None; // người dùng đã đóng
        }
    }
    crate::chinh::redraw(cx); // tab Thiết bị trong cửa sổ chính
    if cx.global::<Tb>().loaded {
        let state = present(cx.global::<Tb>());
        crate::thebao::observe(cx, state);
    }
}

/// Những gì đang cắm, cho thẻ báo ở góc màn hình.
fn present(tb: &Tb) -> crate::thebao::State {
    use crate::thebao::{Item, State};
    let item = |key: String, icon: &'static str, name: String, hello: String| Item { key, icon, name, hello };
    let mut state = State::default();
    let plugged = |id: &str, icon, name: &str| item(id.to_string(), icon, name.to_string(), "Đã kết nối".into());
    if tb.logi_pid.is_some() || matches!(tb.logi, Some(Ok(_))) {
        let name = match &tb.logi {
            Some(Ok(l)) => l.name.trim_start_matches("Wireless Mouse ").trim_start_matches("Logitech ").to_string(),
            _ => "Chuột Logitech".into(),
        };
        state.items.push(plugged("mx", "mouse", &name));
    }
    if tb.mouse_pid.is_some() {
        state.items.push(plugged("viper", "mouse", "Viper V3 Pro"));
    }
    if tb.has_seiren {
        state.items.push(plugged("seiren", "mic", "Seiren V3 Chroma"));
    }
    if tb.has_dac || tb.tp35_plain {
        state.items.push(plugged("tp35", "dac", if tb.has_dac { "TP35 Pro" } else { "TP35" }));
    }
    for d in tb.bt.iter().filter(|d| d.connected) {
        state.items.push(item(format!("bt:{}", d.addr), "pulse", d.name.clone(), "Đã kết nối Bluetooth".into()));
    }
    for d in synk_core::drives::storage(&tb.drives) {
        let hello = format!("Đã nhận ổ · còn trống {}", gb_text(d.free));
        state.items.push(item(format!("drv:{}", d.letter), "stack", format!("{} ({}:)", drive_name(&d), d.letter), hello));
    }
    if let Some(Ok(m)) = &tb.mouse {
        state.power.push(("viper".into(), m.battery, m.charging));
    }
    if let Some(Ok(l)) = &tb.logi {
        state.power.push(("mx".into(), l.battery, l.battery.map(|_| l.charging)));
    }
    state
}

/// Mở tab Thiết bị lần đầu → đọc thiết bị (các lần sau giữ kết quả cũ, bấm Đọc lại để đọc mới).
pub fn ensure_read(cx: &mut App) {
    let tb = cx.default_global::<Tb>();
    if !tb.busy && tb.msg.is_empty() && tb.mouse.is_none() && tb.audio.is_empty() {
        refresh(cx);
    }
}

/// Chạy `job` ở luồng nền; xong thì `done` cập nhật trạng thái + đọc lại toàn bộ. Đang bận thì xếp hàng.
fn run<T: Send + 'static>(
    cx: &mut App,
    what: &str,
    job: impl FnOnce() -> T + Send + 'static,
    done: impl FnOnce(T, &mut Tb) + 'static,
) {
    let tb = cx.global_mut::<Tb>();
    if tb.busy || tb.polling {
        let what = what.to_string();
        let label = what.clone();
        tb.queue.push_back(Box::new(move |cx| run(cx, &what, job, done)));
        let n = tb.queue.len();
        tb.msg = format!("{} (còn {n} việc chờ)", Some(tb.msg.split(" (còn").next().unwrap_or_default()).filter(|m| !m.is_empty()).unwrap_or(&label));
        redraw(cx);
        return;
    }
    tb.busy = true;
    tb.msg = format!("{what}…");
    redraw(cx);
    let task = cx.background_spawn(async move { job() });
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| {
            let tb = cx.global_mut::<Tb>();
            tb.busy = false;
            done(r, tb);
            let next = tb.queue.pop_front();
            redraw(cx);
            match next {
                Some(next) => next(cx),
                None => catch_up(cx),
            }
        });
    })
    .detach();
}

struct Snapshot {
    logi: Option<Result<periph::logitech::LogiInfo, String>>,
    mouse_pid: Option<u16>,
    mouse: Option<Result<razer::MouseInfo, String>>,
    dac: Option<Result<tp35::DacInfo, String>>,
    tp35_plain: bool,
    has_dac: bool,
    has_seiren: bool,
    logi_pid: Option<u16>,
    audio: Vec<(String, Vec<audio::Endpoint>)>,
    bt: Vec<synk_core::bluetooth::BtDevice>,
    drives: Vec<synk_core::drives::Drive>,
}

fn read_all() -> Snapshot {
    let devs = periph::scan();
    // cắm cáp thì có cả 00C0 (cáp) lẫn 00C1 (đầu thu): đọc qua cáp
    let mouse_pid = devs.iter().filter(|d| d.kind == Kind::RazerViperV3Pro).map(|d| d.pid).min();
    let has_dac = devs.iter().any(|d| d.kind == Kind::Tp35Pro);
    let tp35_plain = !has_dac && devs.iter().any(|d| d.kind == Kind::Tp35);
    let logi_pid = devs.iter().find(|d| d.kind == Kind::LogitechReceiver).map(|d| d.pid);
    Snapshot {
        logi: logi_pid.map(periph::logitech::read_info),
        mouse_pid,
        mouse: mouse_pid.map(razer::read_info),
        dac: has_dac.then(tp35::read_info),
        tp35_plain,
        has_dac,
        has_seiren: devs.iter().any(|d| d.kind == Kind::RazerSeirenV3Chroma),
        logi_pid,
        audio: devs.iter().filter(|d| !d.audio.is_empty()).map(|d| (d.name.clone(), d.audio.clone())).collect(),
        bt: synk_core::bluetooth::sample(),
        drives: synk_core::drives::list(),
    }
}

fn apply(s: Snapshot, tb: &mut Tb) -> Option<String> {
    let old_rows: Vec<(String, String)> = rows(tb).into_iter().map(|r| (r.id.to_string(), r.name)).collect();
    let old_bt: Vec<(String, String)> = tb.bt.iter().map(|d| (d.addr.clone(), d.name.clone())).collect();
    let was_loaded = tb.loaded;
    let logi_missed = s.logi_pid.is_some() && matches!(s.logi, Some(Err(_))) && matches!(tb.logi, Some(Ok(_)));
    if !logi_missed {
        tb.logi = s.logi;
    }
    tb.logi_pid = s.logi_pid;
    tb.has_dac = s.has_dac;
    tb.has_seiren = s.has_seiren;
    tb.bt = s.bt;
    // cờ dev: SYNK_GIA_MX=1 → giả chuột MX (chụp trang MX trên máy không cắm chuột)
    if tb.logi.is_none() && std::env::var_os("SYNK_GIA_MX").is_some() {
        tb.logi = Some(Ok(periph::logitech::LogiInfo { name: "MX Master 3S".into(), battery: Some(80), hosts: Some((3, 1)), shift: Some((2, 12)), idx: 1, ..Default::default() }));
    }
    tb.mouse_pid = s.mouse_pid;
    let mouse_missed = s.mouse_pid.is_some() && matches!(s.mouse, Some(Err(_))) && matches!(tb.mouse, Some(Ok(_)));
    if !mouse_missed {
        tb.mouse = s.mouse;
    }
    if !tb.preamp_initialized {
        if let Some(Ok(info)) = &s.dac {
            if let Some(db) = info.preamp_db {
                tb.mau.dac.preamp = db.clamp(-12., 0.);
                tb.preamp_initialized = true;
            }
        }
    }
    if !tb.dac_seeded {
        if let Some(Ok(info)) = &s.dac {
            if let Some(f) = info.filter_id {
                if (1..=5).contains(&f) {
                    tb.mau.dac.filter = (f - 1) as usize;
                }
            }
            if let Some(db) = info.mic_gain_db {
                tb.mau.dac.mic_offset = db.round().clamp(-10., 10.) as i32;
            }
            if let Some(e) = info.denoise {
                tb.mau.dac.enc = e;
            }
            tb.dac_seeded = true;
        }
    }
    tb.dac = s.dac;
    tb.tp35_plain = s.tp35_plain;
    tb.audio = s.audio;
    // lịch sử pin chuột Razer (để tính hao pin)
    if let Some(Ok(m)) = &tb.mouse {
        if let Some(b) = m.battery {
            let h = &mut tb.mau.ui.bat_hist;
            if m.charging == Some(true) {
                h.clear();
            } else {
                h.push((std::time::Instant::now(), b));
                if h.len() > 200 {
                    h.remove(0);
                }
            }
        }
    }
    sync_mouse_stages(tb);
    // MX: lấy SmartShift đọc thật làm giá trị ban đầu của bản mẫu (một lần)
    if !tb.mx_seeded {
        if let Some(Ok(l)) = &tb.logi {
            if let Some((mode, auto)) = l.shift {
                let _ = mode;
                tb.mau.mx.smart_shift = (1..=254).contains(&auto);
                if (1..=50).contains(&auto) {
                    tb.mau.mx.shift_at = auto as i32;
                }
            }
            tb.mx_seeded = true;
        }
    }
    let mut msg = set_drives(tb, s.drives);
    if msg.is_none() && was_loaded {
        msg = device_change_msg(&old_rows, &rows(tb).into_iter().map(|r| (r.id.to_string(), r.name)).collect::<Vec<_>>(), &old_bt, &tb.bt);
    }
    tb.loaded = true;
    reconcile_sel(tb);
    msg
}

pub fn refresh(cx: &mut App) {
    run(cx, "Đang đọc thiết bị", read_all, |s, tb| {
        let msg = apply(s, tb);
        tb.msg = msg.unwrap_or_else(|| "Đã đọc lại".into());
    });
}

/// Chạy `job` ngầm: không đổi dòng trạng thái, không làm mờ nút. Lệnh đến trong lúc này xếp hàng như `run`.
fn run_quiet<T: Send + 'static>(cx: &mut App, job: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T, &mut Tb) + 'static) {
    let tb = cx.global_mut::<Tb>();
    if tb.busy || tb.polling {
        return;
    }
    tb.polling = true;
    let task = cx.background_spawn(async move { job() });
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| {
            let tb = cx.global_mut::<Tb>();
            tb.polling = false;
            done(r, tb);
            let next = tb.queue.pop_front();
            redraw(cx);
            match next {
                Some(next) => next(cx),
                None => catch_up(cx),
            }
        });
    })
    .detach();
}

/// Trả nốt lần đọc lại bị hoãn vì đang bận.
fn catch_up(cx: &mut App) {
    if std::mem::take(&mut cx.global_mut::<Tb>().reread_pending) {
        reread_quiet(cx);
    }
}

/// Đọc lại toàn bộ sau khi cắm / rút; chỉ đổi thông báo khi thật sự có thay đổi.
fn reread_quiet(cx: &mut App) {
    if cx.try_global::<Tb>().is_none() {
        return;
    }
    let tb = cx.global_mut::<Tb>();
    if tb.busy || tb.polling {
        tb.reread_pending = true;
        return;
    }
    run_quiet(cx, read_all, |s, tb| {
        if let Some(m) = apply(s, tb) {
            tb.msg = m;
        }
    });
}

/// Số giây giữa hai lần đọc pin / sạc: nhanh khi đang có người xem, thưa khi chỉ còn khay.
fn poll_secs(watching: bool) -> u64 {
    if watching {
        3
    } else {
        10
    }
}

fn spawn_poll(cx: &mut App) {
    cx.spawn(async move |cx| {
        let mut idle = 0u64;
        let mut secs = 0u64;
        loop {
            cx.background_executor().timer(std::time::Duration::from_secs(1)).await;
            idle += 1;
            secs += 1;
            if secs % 30 == 0 {
                cx.update(wake_logi);
            }
            cx.update(|cx| {
                if cx.try_global::<Tb>().is_some_and(|tb| !tb.loaded && !tb.busy && !tb.polling) {
                    reread_quiet(cx); // lần đọc đầu: làm mốc cho thẻ báo cắm / rút
                }
                let Some(tb) = cx.try_global::<Tb>() else { return };
                let watching = tb.win.is_some() || crate::chinh::is_open(cx) || crate::khay::is_open(cx);
                if idle >= poll_secs(watching) && !tb.busy && !tb.polling {
                    idle = 0;
                    poll_power(cx);
                }
            });
        }
    })
    .detach();
}

/// Chuột Logitech còn ngủ lúc mở app: thử đọc đủ cho tới lần thành công đầu (dò 6 vị trí nên làm thưa).
fn wake_logi(cx: &mut App) {
    let Some(tb) = cx.try_global::<Tb>() else { return };
    if !tb.loaded || matches!(tb.logi, Some(Ok(_))) {
        return;
    }
    let Some(pid) = tb.logi_pid else { return };
    run_quiet(cx, move || periph::logitech::read_info(pid), |r, tb| {
        if r.is_ok() {
            tb.logi = Some(r);
        }
    });
}

/// Đọc riêng pin / trạng thái sạc của chuột (nhẹ hơn nhiều so với quét cả máy).
/// Chuột ngủ hoặc không trả lời thì giữ số cũ.
fn poll_power(cx: &mut App) {
    let (mouse_pid, mouse_known, logi) = {
        let tb = cx.global::<Tb>();
        if !tb.loaded {
            return;
        }
        let logi = match &tb.logi {
            Some(Ok(l)) => tb.logi_pid.map(|pid| (pid, l.idx)),
            _ => None,
        };
        (tb.mouse_pid, matches!(tb.mouse, Some(Ok(_))), logi)
    };
    if mouse_pid.is_none() && logi.is_none() {
        return;
    }
    run_quiet(
        cx,
        move || {
            // chưa đọc được lần nào thì đọc đủ, có rồi thì chỉ hỏi pin
            let full = mouse_pid.filter(|_| !mouse_known).map(razer::read_info).and_then(Result::ok);
            let mouse = mouse_pid.filter(|_| mouse_known).and_then(|pid| razer::Mouse::open(pid).ok()).map(|m| (m.battery(), m.charging()));
            (full, mouse, logi.and_then(|(pid, idx)| periph::logitech::read_battery(pid, idx)))
        },
        |(full, mouse, logi_battery), tb| {
            if let Some(info) = full {
                tb.mouse = Some(Ok(info));
                sync_mouse_stages(tb);
            }
            if let (Some((battery, charging)), Some(Ok(info))) = (mouse, tb.mouse.as_mut()) {
                if battery.is_some() {
                    info.battery = battery;
                }
                if charging.is_some() {
                    info.charging = charging;
                }
                if let Some(b) = info.battery {
                    let h = &mut tb.mau.ui.bat_hist;
                    if info.charging == Some(true) {
                        h.clear();
                    } else if h.last().is_none_or(|(at, _)| at.elapsed().as_secs() >= 60) {
                        // giữ lịch sử thưa để ước tính hao pin không bị ngắn lại vì đọc dày
                        h.push((std::time::Instant::now(), b));
                        if h.len() > 200 {
                            h.remove(0);
                        }
                    }
                }
            }
            if let (Some((battery, charging)), Some(Ok(l))) = (logi_battery, tb.logi.as_mut()) {
                l.battery = Some(battery);
                l.charging = charging;
            }
        },
    );
}

/// Ghi 1 thứ vào chuột rồi đọc lại tất cả.
fn sync_mouse_stages(tb: &mut Tb) {
    if let Some(Ok(m)) = &tb.mouse {
        if !m.dpi_stages.is_empty() {
            tb.mau.mouse.stages = m.dpi_stages.iter().map(|s| s.0).collect();
            if m.dpi_stage_ids.len() == m.dpi_stages.len() {
                tb.mau.mouse.stage_ids = m.dpi_stage_ids.clone();
            }
            if let Some(on) = m.dpi_stage {
                tb.mau.mouse.stage_on = (on as usize).clamp(1, tb.mau.mouse.stages.len());
            }
            tb.mau.mouse.seeded = true;
        }
    }
}

fn mouse_write(cx: &mut App, what: String, f: impl FnOnce(&razer::Mouse) -> Result<(), razer::WriteError> + Send + 'static) {
    let Some(pid) = cx.global::<Tb>().mouse_pid else { return };
    let w2 = what.clone();
    run(
        cx,
        &what,
        move || {
            // chỉ đọc lại chuột qua kênh vừa dùng (nhanh hơn quét cả máy ~3 lần)
            match razer::Mouse::open(pid) {
                Ok(m) => {
                    let r = f(&m).map_err(|e| e.to_string());
                    (r, Some(Ok(razer::info(&m))))
                }
                Err(e) => (Err(e.clone()), Some(Err(e))),
            }
        },
        move |(r, mouse), tb| {
            tb.mouse = mouse;
            sync_mouse_stages(tb);
            tb.msg = match r {
                Ok(()) => format!("✓ {w2}"),
                Err(e) => format!("✗ {w2}: {e}"),
            };
            log(format!("thiet bi: {}", tb.msg));
        },
    );
}

fn audio_write(cx: &mut App, what: String, f: impl FnOnce() -> Result<(), String> + Send + 'static) {
    let w2 = what.clone();
    run(cx, &what, move || (f(), audio::list()), move |(r, list), tb| {
        // chỉ cập nhật mức âm lượng / tắt tiếng của các loa / mic đang hiện
        for (_, eps) in &mut tb.audio {
            for e in eps.iter_mut() {
                if let Some(n) = list.iter().find(|n| n.id == e.id) {
                    *e = n.clone();
                }
            }
        }
        tb.msg = match r {
            Ok(()) => format!("✓ {w2}"),
            Err(e) => format!("✗ {w2}: {e}"),
        };
    });
}

fn eq_write_bands(cx: &mut App, label: String, bands: Vec<EqBand>, id: u8) {
    run(cx, "Áp EQ", move || tp35::Dac::open()?.apply_bands(&bands, id), move |result, tb| {
        tb.msg = match result {
            Ok(()) => format!("✓ Đã áp EQ {label}"),
            Err(e) => format!("✗ EQ {label}: {e}"),
        };
    });
}

// Apply the displayed curve in this job so a failed earlier write cannot save stale RAM.
fn eq_save_flash(cx: &mut App, bands: Vec<EqBand>, id: u8) {
    run(cx, "Lưu EQ", move || {
        let dac = tp35::Dac::open()?;
        dac.apply_bands(&bands, id)?;
        dac.save_flash(0)
    }, |result, tb| {
        tb.msg = match result {
            Ok(()) => "✓ Đã lưu EQ vào bộ nhớ máy".into(),
            Err(e) => format!("✗ Lưu EQ: {e}"),
        };
    });
}

fn dac_run(cx: &mut App, what: &str, job: impl FnOnce(&tp35::Dac) -> Result<(), String> + Send + 'static) {
    let what = what.to_string();
    let w2 = what.clone();
    run(
        cx,
        &what,
        move || {
            let d = tp35::Dac::open()?;
            job(&d)
        },
        move |r, tb| {
            tb.msg = match r {
                Ok(()) => format!("✓ {w2}"),
                Err(e) => format!("✗ {w2}: {e}"),
            };
            log(format!("thiet bi: {}", tb.msg));
        },
    );
}

fn dac_set_filter(cx: &mut App, idx: usize, name: &str) {
    let id = (idx as u8 + 1).min(5);
    dac_run(cx, &format!("Bộ lọc DAC {name}"), move |d| d.set_filter(id));
}

fn dac_set_mic(cx: &mut App, db: f32) {
    dac_run(cx, &format!("Gain mic {db:+.0} dB"), move |d| d.set_mic_gain(db));
}

fn dac_set_denoise(cx: &mut App, on: bool) {
    dac_run(cx, if on { "Bật lọc ồn ENC" } else { "Tắt lọc ồn ENC" }, move |d| d.set_denoise(on));
}

fn dac_set_balance(cx: &mut App, bal: i32) {
    dac_run(cx, &format!("Cân bằng {}", if bal == 0 { "giữa".into() } else if bal < 0 { format!("trái {}", -bal) } else { format!("phải {bal}") }), move |d| d.set_balance(bal));
}

fn eq_set_preamp(cx: &mut App, db: f32) {
    cx.global_mut::<Tb>().preamp_initialized = true;
    run(cx, "Tiền khuếch đại", move || tp35::Dac::open()?.set_preamp(db), move |result, tb| {
        tb.msg = match result {
            Ok(()) => format!("✓ Đã gửi mức {db} dB"),
            Err(e) => format!("✗ Tiền khuếch đại: {e}"),
        };
    });
}

/// Đổi âm lượng tương đối, đọc mức hiện tại ngay lúc chạy (cho bấm nhanh xếp hàng cộng dồn đúng).
/// Mức mới sau một bước `delta`, bám bậc đúng bằng bước đó (bước 2 % không bị kéo về bội 5 %).
fn snap(cur: f32, delta: f32) -> f32 {
    let st = delta.abs().max(0.01);
    ((cur + delta) / st).round() * st
}
fn step_volume(id: &str, delta: f32) -> Result<(), String> {
    let cur = audio::list().into_iter().find(|e| e.id == id).map(|e| e.volume).ok_or("không thấy thiết bị âm thanh")?;
    let v = snap(cur, delta);
    audio::set_volume(id, v.clamp(0., 1.)).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ cho Trang chủ / khay (09/12)

/// mic Seiren (endpoint thu âm đầu tiên có "Seiren" trong tên)
fn seiren(tb: &Tb) -> Option<&audio::Endpoint> {
    tb.audio.iter().flat_map(|(_, e)| e.iter()).find(|e| e.capture && e.name.to_lowercase().contains("seiren"))
}

/// Thiết bị đang cắm → thẻ ở Trang chủ (ảnh, pin, điều khiển nhanh). Chưa đọc lần nào → tự đọc ở nền.
/// `read` = chưa đọc thì đọc ở nền (Trang chủ); khay để false cho mở nhanh (chỉ hiện cái đã đọc).
pub fn home_devs(cx: &mut App, read: bool) -> Vec<synk_ui::screens::home::DevCard> {
    use synk_ui::screens::home::{DevCard, DevQuick};
    if read {
        ensure_read(cx);
    }
    let tb = cx.global::<Tb>();
    let low_bat = |b: Option<u8>, ch: bool| b.is_some_and(|b| b <= 20 && !ch);
    let mut v = Vec::new();
    // thứ tự + chữ theo web (Main.svelte devStatus): MX · Viper · Seiren · TP35
    if let Some(Ok(l)) = &tb.logi {
        let ch = &tb.mau.mx.channels;
        let quick = match l.hosts {
            Some((n, now)) if n > 0 => DevQuick::Switch(
                (0..3usize)
                    .map(|k| {
                        let (nm, how) = ch[k];
                        let tip = if nm.is_empty() { format!("Kênh {} · trống", k + 1) } else { format!("Kênh {} · {nm} ({how})", k + 1) };
                        (k < n as usize, tip.into())
                    })
                    .collect(),
                (now as usize).checked_sub(1),
            ),
            _ => DevQuick::None,
        };
        v.push(DevCard {
            id: "mx".into(),
            name: l.name.trim_start_matches("Wireless Mouse ").to_string().into(),
            brand: "Logitech".into(),
            status: l.battery.map(|b| format!("{b}%")).or_else(|| l.dpi.map(|d| format!("{d} DPI"))).unwrap_or_else(|| "đã kết nối".into()).into(),
            battery: l.battery.map(|b| (b, l.charging)),
            led: None,
            low: low_bat(l.battery, l.charging),
            quick,
            gauge: None,
        });
    }
    if let Some(Ok(m)) = &tb.mouse {
        let ch = m.charging == Some(true);
        v.push(DevCard {
            id: "viper".into(),
            name: "Viper V3 Pro".into(),
            brand: "Razer".into(),
            status: m.battery.map(|b| format!("{b}%")).or_else(|| m.dpi.map(|d| format!("{} DPI", d.0))).unwrap_or_else(|| "đã kết nối".into()).into(),
            battery: m.battery.map(|b| (b, ch)),
            led: None,
            low: low_bat(m.battery, ch),
            quick: DevQuick::Dpi(m.dpi_stages.iter().map(|s| s.0).collect(), m.dpi_stage.map(|s| s.saturating_sub(1) as usize)),
            gauge: None,
        });
    }
    if let Some(e) = seiren(tb) {
        v.push(DevCard {
            id: "seiren".into(),
            name: "Seiren V3 Chroma".into(),
            brand: "Razer".into(),
            status: if e.muted { "mic đang tắt".into() } else { format!("mic · {}%", (e.volume * 100.).round()).into() },
            battery: None,
            led: None,
            low: e.muted,
            quick: DevQuick::Mute(e.muted),
            gauge: None,
        });
    }
    if let Some(Ok(_)) = &tb.dac {
        let d = &tb.mau.dac;
        let (_, hex, _, _) = mau::led_of(d.stream);
        let led = u32::from_str_radix(hex.trim_start_matches('#'), 16).ok().map(rgb);
        let khz = if d.stream.2.fract() == 0. { format!("{} kHz", d.stream.2 as u32) } else { format!("{:.1} kHz", d.stream.2).replace('.', ",") };
        let groups = mau::PRESET_GROUPS
            .iter()
            .enumerate()
            .map(|(gi, g)| {
                let items = mau::PRESETS.iter().filter(|p| p.g as usize == gi).map(|p| (SharedString::from(p.name), SharedString::from(p.why))).collect();
                (SharedString::from(*g), items)
            })
            .collect();
        v.push(DevCard {
            id: "tp35".into(),
            name: "TP35 Pro".into(),
            brand: "EPZ".into(),
            status: if d.stream.1 { "DSD".into() } else { khz.into() },
            battery: None,
            led,
            low: false,
            quick: DevQuick::Eq { cur: d.preset.clone().into(), groups, open: tb.eq_menu },
            gauge: None,
        });
    } else if tb.tp35_plain {
        v.push(DevCard {
            id: "tp35".into(),
            name: "TP35".into(),
            brand: "EPZ".into(),
            status: "chỉ âm lượng".into(),
            battery: None,
            led: None,
            low: false,
            quick: DevQuick::None,
            gauge: None,
        });
    }
    v.extend(drive::cards(crate::model::model(cx)));
    // 1.0.27: thiết bị Bluetooth đang kết nối — pin đọc từ PnP (thiết bị không báo pin vẫn hiện để xem giải thích)
    for d in tb.bt.iter().take(8) {
        let low = d.battery.is_some_and(|b| b <= 20);
        v.push(DevCard {
            id: format!("bt:{}", d.addr).into(),
            name: d.name.clone().into(),
            brand: "Bluetooth".into(),
            status: d.battery.map(|b| format!("{b}%")).unwrap_or_else(|| "không rõ pin".into()).into(),
            battery: d.battery.map(|b| (b, false)),
            led: None,
            low,
            quick: DevQuick::None,
            gauge: None,
        });
    }
    v
}

/// 1.0.7: điều khiển nhanh trên thẻ thiết bị (Trang chủ + khay). Trả về true nếu cần mở tab Thiết bị
/// (Easy-Switch MX: thiết bị chỉ cho đọc kênh, chưa có lệnh đổi kênh → đưa người dùng tới trang MX).
pub fn dev_act(cx: &mut App, a: synk_ui::screens::home::DevAct) -> bool {
    use synk_ui::screens::home::DevAct;
    match a {
        DevAct::Dpi(i) => use_stage(cx, i),
        DevAct::Mute(on) => mic_mute(cx, on),
        DevAct::EqMenu(o) => eq_menu(cx, o),
        DevAct::EqPick(n) => eq_pick(cx, &n),
        DevAct::Switch(k) => mx_switch(cx, k),
        DevAct::Drive(l, b) => drive::act(cx, l, b),
    }
    false
}

/// 1.0.8 — Easy-Switch MX: chuyển chuột sang kênh `k` (0-based) qua HID++ 0x1814 setCurrentHost.
/// Chuyển sang máy khác thì chuột rời máy này ngay (bấm lại nút Easy-Switch dưới chuột để quay về).
pub fn mx_switch(cx: &mut App, k: usize) {
    let Some(Ok(l)) = &cx.global::<Tb>().logi else { return };
    if l.hosts.is_some_and(|(_, now)| now as usize == k + 1) {
        return;
    }
    let dev = l.idx;
    run(
        cx,
        &format!("Chuyển MX sang kênh {}", k + 1),
        move || {
            periph::scan()
                .into_iter()
                .find(|d| d.kind == Kind::LogitechReceiver)
                .map(|d| d.pid)
                .ok_or_else(|| "không thấy đầu thu Logitech".to_string())
                .and_then(|p| periph::logitech::set_host(p, dev, k as u8))
        },
        move |r, tb| {
            tb.msg = match r {
                Ok(()) => {
                    if let Some(Ok(l)) = &mut tb.logi {
                        if let Some(h) = &mut l.hosts {
                            h.1 = k as u8 + 1;
                        }
                    }
                    format!("✓ Đã chuyển MX sang kênh {} — bấm nút Easy-Switch dưới chuột để quay lại", k + 1)
                }
                Err(e) => format!("✗ Easy-Switch: {e}"),
            };
            log(format!("thiet bi: {}", tb.msg));
        },
    );
}

/// 1.0.7: mở / đóng menu mẫu EQ trên thẻ TP35 (Trang chủ)
pub fn eq_menu(cx: &mut App, open: bool) {
    cx.default_global::<Tb>().eq_menu = open;
    cx.refresh_windows();
}

/// 1.0.7: chọn mẫu EQ theo tên từ thẻ TP35 → ghi thật như ở tab Thiết bị
pub fn eq_pick(cx: &mut App, name: &str) {
    cx.default_global::<Tb>().eq_menu = false;
    if let Some(i) = mau::PRESETS.iter().position(|p| p.name == name) {
        dac::use_preset(cx, i);
    }
    cx.refresh_windows();
}

/// chuyển sang mức DPI thứ `i` (0-based) lưu trong chuột
pub fn use_stage(cx: &mut App, i: usize) {
    let Some(Ok(m)) = &cx.global::<Tb>().mouse else { return };
    let Some(&(x, y)) = m.dpi_stages.get(i) else { return };
    mouse_write(cx, format!("Dùng DPI mức {} ({x})", i + 1), move |m| m.set_dpi(x, y));
}

/// tắt / bật tiếng mic Seiren
pub fn mic_mute(cx: &mut App, on: bool) {
    let Some(id) = seiren(cx.global::<Tb>()).map(|e| e.id.clone()) else { return };
    audio_write(cx, if on { "Tắt tiếng mic".into() } else { "Bật tiếng mic".into() }, move || audio::set_mute(&id, on).map_err(|e| e.to_string()));
}

// ------------------------------------------------------------------ tiện ích cho các trang con

/// Sửa trạng thái `Tb` rồi vẽ lại.
pub(self) fn upd(cx: &mut App, f: impl FnOnce(&mut Tb)) {
    f(cx.global_mut::<Tb>());
    redraw(cx);
}

fn live_get(cx: &App, key: &str) -> Option<f32> {
    cx.global::<Tb>().mau.ui.live.get(key).copied()
}

/// Thanh kéo của bản mẫu: kéo là đổi ngay trong bộ nhớ.
pub(self) fn demo_slider(
    cx: &App,
    id: &str,
    (min, max, step): (f32, f32, f32),
    val: f32,
    w: Option<f32>,
    text: impl Into<SharedString>,
    set: fn(&mut mau::Mau, f32),
) -> Div {
    let frac = (val - min) / (max - min).max(f32::EPSILON);
    // 1.0.15: độ sáng / tốc độ / mật độ đèn Seiren ghi thật xuống micro
    let light = matches!(id, "sr-br" | "sr-sp" | "sr-dn");
    ui::sl(
        cx,
        id,
        frac,
        w,
        text,
        move |f, _, cx| {
            let v = ((min + f * (max - min)) / step).round() * step;
            upd(cx, |tb| set(&mut tb.mau, v));
            if light {
                seiren::apply(cx);
            }
        },
        |_, _| {},
    )
}

/// mic Seiren (thu) và tai nghe Seiren (phát) trong Windows
fn seiren_head(tb: &Tb) -> Option<&audio::Endpoint> {
    tb.audio.iter().flat_map(|(_, e)| e.iter()).find(|e| !e.capture && e.name.to_lowercase().contains("seiren"))
}
fn tp35_ep(tb: &Tb) -> Option<&audio::Endpoint> {
    tb.audio.iter().flat_map(|(_, e)| e.iter()).find(|e| !e.capture && e.name.contains("TP35"))
}

/// Ghi âm lượng Windows của endpoint `id` (0…100).
fn set_vol_pct(cx: &mut App, id: String, pct: i32, what: String) {
    let v = (pct.clamp(0, 100) as f32) / 100.;
    audio_write(cx, what, move || audio::set_volume(&id, v).map_err(|e| e.to_string()));
}

/// Thiết bị đang mở có hình động (đèn Seiren, đèn nháy / đồng hồ mic TP35) → cửa sổ chính vẽ lại dày hơn.
pub fn wants_anim(cx: &App) -> bool {
    let Some(tb) = cx.try_global::<Tb>() else { return false };
    // đang xem Bluetooth / ổ lưu trữ thì không phải trang động của thiết bị USB
    if tb.bt_sel.as_ref().is_some_and(|a| tb.bt.iter().any(|d| &d.addr == a)) {
        return false;
    }
    if tb.drv_sel.is_some_and(|l| synk_core::drives::storage(&tb.drives).iter().any(|d| d.letter == l)) {
        return false;
    }
    let rows = rows(tb);
    let cur = rows.iter().find(|r| r.id == tb.sel).or(rows.first()).map(|r| r.id);
    matches!(cur, Some("seiren")) || (cur == Some("tp35") && tb.dac.is_some())
}

// ------------------------------------------------------------------ vẽ

/// 1 thiết bị trong cột trái
struct Row {
    id: &'static str,
    name: String,
    pct: Option<(u8, bool)>,
    text: String,
    low: bool,
}

fn rows(tb: &Tb) -> Vec<Row> {
    let mut v = Vec::new();
    if let Some(Ok(l)) = &tb.logi {
        let pct = l.battery.map(|b| (b, l.charging));
        v.push(Row {
            id: "mx",
            name: l.name.trim_start_matches("Wireless Mouse ").trim_start_matches("Logitech ").to_string(),
            low: pct.map(|p| p.0 <= 15).unwrap_or(false),
            text: pct.map(|p| format!("{}%", p.0)).unwrap_or_else(|| "Logitech".into()),
            pct,
        });
    }
    if let Some(Ok(m)) = &tb.mouse {
        let pct = m.battery.map(|b| (b, m.charging == Some(true)));
        v.push(Row {
            id: "viper",
            name: "Viper V3 Pro".into(),
            low: pct.map(|p| !p.1 && p.0 <= 35).unwrap_or(false),
            text: pct.map(|p| format!("{}%", p.0)).unwrap_or_else(|| "Razer".into()),
            pct,
        });
    }
    if let Some(e) = seiren(tb) {
        v.push(Row { id: "seiren", name: "Seiren V3 Chroma".into(), pct: None, text: if e.muted { "tắt tiếng".into() } else { "đang thu".into() }, low: e.muted });
    }
    if let Some(Ok(d)) = &tb.dac {
        v.push(Row { id: "tp35", name: "TP35 Pro".into(), pct: None, text: format!("firmware {}", d.firmware.clone().unwrap_or_else(|| "—".into())), low: false });
    } else if tb.tp35_plain {
        v.push(Row { id: "tp35", name: "TP35".into(), pct: None, text: "chỉ âm lượng".into(), low: false });
    }
    v
}

/// 1.0.11: cũng gọi từ thẻ thiết bị ở Trang chủ (trước đây bỏ qua id → luôn mở thiết bị đầu tiên)
pub fn pick_dev(cx: &mut App, id: &str) {
    let id = id.to_string();
    upd(cx, |tb| {
        if let Some(addr) = id.strip_prefix("bt:") {
            tb.bt_sel = Some(addr.to_string());
            tb.sel.clear();
            tb.drv_sel = None;
            reconcile_sel(tb);
            return;
        }
        tb.bt_sel = None;
        // ổ: "t7s:G"
        if let Some(l) = id.strip_prefix("t7s:").or(id.strip_prefix("t7:")).and_then(|x| x.chars().next()) {
            tb.drv_sel = Some(l);
            tb.sel.clear();
            reconcile_sel(tb);
            return;
        }
        tb.drv_sel = None;
        tb.sel = id;
        tb.mau.ui.sec = 0;
        tb.mau.ui.mx_open = None;
        tb.mau.ui.mx_adding = false;
        tb.mau.ui.scroll.set_offset(point(px(0.), px(0.)));
        reconcile_sel(tb);
    });
}

/// Nội dung tab Thiết bị của cửa sổ chính (Devices.svelte v5).
pub fn pane(cx: &App, window: &Window) -> Div {
    let p = &theme(cx).css;
    let tb = cx.global::<Tb>();
    let rows = rows(tb);
    let storage = synk_core::drives::storage(&tb.drives);
    let mut cur: Option<&'static str> = rows.iter().find(|r| r.id == tb.sel).map(|r| r.id);
    let mut bt_cur: Option<synk_core::bluetooth::BtDevice> = tb
        .bt_sel
        .as_ref()
        .and_then(|a| tb.bt.iter().find(|d| &d.addr == a))
        .cloned();
    let mut drv_cur: Option<synk_core::drives::Drive> = tb
        .drv_sel
        .and_then(|l| storage.iter().find(|d| d.letter == l).cloned());
    // trạng thái chưa kịp đối chiếu (lần vẽ đầu): vẫn chọn đúng một thiết bị đang cắm
    if cur.is_none() && bt_cur.is_none() && drv_cur.is_none() {
        cur = rows.first().map(|r| r.id);
        if cur.is_none() {
            bt_cur = tb.bt.first().cloned();
        }
        if cur.is_none() && bt_cur.is_none() {
            drv_cur = storage.first().cloned();
        }
    }

    // ===== cột thiết bị =====
    let err = tb.msg.starts_with('✗');
    let mut col = div()
        .w(px(196.))
        .flex_none()
        .h_full()
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(12.))
        .rounded(px(18.))
        .bg(p.s2)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(2.))
                .pb(px(4.))
                .child(bold(t("Thiết bị", 13., p.t1)))
                .child(div().flex_1())
                .child(
                    div()
                        .id("tb-rescan")
                        .size(px(26.))
                        .rounded(px(8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(p.s3))
                        .opacity(if tb.busy { 0.5 } else { 1. })
                        .child(lin("backup", 13., p.t2))
                        .on_click(|_, _, cx| refresh(cx)),
                ),
        );
    for (i, r) in rows.iter().enumerate() {
        let on = Some(r.id) == cur && bt_cur.is_none() && drv_cur.is_none();
        let id = r.id;
        col = col.child(
            div()
                .id(("tb-dev", i))
                .flex()
                .items_center()
                .gap(px(10.))
                .p(px(8.))
                .rounded(px(12.))
                .border_1()
                .border_color(if on { alpha(p.ok, 0.55) } else { gpui_kit::transparent_black().into() })
                .bg(if on { p.s1 } else { gpui_kit::transparent_black().into() })
                .cursor_pointer()
                .hover(|s| s.bg(p.s1))
                .child(
                    div().size(px(46.)).flex_none().rounded(px(10.)).bg(p.s3).flex().items_center().justify_center().children(
                        synk_ui::devimg::dev_card(id, false).map(|im| img(im).w(px(40.)).h(px(38.)).object_fit(ObjectFit::Contain)),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .min_w_0()
                        .child(bold(t(r.name.clone(), 11., p.t1)).overflow_hidden().whitespace_nowrap().text_ellipsis())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .when_some(r.pct, |d, (b, c)| d.child(pin(cx, b, c, 12.)))
                                .child(mono(r.text.clone(), 10., if r.low { p.warn } else { p.t3 })),
                        ),
                )
                .on_click(move |_, _, cx| pick_dev(cx, id)),
        );
    }
    if rows.is_empty() && tb.bt.is_empty() && storage.is_empty() {
        col = col.child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .px(px(4.))
                .py(px(10.))
                .child(bold(t(if tb.busy { "Đang quét…" } else { "Chưa thấy thiết bị hỗ trợ" }, 11., p.t2)))
                .when(!tb.busy, |d| d.child(t("Cắm dây / đầu thu, bật thiết bị rồi bấm ↻", 10., p.t3))),
        );
    }
    // 1.0.27: thiết bị Bluetooth đang kết nối + pin (đọc từ thuộc tính PnP của Windows)
    if !tb.bt.is_empty() {
        col = col.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .mt(px(6.))
                .px(px(4.))
                .pb(px(2.))
                .child(synk_ui::icons::icon("au-bt", 13., p.t3))
                .child(bold(t("Bluetooth", 10.5, p.t3))),
        );
        for (i, d) in tb.bt.iter().enumerate() {
            let on = bt_cur.as_ref().is_some_and(|x| x.addr == d.addr);
            let addr = d.addr.clone();
            let low = d.battery.is_some_and(|b| b <= 20);
            col = col.child(
                div()
                    .id(("tb-bt", i))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .p(px(7.))
                    .rounded(px(11.))
                    .border_1()
                    .border_color(if on { alpha(p.ok, 0.55) } else { gpui_kit::transparent_black().into() })
                    .bg(if on { p.s1 } else { gpui_kit::transparent_black().into() })
                    .cursor_pointer()
                    .hover(|s| s.bg(p.s1))
                    .child(
                        div()
                            .size(px(34.))
                            .flex_none()
                            .rounded(px(9.))
                            .bg(p.s3)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(synk_ui::icons::icon("au-bt", 16., p.t2)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(bold(t(d.name.clone(), 11., p.t1)).overflow_hidden().whitespace_nowrap().text_ellipsis())
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .when_some(d.battery, |x, b| x.child(pin(cx, b, false, 11.)))
                                    .child(mono(d.battery.map(|b| format!("{b}%")).unwrap_or_else(|| "không rõ pin".into()), 10., if low { p.warn } else { p.t3 })),
                            ),
                    )
                    .on_click(move |_, _, cx| {
                        let a = addr.clone();
                        upd(cx, |tb| {
                            tb.bt_sel = Some(a);
                            tb.sel.clear();
                            tb.drv_sel = None;
                        });
                    }),
            );
        }
    }
    // 1.0.32: ổ lưu trữ ngoài đang cắm (USB / thẻ nhớ) — tự cập nhật khi cắm/rút
    if !storage.is_empty() {
        col = col.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .mt(px(6.))
                .px(px(4.))
                .pb(px(2.))
                .child(synk_ui::icons::layered("drive", 13., 13., &[("c0", p.t3), ("c1", p.ok)]))
                .child(bold(t("Ổ lưu trữ", 10.5, p.t3))),
        );
        for (i, d) in storage.iter().enumerate() {
            let on = drv_cur.as_ref().is_some_and(|x| x.letter == d.letter);
            let letter = d.letter;
            let (used, tmp, full, hot) = drive::gauge(crate::model::model(cx), d);
            col = col.child(
                div()
                    .id(("tb-drv", i))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .p(px(7.))
                    .rounded(px(11.))
                    .border_1()
                    .border_color(if on { alpha(p.ok, 0.55) } else { gpui_kit::transparent_black().into() })
                    .bg(if on { p.s1 } else { gpui_kit::transparent_black().into() })
                    .cursor_pointer()
                    .hover(|s| s.bg(p.s1))
                    .child(
                        div()
                            .size(px(46.))
                            .flex_none()
                            .rounded(px(10.))
                            .bg(p.s3)
                            .flex()
                            .items_center()
                            .justify_center()
                            .map(|e| match drive::kind(&d.product, &d.label).and_then(|k| synk_ui::devimg::dev_card(k, false)) {
                                Some(im) => e.child(img(im).w(px(40.)).h(px(38.)).object_fit(ObjectFit::Contain)),
                                None => e.child(synk_ui::icons::layered("drive", 18., 18., &[("c0", p.t2), ("c1", p.ok)])),
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(bold(t(drive::name(d), 11., p.t1)).overflow_hidden().whitespace_nowrap().text_ellipsis())
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(mono(format!("{}:", d.letter), 10., p.t3))
                                    .child(synk_ui::widgets::controls::drive_gauge(window, cx, used, tmp, full, hot, 11., 10.)),
                            ),
                    )
                    .on_click(move |_, _, cx| {
                        upd(cx, |tb| {
                            tb.drv_sel = Some(letter);
                            tb.sel.clear();
                            tb.bt_sel = None;
                        });
                    }),
            );
        }
    }
    col = col.child(div().flex_1().min_h(px(10.)));
    if !tb.msg.is_empty() {
        col = col.child(
            div()
                .flex()
                .items_start()
                .gap(px(5.))
                .child(div().mt(px(4.)).size(px(6.)).flex_none().rounded(px(3.)).bg(if err { p.bad } else if tb.busy { p.warn } else { p.ok }))
                .child(div().flex_1().min_w_0().text_size(px(10.)).line_height(px(13.5)).text_color(if err { p.bad } else { p.t3 }).max_h(px(28.)).overflow_hidden().child(tb.msg.clone())),
        );
    }

    // ===== nội dung =====
    let main = if let Some(bt) = &bt_cur {
        bt_page(cx, bt)
    } else if let Some(d) = &drv_cur {
        drive::page(cx, d, window)
    } else {
        match cur {
            None => div().flex_1().min_w_0().flex().flex_col().items_center().gap(px(8.)).pt(px(70.)).child(lin("mouse", 26., p.t3)).child(bold(t(if tb.busy { "Đang quét thiết bị…" } else { "Chưa thấy thiết bị nào S.ynk hỗ trợ" }, 13., p.t1))).child(t("Đang hỗ trợ: Logitech MX Master 3 · Razer Viper V3 Pro · Razer Seiren V3 Chroma · EPZ TP35 Pro · thiết bị Bluetooth · ổ lưu trữ USB", 11., p.t3)),
            Some(id) => dev_main(cx, id),
        }
    };
    div().flex().gap(px(10.)).h_full().items_start().child(col).child(main)
}

fn ago(ms: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let s = now.saturating_sub(ms) / 1000;
    if s < 60 {
        "vừa xong".into()
    } else if s < 3600 {
        format!("{} phút trước", s / 60)
    } else if s < 86400 {
        format!("{} giờ trước", s / 3600)
    } else {
        format!("{} ngày trước", s / 86400)
    }
}

/// 1.0.27: trang theo dõi pin một thiết bị Bluetooth (kèm lịch sử 7 ngày).
fn bt_page(cx: &App, d: &synk_core::bluetooth::BtDevice) -> Div {
    let p = &theme(cx).css;
    let hist = synk_core::bluetooth::history(&d.addr);
    let low_bat = d.battery.is_some_and(|b| b <= 20);
    let mut c = card(cx);
    c = c.child(dh(
        cx,
        "au-bt",
        &d.name,
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(lab(cx, format!("Bluetooth · {}", d.addr)))
                .child(ui::Btn::new("bt-rescan2", "Đọc lại").on_click(|_, _, cx| refresh(cx)))
                .into_any_element(),
        ),
    ));
    let mut b = inner(cx).flex().items_center().gap(px(14.)).px(px(14.)).py(px(12.)).mb(px(12.));
    b = b.child(div().flex_none().size(px(46.)).rounded(px(12.)).bg(p.s3).flex().items_center().justify_center().child(synk_ui::icons::icon("au-bt", 22., p.t2)));
    match d.battery {
        Some(pct) => {
            b = b
                .child(pin(cx, pct, false, 34.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(mono(format!("{pct}%"), 30., if low_bat { p.warn } else { p.t1 }).font_weight(FontWeight::MEDIUM))
                        .child(t(
                            if low_bat { "Pin yếu — nên sạc" } else if d.connected { "Đang kết nối · Windows báo mức pin" } else { "Đã ghép · mức pin gần nhất" },
                            11.5,
                            if low_bat { p.warn } else { p.t2 },
                        )),
                );
        }
        None => {
            b = b.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(mono("—", 28., p.t3).font_weight(FontWeight::MEDIUM))
                    .child(t("Windows chưa có % pin cho thiết bị này", 12., p.t1))
                    .child(t("Thiết bị không gửi Battery Service (BLE 0x180F) hoặc chỉ kết nối Classic (A2DP/HID) nên Windows không đọc được pin.", 10.5, p.t3)),
            );
        }
    }
    c = c.child(b);
    if !hist.is_empty() {
        let t0 = hist.first().unwrap().t;
        let t1 = hist.last().unwrap().t;
        let span = t1.saturating_sub(t0).max(1) as f32;
        let pts: Vec<(f32, f32)> = hist
            .iter()
            .map(|s| ((s.t.saturating_sub(t0) as f32 / span).clamp(0., 1.), (1. - s.pct as f32 / 100.).clamp(0., 1.)))
            .collect();
        let min = hist.iter().map(|s| s.pct).min().unwrap_or(0);
        let max = hist.iter().map(|s| s.pct).max().unwrap_or(0);
        let last = hist.last().unwrap();
        let hline = if hist.len() >= 2 {
            div().flex().flex_col().gap(px(4.)).child(div().h(px(90.)).w_full().child(ui::polyline(pts, if low_bat { p.warn } else { p.ok }, 2.))).into_any_element()
        } else {
            div().flex().items_center().gap(px(6.)).py(px(8.)).child(t("Chưa đủ mẫu để vẽ lịch sử — đang theo dõi thêm.", 11., p.t3)).into_any_element()
        };
        c = c
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .mb(px(6.))
                    .child(bold(t("Lịch sử pin · 7 ngày", 12.5, p.t1)))
                    .child(div().flex_1())
                    .child(mono(format!("{} mẫu · {} mới nhất · {} → {}", hist.len(), ago(last.t), min, max), 10.5, p.t3)),
            )
            .child(inner(cx).px(px(10.)).py(px(8.)).child(hline))
            .child(hint(cx, "info", format!("Danh sách tự cập nhật khi thiết bị kết nối / ngắt; pin đọc lại mỗi 20 giây. Lịch sử lưu 7 ngày trong bt-battery.json (mẫu mới mỗi 10 phút hoặc khi pin đổi). Lần đo cuối: {}.", ago(last.t)), false));
    } else {
        c = c.child(hint(cx, "info", "Chưa có lịch sử pin — bật Bluetooth và kết nối thiết bị, S.ynk sẽ tự ghi mỗi 20 giây.", false));
    }
    div().flex_1().min_w_0().flex().flex_col().gap(px(10.)).child(c)
}

fn dev_main(cx: &App, id: &'static str) -> Div {
    let p = &theme(cx).css;
    let tb = cx.global::<Tb>();
    let ui = &tb.mau.ui;
    let secs = mau::secs(id);
    let plain = id == "tp35" && tb.tp35_plain && tb.dac.is_none();
    let demo: Option<&str> = match id {
        "mx" => Some("Đọc thật: pin, firmware, máy Easy-Switch đang dùng, SmartShift (chỉ đọc). Gán nút, trỏ & cuộn, Flow là bản mẫu — chưa ghi vào chuột."),
        "seiren" => Some("Đọc / ghi thật: gain mic, âm lượng tai nghe (âm lượng Windows), tắt tiếng, đèn Chroma (hiệu ứng/màu/độ sáng). Báo đỉnh (phần mềm), lọc tần/gain nâng cao/núm & nút là bản mẫu — chưa có giao thức của các mục đó."),
        "tp35" if plain => None,
        "tp35" => Some("Đọc/ghi thật: firmware, EQ, tiền khuếch đại, bộ lọc DAC, gain mic, ENC, cân bằng L/R (giao thức Walkplay), âm lượng Windows. Bản mẫu: đèn, gain thấp/cao, Class-H/AB, Loudness."),
        _ => None,
    };
    // 1.0.15: bỏ hàng chip mục (bấm để cuộn) — 1 dòng tên thiết bị, các mục xếp liền dưới (Devices.svelte .devh)
    let (name, sub) = match id {
        "mx" => ("MX Master 3", "Logitech · Chuột"),
        "viper" => ("Viper V3 Pro", "Razer · Chuột"),
        "seiren" => ("Seiren V3 Chroma", "Razer · Micro"),
        _ if plain => ("TP35", "EPZ · DAC"),
        _ => ("TP35 Pro", "EPZ · DAC"),
    };
    let nav = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .px(px(6.))
        .pt(px(2.))
        .child(bold(t(name, 15., p.t1)))
        .child(t(sub, 11., p.t3))
        .child(div().flex_1());
    let label = id == "mx" || id == "tp35";
    let mut body = div()
        .id("tb-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.))
        .overflow_y_scroll()
        .track_scroll(&ui.scroll)
        .on_scroll(|_, _, cx| redraw(cx));
    // 1.0.26: nói rõ mục nào chỉ là bản mẫu (trước đây chỉ có badge, chuỗi giải thích bị bỏ)
    if let Some(s) = demo {
        body = body.child(
            div()
                .px(px(9.))
                .py(px(6.))
                .rounded(px(9.))
                .bg(alpha(p.warn, 0.09))
                .border_1()
                .border_color(alpha(p.warn, 0.28))
                .text_size(px(10.))
                .line_height(px(14.))
                .text_color(p.warn)
                .child(s.to_string()),
        );
    }
    // 1.0.15: Viper / Seiren dựng 1 trang gọn (không chia mục)
    let whole = match id {
        "viper" => Some(viper::page(cx)),
        "seiren" => Some(seiren::page(cx)),
        "tp35" if plain => Some(dac::plain_page(cx)),
        _ => None,
    };
    let secs = if whole.is_some() { &[][..] } else { secs };
    body = body.children(whole);
    for s in secs {
        let c = match id {
            "mx" => mx::sec(cx, s.k),
            "viper" => viper::sec(cx, s.k),
            "seiren" => seiren::sec(cx, s.k),
            _ => dac::sec(cx, s.k),
        };
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .when(label, |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .px(px(6.))
                            .pt(px(4.))
                            .child(lin(s.ico, 13., p.t2))
                            .child(bold(t(s.name, 11., p.t2)))
                            .child(t(s.d, 10., p.t3)),
                    )
                })
                .child(c),
        );
    }
    body = body.child(div().h(px(12.)).flex_none());
    div().flex_1().min_w_0().h_full().flex().flex_col().gap(px(10.)).child(nav).child(body)
}

/// Cửa sổ rời "bản thử" (khay → Thiết bị…): cùng nội dung tab.
pub struct TbWin;

impl Render for TbWin {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &theme(cx).css;
        div().size_full().bg(p.bg).font_family(synk_ui::theme::FONT_UI).p(px(14.)).child(pane(cx, window))
    }
}
