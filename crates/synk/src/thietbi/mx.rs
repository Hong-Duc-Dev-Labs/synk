//! Logitech MX Master 3 (DevMx.svelte): Nút bấm theo app / Trỏ & cuộn / Pin & kết nối / Flow.
//! Thật (chỉ đọc, HID++ qua đầu thu): pin, sạc, firmware, Easy-Switch (số máy + máy đang dùng), SmartShift ban đầu.
//! Mẫu: gán nút, tốc độ trỏ / cuộn, Flow — chưa ghi gì vào chuột (KHÔNG gửi gói ghi lạ vào thiết bị thật).

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::periph::logitech::LogiInfo;
use synk_ui::icons::lin;
use synk_ui::theme::{alpha, theme};
use synk_ui::widgets::controls::{pin, Seg, Toggle};

use super::mau::*;
use super::ui::*;
use super::{demo_slider, upd, Tb};

pub fn sec(cx: &App, k: &str) -> Div {
    let tb = cx.global::<Tb>();
    let p = &theme(cx).css;
    let l = match &tb.logi {
        Some(Ok(l)) => l,
        Some(Err(e)) => return card(cx).child(t(e.clone(), 12., p.bad)),
        None => return card(cx).child(t("Không thấy chuột Logitech (cắm đầu thu Bolt / Unifying rồi bấm ↻).", 12., p.t3)),
    };
    match k {
        "btn" => btn(cx, tb),
        "point" => point_sec(cx, tb),
        "power" => power(cx, tb, l),
        _ => flow(cx, tb),
    }
}

fn short_name(n: &str) -> String {
    n.replace("Adobe ", "").replace("Microsoft ", "").replace("Google ", "")
}

/// ô chữ viết tắt màu của app (`i` trong DevMx)
fn tag(cx: &App, k: &str) -> Div {
    let _ = cx;
    let (s, c) = app_info(k).map(|a| (a.2, a.3)).unwrap_or(("?", "#9aa0b4"));
    let c = hex(c);
    div()
        .size(px(18.))
        .flex_none()
        .rounded(px(5.))
        .bg(rgb(0x0c1220))
        .border_1()
        .border_color(alpha(c, 0.45))
        .flex()
        .items_center()
        .justify_center()
        .child(bold(t(s, 9.5, c)))
}

/// ô popup nổi (`.pop`)
fn pop(cx: &App) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .flex_col()
        .p(px(5.))
        .rounded(px(12.))
        .bg(p.s2)
        .border_1()
        .border_color(p.line2)
        .shadow(vec![BoxShadow { color: hsla(0., 0., 0., 0.5), offset: point(px(0.), px(12.)), blur_radius: px(32.), spread_radius: px(0.), inset: false }])
}

fn pop_item(cx: &App, id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    let p = &theme(cx).css;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(9.))
        .py(px(5.))
        .rounded(px(7.))
        .cursor_pointer()
        .text_size(px(11.))
        .whitespace_nowrap()
        .text_color(if on { p.ok } else { p.t2 })
        .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
        .hover(|s| s.bg(p.s3).text_color(p.t1))
}

fn pop_group(cx: &App, s: &str) -> Div {
    div().px(px(9.)).pt(px(6.)).pb(px(2.)).child(t(s.to_string(), 10., theme(cx).css.t3))
}

