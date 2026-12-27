//! Màn kết quả: thanh công cụ, bản đồ, danh sách, khung thông tin, chân trang (DiskMap.svelte).

use super::*;

const SIDE: f32 = 248.;
const VIEWS: [(View, &str, &str); 4] = [(View::Map, "Bản đồ", "dl-map"), (View::List, "Danh sách", "dl-list"), (View::Big, "File lớn", "dl-file"), (View::Report, "Báo cáo", "dl-report")];

pub fn result(window: &mut Window, cx: &mut App) -> AnyElement {
    let Some(t) = dl(cx).tree.clone() else { return div().into_any_element() };
    let ww = f32::from(window.viewport_size().width);
    let (wide, d) = (ww > 900., cx.global::<Dl>());
    let found = d.found.clone();
    let report = found.is_none() && d.view == View::Report;
    let map = if found.is_some() { d.found_map } else { d.view == View::Map };
    let side = d.panel && !report && wide;
    let body = if report {
        baocao::view(cx, &t, ww < 820.)
    } else if map {
        bando(window, cx, &t)
    } else {
        danhsach(cx, &t)
    };
    let menu = menu(cx, &t);
    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(toolbar(window, cx, &t, wide))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(8.))
                .child(div().flex_1().min_w_0().h_full().flex().flex_col().gap(px(8.)).child(tabs(cx, &t, report, map, wide)).child(body))
                .when(side, |d| d.child(info(cx, &t))),
        )
        .child(foot(cx, &t, map))
        .children(menu)
        .into_any_element()
}

fn toolbar(window: &mut Window, cx: &mut App, t: &Arc<Tree>, wide: bool) -> Div {
    let p = &theme(cx).css;
    let d = cx.global::<Dl>();
    let (cur, root) = (d.cur, d.root.clone());
    let vr = || div().w(px(1.)).h(px(16.)).mx(px(4.)).flex_none().bg(p.line2);
    let s3 = p.s3;
    let chain = t.chain(cur);
    // đường dẫn dài: giữ gốc và ba cấp cuối
    let skip = chain.len().saturating_sub(4);
    let mut nav = div().flex_1().min_w_0().overflow_hidden().flex().items_center().gap(px(2.)).ml(px(6.)).child(icon("dl-disk", 16., p.t1));
    for (i, n) in chain.iter().copied().enumerate() {
        if i > 0 && i <= skip {
            if i == 1 {
                nav = nav.child(icon("dl-next", 11., p.t3)).child(ui_text(13., false, 18., p.t3).child("…"));
            }
            continue;
        }
        if i > 0 {
            nav = nav.child(icon("dl-next", 11., p.t3));
        }
        let on = n == cur;
        nav = nav.child(
            div()
                .id(("dl-nav", i))
                .px(px(7.))
                .py(px(3.))
                .rounded(px(7.))
                .max_w(px(if i == 0 { 260. } else { 150. }))
                .min_w_0()
                .cursor_pointer()
                .hover(move |s| s.bg(s3))
                .on_click(move |_, _, cx| enter(cx, n))
                .child(cut(ui_text(13., on, 18., if on { p.t1 } else { p.t2 })).child(t.name(n).to_string())),
        );
    }
    let q = d.q.clone();
    let filtered = d.filters || q.cat.is_some() || q.min > 0 || q.age > 0;
    let show_filters = d.filters;
    let search = d.focus.clone().map(|focus| {
        let on = focus.is_focused(window);
        let f2 = focus.clone();
        div()
            .id("dl-q")
            .w(px(if wide { 256. } else { 220. }))
            .h(px(32.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .pl(px(10.))
            .pr(px(4.))
            .rounded(round())
            .bg(p.s2)
            .border_1()
            .border_color(if on { p.ok } else { p.s2 })
            .cursor_text()
            .track_focus(&focus)
            .on_click(move |_, window, cx| {
                window.focus(&f2, cx);
                crate::chinh::redraw(cx);
            })
            .on_key_down(|e, window, cx| {
                let k = &e.keystroke;
                match k.key.as_str() {
                    "escape" => {
                        cx.stop_propagation();
                        crate::chinh::focus_root(window, cx);
                        query(cx, |d| d.q = Query::default());
                    }
                    "backspace" => query(cx, |d| {
                        d.q.text.pop();
                        d.q.raw = d.q.text.clone();
                    }),
                    _ if k.modifiers.control || k.modifiers.platform || k.modifiers.alt => {}
                    _ => {
                        let Some(c) = k.key_char.clone().filter(|c| !c.is_empty() && !c.chars().any(char::is_control)) else { return };
                        query(cx, |d| {
                            for ch in c.chars() {
                                if d.q.raw.chars().count() >= 120 {
                                    break;
                                }
                                d.q.raw.push(ch);
                                if !synk_core::telex::push(&mut d.q.text, ch) {
                                    d.q.text.push(ch);
                                }
                            }
                        });
                    }
                }
            })
            .child(icon("dl-search", 14., p.t3))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .gap(px(1.))
                    .child(cut(ui_text(12.5, false, 17., if q.text.is_empty() { p.t3 } else { p.t1 })).child(if q.text.is_empty() { "Tìm kiếm".to_string() } else { q.text.clone() }))
                    .when(on, |d| d.child(div().w(px(1.)).h(px(14.)).flex_none().bg(p.ok))),
            )
            .when(!q.text.is_empty(), |d| {
                d.child(
                    div()
                        .id("dl-qx")
                        .size(px(20.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(10.))
                        .cursor_pointer()
                        .hover(move |s| s.bg(s3))
                        .on_click(|_, _, cx| {
                            cx.stop_propagation();
                            query(cx, |d| {
                                d.q.text.clear();
                                d.q.raw.clear();
                            })
                        })
                        .child(icon("dl-x", 12., p.t2)),
                )
            })
            .child(
                div()
                    .id("dl-loc")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(5.))
                    .h(px(24.))
                    .px(px(9.))
                    .rounded(round())
                    .cursor_pointer()
                    .when(filtered, |d| d.bg(s3))
                    .hover(move |s| s.bg(s3))
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                        set(cx, |d| d.filters = !d.filters && d.filters_off.is_none_or(|t| t.elapsed() > Duration::from_millis(400)))
                    })
                    .child(icon("dl-filter", 13., if filtered { p.ok } else { p.t2 }))
                    .child(ui_text(12., false, 17., if filtered { p.ok } else { p.t2 }).whitespace_nowrap().child("Bộ lọc")),
            )
    });
    let (b, f, u) = (!d.back.is_empty(), !d.fwd.is_empty(), t.up(cur).is_some());
    let t1 = p.t1;
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(2.))
        .child(tool("dl-t-home", "dl-home", "Về danh sách ổ", false, true, p, go_home))
        .child(vr())
        .child(tool("dl-t-back", "dl-left", "Quay lại (Alt ←)", false, b, p, go_back))
        .child(tool("dl-t-fwd", "dl-right", "Tiến (Alt →)", false, f, p, go_fwd))
        .child(tool("dl-t-up", "dl-up", "Lên một cấp (Backspace)", false, u, p, go_up))
        .child(tool("dl-t-re", "dl-refresh", "Quét lại", false, true, p, move |cx| start(cx, root.clone())))
        .child(nav)
        .children(search)
        .child(
            div()
                .id("dl-quet")
                .ml(px(6.))
                .h(px(32.))
                .px(px(14.))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(7.))
                .rounded(round())
                .bg(t1)
                .cursor_pointer()
                .hover(move |s| s.bg(alpha(t1, 0.85)))
                .tooltip(tip("Chọn thư mục khác để quét"))
                .on_click(|_, _, cx| pick(cx))
                .child(icon("dl-open", 15., p.bg))
                .child(ui_text(13., true, 18., p.bg).child("Quét")),
        )
        .when(show_filters, |d| d.child(deferred(filters(&q, p)).with_priority(10)))
}

