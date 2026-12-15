//! Tab "Hiện phím" (09/12 v3, bám KeyPane.svelte): trái = thẻ lớn (đầu thẻ + khung xem trước 16:9 + 4 ô số liệu) và 3 thẻ minh hoạ
//! (Kiểu phím · Riêng tư · Chuột — bấm để đổi nhanh); phải = bảng cài đặt kiểu Keyviz: thanh icon dọc (Màn hình · Phím · Chuột · Chung),
//! mỗi hàng = tên + mô tả bên trái, điều khiển bên phải. Khung xem trước = lớp phủ thật thu nhỏ (`hienphim::preview`).

use std::cell::Cell;
use std::time::Instant;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::inputviz::{self, Anchor, Anim, Config, Filter, KeyStyle, MouseVariant};
use synk_ui::icons::{icon, lin};
use synk_ui::screens::home::{card_border, hero_skin};
use synk_ui::theme::{alpha, theme, FONT_MONO};
use synk_ui::widgets::controls::{Btn, Range, Seg, Toggle};

use crate::caidat::hp_change;
use crate::hienphim;

const GAP: f32 = 14.;

thread_local! {
    /// mục đang mở của bảng cài đặt: 0 Màn hình · 1 Phím · 2 Chuột · 3 Chung
    static TAB: Cell<usize> = const { Cell::new(0) };
    static MENU: Cell<bool> = const { Cell::new(false) };
}

fn redraw(cx: &mut App) {
    crate::chinh::redraw(cx);
}

fn replay(cx: &mut App) {
    cx.global_mut::<hienphim::Hp>().sample_born = Instant::now();
}

fn tog(id: &'static str, on: bool, f: fn(&mut Config, bool)) -> Toggle {
    Toggle::new(id, on).on_toggle(move |v, _, cx| hp_change(cx, |c| f(c, v)))
}

fn style_name(s: KeyStyle) -> &'static str {
    match s {
        KeyStyle::Minimal => "Gọn",
        KeyStyle::Keycap => "Keycap",
        KeyStyle::Flat => "Phẳng",
        KeyStyle::Paper => "Trắng",
    }
}

fn anim_name(a: Anim) -> &'static str {
    match a {
        Anim::None => "None",
        Anim::Fade => "Fade",
        Anim::Wham => "Wham",
        Anim::Grow => "Grow",
        Anim::Slide => "Slide",
    }
}

fn mouse_name(v: MouseVariant) -> &'static str {
    match v {
        MouseVariant::Outline => "Viền",
        MouseVariant::Wheel => "Bánh xe",
        MouseVariant::Split => "Chia đôi",
        MouseVariant::Shield => "Khiên",
    }
}

const ANCH: [(Anchor, &str, &str); 6] = [
    (Anchor::TopLeft, "↖", "trên trái"),
    (Anchor::TopCenter, "↑", "trên giữa"),
    (Anchor::TopRight, "↗", "trên phải"),
    (Anchor::BottomLeft, "↙", "dưới trái"),
    (Anchor::BottomCenter, "↓", "dưới giữa"),
    (Anchor::BottomRight, "↘", "dưới phải"),
];

const ANIMS: [(Anim, &str); 5] = [
    (Anim::None, "hiện ngay"),
    (Anim::Fade, "mờ dần vào"),
    (Anim::Wham, "đập vào, nảy nhẹ"),
    (Anim::Grow, "phóng to từ nhỏ"),
    (Anim::Slide, "trượt lên"),
];

fn anchor_name(a: Anchor) -> &'static str {
    ANCH.iter().find(|x| x.0 == a).map(|x| x.2).unwrap_or("dưới giữa")
}

fn secs(ms: u64, d: usize) -> String {
    if ms % 1000 == 0 { format!("{}", ms / 1000) } else { format!("{:.*}", d, ms as f32 / 1000.) }
}

fn rgba_of(hex: &str) -> Rgba {
    let (r, g, b, a) = inputviz::parse_hex(hex).unwrap_or((0, 0, 0, 255));
    Rgba { r: r as f32 / 255., g: g as f32 / 255., b: b as f32 / 255., a: a as f32 / 255. }
}

