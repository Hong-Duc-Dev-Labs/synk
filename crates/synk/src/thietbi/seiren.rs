//! Razer Seiren V3 Chroma (DevMic.svelte): Micro / Đèn / Báo đỉnh / Núm & nút.
//! Thật: gain micro + tai nghe (âm lượng Windows), tắt tiếng. Mẫu: mọi thứ còn lại (chưa có giao thức HID của micro).

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_ui::theme::{alpha, theme};
use synk_ui::widgets::controls::{Seg, Toggle};

use super::mau::*;
use super::ui::*;
use super::{demo_slider, live_get, seiren, seiren_head, set_vol_pct, upd, Tb};

const N: usize = 14;
const OFF: u32 = 0x15171a;

fn rnd(t: f32, k: f32) -> f32 {
    let x = ((t * 997. + k * 131.) as u64).wrapping_mul(2654435761) % 1000;
    x as f32 / 1000.
}

fn hsl(h: f32, k: f32) -> Rgba {
    // s = 100 %, l = 50 % * k
    let (h, l) = (h.rem_euclid(360.) / 60., 0.5 * k);
    let c = 1. - (2. * l - 1.).abs();
    let x = c * (1. - (h % 2. - 1.).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    let m = l - c / 2.;
    Rgba { r: r + m, g: g + m, b: b + m, a: 1. }
}

fn scale(c: Rgba, k: f32) -> Rgba {
    Rgba { r: c.r * k, g: c.g * k, b: c.b * k, a: 1. }
}

/// mức tiếng thật 0…1 Windows đo ở mic Seiren (đã tính gain)
pub fn level(tb: &Tb) -> f32 {
    let Some(id) = seiren(tb).map(|e| e.id.clone()) else { return 0. };
    synk_core::periph::audio::monitor().iter().find(|d| d.id == id).map_or(0., |d| if d.muted { 0. } else { d.peak.clamp(0., 1.) })
}

/// màu 14 đoạn đèn theo hiệu ứng (bản vẽ lại của vòng `tick` trong DevMic.svelte)
fn segs(tb: &Tb, muted: bool, gain: f32) -> [Rgba; N] {
    let l = &tb.mau.mic.light;
    let t = tb.mau.ui.t0.elapsed().as_secs_f32();
    let off = [rgb(OFF); N];
    if !l.on || (l.off_muted && muted) {
        return off;
    }
    let lvl = level(tb);
    if l.peak && lvl > 0. && 20. * lvl.log10() > l.peak_db as f32 {
        return [hex(l.peak_color); N];
    }
    if l.vol_ind {
        if let Some(u) = tb.mau.ui.vol_show_until {
            if std::time::Instant::now() < u {
                let n = (gain / 100. * N as f32).round() as usize;
                return std::array::from_fn(|i| if i < n { hex(l.vol_color) } else { rgb(OFF) });
            }
        }
    }
    let k = l.brightness as f32 / 100.;
    let sp = 0.35 + l.speed as f32 * 0.35;
    let dir = if l.dir_r { -1. } else { 1. };
    let (c1, c2) = (hex(&l.color), hex(&l.color2));
    std::array::from_fn(|i| {
        let fi = i as f32;
        match EFFECTS[l.effect] {
            "Static" => scale(c1, k),
            "Spectrum Cycling" => hsl(t * 60. * sp, k),
            "Wave" => hsl(t * 120. * sp + dir * fi * (360. / N as f32), k),
            "Wheel" => {
                let pos = ((t * sp * 0.6 * -dir).rem_euclid(1.)) * N as f32;
                let d = (fi - pos).abs().min(N as f32 - (fi - pos).abs());
                hsl(t * 40. + fi * 8., k * (1. - d / 4.).max(0.12))
            }
            "Tidal" => scale(mix(c1, c2, ((t * 2. * sp + dir * fi * 0.6).sin() + 1.) / 2.), k),
            "Starlight" => {
                let ph = (t * sp * 0.6 + rnd(0., fi) * 7.) % (6.5 - l.density as f32);
                let b = if ph < 1. { (ph * std::f32::consts::PI).sin() } else { 0. };
                scale(mix(rgb(0), if i % 2 == 1 { c2 } else { c1 }, b), k)
            }
            _ => {
                let f = 0.55 + 0.45 * rnd(t, fi) * (t * 3. * sp + fi).sin().abs();
                Rgba { r: k * f, g: k * f * (60. + 120. * f * rnd(t, fi + 50.)) / 255., b: k * f * 10. / 255., a: 1. }
            }
        }
    })
}

/// ảnh micro + đèn (1.0.15: quầng sáng mờ SAU micro + hắt xuống chân đế — thay mảng màu vuông đè lên lưới đèn,
/// GPUI không có blend "color" như web nên đè lên trông như miếng dán)
fn device(cx: &App, segs: &[Rgba; N], muted: bool, size: f32) -> Div {
    let off = segs.iter().all(|c| *c == rgb(OFF));
    let glow = |i: usize, a: f32| {
        let c = segs[i];
        BoxShadow { color: Hsla::from(Rgba { a, ..c }), offset: point(px(0.), px(0.)), blur_radius: px(size * 0.16), spread_radius: px(size * 0.03), inset: false }
    };
    let mut d = div().relative().size(px(size)).flex_none();
    if !off {
        // 3 đốm màu theo dải đèn (trái · giữa · phải) phía sau phần lưới
        for (k, (x, i)) in [(0.38, 1usize), (0.47, N / 2), (0.56, N - 2)].into_iter().enumerate() {
            d = d.child(
                div()
                    .absolute()
                    .left(relative(x))
                    .top(relative(0.14 + 0.03 * (k % 2) as f32))
                    .size(px(size * 0.07))
                    .rounded(px(size))
                    .bg(Rgba { a: 0.55, ..segs[i] })
                    .shadow(vec![glow(i, 0.6)]),
            );
        }
        // hắt sáng xuống mặt bàn
        d = d.child(
            div()
                .absolute()
                .left(relative(0.3))
                .bottom(relative(0.07))
                .w(relative(0.4))
                .h(px(size * 0.03))
                .rounded(px(size))
                .bg(Rgba { a: 0.25, ..segs[N / 2] })
                .shadow(vec![glow(N / 2, 0.35)]),
        );
    }
    d.children(synk_ui::devimg::dev_img("seiren").map(|im| img(im).absolute().top_0().left_0().size(px(size)).object_fit(ObjectFit::Contain)))
        .when(muted, |d| d.child(div().absolute().left(relative(0.44)).top(relative(0.096)).w(relative(0.12)).h(relative(0.024)).rounded(px(999.)).bg(theme(cx).css.bad)))
}

pub fn sec(cx: &App, k: &str) -> Div {
    let tb = cx.global::<Tb>();
    let p = &theme(cx).css;
    let Some(cap) = seiren(tb) else {
        return card(cx).child(t("Chưa thấy mic Seiren trong Windows.", 12., p.t3));
    };
    let gain_real = live_get(cx, "sr-gain").map(|f| f * 100.).unwrap_or(cap.volume * 100.);
    match k {
        "mic" => mic(cx, tb, cap.muted, gain_real),
        "light" => light(cx, tb, cap.muted, gain_real),
        "alert" => alert(cx, tb, gain_real),
        _ => knob(cx, tb),
    }
}

fn toggle_row(cx: &App, first: bool, ico: &str, name: &str, tip: &str, id: &'static str, on: bool, set: fn(&mut Mau, bool)) -> Div {
    kr(cx, first).child(kx(cx, ico, name, tip)).child(Toggle::new(id, on).on_toggle(move |v, _, cx| upd(cx, |tb| set(&mut tb.mau, v))))
}

fn mic(cx: &App, tb: &Tb, muted: bool, gain: f32) -> Div {
    let p = &theme(cx).css;
    let m = &tb.mau.mic;
    let lvl = level(tb);
    let db = if lvl > 0. { (20. * lvl.log10()).max(-60.) } else { -60. };
    let rate = ["44,1", "48", "96"][m.rate];
    let cap_id = seiren(tb).map(|e| e.id.clone()).unwrap_or_default();
    let head = seiren_head(tb);
    let head_v = live_get(cx, "sr-head").map(|f| f * 100.).or(head.map(|e| e.volume * 100.));
    let head_id = head.map(|e| e.id.clone());
    let pk = 10f32.powf(m.light.peak_db as f32 / 20.);
    let _ = muted;
    let mut c = card(cx)
        .child(dh(cx, "mic", "Micro", Some(mono(format!("{:.0} dB · {} kHz", db, rate), 11., p.t3).into_any_element())))
        // đồng hồ mức
        .child(
            div()
                .relative()
                .h(px(8.))
                .rounded(px(4.))
                .overflow_hidden()
                .mb(px(4.))
                .flex()
                .child(div().w(relative(0.65)).h_full().bg(p.ok))
                .child(div().w(relative(0.20)).h_full().bg(p.warn))
                .child(div().flex_1().h_full().bg(p.bad))
                .child(div().absolute().top_0().bottom_0().right_0().left(relative(lvl)).bg(rgb(0x1a1d22)))
                .child(div().absolute().top_0().bottom_0().left(relative(pk)).w(px(2.)).bg(p.bad)),
        )
        .child(
            kr(cx, false)
                .child(kl(cx, "mic", "Gain micro"))
                .child(sl(
                    cx,
                    "sr-gain",
                    gain / 100.,
                    Some(150.),
                    format!("{:.0}", gain),
                    |f, _, cx| upd(cx, |tb| drop(tb.mau.ui.live.insert("sr-gain".into(), f))),
                    {
                        let id = cap_id.clone();
                        move |_, cx| {
                            let f = cx.global_mut::<Tb>().mau.ui.live.remove("sr-gain");
                            if let Some(f) = f {
                                upd(cx, |tb| tb.mau.ui.vol_show_until = Some(std::time::Instant::now() + std::time::Duration::from_millis(1500)));
                                set_vol_pct(cx, id.clone(), (f * 100.).round() as i32, format!("Gain micro {}", (f * 100.).round()));
                            }
                        }
                    },
                )),
        );
    if let (Some(v), Some(hid)) = (head_v, head_id) {
        c = c.child(kr(cx, false).child(kl(cx, "speaker", "Tai nghe")).child(sl(
            cx,
            "sr-head",
            v / 100.,
            Some(150.),
            format!("{:.0}", v),
            |f, _, cx| upd(cx, |tb| drop(tb.mau.ui.live.insert("sr-head".into(), f))),
            move |_, cx| {
                let f = cx.global_mut::<Tb>().mau.ui.live.remove("sr-head");
                if let Some(f) = f {
                    set_vol_pct(cx, hid.clone(), (f * 100.).round() as i32, format!("Tai nghe {}", (f * 100.).round()));
                }
            },
        )));
    }
    c = c
        .child(kr(cx, false).child(kl(cx, "ring", "Nghe lại giọng")).child(demo_slider(cx, "sr-mon", (0., 100., 1.), m.monitor as f32, Some(150.), m.monitor.to_string(), |m, v| m.mic.monitor = v as i32)))
        .child(kr(cx, false).child(kl(cx, "pulse", "Tần số lấy mẫu")).child(Seg::new("sr-rate", ["44,1 kHz", "48 kHz", "96 kHz"], m.rate).on_pick(|i, _, cx| upd(cx, |tb| tb.mau.mic.rate = i))))
        .child(toggle_grid(cx, m));
    c
}

fn swatch(cx: &App, id: impl Into<ElementId>, color: &str, on: bool, sz: f32) -> Stateful<Div> {
    let p = &theme(cx).css;
    let c = hex(color);
    div().id(id).size(px(sz)).rounded(px(sz / 2.)).bg(c).cursor_pointer().border_2().border_color(if on { p.t1 } else { alpha(rgb(0xffffff), 0.18) })
}

fn light(cx: &App, tb: &Tb, muted: bool, gain: f32) -> Div {
    let p = &theme(cx).css;
    let l = &tb.mau.mic.light;
    let ui = &tb.mau.ui;
    let fx = EFFECTS[l.effect];
    let prm = fx_params(fx);
    let two = prm.contains("c2");
    let slot2 = ui.slot2 && two;
    let cur_col = if slot2 { l.color2.clone() } else { l.color.clone() };
    let sg = segs(tb, muted, gain);
    let caption = if muted { "đang tắt tiếng".to_string() } else if l.on { fx.to_string() } else { "đèn tắt".into() };
    let left = div().flex().flex_col().items_center().gap(px(8.)).w(px(230.)).flex_none().child(device(cx, &sg, muted, 220.)).child(mono(caption, 11., p.t3));
    let mut li = div().flex_1().min_w_0().flex().flex_col();
    li = li.child(dh(
        cx,
        "sparkle",
        "Đèn Chroma",
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(lab(cx, if l.on { "Bật" } else { "Tắt" }))
                .child(Toggle::new("sr-on", l.on).on_toggle(|v, _, cx| lupd(cx, |tb| tb.mau.mic.light.on = v)))
                .into_any_element(),
        ),
    ));
    let mut body = div().flex().flex_col().when(!l.on, |d| d.opacity(0.5));
    // hiệu ứng
    body = body.child(div().flex().flex_wrap().gap(px(5.)).mb(px(12.)).children(EFFECTS.iter().enumerate().map(|(i, f)| {
        chip(cx, ("sr-fx", i), *f, l.effect == i).on_click(move |_, _, cx| lupd(cx, |tb| tb.mau.mic.light.effect = i))
    })));
    if !prm.contains('c') {
        body = body.child(hint(cx, "info", format!("{fx} tự chạy theo dải màu cầu vồng — chọn màu bên dưới để chuyển sang màu tĩnh."), false).mb(px(8.)));
    }
    {
        let mut box_ = inner(cx).flex().flex_col().gap(px(8.)).px(px(12.)).py(px(10.)).mb(px(10.));
        if two {
            box_ = box_.child(div().flex().gap(px(6.)).child(slot_chip(cx, "sr-s1", "Màu chính", &l.color, !slot2, false)).child(slot_chip(cx, "sr-s2", "Màu phụ", &l.color2, slot2, true)));
        } else {
            box_ = box_.child(div().flex().gap(px(6.)).child(slot_chip(cx, "sr-s1", "Màu chính", &l.color, true, false)));
        }
        box_ = box_.child(div().flex().flex_wrap().items_center().gap(px(7.)).children(SWATCHES.iter().enumerate().map(|(i, c)| {
            let (c, cur) = (c.to_string(), cur_col.clone());
            let cc = c.clone();
            swatch(cx, ("sr-sw", i), &c, c.eq_ignore_ascii_case(&cur), 22.).on_click(move |_, _, cx| pick(cx, slot2, cc.clone()))
        })));
        if !ui.recent.is_empty() {
            box_ = box_.child(div().flex().items_center().gap(px(6.)).child(t("Gần đây", 10.5, p.t3)).children(ui.recent.iter().enumerate().map(|(i, c)| {
                let cc = c.clone();
                swatch(cx, ("sr-rc", i), c, false, 16.).on_click(move |_, _, cx| pick(cx, slot2, cc.clone()))
            })));
        }
        body = body.child(box_);
    }
    body = body.child(kr(cx, true).child(kl(cx, "sparkle", "Độ sáng")).child(demo_slider(cx, "sr-br", (0., 100., 1.), l.brightness as f32, Some(150.), format!("{}%", l.brightness), |m, v| m.mic.light.brightness = v as i32)));
    if prm.contains('s') {
        let names = ["", "rất chậm", "chậm", "vừa", "nhanh", "rất nhanh"];
        body = body.child(kr(cx, false).child(kl(cx, "gauge", "Tốc độ")).child(demo_slider(cx, "sr-sp", (1., 5., 1.), l.speed as f32, Some(150.), names[l.speed as usize], |m, v| m.mic.light.speed = v as i32)));
    }
    if prm.contains('n') {
        body = body.child(kr(cx, false).child(kl(cx, "dots", "Mật độ sao")).child(demo_slider(cx, "sr-dn", (1., 5., 1.), l.density as f32, Some(150.), format!("{}/5", l.density), |m, v| m.mic.light.density = v as i32)));
    }
    if prm.contains('d') {
        body = body.child(kr(cx, false).child(kl(cx, "repeat", "Hướng chạy")).child(Seg::new("sr-dir", ["← Trái", "Phải →"], l.dir_r as usize).on_pick(|i, _, cx| lupd(cx, |tb| tb.mau.mic.light.dir_r = i == 1))));
    }
    li = li.child(body);
    card(cx).flex_row().items_center().gap(px(22.)).child(left).child(li)
}

