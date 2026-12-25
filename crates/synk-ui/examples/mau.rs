//! Trang mẫu GĐ 2: dựng màn bằng synk-ui để so với ảnh chuẩn Svelte.
//!
//!   cargo run -p synk-ui --example mau -- [--man main|lcd] [--w 1100] [--h 744] [--theme b] [--shot out.png]
//!   --man widget = trang mẫu widget (mau-widget-<chủ đề>.png, 600×820)
//!   --man tray --state chuan/tray-b.json = khay (296×330) vẽ bằng trạng thái lúc chụp ảnh chuẩn (khoá "state")
//!   --man home --state chuan/main-1100-b.json = cửa sổ chính, tab Trang chủ (GĐ 4)
//!   --man lcd = trang mẫu màn chấm (so với ảnh chuẩn mau-lcd-<chủ đề>.png, cỡ 600×540)
//! --shot: vẽ xong → chụp vùng khách ra PNG rồi thoát (so bằng: so-anh chuan.png out.png lech.png --vung x,y,w,h).

use gpui_kit::*;
use std::{path::PathBuf, time::Duration};
use synk_ui::lcd::{self, chart::{self, Chart, Layer, Series}};
use synk_ui::widgets::controls::{Btn, BtnKind, Eject, KBar, MBar, Pill, Seg, TChip, Tone, Toggle};
use synk_ui::widgets::dialog::{self, Dialog};
use synk_ui::widgets::menu::ThemeMenu;
use synk_ui::widgets::wave::{Vu, WaveSpeed};
use synk_ui::screens::home::{Blocker, Home, HomeState, Layout, Media, OtherDrive, Row, Tile};
use synk_ui::screens::tray::{Hist, Phase, Tray, TrayState, View};
use synk_ui::{shot, theme, widgets::titlebar::TitleBar};

struct Mau {
    man: String,
    tray: Option<TrayState>,
    home: Option<HomeState>,
}

fn hex(s: &str) -> Rgba {
    u32::from_str_radix(s.trim_start_matches('#'), 16).map(rgb).unwrap_or(rgb(0x888888))
}

