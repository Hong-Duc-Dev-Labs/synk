//! EPZ TP35 Pro (DevDac.svelte + Tp35Device.svelte + EqCurve.svelte): Máy / EQ / Mic / Bộ lọc DAC.
//! Thật: firmware, bộ lọc DAC (đọc + ghi), âm lượng Windows, EQ 10 băng, tiền khuếch đại, gain mic, ENC, cân bằng L/R
//! (các lệnh lọc/mic/ENC/cân bằng theo giao thức Walkplay — cần xác nhận thêm trên phần cứng TP35 Pro).
//! Mẫu: đèn trên máy, gain thấp/cao, Class-H/AB, Loudness — chỉ đổi trong bộ nhớ.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::periph::{tp35, tp35_eq::{flat_bands, EqBand, FilterType}};
use synk_ui::icons::lin;
use synk_ui::theme::{alpha, theme};
use synk_ui::widgets::controls::{Btn, Seg, Toggle};

use super::mau::*;
use super::ui::*;
use super::{
    audio_write, dac_set_balance, dac_set_denoise, dac_set_filter, dac_set_mic, eq_save_flash, eq_set_preamp, eq_write_bands, live_get, set_vol_pct, step_volume, tp35_ep, upd,
    Tb,
};

const H: f32 = 230.;
const PAD: f32 = 34.;
const TOP: f32 = 12.;
const BOT: f32 = H - 26.;
const G: f32 = 12.;
const PURPLE: u32 = 0xa68bff;

/// 1.0.29: TP35 bản thường (2FC6:F092) — không có kênh Walkplay HID (EQ/bộ lọc/mic), chỉ điều khiển âm lượng Windows.
pub fn plain_page(cx: &App) -> Div {
    let p = &theme(cx).css;
    let ep = tp35_ep(cx.global::<Tb>());
    let vol = match ep {
        Some(e) => {
            let v = live_get(cx, "tp-vol").map(|f| f * 100.).unwrap_or(e.volume * 100.);
            let id = e.id.clone();
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .child(Btn::new("tp-v-", "−").on_click(|_, _, cx| vol_step(cx, -0.02)))
                .child(
                    Track::new("tp-vol", v / 100.)
                        .on_change(|f, _, cx| upd(cx, |tb| drop(tb.mau.ui.live.insert("tp-vol".into(), f))))
                        .on_commit(move |_, cx| {
                            let f = cx.global_mut::<Tb>().mau.ui.live.remove("tp-vol");
                            if let Some(f) = f {
                                set_vol_pct(cx, id.clone(), (f * 100.).round() as i32, format!("Âm lượng TP35 {}%", (f * 100.).round()));
                            }
                        }),
                )
                .child(Btn::new("tp-v+", "+").on_click(|_, _, cx| vol_step(cx, 0.02)))
                .child(div().min_w(px(38.)).flex().justify_end().child(mono(format!("{:.0}%", v), 12., p.t1).font_weight(FontWeight::MEDIUM)))
        }
        None => t("không thấy loa TP35 trong Windows", 11., p.t3),
    };
    let note = div()
        .px(px(10.))
        .py(px(8.))
        .rounded(px(10.))
        .bg(alpha(p.warn, 0.09))
        .border_1()
        .border_color(alpha(p.warn, 0.28))
        .text_size(px(10.5))
        .line_height(px(15.))
        .text_color(p.warn)
        .child("Máy nhận EPZ TP35 (2FC6:F092) bản thường. Model này không mở kênh Walkplay HID nên S.ynk không chỉnh được EQ, bộ lọc DAC, tiền khuếch đại hay mic; chỉ điều khiển được âm lượng Windows của loa TP35. Cần EQ/PEQ thì phải dùng TP35 Pro (3302:43E6).");
    card(cx)
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(bold(t("EPZ TP35 · chỉ âm lượng", 14., p.t1)))
        .child(t("USB 2FC6:F092 · HID consumer control + loa, không có vendor HID 64 byte", 10.5, p.t3))
        .child(note)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .px(px(11.))
                .py(px(9.))
                .rounded(px(10.))
                .bg(p.s1)
                .border_1()
                .border_color(p.line)
                .child(div().flex().items_center().gap(px(6.)).child(lin("speaker", 13., p.t3)).child(t("Âm lượng Windows · loa TP35", 11., p.t3)))
                .child(vol),
        )
}

pub fn sec(cx: &App, k: &str) -> Div {
    let tb = cx.global::<Tb>();
    let p = &theme(cx).css;
    let d = match &tb.dac {
        Some(Ok(d)) => d,
        Some(Err(e)) => return card(cx).child(t(e.clone(), 12., p.bad)),
        None => return card(cx).child(t("Không thấy TP35 Pro (cắm lại rồi bấm ↻).", 12., p.t3)),
    };
    match k {
        "main" => main(cx, tb, d),
        "eq" => eq(cx, tb),
        "mic" => mic(cx, tb),
        _ => flt(cx, tb, d),
    }
}

/// 8 mã mẫu của hãng — tên mẫu trong thư viện (web) → (mã mẫu trong máy, tên hãng)
fn hw(name: &str) -> Option<(u8, &'static str)> {
    Some(match name {
        "Phẳng" => (1, "Standard"),
        "CS2" => (2, "CSGO"),
        "HiFi" => (3, "HiFi Music"),
        "VALORANT" => (4, "VALORANT"),
        "PUBG" => (5, "PUBG Mobile"),
        "Rạp phim" => (6, "Cinema"),
        "Delta Force" => (7, "Delta Force"),
        "Arena Breakout" => (8, "Arena Breakout"),
        _ => return None,
    })
}

fn fmt_rate(s: (u8, bool, f32, u8)) -> String {
    if s.1 {
        "DSD".into()
    } else {
        format!("{} kHz", s.2).replace('.', ",")
    }
}

fn fmt_f(f: i32) -> String {
    if f >= 1000 {
        if f % 1000 == 0 { format!("{}k", f / 1000) } else { format!("{:.1}k", f as f32 / 1000.) }
    } else {
        f.to_string()
    }
}

