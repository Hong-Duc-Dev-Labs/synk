//! Các trang Cài đặt lấy theo Mạc Họa Kỳ Studio: Hệ sinh thái, Khám phá, Phím tắt, nhóm làm app, Ủng hộ
//! (mock-ui About.svelte, EcoList.svelte, family.ts).

use super::*;
use serde_json::Value;
use synk_ui::devimg::eco_img;

const FB: &str = "https://www.facebook.com/groups/sangchoichutoilammau";
const YT: &str = "https://www.youtube.com/@scctlm";
const PLAYLIST: &str = "https://www.youtube.com/playlist?list=PLbVYhTfm4LRryXdgIl3Hzzyuk0nvcPTWe";
const BUGS: &str = "https://github.com/Hong-Duc-Dev-Labs/synk/issues";
const GREEN: u32 = 0x32c879;

struct App1 {
    name: &'static str,
    what: &'static str,
    img: &'static str,
    tag: &'static str,
    by: &'static str,
    /// kho GitHub; rỗng = chưa phát hành
    repo: &'static str,
}
const ECO: [App1; 7] = [
    App1 { name: "S.ynk", what: "Tháo ổ an toàn, theo dõi máy", img: "eco-synk", tag: "", by: "Mạc Họa Kỳ, Hồng Đức", repo: "Hong-Duc-Dev-Labs/synk" },
    App1 { name: "Mạc Họa Kỳ Studio", what: "Logo, chữ thành 3D và hiệu ứng", img: "eco-mhk", tag: "", by: "Mạc Họa Kỳ", repo: "" },
    App1 { name: "SCCTLM Vector", what: "Plugin Illustrator: lưới, artboard, xuất file", img: "eco-scctlm", tag: "Ai", by: "SCCTLM", repo: "SCCTLM-Labs/SCCTLM_Vector" },
    App1 { name: "SCCTLM Foto", what: "Plugin Photoshop: hậu kỳ ảnh nhanh", img: "eco-scctlm", tag: "Ps", by: "SCCTLM", repo: "SCCTLM-Labs/SCCTLM_Foto" },
    App1 { name: "SCCTLM Font", what: "Plugin Illustrator: làm font tiếng Việt", img: "scctlm-font", tag: "Ai", by: "SCCTLM", repo: "SCCTLM-Labs/SCCTLM_Font" },
    App1 { name: "MagicDown", what: "Tải file và video tốc độ cao", img: "magic-down", tag: "", by: "Hồng Đức", repo: "Hong-Duc-Dev-Labs/magic-down" },
    App1 { name: "Sonder", what: "Nghe nhạc lossless trên máy", img: "sonder", tag: "", by: "Hồng Đức", repo: "Hong-Duc-Dev-Labs/sonder" },
];

struct Mate {
    name: &'static str,
    role: &'static str,
    img: &'static str,
    url: &'static str,
    qr: &'static str,
    owner: &'static str,
    bank: &'static str,
    no: &'static str,
}
const TEAM: [Mate; 2] = [
    Mate { name: "Mạc Họa Kỳ", role: "Ý tưởng, thiết kế UI/UX, thử nghiệm", img: "team-mhk", url: "https://www.facebook.com/machoaky.design/", qr: "ung-ho-tpbank", owner: "TRAN THI THUONG", bank: "TPBank", no: "9897.6386.789" },
    Mate { name: "Hồng Đức Dev", role: "Lập trình, phát hành và bảo trì", img: "team-duc", url: "https://github.com/hongducdev", qr: "ung-ho-techcombank", owner: "NGUYEN HONG DUC", bank: "Techcombank", no: "3886.0510.2002" },
];

struct Video {
    id: String,
    no: String,
    title: String,
    topics: Vec<String>,
}
const TOPICS: [(&str, &str); 5] = [("", "Tất cả"), ("ty", "Typography"), ("ps", "Photoshop"), ("ai", "Illustrator"), ("pl", "Plugin")];

fn videos() -> &'static [Video] {
    static V: std::sync::LazyLock<Vec<Video>> = std::sync::LazyLock::new(|| {
        let v: Vec<Value> = serde_json::from_str(include_str!("video.json")).unwrap_or_default();
        let s = |x: &Value, k: &str| x[k].as_str().unwrap_or_default().to_string();
        v.iter()
            .map(|x| Video {
                id: s(x, "id"),
                no: s(x, "n"),
                title: s(x, "t"),
                topics: x["g"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default(),
            })
            .collect()
    });
    &V
}

