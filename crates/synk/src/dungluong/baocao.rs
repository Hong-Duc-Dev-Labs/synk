//! Trang Báo cáo (DiskReport.svelte): một bảng chấm chia theo thư mục / đuôi / loại / thời gian, rồi vài điểm đáng chú ý.

use super::*;

const TABS: [(Group, &str); 4] = [(Group::Folder, "Thư mục"), (Group::Ext, "Đuôi file"), (Group::Cat, "Loại"), (Group::Age, "Thời gian")];
const COLS: usize = 70;
const ROWS: usize = 12;

fn open(cx: &mut App, i: usize) {
    let d = dl(cx);
    let Some(s) = d.report.as_ref().and_then(|r| r.1.get(i)).cloned() else { return };
    let dir = s.node.is_some_and(|n| d.tree.as_ref().is_some_and(|t| t.is_dir(n)));
    match (s.node, s.query) {
        (Some(n), _) if dir => enter(cx, n),
        (Some(n), _) => file(cx, n),
        (_, Some(q)) => query(cx, |d| {
            d.q = q;
            d.found_map = false;
        }),
        _ => {}
    }
}
fn file(cx: &mut App, n: u32) {
    set(cx, |d| {
        d.view = View::Big;
        d.sel = Some(n);
    });
}

pub fn view(cx: &mut App, t: &Tree, narrow: bool) -> AnyElement {
    let p = &theme(cx).css;
    let d = cx.global::<Dl>();
    let (cur, by) = (d.cur, d.by);
    let shares = d.report.as_ref().filter(|r| r.0 == (cur, by)).map(|r| r.1.clone()).unwrap_or_default();
    let total = t.bytes(cur).max(1);
    let lit = d.lit.or(d.pinned).filter(|i| *i < shares.len());
    let shown = lit.map(|i| shares[i].clone());
    let s3 = p.s3;

    let (n, u) = parts(shown.as_ref().map_or(t.bytes(cur), |s| s.bytes));
    let note = match &shown {
        Some(s) => format!("{} · {} · {} file", s.name, pct(s.bytes, total), count(s.files as u64)),
        None => format!("Kích thước logic · {} file · {} thư mục", count(t.files(cur) as u64), count(t.dirs(cur) as u64)),
    };
    let mut tabs = seg(p).bg(p.s3);
    for (g, name) in TABS {
        let on = g == by;
        tabs = tabs.child(seg_btn(SharedString::from(format!("dl-by-{name}")), None, name, on, p).when(on, |d| d.bg(p.s2)).on_click(move |_, _, cx| {
            set(cx, |d| {
                d.by = g;
                d.lit = None;
                d.pinned = None;
            })
        }));
    }
    // làm tròn cộng dồn: tổng số chấm luôn đúng COLS × ROWS
    let mut dots: Vec<usize> = Vec::with_capacity(COLS * ROWS);
    let mut acc = 0u64;
    for (i, s) in shares.iter().enumerate() {
        acc += s.bytes;
        let to = (acc as f64 / total as f64 * (COLS * ROWS) as f64).round() as usize;
        dots.resize(to.clamp(dots.len(), COLS * ROWS), i);
    }
    let matrix = canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let (w, h) = (f32::from(b.size.width) / COLS as f32, f32::from(b.size.height) / ROWS as f32);
            for g in 0..8usize {
                let at: Vec<(f32, f32)> = dots
                    .iter()
                    .enumerate()
                    .filter(|(_, x)| **x == g)
                    .map(|(k, _)| (f32::from(b.origin.x) + w * ((k / ROWS) as f32 + 0.5), f32::from(b.origin.y) + h * ((k % ROWS) as f32 + 0.5)))
                    .collect();
                fill_circles(window, &at, 3.3, alpha(rgb(PALETTE[g]), if lit.is_some_and(|l| l != g) { 0.13 } else { 1. }));
            }
        },
    )
    .w_full()
    .h(px(118.))
    .mt(px(18.))
    .mb(px(14.));

    let cols = if narrow { 2 } else { 4 };
    let mut legend = div().flex().flex_col().gap(px(4.));
    for (r, row) in shares.chunks(cols).enumerate() {
        let mut line = div().flex().gap(px(12.));
        for c in 0..cols {
            let i = r * cols + c;
            let Some(s) = row.get(c) else {
                line = line.child(div().flex_1().flex_basis(px(0.)));
                continue;
            };
            line = line.child(
                div()
                    .id(("dl-lg", i))
                    .flex_1()
                    .flex_basis(px(0.))
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .when(lit == Some(i), |d| d.bg(alpha(p.ok, 0.2)))
                    .on_hover(move |on, _, cx| {
                        let on = *on;
                        set(cx, |d| {
                            if on {
                                d.lit = Some(i);
                            } else if d.lit == Some(i) {
                                d.lit = None;
                            }
                        })
                    })
                    .on_click(move |e, _, cx| {
                        if e.click_count() >= 2 {
                            return open(cx, i);
                        }
                        set(cx, |d| d.pinned = if d.pinned == Some(i) { None } else { Some(i) })
                    })
                    .child(div().size(px(7.)).rounded(px(4.)).flex_none().bg(rgb(PALETTE[i % 8])))
                    .child(cut(ui_text(12., false, 17., p.t1)).flex_1().child(s.name.clone()))
                    .child(mono_text(11., false, 15., p.t2).child(pct(s.bytes, total))),
            );
        }
        legend = legend.child(line);
    }

    let row = |id: &'static str, no: &'static str, text: String, bytes: u64, f: Box<dyn Fn(&mut App)>| {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(6.))
            .py(px(9.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(move |s| s.bg(s3))
            .on_click(move |_, _, cx| f(cx))
            .child(mono_text(11., false, 15., p.t3).child(no))
            .child(cut(ui_text(12.5, false, 18., p.t1)).flex_1().child(text))
            .child(ui_text(12.5, true, 18., p.t1).whitespace_nowrap().child(size_of(bytes)))
            .child(icon("dl-diag", 13., p.t2))
    };
    let top = t.kids(cur).first().copied().map(|k| {
        let text = if t.is_dir(k) { format!("{} chứa {} file, chiếm {} tổng dung lượng", t.name(k), count(t.files(k) as u64), pct(t.bytes(k), total)) } else { format!("{} chiếm {} tổng dung lượng", t.name(k), pct(t.bytes(k), total)) };
        let dir = t.is_dir(k);
        row("dl-hl1", "01", text, t.bytes(k), Box::new(move |cx| if dir { enter(cx, k) } else { file(cx, k) }))
    });
    let big = d.big.as_ref().filter(|b| b.0 == cur).and_then(|b| b.1.first().copied()).map(|k| row("dl-hl2", "02", format!("File lớn nhất là {}", t.name(k)), t.bytes(k), Box::new(move |cx| file(cx, k))));
    let pin = d.pinned.and_then(|i| shares.get(i).map(|s| (i, s))).map(|(i, s)| {
        let ok = p.ok;
        div()
            .flex()
            .flex_none()
            .gap(px(8.))
            .child(
                div()
                    .id("dl-pin")
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(10.))
                    .py(px(4.))
                    .rounded(round())
                    .cursor_pointer()
                    .bg(alpha(ok, 0.2))
                    .on_click(|_, _, cx| set(cx, |d| d.pinned = None))
                    .child(ui_text(12., false, 17., p.t1).child(s.name.clone()))
                    .child(icon("dl-x", 11., p.t1)),
            )
            .when(s.node.is_some() || s.query.is_some(), |d| {
                d.child(
                    div()
                        .id("dl-xem")
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(10.))
                        .py(px(4.))
                        .rounded(round())
                        .cursor_pointer()
                        .hover(move |s| s.bg(s3))
                        .on_click(move |_, _, cx| open(cx, i))
                        .child(ui_text(12., false, 17., p.t1).child("Xem file"))
                        .child(icon("dl-diag", 11., p.t1)),
                )
            })
    });
    div()
        .id("dl-bao-cao")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .rounded(px(18.))
        .bg(p.s2)
        .child(
            div()
                .max_w(px(780.))
                .mx_auto()
                .px(px(26.))
                .py(px(22.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .min_h(px(26.))
                        .mb(px(10.))
                        .child(div().size(px(7.)).rounded(px(4.)).flex_none().bg(p.ok))
                        .child(cut(ui_text(12., false, 17., p.t2)).flex_1().child(format!("Báo cáo dung lượng / {}", t.path(cur))))
                        .children(pin),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_end()
                        .justify_between()
                        .gap(px(12.))
                        .child(div().flex().flex_col().gap(px(8.)).child(pix(&n, u, 50., p.t1, p.t2)).child(ui_text(12., false, 17., p.t2).child(note)))
                        .child(tabs),
                )
                .child(matrix)
                .child(legend)
                .child(div().mt(px(20.)).mb(px(6.)).pt(px(16.)).border_t_1().border_color(p.line2).child(ui_text(14., true, 20., p.t1).child("Đáng chú ý")))
                .children(top)
                .children(big),
        )
        .into_any_element()
}
