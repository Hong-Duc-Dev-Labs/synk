//! Màn "Quản lý font" (mở từ ô tiện ích ở Trang chủ) — font đã cài trong Windows: xem, cài thêm font vào tài khoản, gỡ font tài khoản.
//! Lõi: synk-core fontmay.rs (sổ đăng ký HKLM + HKCU, tên họ / kiểu đọc trong file font).
//! Quét ở luồng riêng; xong gửi Event::FontMay → main.rs gọi [`on_event`] đọc lại [`fontmay::state`].
//! Khác Cài đặt › "Font đi theo ổ" (font trên ổ USB nạp tạm): màn này cài/gỡ font người dùng.
//! Ô tìm có bộ gõ Telex tiếng Việt tối giản (aa→â, aw→ă, s/f/r/x/j dấu thanh…).

use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::fontmay::{self, State};
use synk_ui::icons::{icon, lin};
use synk_ui::theme::{alpha, theme, FONT_MONO};

/// Vẽ tối đa ngần này họ mỗi khung (cửa sổ vẽ lại 4 lần/giây khi tab tĩnh) — "Hiện tất cả" để mở hết.
const SHOW_MAX: usize = 150;

struct Fm {
    st: State,
    /// ô tìm (tên họ / tên file)
    q: String,
    /// hiện cả danh sách (mặc định 150 họ đầu)
    all: bool,
    /// họ đang mở rộng (xem đủ kiểu + file)
    open: Option<String>,
    /// "đã chép đường dẫn" — tự tắt sau 2,5 s (cửa sổ đang chọn tự vẽ lại)
    msg: (String, Option<Instant>),
    /// câu báo là lỗi
    bad: bool,
    /// file font đang hỏi gỡ
    ask: Option<String>,
    focus: FocusHandle,
}
impl Global for Fm {}

pub fn init(cx: &mut App) {
    let focus = cx.focus_handle();
    cx.set_global(Fm { st: fontmay::state(), q: String::new(), all: false, open: None, msg: (String::new(), None), bad: false, ask: None, focus });
}

/// Sự kiện lõi: quét font bắt đầu / xong → đọc lại kết quả.
pub fn on_event(cx: &mut App) {
    let st = fontmay::state();
    if cx.try_global::<Fm>().is_some() {
        cx.global_mut::<Fm>().st = st;
    }
    crate::chinh::redraw(cx);
}

fn redraw(cx: &mut App) {
    crate::chinh::redraw(cx);
}

fn flash(cx: &mut App, m: String) {
    note(cx, Ok(m))
}

fn note(cx: &mut App, r: Result<String, String>) {
    if cx.try_global::<Fm>().is_some() {
        let g = cx.global_mut::<Fm>();
        g.bad = r.is_err();
        g.msg = (r.unwrap_or_else(|e| e), Some(Instant::now()));
        redraw(cx);
    }
}

/// Câu báo đang hiện + có phải lỗi không (chinh.rs vẽ nổi trên cửa sổ).
pub fn toast(cx: &App) -> Option<(String, bool)> {
    let g = cx.try_global::<Fm>()?;
    let live = Duration::from_millis(if g.bad { 7000 } else { 3000 });
    g.msg.1.filter(|t| t.elapsed() < live).map(|_| (g.msg.0.clone(), g.bad))
}