// ------------------------------------------------------------------ Máy

const SIMS: [(&str, (u8, bool, f32, u8)); 7] = [
    ("UAC 1.0", (1, false, 48., 16)),
    ("44,1", (2, false, 44.1, 16)),
    ("48", (2, false, 48., 24)),
    ("96", (2, false, 96., 24)),
    ("192", (2, false, 192., 24)),
    ("384", (2, false, 384., 32)),
    ("DSD256", (2, true, 11289.6, 1)),
];

fn vol_step(cx: &mut App, delta: f32) {
    let Some(id) = tp35_ep(cx.global::<Tb>()).map(|e| e.id.clone()) else { return };
    let what = if delta > 0. { "Vol+ TP35" } else { "Vol− TP35" };
    audio_write(cx, what.into(), move || step_volume(&id, delta));
}

/// đèn nháy: độ sáng theo thời gian (chu kỳ 1,6 s như web)
fn blink_k(tb: &Tb) -> f32 {
    let t = tb.mau.ui.t0.elapsed().as_secs_f32();
    0.08 + 0.92 * (0.5 + 0.5 * (t * std::f32::consts::TAU / 1.6).cos())
}

/// ảnh máy + đèn RGB ở con chip + 2 phím Vol± bấm được (Tp35Device.svelte)
fn device(cx: &App, tb: &Tb, color: Rgba, blink: bool, on: bool) -> Div {
    let p = &theme(cx).css;
    let (w, h) = (150., 150. * 833. / 442.);
    let k = if blink { blink_k(tb) } else { 1. };
    let key = |id: &'static str, top: f32, hh: f32, d: f32| {
        div()
            .id(id)
            .absolute()
            .left_0()
            .top(relative(top))
            .w(relative(0.08))
            .h(relative(hh))
            .rounded(px(4.))
            .cursor_pointer()
            .hover(|s| s.bg(alpha(rgb(0xffffff), 0.18)))
            .active(|s| s.bg(alpha(rgb(0xffffff), 0.35)))
            .on_click(move |_, _, cx| vol_step(cx, d))
    };
    let _ = p;
    div()
        .relative()
        .w(px(w))
        .h(px(h))
        .flex_none()
        .children(synk_ui::devimg::dev_img("tp35").map(|im| img(im).size_full().object_fit(ObjectFit::Contain)))
        .when(on, |d| {
            // quầng sáng + lõi trắng
            d.child(div().absolute().left(relative(0.518)).top(relative(0.257)).ml(px(-16.)).mt(px(-16.)).size(px(32.)).rounded(px(16.)).bg(alpha(color, 0.28 * k)))
                .child(div().absolute().left(relative(0.518)).top(relative(0.257)).ml(px(-7.)).mt(px(-7.)).size(px(14.)).rounded(px(7.)).bg(alpha(color, 0.85 * k)))
                .child(div().absolute().left(relative(0.518)).top(relative(0.257)).ml(px(-2.5)).mt(px(-2.5)).size(px(5.)).rounded(px(3.)).bg(alpha(rgb(0xffffff), k)))
        })
        .child(key("tp-vup", 0.216, 0.18, 0.02))
        .child(key("tp-vdn", 0.414, 0.168, -0.02))
}

