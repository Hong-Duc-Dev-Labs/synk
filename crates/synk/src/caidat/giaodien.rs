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
    vec![colors(cx).into_any_element(), sliders(cx, w).into_any_element(), wave.into_any_element()]
}

fn colors(cx: &App) -> Div {
    let cur = theme(cx);
    let p = &cur.css;
    let (chosen, accent) = synk_ui::theme::choice(cx);
    let themes = synk_ui::theme::themes();
    // "Theo máy" vẽ bằng màu của nền đang áp
    let auto = [(synk_ui::theme::AUTO, "Theo máy", *cur)];
    // bộ màu cũ của S.ynk (a–d) đứng riêng một hàng dưới các chế độ màu
    let own = |id: char| ('a'..='d').contains(&id);
    let cell = |(id, name, t): (char, &'static str, &synk_ui::theme::Theme)| {
        let on = id == chosen;
        div()
            .id(("th", id as usize))
            .w(px(96.))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .child(
                div()
                    .w(px(76.))
                    .h(px(50.))
                    .p(px(8.))
                    .rounded(px(12.))
                    .bg(t.css.bg)
                    .border_1()
                    .border_color(if on { rgb(GREEN) } else { p.line2 })
                    .flex()
                    .flex_col()
                    .justify_between()
                    .child(div().h(px(16.)).rounded(px(5.)).bg(t.css.s2))
                    .child(div().flex().gap(px(4.)).children(t.sw[1..].iter().map(|c| div().size(px(9.)).rounded(px(5.)).bg(*c)))),
            )
            .child(div().text_center().text_size(px(10.)).when(on, |d| d.font_weight(FontWeight::SEMIBOLD)).text_color(if on { p.t1 } else { p.t2 }).child(name))
            .on_click(move |_, _, cx| crate::chinh::set_theme(id, cx))
    };
    let row = || div().flex().flex_wrap().gap(px(12.)).pb(px(4.));
    let modes = row().pt(px(8.)).children(auto.iter().map(|(id, name, t)| (*id, *name, t)).chain(themes.iter().filter(|t| !own(t.id)).map(|t| (t.id, t.name, t))).map(cell));
    let caption = div().pt(px(6.)).pb(px(6.)).text_size(px(11.)).text_color(p.t2).child("Bộ màu S.ynk");
    let mine = row().children(themes.iter().filter(|t| own(t.id)).map(|t| (t.id, t.name, t)).map(cell));
    let dots = std::iter::once(None).chain(ACCENTS.iter().map(|c| Some(*c))).map(|c| {
        let a = c.map_or(Accent::Theme, Accent::Color);
        let on = match accent {
            Accent::Default => cur.id == synk_ui::theme::DEFAULT_ID && c == Some(synk_ui::theme::DEFAULT_ACCENT) || cur.id != synk_ui::theme::DEFAULT_ID && c.is_none(),
            x => x == a,
        };
        div()
            .id(("accent", c.map_or(0, |c| c as usize)))
            .size(px(26.))
            .flex_none()
            .rounded(px(13.))
            .flex()
            .items_center()
            .justify_center()
            .border_2()
            .border_color(if on { p.t1 } else { gpui_kit::rgba(0x00000000) })
            .cursor_pointer()
            .child(div().size(px(18.)).rounded(px(9.)).map(|d| match c {
                Some(c) => d.bg(rgb(c)),
                None => d.flex().items_center().justify_center().bg(p.s3).text_size(px(10.)).text_color(p.t2).child("A"),
            }))
            .on_click(move |_, _, cx| crate::chinh::set_accent(a, cx))
    });
    let accents = div().flex().items_center().gap(px(8.)).pt(px(10.)).pb(px(4.)).child(div().w(px(96.)).text_size(px(11.)).text_color(p.t2).child("Màu nhấn")).children(dots);
    card(cx, "Màu giao diện", vec![modes.into_any_element(), caption.into_any_element(), mine.into_any_element(), accents.into_any_element()])
}

fn sliders(cx: &App, w: f32) -> Div {
    let p = &theme(cx).css;
    let cur = truot::chosen(cx);
    let c = cd(cx);
    // thẻ đệm 16, viền 1; hai cột cách 14; mỗi ô đệm 10, viền 1
    let sw = ((w - 34. - 14.) / 2. - 22.).floor().max(160.);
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