fn slot_chip(cx: &App, id: &'static str, name: &str, color: &str, on: bool, two: bool) -> Stateful<Div> {
    let p = &theme(cx).css;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(7.))
        .pl(px(5.))
        .pr(px(10.))
        .py(px(4.))
        .rounded(px(999.))
        .border_1()
        .border_color(if on { p.t2 } else { p.line })
        .cursor_pointer()
        .child(div().size(px(16.)).rounded(px(8.)).bg(hex(color)))
        .child(t(name.to_string(), 11.5, if on { p.t1 } else { p.t2 }))
        .on_click(move |_, _, cx| upd(cx, |tb| tb.mau.ui.slot2 = two))
}

fn pick(cx: &mut App, slot2: bool, c: String) {
    lupd(cx, |tb| {
        let l = &mut tb.mau.mic.light;
        if !fx_params(EFFECTS[l.effect]).contains('c') {
            l.effect = EFFECTS.iter().position(|e| *e == "Static").unwrap_or(l.effect);
        }
        if slot2 {
            l.color2 = c.clone();
        } else {
            l.color = c.clone();
        }
        let r = &mut tb.mau.ui.recent;
        r.retain(|x| *x != c);
        r.insert(0, c);
        r.truncate(6);
    });
}

fn cycle(cur: &str) -> &'static str {
    let i = SWATCHES.iter().position(|s| s.eq_ignore_ascii_case(cur)).map(|i| i + 1).unwrap_or(0);
    SWATCHES[i % SWATCHES.len()]
}