/// Trạng thái trang chủ từ .json ảnh chuẩn (khoá state: S, H, E, home).
fn home_state(path: &str) -> HomeState {
    let mut t = tray_state(path);
    let txt = std::fs::read_to_string(path).unwrap();
    let j: serde_json::Value = serde_json::from_str(&txt).unwrap();
    let st = &j["state"];
    let (s, e, h) = (&st["S"], &st["E"], &st["home"]);
    let ss = |v: &serde_json::Value| SharedString::from(v.as_str().unwrap_or("").to_string());
    let u = |v: &serde_json::Value| v.as_f64().unwrap_or(0.) as u64;
    t.view = View::parse(s["view"].as_str().unwrap_or("ssd"));
    let d = &s["drive"];
    let target = s["target"].as_str().unwrap_or("");
    let others = s["drives"].as_array().cloned().unwrap_or_default().into_iter().filter(|o| o["letter"].as_str() != Some(target)).map(|o| {
        let name = if o["system"].as_bool() == Some(true) { "Hệ thống".to_string() } else {
            [o["label"].as_str().filter(|x| !x.is_empty()), Some(if o["usb"].as_bool() == Some(true) { "USB" } else { o["bus"].as_str().filter(|x| !x.is_empty()).unwrap_or("Ổ") })].into_iter().flatten().next().unwrap().to_string()
        };
        OtherDrive { letter: ss(&o["letter"]), name: name.into(), free: u(&o["free"]), total: u(&o["total"]) }
    }).collect();
    let blockers = e["blockers"].as_array().cloned().unwrap_or_default().into_iter().filter(|b| b["gone"].as_bool() != Some(true)).map(|b| Blocker {
        id: ss(&b["id"]), name: ss(&b["name"]), short: ss(&b["short"]), bg: hex(b["bg"].as_str().unwrap_or("")), fg: hex(b["fg"].as_str().unwrap_or("")),
        why: ss(&b["why"]), files: ss(&b["files"]), act: ss(&b["act"]), write: b["write"].as_f64().unwrap_or(0.) as f32,
        resolved: b["resolved"].as_bool().unwrap_or(false), busy: b["busy"].as_bool().unwrap_or(false), stuck: b["stuck"].as_bool().unwrap_or(false), msg: ss(&b["msg"]),
    }).collect();
    let short_cpu = |n: &str| {
        // regex JS quét trên chuỗi gốc: "Intel(R)" không khớp "Intel " → bỏ cụm có dấu cách trước, (R)/(TM) sau
        let mut x = n.to_string();
        for pat in ["Intel ", "AMD ", "Core ", "Processor", "CPU", "(R)", "(TM)"] { x = x.replace(pat, ""); }
        if let Some(i) = x.find("Gen ") { if x[..i].trim_end().ends_with(|c: char| c.is_ascii_alphabetic()) { x = x[i + 4..].to_string(); } }
        if let Some(i) = x.find('@') { x.truncate(i); }
        x.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let info = &s["info"];
    let gbf = |b: f64, d: usize| format!("{:.*}", d, b / 1073741824.).replace('.', ",");
    let gpu_sub: SharedString = if s["gpuX"].is_object() {
        format!("{} · VRAM {}/{} GB", info["gpu_name"].as_str().unwrap_or("").replace("NVIDIA ", "").replace("GeForce ", ""),
            gbf(s["gpuX"]["vram_used"].as_f64().unwrap_or(0.), 1), gbf(info["vram_total"].as_f64().unwrap_or(0.), 0)).into()
    } else { "Không thấy GPU NVIDIA".into() };
    let r = |row: &serde_json::Value| Row {
        t: row["t"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().and_then(Tile::parse)).collect()).unwrap_or_default(),
        h: row["h"].as_f64().unwrap_or(0.) as f32,
        w: row["w"].as_array().map(|a| [a[0].as_f64().unwrap_or(0.5) as f32, a[1].as_f64().unwrap_or(0.5) as f32]),
    };
    let bl = &h["bento"];
    let layout = if bl.is_object() {
        Layout {
            cols: [bl["cols"][0].as_f64().unwrap_or(0.69) as f32, bl["cols"][1].as_f64().unwrap_or(0.31) as f32],
            rows: [0, 1].map(|c| bl["rows"][c].as_array().map(|a| a.iter().map(r).collect()).unwrap_or_default()),
        }
    } else { Layout::default() };
    let m = &h["M"];
    let media = if m["status"] == "scanning" && m["projects"].as_u64() == Some(0) { Media::Scanning }
        else if m["outFiles"].as_u64().unwrap_or(0) > 0 { Media::Out(m["outProjects"].as_u64().unwrap_or(0) as usize, m["outFiles"].as_u64().unwrap_or(0) as usize, ss(&m["outBytes"])) }
        else if m["justCollected"].as_u64().unwrap_or(0) > 0 { Media::Collected(m["justCollected"].as_u64().unwrap() as usize) }
        else { Media::None };
    let f = &h["F"];
    let fonts = if f["status"] == "loading" { Some(None) } else if f["count"].as_u64().unwrap_or(0) > 0 { Some(Some(f["count"].as_u64().unwrap() as usize)) } else { None };
    let b = &h["B"];
    let backup = (b["ready"].as_bool() == Some(true)).then(|| -> SharedString {
        if b["status"] == "error" { "Sao lưu lỗi".into() } else if let Some(l) = b["last"].as_str() { l.to_string().into() } else { "Chưa sao lưu".into() }
    });
    HomeState {
        t,
        label: ss(&d["label"]), fs: ss(&d["fs"]), bus: ss(&d["bus"]), total: u(&d["total"]), free: u(&d["free"]),
        fonts, backup, media, blockers, cleaned: vec![], cleaning: false, devices: vec![], tools: vec![], keys_on: true, tool_order: vec![], hview_au: false, au_cap: false, au: vec![], au_msg: "".into(),
        scanned: e["scanned"].as_bool().unwrap_or(true), scanning: false, closing_all: false,
        denied: e["denied"].as_u64().unwrap_or(0) as usize, self_on_drive: e["selfOnDrive"].as_bool().unwrap_or(false),
        others,
        cpu_sub: format!("{} · {} luồng", short_cpu(info["cpu_name"].as_str().unwrap_or("")), info["threads"].as_u64().map(|x| x.to_string()).unwrap_or("—".into())).into(),
        gpu_sub,
        ram_sub: format!("{} / {} GB", gbf(s["ramUsed"].as_f64().unwrap_or(0.), 1), gbf(s["ramTotal"].as_f64().unwrap_or(0.), 0)).into(),
        net_u: s["netU"].as_f64().unwrap_or(0.) as f32,
        net_name: ss(&s["netName"]),
        host: ss(&info["host"]),
        layout,
    }
}

