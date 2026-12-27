//! Các ô Trang chủ theo bản web đã duyệt (Bento.svelte + xep-the.ts + SysDisk.svelte + Mixer.svelte):
//! thẻ thiết bị ảnh to, ổ đĩa, bộ trộn âm thanh, nút trượt tháo ổ.

use super::*;
use crate::widgets::text_width;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Cao thật của ô ở khung hình trước: bento chia chiều cao nên lúc dựng chưa biết.
pub(super) struct Seen(AtomicU32);

impl Seen {
    const fn new(h: u32) -> Self {
        Self(AtomicU32::new(h))
    }
    fn get(&self) -> f32 {
        self.0.load(Relaxed) as f32
    }
    fn probe(&'static self) -> impl IntoElement {
        canvas(
            move |b, window, _| {
                let h = f32::from(b.size.height).round() as u32;
                // đổi bố cục, đổi cỡ cửa sổ: vẽ lại ngay với chiều cao đúng
                if self.0.swap(h, Relaxed) != h {
                    window.on_next_frame(|window, _| window.refresh());
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }
}

static DEV_H: Seen = Seen::new(269);
static DISK_H: Seen = Seen::new(64);
static MIX_H: Seen = Seen::new(64);

// ---------------------------------------------------------------- thẻ thiết bị

const GAP: f32 = 14.;
/// Chữ thẻ thiết bị: tên 19 + khe 4 + hàng nút 26
const INFO_H: f32 = 49.;

/// Cách đặt ảnh trong thẻ `w` × `h`, chừa chỗ cho khối chữ rộng `iw`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    w: f32,
    h: f32,
    /// ảnh nằm ngang (bản xoay 90°)
    wide: bool,
    /// ảnh nằm trên chữ thay vì bên trái
    tall: bool,
}

/// Chọn cách xếp cho ảnh to nhất. `ratio` = rộng / cao của ảnh dọc.
fn fit(w: f32, h: f32, iw: f32, ratio: f32, upright: bool) -> Fit {
    let one = |w: f32, h: f32, tall: bool| {
        let (w, h) = (w.max(0.), h.max(0.));
        let up = w.min(h * ratio);
        let flat = if upright { 0. } else { w.min(h / ratio) };
        let f = if flat > up { Fit { w: flat, h: flat * ratio, wide: true, tall } } else { Fit { w: up, h: up / ratio, wide: false, tall } };
        (f, f.w * f.h)
    };
    let (row, a) = one(w - iw - GAP, h, false);
    let (col, b) = one(w, h - INFO_H - GAP, true);
    if b > a { col } else { row }
}

/// Số thẻ từng hàng: tối đa 3 thẻ một hàng, không để một thẻ đứng lẻ.
fn dev_rows(n: usize, w: f32) -> Vec<usize> {
    let max = if w >= 560. { 3 } else if w >= 380. { 2 } else { 1 };
    let rows = n.div_ceil(max).max(1);
    (0..rows).map(|r| n / rows + usize::from(r < n % rows)).collect()
}

impl Home {
    /// Cao tối thiểu của ô Thiết bị khi các ô xếp 1 cột (không có bento để chia chiều cao).
    pub(super) fn devs_h(&self, w: f32) -> f32 {
        dev_rows(self.st.devices.len(), w - 22.).len() as f32 * 100. + 22.
    }

    pub(super) fn devs(&self, w: f32, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let th = theme(cx);
        let p = &th.css;
        let st = self.st.clone();
        let iw = (w - 22.).max(120.); // đệm 10 × 2 + viền 1 × 2
        let rows = dev_rows(st.devices.len(), iw);
        let ch = ((DEV_H.get() - 22. - 8. * (rows.len() as f32 - 1.)) / rows.len() as f32).floor().max(72.);
        let mut grid = div().id("dgrid").flex().flex_col().gap(px(8.)).flex_1().min_h_0().overflow_y_scroll();
        if st.devices.is_empty() {
            grid = grid.child(ui_text(11., false, 15.95, p.t3).py(px(16.)).px(px(8.)).child("Chưa cắm thiết bị S.ynk hỗ trợ. Cắm dây hoặc đầu thu rồi chờ vài giây."));
        }
        let mut i = 0;
        for n in rows {
            let cw = ((iw - 8. * (n as f32 - 1.)) / n.max(1) as f32).floor();
            let mut line = div().flex().flex_none().gap(px(8.)).h(px(ch));
            for _ in 0..n {
                line = line.child(self.dev(i, cw, ch, window, cx));
                i += 1;
            }
            grid = grid.child(line);
        }
        self.card("hdev", th).relative().flex().flex_col().p(px(10.)).child(grid).child(DEV_H.probe())
    }

    fn dev(&self, i: usize, cw: f32, ch: f32, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let p = &theme(cx).css;
        let d = &self.st.devices[i];
        let fa = self.on_dev_act.clone();
        let mono = |s: &SharedString| text_width(window, s, crate::theme::FONT_MONO, 10., false);
        let ui = |s: &SharedString| text_width(window, s, crate::theme::FONT_UI, 11., false);

        // trạng thái + bề rộng của nó (để chừa chỗ, ảnh lấy phần còn lại)
        let (status, sw) = match d.gauge {
            Some((u, t, full, hot)) => {
                let (a, b): (SharedString, SharedString) = (format!("{u}%").into(), t.map_or("—".into(), |t| format!("{t}°C").into()));
                (crate::widgets::controls::drive_gauge(window, cx, u, t, full, hot, 18., 10.), 18. * 2.25 + 16. + ui(&a) + ui(&b))
            }
            None => {
                let col = if d.low { p.warn } else { p.t2 };
                let e = div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .when_some(d.battery, |e, (b, c)| e.child(crate::widgets::controls::pin(cx, b, c, 17.)))
                    .when_some(d.led, |e, c| e.child(div().size(px(8.)).rounded(px(4.)).bg(c)))
                    .child(mono_label(window, d.status.clone(), 10., false, 14.5, col));
                let lead = if d.battery.is_some() { 27.2 + 6. } else if d.led.is_some() { 14. } else { 0. };
                (e, lead + mono(&d.status))
            }
        };
        let (quick, qw) = self.dev_quick(i, d, fa, window, cx);
        let name_w = text_width(window, &d.name, crate::theme::FONT_UI, 13., true);
        // nút nhanh không đủ chỗ cạnh trạng thái thì khối chữ rộng tối đa bằng thẻ
        let info_w = (name_w.max(sw + if qw > 0. { 8. + qw } else { 0. }) + 2.).min(cw - 28.);

        let fo = self.on_dev_open.clone();
        let id = d.id.clone();
        let (ratio, upright) = crate::devimg::shape(&d.id);
        let f = fit(cw - 28., ch - 20., info_w, ratio, upright);
        let pic = match crate::devimg::dev_card(&d.id, f.wide) {
            Some(im) => div().flex_none().w(px(f.w)).h(px(f.h)).child(img(im).size_full().object_fit(ObjectFit::Contain)),
            None => {
                let ico = if d.id.starts_with("bt:") { "au-bt" } else if d.gauge.is_some() { "drive" } else { "tab-dev" };
                let ico = if ico == "drive" { crate::icons::lin("backup", 34., p.t3).into_any_element() } else { icon(ico, 34., p.t3).into_any_element() };
                div().flex_none().size(px(48.)).flex().items_center().justify_center().child(ico)
            }
        };
        let tall = f.tall && crate::devimg::dev_card(&d.id, false).is_some();
        let info = div()
            .flex_none()
            .w(px(info_w))
            .flex()
            .flex_col()
            .gap(px(4.))
            .when(tall, |e| e.items_center())
            .child(clip(ui_text(13., true, 18.85, p.t1)).max_w_full().child(d.name.clone()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_h(px(22.))
                    .child(status)
                    // nút nhanh nằm trong thẻ bấm được: chặn sự kiện để không mở trang thiết bị
                    .children(quick.map(|q| div().id(("dquick", i)).flex_none().on_click(|_, _, cx| cx.stop_propagation()).child(q))),
            );
        div()
            .id(("dcard", i))
            .w(px(cw))
            .h_full()
            .flex_none()
            .overflow_hidden()
            .flex()
            .when(tall, |e| e.flex_col().justify_center().p(px(10.)))
            .when(!tall, |e| e.px(px(GAP)).py(px(10.)))
            .items_center()
            .gap(px(GAP))
            .rounded(px(14.))
            .bg(p.s3)
            .hover(|s| s.bg(p.s1))
            .cursor_pointer()
            .when_some(fo, |e, f| e.on_click(move |_, w, cx| f(id.clone(), w, cx)))
            .child(pic)
            .child(info)
    }

    /// Nút nhanh của thẻ (DevQuick.svelte) và bề rộng của nó.
    fn dev_quick(&self, i: usize, d: &DevCard, fa: Option<OnDevAct>, window: &Window, cx: &mut App) -> (Option<AnyElement>, f32) {
        let p = &theme(cx).css;
        let ui = |s: &str| text_width(window, &s.to_string().into(), crate::theme::FONT_UI, 11., false);
        // .seg: nút tròn 22 mono 11; đang chọn nền nhấn chữ đen; kênh trống mờ .3
        let seg = |items: Vec<(bool, SharedString)>, on: Option<usize>, mk: fn(usize) -> DevAct, base: usize| {
            let w = items.len() as f32 * 23. + 3.;
            let mut r = div().flex().flex_none().gap(px(1.)).p(px(2.)).rounded(px(999.)).bg(p.s3);
            for (k, (en, what)) in items.into_iter().enumerate() {
                let a = fa.clone();
                let sel = on == Some(k);
                r = r.child(
                    div()
                        .id(("dq", base + i * 16 + k))
                        .size(px(22.))
                        .rounded(px(11.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(sel, |e| e.bg(p.ok))
                        .when(!en, |e| e.opacity(0.3))
                        .when(en, |e| e.cursor_pointer())
                        .when(en && !sel, |e| e.hover(|s| s.bg(p.s1)))
                        .tooltip(tip(what))
                        .child(mono_label(window, (k + 1).to_string(), 11., sel, 15.95, if sel { rgb(0x000000) } else { p.t2 }))
                        .when_some(a.filter(|_| en), |e, a| e.on_click(move |_, w, cx| a(mk(k), w, cx))),
                );
            }
            (Some(r.into_any_element()), w)
        };
        match &d.quick {
            DevQuick::Dpi(v, on) if !v.is_empty() => seg(v.iter().map(|x| (true, SharedString::from(format!("{x} DPI")))).collect(), *on, DevAct::Dpi, 0),
            DevQuick::Switch(ch, on) if !ch.is_empty() => seg(ch.clone(), *on, DevAct::Switch, 1000),
            DevQuick::Mute(m) => {
                let m = *m;
                let (bg, fg, t) = if m { (alpha(p.bad, 0.22), p.bad, "Tắt") } else { (p.s3, p.t1, "Bật") };
                let e = div()
                    .id(("mute", i))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(4.))
                    .h(px(26.))
                    .pl(px(6.))
                    .pr(px(8.))
                    .rounded(px(999.))
                    .bg(bg)
                    .cursor_pointer()
                    .child(icon(if m { "dq-mic-off" } else { "dq-mic" }, 12., fg))
                    .child(label(window, t, 11., false, 15.95, fg))
                    .when_some(fa, |e, a| e.on_click(move |_, w, cx| a(DevAct::Mute(!m), w, cx)));
                (Some(e.into_any_element()), ui(t) + 30.)
            }
            DevQuick::Eq { cur, groups, open } => {
                let open = *open;
                let a = fa.clone();
                let (okb, ok) = (alpha(p.ok, 0.45), p.ok);
                let text = if cur.is_empty() { SharedString::from("EQ") } else { cur.clone() };
                let w = (ui(&text) + 56.).min(150.);
                let btn = div()
                    .id(("eqb", i))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .h(px(28.))
                    .max_w(px(150.))
                    .pl(px(9.))
                    .pr(px(6.))
                    .rounded(px(999.))
                    .bg(if open { p.s1 } else { p.s3 })
                    .border_1()
                    .border_color(if open { okb } else { p.line2 })
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.s1).border_color(okb))
                    .child(icon("dq-eq", 13., ok))
                    .child(clip(ui_text(11., false, 15.95, p.t1)).child(text))
                    .child(icon("dq-caret", 14., p.t3))
                    .when_some(a, |e, a| e.on_click(move |_, w, cx| a(DevAct::EqMenu(!open), w, cx)));
                let mut wrap = div().relative().flex_none().child(btn);
                if open {
                    let a_out = fa.clone();
                    let mut m = crate::widgets::menu::menu_box(cx).min_w(px(190.)).max_h(px(420.));
                    for (g, items) in groups {
                        m = m.child(ui_text(10., true, 14.5, p.t3).px(px(9.)).pt(px(6.)).pb(px(2.)).child(g.to_uppercase()));
                        for (k, (n, _why)) in items.iter().enumerate() {
                            let on = n == cur;
                            let a = fa.clone();
                            let n2 = n.clone();
                            m = m.child(pick_row(window, cx, format!("eqm-{g}-{k}"), n.clone(), on).when_some(a, |e, a| e.on_click(move |_, w, cx| a(DevAct::EqPick(n2.clone()), w, cx))));
                        }
                    }
                    wrap = wrap.child(
                        deferred(
                            anchored().anchor(Anchor::TopLeft).snap_to_window_with_margin(px(8.)).child(
                                div()
                                    .id(("eqm", i))
                                    .occlude()
                                    .on_mouse_down_out(move |_, w, cx| {
                                        if let Some(a) = &a_out {
                                            a(DevAct::EqMenu(false), w, cx)
                                        }
                                    })
                                    .child(m.id("eqm-list").overflow_y_scroll()),
                            ),
                        )
                        .with_priority(10),
                    );
                }
                (Some(wrap.into_any_element()), w)
            }
            DevQuick::Drive(l, b) => (Some(b.view(("ddrv", i), *l, 26., window, cx, fa).into_any_element()), ui(b.text()) + 26.),
            _ => (None, 0.),
        }
    }

    // ------------------------------------------------------------ ổ đĩa (SysDisk.svelte)

    pub(super) fn sysdisk(&self, w: f32, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let th = theme(cx);
        let p = &th.css;
        let st = &self.st;
        let roomy = DISK_H.get() > 96.;
        let Some(d) = st.disks.iter().find(|d| d.letter == st.disk).or(st.disks.first()) else {
            return self.card("dsk", th).relative().child(DISK_H.probe());
        };
        let act = |id: &'static str, text: &'static str, pri: bool, a: DiskAct| {
            let f = self.on_disk.clone();
            let (bg, fg) = if pri { (p.ok, rgb(0x111111)) } else { (p.s3, p.t1) };
            div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .h(px(24.))
                .px(px(12.))
                .rounded(px(12.))
                .bg(bg)
                .cursor_pointer()
                .hover(|s| s.opacity(0.88))
                .child(label(window, text, 11., true, 15.95, fg))
                .when_some(f, |e, f| e.on_click(move |_, w, cx| f(a, w, cx)))
        };
        let chips = div().id("dsk-chips").flex().min_w_0().overflow_x_scroll().gap(px(4.)).p(px(3.)).rounded(px(999.)).bg(p.s3).children(st.disks.iter().map(|x| {
            let on = x.letter == d.letter;
            let full = x.pct();
            let fg = if on { rgb(0x111111) } else { p.t2 };
            let (f, l) = (self.on_disk.clone(), x.letter);
            div()
                .id(("dsk-c", l as usize))
                .flex()
                .flex_col()
                .flex_none()
                .items_center()
                .gap(px(2.))
                .w(px(32.))
                .h(px(19.))
                .pt(px(2.))
                .rounded(px(10.))
                .cursor_pointer()
                .when(on, |e| e.bg(p.ok))
                .when(!on, |e| e.hover(|s| s.bg(p.s1)))
                .tooltip(tip(format!("{l}: {} · đã dùng {full}%", x.name)))
                .child(mono_label(window, format!("{l}:"), 11., true, 11., fg))
                .child(div().w(px(18.)).h(px(2.)).rounded(px(1.)).bg(alpha(fg, 0.25)).child(div().h_full().w(relative(full as f32 / 100.)).rounded(px(1.)).bg(if full >= 90 && !on { p.bad } else { fg })))
                .when_some(f, |e, f| e.on_click(move |_, w, cx| f(DiskAct::Pick(l), w, cx)))
        }));
        let used = d.total.saturating_sub(d.free);
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .child(chips)
            .child(mono_label(window, size_text(used), 17., false, 20., p.t1).flex_none())
            .when(w > 380., |e| e.child(mono_label(window, format!("/ {}", size_text(d.total)), 10., false, 14.5, p.t3).flex_none().mt(px(4.))))
            .child(div().flex_1())
            .child(if d.system { act("dsk-scan", "Quét rác", true, DiskAct::Scan) } else { act("dsk-open", "Mở ổ", false, DiskAct::Open(d.letter)) });
        let total = d.total.max(1) as f32;
        let bit = |b: u64| div().flex_grow(b as f32 / total).flex_shrink(1.).flex_basis(px(0.)).h_full().rounded(px(3.));
        let bar = div()
            .flex()
            .flex_none()
            .gap(px(2.))
            .h(px(8.))
            .children(d.parts.iter().enumerate().map(|(k, x)| bit(x.bytes).id(("dsk-p", k)).min_w(px(3.)).bg(x.color).tooltip(tip(format!("{} · {}", x.name, size_text(x.bytes))))))
            .child(bit(d.free).id("dsk-free").overflow_hidden().tooltip(tip(format!("Trống · {}", size_text(d.free)))).child(div().size_full().bg(pattern_slash(p.s3, 2.1, 2.1))));
        let legend = roomy.then(|| {
            div()
                .flex()
                .flex_wrap()
                .overflow_hidden()
                .gap_x(px(10.))
                .gap_y(px(2.))
                .children(d.parts.iter().map(|x| (x.name.clone(), x.bytes, x.color)).chain([("Trống".into(), d.free, p.s3)]).map(|(n, b, c)| {
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(4.))
                        .child(div().size(px(6.)).rounded(px(3.)).bg(c))
                        .child(label(window, n, 10., false, 14.5, p.t3))
                        .child(mono_label(window, size_text(b), 10., false, 14.5, p.t2))
                }))
        });
        self.card("dsk", th).relative().flex().flex_col().justify_center().gap(px(7.)).px(px(11.)).child(head).child(bar).children(legend).child(DISK_H.probe())
    }

    // ------------------------------------------------------------ bộ trộn (Mixer.svelte)

    pub(super) fn mixer(&self, w: f32, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let th = theme(cx);
        let p = &th.css;
        let m = &self.st.mix;
        let roomy = MIX_H.get() > 112.;
        let act = |a: MixAct| {
            let f = self.on_mix.clone();
            move |w: &mut Window, cx: &mut App| {
                if let Some(f) = &f {
                    f(a.clone(), w, cx)
                }
            }
        };
        let app_icon = |a: &MixRow, sz: f32, base: &'static str| {
            let toggle = act(MixAct::Mute(Some(a.key.clone()), !a.muted));
            let (fw, key, vol) = (self.on_mix.clone(), a.key.clone(), a.vol);
            div()
                .id(SharedString::from(format!("{base}-{}", a.key)))
                .size(px(sz))
                .flex_none()
                .rounded(px(sz * 0.32))
                .flex()
                .items_center()
                .justify_center()
                .bg(a.bg)
                .border_1()
                .border_color(alpha(a.fg, if a.peak > 0.05 && !a.muted { 0.6 } else { 0. }))
                .when(a.muted, |e| e.opacity(0.35))
                .cursor_pointer()
                .tooltip(tip(format!("{} · {}. Bấm để tắt / bật tiếng, lăn chuột để chỉnh.", a.name, if a.muted { "đã tắt tiếng".to_string() } else { format!("{:.0}", vol * 100.) })))
                .child(ui_text(if sz < 20. { 9. } else { 10. }, true, sz - 2., a.fg).child(a.short.clone()))
                .on_click(move |_, w, cx| toggle(w, cx))
                .on_scroll(move |e, w, cx| {
                    cx.stop_propagation();
                    let up = f32::from(e.delta.pixel_delta(px(20.)).y);
                    if let (Some(f), true) = (&fw, up != 0.) {
                        f(MixAct::Vol(Some(key.clone()), (vol + 0.02 * up.signum()).clamp(0., 1.)), w, cx)
                    }
                })
        };
        // mức tiếng thật ra loa trong ~1,7 giây gần nhất, mới nhất nằm bên phải
        let quiet = m.muted || m.levels.iter().all(|v| *v < 0.004);
        let spec = div().flex().flex_1().min_w(px(30.)).items_end().gap(px(2.)).h(px(18.)).children(m.levels.iter().enumerate().map(|(k, v)| {
            let hue = 0.42 - 0.3 * k as f32 / m.levels.len().max(1) as f32;
            div().flex_1().h(px((v.sqrt() * 18.).clamp(1.5, 18.))).rounded(px(1.)).bg(hsla(hue, 0.7, 0.6, if quiet { 0.25 } else { 0.95 }))
        }));
        let (fm, open) = (act(MixAct::Menu(!m.open)), m.open);
        let title = div()
            .relative()
            .flex_none()
            .child(
                div()
                    .id("mix-out")
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.8))
                    .tooltip(tip("Bấm để đổi loa"))
                    .child(label(window, "Mixer", 13., true, 18.85, p.t1))
                    .child(icon("dq-caret", 12., p.t3))
                    .on_click(move |_, w, cx| fm(w, cx)),
            )
            .when(open, |e| e.child(self.mix_menu(window, cx)));
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .child(title)
            .child(spec)
            .when(!roomy, |e| e.child(div().flex().flex_none().gap(px(3.)).children(m.apps.iter().take(6).map(|a| app_icon(a, 18., "mix-s")))));
        let slider = |id: SharedString, key: Option<SharedString>, vol: f32| {
            let f = self.on_mix.clone();
            Range::new(id, 0., 100., 1., (vol * 100.).round()).plain().w(((w - 100.) * 0.52).max(50.)).when_some(f, |r, f| r.on_change(move |v, w, cx| f(MixAct::Vol(key.clone(), v / 100.), w, cx)))
        };
        let pct = |v: f32, muted: bool| div().w(px(24.)).flex_none().flex().justify_end().child(mono_label(window, if muted { "—".to_string() } else { format!("{:.0}", v * 100.) }, 10., false, 14.5, p.t2));
        let mm = act(MixAct::Mute(None, !m.muted));
        let master = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .id("mix-m")
                    .size(px(24.))
                    .flex_none()
                    .rounded(px(7.))
                    .bg(p.s3)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(tip(if m.muted { "Bật tiếng" } else { "Tắt tiếng" }))
                    .child(icon(if m.muted { "au-mute" } else { "au-vol" }, 13., if m.muted { p.bad } else { p.t2 }))
                    .on_click(move |_, w, cx| mm(w, cx)),
            )
            .child(label(window, "Tổng", 11., true, 15.95, p.t1).flex_none())
            .child(div().flex_1())
            .child(slider("mix-master".into(), None, m.vol))
            .child(pct(m.vol, m.muted));
        let list = roomy.then(|| {
            div().id("mix-list").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap(px(4.)).pt(px(4.)).border_t_1().border_color(p.line).children(m.apps.iter().map(|a| {
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .child(app_icon(a, 24., "mix-l"))
                    .child(clip(ui_text(11., true, 15.95, if a.muted { p.t2 } else { p.t1 })).flex_1().child(a.name.clone()))
                    .child(slider(format!("mix-{}", a.key).into(), Some(a.key.clone()), a.vol))
                    .child(pct(a.vol, a.muted))
            }))
        });
        self.card("mixer", th)
            .relative()
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(3.))
            .px(px(11.))
            .when(roomy, |e| e.py(px(9.)).justify_start().gap(px(5.)))
            .child(head)
            .child(master)
            .children(list)
            .child(MIX_H.probe())
    }

    /// Đổi loa mặc định của Windows ngay tại ô Mixer.
    fn mix_menu(&self, window: &Window, cx: &App) -> impl IntoElement {
        let p = &theme(cx).css;
        let go = |a: MixAct| {
            let f = self.on_mix.clone();
            move |w: &mut Window, cx: &mut App| {
                if let Some(f) = &f {
                    f(a.clone(), w, cx)
                }
            }
        };
        let mut b = crate::widgets::menu::menu_box(cx).min_w(px(210.)).child(ui_text(10., true, 14.5, p.t3).px(px(9.)).pt(px(4.)).pb(px(2.)).child("PHÁT RA"));
        for (id, name) in &self.st.mix.outs {
            let f = go(MixAct::Out(id.clone()));
            b = b.child(pick_row(window, cx, format!("mix-o-{id}"), name.clone(), *id == self.st.mix.out_id).on_click(move |_, w, cx| f(w, cx)));
        }
        let win = go(MixAct::Windows);
        b = b.child(div().h(px(1.)).my(px(4.)).bg(p.line)).child(pick_row(window, cx, "mix-win".into(), "Cài đặt âm thanh Windows".into(), false).on_click(move |_, w, cx| win(w, cx)));
        let out = go(MixAct::Menu(false));
        deferred(anchored().anchor(Anchor::BottomLeft).snap_to_window_with_margin(px(8.)).child(div().id("mix-menu").occlude().on_mouse_down_out(move |_, w, cx| out(w, cx)).child(b))).with_priority(10)
    }

    // ------------------------------------------------------------ nút trượt tháo ổ

    /// Phần trên ô "Đang giữ ổ": nút trượt, nối lại, dự án Premiere thiếu file, lỗi / bước đang chạy.
    pub(super) fn eject_box(&self, w: f32, window: &mut Window, cx: &mut App) -> Div {
        use crate::screens::tray::Phase;
        let th = theme(cx);
        let p = &th.css;
        let st = &self.st;
        let s = &st.t;
        let live = s.phase == Phase::Live;
        let off = matches!(s.phase, Phase::Done | Phase::Reconnecting);
        let has = s.drive.is_some() || off;
        let done = s.phase == Phase::Done;
        let ew = w - 22. - if done { 104. } else { 0. };
        let text: SharedString = if has { s.ej_text.clone() } else { "Chưa cắm ổ USB".into() };
        let kind = truot::chosen(cx);
        let fd = self.on_eject_down.clone().filter(|_| has);
        let slide = if kind != truot::Kind::Dot {
            let max = kind.span(ew, 52.);
            truot::Skin::new("hero-eject", kind, text, ew, 52.)
                .drag(self.eject_drag)
                .off(!has)
                .done(done)
                .busy(matches!(s.phase, Phase::Ejecting | Phase::Reconnecting))
                .blocked(s.active > 0 && live)
                .when_some(fd, |e, f| e.on_down(move |_, w, cx| f(max, w, cx)))
                .into_any_element()
        } else {
            let max = ew - 2. - 42. - 10.;
            Eject::new(text).off(!has).done(done).blocked(s.active > 0 && live).drag(self.eject_drag).when_some(fd, |e, f| e.on_down(move |_, w, cx| f(max, w, cx))).into_any_element()
        };
        let err = (!s.err.is_empty() && !matches!(s.phase, Phase::Ejecting | Phase::Reconnecting)).then(|| ej_err(s.err.clone(), th));
        // câu trạng thái: bước đang chạy, hoặc vì sao chưa tháo được
        let note: Option<SharedString> = if err.is_some() {
            None
        } else if s.phase == Phase::Ejecting {
            s.run_step.clone()
        } else {
            Some(s.note.clone()).filter(|n| !n.is_empty())
        };
        let re = self.on_reconnect.clone();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_none().w(px(ew)).child(slide))
                    .when(done, |d| d.child(Btn::new("reconnect", "Kết nối lại").pri().when_some(re, |b, f| b.on_click(move |_, w, cx| f(w, cx))))),
            )
            .children((s.drive.is_some() && live).then(|| self.media_strip(window, th)).flatten())
            .children(st.backup.clone().map(|b| {
                let f = self.on_quick.clone();
                let bad = b.starts_with("Sao lưu");
                div()
                    .id("bk-strip")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .bg(p.s3)
                    .cursor_pointer()
                    .child(icon("refresh", 12., if bad { p.bad } else { p.ok }))
                    .child(clip(ui_text(11., true, 15.95, p.t1)).flex_1().child(if bad { b } else { format!("Đang sao lưu · {b}").into() }))
                    .child(ui_text(10., false, 14.5, p.t3).flex_none().child("Xem"))
                    .when_some(f, |e, f| e.on_click(move |_, w, cx| f("backup-set", w, cx)))
            }))
            .children(err)
            .children(note.map(|n| {
                div()
                    .flex()
                    .flex_none()
                    .items_start()
                    .gap(px(8.))
                    .py(px(6.))
                    .px(px(10.))
                    .rounded(px(8.))
                    .bg(p.s3)
                    .child(div().flex_none().size(px(7.)).mt(px(5.)).rounded(px(3.5)).bg(if done { p.ok } else { p.warn }))
                    .child(ui_text(11., false, 16.5, p.t1).flex_1().min_w_0().whitespace_normal().child(n))
            }))
    }

    /// Dải kiểm tra media Premiere.
    fn media_strip(&self, window: &Window, th: &Theme) -> Option<AnyElement> {
        let p = &th.css;
        let strip = || div().flex().flex_none().items_center().gap(px(8.)).w_full().px(px(10.)).py(px(6.)).rounded(px(8.)).border_1().border_color(p.line).bg(p.s2);
        let two = |a: String, b: String| {
            div().flex_1().min_w_0().flex().flex_col().child(clip(ui_text(11., true, 15.95, p.t1)).child(a)).child(clip(ui_text(10., false, 14.5, p.t3)).child(b))
        };
        Some(match &self.st.media {
            Media::None => return None,
            Media::Scanning => strip()
                .child(div().flex_none().size(px(10.)).rounded(px(5.)).border_2().border_color(p.line2))
                .child(clip(ui_text(11., false, 15.95, p.t2)).child("Đang kiểm tra dự án Premiere trên ổ…"))
                .into_any_element(),
            Media::Collected(n) => strip()
                .child(div().flex_none().size(px(8.)).rounded(px(4.)).bg(p.ok))
                .child(two(format!("Đã gom {n} file vào ổ"), "xem cách mở dự án ở máy kia".into()))
                .into_any_element(),
            Media::Out(np, nf, sz) => {
                let f = self.on_media.clone();
                strip()
                    .id("mc-strip")
                    .border_color(rgba(255, 160, 80, 0.35))
                    .bg(rgba(255, 160, 80, 0.08))
                    .cursor_pointer()
                    .child(
                        div()
                            .flex_none()
                            .size(px(24.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(rgb(0x6b46c1))
                            .bg(rgb(0x2a1a4a))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(ui_text(11., true, 15.95, rgb(0xc9a2ff)).child("Pr")),
                    )
                    .child(two(format!("{np} dự án dùng {nf} file ngoài ổ"), format!("{sz} · về máy kia sẽ báo Media Offline")))
                    .child(label(window, "Xem & gom", 11., true, 15.95, if th.id == 'h' { rgb(0xb45309) } else { rgb(0xffb36b) }).flex_none())
                    .when_some(f, |d, f| d.on_click(move |_, w, cx| f(w, cx)))
                    .into_any_element()
            }
        })
    }

    /// Khung thẻ bento: bo 18, viền 1, nền s2, lấp đầy ô.
    pub(super) fn card(&self, id: &'static str, th: &Theme) -> Stateful<Div> {
        div().id(id).flex_1().min_h_0().min_w_0().rounded(px(18.)).border_1().border_color(card_border(th)).bg(th.css.s2).overflow_hidden()
    }
}

/// Dòng chọn trong menu nổi: chữ trái, dấu tích phải.
fn pick_row(window: &Window, cx: &App, id: String, text: SharedString, on: bool) -> Stateful<Div> {
    let p = &theme(cx).css;
    div()
        .id(SharedString::from(id))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .py(px(6.))
        .px(px(9.))
        .rounded(px(9.))
        .cursor_pointer()
        .when(on, |e| e.bg(alpha(p.ok, 0.14)))
        .hover(|s| s.bg(p.s3))
        .child(label(window, text, 11., on, 15.95, if on { p.t1 } else { p.t2 }))
        .when(on, |e| e.child(icon("check", 12., p.ok)))
}

/// "560 GB", "3,28 TB", "9,4 GB"
fn size_text(b: u64) -> String {
    let g = b as f64 / 1073741824.;
    let (v, d, u) = if g >= 1000. { (g / 1024., 2, "TB") } else { (g, usize::from(g < 10.), "GB") };
    format!("{v:.d$} {u}").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::{dev_rows, fit, size_text};

    #[::core::prelude::v1::test]
    fn devices_split_into_even_rows() {
        assert_eq!(dev_rows(3, 700.), [3]);
        assert_eq!(dev_rows(4, 700.), [2, 2]);
        assert_eq!(dev_rows(5, 700.), [3, 2]);
        assert_eq!(dev_rows(7, 700.), [3, 2, 2]);
        assert_eq!(dev_rows(3, 400.), [2, 1]);
        assert_eq!(dev_rows(0, 700.), [0]);
    }

    #[::core::prelude::v1::test]
    fn picture_turns_sideways_only_when_it_gets_bigger() {
        // thẻ rộng và thấp: ổ T7 nằm ngang, micro vẫn đứng
        let ssd = fit(325., 99., 108., 293. / 440., false);
        assert!(ssd.wide && !ssd.tall && ssd.w > 140.);
        assert!(!fit(325., 99., 108., 185. / 400., true).wide);
        // thẻ hẹp và cao: ảnh lên trên chữ
        assert!(fit(180., 260., 140., 0.55, false).tall);
        // thẻ quá nhỏ: không ra số âm
        let tiny = fit(20., 10., 100., 0.6, false);
        assert!(tiny.w >= 0. && tiny.h >= 0.);
    }

    #[::core::prelude::v1::test]
    fn sizes_read_naturally() {
        assert_eq!(size_text(560 << 30), "560 GB");
        assert_eq!(size_text(3 << 40), "3,00 TB");
        assert_eq!(size_text(5 << 30), "5,0 GB");
    }
}