fn alert(cx: &App, tb: &Tb, _gain: f32) -> Div {
    let l = &tb.mau.mic.light;
    let with_dot = |ico: &str, name: &str, tip: &str, id: &'static str, col: &'static str, on: bool, dot: &'static str, set: fn(&mut Mau, bool), cyc: fn(&mut Mau)| {
        let _ = dot;
        kr(cx, false).child(kx(cx, ico, name, tip)).child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(swatch(cx, (id, 1usize), col, false, 20.).on_click(move |_, _, cx| upd(cx, |tb| cyc(&mut tb.mau))))
                .child(Toggle::new(id, on).on_toggle(move |v, _, cx| upd(cx, |tb| set(&mut tb.mau, v)))),
        )
    };
    let mut c = card(cx).child(dh(cx, "warn", "Báo đỉnh · nút trên micro", None));
    c = c.child(with_dot("warn", "Báo đỉnh", "Cả dải đèn đổi màu khi tiếng vượt ngưỡng", "sr-peak", l.peak_color, l.peak, "", |m, v| m.mic.light.peak = v, |m| m.mic.light.peak_color = cycle(m.mic.light.peak_color)).mt(px(0.)).pt(px(0.)).border_t_0());
    c = c.child(
        kr(cx, false)
            .when(!l.peak, |d| d.opacity(0.5))
            .child(kl(cx, "gauge", "Ngưỡng"))
            .child(demo_slider(cx, "sr-pdb", (-12., 0., 1.), l.peak_db as f32, Some(150.), format!("{} dB", l.peak_db), |m, v| m.mic.light.peak_db = v as i32)),
    );
    c = c.child(with_dot("layers", "Chỉ báo âm lượng", "Vặn núm / đổi gain: dải đèn hiện mức trong 1,5 giây", "sr-vol", l.vol_color, l.vol_ind, "", |m, v| m.mic.light.vol_ind = v, |m| m.mic.light.vol_color = cycle(m.mic.light.vol_color)));
    c = c.child(kr(cx, false).child(kl(cx, "mic", "Tắt đèn khi mic tắt tiếng")).child(Toggle::new("sr-offm", l.off_muted).on_toggle(|v, _, cx| upd(cx, |tb| tb.mau.mic.light.off_muted = v))));
    c.child(kr(cx, false).child(kl(cx, "power", "Tắt đèn khi tắt màn hình")).child(Toggle::new("sr-offd", l.off_display).on_toggle(|v, _, cx| upd(cx, |tb| tb.mau.mic.light.off_display = v))))
}