fn filters(q: &Query, p: &Palette) -> impl IntoElement {
    let row = |title: &'static str, key: &'static str, items: Vec<(String, bool, Query)>| {
        let mut w = div().flex().flex_wrap().gap(px(4.));
        for (i, (name, on, next)) in items.into_iter().enumerate() {
            let s3 = p.s3;
            w = w.child(
                div()
                    .id((key, i))
                    .px(px(10.))
                    .py(px(4.))
                    .rounded(round())
                    .cursor_pointer()
                    .bg(if on { p.ok } else { s3 })
                    .on_click(move |_, _, cx| query(cx, |d| d.q = next.clone()))
                    .child(ui_text(11.5, on, 16., if on { ink_on() } else { p.t2 }).child(name)),
            );
        }
        div().flex().flex_col().gap(px(5.)).child(ui_text(11., false, 15., p.t3).child(title)).child(w)
    };
    let mut cats = vec![("Mọi loại".to_string(), q.cat.is_none(), Query { cat: None, ..q.clone() })];
    cats.extend(CATS.iter().enumerate().map(|(i, c)| (c.to_string(), q.cat == Some(i), Query { cat: Some(i), ..q.clone() })));
    const MB: u64 = 1 << 20;
    let mins = [("Mọi cỡ", 0), ("Từ 100 MB", 100 * MB), ("Từ 1 GB", 1024 * MB), ("Từ 10 GB", 10_240 * MB)].map(|(n, v)| (n.to_string(), q.min == v, Query { min: v, ..q.clone() }));
    let ages = [("Mọi thời gian", 0), ("Trên 1 tháng", 30), ("Trên 6 tháng", 180), ("Trên 1 năm", 365)].map(|(n, v)| (n.to_string(), q.age == v, Query { age: v, ..q.clone() }));
    div()
        .id("dl-pop")
        .absolute()
        .top(px(38.))
        .right(px(92.))
        .w(px(282.))
        .occlude()
        .p(px(14.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .rounded(px(18.))
        .bg(p.s2)
        .border_1()
        .border_color(p.line2)
        .shadow_lg()
        .on_mouse_down_out(|_, _, cx| {
            set(cx, |d| {
                d.filters = false;
                d.filters_off = Some(Instant::now());
            })
        })
        .child(row("Loại file", "dl-fc", cats))
        .child(row("Cỡ tối thiểu", "dl-fm", mins.to_vec()))
        .child(row("Sửa lần cuối", "dl-fa", ages.to_vec()))
        .child(
            div()
                .id("dl-f0")
                .self_end()
                .cursor_pointer()
                .on_click(|_, _, cx| {
                    query(cx, |d| {
                        d.q = Query::default();
                        d.filters = false;
                    })
                })
                .child(ui_text(12., true, 17., p.ok).child("Bỏ lọc")),
        )
}

fn tabs(cx: &mut App, t: &Tree, report: bool, map: bool, wide: bool) -> Div {
    let p = &theme(cx).css;
    let d = cx.global::<Dl>();
    let mut bar = div().flex().flex_none().items_center().gap(px(8.)).min_h(px(32.));
    if let Some(f) = &d.found {
        let as_map = d.found_map;
        bar = bar
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(px(4.))
                    .child(cut(ui_text(12.5, true, 17., p.t1)).child(format!("{} kết quả · {} · {}", count(f.count as u64), size_of(f.bytes), pct(f.bytes, t.bytes(d.cur)))))
                    .child(cut(ui_text(10.5, false, 14., p.t3)).child(if d.cur == ROOT { "Toàn bộ lượt quét".into() } else { t.path(d.cur) })),
            )
            .child(
                seg(p)
                    .child(seg_btn("dl-fl", Some("dl-list"), "Danh sách", !as_map, p).on_click(|_, _, cx| set(cx, |d| d.found_map = false)))
                    .child(seg_btn("dl-fb", Some("dl-map"), "Bản đồ", as_map, p).on_click(|_, _, cx| set(cx, |d| d.found_map = true))),
            );
    } else {
        let mut s = seg(p);
        for (v, name, ic) in VIEWS {
            s = s.child(seg_btn(SharedString::from(format!("dl-v-{name}")), Some(ic), name, d.view == v, p).on_click(move |_, _, cx| {
                set(cx, |d| {
                    d.view = v;
                    d.sel = None;
                    d.hint = None;
                })
            }));
        }
        bar = bar.child(s).child(div().flex_1());
    }
    if map {
        let depth = d.depth;
        let s3 = p.s3;
        let step = |id: &'static str, ic: &'static str, live: bool, to: u8| {
            div()
                .id(id)
                .size(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(11.))
                .when(!live, |d| d.opacity(0.35))
                .when(live, |d| d.cursor_pointer().hover(move |s| s.bg(s3)).on_click(move |_, _, cx| set(cx, |d| d.depth = to)))
                .child(icon(ic, 13., p.t2))
        };
        bar = bar.child(
            div()
                .id("dl-depth")
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .h(px(32.))
                .pl(px(11.))
                .pr(px(5.))
                .rounded(round())
                .bg(p.s2)
                .tooltip(tip("Số cấp thư mục trên bản đồ (Ctrl + lăn chuột)"))
                .child(icon("dl-layers", 14., p.t2))
                .child(step("dl-d-", "dl-minus", depth > 1, depth.saturating_sub(1).max(1)))
                .child(ui_text(12.5, true, 17., p.t1).min_w(px(12.)).text_center().child(depth.to_string()))
                .child(step("dl-d+", "dl-plus", depth < 6, (depth + 1).min(6))),
        );
    }
    if d.found.is_none() && d.view == View::Big {
        let n = d.big.as_ref().map_or(0, |b| b.1.len());
        bar = bar.child(ui_text(12., false, 17., p.t2).child(format!("{} file lớn nhất", count(n as u64))));
    }
    if !report && wide {
        let on = d.panel;
        bar = bar.child(tool("dl-t-panel", "dl-panel", "Ẩn / hiện khung thông tin", on, true, p, |cx| set(cx, |d| d.panel = !d.panel)));
    }
    bar
}

/* ---- bản đồ ---- */

/// Ô nằm trên cùng tại một điểm (ô vẽ sau nằm trên).
fn hit(tiles: &[Tile], x: f32, y: f32) -> Option<usize> {
    tiles.iter().rposition(|t| x >= t.r.x && y >= t.r.y && x < t.r.x + t.r.w && y < t.r.y + t.r.h)
}
fn at(cx: &mut App, pos: Point<Pixels>) -> Option<(usize, Tile)> {
    let d = dl(cx);
    let tiles = d.tiles.as_ref()?.1.clone();
    let i = hit(&tiles, f32::from(pos.x - d.area.origin.x), f32::from(pos.y - d.area.origin.y))?;
    Some((i, tiles[i]))
}
fn open_tile(cx: &mut App, t: Tile) {
    if t.tail.is_none() {
        return enter(cx, t.node);
    }
    if t.node != dl(cx).cur {
        enter(cx, t.node);
    }
    set(cx, |d| {
        d.view = View::List;
        d.found_map = false;
    });
}
fn tile_name(t: &Tree, x: &Tile) -> String {
    match x.tail {
        Some(k) => format!("{} mục khác", count(t.kids(x.node).len().saturating_sub(k) as u64)),
        None => t.name(x.node).to_string(),
    }
}
fn tile_bg(x: &Tile) -> u32 {
    let s = swatch(x.group);
    if x.level == 1 {
        s.base
    } else {
        s.tones[x.tone]
    }
}

fn bando(window: &mut Window, cx: &mut App, t: &Arc<Tree>) -> AnyElement {
    let p = &theme(cx).css;
    let d = cx.default_global::<Dl>();
    let (w, h) = (f32::from(d.area.size.width), f32::from(d.area.size.height));
    let key: MapKey = (d.gen, d.rev, d.cur, w.to_bits(), h.to_bits(), d.depth);
    if d.tiles.as_ref().is_none_or(|x| x.0 != key) {
        let v = core::treemap(t, d.cur, Rect { x: 3., y: 3., w: (w - 6.).max(0.), h: (h - 6.).max(0.) }, d.depth);
        d.tiles = Some((key, Rc::new(v)));
        d.hint = None;
    }
    let tiles = d.tiles.as_ref().unwrap().1.clone();
    let found = d.found.clone();
    let (sel, hint) = (d.sel, d.hint);
    let dim = |x: &Tile| match &found {
        None => false,
        Some(f) => match x.tail {
            None => f.mark[x.node as usize] == 0,
            Some(k) => t.kids(x.node)[k..].iter().all(|n| f.mark[*n as usize] == 0),
        },
    };
    let dims: Vec<bool> = tiles.iter().map(dim).collect();
    let dark = is_dark(p);

    let paint = tiles.clone();
    let dims2 = dims.clone();
    let grid = canvas(
        |b, window, cx| {
            let d = dl(cx);
            if d.area != b {
                d.area = b;
                window.on_next_frame(|window, _| window.refresh());
            }
        },
        move |b, _, window, _| {
            for (i, x) in paint.iter().enumerate() {
                let s = swatch(x.group);
                let r = x.r.w.min(x.r.h) * 0.16;
                let r = r.min(if x.level == 1 { 12. } else { 7. });
                let hot = hint == Some(i) && x.head == 0.;
                let on = sel == Some(x.node) && x.tail.is_none();
                let a = if dims2[i] { 0.26 } else { 1. };
                let bg = tile_bg(x);
                let bg = if hot { mix(bg, 0xffffff, if luma(bg) > 1250 { 0.16 } else { 0.08 }) } else { bg };
                // nhánh gần đen trên nền tối: viền sáng hơn để còn thấy ranh giới
                let edge = if luma(s.base) < 560 { mix(s.base, 0xffffff, if dark { 0.22 } else { 0.4 }) } else { mix(s.base, 0, 0.16) };
                let (bw, bc) = if on { (2.5, rgb(s.text)) } else if hot { (1., rgb(s.text)) } else { (1., alpha(rgb(edge), if x.level == 1 { 0.6 } else { 0.4 })) };
                let at = Bounds::new(point(b.origin.x + px(x.r.x), b.origin.y + px(x.r.y)), size(px(x.r.w), px(x.r.h)));
                window.paint_quad(quad(at, px(r), alpha(rgb(bg), a), px(bw), alpha(bc, a), BorderStyle::Solid));
            }
        },
    )
    .absolute()
    .inset_0();

    let mut names = div().absolute().inset_0();
    for (i, x) in tiles.iter().enumerate() {
        let (w, h) = (x.r.w, x.r.h);
        if w < 46. || h < 21. {
            continue;
        }
        let c = rgb(swatch(x.group).text);
        let top = x.level == 1;
        let name = tile_name(t, x);
        let dir = x.tail.is_none() && t.is_dir(x.node);
        let hold = div().absolute().left(px(x.r.x)).top(px(x.r.y)).w(px(w)).overflow_hidden().when(dims[i], |d| d.opacity(0.26));
        let el = if x.head > 0. {
            let fs = if top { 14. } else { 12.5 };
            hold.h(px(x.head))
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(if top { 11. } else { 7. }))
                .when(w > 152., |d| d.child(icon("dl-solid", if top { 15. } else { 12. }, c)))
                .child(cut(ui_text(fs, true, fs + 5., c)).flex_1().child(name))
                .when(w > 145., |d| d.child(ui_text(fs - 1., true, fs + 4., c).flex_none().whitespace_nowrap().child(size_of(x.bytes))))
        } else if w >= 134. && h >= 99. {
            let pad = (w.min(h) * 0.103).clamp(11., 20.);
            let (n, u) = parts(x.bytes);
            let fs = if w > 187. { 15. } else { 13.5 };
            // số không được rộng hơn ô
            let big = (w * 0.158).min(h * 0.29).clamp(22., 42.);
            hold.h(px(h))
                .p(px(pad))
                .flex()
                .flex_col()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .when(x.tail.is_none(), |d| d.child(icon(if dir { "dl-folder" } else { "dl-file" }, 15., c)))
                        .child(cut(ui_text(fs, true, fs + 5., c)).flex_1().child(name)),
                )
                .child(pix(&n, u, big, c, c))
        } else {
            let fs = if w > 100. { 13. } else if w > 72. { 12. } else { 11. };
            hold.h(px(h))
                .px(px(5.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(2.))
                .when(dir && h >= 83. && w >= 66., |d| d.child(icon("dl-folder", 15., c)))
                .child(cut(ui_text(fs, true, fs + 4., c)).max_w_full().child(name))
                .when(h >= 45. && w >= 64., |d| d.child(ui_text(fs - 1., false, fs + 3., alpha(c, 0.83)).whitespace_nowrap().child(size_of(x.bytes))))
        };
        names = names.child(el);
    }
    let _ = window;
    div()
        .id("dl-map")
        .relative()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .rounded(px(18.))
        .bg(p.s2)
        .cursor_pointer()
        .child(grid)
        .child(names)
        .on_mouse_move(|e, _, cx| {
            let i = at(cx, e.position).map(|x| x.0);
            if dl(cx).hint != i {
                set(cx, |d| d.hint = i);
            }
        })
        .on_hover(|on, _, cx| {
            if !*on {
                set(cx, |d| d.hint = None);
            }
        })
        .on_scroll(|e, _, cx| {
            if e.modifiers.control {
                let y = f32::from(e.delta.pixel_delta(px(20.)).y);
                if y != 0. {
                    set(cx, |d| d.depth = if y > 0. { (d.depth + 1).min(6) } else { d.depth.saturating_sub(1).max(1) });
                }
            }
        })
        .on_click(|e, _, cx| {
            let Some((_, x)) = at(cx, e.position()) else { return set(cx, |d| d.sel = None) };
            if x.tail.is_some() || e.click_count() >= 2 {
                return open_tile(cx, x);
            }
            set(cx, |d| {
                d.sel = Some(x.node);
                d.menu = None;
            });
        })
        .on_mouse_down(MouseButton::Right, |e, _, cx| {
            if let Some((_, x)) = at(cx, e.position).filter(|x| x.1.tail.is_none()) {
                let pos = e.position;
                set(cx, |d| {
                    d.sel = Some(x.node);
                    d.menu = Some((pos, x.node));
                });
            }
        })
        .into_any_element()
}