/// Trạng thái khay từ .json ảnh chuẩn (app/src/main.ts __shotState).
fn tray_state(path: &str) -> TrayState {
    let txt = std::fs::read_to_string(path).expect("không đọc được --state");
    let j: serde_json::Value = serde_json::from_str(&txt).expect("json lỗi");
    let st = &j["state"];
    let (s, h, e) = (&st["S"], &st["H"], &st["E"]);
    let f = |v: &serde_json::Value| v.as_f64().unwrap_or(0.) as f32;
    let of = |v: &serde_json::Value| v.as_f64().map(|x| x as f32);
    let arr = |v: &serde_json::Value| v.as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.) as f32).collect()).unwrap_or_default();
    let ss = |v: &serde_json::Value| SharedString::from(v.as_str().unwrap_or("").to_string());
    let drive = s["drive"].as_object().map(|d| {
        let name = [d["product"].as_str(), d["label"].as_str()].into_iter().flatten().find(|x| !x.is_empty()).unwrap_or("Ổ USB");
        (SharedString::from(name.to_string()), ss(&d["letter"]))
    });
    let steps = e["steps"].as_array().cloned().unwrap_or_default();
    TrayState {
        cpu: f(&s["cpu"]), gpu: f(&s["gpu"]), ram: f(&s["ram"]), busy: f(&s["busy"]), net_d: f(&s["netD"]),
        speed: f(&s["speed"]), read: f(&s["read"]), dirty: f(&s["dirty"]),
        cpu_t: of(&s["cpuT"]), gpu_t: of(&s["gpuT"]), ram_t: of(&s["ramT"]), ssd_t: of(&s["ssdT"]), pch_t: of(&s["pchT"]),
        hybrid: s["hybrid"].as_bool().unwrap_or(false),
        drive,
        view: View::parse(s["trayView"].as_str().unwrap_or("ssd")),
        h: Hist {
            cpu_p: arr(&h["cpuP"]), cpu_e: arr(&h["cpuE"]), cpu_t: arr(&h["cpuT"]), gpu: arr(&h["gpu"]),
            enc: arr(&st["eng"][2]), gpu_t: arr(&h["gpuT"]), ram: arr(&h["ram"]), ram_t: arr(&h["ramT"]),
            ssd: arr(&h["ssd"]), net: arr(&h["net"]), net_u: arr(&h["netU"]),
        },
        phase: match e["phase"].as_str() { Some("ejecting") => Phase::Ejecting, Some("done") => Phase::Done, Some("reconnecting") => Phase::Reconnecting, _ => Phase::Live },
        e_name: ss(&e["name"]),
        e_letter: e["letter"].as_str().map(|x| SharedString::from(x.to_string())),
        note: ss(&e["note"]), err: ss(&e["err"]), ej_text: ss(&e["ejText"]),
        active: e["active"].as_u64().unwrap_or(0) as usize,
        run_step: steps.iter().find(|x| x["st"] == "run").and_then(|x| x["t"].as_str()).map(|x| SharedString::from(x.to_string())),
        wave: st["wave"].as_u64().unwrap_or(3) as usize,
        shift: f(&st["shift"]),
        step_ms: of(&st["stepMs"]).unwrap_or(500.),
    }
}

/// Cùng công thức với app/src/mau-lcd.ts: sóng sin chồng.
fn wave(n: usize, base: f64, amp: f64, f1: f64, f2: f64) -> Vec<f32> {
    (0..n).map(|i| (base + amp * (i as f64 * f1).sin() + amp * 0.35 * (i as f64 * f2 + 1.3).sin()) as f32).collect()
}