/// Hộp hỏi trước khi gỡ một font.
pub fn dialog(window: &Window, cx: &mut App) -> Option<Div> {
    use synk_ui::widgets::dialog::{self, Dialog};
    let path = cx.try_global::<Fm>()?.ask.clone()?;
    let name = path.rsplit('\\').next().unwrap_or(&path).to_string();
    let w = (f32::from(window.viewport_size().width) - 32.).min(400.);
    let d = Dialog::new("Gỡ font này?")
        .list([name])
        .body("File font vào Thùng rác, lấy lại được. App đang dùng font này sẽ báo thiếu font ở lần mở sau.")
        .ok("Gỡ font")
        .danger(true)
        .width(w)
        .on_pick(move |id, _, cx| {
            cx.global_mut::<Fm>().ask = None;
            if id == "ok" {
                let rm = path.clone();
                let task = cx.background_spawn(async move { fontmay::uninstall_font(std::path::Path::new(&rm)) });
                cx.spawn(async move |cx| {
                    let r = task.await;
                    cx.update(|cx| note(cx, r));
                })
                .detach();
            }
            redraw(cx);
        });
    Some(div().absolute().inset_0().child(dialog::backdrop().child(d)))
}

/// Dev (`--chup-chinh`): đặt sẵn câu tìm + họ đang mở để chụp màn kiểm tra bố cục.
pub fn dev_open(cx: &mut App, q: &str, fam: Option<&str>) {
    if cx.try_global::<Fm>().is_some() {
        let g = cx.global_mut::<Fm>();
        g.q = q.to_string();
        g.open = fam.map(String::from);
    }
}

fn fsz(b: u64) -> String {
    let b = b as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9).replace('.', ",")
    } else if b >= 1e6 {
        format!("{:.1} MB", b / 1e6).replace('.', ",")
    } else {
        format!("{} KB", (b / 1e3).round().max(1.))
    }
}

/// nút icon 24×24 trong danh sách
fn ibtn(cx: &App, id: impl Into<ElementId>, ic: &'static str) -> Stateful<Div> {
    let p = &theme(cx).css;
    let what = match ic {
        "cp-folder" => "Mở thư mục chứa file",
        "cp-copy" => "Chép đường dẫn",
        _ => "Gỡ font",
    };
    div()
        .id(id)
        .size(px(24.))
        .flex_none()
        .rounded(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|d| d.bg(p.s1))
        .tooltip(synk_ui::widgets::tip(what))
        .child(icon(ic, 14., p.t2))
}

fn chip(text: impl Into<SharedString>, tone: Rgba) -> Div {
    div().flex_none().px(px(6.)).py(px(1.)).rounded(px(999.)).bg(alpha(tone, 0.14)).text_size(px(9.5)).text_color(tone).child(text.into())
}