fn btn(cx: &App, tb: &Tb) -> Div {
    let p = &theme(cx).css;
    let m = &tb.mau.mx;
    let ui = &tb.mau.ui;
    let cur = if m.apps.contains(&ui.mx_app) { ui.mx_app.clone() } else { "all".to_string() };
    // ===== hàng app =====
    let mut apps = div().flex().flex_wrap().items_center().gap(px(6.)).child(div().mr(px(2.)).child(t("Áp cho", 11., p.t3)));
    for (i, a) in m.apps.iter().enumerate() {
        let on = *a == cur;
        let a2 = a.clone();
        let mut chip_ = div()
            .id(("mx-app", i))
            .flex()
            .items_center()
            .gap(px(6.))
            .pl(px(if a == "all" { 10. } else { 6. }))
            .pr(px(11.))
            .h(px(26.))
            .rounded(px(999.))
            .border_1()
            .border_color(if on { gpui_kit::transparent_black().into() } else { p.line2 })
            .bg(if on { p.ok } else { p.s1 })
            .cursor_pointer()
            .text_size(px(11.))
            .text_color(if on { ink() } else { p.t2 })
            .when(on, |d| d.font_weight(FontWeight::SEMIBOLD));
        if a == "all" {
            chip_ = chip_.child(lin("dots", 13., if on { ink() } else { p.t2 })).child("Mọi app");
        } else {
            let name = app_info(a).map(|x| short_name(x.1)).unwrap_or_else(|| a.clone());
            chip_ = chip_.child(tag(cx, a)).child(name);
            if on {
                let a3 = a.clone();
                chip_ = chip_.child(
                    div().id(("mx-del", i)).ml(px(2.)).opacity(0.6).hover(|s| s.opacity(1.)).child(t("×", 13., ink())).on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        let a3 = a3.clone();
                        upd(cx, move |tb| {
                            tb.mau.mx.apps.retain(|x| *x != a3);
                            tb.mau.mx.map.remove(&a3);
                            tb.mau.ui.mx_app = "all".into();
                            tb.mau.ui.mx_open = None;
                        })
                    }),
                );
            }
        }
        apps = apps.child(chip_.on_click(move |_, _, cx| {
            let a2 = a2.clone();
            upd(cx, move |tb| {
                tb.mau.ui.mx_app = a2;
                tb.mau.ui.mx_open = None;
            })
        }));
    }
    let free: Vec<&(&str, &str, &str, &str, &str, bool)> = MX_APPS.iter().filter(|a| !m.apps.iter().any(|x| x == a.0)).collect();
    if !free.is_empty() {
        let mut addw = div().relative().child(
            div()
                .id("mx-add")
                .flex()
                .items_center()
                .gap(px(5.))
                .px(px(11.))
                .h(px(26.))
                .rounded(px(999.))
                .border_1()
                .border_dashed()
                .border_color(p.line2)
                .cursor_pointer()
                .hover(|s| s.border_color(p.t3))
                .child(t("+", 14., p.t2))
                .child(t("Thêm app", 11., p.t2))
                .on_click(|_, _, cx| upd(cx, |tb| tb.mau.ui.mx_adding = !tb.mau.ui.mx_adding)),
        );
        if ui.mx_adding {
            let add = |a: &'static str| {
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    upd(cx, move |tb| {
                        let base = tb.mau.mx.map.get("all").cloned().unwrap_or_default();
                        tb.mau.mx.map.insert(a.to_string(), base);
                        tb.mau.mx.apps.push(a.to_string());
                        tb.mau.ui.mx_app = a.to_string();
                        tb.mau.ui.mx_adding = false;
                    })
                }
            };
            let mut list = div().id("mx-al").flex().flex_col().max_h(px(300.)).overflow_y_scroll();
            let running: Vec<_> = free.iter().filter(|a| a.5).collect();
            if !running.is_empty() {
                list = list.child(pop_group(cx, "Đang mở"));
                for a in running {
                    list = list.child(
                        pop_item(cx, SharedString::from(format!("mx-r-{}", a.0)), false)
                            .child(tag(cx, a.0))
                            .child(a.1)
                            .child(div().flex_1())
                            .child(div().size(px(6.)).rounded(px(3.)).bg(p.ok))
                            .on_click(add(a.0)),
                    );
                }
            }
            for g in MX_GROUPS {
                let items: Vec<_> = free.iter().filter(|a| a.4 == g && !a.5).collect();
                if items.is_empty() {
                    continue;
                }
                list = list.child(pop_group(cx, g));
                for a in items {
                    list = list.child(pop_item(cx, SharedString::from(format!("mx-a-{}", a.0)), false).child(tag(cx, a.0)).child(a.1).on_click(add(a.0)));
                }
            }
            addw = addw.child(deferred(
                pop(cx)
                    .id("mx-addpop")
                    .absolute()
                    .top(px(30.))
                    .left_0()
                    .w(px(250.))
                    .gap(px(4.))
                    .occlude()
                    .child(list)
                    .child(div().border_t_1().border_color(p.line).pt(px(4.)).child(t("Tìm app / chọn file .exe: chưa có ở bản Rust.", 10., p.t3).px(px(9.)).py(px(4.))))
                    .on_mouse_down_out(|_, _, cx| upd(cx, |tb| tb.mau.ui.mx_adding = false)),
            ).with_priority(1));
        }
        apps = apps.child(addw);
    }
    let cur_name = app_info(&cur).map(|a| a.1).unwrap_or("");
    let sub = if cur == "all" {
        "Nút hoạt động thế này ở mọi app (trừ app có bộ nút riêng). Bấm vào ô chú thích để đổi.".to_string()
    } else {
        format!("Khi đang dùng {cur_name}, nút đổi theo bộ này. Bấm vào ô chú thích để đổi.")
    };
    // ===== ảnh + chú thích =====
    let map = m.map.get(&cur).cloned().unwrap_or_default();
    let base = m.map.get("all").cloned().unwrap_or_default();
    let (w, h) = (520., 520. * 864. / 1000.);
    let lines: Vec<((f32, f32), (f32, f32))> = MX_BTNS.iter().map(|b| ((b.2 / 100., b.3 / 100.), (b.4 / 100., b.5 / 100.))).collect();
    let mut pic = div()
        .relative()
        .w(px(w))
        .h(px(h))
        .flex_none()
        .children(synk_ui::devimg::dev_img("mx").map(|im| img(im).size_full().object_fit(ObjectFit::Contain)));
    // 1.0.19: đường chỉ + chấm vẽ ở lớp sau (deferred) — canvas đặt thẳng trên ảnh bị bộ render vẽ ảnh đè lên, mất đường chỉ
    let mut ov = div().relative().size_full().child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let (ox, oy, w, h) = (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height));
                    for (a, c) in &lines {
                        // 1.0.15: đường chỉ rõ hơn (dày, sáng) + chấm tròn ở chỗ nút trên chuột
                        let mut pb = stroke(1.6);
                        pb.move_to(point(px(ox + w * a.0), px(oy + h * a.1)));
                        pb.line_to(point(px(ox + w * c.0), px(oy + h * c.1)));
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, alpha(rgb(0xffffff), 0.7));
                        }
                        let (cx0, cy0) = (ox + w * c.0, oy + h * c.1);
                        window.paint_quad(fill(Bounds::new(point(px(cx0 - 3.5), px(cy0 - 3.5)), size(px(7.), px(7.))), rgb(0xffffff)).corner_radii(px(3.5)));
                    }
                },
            )
            .absolute()
            .size_full(),
        );
    for (i, b) in MX_BTNS.iter().enumerate() {
        let open = ui.mx_open == Some(i);
        ov = ov.child(
            div()
                .absolute()
                .left(relative(b.2 / 100.))
                .top(relative(b.3 / 100.))
                .ml(px(-6.))
                .mt(px(-6.))
                .size(px(12.))
                .rounded(px(6.))
                .border_2()
                .border_color(if open { p.ok } else { rgb(0xffffff) })
                .bg(if open { p.ok } else { Rgba { r: 0., g: 0., b: 0., a: 0.35 } }),
        );
    }
    // vẽ sau nhưng vẫn cắt theo khung cuộn (deferred() thường không cắt → cuộn dở thì đường chỉ tràn lên tiêu đề)
    pic = pic.child(
        canvas(
            move |b, window, cx| {
                let mut el = ov.into_any_element();
                el.layout_as_root(size(AvailableSpace::Definite(b.size.width), AvailableSpace::Definite(b.size.height)), window, cx);
                let mask = window.content_mask();
                window.defer_draw(el, b.origin, 0, Some(mask));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full(),
    );
    for (i, b) in MX_BTNS.iter().enumerate() {
        let open = ui.mx_open == Some(i);
        let a = map.get(i).cloned().unwrap_or_default();
        let chg = cur != "all" && base.get(i) != Some(&a);
        let right = b.6;
        let label = div()
            .id(("mx-lb", i))
            .absolute()
            .top(relative(b.5 / 100.))
            .mt(px(-20.))
            .map(|d| if right { d.left(relative(b.4 / 100.)) } else { d.right(relative(1. - b.4 / 100.)) })
            .flex()
            .flex_col()
            .gap(px(1.))
            .px(px(11.))
            .py(px(7.))
            .min_w(px(110.))
            .max_w(px(170.))
            .rounded(px(8.))
            .bg(p.s2)
            .border_1()
            .border_color(if open { p.ok } else { p.line2 })
            .cursor_pointer()
            .hover(|s| s.border_color(p.t3))
            .child(bold(t(act_name(&a), 13., if chg { p.ok } else { p.t1 })).whitespace_nowrap().overflow_hidden().text_ellipsis())
            .child(t(b.1, 10., p.t3))
            .on_click(move |_, _, cx| {
                upd(cx, move |tb| {
                    tb.mau.ui.mx_open = if tb.mau.ui.mx_open == Some(i) { None } else { Some(i) };
                    tb.mau.ui.mx_adding = false;
                })
            });
        pic = pic.child(label);
        if open {
            let mut menu = div().id("mx-acts").flex().flex_col().max_h(px(300.)).overflow_y_scroll();
            for (g, items) in MX_ACTS.iter() {
                menu = menu.child(pop_group(cx, g));
                for (k, n) in items.iter() {
                    let (k, cur2) = (*k, cur.clone());
                    menu = menu.child(pop_item(cx, SharedString::from(format!("mx-act-{k}")), a == k).child(*n).on_click(move |_, _, cx| {
                        let cur2 = cur2.clone();
                        upd(cx, move |tb| {
                            if let Some(m) = tb.mau.mx.map.get_mut(&cur2) {
                                m[i] = k.to_string();
                            }
                            tb.mau.ui.mx_open = None;
                        })
                    }));
                }
            }
            pic = pic.child(deferred(
                pop(cx)
                    .id(("mx-pop", i))
                    .absolute()
                    .top(relative(b.5 / 100.))
                    .mt(px(24.))
                    .map(|d| if right { d.left(relative(b.4 / 100.)) } else { d.right(relative(1. - b.4 / 100.)) })
                    .min_w(px(190.))
                    .occlude()
                    .child(menu)
                    .on_mouse_down_out(|_, _, cx| upd(cx, |tb| tb.mau.ui.mx_open = None)),
            ).with_priority(1));
        }
    }
    card(cx)
        .child(apps)
        .child(div().mt(px(6.)).child(t(sub, 11., p.t3)))
        .child(div().flex().justify_center().pt(px(4.)).child(pic))
}

fn h4(cx: &App, ico: &str, s: &str, first: bool) -> Div {
    let p = &theme(cx).css;
    div().flex().items_center().gap(px(7.)).mt(px(if first { 0. } else { 16. })).mb(px(2.)).child(lin(ico, 14., p.t3)).child(bold(t(s.to_string(), 11., p.t2)))
}

fn tog(cx: &App, ico: &str, name: &str, tip: &str, id: &'static str, on: bool, set: fn(&mut Mau, bool)) -> Div {
    kr(cx, false).child(kx(cx, ico, name, tip)).child(Toggle::new(id, on).on_toggle(move |v, _, cx| upd(cx, |tb| set(&mut tb.mau, v))))
}

fn point_sec(cx: &App, tb: &Tb) -> Div {
    let p = &theme(cx).css;
    let m = &tb.mau.mx;
    let pct = |v: i32| format!("{v}%");
    card(cx)
        .child(h4(cx, "pointer", "Con trỏ", true))
        .child(
            kr(cx, false).child(kl(cx, "gauge", "Tốc độ trỏ")).child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(t("chậm", 10., p.t3))
                    .child(demo_slider(cx, "mx-speed", (0., 100., 1.), m.speed as f32, Some(170.), pct(m.speed), |m, v| m.mx.speed = v as i32))
                    .child(t("nhanh", 10., p.t3)),
            ),
        )
        .child(tog(cx, "bolt", "Tăng tốc con trỏ", "Rê nhanh thì trỏ đi xa hơn", "mx-accel", m.accel, |m, v| m.mx.accel = v))
        .child(h4(cx, "ring", "Bánh xe cuộn", false))
        .child(tog(cx, "ring", "SmartShift", "Lăn mạnh thì bánh xe tự quay tự do, lăn chậm thì từng nấc", "mx-ss", m.smart_shift, |m, v| m.mx.smart_shift = v))
        .child(
            kr(cx, false)
                .when(!m.smart_shift, |d| d.opacity(0.5))
                .child(kl(cx, "gauge", "Độ nhạy SmartShift"))
                .child(demo_slider(cx, "mx-ssat", (1., 50., 1.), m.shift_at as f32, Some(170.), m.shift_at.to_string(), |m, v| m.mx.shift_at = v as i32)),
        )
        .child(kr(cx, false).child(kl(cx, "pulse", "Tốc độ cuộn")).child(demo_slider(cx, "mx-ws", (0., 100., 1.), m.wheel_speed as f32, Some(170.), pct(m.wheel_speed), |m, v| m.mx.wheel_speed = v as i32)))
        .child(kr(cx, false).child(kl(cx, "repeat", "Chiều cuộn")).child(Seg::new("mx-nat", ["Chuẩn", "Tự nhiên"], m.natural as usize).on_pick(|i, _, cx| upd(cx, |tb| tb.mau.mx.natural = i == 1))))
        .child(tog(cx, "layers", "Cuộn mượt", "Trang trôi nhẹ thay vì nhảy từng nấc", "mx-smooth", m.smooth, |m, v| m.mx.smooth = v))
        .child(h4(cx, "repeat", "Bánh xe ngón cái (cuộn ngang)", false))
        .child(kr(cx, false).child(kl(cx, "gauge", "Tốc độ")).child(demo_slider(cx, "mx-hs", (0., 100., 1.), m.h_speed as f32, Some(170.), pct(m.h_speed), |m, v| m.mx.h_speed = v as i32)))
        .child(kr(cx, false).child(kl(cx, "repeat", "Đảo chiều")).child(Toggle::new("mx-hinv", m.h_invert).on_toggle(|v, _, cx| upd(cx, |tb| tb.mau.mx.h_invert = v))))
        .child(hint(cx, "info", "Giá trị SmartShift ban đầu đọc từ chuột; mọi chỉnh ở đây là bản mẫu — chưa ghi vào chuột.", false))
}