/// Trang mẫu LCD (app/mau-lcd.html): màn chấm 560×170 + biểu đồ chồng 560×150, đệm 10, khe 10.
fn mau_lcd(cx: &App) -> Div {
    let th = theme::theme(cx);
    let (t, c) = (th.t, th.c);
    let (cat, cat2) = (th.cat, th.cat2);
    let a = canvas(
        |_, _, _| {},
        move |b, _, window, cx| {
            let g = lcd::Grid::new(b, 7.);
            let mut lit = lcd::Lit::default();
            lcd::font::text(&mut lit, "CPU", 1, 0, 1, c.acc);
            lcd::font::text_fit(&mut lit, "66", 1, 3, 18, cat.cpu);
            lcd::font::text(&mut lit, "-12", 1, 22, 1, c.warn);
            let mut ch = Chart::new(34, vec![
                Series::new(wave(60, 62., 14., 0.21, 0.67), 100., cat.cpu, "%").warn_at(0.72),
                Series::new(wave(60, 40., 9., 0.17, 0.51), 100., cat2.cpu, "%"),
            ]);
            ch.top = Some(6.);
            ch.bottom = Some(6.);
            lcd::paint_dots(window, cx, &g, &lit, Some(&ch), c.off);
        },
    )
    .w(px(560.))
    .h(px(170.))
    .bg(t.lcd_bg);
    let b = canvas(
        |_, _, _| {},
        move |b, _, window, cx| {
            let layers = [
                Layer { data: wave(60, 9., 1.5, 0.13, 0.41), color: cat.ram, label: "Ứng dụng" },
                Layer { data: wave(60, 5., 1., 0.19, 0.37), color: cat.gpu, label: "Hệ thống" },
                Layer { data: wave(60, 3., 0.6, 0.23, 0.29), color: c.e, label: "Bộ đệm" },
            ];
            let hv = (f32::from(b.origin.x) + 200., f32::from(b.origin.y) + 40.);
            chart::stack_chart(window, cx, b, &layers, 32., "GB", None, 0., Some(hv));
        },
    )
    .w(px(560.))
    .h(px(150.))
    .bg(t.lcd_bg);
    // thang bám dữ liệu (live 22) + rê chuột gần mép phải → nhãn lật sang trái
    let l = canvas(
        |_, _, _| {},
        move |b, _, window, cx| {
            let g = lcd::Grid::new(b, 7.);
            let mut lit = lcd::Lit::default();
            lcd::font::text(&mut lit, "SSD", 1, 0, 1, c.acc);
            lcd::font::text_fit(&mut lit, "38", 1, 3, 14, cat.ssd);
            let mut ch = Chart::new(34, vec![
                Series::new(wave(60, 30., 20., 0.31, 0.83), 200., cat.ssd, "MB/s").label("ghi").warn_at(0.2),
                Series::new(wave(60, 18., 8., 0.27, 0.6), 200., cat2.ssd, "MB/s").label("đọc"),
            ]);
            ch.top = Some(22.);
            ch.bottom = Some(6.);
            ch.live = Some(22);
            ch.hover = Some((f32::from(b.origin.x) + 500., f32::from(b.origin.y) + 90.));
            lcd::paint_dots(window, cx, &g, &lit, Some(&ch), c.off);
        },
    )
    .w(px(560.))
    .h(px(170.))
    .bg(t.lcd_bg);
    div().size_full().bg(t.lcd_bg).flex().flex_col().gap(px(10.)).p(px(10.)).child(a).child(b).child(l)
}

/// Khung đặt tuyệt đối như `box()` trong app/src/mau-widget.ts.
fn hop(x: f32, y: f32, w: f32, h: f32) -> Div {
    div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h))
}