fn knob(cx: &App, tb: &Tb) -> Div {
    let m = &tb.mau.mic;
    card(cx)
        .child(dh(cx, "command", "Núm & nút trên micro", None))
        .child(kr(cx, true).child(kl(cx, "ring", "Núm vặn trước chỉnh")).child(Seg::new("sr-dial", ["Mic", "Tai nghe"], m.dial_head as usize).on_pick(|i, _, cx| upd(cx, |tb| tb.mau.mic.dial_head = i == 1))))
        .child(toggle_row(cx, false, "power", "Nút tắt tiếng đa năng", "Chạm 2 lần: đổi hiệu ứng đèn · 3 lần: bật/tắt gain nâng cao", "sr-multi", m.multi, |m, v| m.mic.multi = v))
}


// ---------------------------------------------------------------- 1.0.15: ghi đèn THẬT xuống micro (lệnh ma trận Razer 0x0F)

static GEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn rgb3(h: &str) -> [u8; 3] {
    let c = hex(h);
    [(c.r * 255.).round() as u8, (c.g * 255.).round() as u8, (c.b * 255.).round() as u8]
}

/// Trạng thái đèn trong giao diện → hiệu ứng phần cứng. Fire / Tidal / Wheel là hiệu ứng phần mềm của Synapse →
/// gần nhất: Fire = cam tĩnh, Tidal = thở 2 màu, Wheel = sóng.
fn hw_fx(l: &Light) -> (synk_core::periph::razer::LightFx, u8) {
    use synk_core::periph::razer::LightFx as F;
    let br = (l.brightness.clamp(0, 100) as f32 * 2.55).round() as u8;
    if !l.on {
        return (F::Off, br);
    }
    let sp = (60 - l.speed.clamp(1, 5) * 10) as u8; // 1 rất chậm … 5 rất nhanh → 50 … 10
    let fx = match EFFECTS[l.effect] {
        "Static" => F::Static(rgb3(&l.color)),
        "Spectrum Cycling" => F::Spectrum,
        "Wave" | "Wheel" => F::Wave(l.dir_r, sp),
        "Starlight" => F::Starlight(sp, rgb3(&l.color)),
        "Tidal" => F::Breath(rgb3(&l.color), Some(rgb3(&l.color2))),
        _ => F::Static([255, 90, 10]),
    };
    (fx, br)
}