/// Bỏ dấu và viết thường để tìm: "chu" thấy "chữ".
fn plain(s: &str) -> String {
    synk_core::spotlight::matcher::fold(s).into_iter().collect()
}

fn found<'a>(q: &str, topic: &str) -> Vec<&'a Video> {
    let q = plain(q.replace('#', " ").trim());
    videos().iter().filter(|v| (topic.is_empty() || v.topics.iter().any(|t| t == topic)) && plain(&format!("{} {}", v.no, v.title)).contains(&q)).collect()
}

fn txt(s: impl Into<SharedString>, size: f32, c: Rgba) -> Div {
    div().text_size(px(size)).text_color(c).child(s.into())
}
fn strong(s: impl Into<SharedString>, size: f32, c: Rgba) -> Div {
    txt(s, size, c).font_weight(FontWeight::SEMIBOLD)
}

/// Nút viên tròn cao 28 của các trang này.
fn pill(cx: &App, id: impl Into<ElementId>, s: impl Into<SharedString>, f: impl Fn(&mut App) + 'static) -> Stateful<Div> {
    let p = &theme(cx).css;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(28.))
        .px(px(14.))
        .rounded(px(14.))
        .bg(p.s3)
        .cursor_pointer()
        .hover(|s| s.bg(rgb(GREEN)).text_color(rgb(0x06140c)))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.t1)
        .child(s.into())
        .on_click(move |_, _, cx| f(cx))
}

fn pic(name: &str, size: f32, round: f32) -> Div {
    div().size(px(size)).flex_none().when_some(eco_img(name), |d, i| d.child(img(i).size(px(size)).rounded(px(round)).object_fit(ObjectFit::Cover)))
}

/// ảnh + tên + dòng phụ, phần bên phải tuỳ trang
fn who(cx: &App, image: &str, round: f32, name: &str, sub: String) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .py(px(6.))
        .child(pic(image, 40., round))
        .child(div().flex_1().min_w_0().child(strong(name.to_string(), 13., p.t1)).child(txt(sub, 11., p.t3)))
}

/// Danh sách app, dùng cho trang Hệ sinh thái và menu trên thanh đầu.
pub fn eco_list(cx: &App) -> Vec<AnyElement> {
    let p = &theme(cx).css;
    ECO.iter()
        .enumerate()
        .map(|(i, a)| {
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .py(px(9.))
                .px(px(6.))
                .child(div().relative().size(px(44.)).flex_none().child(pic(a.img, 44., 12.)).when(!a.tag.is_empty(), |d| {
                    d.child(div().absolute().right(px(-4.)).bottom(px(-4.)).px(px(5.)).py(px(1.)).rounded(px(6.)).bg(p.s3).border_2().border_color(p.s2).child(strong(a.tag, 9., p.t1)))
                }))
                .child(div().flex_1().min_w_0().child(strong(a.name, 13., p.t1)).child(txt(a.what, 11., p.t2)).child(txt(a.by, 10., p.t3)))
                .map(|d| {
                    if i == 0 {
                        d.child(txt("Đang dùng", 11., p.t3))
                    } else if a.repo.is_empty() {
                        d.child(txt("Sắp có", 11., p.t3))
                    } else {
                        d.child(pill(cx, ("eco", i), "Tải về", move |cx| cx.open_url(&format!("https://github.com/{}/releases/latest", a.repo))))
                    }
                })
                .into_any_element()
        })
        .collect()
}

pub fn eco(cx: &App) -> Vec<AnyElement> {
    vec![card(cx, "Hệ sinh thái SCCTLM", eco_list(cx)).into_any_element()]
}

