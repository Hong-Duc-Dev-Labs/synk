//! Recent screenshots and recordings inside the tray (mock-ui TrayShots.svelte + ShotLayer.svelte):
//! strip (click = copy, right click = menu, eye = large view), context menu and preview overlay.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::{theme, Palette, FONT_MONO};
use crate::widgets::ui_text;

/// thumbnails shown when the tray is narrow / wide
const NARROW: usize = 4;
pub const MAX_ITEMS: usize = 6;
const GAP: f32 = 4.;
const HEAD: f32 = 14.;

#[derive(Clone)]
pub struct Item {
    /// full path, identifies the item across reloads
    pub key: SharedString,
    pub name: SharedString,
    pub thumb: Option<Arc<Image>>,
    pub video: bool,
    pub dur: Option<SharedString>,
    pub info: SharedString,
    pub copied: bool,
}

#[derive(Clone, Default)]
pub struct Recents {
    pub items: Vec<Item>,
    pub total: usize,
    /// open context menu: item and click position
    pub menu: Option<(SharedString, Point<Pixels>)>,
    /// item shown large
    pub view: Option<SharedString>,
    /// the delete button was pressed once
    pub armed: bool,
}

#[derive(Clone, Debug)]
pub enum Act {
    Copy(SharedString),
    Menu(SharedString, Point<Pixels>),
    CloseMenu,
    View(SharedString),
    CloseView,
    Open(SharedString),
    Reveal(SharedString),
    Delete(SharedString),
    All,
}
pub type OnShot = Rc<dyn Fn(Act, &mut Window, &mut App)>;

/// Thumbnail box for a window `vw` wide: (columns, width, height).
fn tile(vw: f32) -> (usize, f32, f32) {
    let cw = vw - 32.; // inner width of the tray
    let n = if cw >= 400. { MAX_ITEMS } else { NARROW };
    let w = ((cw - GAP * (n as f32 - 1.)) / n as f32).floor();
    (n, w, (w * 10. / 16.).round())
}

/// Height of the strip for a window `vw` wide, without the surrounding gap.
pub fn height(vw: f32) -> f32 {
    HEAD + GAP + tile(vw).2
}

fn send(on: &OnShot, a: Act) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let on = on.clone();
    move |_, w, cx| {
        cx.stop_propagation();
        on(a.clone(), w, cx)
    }
}

fn right_click(on: &OnShot, key: SharedString) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    let on = on.clone();
    move |e, w, cx| {
        cx.stop_propagation();
        on(Act::Menu(key.clone(), e.position), w, cx)
    }
}

fn black(a: f32) -> Rgba {
    Rgba { r: 0., g: 0., b: 0., a }
}

/// the library keeps the newest 60, so a full one may hold more
fn all_label(total: usize) -> String {
    if total >= 60 {
        "Tất cả 60+ ›".into()
    } else {
        format!("Tất cả {total} ›")
    }
}