/// Gửi đèn hiện tại xuống micro sau 250 ms không đổi nữa (kéo thanh trượt không dồn lệnh).
pub fn apply(cx: &mut App) {
    let g = GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(250)).await;
        if GEN.load(std::sync::atomic::Ordering::SeqCst) != g {
            return;
        }
        let _ = cx.update(|cx| {
            let (fx, br) = hw_fx(&cx.global::<Tb>().mau.mic.light);
            super::run(
                cx,
                "Ghi đèn Seiren",
                move || {
                    let m = synk_core::periph::razer::Mouse::open(0x056F)?;
                    m.set_light(fx).map_err(|e| e.to_string())?;
                    if fx != synk_core::periph::razer::LightFx::Off {
                        let _ = m.set_brightness(br);
                    }
                    Ok::<(), String>(())
                },
                move |r: Result<(), String>, tb| {
                    tb.msg = match r {
                        Ok(()) => "✓ Đã ghi đèn vào micro Seiren".into(),
                        Err(e) => format!("✗ Đèn Seiren: {e}"),
                    };
                    crate::sys::log(format!("thiet bi: {}", tb.msg));
                },
            );
        });
    })
    .detach();
}

/// upd + ghi đèn thật
fn lupd(cx: &mut App, f: impl FnOnce(&mut Tb)) {
    upd(cx, f);
    apply(cx);
}