pub fn explore(cx: &mut App, window: &mut Window) -> Vec<AnyElement> {
    let p = &theme(cx).css;
    let news = card(cx, "Mới từ cộng đồng", vec![who(cx, "eco-scctlm", 12., "Group SCCTLM", "Tin cộng đồng".into()).child(pill(cx, "ex-fb", "Xem trên Facebook", |cx| cx.open_url(FB))).into_any_element()]);
    let focus = match &cd(cx).ex_focus {
        Some(f) => f.clone(),
        None => {
            let f = cx.focus_handle();
            cd_mut(cx).ex_focus = Some(f.clone());
            f
        }
    };
    let (q, topic) = (cd(cx).ex_q.clone(), cd(cx).ex_topic);
    let on = focus.is_focused(window);
    let f2 = focus.clone();
    let search = div()
        .id("ex-q")
        .track_focus(&focus)
        .flex_1()
        .min_w_0()
        .h(px(30.))
        .flex()
        .items_center()
        .px(px(14.))
        .rounded(px(15.))
        .bg(p.s1)
        .border_1()
        .border_color(if on { p.ok } else { p.line2 })
        .cursor(CursorStyle::IBeam)
        .child(txt(if q.is_empty() && !on { "Tìm bài hướng dẫn".to_string() } else { q.clone() }, 11., if q.is_empty() { p.t3 } else { p.t1 }))
        .when(on, |d| d.child(div().w(px(1.)).h(px(13.)).bg(p.ok)))
        .on_click(move |_, w, cx| {
            w.focus(&f2, cx);
            crate::chinh::redraw(cx);
        })
        .on_key_down(|e, _, cx| {
            let k = &e.keystroke;
            let c = &mut cd_mut(cx).ex_q;
            match k.key.as_str() {
                "escape" if !c.is_empty() => {
                    c.clear();
                    cx.stop_propagation();
                }
                "backspace" => {
                    c.pop();
                }
                _ if !k.modifiers.control && !k.modifiers.platform && !k.modifiers.alt => {
                    if let Some(s) = k.key_char.as_ref().filter(|s| !s.chars().any(char::is_control)) {
                        c.push_str(s);
                    }
                }
                _ => {}
            }
            crate::chinh::redraw(cx);
        });
    let list = found(&q, TOPICS[topic.min(4)].0);
    let mut grid = div().flex().flex_col().gap(px(12.)).py(px(4.));
    for (r, row) in list.chunks(3).enumerate() {
        let mut line = div().flex().gap(px(12.));
        for (i, v) in row.iter().enumerate() {
            let id = v.id.clone();
            line = line.child(
                div()
                    .id(("vid", r * 3 + i))
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .child(
                        div()
                            .h(px(64.))
                            .rounded(px(12.))
                            .bg(p.s3)
                            .hover(|s| s.bg(p.line2))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(8.))
                            .child(icon("cp-play", 16., rgb(GREEN)))
                            .child(strong(if v.no.is_empty() { "Plugin".to_string() } else { v.no.clone() }, 15., p.t1)),
                    )
                    .child(strong(v.title.clone(), 11., p.t1).mt(px(6.)))
                    .on_click(move |_, _, cx| cx.open_url(&format!("https://youtu.be/{id}"))),
            );
        }
        for _ in row.len()..3 {
            line = line.child(div().flex_1());
        }
        grid = grid.child(line);
    }
    if list.is_empty() {
        let s = if q.is_empty() { "Chưa có bài nào ở chủ đề này.".to_string() } else { format!("Không thấy bài nào khớp “{q}”.") };
        grid = grid.child(txt(s, 11., p.t3).py(px(14.)));
    }
    let learn = card(
        cx,
        "Học cùng SCCTLM",
        vec![
            who(cx, "eco-scctlm", 12., "SCCTLM", format!("@scctlm · {} bài miễn phí", videos().len()))
                .child(pill(cx, "ex-ch", "Xem kênh", |cx| cx.open_url(YT)))
                .child(pill(cx, "ex-pl", "Mở playlist", |cx| cx.open_url(PLAYLIST)))
                .into_any_element(),
            div()
                .py(px(10.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(div().flex().items_center().gap(px(10.)).child(search).child(Seg::new("ex-topic", TOPICS.map(|t| t.1), topic).on_pick(|i, _, cx| {
                    cd_mut(cx).ex_topic = i;
                    crate::chinh::redraw(cx);
                })))
                .child(grid)
                .into_any_element(),
        ],
    );
    vec![news.into_any_element(), learn.into_any_element()]
}

pub fn keys(cx: &App) -> Vec<AnyElement> {
    let hk = |s: &str| crate::sys::hotkey_setting(s);
    let on = synk_core::settings::setting("hotkey").map(|v| v != "0").unwrap_or(true);
    let mut all: Vec<(&str, String)> = vec![("Mở Trang chủ", hk("home")), ("Tìm nhanh (Spotlight)", hk("spot"))];
    if on {
        all.extend([("Chụp màn hình", "PrtSc".into()), ("Chụp màn hình (cách 2)", hk("cap")), ("Chụp cả màn", hk("full")), ("Quay màn hình", hk("rec")), ("Hút màu", hk("hut"))]);
    }
    all.retain(|k| !k.1.trim().is_empty());
    let shot = [
        ("Chọn chữ", "V"),
        ("Mũi tên", "A"),
        ("Khung", "R"),
        ("Elip", "E"),
        ("Bút", "P"),
        ("Bút dạ quang", "H"),
        ("Thêm chữ", "T"),
        ("Đánh số", "N"),
        ("Làm mờ", "B"),
        ("Chụp cả màn", "F"),
        ("Chọn hết chữ", "Ctrl+A"),
        ("Chép chữ đang chọn", "Ctrl+C"),
        ("Hoàn tác", "Ctrl+Z"),
        ("Làm lại", "Ctrl+Y"),
        ("Lưu ra ổ đĩa", "Ctrl+S"),
        ("Copy ảnh", "Enter"),
        ("Thoát", "Esc"),
    ]
    .map(|(n, k)| (n, k.to_string()));
    vec![
        card(cx, "Dùng ở mọi nơi", key_rows(cx, &all)).into_any_element(),
        card(cx, "Khi đang chụp", key_rows(cx, &shot)).into_any_element(),
        card(cx, "Đổi phím", vec![row(cx, "Đổi tổ hợp phím", "Chọn phím khác cho chụp, quay, hút màu, Spotlight ở tab Chụp.", Btn::new("ks-cap", "Mở tab Chụp").on_click(|_, _, cx| crate::chinh::go_tab(cx, "cap")))]).into_any_element(),
    ]
}

fn key_rows(cx: &App, list: &[(&str, String)]) -> Vec<AnyElement> {
    let p = &theme(cx).css;
    let cell = |n: &str, k: &str| {
        div().flex_1().min_w_0().h(px(34.)).flex().items_center().justify_between().child(txt(n.to_string(), 11., p.t2)).child(div().flex().gap(px(4.)).children(k.split('+').map(|x| {
            div().px(px(7.)).py(px(2.)).rounded(px(6.)).bg(p.s3).border_1().border_color(p.line2).font_family(FONT_MONO).child(txt(x.trim().to_string(), 10., p.t1))
        })))
    };
    list.chunks(2)
        .map(|c| {
            let mut d = div().flex().gap(px(24.)).child(cell(c[0].0, &c[0].1));
            d = match c.get(1) {
                Some(b) => d.child(cell(b.0, &b.1)),
                None => d.child(div().flex_1()),
            };
            d.into_any_element()
        })
        .collect()
}

pub fn give(cx: &App) -> Vec<AnyElement> {
    let p = &theme(cx).css;
    let copied = cd(cx).copied;
    let mut line = div().flex().items_start().gap(px(10.));
    for (i, g) in TEAM.iter().enumerate() {
        let kv = |k: &str, v: &str| div().flex().justify_between().py(px(3.)).child(txt(k.to_string(), 11., p.t3)).child(strong(v.to_string(), 11., p.t1));
        line = line.child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .px(px(16.))
                .py(px(14.))
                .rounded(px(18.))
                .bg(p.s2)
                .border_1()
                .border_color(p.line)
                .child(who(cx, g.img, 20., &format!("Ủng hộ {}", g.name), g.role.into()))
                .child(div().flex().justify_center().py(px(8.)).when_some(eco_img(g.qr), |d, im| d.child(img(im).size(px(230.)).rounded(px(12.)).object_fit(ObjectFit::Contain))))
                .child(kv("Chủ tài khoản", g.owner))
                .child(kv("Ngân hàng", g.bank))
                .child(kv("Số tài khoản", g.no))
                .child(
                    div()
                        .id(("give", i))
                        .mt(px(8.))
                        .h(px(32.))
                        .rounded(px(16.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgb(GREEN))
                        .hover(|s| s.bg(rgb(0x44d98a)))
                        .cursor_pointer()
                        .child(strong(if copied == Some(i) { "Đã chép" } else { "Chép số tài khoản" }, 11., rgb(0x06140c)))
                        .on_click(move |_, _, cx| copy_no(cx, i)),
                ),
        );
    }
    vec![line.into_any_element()]
}

fn copy_no(cx: &mut App, i: usize) {
    let no: String = TEAM[i].no.chars().filter(char::is_ascii_digit).collect();
    cx.write_to_clipboard(ClipboardItem::new_string(no));
    cd_mut(cx).copied = Some(i);
    crate::chinh::redraw(cx);
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_secs(2)).await;
        cx.update(|cx| {
            if cd(cx).copied == Some(i) {
                cd_mut(cx).copied = None;
                crate::chinh::redraw(cx);
            }
        });
    })
    .detach();
}