fn main(cx: &App, tb: &Tb, info: &tp35::DacInfo) -> Div {
    let p = &theme(cx).css;
    let d = &tb.mau.dac;
    let (lk, lcol, lname, blink) = led_of(d.stream);
    let col = hex(lcol);
    let ep = tp35_ep(tb);
    // chấm đèn
    let k = if blink && d.led { blink_k(tb) } else { 1. };
    let dot = div()
        .relative()
        .size(px(22.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .when(d.led, |x| x.child(div().absolute().inset_0().rounded(px(11.)).bg(alpha(col, 0.22 * k))))
        .child(div().size(px(14.)).rounded(px(7.)).bg(if d.led { alpha(col, k) } else { rgb(0x3a3f46) }));
    let now = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .child(dot)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(mono(if d.stream.0 == 1 { "UAC 1.0".into() } else { fmt_rate(d.stream) }, 28., p.t1).font_weight(FontWeight::MEDIUM))
                .child(mono(
                    if d.stream.0 == 1 {
                        "chế độ tương thích · tối đa 96 kHz / 24-bit".to_string()
                    } else {
                        format!("{} · UAC 2.0", if d.stream.1 { "DSD gốc".to_string() } else { format!("PCM · {}-bit", d.stream.3) })
                    },
                    11.,
                    p.t3,
                )),
        )
        .child(div().flex_1())
        .child(
            div()
                .px(px(10.))
                .py(px(3.))
                .rounded(px(999.))
                .border_1()
                .border_color(alpha(col, 0.45))
                .bg(alpha(col, 0.10))
                .child(mono(if d.led { format!("Đèn {}", lname.to_lowercase()) } else { "Đèn đang tắt".into() }, 11., col).font_weight(FontWeight::MEDIUM)),
        );
    // 5 ô màu đèn
    let leds = div().flex().gap(px(6.)).children(LEDS.iter().map(|l| {
        let on = lk == l.k || (lk == "u1" && l.k == "r");
        let c = hex(l.color);
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(9.))
            .py(px(8.))
            .rounded(px(10.))
            .border_1()
            .border_color(if on { alpha(c, 0.6) } else { p.line })
            .bg(if on { mix(p.s1, c, 0.10) } else { p.s1 })
            .opacity(if on { 1. } else { 0.55 })
            .child(div().mb(px(3.)).size(px(9.)).rounded(px(5.)).bg(c))
            .child(bold(t(l.name, 11.5, p.t1)))
            .child(mono(l.label, 10., p.t3))
    }));
    // hàng điều khiển
    let boxc = |ico: &str, k: &str| div().flex().flex_col().gap(px(6.)).px(px(11.)).py(px(9.)).rounded(px(10.)).bg(p.s1).border_1().border_color(p.line).child(div().flex().items_center().gap(px(6.)).child(lin(ico, 13., p.t3)).child(t(k.to_string(), 11., p.t3)));
    let vol = match ep {
        Some(e) => {
            let v = live_get(cx, "tp-vol").map(|f| f * 100.).unwrap_or(e.volume * 100.);
            let id = e.id.clone();
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .child(Btn::new("tp-v-", "−").on_click(|_, _, cx| vol_step(cx, -0.02)))
                .child(
                    Track::new("tp-vol", v / 100.)
                        .on_change(|f, _, cx| upd(cx, |tb| drop(tb.mau.ui.live.insert("tp-vol".into(), f))))
                        .on_commit(move |_, cx| {
                            let f = cx.global_mut::<Tb>().mau.ui.live.remove("tp-vol");
                            if let Some(f) = f {
                                set_vol_pct(cx, id.clone(), (f * 100.).round() as i32, format!("Âm lượng TP35 {}%", (f * 100.).round()));
                            }
                        }),
                )
                .child(Btn::new("tp-v+", "+").on_click(|_, _, cx| vol_step(cx, 0.02)))
                .child(div().min_w(px(38.)).flex().justify_end().child(mono(format!("{:.0}%", v), 12., p.t1).font_weight(FontWeight::MEDIUM)))
        }
        None => t("không thấy loa TP35 trong Windows", 11., p.t3),
    };
    let ctl = div()
        .flex()
        .gap(px(10.))
        .child(boxc("speaker", "Âm lượng").flex_1().min_w_0().child(vol))
        .child(boxc("bolt", "Gain ra").flex_none().child(Seg::new("tp-gain", ["Thấp", "Cao"], d.gain_high as usize).on_pick(|i, _, cx| upd(cx, |tb| tb.mau.dac.gain_high = i == 1))))
        .child(boxc("sparkle", "Đèn trên máy").flex_none().child(Toggle::new("tp-led", d.led).on_toggle(|v, _, cx| upd(cx, |tb| tb.mau.dac.led = v))));
    // 1.0.18: Loudness — mục bật/tắt riêng (người dùng yêu cầu)
    let (ln, lb, lt) = LOUD[d.loud_lv.min(2)];
    let loud = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(11.))
        .py(px(9.))
        .rounded(px(10.))
        .bg(p.s1)
        .border_1()
        .border_color(if d.loud { alpha(p.ok, 0.4) } else { p.line })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(div().flex().items_center().gap(px(6.)).child(lin("speaker", 13., p.t3)).child(t("Loudness", 11., p.t3)).child(badge(cx, "Bản mẫu")))
                .child(
                    t(if d.loud { format!("+{lb} dB trầm · +{lt} dB bổng — nghe nhỏ vẫn đầy tiếng ({})", ln.to_lowercase()) } else { "Bù trầm và bổng khi nghe ở âm lượng nhỏ".into() }, 10.5, if d.loud { p.t2 } else { p.t3 })
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis(),
                ),
        )
        .child(div().when(!d.loud, |x| x.opacity(0.5)).child(Seg::new("tp-loud-lv", LOUD.map(|l| l.0), d.loud_lv.min(2)).on_pick(|i, _, cx| {
            upd(cx, |tb| {
                tb.mau.dac.loud_lv = i;
                tb.mau.dac.loud = true;
            })
        })))
        .child(Toggle::new("tp-loud", d.loud).on_toggle(|v, _, cx| upd(cx, |tb| tb.mau.dac.loud = v)));
    let out = |name: &str, sub: &str, gold: bool| {
        div()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(11.))
            .py(px(8.))
            .rounded(px(10.))
            .border_1()
            .border_dashed()
            .border_color(p.line2)
            .child(div().size(px(24.)).flex_none().rounded(px(12.)).bg(if gold { rgb(0xc9a24a) } else { rgb(0x1b1e22) }).flex().items_center().justify_center().child(div().size(px(16.)).rounded(px(8.)).bg(rgb(0x050607))))
            .child(div().flex().flex_col().child(t(name.to_string(), 12., p.t1)).child(mono(sub.to_string(), 10.5, p.t3)))
    };
    let fw = info.firmware.clone().unwrap_or_else(|| "—".into());
    let sim_on = SIMS.iter().position(|s| s.1 .0 == d.stream.0 && s.1 .1 == d.stream.1 && s.1 .2 == d.stream.2).unwrap_or(0);
    let hi = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(now)
        .child(leds)
        .child(ctl)
        .child(loud.mt(px(10.)))
        .child(div().flex().gap(px(8.)).child(out("3,5 mm", "đơn · 112 mW @ 32 Ω", false)).child(out("4,4 mm cân bằng", "262 mW @ 32 Ω · mạnh gấp ~2,3", true)))
        .child(hint(cx, "command", "Phím trên máy: Vol+ và Vol− bấm cùng lúc = đổi gain · giữ cả hai 1 giây = bật/tắt đèn · bấm phím trên hình = bấm trên máy (âm lượng thật).", false).mt(px(0.)))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(5.))
                .child(lin("pulse", 12., p.warn))
                .child(t("Luồng phát (bản mẫu — chưa đọc được từ máy):", 11., p.warn))
                .children(SIMS.iter().enumerate().map(|(i, (n, s))| {
                    let s = *s;
                    chip(cx, ("tp-sim", i), *n, i == sim_on).h(px(22.)).px(px(8.)).on_click(move |_, _, cx| upd(cx, |tb| tb.mau.dac.stream = s))
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(lin("chip", 12., p.t3))
                .child(mono(format!("EPZ · firmware {fw}{}{}", if fw == "1.7" { " (mới nhất)" } else { "" }, info.filter_id.map(|f| format!(" · máy báo bộ lọc mã {f}")).unwrap_or_default()), 11., p.t3)),
        );
    card(cx)
        .flex_row()
        .items_center()
        .gap(px(20.))
        .bg(if d.led { mix(p.s2, col, 0.06) } else { p.s2 })
        .child(div().w(px(200.)).flex_none().flex().justify_center().py(px(6.)).child(device(cx, tb, col, blink, d.led)))
        .child(hi)
}

// ------------------------------------------------------------------ EQ

fn band(freq: i32, gain: f32, q: f32, code: &str) -> EqBand {
    EqBand { freq: freq.clamp(1, 24000) as u16, gain, q, kind: FilterType::from_str_code(code).unwrap_or(FilterType::Peak) }
}

pub fn peak_db(f0: i32, g: f32, q: f32, ty: &str, f: f32) -> f32 {
    band(f0, g, q, ty).response_db(f)
}

fn current_eq(tb: &Tb) -> (Vec<EqBand>, u8) {
    let d = &tb.mau.dac;
    let id = hw(&d.preset).map_or(0, |(id, _)| id);
    (d.bands.iter().map(|&(f, g, q, ty)| band(f, g, q, ty)).collect(), id)
}

fn apply_current(cx: &mut App) {
    let tb = cx.global::<Tb>();
    if tb.mau.dac.eq_on && !tb.mau.ui.ab {
        let (bands, id) = current_eq(tb);
        let label = tb.mau.dac.preset.clone();
        eq_write_bands(cx, label, bands, id);
    }
}

fn bypass(cx: &mut App, held: bool) {
    if cx.global::<Tb>().mau.ui.ab == held {
        return;
    }
    upd(cx, |tb| tb.mau.ui.ab = held);
    if cx.global::<Tb>().mau.dac.eq_on {
        if held {
            eq_write_bands(cx, "A/B".into(), flat_bands().to_vec(), 0);
        } else {
            apply_current(cx);
        }
    }
}

/// tần số → 0…1 theo trục log 20 Hz–20 kHz
fn fx(f: f32) -> f32 {
    ((f.log10() - 20f32.log10()) / 3.).clamp(0., 1.)
}
fn xf(x: f32) -> f32 {
    10f32.powf(20f32.log10() + x.clamp(0., 1.) * 3.)
}
fn gy(db: f32) -> f32 {
    ((G - db) / (2. * G)).clamp(0., 1.)
}

/// các điểm EQ đang hiện (đang kéo thì lấy bản kéo)
fn cur_bands(tb: &Tb) -> Vec<(i32, f32, f32, &'static str)> {
    let d = &tb.mau.dac;
    match &tb.mau.ui.eq_live {
        Some(l) => d.bands.iter().zip(l).map(|(b, (f, g))| (*f, *g, b.2, b.3)).collect(),
        None => d.bands.clone(),
    }
}

pub(super) fn use_preset(cx: &mut App, i: usize) {
    let pr = &PRESETS[i];
    upd(cx, |tb| {
        let d = &mut tb.mau.dac;
        d.preset = pr.name.into();
        d.bands = EQ_F.iter().zip(pr.b).map(|(&f, g)| (f, g, 0.75, "PK")).collect();
        tb.mau.ui.eq_sel = usize::MAX;
    });
    apply_current(cx);
}

/// đường cong EQ kéo thả: ngang = tần số, dọc = mức; lăn chuột trên điểm = Q; nhấp đúp = về 0 dB
fn curve(cx: &App, tb: &Tb) -> (Div, f32) {
    let p = &theme(cx).css;
    let d = &tb.mau.dac;
    let bands = cur_bands(tb);
    let sel = tb.mau.ui.eq_sel;
    let on = d.eq_on && !tb.mau.ui.ab;
    let mut peak = 0f32;
    let pts: Vec<(f32, f32)> = (0..=160).map(|i| {
        let f = 20. * 1000f32.powf(i as f32 / 160.);
        let db = bands.iter().map(|b| peak_db(b.0, b.1, b.2, b.3, f)).sum::<f32>();
        peak = peak.max(db);
        (fx(f), gy(d.preamp + db))
    }).collect();
    let mut fill = pts.clone();
    fill.push((1., gy(0.)));
    fill.push((0., gy(0.)));
    let one: Vec<(f32, f32)> = bands.get(sel).map(|b| (0..=160).map(|i| {
        let f = 20. * 1000f32.powf(i as f32 / 160.);
        (fx(f), gy(peak_db(b.0, b.1, b.2, b.3, f).clamp(-G, G)))
    }).collect()).unwrap_or_default();
    let ok = p.ok;
    let nodes: Vec<(f32, f32)> = bands.iter().map(|b| (fx(b.0 as f32), gy(b.1))).collect();
    // lưới + đường + bắt chuột
    let nodes2 = nodes.clone();
    let paint = canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let (ox, oy, w, h) = (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height));
            let at = |x: f32, y: f32| point(px(ox + w * x), px(oy + h * y));
            let line = |window: &mut Window, a: Point<Pixels>, c: Point<Pixels>, col: Rgba| {
                let mut pb = stroke(1.);
                pb.move_to(a);
                pb.line_to(c);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, col);
                }
            };
            for g in [-12., -6., 0., 6., 12.] {
                line(window, at(0., gy(g)), at(1., gy(g)), alpha(rgb(0xffffff), if g == 0. { 0.18 } else { 0.06 }));
            }
            for f in EQ_F {
                line(window, at(fx(f as f32), 0.), at(fx(f as f32), 1.), alpha(rgb(0xffffff), 0.04));
            }
            let mut pb = PathBuilder::fill();
            pb.add_polygon(&fill.iter().map(|(x, y)| at(*x, *y)).collect::<Vec<_>>(), true);
            if let Ok(path) = pb.build() {
                window.paint_path(path, alpha(ok, 0.12));
            }
            if !one.is_empty() {
                let mut pb = stroke(1.3).dash_array(&[px(4.), px(3.)]);
                for (i, (x, y)) in one.iter().enumerate() {
                    if i == 0 { pb.move_to(at(*x, *y)) } else { pb.line_to(at(*x, *y)) }
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, alpha(rgb(0x8ff0ff), 0.8));
                }
            }
            let mut pb = stroke(2.);
            for (i, (x, y)) in pts.iter().enumerate() {
                if i == 0 { pb.move_to(at(*x, *y)) } else { pb.line_to(at(*x, *y)) }
            }
            if let Ok(path) = pb.build() {
                window.paint_path(path, ok);
            }
            // chuột
            let hit = {
                let nodes = nodes2.clone();
                move |pos: Point<Pixels>| -> Option<usize> {
                    nodes.iter().position(|(x, y)| {
                        let (nx, ny) = (ox + w * x, oy + h * y);
                        (f32::from(pos.x) - nx).hypot(f32::from(pos.y) - ny) <= 11.
                    })
                }
            };
            {
                let hit = hit.clone();
                window.on_mouse_event(move |e: &MouseDownEvent, ph, _, cx| {
                    if ph != DispatchPhase::Bubble || e.button != MouseButton::Left {
                        return;
                    }
                    let Some(i) = hit(e.position) else { return };
                    if e.click_count >= 2 {
                        upd(cx, |tb| {
                            if let Some(b) = tb.mau.dac.bands.get_mut(i) {
                                b.1 = 0.;
                            }
                            tb.mau.dac.preset = "Tuỳ chỉnh".into();
                        });
                        apply_current(cx);
                        return;
                    }
                    upd(cx, |tb| {
                        tb.mau.ui.eq_sel = i;
                        tb.mau.ui.eq_drag = Some(i);
                        tb.mau.ui.eq_live = Some(tb.mau.dac.bands.iter().map(|b| (b.0, b.1)).collect());
                    });
                });
            }
            window.on_mouse_event(move |e: &MouseMoveEvent, ph, _, cx| {
                if ph != DispatchPhase::Bubble || !e.dragging() {
                    return;
                }
                let Some(i) = cx.global::<Tb>().mau.ui.eq_drag else { return };
                let xr = (f32::from(e.position.x) - ox) / w.max(1.);
                let yr = (f32::from(e.position.y) - oy) / h.max(1.);
                upd(cx, |tb| {
                    if let Some(l) = &mut tb.mau.ui.eq_live {
                        let lo = if i > 0 { l[i - 1].0 as f32 * 1.12 } else { 20. };
                        let hi = if i + 1 < l.len() { l[i + 1].0 as f32 / 1.12 } else { 20000. };
                        l[i].0 = xf(xr).clamp(lo, hi.max(lo)).round() as i32;
                        l[i].1 = ((G - yr.clamp(0., 1.) * 2. * G) * 2.).round() / 2.;
                    }
                });
            });
            window.on_mouse_event(move |_: &MouseUpEvent, ph, _, cx| {
                if ph != DispatchPhase::Bubble || cx.global::<Tb>().mau.ui.eq_drag.is_none() {
                    return;
                }
                upd(cx, |tb| {
                    tb.mau.ui.eq_drag = None;
                    if let Some(l) = tb.mau.ui.eq_live.take() {
                        for (b, (f, g)) in tb.mau.dac.bands.iter_mut().zip(l) {
                            b.0 = f;
                            b.1 = g;
                        }
                        tb.mau.dac.preset = "Tuỳ chỉnh".into();
                    }
                });
                apply_current(cx);
            });
            window.on_mouse_event(move |e: &ScrollEvent, ph, _, cx| {
                if ph != DispatchPhase::Bubble {
                    return;
                }
                let Some(i) = hit(e.position) else { return };
                let dy = f32::from(e.delta.pixel_delta(px(20.)).y);
                if dy == 0. {
                    return;
                }
                cx.stop_propagation();
                upd(cx, |tb| {
                    if let Some(b) = tb.mau.dac.bands.get_mut(i) {
                        b.2 = ((b.2 * if dy > 0. { 1.15 } else { 1. / 1.15 }).clamp(0.3, 8.) * 100.).round() / 100.;
                    }
                    tb.mau.ui.eq_sel = i;
                    tb.mau.dac.preset = "Tuỳ chỉnh".into();
                });
                apply_current(cx);
            });
        },
    )
    .absolute()
    .size_full();
    // vùng vẽ (trừ lề trục)
    let mut plot = div().absolute().left(px(PAD)).right(px(14.)).top(px(TOP)).bottom(px(H - BOT)).child(paint);
    for (i, (x, y)) in nodes.iter().enumerate() {
        let s = i == sel;
        plot = plot.child(div().absolute().left(relative(*x)).top(relative(*y)).ml(px(-6.5)).mt(px(-6.5)).size(px(13.)).rounded(px(7.)).border_2().border_color(ok).bg(if s { ok } else { p.s2 }));
    }
    if let (Some(b), Some((x, y))) = (bands.get(sel), nodes.get(sel)) {
        plot = plot.child(
            div()
                .absolute()
                .left(relative(*x))
                .top(relative(*y))
                .ml(px(if *x < 0.2 { -12. } else if *x > 0.8 { -208. } else { -110. }))
                .mt(px(-28.))
                .w(px(220.))
                .flex()
                .map(|d| if *x < 0.2 { d.justify_start() } else if *x > 0.8 { d.justify_end() } else { d.justify_center() })
                .child(mono(format!("{} · {} Hz · {}{} dB · Q {}", b.3, fmt_f(b.0), if b.1 > 0. { "+" } else { "" }, b.1, b.2), 11., p.t1)),
        );
    }
    let mut wrap = div().relative().w_full().h(px(H)).rounded(px(10.)).bg(rgb(0x090a0e)).border_1().border_color(p.line).overflow_hidden().when(!on, |d| d.opacity(0.45));
    for g in [-12i32, -6, 0, 6, 12] {
        let y = TOP + gy(g as f32) * (BOT - TOP);
        wrap = wrap.child(div().absolute().left_0().w(px(PAD - 8.)).top(px(y - 7.)).flex().justify_end().child(mono(format!("{}{}", if g > 0 { "+" } else { "" }, g), 10., p.t3)));
    }
    let mut xl = div().absolute().left(px(PAD)).right(px(14.)).bottom(px(2.)).h(px(14.));
    for f in EQ_F {
        xl = xl.child(div().absolute().left(relative(fx(f as f32))).ml(px(-16.)).w(px(32.)).flex().justify_center().child(mono(fmt_f(f), 10., p.t3)));
    }
    (wrap.child(xl).child(plot), peak)
}

