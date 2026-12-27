//! Trang một ổ cắm ngoài (mock-ui DevSsd.svelte): dung lượng, tốc độ, sức khoẻ, nút Tháo và các mức báo riêng từng ổ.
//! Samsung T7 / T7 Shield có ảnh và thẻ riêng ở Trang chủ, khay; ổ khác dùng chung trang này.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::drive_stats::{self, Care};
use synk_core::drives::Drive;
use synk_core::{backup, eject, fonts, settings};
use synk_ui::icons::{layered, lin};
use synk_ui::screens::home::{human_bytes, DevCard, DevQuick, DriveBtn};
use synk_ui::screens::tray::Phase;
use synk_ui::theme::theme;

use super::ui::{bold, card, dh, hex, hint, inner, mono, t, Btn, Toggle, Track};
use super::{drive_name, gb_text, redraw};
use crate::model::{model, Model};

/// "t7s" · "t7" nếu là ổ Samsung có ảnh.
pub fn kind(product: &str, label: &str) -> Option<&'static str> {
    let s = format!("{product} {label}").to_uppercase();
    if s.contains("T7 SHIELD") {
        Some("t7s")
    } else if s.split(|c: char| !c.is_alphanumeric()).any(|w| w == "T7") {
        Some("t7")
    } else {
        None
    }
}

/// Tên gọi: người dùng đặt → tên dòng ổ kèm cỡ → nhãn ổ.
pub fn name(d: &Drive) -> String {
    let nick = drive_stats::profile(&drive_stats::drive_key(d)).name;
    if !nick.is_empty() {
        return nick;
    }
    match kind(&d.product, &d.label) {
        Some(k) => format!("{} {}", if k == "t7s" { "T7 Shield" } else { "T7" }, size_text(d.total)),
        None => drive_name(d),
    }
}

/// Cỡ ghi trên vỏ ổ (hệ 1000): 4.000.752.599.040 byte → "4 TB".
fn size_text(total: u64) -> String {
    let gb = total as f64 / 1e9;
    if gb >= 950. {
        format!("{:.0} TB", gb / 1000.)
    } else {
        format!("{:.0} GB", (gb / 10.).round() * 10.)
    }
}

fn used_pct(d: &Drive) -> u8 {
    if d.total == 0 {
        return 0;
    }
    (d.total.saturating_sub(d.free) as f64 / d.total as f64 * 100.).round() as u8
}

/// Nút đang đúng với ổ `l`: theo dõi, đang chạy, chờ ổ khác hay nối lại. Ổ đang theo dõi không có nút:
/// tháo chỉ bằng nút trượt (một lần bấm nhầm không tháo được ổ).
fn button(m: &Model, l: char) -> Option<DriveBtn> {
    let mine = m.ej.letter == Some(l);
    Some(match m.st.phase {
        Phase::Live if m.ej.cleaning && m.target == Some(l) => DriveBtn::Busy,
        Phase::Live if m.target == Some(l) => return None,
        Phase::Live => DriveBtn::Pick,
        Phase::Done if mine => DriveBtn::Reconnect,
        _ if mine => DriveBtn::Busy,
        _ => DriveBtn::Wait,
    })
}

fn temp(m: &Model, d: &Drive) -> Option<i32> {
    smart(m, d).and_then(|s| s.temp_c)
}
fn smart(m: &Model, d: &Drive) -> Option<drive_stats::SmartInfo> {
    m.smart.clone().filter(|_| m.target == Some(d.letter)).or_else(|| drive_stats::smart(&drive_stats::drive_key(d)))
}

/// Số liệu vẽ icon: (% đầy, nhiệt nếu đọc được, mức báo đầy, mức báo nóng).
pub fn gauge(m: &Model, d: &Drive) -> (u8, Option<i32>, u8, i32) {
    let c = drive_stats::care(&drive_stats::drive_key(d));
    (used_pct(d), temp(m, d), c.full, c.hot)
}