pub fn pane(window: &Window, cx: &App) -> Div {
    let th = theme(cx);
    let p = &th.css;
    let Some(g) = cx.try_global::<Fm>() else {
        return div().child("Quản lý font");
    };
    fontmay::scan_if_needed(); // mở lần đầu → quét (luồng riêng; xong mới có danh sách)
    let st = &g.st;
    let q = g.q.trim().to_lowercase();
    let q_on = !g.q.trim().is_empty();
    let scanning = st.status == "scanning";

    // ---------------- thanh trên "Quản lý font" + Quét lại + ✕
    let top = div()
        .flex()
        .items_center()
        .justify_between()
        .pl(px(14.))
        .pr(px(6.))
        .py(px(6.))
        .rounded(px(999.))
        .bg(p.s2)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(lin("font", 15., p.t2))
                .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Quản lý font"))
                .child(div().text_size(px(10.)).text_color(p.t3).child("font đã cài trong Windows")),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .id("fm-install")
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(10.))
                        .h(px(24.))
                        .rounded(px(999.))
                        .bg(p.ok)
                        .cursor_pointer()
                        .hover(|d| d.opacity(0.9))
                        .child(icon("cp-upload", 12., rgb(0x111111)))
                        .child(div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0x111111)).child("Cài font…"))
                        .on_click(|_, _, cx| {
                            let start = fontmay::sys_dir();
                            let task = cx.background_spawn(async move { fontmay::pick_and_install_fonts(synk_core::sink::owner(), start) });
                            cx.spawn(async move |cx| {
                                let r = task.await;
                                cx.update(|cx| {
                                    note(cx, r.map_err(|e| format!("Cài font lỗi: {e}")));
                                });
                            })
                            .detach();
                        }),
                )
                .child(
                    div()
                        .id("fm-rescan")
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(10.))
                        .h(px(24.))
                        .rounded(px(999.))
                        .bg(p.s3)
                        .cursor_pointer()
                        .when(scanning, |d| d.opacity(0.5))
                        .hover(|d| d.border_1().border_color(p.line2))
                        .child(icon("refresh", 12., p.t2))
                        .child(div().text_size(px(10.5)).text_color(p.t1).child(if scanning { "Đang quét…" } else { "Quét lại" }))
                        .on_click(move |_, _, cx| {
                            fontmay::rescan();
                            redraw(cx);
                        }),
                )
                .child(
                    div()
                        .id("fm-x")
                        .cursor_pointer()
                        .size(px(28.))
                        .rounded(px(14.))
                        .bg(p.s3)
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(|d| d.bg(rgb(0xe5484d)))
                        .child(icon("close-sm", 13., p.t2))
                        .on_click(|_, _, cx| crate::chinh::go_tab(cx, "home")),
                ),
        );

    // ---------------- số liệu + nguồn
    let n_sys = st.fams.iter().filter(|f| f.sys).count();
    let n_user = st.fams.iter().filter(|f| f.user).count();
    let stat = |v: String, k: &'static str| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(1.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(10.))
            .bg(p.s1)
            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(v))
            .child(div().text_size(px(9.5)).text_color(p.t3).child(k))
    };
    let stats = div()
        .flex()
        .gap(px(6.))
        .child(stat(st.fams.len().to_string(), "họ font"))
        .child(stat(st.faces.to_string(), "mặt chữ"))
        .child(stat(st.files.to_string(), "file"))
        .child(stat(fsz(st.bytes), "dung lượng"));

    let nguon = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(chip(format!("máy · {n_sys} họ"), p.t2))
        .child(chip(format!("chỉ tôi · {n_user} họ"), rgb(0x64d5f0)))
        .child(div().flex_1())
        .child(
            div()
                .id("fm-odir")
                .flex()
                .items_center()
                .gap(px(5.))
                .cursor_pointer()
                .hover(|d| d.underline())
                .child(icon("cp-folder", 12., p.t3))
                .child(div().text_size(px(10.)).text_color(p.t3).child("Mở thư mục Fonts"))
                .on_click(move |_, _, _| fontmay::open_dir(&fontmay::sys_dir())),
        );

    // ---------------- ô tìm
    let focus = g.focus.clone();
    let focused = focus.is_focused(window);
    let search = div()
        .id("fm-q")
        .flex()
        .items_center()
        .gap(px(7.))
        .h(px(26.))
        .px(px(10.))
        .rounded(px(999.))
        .bg(p.s1)
        .border_1()
        .border_color(if focused { alpha(p.ok, 0.5) } else { p.line })
        .cursor_text()
        .track_focus(&focus)
        .child(icon("cb-search", 13., p.t3))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .flex()
                .items_center()
                .gap(px(1.))
                .text_size(px(11.))
                .text_color(if q_on { p.t1 } else { p.t3 })
                .child(if q_on { g.q.clone() } else { "Tìm font theo tên họ hoặc tên file…".to_string() })
                .when(focused, |d| d.child(div().w(px(1.)).h(px(13.)).bg(p.ok))),
        )
        .when(q_on, |d| {
            d.child(
                div()
                    .id("fm-qclear")
                    .size(px(16.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|d| d.bg(p.s3))
                    .child(icon("close-sm", 9., p.t2))
                    .on_click(|_, _, cx| {
                        cx.global_mut::<Fm>().q.clear();
                        redraw(cx);
                    }),
            )
        })
        .on_click(move |_, window, cx| {
            window.focus(&focus, cx);
            redraw(cx);
        })
        .on_key_down(move |e, _, cx| {
            let k = &e.keystroke;
            {
                let g = cx.global_mut::<Fm>();
                match k.key.as_str() {
                    "escape" => g.q.clear(),
                    "backspace" => {
                        g.q.pop();
                    }
                    _ => {
                        if !k.modifiers.control && !k.modifiers.platform && !k.modifiers.alt {
                            if let Some(c) = &k.key_char {
                                if !c.is_empty() && !c.chars().any(char::is_control) {
                                    for cc in c.chars() {
                                        if !synk_core::telex::push(&mut g.q, cc) {
                                            g.q.push(cc);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            redraw(cx);
        });

    // ---------------- danh sách (lọc theo tên họ / tên file; lõi đã xếp theo tên)
    let hits: Vec<usize> = st
        .fams
        .iter()
        .enumerate()
        .filter(|(_, f)| q.is_empty() || f.name.to_lowercase().contains(&q) || f.files.iter().any(|x| x.name.to_lowercase().contains(&q)))
        .map(|(i, _)| i)
        .collect();
    let shown = if g.all { hits.len() } else { hits.len().min(SHOW_MAX) };

    let mut list = div().flex().flex_col().gap(px(6.));
    if st.status == "error" {
        list = list.child(div().p(px(12.)).text_size(px(11.)).text_color(p.bad).child(st.err.clone()));
    } else if st.status == "idle" || (scanning && st.fams.is_empty()) {
        list = list.child(div().p(px(16.)).text_size(px(11.)).text_color(p.t3).child("Đang quét font đã cài trong Windows…"));
    } else if hits.is_empty() {
        list = list.child(div().p(px(16.)).text_size(px(11.)).text_color(p.t3).child(format!("Không có họ font nào khớp “{}”", g.q.trim())));
    } else {
        for &i in hits.iter().take(shown) {
            let f = &st.fams[i];
            let name = f.name.clone();
            let opened = g.open.as_deref() == Some(name.as_str());
            let mut files_txt = f.files.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(" · ");
            if files_txt.chars().count() > 46 {
                files_txt = format!("{}…", files_txt.chars().take(45).collect::<String>());
            }
            let sub = format!("{} kiểu · {} file · {}", f.styles.len(), f.files.len(), files_txt);
            let first = f.files.first().map(|x| x.path.clone()).unwrap_or_default();
            let first_name = f.files.first().map(|x| x.name.clone()).unwrap_or_default();
            let (src, tone) = match (f.sys, f.user) {
                (true, true) => ("máy + tôi", p.t2),
                (true, false) => ("máy", p.t2),
                _ => ("chỉ tôi", rgb(0x64d5f0)),
            };
            let mut row = div()
                .id(("fm-row", i))
                .flex()
                .flex_col()
                .gap(px(4.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(8.))
                .bg(if opened { p.s2 } else { p.s1 })
                .cursor_pointer()
                .hover(|d| d.bg(p.s2))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .w(px(36.))
                                .flex_none()
                                .flex()
                                .justify_center()
                                .font_family(SharedString::from(name.clone()))
                                .text_size(px(20.))
                                .line_height(px(20.))
                                .text_color(p.t1)
                                .child("Aa"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .child(div().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(name.clone()))
                                .child(div().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(10.)).text_color(p.t3).child(sub)),
                        )
                        .child(chip(src, tone))
                        .child(div().flex_none().w(px(52.)).text_size(px(10.)).text_color(p.t3).child(fsz(f.files.iter().map(|x| x.bytes).sum())))
                        .when(!first.is_empty(), |d| {
                            let (o, c) = (first.clone(), first.clone());
                            d.child(ibtn(cx, ("fm-fo", i), "cp-folder").on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                fontmay::reveal(&o);
                            }))
                            .child(ibtn(cx, ("fm-cp", i), "cp-copy").on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                let _ = synk_core::capture::set_text(&c);
                                flash(cx, format!("Đã chép {first_name}"));
                            }))
                        })
                        .child(icon("cb-caret", 12., p.t3)),
                );
            if opened {
                let mut det = div().flex().flex_col().gap(px(4.)).pl(px(46.)).child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(4.))
                        .children(f.styles.iter().map(|s| chip(s.clone(), p.t2))),
                );
                for (j, ff) in f.files.iter().enumerate() {
                    let (o, c) = (ff.path.clone(), ff.path.clone());
                    let mut rowd = div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(div().flex_1().min_w(px(0.)).overflow_hidden().whitespace_nowrap().text_ellipsis().font_family(FONT_MONO).text_size(px(9.5)).text_color(p.t2).child(ff.path.clone()))
                        .child(chip(if ff.sys { "máy" } else { "chỉ tôi" }, if ff.sys { p.t3 } else { rgb(0x64d5f0) }))
                        .child(div().flex_none().w(px(48.)).text_size(px(9.5)).text_color(p.t3).child(fsz(ff.bytes)))
                        .child(ibtn(cx, ElementId::named_usize(format!("fm-fo2-{i}"), j), "cp-folder").on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            fontmay::reveal(&o);
                        }))
                        .child(ibtn(cx, ElementId::named_usize(format!("fm-cp2-{i}"), j), "cp-copy").on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            let _ = synk_core::capture::set_text(&c);
                            flash(cx, "Đã chép đường dẫn".into());
                        }));
                    if !ff.sys {
                        let rm = ff.path.clone();
                        rowd = rowd.child(ibtn(cx, ElementId::named_usize(format!("fm-rm2-{i}"), j), "cb-trash").on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            cx.global_mut::<Fm>().ask = Some(rm.clone());
                            redraw(cx);
                        }));
                    }
                    det = det.child(rowd);
                }
                row = row.child(det);
            }
            let key = name.clone();
            list = list.child(row.on_click(move |_, _, cx| {
                let g = cx.global_mut::<Fm>();
                g.open = if g.open.as_deref() == Some(key.as_str()) { None } else { Some(key.clone()) };
                redraw(cx);
            }));
        }
    }

    let mut list_card = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(10.))
        .rounded(px(18.))
        .bg(p.s2)
        .border_1()
        .border_color(p.line)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(search)
                .child(
                    div()
                        .flex_none()
                        .text_size(px(10.))
                        .text_color(p.t3)
                        .child(if q_on { format!("{} / {} họ", hits.len(), st.fams.len()) } else { format!("{} họ", st.fams.len()) }),
                ),
        )
        .child(list);
    if hits.len() > shown {
        list_card = list_card.child(
            div()
                .id("fm-more")
                .cursor_pointer()
                .self_start()
                .text_size(px(10.))
                .text_color(p.t2)
                .hover(|d| d.underline())
                .child(format!("Hiện tất cả {} họ", hits.len()))
                .on_click(move |_, _, cx| {
                    cx.global_mut::<Fm>().all = true;
                    redraw(cx);
                }),
        );
    }
    if g.all && hits.len() > SHOW_MAX {
        list_card = list_card.child(
            div()
                .id("fm-less")
                .cursor_pointer()
                .self_start()
                .text_size(px(10.))
                .text_color(p.t2)
                .hover(|d| d.underline())
                .child("Thu gọn")
                .on_click(move |_, _, cx| {
                    cx.global_mut::<Fm>().all = false;
                    redraw(cx);
                }),
        );
    }

    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(top)
        .child(stats)
        .child(nguon)
        .child(list_card)
        .child(
            div()
                .p(px(10.))
                .rounded(px(8.))
                .bg(p.s1)
                .text_size(px(10.))
                .text_color(p.t3)
                .child("Danh sách đọc từ sổ đăng ký Windows — font của máy (C:\\Windows\\Fonts) và font cài riêng cho bạn (%LOCALAPPDATA%\\Microsoft\\Windows\\Fonts). Font trên ổ USB nạp tạm không nằm ở đây: xem Cài đặt › Font theo ổ."),
        )
}