fn power(cx: &App, tb: &Tb, l: &LogiInfo) -> Div {
    let p = &theme(cx).css;
    let m = &tb.mau.mx;
    let mut c = card(cx);
    match l.battery {
        Some(b) => {
            let days = ((b as f32 / 100.) * 70.).round();
            c = c.child(
                inner(cx)
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .px(px(14.))
                    .py(px(12.))
                    .child(pin(cx, b, l.charging, 26.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(mono(format!("{b} %"), 15., p.t1).font_weight(FontWeight::MEDIUM))
                            .child(t(if l.charging { "Đang sạc (USB-C)".to_string() } else { format!("Còn khoảng {days} ngày dùng") }, 11., p.t2)),
                    ),
            );
        }
        None => c = c.child(t("Chuột chưa báo pin (đang ngủ? rê chuột rồi bấm ↻).", 12., p.t3)),
    }
    c = c.child(div().mt(px(6.)).child(t("Sạc 1 phút dùng được ~3 giờ. Đầy pin dùng ~70 ngày.", 11., p.t3)));
    c = c.child(h4(cx, "layers", "Easy-Switch — 3 máy, bấm nút dưới chuột để đổi", false));
    let (n, now) = l.hosts.unwrap_or((3, 1));
    let mut chs = div().flex().gap(px(8.)).mt(px(8.));
    for i in 0..(n.max(1) as usize).min(3) {
        let on = now as usize == i + 1;
        let (name, conn) = m.channels.get(i).copied().unwrap_or(("", ""));
        let (name, conn) = if on && name.is_empty() { ("Máy này", "Bolt") } else { (name, conn) };
        let empty = conn.is_empty();
        chs = chs.child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(12.))
                .py(px(10.))
                .rounded(px(10.))
                .bg(p.s1)
                .border_1()
                .border_color(if on { alpha(p.ok, 0.55) } else { p.line })
                .when(empty && !on, |d| d.opacity(0.6))
                .child(
                    div()
                        .size(px(24.))
                        .flex_none()
                        .rounded(px(12.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(if on { p.ok } else { p.s3 })
                        .child(mono((i + 1).to_string(), 11., if on { ink() } else { p.t2 }).font_weight(FontWeight::MEDIUM)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(bold(t(if name.is_empty() { "Trống" } else { name }, 11., p.t1)))
                        .child(t(if empty { "Giữ nút 3 giây để ghép máy mới" } else if conn == "Bolt" { "Đầu thu Logi Bolt" } else { conn }, 10., p.t3)),
                )
                .when(on, |d| d.child(div().absolute().top(px(6.)).right(px(9.)).child(t("đang dùng", 10., p.ok)))),
        );
    }
    c = c.child(chs);
    if l.hosts.is_some() {
        c = c.child(hint(cx, "info", format!("Đọc từ chuột: {n} kênh, đang dùng kênh {now}. Tên máy các kênh khác là bản mẫu."), false));
    }
    c.child(kr(cx, false).child(kl(cx, "chip", "Firmware")).child(mono(l.fw.clone().unwrap_or_else(|| "—".into()), 11., p.t1).font_weight(FontWeight::MEDIUM)))
}

fn flow(cx: &App, tb: &Tb) -> Div {
    let p = &theme(cx).css;
    let m = &tb.mau.mx;
    let pc = |name: &str, on: bool| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .px(px(22.))
            .py(px(14.))
            .rounded(px(12.))
            .bg(p.s1)
            .border_1()
            .border_color(if on { alpha(p.ok, 0.55) } else { p.line })
            .child(lin("anchor", 22., if on { p.ok } else { p.t2 }))
            .child(bold(t(name.to_string(), 11., p.t1)))
    };
    let peer = m.channels.iter().skip(1).find(|c| !c.0.is_empty()).map(|c| c.0).unwrap_or("Máy kia");
    card(cx)
        .child(kr(cx, true).child(kx(cx, "expand", "Bật Flow", "Rê chuột qua mép màn hình là sang máy kia — chuột, bàn phím, chép dán đi theo")).child(Toggle::new("mx-flow", m.flow_on).on_toggle(|v, _, cx| upd(cx, |tb| tb.mau.mx.flow_on = v))))
        .child(
            div()
                .flex()
                .flex_col()
                .when(!m.flow_on, |d| d.opacity(0.5))
                .child(div().flex().items_center().justify_center().gap(px(18.)).pt(px(20.)).pb(px(6.)).child(pc("Máy này", true)).child(t("⇄", 18., p.t3)).child(pc(peer, false)))
                .child(kr(cx, false).child(kl(cx, "pointer", "Cách chuyển máy")).child(Seg::new("mx-fctrl", ["Chạm mép màn hình", "Giữ Ctrl + chạm mép"], m.flow_ctrl as usize).on_pick(|i, _, cx| upd(cx, |tb| tb.mau.mx.flow_ctrl = i == 1))))
                .child(tog(cx, "layers", "Chép & dán giữa 2 máy", "Chữ, ảnh, file nhỏ", "mx-fclip", m.flow_clip, |m, v| m.mx.flow_clip = v)),
        )
        .child(hint(cx, "info", "Hai máy cần cùng mạng và cùng mở S.ynk (bản mẫu — chưa nối thật).", false))
}
