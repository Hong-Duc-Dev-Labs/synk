//! Trang Giao diện: màu, nút trượt tháo ổ (kéo thử tại chỗ), màn chấm sáng.

use super::*;
use std::time::Duration;
use synk_ui::theme::{Accent, ACCENTS};
use synk_ui::widgets::controls::Eject;
use synk_ui::widgets::truot::{self, Kind, Skin, KINDS};

const GREEN: u32 = 0x32c879;

/// `w` = bề rộng cột nội dung.
pub fn page(cx: &mut App, w: f32) -> Vec<AnyElement> {
    let lv = cx.global::<crate::khay::CfgG>().0.wave();
    let wave = card(
        cx,
        "Màn chấm sáng",
        vec![div()
            .py(px(10.))
            .child(WaveSpeed::new("set-wave", lv).inline().on_pick(|i, _, cx| {
                cx.global_mut::<crate::khay::CfgG>().0.set_wave(i);
                cx.global_mut::<crate::model::Model>().st.wave = i;
                cx.refresh_windows();
            }))
            .into_any_element()],
    );
    vec![modes(cx, w).into_any_element(), accents(cx).into_any_element(), sliders(cx, w).into_any_element(), wave.into_any_element()]
}

/// Hàng Cài đặt: tên + giải thích ở cột trái 200, điều khiển dồn phải.
fn wide(cx: &App, name: &'static str, hint: &'static str, ctl: impl IntoElement) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .child(
            div()
                .w(px(190.))
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(name))
                .child(div().text_size(px(11.)).text_color(p.t3).whitespace_normal().child(hint)),
        )
        .child(div().flex_1().min_w_0().flex().justify_end().child(ctl))
}

/// "Studio · Tối" → "Tối", "A · Lime Bento" → "Lime Bento"
fn short(name: &'static str) -> &'static str {
    name.split_once(" · ").map_or(name, |x| x.1)
}

fn modes(cx: &App, w: f32) -> Div {
    let cur = theme(cx);
    let p = &cur.css;
    let (chosen, _) = synk_ui::theme::choice(cx);
    let themes = synk_ui::theme::themes();
    // bộ màu cũ của S.ynk (a–d) đứng riêng một hàng dưới các chế độ màu
    let own = |id: char| ('a'..='d').contains(&id);
    let dark = themes.iter().find(|t| t.id == 'e').map_or(p.bg, |t| t.css.bg);
    // `block` = khối giao diện ở góc phải ô mẫu
    let cell = move |id: char, name: &'static str, bg: Rgba, block: Rgba, extra: Option<Div>| {
        let on = id == chosen;
        div()
            .id(("th", id as usize))
            .w(px(78.))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .child(
                // vòng chọn cách ô mẫu 2 px
                div().p(px(2.)).rounded(px(15.)).border_2().border_color(if on { p.t1 } else { gpui_kit::rgba(0x00000000) }).child(
                    div()
                        .relative()
                        .w(px(70.))
                        .h(px(46.))
                        .rounded(px(11.))
                        .overflow_hidden()
                        .bg(bg)
                        .border_1()
                        .border_color(p.line2)
                        .children(extra)
                        .child(div().absolute().top(px(7.)).bottom(px(7.)).right(px(7.)).w(px(38.)).rounded(px(6.)).bg(block)),
                ),
            )
            .child(div().text_center().whitespace_nowrap().text_size(px(11.)).when(on, |d| d.font_weight(FontWeight::SEMIBOLD)).text_color(if on { p.t1 } else { p.t3 }).child(name))
            .on_click(move |_, _, cx| crate::chinh::set_theme(id, cx))
    };
    let row = || div().flex().flex_wrap().justify_end().gap(px(6.));
    // Mạc Họa Kỳ đứng đầu, như app Mạc Họa Kỳ Studio
    let mut main: Vec<_> = themes.iter().filter(|t| !own(t.id)).collect();
    main.sort_by_key(|t| t.id != 'f');
    let top = row()
        .children(main.into_iter().map(|t| {
            // dấu của app Mạc Họa Kỳ
            let dot = (t.id == 'f').then(|| div().absolute().top(px(7.)).left(px(7.)).size(px(10.)).rounded(px(5.)).bg(rgb(0x48fd50)));
            // nền sáng: khối trắng trên nền xám mới thấy
            let (bg, block) = if t.id == 'h' { (rgb(0xd6d6d6), rgb(0xf7f7f7)) } else { (t.css.bg, t.css.s3) };
            cell(t.id, short(t.name), bg, block, dot)
        }))
        .child(cell(synk_ui::theme::AUTO, "Theo máy", dark, rgb(0x9a9a9a), Some(div().absolute().top_0().bottom_0().right_0().w(px(27.)).rounded_r(px(10.)).bg(rgb(0xd6d6d6)))));
    let mine = row().children(themes.iter().filter(|t| own(t.id)).map(|t| cell(t.id, short(t.name), t.sw[0], t.sw[1], None)));
    let caption = div().flex().justify_end().text_size(px(11.)).text_color(p.t3).child("Bộ màu S.ynk");
    let all = div().flex().flex_col().gap(px(10.)).child(top).child(caption).child(mine);
    wide(cx, "Chế độ màu", if w > 560. { "Theo máy: tự đổi cùng Windows." } else { "" }, all).pt(px(6.))
}

