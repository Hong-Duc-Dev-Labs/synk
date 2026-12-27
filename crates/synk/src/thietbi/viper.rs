//! Razer Viper V3 Pro (DevMouse.svelte): Độ nhạy / Pin & nguồn / Tần số gửi.
//! Thật: DPI (− / + / đặt mức), sửa-thêm-bớt mức DPI, bật tắt nhiều mức, tần số gửi, pin, firmware.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::periph::razer;
use synk_ui::theme::{alpha, theme};
use synk_ui::widgets::controls::{pin, Btn, Toggle};

use super::ui::*;
use super::{live_get, mouse_write, upd, Tb};

const SC: [u32; 5] = [0xff453a, 0x30d158, 0x0a84ff, 0x64d2ff, 0xffd60a];
const L0: f32 = 4.605_17; // ln 100
const L1: f32 = 10.463_1; // ln 35000

fn to_frac(v: f32) -> f32 {
    ((v.ln() - L0) / (L1 - L0)).clamp(0., 1.)
}
fn from_frac(f: f32) -> u16 {
    let v = (L0 + f * (L1 - L0)).exp();
    ((v / 50.).round() * 50.).clamp(100., 35000.) as u16
}

fn hrs(h: f32) -> String {
    if h >= 48. {
        format!("{} ngày", (h / 24.).round())
    } else if h >= 1. {
        format!("{} giờ", h.round())
    } else {
        format!("{} phút", (h * 60.).round())
    }
}

pub fn sec(cx: &App, k: &str) -> Div {
    let tb = cx.global::<Tb>();
    let p = &theme(cx).css;
    let m = match &tb.mouse {
        Some(Ok(m)) => m,
        Some(Err(e)) => return card(cx).child(t(e.clone(), 12., p.bad)),
        None => return card(cx).child(t("Không thấy chuột (cắm đầu thu / dây rồi bấm ↻).", 12., p.t3)),
    };
    match k {
        "dpi" => dpi(cx, tb, m),
        "power" => power(cx, tb, m),
        _ => poll(cx, m),
    }
}