fn eq(cx: &App, tb: &Tb) -> Div {
    let p = &theme(cx).css;
    let d = &tb.mau.dac;
    let ui = &tb.mau.ui;
    let why = PRESETS.iter().find(|x| x.name == d.preset).map(|x| x.why).unwrap_or("");
    let (plot, peak) = curve(cx, tb);
    let safe = -(peak - 0.001).max(0.).ceil().min(12.);
    let ab = div()
        .id("tp-ab")
        .px(px(10.))
        .h(px(24.))
        .flex()
        .items_center()
        .rounded(px(999.))
        .border_1()
        .border_color(p.line2)
        .bg(if ui.ab { p.s1 } else { p.s3 })
        .cursor_pointer()
        .child(t("Giữ để so A/B", 11., p.t1))
        .on_mouse_down(MouseButton::Left, |_, _, cx| bypass(cx, true))
        .on_mouse_up(MouseButton::Left, |_, _, cx| bypass(cx, false))
        .on_mouse_up_out(MouseButton::Left, |_, _, cx| {
            if cx.global::<Tb>().mau.ui.ab {
                bypass(cx, false)
            }
        });
    let head = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .mb(px(10.))
        .child(div().px(px(10.)).py(px(2.)).rounded(px(999.)).border_1().border_color(alpha(p.ok, 0.4)).child(mono(d.preset.clone(), 12., p.ok).font_weight(FontWeight::MEDIUM)))
        .child(div().ml(px(4.)).flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(t(why, 10., p.t3)))
        .child(ab)
        .child(Btn::new("tp-reset", "Đặt lại").on_click(|_, _, cx| {
            let i = PRESETS.iter().position(|x| x.name == "Phẳng").unwrap_or(0);
            use_preset(cx, i)
        }))
        .when(d.eq_on && !ui.ab, |x| x.child(Btn::new("tp-save", "Lưu vào máy").on_click(|_, _, cx| {
            let (bands, id) = current_eq(cx.global::<Tb>());
            eq_save_flash(cx, bands, id);
        })))
        .child(lab(cx, "EQ"))
        .child(Toggle::new("tp-eqon", d.eq_on).on_toggle(|v, _, cx| {
            upd(cx, |tb| tb.mau.dac.eq_on = v);
            if v {
                apply_current(cx);
            } else {
                eq_write_bands(cx, "Tắt".into(), flat_bands().to_vec(), 0);
            }
        }));
    // thư viện mẫu
    let pg = ui.pg.min(PRESET_GROUPS.len() - 1);
    let tabs = div().flex().gap(px(2.)).p(px(3.)).rounded(px(999.)).bg(p.s3).mr(px(6.)).children(PRESET_GROUPS.iter().enumerate().map(|(i, g)| {
        let on = i == pg;
        div()
            .id(("tp-pg", i))
            .px(px(10.))
            .py(px(3.))
            .rounded(px(999.))
            .cursor_pointer()
            .when(on, |d| d.bg(p.s1).font_weight(FontWeight::SEMIBOLD))
            .text_size(px(11.))
            .text_color(if on { p.t1 } else { p.t2 })
            .child(*g)
            .on_click(move |_, _, cx| upd(cx, |tb| tb.mau.ui.pg = i))
    }));
    let lib = div().flex().flex_wrap().items_center().gap(px(5.)).mb(px(10.)).child(tabs).children(PRESETS.iter().enumerate().filter(|(_, x)| x.g == pg).map(|(i, x)| {
        let real = hw(x.name).is_some();
        chip(cx, ("tp-pr", i), x.name, d.preset == x.name)
            .when(real, |c| c.child(div().size(px(5.)).rounded(px(3.)).bg(if d.preset == x.name { ink() } else { p.ok })))
            .on_click(move |_, _, cx| use_preset(cx, i))
    }));
    let mut c = card(cx)
        .child(head)
        .child(lib)
        .child(plot)
        .child(hint(cx, "drag", "Kéo điểm: ngang = tần số, dọc = mức · lăn chuột trên điểm = độ rộng Q · nhấp đúp = về 0 dB · nét đứt = riêng điểm đang chọn.", false))
        .child(hint(cx, "info", "Khi bật EQ, mọi mẫu và chỉnh sửa đều áp dụng ngay vào RAM. Bấm Lưu vào máy để giữ EQ sau khi rút DAC.", false));
    // bảng số (nâng cao)
    c = c.child(
        div()
            .id("tp-adv")
            .mt(px(10.))
            .flex()
            .items_center()
            .gap(px(5.))
            .cursor_pointer()
            .child(t(if ui.adv { "▾" } else { "▸" }, 11., p.t2))
            .child(t("Chỉnh bằng số (nâng cao)", 11., p.t2))
            .on_click(|_, _, cx| upd(cx, |tb| tb.mau.ui.adv = !tb.mau.ui.adv)),
    );
    if ui.adv {
        let row = |name: &'static str, vals: Vec<(String, Option<Rgba>)>| {
            div().flex().items_center().gap(px(4.)).mt(px(4.)).child(div().w(px(38.)).flex_none().child(t(name.to_string(), 10.5, p.t3))).children(vals.into_iter().enumerate().map(|(i, (v, c))| {
                let s = i == ui.eq_sel;
                div().flex_1().min_w_0().py(px(4.)).flex().justify_center().rounded(px(6.)).bg(p.s1).border_1().border_color(if s { rgb(0x8ff0ff) } else { p.line }).child(mono(v, 11.5, c.unwrap_or(p.t1)))
                    .id((name, i))
                    .when(name == "Loại", |cell| cell.cursor_pointer().on_click(move |_, _, cx| {
                        upd(cx, |tb| {
                            let b = &mut tb.mau.dac.bands[i];
                            b.3 = match b.3 { "PK" => "LS", "LS" => "HS", "HS" => "LP", "LP" => "HP", _ => "PK" };
                            tb.mau.ui.eq_sel = i;
                            tb.mau.dac.preset = "Tuỳ chỉnh".into();
                        });
                        apply_current(cx);
                    }))
            }))
        };
        let b = &d.bands;
        c = c
            .child(row("Hz", b.iter().map(|x| (x.0.to_string(), None)).collect()))
            .child(row("Q", b.iter().map(|x| (format!("{}", x.2), None)).collect()))
            .child(row("Loại", b.iter().map(|x| (x.3.to_string(), None)).collect()))
            .child(row("dB", b.iter().map(|x| (format!("{}{}", if x.1 > 0. { "+" } else { "" }, x.1), if x.1 > 0. { Some(p.ok) } else if x.1 < 0. { Some(p.warn) } else { None })).collect()))
            .child(hint(cx, "info", "Bấm Loại để đổi bộ lọc. PK đỉnh · LS kệ trầm · HS kệ bổng · LP cắt cao · HP cắt thấp. Gõ số trực tiếp: chưa có ở bản Rust — kéo trên đường cong.", false));
    }
    c = c.child(
        kr(cx, false).child(kl(cx, "gauge", "Tiền khuếch đại")).child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(sl(cx, "tp-pre", (d.preamp + 12.) / 12., Some(150.), format!("{} dB", d.preamp),
                    |f, _, cx| upd(cx, |tb| tb.mau.dac.preamp = (f * 24.).round() / 2. - 12.),
                    |_, cx| {
                        let db = cx.global::<Tb>().mau.dac.preamp;
                        eq_set_preamp(cx, db);
                    }))
                .when(d.preamp > safe, |x| x.child(Btn::new("tp-safe", format!("Đặt {safe} dB")).on_click(move |_, _, cx| { upd(cx, |tb| tb.mau.dac.preamp = safe); eq_set_preamp(cx, safe); }))),
        ),
    );
    if d.preamp + peak > 0.01 {
        c = c.child(hint(cx, "warn", format!("EQ tăng khoảng +{peak:.1} dB — giảm mức EQ hoặc tiền khuếch đại để tránh vỡ tiếng."), true));
    }
    c
}