fn accents(cx: &App) -> Div {
    let cur = theme(cx);
    let p = &cur.css;
    let (_, accent) = synk_ui::theme::choice(cx);
    let dots = std::iter::once(None).chain(ACCENTS.iter().map(|c| Some(*c))).map(|c| {
        let a = c.map_or(Accent::Theme, Accent::Color);
        let on = match accent {
            Accent::Default => cur.id == synk_ui::theme::DEFAULT_ID && c == Some(synk_ui::theme::DEFAULT_ACCENT) || cur.id != synk_ui::theme::DEFAULT_ID && c.is_none(),
            x => x == a,
        };
        div()
            .id(("accent", c.map_or(0, |c| c as usize)))
            .p(px(2.))
            .flex_none()
            .rounded(px(18.))
            .border_2()
            .border_color(if on { p.t1 } else { gpui_kit::rgba(0x00000000) })
            .cursor_pointer()
            .when(c.is_none(), |d| d.tooltip(synk_ui::widgets::tip("Theo bộ màu")))
            .child(div().size(px(26.)).rounded(px(13.)).map(|d| match c {
                Some(c) => d.bg(rgb(c)),
                None => d.flex().items_center().justify_center().bg(p.s3).text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t2).child("A"),
            }))
            .on_click(move |_, _, cx| crate::chinh::set_accent(a, cx))
    });
    wide(cx, "Màu nhấn", "Dùng cho nút chính, công tắc và đường CPU.", div().flex().flex_wrap().justify_end().gap(px(6.)).children(dots))
}

fn sliders(cx: &App, w: f32) -> Div {
    let p = &theme(cx).css;
    let cur = truot::chosen(cx);
    let c = cd(cx);
    // hai cột cách 14; mỗi ô đệm 10, viền 1
    let sw = ((w - 14.) / 2. - 22.).floor().max(160.);
    let mut grid = div().flex().flex_col().gap(px(14.)).pb(px(4.));
    for pair in KINDS.chunks(2) {
        let mut line = div().flex().gap(px(14.));
        for &(kind, name, hint) in pair {
            let on = cur == kind;
            let drag = c.try_drag.filter(|d| d.0 == kind).map_or(0., |d| d.1);
            let done = c.try_done == Some(kind);
            let text = if done { "Đã ngắt · rút cáp" } else { "Trượt để tháo" };
            let max = if kind == Kind::Dot { sw - 2. - 42. - 10. } else { kind.span(sw, 52.) };
            let slider = if kind == Kind::Dot {
                Eject::new(text).done(done).drag(drag).on_down(move |_, w, cx| start(cx, w, kind, max)).into_any_element()
            } else {
                Skin::new(slot(kind), kind, text, sw, 52.).drag(drag).done(done).on_down(move |_, w, cx| start(cx, w, kind, max)).into_any_element()
            };
            line = line.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .p(px(10.))
                    .rounded(px(18.))
                    .bg(p.s1)
                    .border_1()
                    .border_color(if on { rgb(GREEN) } else { p.line })
                    .child(slider)
                    .child(
                        div()
                            .id(SharedString::from(format!("sl-{}", kind.key())))
                            .mt(px(10.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .cursor_pointer()
                            .child(div().size(px(14.)).flex_none().rounded(px(7.)).map(|d| if on { d.border_4().border_color(rgb(GREEN)) } else { d.border_1().border_color(p.t3) }))
                            .child(div().flex_none().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(name))
                            .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(11.)).text_color(p.t3).child(hint))
                            .on_click(move |_, _, cx| {
                                cx.global_mut::<crate::khay::CfgG>().0.set_slider(kind);
                                truot::choose(cx, kind);
                                cx.refresh_windows();
                            }),
                    ),
            );
        }
        grid = grid.child(line);
    }
    let sub = div().text_size(px(11.)).text_color(p.t3).pb(px(10.)).child("Kéo thử ngay tại đây. Bấm tên để dùng cho Trang chủ và khay.");
    card(cx, "Nút trượt tháo ổ", vec![div().child(sub).child(grid).into_any_element()])
}

fn slot(k: Kind) -> SharedString {
    format!("try-{}", k.key()).into()
}

/// Kéo thử: hỏi chuột 8 ms như nút thật, thả quá 80 % thì hiện "Đã ngắt" 1,8 giây. Không đụng tới ổ.
fn start(cx: &mut App, window: &mut Window, kind: Kind, max: f32) {
    if cd(cx).try_done == Some(kind) {
        return;
    }
    let s = window.scale_factor();
    let sx = crate::sys::cursor().0 as f32 / s;
    cx.spawn(async move |cx| {
        let mut x = 0f32;
        loop {
            cx.background_executor().timer(Duration::from_millis(8)).await;
            if !crate::sys::lbutton_down() {
                break;
            }
            x = (crate::sys::cursor().0 as f32 / s - sx).clamp(0., max.max(1.));
            cx.update(|cx| {
                cd_mut(cx).try_drag = Some((kind, x));
                crate::chinh::redraw(cx);
            });
        }
        let full = x > max * 0.8;
        cx.update(|cx| {
            let c = cd_mut(cx);
            c.try_drag = None;
            if full {
                c.try_done = Some(kind);
            } else if x < max * 0.03 {
                truot::nudge(cx, &slot(kind));
            }
            crate::chinh::redraw(cx);
        });
        if full {
            cx.background_executor().timer(Duration::from_millis(1800)).await;
            cx.update(|cx| {
                if cd(cx).try_done == Some(kind) {
                    cd_mut(cx).try_done = None;
                    crate::chinh::redraw(cx);
                }
            });
        }
    })
    .detach();
}