/// Phần cuối trang Thông tin.
pub fn team(cx: &App) -> Vec<AnyElement> {
    let p = &theme(cx).css;
    let mates = TEAM
        .iter()
        .enumerate()
        .map(|(i, t)| {
            who(cx, t.img, 20., t.name, t.role.into())
                .id(("mate", i))
                .px(px(8.))
                .rounded(px(12.))
                .cursor_pointer()
                .hover(|s| s.bg(p.s3))
                .child(txt("↗", 11., p.t3))
                .on_click(move |_, _, cx| cx.open_url(t.url))
                .into_any_element()
        })
        .collect();
    let link = |i: usize, n: &str, mark: &'static str, f: fn(&mut App)| {
        div()
            .id(("lnk", i))
            .h(px(36.))
            .px(px(8.))
            .flex()
            .items_center()
            .justify_between()
            .rounded(px(12.))
            .cursor_pointer()
            .hover(|s| s.bg(p.s3))
            .child(txt(n.to_string(), 11., p.t1))
            .child(txt(mark, 11., p.t3))
            .on_click(move |_, _, cx| f(cx))
            .into_any_element()
    };
    let text = |s: &str| txt(s.to_string(), 11., p.t2).line_height(px(18.)).pb(px(4.)).into_any_element();
    vec![
        card(cx, "Đội ngũ phát triển", mates).into_any_element(),
        card(
            cx,
            "Liên hệ",
            vec![
                link(0, "Group Facebook SCCTLM", "↗", |cx| cx.open_url(FB)),
                link(1, "YouTube @scctlm", "↗", |cx| cx.open_url(YT)),
                link(2, "Báo lỗi trên GitHub", "↗", |cx| cx.open_url(BUGS)),
                link(3, "Ủng hộ nhóm làm app", "›", |cx| open(cx, Tab::Give)),
            ],
        )
        .into_any_element(),
        card(cx, "Về SCCTLM", vec![text("SCCTLM là viết tắt của Sáng chơi chữ, Tối làm màu: cộng đồng chia sẻ typography, Photoshop và Illustrator cho người Việt. Các công cụ ở đây làm ra từ chính việc thiết kế hằng ngày.")]).into_any_element(),
        card(cx, "Riêng tư và bản quyền", vec![text("S.ynk chạy trên máy bạn. Ảnh chụp chỉ được gửi lên Google khi bạn bấm Copy chữ, Dịch hoặc Tìm ảnh. Kiểm tra bản mới chỉ hỏi GitHub, không gửi thông tin máy.")]).into_any_element(),
    ]
}

#[cfg(test)]
mod tests {
    use super::{found, plain, videos, ECO, TEAM};
    use synk_ui::devimg::eco_img;

    #[test]
    fn search_ignores_accents() {
        assert_eq!(plain("Hiệu ứng CHỮ Đồng"), "hieu ung chu dong");
        assert_eq!(found("#30", "").len(), 1);
        assert!(!found("chu", "ty").is_empty());
        assert!(found("khong co bai nay", "").is_empty());
        assert_eq!(found("", "").len(), videos().len());
    }

    #[test]
    fn every_picture_is_embedded() {
        assert!(videos().len() > 30);
        for n in ECO.iter().map(|a| a.img).chain(TEAM.iter().flat_map(|t| [t.img, t.qr])) {
            assert!(eco_img(n).is_some(), "thiếu ảnh {n}");
        }
    }
}