// ------------------------------------------------------------------ Mic

fn mic(cx: &App, tb: &Tb) -> Div {
    let p = &theme(cx).css;
    let d = &tb.mau.dac;
    const SEG: usize = 24;
    // mức thật Windows đo ở mic của TP35; Windows không thấy mic đó thì không vẽ đồng hồ
    let id = tb.audio.iter().flat_map(|(_, e)| e.iter()).find(|e| e.capture && e.name.contains("TP35")).map(|e| e.id.clone());
    let peak = id.and_then(|id| synk_core::periph::audio::monitor().into_iter().find(|d| d.id == id)).map(|d| if d.muted { 0. } else { d.peak.clamp(0., 1.) });
    let meter = |name: &str, lv: f32| {
        let lit = (lv * SEG as f32).round() as usize;
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .child(div().flex().flex_col_reverse().gap(px(3.)).children((0..SEG).map(|s| {
                let c = if s >= lit {
                    p.s1
                } else if s >= SEG - 4 {
                    p.bad
                } else if s >= SEG - 9 {
                    rgb(0xd4f03c)
                } else {
                    p.ok
                };
                div().w(px(46.)).h(px(5.)).rounded(px(2.)).bg(c)
            })))
            .child(t(name.to_string(), 10.5, p.t3))
    };
    let off = d.mic_offset;
    let right = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(div().flex().items_center().gap(px(8.)).child(lin("mic", 15., p.t2)).child(bold(t("Gain mic", 13., p.t1))))
        .child(div().mt(px(4.)).mb(px(12.)).child(t("Gain cao dễ ồn, thấp quá người nghe khó rõ — chỉnh tới khi nói to thanh lên vùng vàng.", 11., p.t3)))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .child(Btn::new("tp-m-", "−").on_click(|_, _, cx| {
                    let v = (cx.global::<Tb>().mau.dac.mic_offset - 1).max(-10);
                    upd(cx, |tb| tb.mau.dac.mic_offset = v);
                    dac_set_mic(cx, v as f32);
                }))
                .child(
                    sl(
                        cx,
                        "tp-moff",
                        (off as f32 + 10.) / 20.,
                        None,
                        format!("{}{}", if off > 0 { "+" } else { "" }, off),
                        |f, _, cx| upd(cx, |tb| tb.mau.dac.mic_offset = (f * 20. - 10.).round() as i32),
                        |_, cx| {
                            let v = cx.global::<Tb>().mau.dac.mic_offset;
                            dac_set_mic(cx, v as f32);
                        },
                    )
                    .min_w(px(200.)),
                )
                .child(Btn::new("tp-m+", "+").on_click(|_, _, cx| {
                    let v = (cx.global::<Tb>().mau.dac.mic_offset + 1).min(10);
                    upd(cx, |tb| tb.mau.dac.mic_offset = v);
                    dac_set_mic(cx, v as f32);
                })),
        )
        .child(kr(cx, false).child(kl(cx, "ring", "Nghe lại mic qua tai nghe")).child(Toggle::new("tp-listen", d.listen).on_toggle(|v, _, cx| upd(cx, |tb| tb.mau.dac.listen = v))))
        .child(
            kr(cx, false)
                .child(kl(cx, "sparkle", "Lọc ồn AI (ENC)"))
                .child(Toggle::new("tp-enc", d.enc).on_toggle(|v, _, cx| {
                    upd(cx, |tb| tb.mau.dac.enc = v);
                    dac_set_denoise(cx, v);
                })),
        );
    card(cx).flex_row().items_center().gap(px(28.)).when_some(peak, |d, v| d.child(div().flex_none().px(px(10.)).py(px(4.)).child(meter("Mức mic", v)))).child(right)
}