/// Ô màu gợi ý (GPUI chưa có bảng chọn màu), kèm nhãn.
fn swatches(cx: &App, id: &'static str, label: &str, cur: &str, list: &'static [&'static str], f: fn(&mut Config, String)) -> Div {
    let p = &theme(cx).css;
    let cur = cur.to_ascii_lowercase();
    div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(6.))
        .child(div().text_size(px(10.)).text_color(p.t3).child(label.to_string()))
        .children(list.iter().enumerate().map(|(i, hex)| {
            let mut c = rgba_of(hex);
            c.a = c.a.max(0.15);
            let on = cur == hex.to_ascii_lowercase();
            div()
                .id((id, i))
                .size(px(22.))
                .rounded(px(11.))
                .border_2()
                .border_color(if on { p.ok } else { p.line2 })
                .bg(c)
                .cursor_pointer()
                .on_click(move |_, _, cx| hp_change(cx, |c| f(c, hex.to_string())))
        }))
}

/// Thanh trượt kiểu Keyviz: rãnh + núm, số to mono 17 + đơn vị nhỏ bên phải; `lbl` = nhãn nhỏ bên trái (ngang / dọc).
#[allow(clippy::too_many_arguments)]
fn rs(cx: &App, id: &'static str, lbl: &str, min: f32, max: f32, step: f32, val: f32, shown: String, unit: &str, f: fn(&mut Config, f32)) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .child(div().w(px(30.)).flex().justify_end().text_size(px(10.)).text_color(p.t3).child(lbl.to_string()))
        .child(Range::new(id, min, max, step, val).w(130.).bare().on_change(move |v, _, cx| hp_change(cx, |c| f(c, v))))
        .child(
            div()
                .min_w(px(62.))
                .flex()
                .items_end()
                .child(div().font_family(FONT_MONO).text_size(px(17.)).text_color(p.t1).child(shown))
                .child(div().text_size(px(10.)).mb(px(2.)).ml(px(2.)).text_color(p.t3).child(unit.to_string())),
        )
}

/// Hàng của bảng cài đặt: tên 13/600 + mô tả 11 bên trái, điều khiển bên phải (tự xuống dòng khi hẹp).
fn row(cx: &App, first: bool, dim: bool, title: &str, desc: impl IntoElement, ctl: impl IntoElement) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_x(px(16.))
        .gap_y(px(10.))
        .py(px(14.))
        .when(!first, |d| d.border_t_1().border_color(p.line))
        .when(dim, |d| d.opacity(0.45))
        .child(
            div()
                .flex_grow(1.)
                .w(px(150.))
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(title.to_string()))
                .child(div().text_size(px(11.)).line_height(px(16.)).text_color(p.t3).child(desc)),
        )
        .child(div().flex_none().child(ctl))
}

fn txt(s: impl Into<SharedString>) -> SharedString {
    s.into()
}

fn dots_bg(c: f32, step: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let col = Rgba { r: 1., g: 1., b: 1., a: c };
            let (x0, y0) = (f32::from(b.origin.x), f32::from(b.origin.y));
            let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
            let mut y = step / 2.;
            while y < h {
                let mut x = step / 2.;
                while x < w {
                    window.paint_quad(fill(Bounds::new(point(px(x0 + x - 0.7), px(y0 + y - 0.7)), size(px(1.4), px(1.4))), col).corner_radii(px(1.)));
                    x += step;
                }
                y += step;
            }
        },
    )
    .absolute()
    .size_full()
}

fn white(a: f32) -> Rgba {
    Rgba { r: 1., g: 1., b: 1., a }
}

fn bshadow(c: Rgba, y: f32, spread: f32) -> BoxShadow {
    BoxShadow { color: c.into(), offset: point(px(0.), px(y)), blur_radius: px(0.), spread_radius: px(spread), inset: false }
}

/// Phím minh hoạ trong thẻ "Kiểu phím" — theo kiểu đang chọn.
fn cap(style: KeyStyle, label: &str, wide: bool, caret: bool) -> Div {
    let black = Rgba { r: 0., g: 0., b: 0., a: 1. };
    let mut d = div()
        .relative()
        .flex()
        .items_end()
        .justify_center()
        .h(px(52.))
        .min_w(px(if wide { 84. } else { 52. }))
        .px(px(12.))
        .pb(px(8.))
        .rounded(px(12.))
        .text_size(px(if wide { 14. } else { 18. }))
        .font_weight(FontWeight::SEMIBOLD);
    if wide {
        d = d.justify_end();
    }
    d = match style {
        KeyStyle::Paper => d.bg(rgba_of("#fafafa")).text_color(rgba_of("#111111")).shadow(vec![bshadow(black, 5., 0.), bshadow(rgba_of("#e9e9e9"), 0., 4.)]),
        KeyStyle::Keycap => d
            .bg(rgba_of(if wide { "#2b2440" } else { "#1c1c1e" }))
            .text_color(white(1.))
            .border_1()
            .border_color(white(0.2))
            .shadow(vec![bshadow(black, 4., 0.)]),
        KeyStyle::Flat => d.bg(rgba_of("#1c1c1e")).text_color(white(1.)).border_1().border_color(white(0.2)),
        KeyStyle::Minimal => d.bg(Rgba { r: 0., g: 0., b: 0., a: 0.72 }).text_color(white(1.)).h(px(40.)).pb(px(9.)),
    };
    d.child(label.to_string()).when(caret, |d| d.child(div().absolute().right(px(12.)).top(px(6.)).text_size(px(12.)).opacity(0.7).child("^")))
}