/// Trang mẫu widget (app/mau-widget.html, 600×820).
fn mau_widget(cx: &App) -> Div {
    let p = theme::theme(cx).css;
    let row = |d: Div| d.flex().items_center().gap(px(10.));
    div()
        .size_full()
        .relative()
        .bg(p.bg)
        .child(row(hop(10., 10., 580., 30.))
            .child(Btn::new("b1", "Lưu & đóng"))
            .child(Btn::new("b2", "Bỏ qua").ghost())
            .child(Btn::new("b3", "Đóng tất cả").pri())
            .child(Btn::new("b4", "Xoá").danger())
            .child(Btn::new("b5", "Tắt").disabled(true))
            .child(Btn::new("b6", "Buộc tắt").kind(BtnKind::DlgDanger)))
        .child(hop(10., 50., 280., 32.).child(Btn::new("b7", "Áp dụng").pri().wide()))
        .child(row(hop(300., 50., 290., 32.)).child(Seg::new("seg", ["0,5 s", "1 s", "4 s"], 1)))
        .child(row(hop(10., 95., 580., 24.))
            .child(Pill::new(Tone::Ok, "Đang ghi"))
            .child(Pill::new(Tone::Warn, "Chờ"))
            .child(Pill::new(Tone::Bad, "Lỗi"))
            .child(Pill::new(Tone::Idle, "Rảnh"))
            .child(TChip::new(Tone::Ok, "62°C"))
            .child(TChip::new(Tone::Warn, "84°C"))
            .child(TChip::new(Tone::Idle, "nhiệt —")))
        .child(row(hop(10., 130., 580., 24.))
            .child(Toggle::new("t1", false))
            .child(Toggle::new("t2", true))
            .child(Toggle::new("t3", true).disabled(true))
            .child(MBar::new(160., 0.62, p.ok).mark(0.8))
            .child(KBar::new(120., 0.45, p.acc)))
        .child(hop(10., 170., 300., 58.).child(Eject::new("Trượt để tháo")))
        .child(hop(320., 170., 270., 58.).child(Eject::new("Đã tháo").done(true)))
        // menu (z-index 30) vẽ TRƯỚC hộp thoại (z-index 60): bóng hộp thoại phủ lên đầu menu như bản CSS
        .child(hop(330., 410., 260., 0.).flex().items_start().justify_end().child(ThemeMenu::new()))
        .child(hop(10., 240., 290., 220.).child(dialog::backdrop().child(
            Dialog::new("Đóng 2 ứng dụng?").list(["Adobe Premiere Pro", "Adobe Photoshop"]).body("File chưa lưu sẽ được hỏi lưu.").width(258.),
        )))
        .child(hop(310., 240., 280., 160.).child(dialog::backdrop().child(
            Dialog::new("Buộc tắt?").body("Mất dữ liệu chưa lưu.").ok("Buộc tắt").danger(true).width(248.),
        )))
        // thanh đo âm + tốc độ sóng (nấc 3, bảng nổi đang mở; icon đứng ở khung đầu như ảnh chuẩn)
        .child(row(hop(10., 610., 290., 20.))
            .child(Vu::new(0.3))
            .child(Vu::new(0.7))
            .child(Vu::new(1.))
            .child(Vu::new(0.9).off(true))
            .child(Vu::new(0.6).bars(5)))
        .child(hop(568., 640., 22., 20.).child(WaveSpeed::new("song", 3).open(true).still(true)))
        .child(hop(10., 670., 280., 140.).child(WaveSpeed::new("song-inline", 3).inline().still(true)))
}