pub(crate) fn strip(r: &Recents, on: &OnShot, window: &Window, cx: &App) -> Div {
    let p = &theme(cx).css;
    let (n, w, h) = tile(f32::from(window.viewport_size().width));
    let head = div()
        .h(px(HEAD))
        .flex()
        .items_center()
        .justify_between()
        .child(ui_text(9.5, false, 14., p.t3).child("GẦN ĐÂY"))
        .child(
            div()
                .id("shots-all")
                .cursor_pointer()
                .hover(|s| s.opacity(0.7))
                .child(ui_text(10., false, 14., p.t3).child(all_label(r.total)))
                .on_click(send(on, Act::All)),
        );
    let body = if r.items.is_empty() {
        div().h(px(h)).flex().items_center().child(ui_text(10.5, false, 15., p.t3).child("Chưa có ảnh hay video"))
    } else {
        div().flex().gap(px(GAP)).children(r.items.iter().take(n).enumerate().map(|(i, it)| {
            let group: SharedString = format!("shot{i}").into();
            div()
                .id(("shot", i))
                .group(group.clone())
                .relative()
                .flex_none()
                .w(px(w))
                .h(px(h))
                .rounded(px(8.))
                .overflow_hidden()
                .bg(p.s2)
                .border_1()
                .border_color(p.line)
                .hover(|s| s.border_color(p.ok))
                .cursor_pointer()
                .on_click(send(on, Act::Copy(it.key.clone())))
                .on_mouse_down(MouseButton::Right, right_click(on, it.key.clone()))
                .when_some(it.thumb.clone(), |d, im| d.child(img(im).w_full().h_full().rounded(px(7.)).object_fit(ObjectFit::Cover)))
                .when_some(it.dur.clone(), |d, t| {
                    d.child(div().absolute().left(px(3.)).bottom(px(3.)).px(px(4.)).rounded(px(4.)).bg(black(0.72)).font_family(FONT_MONO).text_size(px(8.5)).line_height(px(12.)).text_color(rgb(0xffffff)).child(format!("▶ {t}")))
                })
                .child(
                    div()
                        .id(("shot-eye", i))
                        .absolute()
                        .right(px(3.))
                        .top(px(3.))
                        .size(px(18.))
                        .rounded(px(5.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(black(0.72))
                        .opacity(0.)
                        .group_hover(group, |s| s.opacity(1.))
                        .child(ui_text(10., true, 12., rgb(0xffffff)).child("⤢"))
                        .on_click(send(on, Act::View(it.key.clone()))),
                )
                .when(it.copied, |d| {
                    d.child(div().absolute().inset_0().flex().items_center().justify_center().bg(Rgba { r: 0.02, g: 0.08, b: 0.04, a: 0.84 }).child(ui_text(10., true, 14., p.ok).child("✓ Đã chép")))
                })
        }))
    };
    div().flex_none().flex().flex_col().gap(px(GAP)).child(head).child(body)
}

const MENU_W: f32 = 186.;
const MENU_H: f32 = 4. * 28. + 9. + 10.;

/// Keep the menu inside the window.
fn place(at: Point<Pixels>, vw: f32, vh: f32) -> (f32, f32) {
    let fit = |v: f32, size: f32, room: f32| v.min(room - size - 6.).max(6.);
    (fit(f32::from(at.x), MENU_W, vw), fit(f32::from(at.y), MENU_H, vh))
}

fn menu(r: &Recents, on: &OnShot, window: &Window, p: &'static Palette) -> Option<Div> {
    let (key, at) = r.menu.clone()?;
    let video = r.items.iter().find(|i| i.key == key)?.video;
    let vs = window.viewport_size();
    let (x, y) = place(at, f32::from(vs.width), f32::from(vs.height));
    let row = |id: &'static str, text: &'static str, color: Rgba, a: Act| {
        div()
            .id(id)
            .h(px(28.))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(px(7.))
            .cursor_pointer()
            .hover(|s| s.bg(p.s3))
            .child(ui_text(11.5, false, 16., color).child(text))
            .on_click(send(on, a))
    };
    let close = on.clone();
    let close_r = on.clone();
    Some(
        div()
            .absolute()
            .inset_0()
            .occlude()
            .child(
                div()
                    .id("shot-menu-back")
                    .absolute()
                    .inset_0()
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| close(Act::CloseMenu, w, cx))
                    .on_mouse_down(MouseButton::Right, move |_, w, cx| close_r(Act::CloseMenu, w, cx)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(MENU_W))
                    .occlude()
                    .flex()
                    .flex_col()
                    .p(px(4.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(p.line2)
                    .bg(p.s2)
                    .child(row("sm-copy", if video { "Chép file video" } else { "Chép ảnh" }, p.t1, Act::Copy(key.clone())))
                    .child(row("sm-open", "Mở", p.t1, Act::Open(key.clone())))
                    .child(row("sm-find", "Tìm file trong thư mục", p.t1, Act::Reveal(key.clone())))
                    .child(div().h(px(1.)).my(px(4.)).mx(px(4.)).bg(p.line))
                    .child(row("sm-del", if r.armed { "Bấm lần nữa để xoá" } else { "Chuyển vào Thùng rác" }, p.bad, Act::Delete(key))),
            ),
    )
}

fn preview(r: &Recents, on: &OnShot, p: &'static Palette) -> Option<Div> {
    let it = r.items.iter().find(|i| Some(&i.key) == r.view.as_ref())?;
    let btn = |id: &'static str, text: SharedString, pri: bool, a: Act| {
        div()
            .id(id)
            .flex_1()
            .h(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .border_1()
            .border_color(if pri { p.ok } else { p.line })
            .bg(if pri { p.ok } else { p.s2 })
            .hover(|s| s.opacity(0.85))
            .child(ui_text(11., true, 15., if pri { rgb(0x06140a) } else { p.t1 }).child(text))
            .on_click(send(on, a))
    };
    let copy = Act::Copy(it.key.clone());
    Some(
        div()
            .absolute()
            .inset(px(1.))
            .occlude()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(14.))
            .rounded(px(24.))
            .border_1()
            .border_color(p.line2)
            .bg(p.s1)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(ui_text(11., false, 16., p.t2).child(it.name.clone())))
                    .child(
                        div()
                            .id("sv-close")
                            .size(px(22.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(|s| s.bg(p.s3))
                            .child(ui_text(11., false, 14., p.t3).child("✕"))
                            .on_click(send(on, Act::CloseView)),
                    ),
            )
            .child(
                div()
                    .id("sv-img")
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .rounded(px(8.))
                    .overflow_hidden()
                    .bg(rgb(0x07080b))
                    .cursor_pointer()
                    .on_click(send(on, copy.clone()))
                    .on_mouse_down(MouseButton::Right, right_click(on, it.key.clone()))
                    .when_some(it.thumb.clone(), |d, im| d.child(img(im).absolute().inset_0().size_full().object_fit(ObjectFit::Contain))),
            )
            .child(div().font_family(FONT_MONO).text_size(px(10.)).text_color(p.t3).child(it.info.clone()))
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .child(btn("sv-copy", if it.copied { "✓ Đã chép".into() } else { "Chép".into() }, true, copy))
                    .child(btn("sv-open", "Mở".into(), false, Act::Open(it.key.clone())))
                    .child(btn("sv-find", "Tìm file".into(), false, Act::Reveal(it.key.clone())))
                    .child(btn("sv-del", if r.armed { "Xoá?".into() } else { "Xoá".into() }, false, Act::Delete(it.key.clone()))),
            ),
    )
}

/// Preview below, menu on top.
pub(crate) fn overlays(r: &Recents, on: &OnShot, window: &Window, cx: &App) -> Vec<Div> {
    let p = &theme(cx).css;
    preview(r, on, p).into_iter().chain(menu(r, on, window, p)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn strip_grows_with_the_tray() {
        assert_eq!(tile(296.), (4, 63., 39.));
        assert_eq!(tile(560.).0, 6);
        assert_eq!(height(296.), 57.);
    }

    #[::core::prelude::v1::test]
    fn menu_stays_inside_the_window() {
        let (x, y) = place(point(px(290.), px(520.)), 296., 540.);
        assert_eq!((x, y), (296. - MENU_W - 6., 540. - MENU_H - 6.));
        assert_eq!(place(point(px(1.), px(1.)), 296., 540.), (6., 6.));
    }
}
