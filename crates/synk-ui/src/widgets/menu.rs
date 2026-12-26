//! Menu nổi (themes.css .thm-menu — menu chủ đề; BentoMenu dùng cùng khung). Mục: ô màu, tên, dấu tích.

use super::label;
use crate::icons::icon;
use crate::theme::{theme, themes};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Khung menu: nền s2, viền line2, bo 14, đệm 6, khe 2, bóng 0 18 50 .55.
pub fn menu_box(cx: &App) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .min_w(px(220.))
        .p(px(6.))
        .border_1()
        .border_color(p.line2)
        .rounded(px(14.))
        .bg(p.s2)
        .shadow(vec![BoxShadow {
            color: Rgba { r: 0., g: 0., b: 0., a: 0.55 }.into(),
            offset: point(px(0.), px(18.)),
            blur_radius: px(25.), // CSS blur 50 = 2σ; GPUI blur_radius = σ
            spread_radius: px(0.),
            inset: false,
        }])
}

/// Menu chủ đề màu (ThemeMenu.svelte), chủ đề đang dùng có dấu tích.
#[derive(IntoElement, Default)]
pub struct ThemeMenu {
    on_pick: Option<std::rc::Rc<dyn Fn(char, &mut Window, &mut App)>>,
}

impl ThemeMenu {
    pub fn new() -> Self {
        Self::default()
    }
    /// bấm 1 chủ đề (id 'a'…'d')
    pub fn on_pick(mut self, f: impl Fn(char, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(std::rc::Rc::new(f));
        self
    }
}

impl RenderOnce for ThemeMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let cur = theme(cx);
        let p = cur.css;
        let pick = self.on_pick.clone();
        menu_box(cx).children(themes().iter().map(|t| {
            let on = t.id == cur.id;
            let pick = pick.clone();
            let tid = t.id;
            div()
                .id(("thm", t.id as usize))
                .flex()
                .items_center()
                .gap(px(10.))
                .py(px(7.))
                .px(px(9.))
                .rounded(px(8.))
                .cursor_pointer()
                .hover(|s| s.bg(p.s3))
                .child(div().flex().flex_none().gap(px(3.)).children(t.sw.iter().map(|c| {
                    // box-shadow inset 1px rgba(255,255,255,.22) = viền 1 px phủ lên nền
                    div().size(px(12.)).rounded(px(6.)).bg(*c).border_1().border_color(Rgba { r: 1., g: 1., b: 1., a: 0.22 })
                })))
                .child(div().flex_1().child(label(window, t.name, 12.5, true, 18.125, if on { p.t1 } else { p.t2 })))
                .when(on, |d| d.child(icon("check", 12., p.ok)))
                .when_some(pick, move |d, f| d.on_click(move |_, w, cx| f(tid, w, cx)))
        }))
    }
}