impl Render for Mau {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.man == "lcd" {
            return mau_lcd(cx);
        }
        if self.man == "widget" {
            return mau_widget(cx);
        }
        if let Some(st) = &self.home {
            let p = theme::theme(cx).css;
            let me = cx.entity();
            return div().size_full().bg(rgb(0xffffff)).child(
                div().size_full().border_1().border_color(p.line2).rounded(px(28.)).bg(p.bg).overflow_hidden().child(
                    Home::new(st.clone()).on_view(move |v, _, cx| {
                        me.update(cx, |m, cx| {
                            if let Some(h) = m.home.as_mut() { h.t.view = v; }
                            cx.notify();
                        });
                    }),
                ),
            );
        }
        if let Some(st) = &self.tray {
            // ngoài khung bo: trắng như trang Edge chụp chuẩn (app thật: cửa sổ trong suốt)
            // bấm ô chỉ số → đổi màn chấm (bấm lại ô đang chọn → về tốc độ ổ), như Tray.svelte setTrayView
            let me = cx.entity();
            return div().size_full().bg(rgb(0xffffff)).child(Tray::new(st.clone()).backdrop(rgb(0xffffff)).on_view(move |v, _, cx| {
                me.update(cx, |m, cx| {
                    if let Some(t) = m.tray.as_mut() {
                        t.view = v;
                    }
                    cx.notify();
                });
            }));
        }
        let p = theme::theme(cx).css;
        // khung .win: viền 1 line2, bo 28, nền bg; ngoài góc bo = nền body (bg)
        // ngoài góc bo: trắng như trang Edge chụp chuẩn (app thật: cửa sổ trong suốt)
        div().size_full().bg(rgb(0xffffff)).font_family(theme::FONT_UI).font_features(synk_ui::widgets::kern()).child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .border_1()
                .border_color(p.line2)
                .rounded(px(28.))
                .bg(p.bg)
                .overflow_hidden()
                .child(TitleBar::new(0).sub("trinh-duyet"))
                .child(div().flex_1()),
        )
    }
}

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}

fn main() {
    let w: f32 = arg("--w").and_then(|s| s.parse().ok()).unwrap_or(1100.);
    let h: f32 = arg("--h").and_then(|s| s.parse().ok()).unwrap_or(744.);
    let th = arg("--theme").and_then(|s| s.chars().next()).unwrap_or('b');
    let shot_path = arg("--shot").map(PathBuf::from);
    let man = arg("--man").unwrap_or_else(|| "main".into());
    gpui_kit::application().with_assets(synk_ui::icons::Assets).run(move |cx| {
        synk_ui::init(cx);
        theme::set_theme(th, cx);
        let bounds = Bounds { origin: point(px(40.), px(40.)), size: size(px(w), px(h)) };
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            is_resizable: true,
            window_background: WindowBackgroundAppearance::Opaque,
            ..Default::default()
        };
        let sp = shot_path.clone();
        gpui_kit::open_window(opts, cx, move |window, cx| {
            let tray = (man == "tray").then(|| tray_state(&arg("--state").expect("--man tray cần --state <json>")));
            let home = (man == "home").then(|| home_state(&arg("--state").expect("--man home cần --state <json>")));
            let v = cx.new(|_| Mau { man: man.clone(), tray, home });
            if std::env::var("SYNK_DO_CHU").is_ok() {
                // đo bề rộng chữ để so với Chrome (cây style chuẩn)
                for (t, sz, semi, fam) in [("Trang chủ", 13., true, synk_ui::theme::FONT_UI), ("Chụp", 13., true, synk_ui::theme::FONT_UI),
                    ("Dọn dẹp", 13., true, synk_ui::theme::FONT_UI), ("trinh-duyet", 11., false, synk_ui::theme::FONT_UI), ("v0.9.0", 10., false, synk_ui::theme::FONT_MONO)] {
                    let mut f = font(fam);
                    if semi { f.weight = FontWeight::SEMIBOLD; }
                    if std::env::var("SYNK_DO_CHU").as_deref() == Ok("kern") {
                        f.features = FontFeatures(std::sync::Arc::new(vec![("kern".into(), 1)]));
                    }
                    let run = TextRun { len: t.len(), font: f, color: black(), background_color: None, underline: None, strikethrough: None };
                    let l = window.text_system().shape_line(t.into(), px(sz), &[run], None);
                    println!("{t}: {:?}", l.width);
                }
            }
            if let Some(out) = sp {
                let hwnd = shot::hwnd_of(window);
                window
                    .spawn(cx, async move |cx| {
                        cx.background_executor().timer(Duration::from_millis(700)).await;
                        let r = hwnd.ok_or("không lấy được HWND".to_string()).and_then(|h| shot::capture(h, &out));
                        match r {
                            Ok((w, h)) => println!("đã chụp {w}×{h} → {}", out.display()),
                            Err(e) => eprintln!("chụp lỗi: {e}"),
                        }
                        let _ = cx.update(|_, cx| cx.quit());
                    })
                    .detach();
            }
            v
        })
        .detach_and_log_err(cx);
    });
}