/* ---- danh sách ---- */

const W_AGE: f32 = 92.;
const W_SIZE: f32 = 74.;
const W_BAR: f32 = 110.;
const W_PCT: f32 = 78.;

fn danhsach(cx: &mut App, t: &Arc<Tree>) -> AnyElement {
    let p = &theme(cx).css;
    let d = cx.global::<Dl>();
    let cur = d.cur;
    let flat = d.found.is_some() || d.view == View::Big;
    let rows: Rc<Vec<u32>> = match (&d.found, d.view) {
        (Some(f), _) => Rc::new(f.list.clone()),
        (_, View::Big) => d.big.as_ref().filter(|b| b.0 == cur).map(|b| b.1.clone()).unwrap_or_default(),
        _ => Rc::new(t.kids(cur).to_vec()),
    };
    let top = rows.first().map_or(1, |k| t.bytes(*k)).max(1);
    let all = t.bytes(cur);
    let sel = d.sel;
    let empty = rows.is_empty();
    let rt = |w: f32, s: &'static str| ui_text(11., false, 15., p.t3).w(px(w)).flex_none().text_right().whitespace_nowrap().child(s);
    let head = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .h(px(32.))
        .px(px(18.))
        .border_b_1()
        .border_color(p.line2)
        .child(div().w(px(18.)).flex_none())
        .child(ui_text(11., false, 15., p.t3).flex_1().child("Tên"))
        .child(rt(W_AGE, "Sửa lần cuối"))
        .child(rt(W_SIZE, "Cỡ ↓"))
        .child(ui_text(11., false, 15., p.t3).w(px(W_BAR)).flex_none().child("So với lớn nhất"))
        .child(rt(W_PCT, if d.found.is_some() { "Của lượt quét" } else { "Của thư mục" }));
    let note = if d.found.is_some() { "Không có mục nào khớp." } else if d.view == View::Big { "Đang tìm…" } else { "Thư mục trống." };
    // rê chuột trong danh sách rất dài vẫn nhẹ: chỉ dựng các hàng đang thấy
    let (t2, order): (_, Rc<Vec<u32>>) = (t.clone(), Rc::new(t.kids(cur).iter().take(8).copied().collect()));
    let n = rows.len();
    // đổi thư mục / cách xem thì cuộn lại từ đầu
    let id = SharedString::from(format!("dl-ds-{}-{:?}-{}-{}", d.gen, d.view, cur, if d.found.is_some() { d.qgen } else { 0 }));
    let list = uniform_list(id, n, move |range, _, cx| {
        let p = &theme(cx).css;
        let now = now();
        let (s3, pick) = (p.s3, alpha(p.ok, 0.2));
        range
            .map(|i| {
                let k = rows[i];
                let dir = t2.is_dir(k);
                let branch = t2.under(k, cur);
                let tone = accent(order.iter().position(|x| *x == branch).unwrap_or(7), p);
                let on = sel == Some(k);
                let where_ = if flat { t2.up(k).map(|u| t2.path(u)) } else { None };
                div()
                    .id(("dl-ln", i))
                    .w_full()
                    .h(px(42.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(10.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .when(on, |d| d.bg(pick))
                    .when(!on, |d| d.hover(move |s| s.bg(s3)))
                    .on_click(move |e, _, cx| {
                        if e.click_count() >= 2 && dir {
                            return enter(cx, k);
                        }
                        set(cx, |d| {
                            d.sel = Some(k);
                            d.menu = None;
                        })
                    })
                    .on_mouse_down(MouseButton::Right, move |e, _, cx| {
                        let pos = e.position;
                        set(cx, |d| {
                            d.sel = Some(k);
                            d.menu = Some((pos, k));
                        })
                    })
                    .child(div().w(px(18.)).flex_none().child(icon(if dir { "dl-folder" } else { "dl-file" }, 15., tone)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(cut(ui_text(12.5, dir, 17., p.t1)).child(t2.name(k).to_string()))
                            .children(where_.map(|w| cut(ui_text(10.5, false, 14., p.t3)).child(w))),
                    )
                    .child(ui_text(11.5, false, 16., p.t2).w(px(W_AGE)).flex_none().text_right().whitespace_nowrap().child(age_text(t2.mtime(k), now)))
                    .child(ui_text(12.5, true, 17., p.t1).w(px(W_SIZE)).flex_none().text_right().whitespace_nowrap().child(note_size(&t2, k)))
                    .child(
                        div()
                            .w(px(W_BAR))
                            .h(px(5.))
                            .flex_none()
                            .rounded(px(3.))
                            .bg(p.s3)
                            .child(div().h_full().rounded(px(3.)).bg(tone).w(px((W_BAR * t2.bytes(k) as f32 / top as f32).min(W_BAR)))),
                    )
                    .child(mono_text(11., false, 15., p.t1).w(px(W_PCT)).flex_none().text_right().child(pct(t2.bytes(k), all)))
            })
            .collect::<Vec<_>>()
    })
    .size_full();
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .rounded(px(18.))
        .overflow_hidden()
        .bg(p.s2)
        .child(head)
        .child(div().flex_1().min_h_0().p(px(8.)).map(|d| if empty { d.child(ui_text(12., false, 17., p.t3).pt(px(18.)).text_center().child(note)) } else { d.child(list) }))
        .into_any_element()
}
/// Mục không chiếm chỗ thì nói rõ vì sao thay vì "0 B".
fn note_size(t: &Tree, k: u32) -> String {
    match t.flags(k) {
        f if f & core::LINK != 0 => "liên kết".into(),
        f if f & core::CLOUD != 0 && !t.is_dir(k) => "trên mây".into(),
        f if f & core::DENIED != 0 => "không đọc được".into(),
        _ => size_of(t.bytes(k)),
    }
}

/* ---- khung thông tin ---- */

fn info(cx: &mut App, t: &Arc<Tree>) -> AnyElement {
    let p = &theme(cx).css;
    let d = cx.global::<Dl>();
    let (cur, sel) = (d.cur, d.sel);
    let f = sel.unwrap_or(cur);
    let dir = t.is_dir(f);
    let (n, u) = parts(t.bytes(f));
    let s3 = p.s3;
    let title = div()
        .flex()
        .items_center()
        .gap(px(9.))
        .min_h(px(28.))
        .child(icon(if f == ROOT { "dl-disk" } else if dir { "dl-folder" } else { "dl-file" }, 18., p.t1))
        .child(cut(ui_text(15., true, 21., p.t1)).flex_1().child(t.name(f).to_string()))
        .when(sel.is_some(), |d| {
            d.child(
                div()
                    .id("dl-bo")
                    .size(px(24.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(12.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(s3))
                    .tooltip(tip("Bỏ chọn (Esc)"))
                    .on_click(|_, _, cx| set(cx, |d| d.sel = None))
                    .child(icon("dl-x", 14., p.t2)),
            )
        });
    let mut acts = div().flex().flex_none().gap(px(6.)).mt(px(14.));
    if sel.is_some() && dir {
        let t1 = p.t1;
        acts = acts
            .child(
                div()
                    .id("dl-vao")
                    .flex_1()
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(7.))
                    .rounded(px(10.))
                    .bg(t1)
                    .cursor_pointer()
                    .hover(move |s| s.bg(alpha(t1, 0.85)))
                    .on_click(move |_, _, cx| enter(cx, f))
                    .child(icon("dl-enter", 14., p.bg))
                    .child(ui_text(13., true, 18., p.bg).child("Vào")),
            )
            .child(soft("dl-mo", p).w(px(34.)).flex_none().tooltip(tip("Mở vị trí")).on_click(move |_, _, cx| reveal(cx, f)).child(icon("dl-open", 15., p.t1)));
    } else {
        acts = acts.child(soft("dl-mo", p).flex_1().on_click(move |_, _, cx| reveal(cx, f)).child(icon("dl-open", 15., p.t1)).child(ui_text(12.5, false, 17., p.t1).child("Mở vị trí")));
    }
    acts = acts.child(soft("dl-chep", p).w(px(34.)).flex_none().tooltip(tip("Chép đường dẫn")).on_click(move |_, _, cx| copy(cx, f)).child(icon("dl-copy", 14., p.t1)));
    if sel.is_some() && f != cur && f != ROOT {
        acts = acts.child(soft("dl-xoa", p).w(px(34.)).flex_none().tooltip(tip("Chuyển vào Thùng rác (Delete)")).on_click(move |_, _, cx| xoa::ask(cx, f)).child(icon("dl-trash", 14., p.bad)));
    }

    let pair = |a: &'static str, b: String| div().flex().justify_between().gap(px(10.)).child(ui_text(12., false, 17., p.t3).flex_none().child(a)).child(cut(ui_text(12., true, 17., p.t1)).child(b));
    let mut side = div()
        .id("dl-side")
        .w(px(SIDE))
        .flex_none()
        .h_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .rounded(px(18.))
        .bg(p.s2)
        .px(px(15.))
        .pt(px(14.))
        .pb(px(12.))
        .child(title)
        .when(sel.is_some(), |d| d.child(cut(ui_text(11., false, 15., p.t3)).flex_none().mt(px(3.)).child(t.path(f))))
        .child(div().flex_none().mt(px(14.)).child(pix(&n, u, 44., p.t1, p.t2)));
    if dir {
        let c = |ic: &'static str, n: u32| div().flex().items_center().gap(px(6.)).child(icon(ic, 13., p.t2)).child(mono_text(12., false, 17., p.t2).child(count(n as u64)));
        side = side.child(div().flex().flex_none().gap(px(16.)).mt(px(9.)).child(c("dl-file", t.files(f))).child(c("dl-folder", t.dirs(f))));
    }
    side = side.child(acts);
    if f != cur {
        side = side.child(div().mt(px(14.)).flex_none().child(pair("Của thư mục", pct(t.bytes(f), t.bytes(cur)))));
    }
    if dir {
        let kids: Vec<u32> = t.kids(f).iter().take(8).copied().collect();
        let all = t.bytes(f).max(1) as f32;
        let bars: Vec<(f32, Rgba)> = kids.iter().enumerate().map(|(i, k)| (t.bytes(*k) as f32 / all, accent(i, p))).collect();
        let rest = p.line2;
        side = side.child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    window.paint_quad(fill(b, rest).corner_radii(px(4.5)));
                    let (mut x, w) = (b.origin.x, f32::from(b.size.width));
                    let last = bars.len().saturating_sub(1);
                    for (i, (f, c)) in bars.iter().enumerate() {
                        let seg = px(f * w);
                        let r = |on: bool| if on { px(4.5) } else { px(0.) };
                        let end = r(i == last && x + seg >= b.right() - px(1.));
                        window.paint_quad(fill(Bounds::new(point(x, b.origin.y), size(seg, b.size.height)), *c).corner_radii(Corners { top_left: r(i == 0), bottom_left: r(i == 0), top_right: end, bottom_right: end }));
                        x += seg;
                    }
                },
            )
            .flex_none()
            .mt(px(14.))
            .h(px(9.))
            .w_full(),
        );
        let more = t.kids(f).len();
        side = side.child(div().flex().flex_col().flex_none().mt(px(10.)).children(kids.iter().enumerate().map(|(i, &k)| {
            div()
                .id(("dl-it", i))
                .flex()
                .items_center()
                .gap(px(10.))
                .h(px(34.))
                .px(px(6.))
                .mx(px(-6.))
                .rounded(px(9.))
                .cursor_pointer()
                .hover(move |s| s.bg(s3))
                .on_click(move |_, _, cx| if dl(cx).tree.as_ref().is_some_and(|t| t.is_dir(k)) { enter(cx, k) } else { set(cx, |d| d.sel = Some(k)) })
                .child(div().size(px(8.)).rounded(px(4.)).flex_none().bg(accent(i, p)))
                .child(cut(ui_text(12.5, false, 17., p.t1)).flex_1().child(t.name(k).to_string()))
                .child(ui_text(12., true, 17., p.t2).whitespace_nowrap().child(size_of(t.bytes(k))))
        })));
        if more > kids.len() {
            side = side.child(
                soft("dl-all", p)
                    .flex_none()
                    .mt(px(8.))
                    .on_click(move |_, _, cx| {
                        if f != dl(cx).cur {
                            enter(cx, f);
                        }
                        set(cx, |d| d.view = View::List)
                    })
                    .child(ui_text(12.5, false, 17., p.t1).child(format!("Xem cả {} mục", count(more as u64))))
                    .child(icon("dl-next", 12., p.t1)),
            );
        }
    } else {
        let e = core::ext(t.name(f)).to_uppercase();
        side = side.child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(10.))
                .mt(px(14.))
                .pt(px(14.))
                .border_t_1()
                .border_color(p.line2)
                .child(pair("Loại", if e.is_empty() { "File".into() } else { e }))
                .child(pair("Số byte", count(t.bytes(f))))
                .child(pair("Sửa lần cuối", age_text(t.mtime(f), now()))),
        );
        // vòng chấm: phần của file trong thư mục đang xem
        let share = t.bytes(f) as f32 / t.bytes(cur).max(1) as f32;
        let (ok, off) = (p.ok, p.s3);
        side = side.child(
            div()
                .relative()
                .flex_none()
                .mt(px(14.))
                .h(px(150.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(5.))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |b, _, window, _| {
                            let (x0, y0) = (f32::from(b.center().x), f32::from(b.center().y));
                            let (mut on, mut out) = (vec![], vec![]);
                            for k in 0..5 {
                                let r = 72. - k as f32 * 6.4;
                                let n = (r * std::f32::consts::TAU / 6.4).round() as usize;
                                for i in 0..n {
                                    let f = i as f32 / n as f32;
                                    let a = f * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                                    (if f < share { &mut on } else { &mut out }).push((x0 + a.cos() * r, y0 + a.sin() * r));
                                }
                            }
                            fill_circles(window, &out, 2., off);
                            fill_circles(window, &on, 2., ok);
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .child(pix(&pct(t.bytes(f), t.bytes(cur)), "", 24., p.t1, p.t2))
                .child(ui_text(11., false, 15., p.t3).child("Của thư mục")),
        );
    }
    side.into_any_element()
}

/* ---- chân trang, menu chuột phải ---- */

fn foot(cx: &mut App, t: &Arc<Tree>, map: bool) -> Div {
    let p = &theme(cx).css;
    let d = cx.global::<Dl>();
    let skipped = d.ctl.as_ref().map_or(0, |c| c.skipped.load(Relaxed));
    let hint = d.hint.filter(|_| map).and_then(|i| d.tiles.as_ref()?.1.get(i).copied()).map(|x| {
        let full = t.path(x.node);
        let base = t.path(d.cur);
        let rel = full.strip_prefix(&base).unwrap_or(&full).trim_start_matches('\\').to_string();
        let tail = if x.tail.is_some() { if rel.is_empty() { "mục khác" } else { " \\ mục khác" } } else { "" };
        (format!("{rel}{tail}"), format!("{} · {}", size_of(x.bytes), pct(x.bytes, t.bytes(d.cur))))
    });
    let small = |s: String, c: Rgba| ui_text(11., false, 15., c).whitespace_nowrap().child(s);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(14.))
        .h(px(18.))
        .px(px(4.))
        .child(div().flex().items_center().gap(px(7.)).child(div().size(px(6.)).rounded(px(3.)).bg(p.ok)).child(mono_text(11., false, 15., p.t2).child(format!("{} s", vn(d.took as f64, 2)))))
        .when(skipped > 0, |x| x.child(small(format!("{} mục bỏ qua", count(skipped)), p.t3)))
        .when(t.capped, |x| x.child(small("Quá nhiều file: phần còn lại chỉ cộng vào cỡ thư mục".into(), p.warn)))
        .child(small(format!("{} file · {} thư mục", count(t.files(ROOT) as u64), count(t.dirs(ROOT) as u64)), p.t3))
        .child(div().flex_1())
        .children(hint.map(|(a, b)| div().min_w_0().flex().gap(px(10.)).child(cut(ui_text(11., false, 15., p.t2)).max_w(px(320.)).child(a)).child(ui_text(11., true, 15., p.t1).flex_none().whitespace_nowrap().child(b))))
        .child(
            div()
                .id("dl-i")
                .flex_none()
                .tooltip(tip("Chỉ đọc tên, cỡ và ngày của file, không mở file. Xoá là đưa vào Thùng rác và luôn hỏi trước. Cỡ là kích thước logic: file thưa và liên kết cứng tính đủ ở mỗi nơi. Mục bỏ qua là nơi Windows không cho đọc, nên tổng có thể khác số \"đã dùng\" của ổ."))
                .child(icon("dl-info", 13., p.t3)),
        )
}

fn menu(cx: &mut App, t: &Arc<Tree>) -> Option<AnyElement> {
    let (pos, n) = cx.global::<Dl>().menu?;
    let p = &theme(cx).css;
    let s3 = p.s3;
    let item = |id: &'static str, ic: &'static str, text: &'static str, c: Rgba, f: fn(&mut App, u32)| {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(9.))
            .px(px(10.))
            .py(px(7.))
            .rounded(px(9.))
            .cursor_pointer()
            .hover(move |s| s.bg(s3))
            .on_click(move |_, _, cx| f(cx, n))
            .child(icon(ic, 13., c))
            .child(ui_text(12.5, false, 17., c).child(text))
    };
    let b = menu_box(cx)
        .w(px(196.))
        .p(px(5.))
        .rounded(px(14.))
        .when(t.is_dir(n), |d| d.child(item("dl-m1", "dl-enter", "Vào thư mục", p.t1, enter)))
        .child(item("dl-m2", "dl-open", "Mở vị trí", p.t1, reveal))
        .child(item("dl-m3", "dl-copy", "Chép đường dẫn", p.t1, copy))
        .child(item("dl-m4", "dl-trash", "Chuyển vào Thùng rác", p.bad, xoa::ask));
    Some(
        deferred(anchored().position(pos).snap_to_window_with_margin(px(8.)).child(div().id("dl-menu").occlude().on_mouse_down_out(|_, _, cx| set(cx, |d| d.menu = None)).child(b)))
            .with_priority(10)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::{hit, Rect, Tile};

    #[test]
    fn bam_trung_o_trong_cung() {
        let r = |x, y, w, h| Tile { r: Rect { x, y, w, h }, node: 0, bytes: 1, level: 1, group: 0, tone: 0, head: 0., tail: None };
        let v = [r(0., 0., 100., 100.), r(10., 40., 20., 20.), r(100., 0., 50., 100.)];
        assert_eq!(hit(&v, 15., 45.), Some(1));
        assert_eq!(hit(&v, 50., 50.), Some(0));
        assert_eq!(hit(&v, 100., 5.), Some(2));
        assert_eq!(hit(&v, 151., 5.), None);
    }
}
