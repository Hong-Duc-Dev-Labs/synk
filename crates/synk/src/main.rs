#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! S.ynk 1.0 (bản Rust GPUI, đang chuyển — docs\ke-hoach-rust-gpui.md). GĐ 3: icon khay + cửa sổ khay + số liệu thật.
//!
//!   synk            → chạy dưới khay (bấm icon = mở / đóng khay, chuột phải = menu)
//!   synk --tray     → như trên (cờ của lối khởi động cùng Windows, giữ cho tương thích)
//!   synk --tu-thu   → tự mở / đóng khay 5 lần để đo thời gian bật + RAM (khay.log), rồi thoát
//!   synk --do-cpu   → đo CPU 20 s khay mở + 20 s chỉ còn icon (khay.log), rồi thoát
//!   synk --chup f.png → mở khay, 4 s sau chụp ra PNG rồi thoát (xem bằng mắt với số liệu thật)
//!   synk --hien-phim-thu → bật lớp phủ Hiện phím, giả lập phím + chuột, kiểm tra bấm xuyên, 25 s rồi thoát
//!   synk --thiet-bi  → mở luôn cửa sổ thử Thiết bị & Hiện phím
//!   synk --chinh     → mở luôn cửa sổ chính (Trang chủ)
//!   synk --chup-chinh <thư mục> → chụp Trang chủ, menu bố cục / chủ đề, tab Thiết bị, Cài đặt ra PNG rồi thoát
//!
//! Đường dữ liệu: lõi (luồng riêng) → Sink → kênh async → tác vụ trên luồng giao diện cập nhật Global `Model`.
//! Sự kiện icon khay / menu cũng đi qua kênh này → luồng giao diện chỉ thức khi có việc (không hỏi vòng).

mod cfg;
mod chinh;
mod hienphim;
mod khay;
mod model;
mod sys;
mod thietbi;
mod thebao;
mod caidat;
mod dondep;
mod dungluong;
mod chup;
mod chupvung;
mod ganday;
mod quay;
mod mau;
mod annot;
mod tabphim;
mod capnhat;
mod fontmay;
mod chuyenpr;
mod mediachk;
mod spotlight;
mod hethong;
mod monitor;
mod trayicon;

use std::sync::Arc;
use std::time::Instant;

use gpui_kit::*;
use synk_core::{metrics, sink};
use synk_ui::screens::tray::View;
use sys::log;

enum Msg {
    Core(sink::Event),
    Info(metrics::Static),
    Click { pt: (i32, i32), t: Instant },
    Menu(String),
}

struct ChanSink(async_channel::Sender<Msg>);
impl sink::Sink for ChanSink {
    fn send(&self, e: sink::Event) {
        let _ = self.0.try_send(Msg::Core(e));
    }
}

/// Kênh hook phím/chuột → luồng giao diện (Hiện phím).
struct HpTx(async_channel::Sender<hienphim::In>);
impl Global for HpTx {}