// ------------------------------------------------------------------ Bộ lọc DAC

fn ir_pts(i: usize, base: f32) -> Vec<(f32, f32)> {
    let h = impulse(i, 600);
    let n = (h.len() - 1).max(1) as f32;
    h.iter().enumerate().map(|(k, v)| (k as f32 / n, base - v * 0.5)).collect()
}

fn flt(cx: &App, tb: &Tb, _info: &tp35::DacInfo) -> Div {
    let p = &theme(cx).css;
    let d = &tb.mau.dac;
    let purple = rgb(PURPLE);
    let boxc = |ico: &str, k: &str| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(11.))
            .py(px(9.))
            .rounded(px(10.))
            .bg(p.s1)
            .border_1()
            .border_color(p.line)
            .child(div().flex().items_center().gap(px(6.)).child(lin(ico, 13., p.t3)).child(t(k.to_string(), 11., p.t3)))
    };
    let bal = d.balance;
    let three = div()
        .flex()
        .gap(px(10.))
        .child(
            boxc("chip", "Chế độ khuếch đại")
                .child(Seg::new("tp-mode", ["Class-H", "Class-AB"], (!d.mode_h) as usize).on_pick(|i, _, cx| upd(cx, |tb| tb.mau.dac.mode_h = i == 0)))
                .child(t(if d.mode_h { "Mát, tiết kiệm pin điện thoại." } else { "Tuyến tính hơn, ấm máy và tốn điện hơn." }, 11., p.t3)),
        )
        .child(
            boxc("bolt", "Gain ra")
                .child(Seg::new("tp-gain2", ["Thấp", "Cao"], d.gain_high as usize).on_pick(|i, _, cx| upd(cx, |tb| tb.mau.dac.gain_high = i == 1)))
                .child(t(if d.gain_high { "Tai nghe khó kéo, trở kháng cao." } else { "Tai nghe nhạy (IEM) — ít rè nền." }, 11., p.t3)),
        )
        .child(
            boxc("anchor", "Cân bằng trái – phải")
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(mono("L", 11., p.t3))
                        .child(sl(
                            cx,
                            "tp-bal",
                            (bal + 10) as f32 / 20.,
                            None,
                            if bal == 0 { "Giữa".to_string() } else if bal < 0 { format!("Lệch trái {}", -bal) } else { format!("Lệch phải {bal}") },
                            |f, _, cx| upd(cx, |tb| tb.mau.dac.balance = (f * 20.).round() as i32 - 10),
                            |_, cx| {
                                let v = cx.global::<Tb>().mau.dac.balance;
                                dac_set_balance(cx, v);
                            },
                        ))
                        .child(mono("R", 11., p.t3)),
                )
                .when(bal != 0, |x| {
                    x.child(div().id("tp-bal0").cursor_pointer().child(t("về giữa", 11., p.ok)).on_click(|_, _, cx| {
                        upd(cx, |tb| tb.mau.dac.balance = 0);
                        dac_set_balance(cx, 0);
                    }))
                }),
        );
    let f = &DAC_FILTERS[d.filter.min(4)];
    let grid = |base: f32| {
        canvas(
            |_, _, _| {},
            move |b, _, window, _| {
                let (ox, oy, w, h) = (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height));
                let mut pb = stroke(1.);
                pb.move_to(point(px(ox), px(oy + h * base)));
                pb.line_to(point(px(ox + w), px(oy + h * base)));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, Rgba { r: 1., g: 0.63, b: 0.24, a: 0.45 });
                }
            },
        )
        .absolute()
        .size_full()
    };
    let big = div()
        .mt(px(12.))
        .px(px(12.))
        .py(px(10.))
        .rounded(px(10.))
        .bg(rgb(0x090a0e))
        .border_1()
        .border_color(p.line)
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(10.))
                .mb(px(6.))
                .child(mono(f.0, 13., p.t1).font_weight(FontWeight::MEDIUM))
                .child(t(f.1, 11.5, p.t2))
                .child(div().flex_1())
                .child(t("đáp ứng xung · hình minh hoạ dạng chuẩn, không đo từ máy", 10.5, p.t3)),
        )
        .child(div().relative().h(px(150.)).w_full().child(grid(0.6)).child(polyline(ir_pts(d.filter.min(4), 0.6), purple, 1.8)));
    let cards = div().flex().gap(px(8.)).mt(px(10.)).children(DAC_FILTERS.iter().enumerate().map(|(i, (id, _, desc))| {
        let on = d.filter == i;
        div()
            .id(("tp-flt", i))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(10.))
            .py(px(9.))
            .rounded(px(10.))
            .bg(if on { mix(p.s1, purple, 0.10) } else { p.s1 })
            .border_1()
            .border_color(if on { purple } else { p.line })
            .cursor_pointer()
            .hover(|s| s.border_color(p.line2))
            .child(div().flex().items_center().gap(px(6.)).child(div().size(px(6.)).rounded(px(3.)).bg(if on { purple } else { p.t3 })).child(mono(*id, 11.5, p.t1).font_weight(FontWeight::MEDIUM)))
            .child(div().min_h(px(28.)).text_size(px(10.5)).line_height(px(14.)).text_color(p.t3).child(*desc))
            .child(div().relative().h(px(46.)).w_full().child(grid(0.6)).child(polyline(ir_pts(i, 0.6), purple, 1.4)))
            .on_click(move |_, _, cx| {
                upd(cx, |tb| tb.mau.dac.filter = i);
                dac_set_filter(cx, i, id);
            })
    }));
    card(cx).child(three).child(big).child(cards).child(hint(cx, "command", "Trên máy TP35 (bản thường): giữ Vol+ và Vol− 3 giây để chuyển bộ lọc.", false))
}