fn dpi(cx: &App, tb: &Tb, m: &razer::MouseInfo) -> Div {
    let p = &theme(cx).css;
    let mm = &tb.mau.mouse;
    let cur = m.dpi.map(|d| d.0).unwrap_or(0);
    let on = mm.stages_on;
    let right = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(lab(cx, "Các mức"))
        .child(Toggle::new("vp-stages-on", on).on_toggle(|v, _, cx| {
            toggle_stages(cx, v);
        }))
        .into_any_element();
    let mut c = card(cx).child(dh(cx, "gauge", "Độ nhạy (DPI)", Some(right)));
    // hàng DPI đang dùng
    c = c.child(
        inner(cx)
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(12.))
            .py(px(10.))
            .mb(px(12.))
            .child(Btn::new("vp-dn", "−").on_click(|_, _, cx| step(cx, -100)))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(mono(if cur > 0 { cur.to_string() } else { "—".into() }, 28., p.t1).font_weight(FontWeight::MEDIUM))
                    .child(t(format!("DPI đang dùng{}", if on { format!(" · mức {}", mm.stage_on) } else { String::new() }), 11., p.t3)),
            )
            .child(Btn::new("vp-up", "+").on_click(|_, _, cx| step(cx, 100))),
    );
    // các mức
    let mut st = div().flex().flex_col().gap(px(6.)).when(!on, |d| d.opacity(0.5));
    for (i, &s) in mm.stages.iter().enumerate() {
        let is_on = mm.stage_on == i + 1;
        let col = rgb(SC[i % 5]);
        let key = format!("vp-st{i}");
        let shown = live_get(cx, &key).map(|f| from_frac(f) as u32).unwrap_or(s as u32);
        let n = mm.stages.len();
        st = st.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(8.))
                .py(px(6.))
                .rounded(px(10.))
                .border_1()
                .border_color(if is_on { p.line2 } else { gpui_kit::transparent_black().into() })
                .when(is_on, |d| d.bg(p.s1))
                .child(
                    div()
                        .id(("vp-no", i))
                        .relative()
                        .size(px(26.))
                        .flex_none()
                        .rounded(px(13.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .bg(if is_on { p.ok } else { p.s3 })
                        .child(mono((i + 1).to_string(), 12., if is_on { ink() } else { p.t2 }).font_weight(FontWeight::MEDIUM))
                        .child(div().absolute().top(px(2.)).left(px(10.5)).size(px(5.)).rounded(px(3.)).bg(col))
                        .on_click(move |_, _, cx| use_stage(cx, i, s)),
                )
                .child(div().w(px(52.)).flex_none().child(mono(shown.to_string(), 13., p.t1).font_weight(FontWeight::MEDIUM)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            Track::new(key.clone(), live_get(cx, &key).unwrap_or_else(|| to_frac(s as f32)))
                                .color(col)
                                .on_change({
                                    let key = key.clone();
                                    move |f, _, cx| upd(cx, |tb| drop(tb.mau.ui.live.insert(key.clone(), f)))
                                })
                                .on_commit({
                                    let key = key.clone();
                                    move |_, cx| {
                                        let f = cx.global_mut::<Tb>().mau.ui.live.remove(&key);
                                        if let Some(f) = f {
                                            set_stage(cx, i, from_frac(f));
                                        }
                                    }
                                }),
                        )
                        .child(
                            div().relative().h(px(12.)).mx(px(7.)).children([100u32, 400, 800, 1600, 3200, 6400, 12800, 35000].map(|tk| {
                                div()
                                    .absolute()
                                    .left(relative(to_frac(tk as f32)))
                                    .ml(px(-15.))
                                    .w(px(30.))
                                    .flex()
                                    .justify_center()
                                    .child(mono(if tk >= 1000 { format!("{}k", tk as f32 / 1000.).replace(".0k", "k") } else { tk.to_string() }, 9.5, p.t3))
                            })),
                        ),
                )
                .child(
                    div()
                        .id(("vp-x", i))
                        .p(px(4.))
                        .rounded(px(6.))
                        .flex_none()
                        .cursor_pointer()
                        .opacity(if n <= 1 { 0.3 } else { 1. })
                        .hover(|s| s.bg(p.s3))
                        .child(t("×", 14., p.t3))
                        .on_click(move |_, _, cx| {
                            let mut changed = false;
                            upd(cx, |tb| {
                                if tb.mau.mouse.stages.len() > 1 {
                                    tb.mau.mouse.stages.remove(i);
                                    if i < tb.mau.mouse.stage_ids.len() {
                                        tb.mau.mouse.stage_ids.remove(i);
                                    }
                                    if tb.mau.mouse.stage_on > tb.mau.mouse.stages.len() {
                                        tb.mau.mouse.stage_on = tb.mau.mouse.stages.len();
                                    }
                                    changed = true;
                                }
                            });
                            if changed {
                                push_stages(cx, format!("Bớt mức DPI {}", i + 1));
                            }
                        }),
                ),
        );
    }
    if mm.stages.len() < 5 {
        st = st.child(
            div().id("vp-add").self_start().mt(px(4.)).ml(px(8.)).cursor_pointer().child(t("+ Thêm mức", 12., p.ok)).on_click(|_, _, cx| {
                let mut v = 800u16;
                upd(cx, |tb| {
                    v = tb.mau.mouse.stages.last().copied().unwrap_or(800).saturating_mul(2).min(35000);
                    let id = (1..=5u8).find(|x| !tb.mau.mouse.stage_ids.contains(x)).unwrap_or((tb.mau.mouse.stages.len() + 1) as u8);
                    tb.mau.mouse.stages.push(v);
                    tb.mau.mouse.stage_ids.push(id);
                });
                push_stages(cx, format!("Thêm mức DPI {v}"));
            }),
        );
    }
    c = c.child(st);
    c.child(hint(cx, "drag", "Kéo núm để đổi — thả ra mới áp. Bấm số mức để dùng. Sửa / thêm / bớt mức và công tắc nhiều mức ghi thật vào bộ nhớ chuột.", false))
}