/// Giữ icon khay sống suốt đời app.
struct TrayHold(#[allow(dead_code)] pub(crate) tray_icon::TrayIcon);
impl Global for TrayHold {}

fn handle(m: Msg, cx: &mut App) {
    match m {
        Msg::Core(sink::Event::Metrics(m)) => {
            cx.global_mut::<model::Model>().ingest(&m);
            thietbi::on_drives(cx, &m.drives);
            trayicon::on_metrics(cx);
        }
        Msg::Core(sink::Event::Eject(s)) => {
            // tháo từ khay mà cần sao lưu / cần hỏi: mở cửa sổ chính để hiện hộp thoại
            let ask = |e: &synk_core::eject::State| (e.backing, !e.bk_fail.is_empty());
            let (was, now) = (ask(&model::model(cx).ej), ask(&s));
            cx.global_mut::<model::Model>().apply_eject(&s);
            if (now.0 && !was.0) || (now.1 && !was.1) {
                chinh::open_home(cx);
            }
        }
        Msg::Core(sink::Event::FontMay) => fontmay::on_event(cx),
        Msg::Core(sink::Event::Bluetooth(devs)) => thietbi::on_bluetooth(cx, devs),
        Msg::Core(sink::Event::DeviceChange) => thietbi::on_device_change(cx),
        Msg::Core(e) => caidat::on_core(cx, &e),
        Msg::Info(i) => cx.global_mut::<model::Model>().set_info(&i),
        Msg::Click { pt, t } => khay::toggle(cx, Some(pt), t),
        Msg::Menu(id) => match id.as_str() {
            "quit" => quit(cx),
            "open" => chinh::open(cx),
            "eject" => chinh::open_home(cx),
            "home_remind" => chinh::home_remind(cx),
            "chup" => chupvung::start(cx, 0, 0),
            "full" => chup::shoot_full(cx, 0),
            "quay" => quay::toggle(cx),
            "hut" => chupvung::start(cx, 0, 2),
            "hp" => {
                let on = !hienphim::enabled(cx);
                let tx = cx.global::<HpTx>().0.clone();
                hienphim::set_enabled(cx, on, &tx);
            }
            "hp_all" => hienphim::change(cx, |c| {
                c.filter = if c.filter == synk_core::inputviz::Filter::All { synk_core::inputviz::Filter::Shortcuts } else { synk_core::inputviz::Filter::All }
            }),
            "tb" => thietbi::open(cx),
            "hp_mouse" => hienphim::change(cx, |c| c.show_mouse = !c.show_mouse),
            "spotlight" => spotlight::toggle(cx),
            _ => {}
        },
    }
}

fn quit(cx: &mut App) {
    khay::close(cx, "thoat");
    synk_core::spotlight::clip::stop_capture();
    let n = synk_core::fonts::unload_all(); // font đi theo ổ đã nạp → gỡ (như RunEvent::Exit của 0.9.0)
    synk_core::history::flush();
    if synk_core::rec::is_on() {
        // đang quay mà thoát: dừng và chờ ghi xong file, không để hỏng video
        synk_core::rec::stop();
        for _ in 0..80 {
            if !synk_core::rec::is_on() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    log(format!("thoat (go {n} font)"));
    capnhat::on_quit(cx);
    cx.quit();
}

fn build_tray(tx: async_channel::Sender<Msg>, hp: &synk_core::inputviz::Config) -> Option<tray_icon::TrayIcon> {
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let tx2 = tx.clone();
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| match e {
        TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, position, .. } => {
            let _ = tx2.try_send(Msg::Click { pt: (position.x.round() as i32, position.y.round() as i32), t: Instant::now() });
        }
        // 1.0.7: nhấp đúp icon khay = mở cửa sổ chính (nhấp 1 lần vẫn là khay nhỏ)
        TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => {
            let _ = tx2.try_send(Msg::Menu("open".into()));
        }
        _ => {}
    }));
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        let _ = tx.try_send(Msg::Menu(e.id.0.clone()));
    }));

    // 0.9.0: "Mở S.ynk" + "Thoát S.ynk" (GĐ 4: cửa sổ chính — tab Trang chủ).
    let menu = Menu::new();
    let open = MenuItem::with_id("open", "Mở S.ynk  (nhấp đúp icon)", true, None);
    let spot_hk = sys::hotkey_setting("spot").replace('+', " + ");
    let spot = MenuItem::with_id("spotlight", format!("Tìm kiếm nhanh…  ({spot_hk})"), true, None);
    let quit = MenuItem::with_id("quit", "Thoát S.ynk", true, None);
    let hp_on = CheckMenuItem::with_id("hp", "Hiện phím / chuột", true, hp.enabled, None);
    let hp_all = CheckMenuItem::with_id("hp_all", "Hiện mọi phím (không chỉ phím tắt)", true, hp.filter == synk_core::inputviz::Filter::All, None);
    let hp_mouse = CheckMenuItem::with_id("hp_mouse", "Hiện chuột", true, hp.show_mouse, None);
    let tb = MenuItem::with_id("tb", "Thiết bị (bản thử)…", true, None);
    let sep = PredefinedMenuItem::separator();
    let sep2 = PredefinedMenuItem::separator();
    if let Err(e) = menu.append_items(&[&open, &spot, &tb, &sep, &hp_on, &hp_all, &hp_mouse, &sep2, &quit]) {
        log(format!("menu khay loi: {e}"));
    }
    let mut b = TrayIconBuilder::new().with_tooltip("S.ynk").with_menu(Box::new(menu)).with_menu_on_left_click(false);
    match sys::tray_icon() {
        Some(i) => b = b.with_icon(i),
        None => log("khong doc duoc icon.ico → icon khay trong"),
    }
    match b.build() {
        Ok(t) => Some(t),
        Err(e) => {
            log(format!("icon khay LOI: {e}"));
            None
        }
    }
}