/// 1.0.15: trang gọn (DevMic.svelte mới): khung đèn trên cùng; dưới chia 2 cột Micro | Báo đỉnh · nút trên micro.
pub fn page(cx: &App) -> Div {
    let tb = cx.global::<Tb>();
    let p = &theme(cx).css;
    let Some(cap) = seiren(tb) else {
        return card(cx).child(t("Chưa thấy mic Seiren trong Windows.", 12., p.t3));
    };
    let gain = live_get(cx, "sr-gain").map(|f| f * 100.).unwrap_or(cap.volume * 100.);
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(light(cx, tb, cap.muted, gain))
        .child(
            div()
                .flex()
                .gap(px(10.))
                .items_start()
                .child(mic(cx, tb, cap.muted, gain).flex_1().min_w_0())
                .child(alert(cx, tb, gain).child(knob_rows(cx, tb)).flex_1().min_w_0()),
        )
}

fn knob_rows(cx: &App, tb: &Tb) -> Div {
    let m = &tb.mau.mic;
    div()
        .flex()
        .flex_col()
        .child(kr(cx, false).child(kl(cx, "ring", "Núm vặn trước chỉnh")).child(Seg::new("sr-dial", ["Mic", "Tai nghe"], m.dial_head as usize).on_pick(|i, _, cx| upd(cx, |tb| tb.mau.mic.dial_head = i == 1))))
        .child(toggle_row(cx, false, "power", "Nút tắt tiếng đa năng", "Chạm 2 lần: đổi hiệu ứng đèn · 3 lần: bật/tắt gain nâng cao", "sr-multi", m.multi, |m, v| m.mic.multi = v))
}