fn power(cx: &App, tb: &Tb, m: &razer::MouseInfo) -> Div {
    let p = &theme(cx).css;
    let wired = tb.mouse_pid == Some(0x00C0);
    let right = lab(cx, if wired { "đang cắm dây" } else { "không dây" }).into_any_element();
    let mut c = card(cx).child(dh(cx, "power", "Pin & nguồn điện", Some(right)));
    if let Some(b) = m.battery {
        let ch = m.charging == Some(true);
        let (txt, tone): (&str, Option<Rgba>) = if ch {
            (if b >= 100 { "Đã sạc đầy" } else { "Đang sạc" }, None)
        } else if b <= 15 {
            ("Pin yếu — cắm sạc sớm", Some(p.bad))
        } else if b <= 35 {
            ("Pin còn ít", Some(p.warn))
        } else {
            ("Pin tốt", None)
        };
        let hist = &tb.mau.ui.bat_hist;
        let spark: Vec<(f32, f32)> = if hist.len() >= 2 {
            let t0 = hist[0].0;
            let span = hist.last().unwrap().0.duration_since(t0).as_secs_f32().max(1.);
            hist.iter().map(|(t, pc)| (t.duration_since(t0).as_secs_f32() / span, 0.05 + 0.9 * (1. - *pc as f32 / 100.))).collect()
        } else {
            vec![]
        };
        c = c.child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(12.))
                .py(px(10.))
                .rounded(px(10.))
                .border_1()
                .border_color(tone.map(|t| alpha(t, 0.5)).unwrap_or(p.line))
                .bg(tone.map(|t| mix(p.s1, t, 0.08)).unwrap_or(p.s1))
                .child(pin(cx, b, ch, 24.))
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(mono(format!("{b} %"), 17., p.t1).font_weight(FontWeight::MEDIUM))
                        .child(t(txt, 11.5, tone.unwrap_or(p.t2))),
                )
                .when(!spark.is_empty(), |d| d.child(div().flex_1().min_w(px(60.)).h(px(36.)).child(polyline(spark, tone.unwrap_or(p.ok), 1.6)))),
        );
        // hao pin từ các lần đọc
        let hist = &tb.mau.ui.bat_hist;
        let dr = (hist.len() >= 3 && !ch).then(|| {
            let (t0, p0) = hist[0];
            let (t1, p1) = *hist.last().unwrap();
            let hours = t1.duration_since(t0).as_secs_f32() / 3600.;
            (hours, p0 as f32 - p1 as f32)
        });
        match dr {
            Some((hours, lost)) if hours >= 0.5 && lost > 0. => {
                let rate = lost / hours;
                let cell = |k: &str, v: String, u: &str| {
                    div().flex_1().flex().flex_col().px(px(10.)).py(px(6.)).rounded(px(10.)).bg(p.s1).child(t(k.to_string(), 11., p.t3)).child(
                        div().flex().items_baseline().gap(px(2.)).child(mono(v, 15., p.t1).font_weight(FontWeight::MEDIUM)).child(t(u.to_string(), 11., p.t2)),
                    )
                };
                c = c
                    .child(div().flex().gap(px(8.)).mt(px(10.)).child(cell("Hao pin", format!("{rate:.1}"), " %/giờ")).child(cell("Còn khoảng", hrs(b as f32 / rate), "")).child(cell("Ở tần số", m.polling_hz.map(|h| h.to_string()).unwrap_or("—".into()), " Hz")))
                    .child(hint(cx, "info", format!("Tính từ {} lần đọc pin trong {} qua — dùng nhiều / tần số cao thì nhanh hết hơn.", hist.len(), hrs(hours)), false));
            }
            _ => {
                c = c.child(hint(cx, "info", if ch { "Đang sạc — chưa tính hao pin." } else { "Cần thêm vài lần đọc pin (bấm ↻) để tính hao pin." }, false));
            }
        }
    } else {
        c = c.child(t("Chuột chưa báo pin.", 12., p.t3));
    }
    c
}