fn main() {
    let t_start = Instant::now();
    // chạy từ ổ T7 (bấm đúp exe) thì thư mục làm việc nằm trên ổ → tự chặn tháo. Chuyển sang %TEMP% (ổ C).
    let _ = std::env::set_current_dir(std::env::temp_dir());
    sys::init_log();
    let args: Vec<String> = std::env::args().collect();
    // --chup-chinh (dev) chạy được cạnh bản đã cài đang chạy: không giành khoá 1 bản
    let _one = if args.iter().any(|a| a == "--chup-chinh" || a == "--chup" || a == "--vung-thu" || a == "--chup-spot") {
        None
    } else {
        let Some(one) = sys::single_instance() else {
            log("da co ban S.ynk (Rust) dang chay → bao no mo cua so chinh, thoat");
            // bản đang chạy có thể vừa khởi động, chưa tạo event → thử lại tối đa 4 s
            for _ in 0..40 {
                if sys::signal_open() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            sys::tell_user(
                "S.ynk đang chạy nhưng không phản hồi lệnh mở cửa sổ.\n\nThường do bản đang chạy được mở bằng quyền Administrator. \
                 Bấm chuột phải icon S.ynk ở khay (cạnh đồng hồ) › Thoát S.ynk, rồi mở lại S.ynk.",
            );
            return;
        };
        Some(one)
    };
    std::panic::set_hook(Box::new(|info| {
        let th = std::thread::current();
        log(format!("PANIC [{}] {} | {}", th.name().unwrap_or("?"), info, std::backtrace::Backtrace::force_capture()));
    }));
    let self_test = args.iter().any(|a| a == "--tu-thu");
    let do_cpu = args.iter().any(|a| a == "--do-cpu");
    let shot = args.iter().position(|a| a == "--chup").and_then(|i| args.get(i + 1)).map(std::path::PathBuf::from);
    log(format!("=== synk {} khoi dong{} ===", env!("CARGO_PKG_VERSION"), if self_test { " (tu thu)" } else { "" }));

    let (tx, rx) = async_channel::unbounded::<Msg>();
    sink::set(Arc::new(ChanSink(tx.clone())));
    spotlight::warm();

    gpui_kit::application().with_assets(synk_ui::icons::Assets).run(move |cx| {
        synk_ui::init(cx);
        fontmay::init(cx);
        thietbi::init(cx);
        chup::init(cx);
        dondep::init(cx);
        hethong::init(cx);
        let c = cfg::Cfg::load();
        synk_ui::theme::set_theme(c.theme(), cx);
        synk_ui::theme::set_accent(c.accent(), cx);
        let mut m = model::Model::new(View::parse(&c.tray_view()), c.wave());
        m.apply_eject(&synk_core::eject::ej_state());
        cx.set_global(m);
        synk_ui::widgets::truot::choose(cx, c.slider());
        cx.set_global(khay::CfgG(c));

        // thông tin tĩnh (NVML mở ~0,1 s) ở luồng nền
        let txi = tx.clone();
        std::thread::spawn(move || {
            let _ = txi.send_blocking(Msg::Info(metrics::static_info()));
        });
        metrics::spawn();
        synk_core::history::spawn();
        synk_core::procrules::spawn_watch();
        synk_core::bluetooth::spawn_watch(20);
        synk_core::devwatch::spawn();
        {
            let txr = tx.clone();
            std::thread::spawn(move || {
                let mut last = String::new();
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(20));
                    if synk_core::settings::setting("home_remind").as_deref() == Some("1") {
                        let now = synk_core::cleanup::chrono_now();
                        if now.len() >= 16 && now[11..16] == synk_core::settings::remind_at() && last != &now[..10] {
                            last = now[..10].to_string();
                            let _ = txr.send_blocking(Msg::Menu("home_remind".into()));
                        }
                    }
                }
            });
        }

        hienphim::init(cx);
        let (htx, hrx) = async_channel::unbounded::<hienphim::In>();
        cx.set_global(HpTx(htx.clone()));
        if let Some(t) = build_tray(tx.clone(), &cx.global::<hienphim::Hp>().st.cfg) {
            cx.set_global(TrayHold(t));
            crate::trayicon::apply(cx);
        }
        crate::monitor::ensure(cx);
        cx.spawn(async move |cx| {
            while let Ok(m) = hrx.recv().await {
                cx.update(|cx| hienphim::on_input(cx, m));
            }
        })
        .detach();
        let txo = tx.clone();
        sys::watch_open(move || {
            let _ = txo.send_blocking(Msg::Menu("open".into()));
        });
        let txk = tx.clone();
        sys::watch_capture_keys(move |k| {
            let _ = txk.try_send(Msg::Menu(k.into()));
        });
        // 1.0.7: người dùng bấm exe / lối tắt (không có cờ) → mở luôn cửa sổ chính. Trước đây chỉ chạy ngầm dưới khay
        // nên bấm lần đầu "không thấy gì", phải bấm lần nữa mới lên. `--tray` (tự chạy cùng Windows) vẫn chỉ nằm ở khay.
        let dev_flag = args.iter().skip(1).any(|a| a.starts_with("--") && a != "--chinh");
        if args.iter().any(|a| a == "--chinh") || !dev_flag {
            chinh::open(cx);
        }
        if args.iter().any(|a| a == "--ve-thu") {
            chupvung::start(cx, 0, 5);
            std::thread::spawn(|| {
                use windows::Win32::UI::Input::KeyboardAndMouse::*;
                use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;
                let ms = |n| std::thread::sleep(std::time::Duration::from_millis(n));
                let btn = |f| {
                    let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } };
                    unsafe { SendInput(&[i], std::mem::size_of::<INPUT>() as i32) };
                };
                ms(6000);
                let mv = |x, y| unsafe { let _ = SetCursorPos(x, y); };
                mv(300, 200); ms(200); btn(MOUSEEVENTF_LEFTDOWN); ms(150); mv(600, 350); ms(150); mv(900, 500); ms(200); btn(MOUSEEVENTF_LEFTUP); ms(500);
                mv(400, 300); ms(200); btn(MOUSEEVENTF_LEFTDOWN); ms(150); mv(600, 400); ms(150); mv(700, 450); ms(200); btn(MOUSEEVENTF_LEFTUP); ms(500);
                for (vk, up) in [(VK_RETURN, false), (VK_RETURN, true)] {
                    let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } };
                    unsafe { SendInput(&[i], std::mem::size_of::<INPUT>() as i32) };
                }
                log("ve-thu: xong");
            });
        }
        if args.iter().any(|a| a == "--mau-thu") {
            chupvung::start(cx, 0, 2);
            std::thread::spawn(|| {
                use windows::Win32::UI::Input::KeyboardAndMouse::*;
                use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;
                std::thread::sleep(std::time::Duration::from_millis(3000));
                unsafe { let _ = SetCursorPos(600, 400); }
                std::thread::sleep(std::time::Duration::from_millis(400));
                for f in [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP] {
                    let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } };
                    unsafe { SendInput(&[i], std::mem::size_of::<INPUT>() as i32) };
                    std::thread::sleep(std::time::Duration::from_millis(80));
                }
                log("mau-thu: da bam");
            });
        }
        if args.iter().any(|a| a == "--quay-thu") {
            quay::begin(cx, Some([100, 100, 640, 360]), None);
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(5000));
                synk_core::rec::stop();
                std::thread::sleep(std::time::Duration::from_millis(2500));
                std::process::exit(0);
            });
        }
        if args.iter().any(|a| a == "--vung-thu") {
            chupvung::start(cx, 0, 0);
            std::thread::spawn(|| {
                use windows::Win32::UI::Input::KeyboardAndMouse::*;
                use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;
                std::thread::sleep(std::time::Duration::from_millis(3500));
                let ev = |f: MOUSE_EVENT_FLAGS| {
                    let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } };
                    unsafe { SendInput(&[i], std::mem::size_of::<INPUT>() as i32) };
                };
                unsafe { let _ = SetCursorPos(300, 250); }
                std::thread::sleep(std::time::Duration::from_millis(200));
                ev(MOUSEEVENTF_LEFTDOWN);
                for k in 1..=10 {
                    unsafe { let _ = SetCursorPos(300 + k * 40, 250 + k * 25); }
                    std::thread::sleep(std::time::Duration::from_millis(60));
                }
                ev(MOUSEEVENTF_LEFTUP);
                log("vung-thu: da keo 400x250");
                std::thread::sleep(std::time::Duration::from_millis(500));
                if let Some(g) = synk_core::capture::grab() {
                    if let Ok(png) = g.png() {
                        let _ = std::fs::write(std::env::temp_dir().join("synk-vungthu.png"), png);
                    }
                }
                // 1.0.20: kéo góc dưới phải thêm 100 × 60 (kéo lại vùng) rồi Enter → file lưu phải là 500 × 310
                std::thread::sleep(std::time::Duration::from_millis(700));
                unsafe { let _ = SetCursorPos(700, 500); }
                std::thread::sleep(std::time::Duration::from_millis(200));
                ev(MOUSEEVENTF_LEFTDOWN);
                for k in 1..=10 {
                    unsafe { let _ = SetCursorPos(700 + k * 10, 500 + k * 6); }
                    std::thread::sleep(std::time::Duration::from_millis(60));
                }
                ev(MOUSEEVENTF_LEFTUP);
                std::thread::sleep(std::time::Duration::from_millis(500));
                let key = |vk: VIRTUAL_KEY, up: bool| {
                    let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } };
                    unsafe { SendInput(&[i], std::mem::size_of::<INPUT>() as i32) };
                };
                key(VK_RETURN, false);
                key(VK_RETURN, true);
                log("vung-thu: da keo goc them 100x60 + Enter");
                std::thread::sleep(std::time::Duration::from_millis(2500));
                std::process::exit(0);
            });
        }
        if args.iter().any(|a| a == "--thiet-bi") {
            thietbi::open(cx);
        }
        if args.iter().any(|a| a == "--spot-thu") {
            spotlight::toggle(cx);
        }
        if let Some(i) = args.iter().position(|a| a == "--chup-spot") {
            let out = args.get(i + 1).map(std::path::PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("synk-spot.png"));
            spotlight::shot_test(cx, out);
        }
        if args.iter().any(|a| a == "--hien-phim-thu") {
            hienphim::self_test(cx, htx.clone());
        } else         if hienphim::enabled(cx) {
            hienphim::start(cx, &htx);
        }
        cx.spawn(async move |cx| {
            while let Ok(m) = rx.recv().await {
                cx.update(|cx| handle(m, cx));
            }
        })
        .detach();

        let (pv, ws) = sys::mem_mb();
        log(format!("san sang {} ms | private {pv:.1} MB | ws {ws:.1} MB", t_start.elapsed().as_millis()));
        if self_test {
            khay::self_test(cx);
        }
        if do_cpu {
            khay::cpu_test(cx);
        }
        if let Some(out) = shot {
            khay::shot_test(cx, out);
        }
        if let Some(i) = args.iter().position(|a| a == "--chup-chinh") {
            chinh::shot_test(cx, args.get(i + 1).map(std::path::PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("synk-chup")));
        }
    });
}