pub fn pane(window: &Window, cx: &App) -> Div {
    let th = theme(cx);
    let p = &th.css;
    let sk = hero_skin(th);
    let st = &cx.global::<hienphim::Hp>().st;
    let c = st.cfg.clone();
    let last = st.groups.last().map(|g| (g.text(), g.count));

    let vw = f32::from(window.viewport_size().width) - 2. * 14.;
    let one_col = vw < 900.;
    let right_w = (vw * 0.4).clamp(360., 470.);
    let left_w = if one_col { vw } else { vw - right_w - GAP };
    let prev_w = (left_w - 2. * 16. - 2.).max(240.);
    let scale = (prev_w / 1100.).clamp(0.45, 1.);

    // ---------------- thẻ lớn: đầu thẻ
    let on = c.enabled;
    // 1.0.9 (web KeyPane .kp-go): công tắc rõ ràng — chữ trạng thái 2 dòng + nút gạt 44×26; bật = hiện ở khung xem trước + góc màn hình
    let knob = div()
        .w(px(44.))
        .h(px(26.))
        .flex_none()
        .relative()
        .rounded(px(999.))
        .bg(if on { alpha(p.ok, 0.22) } else { p.s3 })
        .border_1()
        .border_color(if on { alpha(p.ok, 0.5) } else { p.line2 })
        .child(div().absolute().top(px(3.)).left(px(if on { 21. } else { 4. })).size(px(18.)).rounded(px(9.)).bg(if on { p.ok } else { p.t3 }));
    let go = div()
        .id("hp-go")
        .flex_none()
        .h(px(40.))
        .rounded(px(999.))
        .flex()
        .items_center()
        .gap(px(12.))
        .pl(px(16.))
        .pr(px(6.))
        .bg(if on { alpha(p.ok, 0.14) } else { p.s3 })
        .border_1()
        .border_color(if on { alpha(p.ok, 0.55) } else { p.line2 })
        .cursor_pointer()
        .hover(move |s| if on { s } else { s.border_color(p.t3) })
        .child(
            div()
                .flex()
                .flex_col()
                .items_end()
                .child(div().text_size(px(12.)).line_height(px(14.4)).font_weight(FontWeight::SEMIBOLD).text_color(if on { p.ok } else { p.t2 }).whitespace_nowrap().child(if on { "Đang bật" } else { "Đang tắt" }))
                .child(
                    div()
                        .text_size(px(10.))
                        .line_height(px(12.))
                        .text_color(p.t3)
                        .whitespace_nowrap()
                        .child(if on { format!("hiện ở góc {}", anchor_name(c.anchor)) } else { "không hiện phím".to_string() }),
                ),
        )
        .child(knob)
        .on_click(move |_, _, cx| {
            let tx = cx.global::<crate::HpTx>().0.clone();
            hienphim::set_enabled(cx, !on, &tx);
            redraw(cx);
        });
    let meta = format!(
        "{} · {:.0} px · {} · {} · hiệu ứng {}",
        style_name(c.key_style),
        c.key_size,
        anchor_name(c.anchor),
        if c.filter == Filter::All { "mọi phím" } else { "chỉ phím tắt" },
        anim_name(c.anim)
    );
    let top = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(16.))
        .pt(px(14.))
        .child(div().size(px(38.)).flex_none().rounded(px(10.)).bg(sk.ic_bg).border_1().border_color(sk.ic_border).flex().items_center().justify_center().child(lin("keyboard", 20., sk.meta)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(div().text_size(px(15.)).font_weight(FontWeight::BOLD).text_color(sk.name).child("Hiện phím / chuột"))
                .child(div().font_family(FONT_MONO).text_size(px(12.)).text_color(sk.meta).overflow_hidden().text_ellipsis().whitespace_nowrap().child(meta)),
        )
        .child(go);

    // khung xem trước + nút phát lại
    let replay_btn = div()
        .id("hp-replay")
        .absolute()
        .left(px(10.))
        .bottom(px(10.))
        .size(px(28.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .bg(white(0.06))
        .border_1()
        .border_color(white(0.1))
        .cursor_pointer()
        .hover(|d| d.bg(white(0.12)))
        .child(icon("refresh", 14., white(0.6)))
        .on_click(|_, _, cx| {
            replay(cx);
            cx.global_mut::<hienphim::Hp>().st.groups.clear();
            redraw(cx);
        });
    let stage = div()
        .relative()
        .mx(px(16.))
        .mt(px(10.))
        .rounded(px(12.))
        .border_1()
        .border_color(p.line)
        .overflow_hidden()
        .child(div().when(!on, |d| d.opacity(0.18)).child(hienphim::preview(window, cx, prev_w, scale)))
        .child(replay_btn)
        // 1.0.9: đang tắt → khung xem trước mờ + thẻ giữa "bấm để bật"
        .when(!on, |d| {
            d.child(
                div().absolute().inset_0().flex().items_center().justify_center().child(
                    div()
                        .id("hp-off")
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(4.))
                        .px(px(22.))
                        .py(px(14.))
                        .rounded(px(14.))
                        .bg(Rgba { r: 20. / 255., g: 20. / 255., b: 22. / 255., a: 0.88 })
                        .border_1()
                        .border_color(p.line2)
                        .cursor_pointer()
                        .hover(move |s| s.border_color(alpha(p.ok, 0.55)))
                        .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Hiện phím đang tắt"))
                        .child(div().text_size(px(11.)).text_color(p.t3).child(format!("Bấm để bật — phím bấm hiện ở đây và ở góc {} màn hình", anchor_name(c.anchor))))
                        .on_click(|_, _, cx| {
                            let tx = cx.global::<crate::HpTx>().0.clone();
                            hienphim::set_enabled(cx, true, &tx);
                            redraw(cx);
                        }),
                ),
            )
        });

    let stat = |k: &str, v: String, unit: &str| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(10.))
            .bg(sk.st_bg)
            .child(div().text_size(px(11.)).text_color(sk.st_k).child(k.to_string()))
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(2.))
                    .child(div().font_family(FONT_MONO).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(sk.st_v).overflow_hidden().text_ellipsis().whitespace_nowrap().child(v))
                    .when(!unit.is_empty(), |d| d.child(div().font_family(FONT_MONO).text_size(px(11.)).mb(px(2.)).text_color(sk.st_small).child(unit.to_string()))),
            )
    };
    let foot = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(16.))
        .pt(px(12.))
        .pb(px(14.))
        .child(stat("Vừa bấm", last.as_ref().map(|l| l.0.clone()).unwrap_or_else(|| "—".into()), ""))
        .child(stat("Lặp", last.as_ref().map(|l| format!("×{}", l.1)).unwrap_or_else(|| "—".into()), ""))
        .child(stat("Hiện trong", secs(c.linger_ms, 1), "s"))
        .child(stat("Chuột", if c.show_mouse { mouse_name(c.mouse_variant).into() } else { "Ẩn".into() }, ""));
    let hero = div().flex().flex_col().rounded(px(12.)).overflow_hidden().bg(sk.bg).border_1().border_color(sk.border).child(top).child(stage).child(foot);

    // ---------------- 3 thẻ minh hoạ
    let ft = |id: &'static str, art: AnyElement, title: String, desc: String, on: bool| {
        div()
            .id(id)
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(14.))
            .pt(px(12.))
            .pb(px(14.))
            .rounded(px(12.))
            .bg(p.s2)
            .border_1()
            .border_color(card_border(th))
            .cursor_pointer()
            .hover(|d| d.border_color(p.line2))
            .child(
                div()
                    .relative()
                    .h(px(96.))
                    .rounded(px(12.))
                    .overflow_hidden()
                    .bg(rgba_of("#0b0b0c"))
                    .when(on, |d| d.border_1().border_color(alpha(p.ok, 0.25)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(art),
            )
            .child(div().mt(px(8.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(title))
            .child(div().text_size(px(11.)).line_height(px(16.)).text_color(p.t3).child(desc))
    };
    let shortcuts = c.filter == Filter::Shortcuts;
    let art_keys = div().flex().items_center().gap(px(8.)).child(cap(c.key_style, "Ctrl", true, true)).child(cap(c.key_style, "K", false, false)).into_any_element();
    let shield_col = if shortcuts { p.ok } else { p.warn };
    let art_shield = div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(dots_bg(0.1, 12.))
        .child(lin("filter", 58., shield_col))
        .into_any_element();
    let art_mouse = div()
        .size_full()
        .relative()
        .child(dots_bg(0.1, 12.))
        .child(
            div().absolute().left_0().top_0().size_full().flex().items_center().justify_center().child(
                div()
                    .w(relative(0.62))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(div().h(px(14.)).rounded(px(7.)).bg(white(0.16)))
                    .child(div().h(px(14.)).rounded(px(7.)).bg(white(0.08)))
                    .child(div().h(px(14.)).rounded(px(7.)).bg(white(0.08))),
            ),
        )
        .child(div().absolute().left(relative(0.44)).top(relative(0.22)).child(lin("pointer", 26., white(1.))))
        .when(c.show_mouse, |d| {
            d.child(
                div()
                    .absolute()
                    .left(relative(0.44))
                    .top(relative(0.22))
                    .ml(px(22.))
                    .mt(px(24.))
                    .size(px(28.))
                    .rounded(px(8.))
                    .bg(rgba_of("#1d1e20"))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(lin("mouse", 18., white(1.)))
                    .child(div().absolute().left(px(5.)).top(px(5.)).size(px(6.)).rounded(px(3.)).border_1().border_color(p.ok)),
            )
        })
        .into_any_element();
    let feat = div()
        .flex()
        .gap(px(GAP))
        .when(left_w < 560., |d| d.flex_col())
        .child(
            ft("ft-style", art_keys, format!("Kiểu phím · {}", style_name(c.key_style)), "Keycap, Trắng, Phẳng hay Gọn — bấm để đổi, khung xem trước đổi theo.".into(), false)
                .on_click(|_, _, cx| {
                    let order = [KeyStyle::Keycap, KeyStyle::Paper, KeyStyle::Flat, KeyStyle::Minimal];
                    hp_change(cx, |c| {
                        let i = order.iter().position(|s| *s == c.key_style).unwrap_or(0);
                        c.key_style = order[(i + 1) % 4];
                    })
                }),
        )
        .child(
            ft(
                "ft-priv",
                art_shield,
                format!("Riêng tư · {}", if shortcuts { "chỉ phím tắt" } else { "mọi phím" }),
                format!("Xử lý ngay trong máy, không ghi, không gửi đi.{}", if shortcuts { " Chữ thường, mật khẩu không hiện." } else { " Gõ chữ cũng hiện — cẩn thận mật khẩu." }),
                shortcuts,
            )
            .on_click(|_, _, cx| hp_change(cx, |c| c.filter = if c.filter == Filter::All { Filter::Shortcuts } else { Filter::All })),
        )
        .child(
            ft("ft-mouse", art_mouse, format!("Chuột · {}", if c.show_mouse { "đang hiện" } else { "ẩn" }), "Click, cuộn bánh xe hiện cạnh con trỏ, có vòng sáng khi bấm.".into(), c.show_mouse)
                .on_click(|_, _, cx| hp_change(cx, |c| c.show_mouse = !c.show_mouse)),
        );
    let left = div().w(px(left_w)).flex_none().flex().flex_col().gap(px(GAP)).child(hero).child(feat);

    // ---------------- bảng cài đặt
    let tab = TAB.with(|t| t.get());
    let menu_open = MENU.with(|m| m.get());
    let rail_item = |i: usize, name: &'static str| {
        let on = tab == i;
        let col = if on { p.t1 } else { p.t3 };
        div()
            .id(("hp-rail", i))
            .w(px(52.))
            .pt(px(8.))
            .pb(px(6.))
            .rounded(px(12.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .cursor_pointer()
            .when(on, |d| d.bg(p.s3).border_1().border_color(p.line2))
            .hover(|d| d.bg(p.s3))
            .child(match i {
                0 => icon("cp-screen", 18., col).into_any_element(),
                1 => lin("keyboard", 18., col).into_any_element(),
                2 => lin("mouse", 18., col).into_any_element(),
                _ => lin("gear", 18., col).into_any_element(),
            })
            .child(div().text_size(px(10.)).text_color(col).child(name))
            .on_click(move |_, _, cx| {
                TAB.with(|t| t.set(i));
                MENU.with(|m| m.set(false));
                redraw(cx);
            })
    };
    let rail = div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .flex_none()
        .py(px(4.))
        .pr(px(8.))
        .mr(px(4.))
        .border_r_1()
        .border_color(p.line)
        .child(rail_item(0, "Màn hình"))
        .child(rail_item(1, "Phím"))
        .child(rail_item(2, "Chuột"))
        .child(rail_item(3, "Chung"));

    let sub = |s: &str| div().child(s.to_string());
    let mut rows: Vec<Div> = Vec::new();
    match tab {
        0 => {
            let grid = div().flex().flex_col().flex_none().rounded(px(12.)).overflow_hidden().border_1().border_color(p.line2).children((0..2).map(|r| {
                div().flex().children((0..3).map(move |k| {
                    let (a, arrow, _) = ANCH[r * 3 + k];
                    let on = c.anchor == a;
                    div()
                        .id(("hp-anc", r * 3 + k))
                        .size(px(40.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(16.))
                        .text_color(if on { rgba_of("#111111") } else { p.t2 })
                        .bg(if on { white(1.) } else { Rgba { r: 0., g: 0., b: 0., a: 0. } })
                        .when(k < 2, |d| d.border_r_1().border_color(p.line2))
                        .when(r == 0, |d| d.border_b_1().border_color(p.line2))
                        .cursor_pointer()
                        .hover(|d| if on { d } else { d.bg(p.s3) })
                        .child(arrow)
                        .on_click(move |_, _, cx| hp_change(cx, |c| c.anchor = a))
                }))
            }));
            rows.push(row(cx, true, false, "Vị trí", format!("Chỗ hiện dải phím trên màn hình — tổ hợp mới nhất nằm sát mép. Đang: {}.", anchor_name(c.anchor)), grid));
            rows.push(row(
                cx,
                false,
                false,
                "Lề",
                txt("Khoảng cách từ dải phím tới mép màn hình."),
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(rs(cx, "hp-mx", "ngang", 0., 400., 4., c.margin_x, format!("{:.0}", c.margin_x), "px", |c, v| c.margin_x = v))
                    .child(rs(cx, "hp-my", "dọc", 0., 400., 4., c.margin_y, format!("{:.0}", c.margin_y), "px", |c, v| c.margin_y = v)),
            ));
            let l = c.linger_ms;
            rows.push(row(
                cx,
                false,
                false,
                "Thời gian hiện",
                txt("Phím đứng lại bao lâu rồi mới mờ đi."),
                rs(cx, "hp-linger", "", 500., 6000., 250., l as f32, secs(l, if l % 500 != 0 { 2 } else { 1 }).replace('.', ","), "s", |c, v| c.linger_ms = v as u64),
            ));
            // menu hiệu ứng
            let btn = div()
                .id("hp-am")
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(30.))
                .pl(px(14.))
                .pr(px(8.))
                .rounded(px(999.))
                .bg(p.s3)
                .border_1()
                .border_color(if menu_open { alpha(p.ok, 0.45) } else { p.line2 })
                .cursor_pointer()
                .hover(|d| d.border_color(alpha(p.ok, 0.45)))
                .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(anim_name(c.anim)))
                .child(div().text_size(px(10.)).text_color(p.t3).child(if menu_open { "▴" } else { "▾" }))
                .on_click(|_, _, cx| {
                    MENU.with(|m| m.set(!m.get()));
                    redraw(cx);
                });
            let menu = div()
                .id("hp-am-menu")
                .occlude()
                .absolute()
                .right_0()
                .top(px(36.))
                .min_w(px(200.))
                .p(px(6.))
                .rounded(px(14.))
                .bg(p.s2)
                .border_1()
                .border_color(p.line2)
                .shadow(vec![BoxShadow { color: Rgba { r: 0., g: 0., b: 0., a: 0.55 }.into(), offset: point(px(0.), px(18.)), blur_radius: px(50.), spread_radius: px(0.), inset: false }])
                .flex()
                .flex_col()
                .gap(px(2.))
                .on_mouse_down_out(|_, _, cx| {
                    if MENU.with(|m| m.replace(false)) {
                        redraw(cx);
                    }
                })
                .children(ANIMS.iter().enumerate().map(|(i, (a, d))| {
                    let a = *a;
                    let on = c.anim == a;
                    div()
                        .id(("hp-am-i", i))
                        .flex()
                        .items_baseline()
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(9.))
                        .cursor_pointer()
                        .when(on, |d| d.bg(alpha(p.ok, 0.14)))
                        .hover(|d| d.bg(p.s3))
                        .child(div().w(px(46.)).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(if on { p.ok } else { p.t1 }).child(anim_name(a)))
                        .child(div().text_size(px(10.)).text_color(p.t3).child(*d))
                        .on_click(move |_, _, cx| {
                            MENU.with(|m| m.set(false));
                            replay(cx);
                            hp_change(cx, |c| c.anim = a);
                        })
                }));
            let am = div().relative().child(btn).when(menu_open, |d| d.child(deferred(menu).with_priority(10)));
            rows.push(row(cx, false, false, "Hiệu ứng", txt("Cách tổ hợp phím xuất hiện."), am));
            rows.push(row(
                cx,
                false,
                c.anim == Anim::None,
                "Tốc độ hiệu ứng",
                txt("Số càng lớn, hiệu ứng càng chậm."),
                rs(cx, "hp-anim-ms", "", 80., 800., 20., c.anim_ms as f32, c.anim_ms.to_string(), "ms", |c, v| c.anim_ms = v as u64),
            ));
        }
        1 => {
            let fl = [Filter::Shortcuts, Filter::All];
            rows.push(row(
                cx,
                true,
                false,
                "Lọc phím",
                txt("Phím tắt = chỉ tổ hợp có Ctrl / Alt / Win, Enter, F1…; Mọi phím = cả chữ thường."),
                Seg::new("hp-filter", ["Phím tắt", "Mọi phím"], fl.iter().position(|f| *f == c.filter).unwrap_or(0)).on_pick(move |i, _, cx| hp_change(cx, |c| c.filter = fl[i])),
            ));
            let styles = [KeyStyle::Keycap, KeyStyle::Paper, KeyStyle::Flat, KeyStyle::Minimal];
            rows.push(row(
                cx,
                false,
                false,
                "Kiểu phím",
                txt("Hình dáng từng phím."),
                Seg::new("hp-style", styles.map(style_name), styles.iter().position(|s| *s == c.key_style).unwrap_or(0)).on_pick(move |i, _, cx| hp_change(cx, |c| c.key_style = styles[i])),
            ));
            rows.push(row(
                cx,
                false,
                false,
                "Cỡ chữ",
                txt("Cỡ chữ trên phím khi quay (100 %)."),
                rs(cx, "hp-size", "", 14., 48., 1., c.key_size, format!("{:.0}", c.key_size), "px", |c, v| c.key_size = v),
            ));
            let paper = c.key_style == KeyStyle::Paper;
            rows.push(row(
                cx,
                false,
                paper,
                "Màu",
                txt(if paper { "Kiểu Trắng dùng màu cố định." } else { "Nền phím, phím Ctrl / Alt, chữ, viền." }),
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(swatches(cx, "hp-kc", "Nền phím", &c.key_color, &["#1c1c1ef0", "#000000cc", "#ffffffe6", "#2d6cdfe6", "#e5484de6"], |c, v| c.key_color = v))
                    .child(swatches(cx, "hp-mc", "Ctrl / Alt", &c.modifier_color, &["#2b2440f0", "#000000cc", "#3a2a10f0", "#0e3a2af0", "#5b5bd6e6"], |c, v| c.modifier_color = v))
                    .child(swatches(cx, "hp-tc", "Chữ", &c.text_color, &["#ffffff", "#000000", "#ffd84a", "#5cfa78"], |c, v| c.text_color = v))
                    .child(swatches(cx, "hp-bc", "Viền", &c.border_color, &["#ffffff33", "#ffffff99", "#00000000", "#5cfa78aa"], |c, v| c.border_color = v)),
            ));
            rows.push(row(
                cx,
                false,
                false,
                "Xếp chồng",
                txt("Số tổ hợp hiện cùng lúc."),
                rs(cx, "hp-hist", "", 1., 5., 1., c.max_history as f32, c.max_history.to_string(), "tổ hợp", |c, v| c.max_history = v as usize),
            ));
            rows.push(row(cx, false, false, "Đếm lặp", txt("\"Ctrl + Z ×3\" thay cho 3 dòng giống nhau."), tog("hp-count", c.show_press_count, |c, v| c.show_press_count = v)));
        }
        2 => {
            let off = !c.show_mouse;
            rows.push(row(cx, true, false, "Hiện chuột", txt("Hình chuột nhỏ cạnh con trỏ, sáng nút đang bấm."), tog("hp-mouse", c.show_mouse, |c, v| c.show_mouse = v)));
            let variants = [MouseVariant::Outline, MouseVariant::Wheel, MouseVariant::Split, MouseVariant::Shield];
            rows.push(row(
                cx,
                false,
                off,
                "Hình chuột",
                txt("Viền, Bánh xe, Chia đôi hay Khiên."),
                Seg::new("hp-var", variants.map(mouse_name), variants.iter().position(|v| *v == c.mouse_variant).unwrap_or(1)).on_pick(move |i, _, cx| hp_change(cx, |c| c.mouse_variant = variants[i])),
            ));
            rows.push(row(
                cx,
                false,
                off,
                "Cỡ chuột",
                txt("To nhỏ của hình chuột."),
                rs(cx, "hp-msize", "", 32., 128., 4., c.mouse_size, format!("{:.0}", c.mouse_size), "px", |c, v| c.mouse_size = v),
            ));
            let linked = c.mouse_offset_linked;
            let chip = div()
                .id("hp-link")
                .ml(px(4.))
                .px(px(7.))
                .rounded(px(999.))
                .border_1()
                .border_color(if linked { alpha(p.ok, 0.5) } else { p.line2 })
                .text_size(px(10.))
                .text_color(if linked { p.ok } else { p.t2 })
                .cursor_pointer()
                .child(if linked { "ngang = dọc" } else { "ngang ≠ dọc" })
                .on_click(|_, _, cx| hp_change(cx, |c| c.mouse_offset_linked = !c.mouse_offset_linked));
            let desc = div().flex().flex_wrap().items_center().child("Đặt hình chuột lệch khỏi con trỏ bao xa.").child(chip);
            let (ox, oy) = c.offset();
            rows.push(row(
                cx,
                false,
                off,
                "Cách con trỏ",
                desc,
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(rs(cx, "hp-ox", if linked { "" } else { "ngang" }, 0., 160., 2., c.mouse_offset_x, format!("{ox:.0}"), "px", |c, v| c.mouse_offset_x = v))
                    .when(!linked, |d| d.child(rs(cx, "hp-oy", "dọc", 0., 160., 2., c.mouse_offset_y, format!("{oy:.0}"), "px", |c, v| c.mouse_offset_y = v))),
            ));
            rows.push(row(cx, false, false, "Vòng sáng khi click", txt("Vòng tròn loang ra chỗ vừa bấm."), tog("hp-clicks", c.show_clicks, |c, v| c.show_clicks = v)));
            rows.push(row(cx, false, false, "Click / kéo / cuộn vào dải phím", txt("Hiện \"Click\", \"Drag\", \"Scroll\" như một phím."), tog("hp-mkeys", c.mouse_events_in_keys, |c, v| c.mouse_events_in_keys = v)));
            rows.push(row(
                cx,
                false,
                !c.mouse_events_in_keys,
                "Ngưỡng thành \"Drag\"",
                txt("Kéo xa hơn ngần này mới tính là kéo."),
                rs(cx, "hp-drag", "", 5., 200., 5., c.drag_threshold as f32, c.drag_threshold.to_string(), "px", |c, v| c.drag_threshold = v as i32),
            ));
        }
        _ => {
            rows.push(row(
                cx,
                true,
                false,
                "Lớp phủ",
                txt("Bật trước khi bấm quay. Lớp phủ bấm xuyên, không cản chuột."),
                Toggle::new("hp-on", c.enabled).on_toggle(|v, _, cx| {
                    let tx = cx.global::<crate::HpTx>().0.clone();
                    hienphim::set_enabled(cx, v, &tx);
                    redraw(cx);
                }),
            ));
            rows.push(row(
                cx,
                false,
                false,
                "Về mặc định",
                txt("Đưa mọi tuỳ chỉnh về ban đầu (giữ bật / tắt)."),
                Btn::new("hp-reset", "Khôi phục").ghost().on_click(|_, _, cx| {
                    replay(cx);
                    hp_change(cx, |c| *c = Config { enabled: c.enabled, ..Default::default() })
                }),
            ));
            rows.push(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .mt(px(6.))
                    .p(px(14.))
                    .rounded(px(14.))
                    .border_1()
                    .border_color(p.line)
                    .child(
                        div()
                            .size(px(48.))
                            .flex_none()
                            .rounded(px(12.))
                            .bg(rgba_of("#fafafa"))
                            .text_color(rgba_of("#111111"))
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex()
                            .items_center()
                            .justify_center()
                            .shadow(vec![bshadow(Rgba { r: 0., g: 0., b: 0., a: 1. }, 4., 0.), bshadow(rgba_of("#e9e9e9"), 0., 3.)])
                            .child("K"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Hiện phím S.ynk"))
                            .child(div().text_size(px(11.)).line_height(px(16.5)).text_color(p.t3).child("Phím chỉ xử lý trong máy, không ghi ra file, không gửi đi. Bản này bắt phím toàn máy, kể cả phím Win và các tổ hợp như Ctrl+W.")),
                    ),
            );
        }
    }
    let _ = sub;
    let kset = div()
        .flex()
        .p(px(8.))
        .min_w_0()
        .rounded(px(12.))
        .bg(p.s2)
        .border_1()
        .border_color(card_border(th))
        .when(!one_col, |d| d.w(px(right_w)).flex_none())
        .child(rail)
        .child(div().flex_1().min_w_0().flex().flex_col().px(px(12.)).children(rows));

    if one_col {
        div().flex().flex_col().gap(px(GAP)).child(left).child(kset)
    } else {
        div().flex().items_start().gap(px(GAP)).child(left).child(kset)
    }
}