fn poll(cx: &App, m: &razer::MouseInfo) -> Div {
    let p = &theme(cx).css;
    let hz = m.polling_hz;
    let items: Vec<String> = razer::POLLING.iter().rev().map(|p| p.0.to_string()).collect();
    let on = razer::POLLING.iter().rev().position(|q| Some(q.0) == hz).unwrap_or(usize::MAX);
    let h = hz.unwrap_or(1000);
    let hnt = if h >= 2000 { "Cần đầu thu HyperPolling hoặc cắm dây · hao pin nhanh hơn rõ" } else if h <= 500 { "Tiết kiệm pin, con trỏ kém mượt hơn" } else { "Cân bằng — mặc định" };
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            card(cx)
                .child(dh(cx, "pulse", "Tần số gửi", Some(lab(cx, "Hz").into_any_element())))
                .child(seg_wide(cx, "vp-poll", &items, on, |i, _, cx| {
                    let hz = razer::POLLING.iter().rev().nth(i).map(|p| p.0).unwrap_or(1000);
                    mouse_write(cx, format!("Đặt tần số gửi {hz} Hz"), move |m| m.set_polling_hz(hz));
                }))
                .child(hint(cx, if h >= 2000 { "warn" } else { "info" }, hnt, h >= 2000))
                .child(kr(cx, false).child(kl(cx, "chip", "Firmware")).child(mono(m.firmware.clone().unwrap_or("—".into()), 12., p.t1).font_weight(FontWeight::MEDIUM))),
        )
        .child(div().mx(px(4.)).child(t("Synapse đang chạy có thể ghi đè khi áp hồ sơ của nó — hồ sơ Synapse không nằm trong chuột.", 11., p.t3)))
}

fn step(cx: &mut App, d: i32) {
    mouse_write(cx, format!("DPI {d:+}"), move |m| {
        let cur = m.dpi().map(|d| d.0).unwrap_or(800) as i32;
        let v = (cur + d).clamp(razer::DPI_MIN as i32, razer::DPI_MAX as i32) as u16;
        m.set_dpi(v, v)
    });
}

fn use_stage(cx: &mut App, i: usize, dpi: u16) {
    upd(cx, |tb| tb.mau.mouse.stage_on = i + 1);
    mouse_write(cx, format!("Dùng mức {} ({dpi} DPI)", i + 1), move |m| m.set_dpi(dpi, dpi));
}

/// Ghi toàn bộ bảng mức DPI hiện tại xuống bộ nhớ chuột (`set_dpi_stages`, có đọc lại xác nhận).
const STAGES_KEY: &str = "viper_stages";

/// "mức đang dùng;400,800,1600"
fn save_stages(m: &super::mau::MouseM) {
    if m.seeded && m.stages.len() > 1 {
        let list = m.stages.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(",");
        synk_core::settings::set_setting(STAGES_KEY, &format!("{};{list}", m.stage_on));
    }
}
fn saved_stages() -> Option<(usize, Vec<u16>)> {
    parse_stages(&synk_core::settings::setting(STAGES_KEY)?)
}
fn parse_stages(v: &str) -> Option<(usize, Vec<u16>)> {
    let (on, list) = v.split_once(';')?;
    let st: Vec<u16> = list.split(',').filter_map(|x| x.trim().parse().ok()).filter(|d| (100..=35000).contains(d)).take(5).collect();
    (st.len() > 1).then(|| (on.trim().parse().unwrap_or(1).clamp(1, st.len()), st))
}