/// Dòng trạng thái ngắn + có cần chú ý không.
pub fn status(m: &Model, d: &Drive) -> (String, bool) {
    let c = drive_stats::care(&drive_stats::drive_key(d));
    if let Some(t) = temp(m, d).filter(|t| *t >= c.hot) {
        return (format!("{t} °C"), true);
    }
    let u = used_pct(d);
    (format!("{u}% đầy"), u >= c.full)
}

/// Thẻ Trang chủ / khay cho ổ T7 đang cắm, và ổ T7 vừa tháo còn cắm cáp (nút Nối lại).
pub fn cards(m: &Model) -> Vec<DevCard> {
    let make = |k: &str, l: char, name: String, status: String, low: bool| DevCard {
        id: format!("{k}:{l}").into(),
        name: name.into(),
        brand: "Samsung".into(),
        status: status.into(),
        battery: None,
        led: None,
        low,
        quick: button(m, l).map_or(DevQuick::None, |b| DevQuick::Drive(l, b)),
        gauge: None,
    };
    let mut v: Vec<DevCard> = synk_core::drives::storage(&m.drives)
        .iter()
        .filter_map(|d| {
            let k = kind(&d.product, &d.label)?;
            let (s, low) = status(m, d);
            Some(DevCard { gauge: Some(gauge(m, d)), ..make(k, d.letter, name(d), s, low) })
        })
        .collect();
    if let (true, Some(l)) = (m.st.phase != Phase::Live, m.ej.letter) {
        if !m.drives.iter().any(|d| d.letter == l) {
            if let Some(k) = kind(&m.ej.name, "") {
                let s = if m.st.phase == Phase::Done { "đã ngắt" } else { "đang chạy" };
                v.push(make(k, l, m.ej.name.clone(), s.into(), false));
            }
        }
    }
    v
}

/// Ổ vừa cắm: mở trong Explorer nếu người dùng bật cho ổ đó.
pub fn plugged(d: &Drive) {
    if drive_stats::care(&drive_stats::drive_key(d)).open {
        crate::sys::log(format!("cam o {}: mo thu muc", d.letter));
        let _ = std::process::Command::new("explorer.exe").arg(format!("{}:\\", d.letter)).spawn();
    }
}

fn set(cx: &mut App, key: &str, f: impl FnOnce(&mut Care)) {
    let mut c = drive_stats::care(key);
    f(&mut c);
    drive_stats::set_care(key, c);
    redraw(cx);
}

/// Hàng `.ln`: tên + mô tả bên trái, nút bên phải.
fn ln(cx: &App, first: bool, ico: Option<&str>, name: &str, sub: &str, ctl: impl IntoElement) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .min_h(px(44.))
        .py(px(5.))
        .when(!first, |d| d.border_t_1().border_color(p.line))
        .when_some(ico, |d, i| d.child(lin(i, 14., p.t2)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(bold(t(name.to_string(), 11., p.t1)))
                .when(!sub.is_empty(), |d| d.child(t(sub.to_string(), 10., p.t3))),
        )
        .child(ctl)
}

fn big(cx: &App, k: &str, v: String, unit: &str, warn: bool) -> Div {
    let p = &theme(cx).css;
    inner(cx)
        .flex_1()
        .min_w_0()
        .px(px(10.))
        .py(px(7.))
        .child(t(k.to_string(), 10., p.t3))
        .child(div().flex().items_baseline().gap(px(4.)).child(mono(v, 15., if warn { p.warn } else { p.t1 })).child(t(unit.to_string(), 10., p.t3)))
}

