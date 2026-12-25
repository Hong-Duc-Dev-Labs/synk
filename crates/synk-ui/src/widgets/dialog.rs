//! Hộp thoại chung (Dialog.svelte + ui-standard.css .dlg…): tiêu đề, danh sách, chữ phụ, 1–3 nút.
//! Esc = Huỷ, Enter = nút chính: cửa sổ gọi [`begin`] mỗi lượt vẽ và [`key`] khi có phím.

use super::controls::{Btn, BtnKind};
use super::{label, ui_text};
use crate::icons::icon;
use crate::theme::{alpha, skin, theme};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[derive(IntoElement)]
pub struct Dialog {
    title: SharedString,
    body: Option<SharedString>,
    list: Vec<SharedString>,
    ok: SharedString,
    alt: Option<SharedString>,
    /// None = hộp 1 nút (say)
    cancel: Option<SharedString>,
    danger: bool,
    enter: bool,
    w: f32,
    on_pick: Option<Pick>,
}

type Pick = std::rc::Rc<dyn Fn(&'static str, &mut Window, &mut App)>;

/// Hộp thoại đang hiện (đặt lúc vẽ) → cửa sổ chuyển Esc / Enter về đúng hộp.
#[derive(Default)]
struct Shown(Option<(Pick, bool)>);
impl Global for Shown {}

/// Gọi đầu mỗi lượt vẽ của cửa sổ: lượt này có hộp thoại nào thì hộp đó tự ghi lại.
pub fn begin(cx: &mut App) {
    cx.default_global::<Shown>().0 = None;
}

/// Phím bấm khi có hộp thoại: Esc = Huỷ, Enter = nút chính (trừ hộp nguy hiểm). true = đã có hộp giữ phím.
pub fn key(k: &str, held: bool, window: &mut Window, cx: &mut App) -> bool {
    let Some((pick, enter)) = cx.try_global::<Shown>().and_then(|s| s.0.clone()) else { return false };
    match k {
        "escape" => pick("cancel", window, cx),
        "enter" if enter && !held => pick("ok", window, cx),
        _ => {}
    }
    true
}

impl Dialog {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self { title: title.into(), body: None, list: vec![], ok: "Đồng ý".into(), alt: None, cancel: Some("Huỷ".into()), danger: false, enter: true, w: 400., on_pick: None }
    }
    pub fn body(mut self, b: impl Into<SharedString>) -> Self {
        self.body = Some(b.into());
        self
    }
    pub fn list(mut self, l: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.list = l.into_iter().map(Into::into).collect();
        self
    }
    pub fn ok(mut self, t: impl Into<SharedString>) -> Self {
        self.ok = t.into();
        self
    }
    pub fn alt(mut self, t: impl Into<SharedString>) -> Self {
        self.alt = Some(t.into());
        self
    }
    pub fn cancel(mut self, t: Option<SharedString>) -> Self {
        self.cancel = t;
        self
    }
    pub fn danger(mut self, d: bool) -> Self {
        self.danger = d;
        self
    }
    /// Có cho Enter = nút chính không (hộp nguy hiểm thì luôn không).
    pub fn enter(mut self, v: bool) -> Self {
        self.enter = v;
        self
    }
    /// Bấm nút: "ok" · "alt" · "cancel".
    pub fn on_pick(mut self, f: impl Fn(&'static str, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(std::rc::Rc::new(f));
        self
    }
    /// Bề rộng hộp (CSS: min(400px, 100%) — khung cha hẹp thì truyền bề rộng còn lại).
    pub fn width(mut self, w: f32) -> Self {
        self.w = w;
        self
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let th = theme(cx);
        let s = skin::dialog(th);
        let inner = self.w - 34.;
        let pick = self.on_pick.clone();
        if let Some(f) = pick.clone() {
            cx.default_global::<Shown>().0 = Some((f, self.enter && !self.danger));
        }
        let th = theme(cx);
        let p = &th.css;
        let cb = move |b: Btn, id: &'static str| match pick.clone() {
            Some(f) => b.on_click(move |_, w, cx| f(id, w, cx)),
            None => b,
        }; // đệm 16×2 + viền 1×2
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .w(px(self.w))
            .p(px(16.))
            .border_1()
            .border_color(s.border)
            .rounded(px(18.))
            .bg(s.bg)
            .shadow(vec![BoxShadow {
                color: Rgba { r: 0., g: 0., b: 0., a: 0.5 }.into(),
                offset: point(px(0.), px(24.)),
                blur_radius: px(30.), // CSS blur 60 = 2σ; GPUI blur_radius = σ
                spread_radius: px(0.),
                inset: false,
            }])
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(self.danger, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .size(px(26.))
                                .rounded(px(13.))
                                .bg(alpha(p.bad, 0.16))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon("warn", 15., p.bad)),
                        )
                    })
                    .child(label(window, self.title, 15., true, 19.5, s.title)),
            )
            .when(!self.list.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .py(px(8.))
                        .px(px(10.))
                        .rounded(px(8.))
                        .bg(s.list_bg)
                        .children(self.list.into_iter().map(|t| ui_text(11., true, 15.95, s.list_fg).child(t))),
                )
            })
            .when_some(self.body, |d, b| d.child(ui_text(11., false, 16.5, s.body).w(px(inner)).whitespace_normal().child(b)))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .mt(px(4.))
                    .when_some(self.cancel, |d, c| d.child(cb(Btn::new("dlg-cancel", c).ghost().min_w(84.), "cancel")))
                    .when_some(self.alt, |d, a| d.child(cb(Btn::new("dlg-alt", a).min_w(84.), "alt")))
                    .child(cb(
                        Btn::new("dlg-ok", self.ok)
                            .kind(if self.danger { BtnKind::DlgDanger } else { BtnKind::Pri })
                            .min_w(84.),
                        "ok",
                    )),
            )
    }
}

/// Nền mờ sau hộp thoại (`.dlg-back` rgba(7,8,11,.6); CSS còn blur 6 px — GPUI chưa có làm mờ nền, bỏ qua).
pub fn backdrop() -> Div {
    div().occlude().size_full().p(px(16.)).flex().items_center().justify_center().bg(Rgba { r: 7. / 255., g: 8. / 255., b: 11. / 255., a: 0.6 })
}