/// Tắt = chuột chỉ còn 1 mức trong bộ nhớ → nhớ các mức vào cài đặt để bật lại là có đủ.
fn toggle_stages(cx: &mut App, v: bool) {
    if v {
        let old = saved_stages();
        upd(cx, |tb| {
            let mm = &mut tb.mau.mouse;
            mm.stages_on = true;
            if let Some((on, st)) = old.filter(|_| mm.stages.len() < 2) {
                mm.stage_ids = (1..=st.len() as u8).collect();
                mm.stage_on = on;
                mm.stages = st;
            }
        });
    } else {
        save_stages(&cx.global::<Tb>().mau.mouse);
        upd(cx, |tb| tb.mau.mouse.stages_on = false);
    }
    push_stages(cx, if v { "Bật nhiều mức DPI" } else { "Tắt nhiều mức DPI" });
}

fn push_stages(cx: &mut App, what: impl Into<String>) {
    let tb = cx.global::<Tb>();
    if !matches!(tb.mouse, Some(Ok(_))) {
        return;
    }
    let mm = &tb.mau.mouse;
    let all: Vec<(u8, u16, u16)> = mm
        .stages
        .iter()
        .enumerate()
        .map(|(i, &v)| (mm.stage_ids.get(i).copied().unwrap_or((i + 1) as u8), v, v))
        .collect();
    if all.is_empty() {
        return;
    }
    let active_i = mm.stage_on.clamp(1, all.len()) - 1;
    let (active, stages) = if mm.stages_on { ((active_i + 1) as u8, all) } else { (1u8, vec![all[active_i]]) };
    let what = what.into();
    mouse_write(cx, what, move |m| m.set_dpi_stages(active, &stages));
}

/// Kéo xong thanh mức `i`: cập nhật cục bộ rồi ghi cả bảng mức xuống chuột.
fn set_stage(cx: &mut App, i: usize, v: u16) {
    upd(cx, |tb| {
        if let Some(s) = tb.mau.mouse.stages.get_mut(i) {
            *s = v;
        }
        while tb.mau.mouse.stage_ids.len() < tb.mau.mouse.stages.len() {
            let n = tb.mau.mouse.stage_ids.len() as u8 + 1;
            tb.mau.mouse.stage_ids.push(n);
        }
    });
    super::redraw(cx);
    push_stages(cx, format!("Mức {} = {v} DPI", i + 1));
}

// ---------------------------------------------------------------- 1.0.15: 1 trang gọn (DevMouse.svelte mới)
// Khung chính = ảnh chuột + DPI (mức thành hàng chip, 1 thanh kéo cho mức đang sửa) · hàng 3 ô: Pin · Tần số gửi · Nguồn.

/// mức đang sửa trên thanh kéo (lưu tạm trong `ui.live["vp-ei"]`); chưa chọn → mức đang dùng
fn edit_i(tb: &Tb) -> usize {
    let n = tb.mau.mouse.stages.len().max(1);
    tb.mau.ui.live.get("vp-ei").map(|f| *f as usize).unwrap_or(tb.mau.mouse.stage_on.saturating_sub(1)).min(n - 1)
}

pub fn page(cx: &App) -> Div {
    let tb = cx.global::<Tb>();
    let p = &theme(cx).css;
    let m = match &tb.mouse {
        Some(Ok(m)) => m,
        Some(Err(e)) => return card(cx).child(t(e.clone(), 12., p.bad)),
        None => return card(cx).child(t("Không thấy chuột (cắm đầu thu / dây rồi bấm ↻).", 12., p.t3)),
    };
    div().flex().flex_col().gap(px(10.)).child(hero(cx, tb, m)).child(row3(cx, tb, m))
}