pub fn page(cx: &App, d: &Drive, window: &Window) -> Div {
    let p = &theme(cx).css;
    let m = model(cx);
    let l = d.letter;
    let key = drive_stats::drive_key(d);
    let prof = drive_stats::profile(&key);
    let care = drive_stats::care(&key);
    let color = hex(&prof.color);
    let on = m.target == Some(l);
    let used = used_pct(d);
    let sm = smart(m, d);
    let io = m.drive_stats.iter().find(|s| s.letter == l);
    let mb = |b: f64| format!("{:.0}", b / (1024. * 1024.));
    let dash = || "—".to_string();
    let brand = if d.vendor.trim().is_empty() { "Ổ cắm ngoài" } else { d.vendor.trim() };

    // ----- thẻ trên
    let picture = div()
        .w(px(150.))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(bold(t(name(d), 15., p.t1)))
        .child(t(format!("{brand} · {}", size_text(d.total)), 11., p.t3))
        .child(div().h(px(150.)).flex().items_center().justify_center().map(|e| {
            match kind(&d.product, &d.label).and_then(|k| synk_ui::devimg::dev_card(k, false)) {
                Some(im) => e.child(img(im).h(px(146.)).w(px(100.)).object_fit(ObjectFit::Contain)),
                None => e.child(layered("drive", 64., 64., &[("c0", p.t2), ("c1", p.ok)])),
            }
        }));
    let act: synk_ui::screens::home::OnDevAct = std::rc::Rc::new(|a, _, cx| {
        super::dev_act(cx, a);
    });
    let now = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(div().size(px(10.)).flex_none().rounded(px(5.)).bg(color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(mono(format!("{used}%"), 20., p.t1))
                .child(t(format!("còn trống {} · {l}: · {}", gb_text(d.free), if d.bus.is_empty() { "USB" } else { &d.bus }), 11., p.t3)),
        )
        .children(button(m, l).map(|b| b.view("drv-eject", l, 28., window, cx, Some(act))));
    let bar = div()
        .relative()
        .h(px(10.))
        .rounded(px(5.))
        .bg(p.line2)
        .overflow_hidden()
        .child(div().h_full().w(relative(used as f32 / 100.)).rounded(px(5.)).bg(if used >= care.full { p.warn } else { color }))
        .child(div().absolute().top_0().bottom_0().left(relative(care.full as f32 / 100.)).w(px(2.)).bg(p.t2));
    let tc = sm.as_ref().and_then(|s| s.temp_c);
    let stats = div()
        .flex()
        .gap(px(8.))
        .child(big(cx, "Đang ghi", io.map_or_else(dash, |s| mb(s.write)), "MB/s", false))
        .child(big(cx, "Đang đọc", io.map_or_else(dash, |s| mb(s.read)), "MB/s", false))
        .child(big(cx, "Nhiệt độ", tc.map_or_else(dash, |t| t.to_string()), "°C", tc.is_some_and(|t| t >= care.hot)))
        .child(big(cx, "Tuổi thọ còn", sm.as_ref().and_then(|s| s.wear_pct).map_or_else(dash, |w| 100u8.saturating_sub(w).to_string()), "%", false));
    let k2 = key.clone();
    let live = m.st.phase == Phase::Live;
    let follow = inner(cx).px(px(12.)).child(ln(
        cx,
        true,
        None,
        if on { "S.ynk đang theo dõi ổ này" } else { "Chưa theo dõi ổ này" },
        "Nút trượt, màn chấm và khay đi theo ổ được theo dõi",
        Btn::new("drv-follow", if on { "Đang theo dõi" } else { "Theo dõi ổ này" }).disabled(on || !live || key.is_empty()).on_click(move |_, _, cx| {
            drive_stats::select(&k2);
            redraw(cx);
        }),
    ));
    let held = if on && live { m.st.active } else { 0 };
    let top = card(cx).flex_row().gap(px(16.)).child(picture).child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(now)
            .child(bar)
            .when(held > 0, |e| e.child(t(format!("{held} app đang giữ ổ này. Trượt nút tháo ở Trang chủ, S.ynk sẽ dọn rồi tháo."), 11., p.warn)))
            .child(stats)
            .child(follow),
    );

    // ----- khi cắm và tháo
    let bk = backup::bk_state();
    let (f_on, r_on) = (fonts::enabled(), settings::setting("home_remind").as_deref() == Some("1"));
    let k3 = key.clone();
    let step = |id: &'static str, s: &'static str, by: i32| {
        Btn::new(id, s).ghost().disabled(!r_on).on_click(move |_, _, cx| {
            settings::shift_remind(by);
            redraw(cx);
        })
    };
    let auto = card(cx)
        .child(dh(cx, "power", "Khi cắm và tháo", None))
        .child(ln(
            cx,
            true,
            Some("font"),
            "Nạp font trên ổ",
            "Cắm vào là dùng được, tháo ra tự gỡ. Chung cho mọi ổ",
            Toggle::new("drv-font", f_on).on_toggle(|on, _, cx| {
                cx.background_executor().spawn(async move { fonts::fn_set(on, fonts::dir_name()) }).detach();
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(std::time::Duration::from_millis(150)).await;
                    cx.update(redraw);
                })
                .detach();
            }),
        ))
        .child(ln(
            cx,
            false,
            Some("backup"),
            "Sao lưu trước khi tháo",
            "Chép file mới, file đã sửa sang nơi lưu, giữ lại một bản cũ. Chung cho mọi ổ",
            Toggle::new("drv-bk", bk.on).on_toggle(move |on, _, cx| {
                backup::bk_set(on, bk.sources.clone(), bk.dest.clone());
                redraw(cx);
            }),
        ))
        .child(ln(
            cx,
            false,
            Some("folder"),
            "Mở thư mục khi cắm",
            "Mở ổ trong Explorer ngay khi nhận ổ này",
            Toggle::new("drv-open", care.open).on_toggle(move |on, _, cx| set(cx, &k3, |c| c.open = on)),
        ))
        .child(ln(
            cx,
            false,
            Some("clock"),
            "Nhắc tháo ổ cuối giờ",
            "Mở Trang chủ và hỏi tháo nếu ổ vẫn đang cắm",
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(step("rm-dn", "−", -15))
                .child(mono(settings::remind_at(), 11., if r_on { p.t1 } else { p.t3 }))
                .child(step("rm-up", "+", 15))
                .child(div().ml(px(6.)).child(Toggle::new("drv-remind", r_on).on_toggle(|on, _, cx| {
                    settings::set_setting("home_remind", if on { "1" } else { "0" });
                    redraw(cx);
                }))),
        ));

    // ----- tên và cảnh báo
    let mut dots = div().flex().gap(px(9.));
    for (i, c) in drive_stats::COLORS.iter().enumerate() {
        let (k, n, c2) = (key.clone(), prof.name.clone(), c.to_string());
        dots = dots.child(
            div()
                .id(("drv-c", i))
                .size(px(18.))
                .rounded(px(9.))
                .border_2()
                .border_color(if prof.color.eq_ignore_ascii_case(c) { p.t1 } else { p.s2 })
                .bg(hex(c))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    drive_stats::set_profile(&k, &n, &c2);
                    redraw(cx);
                }),
        );
    }
    let slide = |id: &str, v: f32, (lo, hi): (f32, f32), text: String, put: fn(&mut Care, f32)| {
        let k = key.clone();
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(Track::new(id.to_string(), (v - lo) / (hi - lo)).w(110.).on_change(move |f, _, cx| set(cx, &k, |c| put(c, (lo + f * (hi - lo)).round()))))
            .child(div().min_w(px(38.)).flex().justify_end().child(mono(text, 11., p.t1)))
    };
    let k4 = key.clone();
    let names = card(cx)
        .child(dh(cx, "gear", "Tên và cảnh báo", None))
        .child(ln(
            cx,
            true,
            None,
            "Tên gọi",
            &name(d),
            Btn::new("drv-name", "Đổi tên").disabled(key.is_empty()).on_click(move |_, _, cx| crate::chinh::edit_drive(cx, k4.clone())),
        ))
        .child(ln(cx, false, None, "Màu nhận biết", "", dots))
        .child(ln(cx, false, None, "Báo nóng từ", "", slide("drv-hot", care.hot as f32, (45., 70.), format!("{} °C", care.hot), |c, v| c.hot = v as i32)))
        .child(ln(cx, false, None, "Báo đầy từ", "", slide("drv-full", care.full as f32, (70., 98.), format!("{}%", care.full), |c, v| c.full = v as u8)));

    // ----- cách ghi và sức khoẻ
    let (pol, pol_sub) = match d.policy {
        Some(3) => ("An toàn", "Rút nhanh an toàn hơn"),
        Some(2) => ("Nhanh", "Ghi nhanh hơn, phải tháo trước khi rút"),
        _ => ("Không rõ", "Windows không báo cách ghi của ổ này"),
    };
    let (_, total, _) = drive_stats::usage(&key);
    let kv = |k: &str, v: String| div().w(relative(0.5)).flex().gap(px(8.)).py(px(3.)).child(t(k.to_string(), 11., p.t3)).child(mono(v, 11., p.t1));
    let health = card(cx)
        .child(dh(cx, "gauge", "Cách ghi và sức khoẻ", None))
        .child(ln(
            cx,
            true,
            None,
            &format!("Cách Windows ghi: {pol}"),
            pol_sub,
            Btn::new("drv-pol", "Đổi…").on_click(|_, _, _| {
                // Windows chỉ cho đổi trong Device Manager: ổ › Properties › Policies
                let sys = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
                let _ = std::process::Command::new("explorer.exe").arg(format!("{sys}\\System32\\devmgmt.msc")).spawn();
            }),
        ))
        .child(
            div()
                .flex()
                .flex_wrap()
                .pt(px(8.))
                .border_t_1()
                .border_color(p.line)
                .child(kv("Đã ghi", sm.as_ref().and_then(|s| s.written_bytes).map_or_else(dash, human_bytes)))
                .child(kv("Đã chạy", sm.as_ref().and_then(|s| s.power_on_hours).map_or_else(dash, |h| format!("{h} giờ"))))
                .child(kv("S.ynk đếm ghi", human_bytes(total.write)))
                .child(kv("Hệ tệp", if d.fs.is_empty() { dash() } else { d.fs.clone() })),
        )
        .when(sm.is_none(), |e| e.child(hint(cx, "info", "Chưa đọc được sức khoẻ ổ: cổng USB này cần S.ynk chạy quyền quản trị.", false)));

    div()
        .id("drv-scroll")
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(top)
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(10.))
                .child(auto.flex_1())
                .child(div().flex_1().min_w_0().flex().flex_col().gap(px(10.)).child(names).child(health)),
        )
        .map(|inner| div().flex_1().min_w_0().h_full().child(inner.size_full().overflow_y_scroll()))
}

/// Bấm nút của ổ ở Trang chủ, khay hay trang ổ.
pub fn act(cx: &mut App, l: char, b: DriveBtn) {
    match b {
        DriveBtn::Pick => {
            if let Some(d) = model(cx).drives.iter().find(|d| d.letter == l) {
                drive_stats::select(&drive_stats::drive_key(d));
                redraw(cx);
            }
        }
        DriveBtn::Reconnect => eject::ej_reconnect(),
        DriveBtn::Busy | DriveBtn::Wait => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{kind, size_text};

    #[test]
    fn t7_family_is_recognised() {
        assert_eq!(kind("PSSD T7 Shield", ""), Some("t7s"));
        assert_eq!(kind("PSSD T7", "Backup"), Some("t7"));
        assert_eq!(kind("Portable SSD", "T7"), Some("t7"));
        assert_eq!(kind("HT700 Disk", "DATA7"), None);
    }

    #[test]
    fn size_matches_the_box() {
        assert_eq!(size_text(4_000_752_599_040), "4 TB");
        assert_eq!(size_text(1_000_170_586_112), "1 TB");
        assert_eq!(size_text(500_070_000_000), "500 GB");
    }
}