/// 4 công tắc micro thành lưới 2×2 (bấm cả ô)
fn toggle_grid(cx: &App, m: &Mic) -> Div {
    let p = &theme(cx).css;
    let items: [(&str, &str, &str, &'static str, bool, fn(&mut Mau)); 4] = [
        ("filter", "Lọc tần thấp", "Cắt tiếng ù, rung bàn, quạt", "sr-hpf", m.hpf, |m| m.mic.hpf = !m.mic.hpf),
        ("gauge", "Gain nâng cao", "Tự giới hạn khi nói to", "sr-adv", m.adv_gain, |m| m.mic.adv_gain = !m.mic.adv_gain),
        ("speaker", "EQ giọng radio", "Giọng dày, ấm hơn", "sr-radio", m.radio, |m| m.mic.radio = !m.mic.radio),
        ("stack", "Cổng chặn ồn", "Tắt mic khi không nói", "sr-gate", m.gate, |m| m.mic.gate = !m.mic.gate),
    ];
    let tile = |(ico, name, tip, id, on, flip): (&str, &str, &str, &'static str, bool, fn(&mut Mau))| {
        div()
            .id(id)
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(10.))
            .bg(p.s1)
            .border_1()
            .border_color(if on { alpha(p.ok, 0.45) } else { p.line })
            .cursor_pointer()
            .hover(|s| s.border_color(p.line2))
            .child(synk_ui::icons::lin(ico, 13., p.t3))
            .child(div().flex_1().min_w_0().flex().flex_col().child(t(name.to_string(), 12., p.t1)).child(t(tip.to_string(), 10., p.t3).whitespace_nowrap().overflow_hidden().text_ellipsis()))
            .child(Toggle::new((id, 9usize), on))
            .on_click(move |_, _, cx| upd(cx, |tb| flip(&mut tb.mau)))
    };
    let [a, b, c, d] = items;
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .mt(px(10.))
        .child(div().flex().gap(px(6.)).child(tile(a)).child(tile(b)))
        .child(div().flex().gap(px(6.)).child(tile(c)).child(tile(d)))
}