fn hero(cx: &App, tb: &Tb, m: &razer::MouseInfo) -> Div {
    let p = &theme(cx).css;
    let mm = &tb.mau.mouse;
    let cur = m.dpi.map(|d| d.0).unwrap_or(0);
    let on = mm.stages_on;
    let wired = tb.mouse_pid == Some(0x00C0);
    let ei = edit_i(tb);
    // ảnh + pin
    let pic = div()
        .w(px(170.))
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(8.))
        .children(synk_ui::devimg::dev_card("viper", false).map(|im| img(im).w(px(150.)).h(px(150.)).object_fit(ObjectFit::Contain)))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .when_some(m.battery, |d, b| d.child(pin(cx, b, m.charging == Some(true), 12.)).child(mono(format!("{b}%"), 11., p.t3)))
                .child(mono(if wired { "· cắm dây" } else { "· không dây" }, 11., p.t3)),
        );
    let right = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(lab(cx, "Nút DPI dưới chuột"))
        .child(Toggle::new("vp-stages-on", on).on_toggle(|v, _, cx| {
            toggle_stages(cx, v);
        }))
        .into_any_element();
    let now = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .mb(px(10.))
        .child(Btn::new("vp-dn", "−").on_click(|_, _, cx| step(cx, -100)))
        .child(mono(if cur > 0 { cur.to_string() } else { "—".into() }, 30., p.t1).font_weight(FontWeight::MEDIUM))
        .child(div().flex_1().child(t(format!("DPI{}", if on { format!(" · mức {}", mm.stage_on) } else { String::new() }), 11., p.t3)))
        .child(Btn::new("vp-up", "+").on_click(|_, _, cx| step(cx, 100)));
    // hàng chip mức
    let key = format!("vp-st{ei}");
    let live_v = live_get(cx, &key).map(|f| from_frac(f) as u32);
    let mut chips = div().flex().flex_wrap().gap(px(6.)).mb(px(10.)).when(!on, |d| d.opacity(0.5));
    for (i, &s) in mm.stages.iter().enumerate() {
        let is_on = mm.stage_on == i + 1;
        let shown = if i == ei { live_v.unwrap_or(s as u32) } else { s as u32 };
        chips = chips.child(
            div()
                .id(("vp-chip", i))
                .h(px(30.))
                .flex()
                .items_center()
                .gap(px(6.))
                .pl(px(9.))
                .pr(px(11.))
                .rounded(px(999.))
                .border_1()
                .border_color(if is_on { gpui_kit::transparent_black().into() } else if i == ei { p.t3 } else { p.line })
                .bg(if is_on { p.ok } else { p.s1 })
                .cursor_pointer()
                .child(div().size(px(7.)).rounded(px(4.)).bg(rgb(SC[i % 5])))
                .child(mono((i + 1).to_string(), 10., if is_on { ink() } else { p.t3 }))
                .child(mono(shown.to_string(), 12.5, if is_on { ink() } else { p.t1 }).font_weight(FontWeight::MEDIUM))
                .on_click(move |_, _, cx| {
                    upd(cx, move |tb| drop(tb.mau.ui.live.insert("vp-ei".into(), i as f32)));
                    use_stage(cx, i, s);
                }),
        );
    }
    if mm.stages.len() < 5 {
        chips = chips.child(
            div()
                .id("vp-add")
                .size(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(999.))
                .border_1()
                .border_color(p.line)
                .bg(p.s1)
                .cursor_pointer()
                .child(t("+", 15., p.ok))
                .on_click(|_, _, cx| {
                    let mut v = 800u16;
                    upd(cx, |tb| {
                        v = tb.mau.mouse.stages.last().copied().unwrap_or(800).saturating_mul(2).min(35000);
                        let id = (1..=5u8).find(|x| !tb.mau.mouse.stage_ids.contains(x)).unwrap_or((tb.mau.mouse.stages.len() + 1) as u8);
                        tb.mau.mouse.stages.push(v);
                        tb.mau.mouse.stage_ids.push(id);
                    });
                    push_stages(cx, format!("Thêm mức DPI {v}"));
                }),
        );
    }
    // thanh kéo cho mức đang sửa
    let s = mm.stages.get(ei).copied().unwrap_or(800);
    let col = rgb(SC[ei % 5]);
    let n = mm.stages.len();
    let edit = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(10.))
        .pt(px(8.))
        .pb(px(4.))
        .rounded(px(10.))
        .bg(p.s1)
        .child(t(format!("Mức {}", ei + 1), 11., p.t3).flex_none())
        .child(div().w(px(52.)).flex_none().child(mono(live_v.unwrap_or(s as u32).to_string(), 13., p.t1).font_weight(FontWeight::MEDIUM)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    Track::new(key.clone(), live_get(cx, &key).unwrap_or_else(|| to_frac(s as f32)))
                        .color(col)
                        .on_change({
                            let key = key.clone();
                            move |f, _, cx| upd(cx, |tb| drop(tb.mau.ui.live.insert(key.clone(), f)))
                        })
                        .on_commit({
                            let key = key.clone();
                            move |_, cx| {
                                let f = cx.global_mut::<Tb>().mau.ui.live.remove(&key);
                                if let Some(f) = f {
                                    set_stage(cx, ei, from_frac(f));
                                }
                            }
                        }),
                )
                .child(div().relative().h(px(12.)).mx(px(7.)).children([100u32, 400, 800, 1600, 3200, 6400, 12800, 35000].map(|tk| {
                    div()
                        .absolute()
                        .left(relative(to_frac(tk as f32)))
                        .ml(px(-15.))
                        .w(px(30.))
                        .flex()
                        .justify_center()
                        .child(mono(if tk >= 1000 { format!("{}k", tk as f32 / 1000.).replace(".0k", "k") } else { tk.to_string() }, 9.5, p.t3))
                }))),
        )
        .child(
            div()
                .id("vp-x")
                .p(px(4.))
                .rounded(px(6.))
                .flex_none()
                .cursor_pointer()
                .opacity(if n <= 1 { 0.3 } else { 1. })
                .hover(|s| s.bg(p.s3))
                .child(t("×", 14., p.t3))
                .on_click(move |_, _, cx| {
                    let mut changed = false;
                    upd(cx, move |tb| {
                        if tb.mau.mouse.stages.len() > 1 {
                            tb.mau.mouse.stages.remove(ei);
                            if ei < tb.mau.mouse.stage_ids.len() {
                                tb.mau.mouse.stage_ids.remove(ei);
                            }
                            if tb.mau.mouse.stage_on > tb.mau.mouse.stages.len() {
                                tb.mau.mouse.stage_on = tb.mau.mouse.stages.len();
                            }
                            tb.mau.ui.live.remove("vp-ei");
                            changed = true;
                        }
                    });
                    if changed {
                        push_stages(cx, format!("Bớt mức DPI {}", ei + 1));
                    }
                }),
        );
    card(cx)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(20.))
        .child(pic)
        .child(div().flex_1().min_w_0().flex().flex_col().child(dh(cx, "gauge", "Độ nhạy", Some(right))).child(now).child(chips).child(edit))
}

fn row3(cx: &App, tb: &Tb, m: &razer::MouseInfo) -> Div {
    let p = &theme(cx).css;
    let small = |ico: &str, title: &str, right: Option<AnyElement>| {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .mb(px(2.))
            .child(lin_ico(cx, ico))
            .child(bold(t(title.to_string(), 12.5, p.t1)))
            .child(div().flex_1())
            .children(right)
    };
    let cell = || card(cx).flex_1().min_w_0().flex().flex_col().gap(px(6.)).px(px(14.)).py(px(12.));
    // Pin
    let ch = m.charging == Some(true);
    let b = m.battery.unwrap_or(0);
    let (txt, tone): (&str, Option<Rgba>) = if m.battery.is_none() {
        ("Chuột chưa báo pin", None)
    } else if ch {
        (if b >= 100 { "Đã sạc đầy" } else { "Đang sạc" }, None)
    } else if b <= 15 {
        ("Pin yếu — cắm sạc sớm", Some(p.bad))
    } else if b <= 35 {
        ("Pin còn ít", Some(p.warn))
    } else {
        ("Pin tốt", None)
    };
    let hist = &tb.mau.ui.bat_hist;
    let sub = match (hist.len() >= 3 && !ch).then(|| {
        let (t0, p0) = hist[0];
        let (t1, p1) = *hist.last().unwrap();
        (t1.duration_since(t0).as_secs_f32() / 3600., p0 as f32 - p1 as f32)
    }) {
        Some((hours, lost)) if hours >= 0.5 && lost > 0. => format!("{:.1} %/giờ · còn ~{}", lost / hours, hrs(b as f32 / (lost / hours))),
        _ => if ch { "Đang sạc".into() } else { "Đang tính hao pin…".into() },
    };
    let pin_c = cell()
        .child(small("power", "Pin", None))
        .child(div().flex().items_center().gap(px(8.)).when_some(m.battery, |d, b| d.child(pin(cx, b, ch, 20.))).child(mono(m.battery.map(|b| format!("{b}%")).unwrap_or("—".into()), 20., p.t1).font_weight(FontWeight::MEDIUM)))
        .child(t(txt, 11.5, tone.unwrap_or(p.t2)))
        .child(t(sub, 10.5, p.t3));
    // Tần số gửi
    let hz = m.polling_hz;
    let items: Vec<String> = razer::POLLING.iter().rev().map(|p| if p.0 >= 1000 { format!("{}k", p.0 / 1000) } else { p.0.to_string() }).collect();
    let on = razer::POLLING.iter().rev().position(|q| Some(q.0) == hz).unwrap_or(usize::MAX);
    let h = hz.unwrap_or(1000);
    let hnt = if h >= 2000 { "Cần đầu thu HyperPolling / cắm dây · hao pin nhanh" } else if h <= 500 { "Tiết kiệm pin, kém mượt hơn" } else { "Cân bằng — mặc định" };
    let poll_c = cell()
        .child(small("pulse", "Tần số gửi", Some(lab(cx, "Hz").into_any_element())))
        .child(seg_wide(cx, "vp-poll", &items, on, |i, _, cx| {
            let hz = razer::POLLING.iter().rev().nth(i).map(|p| p.0).unwrap_or(1000);
            mouse_write(cx, format!("Đặt tần số gửi {hz} Hz"), move |m| m.set_polling_hz(hz));
        }))
        .child(t(hnt, 10.5, if h >= 2000 { p.warn } else { p.t3 }));
    // Nguồn
    let fw = m.firmware.clone().unwrap_or("—".into());
    let row = |label: &str, el: Div| div().flex().items_center().gap(px(8.)).child(t(label.to_string(), 11.5, p.t2).w(px(72.)).flex_none()).child(el.flex_1().min_w_0());
    let pow_c = cell()
        .child(small("info", "Kết nối", Some(mono(format!("fw {fw}"), 11., p.t3).into_any_element())))
        .child(row("Kết nối", t(if tb.mouse_pid == Some(0x00C0) { "Cắm dây" } else { "Không dây" }, 11.5, p.t1)))
        .child(t("Giờ ngủ và mức tiết kiệm pin chỉnh trong Razer Synapse.", 10.5, p.t3));
    div().flex().gap(px(10.)).items_stretch().child(pin_c).child(poll_c).child(pow_c)
}

fn lin_ico(cx: &App, ico: &str) -> impl IntoElement {
    synk_ui::icons::lin(ico, 14., theme(cx).css.t2)
}

#[cfg(test)]
mod tests {
    use super::parse_stages;

    #[::core::prelude::v1::test]
    fn nho_muc_dpi() {
        assert_eq!(parse_stages("2;400,800,1600"), Some((2, vec![400, 800, 1600])));
        assert_eq!(parse_stages("9;400,800"), Some((2, vec![400, 800])));
        assert_eq!(parse_stages("1;800"), None);
        assert_eq!(parse_stages("hong"), None);
    }
}
