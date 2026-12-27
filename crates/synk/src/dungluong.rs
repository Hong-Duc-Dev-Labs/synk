//! Tab Dung lượng: màn chọn ổ → quét → Bản đồ / Danh sách / File lớn / Báo cáo, tìm và lọc (DiskMap.svelte, DiskReport.svelte).
//! Xoá = chỉ đưa vào Thùng rác, luôn hỏi trước (dungluong/xoa.rs). Lõi ở synk-core dungluong.rs; bố cục và bảng màu theo Gridisk (MIT, © 2026 Dring).

use crate::model::model;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::{Duration, Instant};
use synk_core::dungluong::{self as core, Ctl, Found, Group, Query, Rect, ScanErr, Share, Tile, Tree, CATS, ROOT};
use synk_ui::icons::icon;
use synk_ui::lcd::fill_circles;
use synk_ui::theme::{alpha, theme, Palette};
use synk_ui::widgets::menu::menu_box;
use synk_ui::widgets::{ink_on, mono_text, tip, ui_text};

mod baocao;
mod khung;
mod pix;
mod xoa;
pub use xoa::dialog;
use pix::pix;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Stage {
    #[default]
    Home,
    Scan,
    Result,
}
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum View {
    #[default]
    Map,
    List,
    Big,
    Report,
}
type MapKey = (u32, u32, u32, u32, u32, u8);

struct Dl {
    stage: Stage,
    view: View,
    tree: Option<Arc<Tree>>,
    ctl: Option<Arc<Ctl>>,
    /// tăng mỗi lượt quét: kết quả của lượt cũ về muộn thì bỏ
    gen: u32,
    root: PathBuf,
    err: String,
    took: f32,
    cur: u32,
    sel: Option<u32>,
    back: Vec<u32>,
    fwd: Vec<u32>,
    q: Query,
    /// tăng mỗi khi đổi điều kiện tìm / thư mục
    qgen: u32,
    found: Option<Rc<Found>>,
    found_map: bool,
    big: Option<(u32, Rc<Vec<u32>>)>,
    report: Option<((u32, Group), Rc<Vec<Share>>)>,
    by: Group,
    lit: Option<usize>,
    pinned: Option<usize>,
    depth: u8,
    panel: bool,
    filters: bool,
    /// bảng lọc vừa tự đóng do bấm ra ngoài (cú bấm đó có thể chính là nút Bộ lọc)
    filters_off: Option<Instant>,
    /// khung bản đồ đo được ở lần vẽ trước
    area: Bounds<Pixels>,
    tiles: Option<(MapKey, Rc<Vec<Tile>>)>,
    hint: Option<usize>,
    hot: Option<usize>,
    focus: Option<FocusHandle>,
    menu: Option<(Point<Pixels>, u32)>,
    msg: String,
    /// câu báo là lỗi
    msg_bad: bool,
    msg_gen: u32,
    del: Option<xoa::Del>,
    /// tăng mỗi khi bỏ mục khỏi cây: số tính từ cây cũ về muộn thì bỏ
    rev: u32,
}
impl Default for Dl {
    fn default() -> Self {
        Self {
            stage: Stage::Home,
            view: View::Map,
            tree: None,
            ctl: None,
            gen: 0,
            root: PathBuf::new(),
            err: String::new(),
            took: 0.,
            cur: ROOT,
            sel: None,
            back: vec![],
            fwd: vec![],
            q: Query::default(),
            qgen: 0,
            found: None,
            found_map: false,
            big: None,
            report: None,
            by: Group::Folder,
            lit: None,
            pinned: None,
            depth: 3,
            panel: true,
            filters: false,
            filters_off: None,
            area: Bounds::default(),
            tiles: None,
            hint: None,
            hot: None,
            focus: None,
            menu: None,
            msg: String::new(),
            msg_bad: false,
            msg_gen: 0,
            del: None,
            rev: 0,
        }
    }
}
impl Global for Dl {}

fn dl(cx: &mut App) -> &mut Dl {
    cx.default_global::<Dl>()
}
/// Đổi trạng thái rồi vẽ lại.
fn set(cx: &mut App, f: impl FnOnce(&mut Dl)) {
    f(dl(cx));
    crate::chinh::redraw(cx);
}

/* ---- chữ, số, màu ---- */

const PALETTE: [u32; 8] = [0xff641f, 0xffb644, 0x83c5ae, 0x9ba9ec, 0xf79676, 0xb4c57d, 0xdf9962, 0x95999b];
const BRANCH: [u32; 8] = [0x191a19, 0xff641f, 0xbebfb6, 0xffb644, 0x484944, 0xf79676, 0xb4c57d, 0xcdcdc6];

fn vn(v: f64, digits: usize) -> String {
    let s = format!("{v:.digits$}");
    let (a, b) = s.split_once('.').unwrap_or((&s, ""));
    let a = count(a.parse().unwrap_or(0));
    if b.is_empty() {
        a
    } else {
        format!("{a},{b}")
    }
}
fn count(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::with_capacity(s.len() + 4);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push('.');
        }
        o.push(c);
    }
    o
}
/// Đơn vị nhị phân, cùng cách tính với Explorer và tab Dọn dẹp.
fn parts(b: u64) -> (String, &'static str) {
    const K: f64 = 1024.;
    let f = b as f64;
    if f >= K * K * K * K {
        (vn(f / (K * K * K * K), 2), "TB")
    } else if f >= K * K * K {
        (vn(f / (K * K * K), 1), "GB")
    } else if f >= K * K {
        (vn(f / (K * K), 1), "MB")
    } else if f >= K {
        (vn(f / K, 1), "KB")
    } else {
        (b.to_string(), "B")
    }
}
fn size_of(b: u64) -> String {
    let (n, u) = parts(b);
    format!("{n} {u}")
}
fn pct(n: u64, all: u64) -> String {
    let p = n as f64 * 100. / all.max(1) as f64;
    if n > 0 && p < 0.1 {
        "<0,1%".into()
    } else {
        format!("{}%", vn(p, 1))
    }
}
fn now() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as u32)
}
fn age_text(mtime: u32, now: u32) -> String {
    match core::age_days(mtime, now) {
        _ if mtime == 0 => "—".into(),
        0 => "hôm nay".into(),
        d if d < 365 => format!("{d} ngày trước"),
        d => format!("{} năm trước", vn(d as f64 / 365., 1)),
    }
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |o, sh| {
        let (v, u) = (((a >> sh) & 255) as f32, ((b >> sh) & 255) as f32);
        o | (((v + (u - v) * t).round() as u32) << sh)
    })
}
fn luma(c: u32) -> u32 {
    (c >> 16) * 3 + ((c >> 8) & 255) * 6 + (c & 255)
}
struct Swatch {
    base: u32,
    text: u32,
    tones: [u32; 4],
}
/// Mỗi nhánh cấp 1 giữ một họ sắc độ.
fn swatch(i: usize) -> Swatch {
    let base = BRANCH[i % 8];
    let l = luma(base);
    let bright = l >= 1250;
    let tones = [0.18, 0.34, 0.25, 0.09].map(|a: f32| if bright { mix(base, 0xffffff, a) } else if l > 560 { mix(base, 0, a * 0.7) } else { mix(base, 0xffffff, a * 0.57) });
    Swatch { base, text: if bright { 0x101110 } else { 0xfcfcfa }, tones }
}
/// Màu của nhánh ở chấm, thanh, icon: kéo ra xa nền để không chìm.
fn accent(i: usize, p: &Palette) -> Rgba {
    let base = BRANCH[i % 8];
    let dark = p.s2.r + p.s2.g + p.s2.b < 1.5;
    rgb(match luma(base) {
        l if dark && l < 1000 => mix(base, 0xffffff, 0.38),
        l if !dark && l > 1800 => mix(base, 0, 0.2),
        _ => base,
    })
}

/* ---- quét ---- */

fn start(cx: &mut App, root: PathBuf) {
    let ctl = Arc::new(Ctl::default());
    let d = dl(cx);
    if let Some(c) = d.ctl.take() {
        c.stop();
    }
    d.gen += 1;
    let gen = d.gen;
    reset_result(d);
    d.stage = Stage::Scan;
    d.err.clear();
    d.root = root.clone();
    d.ctl = Some(ctl.clone());
    crate::log(format!("dung luong: quet {}", root.to_string_lossy().chars().take(3).collect::<String>()));
    let t0 = Instant::now();
    let (tx, rx) = async_channel::bounded(1);
    let c2 = ctl.clone();
    // luồng riêng: có thể chạy vài phút, không chiếm chỗ của việc nền khác
    std::thread::spawn(move || {
        let _ = tx.send_blocking(core::scan(&root, c2));
    });
    // số đang chạy trên màn quét
    cx.spawn(async move |cx| loop {
        cx.background_executor().timer(Duration::from_millis(100)).await;
        let on = cx.update(|cx| {
            let on = dl(cx).gen == gen && dl(cx).stage == Stage::Scan;
            if on {
                crate::chinh::redraw(cx);
            }
            on
        });
        if !on {
            break;
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        let r = rx.recv().await;
        cx.update(|cx| {
            if dl(cx).gen != gen {
                return;
            }
            let took = t0.elapsed().as_secs_f32();
            set(cx, |d| match r {
                Ok(Ok(t)) => {
                    crate::log(format!("dung luong: xong {} file, bo qua {}, {took:.1} s", t.files(ROOT), ctl.skipped.load(Relaxed)));
                    d.tree = Some(Arc::new(t));
                    d.took = took;
                    d.stage = Stage::Result;
                }
                Ok(Err(ScanErr::Root(e))) => {
                    d.stage = Stage::Home;
                    d.err = format!("Không quét được: {e}");
                }
                _ => d.stage = Stage::Home,
            });
        });
    })
    .detach();
    crate::chinh::redraw(cx);
}

fn reset_result(d: &mut Dl) {
    xoa::cancel(d);
    if matches!(d.del, Some(xoa::Del::Ask(..))) {
        d.del = None;
    }
    d.tree = None;
    d.view = View::Map;
    d.cur = ROOT;
    d.back.clear();
    d.fwd.clear();
    d.report = None;
    d.big = None;
    d.tiles = None;
    d.filters = false;
    d.q = Query::default();
    left(d);
}
/// Rời thư mục đang xem: bỏ mọi thứ gắn với nó.
fn left(d: &mut Dl) {
    d.sel = None;
    d.hint = None;
    d.menu = None;
    d.found = None;
    d.lit = None;
    d.pinned = None;
    d.qgen += 1;
}
fn go_home(cx: &mut App) {
    set(cx, |d| {
        if let Some(c) = d.ctl.take() {
            c.stop();
        }
        d.gen += 1;
        reset_result(d); // cây có thể tới vài trăm MB: buông ngay
        d.stage = Stage::Home;
    });
}

/// Đóng cửa sổ chính: dừng quét, trả RAM (S.ynk vẫn chạy ở khay).
pub fn closed(cx: &mut App) {
    if cx.try_global::<Dl>().is_none() {
        return;
    }
    go_home(cx);
    dl(cx).err.clear();
}

fn pick(cx: &mut App) {
    let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Chọn thư mục để quét".into()) });
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = rx.await else { return };
        let Some(dir) = paths.into_iter().next() else { return };
        cx.update(|cx| {
            if crate::chinh::is_open(cx) {
                start(cx, dir);
            }
        });
    })
    .detach();
}

/* ---- đi lại ---- */

fn show(d: &mut Dl, n: u32) {
    d.cur = n;
    d.q = Query::default();
    left(d);
}
fn enter(cx: &mut App, n: u32) {
    set(cx, |d| {
        d.menu = None;
        if n == d.cur || !d.tree.as_ref().is_some_and(|t| t.is_dir(n)) {
            return;
        }
        d.back.push(d.cur);
        d.fwd.clear();
        show(d, n);
        if matches!(d.view, View::Report | View::Big) {
            d.view = View::Map;
        }
    });
}
fn go_back(cx: &mut App) {
    set(cx, |d| {
        if let Some(n) = d.back.pop() {
            d.fwd.push(d.cur);
            show(d, n);
        }
    });
}
fn go_fwd(cx: &mut App) {
    set(cx, |d| {
        if let Some(n) = d.fwd.pop() {
            d.back.push(d.cur);
            show(d, n);
        }
    });
}
fn go_up(cx: &mut App) {
    let d = dl(cx);
    if let Some(u) = d.tree.as_ref().and_then(|t| t.up(d.cur)) {
        enter(cx, u);
    }
}

/// Điều kiện tìm vừa đổi: chờ gõ xong một nhịp rồi tìm ở nền.
fn query(cx: &mut App, f: impl FnOnce(&mut Dl)) {
    set(cx, |d| {
        f(d);
        d.sel = None;
        d.hint = None;
        d.menu = None;
        d.qgen += 1;
        if !d.q.active() {
            d.found = None;
        }
    });
    let d = dl(cx);
    let (Some(t), true) = (d.tree.clone(), d.q.active()) else { return };
    let (gen, cur, q) = (d.qgen, d.cur, d.q.clone());
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(150)).await;
        if cx.update(|cx| dl(cx).qgen != gen) {
            return;
        }
        let r = cx.background_spawn(async move { t.find(cur, &q, now(), 1000) }).await;
        cx.update(|cx| {
            if dl(cx).qgen == gen {
                set(cx, |d| d.found = Some(Rc::new(r)));
            }
        });
    })
    .detach();
}

/// File lớn và Báo cáo: tính một lần cho mỗi thư mục, ở nền.
fn need(cx: &mut App) {
    let d = dl(cx);
    let Some(t) = d.tree.clone() else { return };
    let (gen, cur, by) = ((d.gen, d.rev), d.cur, d.by);
    if matches!(d.view, View::Big | View::Report) && d.big.as_ref().is_none_or(|b| b.0 != cur) {
        d.big = Some((cur, Rc::new(vec![])));
        let t = t.clone();
        cx.spawn(async move |cx| {
            let v = cx.background_spawn(async move { t.largest(cur, 1000) }).await;
            cx.update(|cx| {
                // so khoá đang chờ, không so thư mục đang xem: đi chỗ khác rồi quay lại vẫn có kết quả
                if (dl(cx).gen, dl(cx).rev) == gen && dl(cx).big.as_ref().is_some_and(|b| b.0 == cur) {
                    set(cx, |d| d.big = Some((cur, Rc::new(v))));
                }
            });
        })
        .detach();
    }
    let d = dl(cx);
    if d.view == View::Report && d.report.as_ref().is_none_or(|r| r.0 != (cur, by)) {
        d.report = Some(((cur, by), Rc::new(vec![])));
        cx.spawn(async move |cx| {
            let v = cx.background_spawn(async move { t.breakdown(cur, by, now()) }).await;
            cx.update(|cx| {
                if (dl(cx).gen, dl(cx).rev) == gen && dl(cx).report.as_ref().is_some_and(|r| r.0 == (cur, by)) {
                    set(cx, |d| d.report = Some(((cur, by), Rc::new(v))));
                }
            });
        })
        .detach();
    }
}

/* ---- thao tác ---- */

fn say(cx: &mut App, m: impl Into<String>) {
    note(cx, m.into(), false, 2600)
}
/// Lý do không xoá được: câu dài, để lâu hơn.
fn warn(cx: &mut App, m: String) {
    note(cx, m, true, 6000)
}
/// Để nguyên tới câu báo kế tiếp.
fn hold(cx: &mut App, m: String) {
    set(cx, |d| {
        d.msg = m;
        d.msg_bad = false;
        d.msg_gen += 1;
    });
}
fn note(cx: &mut App, m: String, bad: bool, ms: u64) {
    hold(cx, m);
    dl(cx).msg_bad = bad;
    let g = dl(cx).msg_gen;
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(ms)).await;
        cx.update(|cx| {
            if dl(cx).msg_gen == g {
                set(cx, |d| d.msg.clear());
            }
        });
    })
    .detach();
}
pub fn toast(cx: &mut App) -> Option<(String, bool)> {
    let d = cx.try_global::<Dl>()?;
    (!d.msg.is_empty()).then(|| (d.msg.clone(), d.msg_bad))
}
fn reveal(cx: &mut App, n: u32) {
    dl(cx).menu = None;
    let Some(t) = dl(cx).tree.clone() else { return };
    let (path, dir) = (t.path(n), t.is_dir(n));
    match core::reveal(&path, n == ROOT && dir) {
        Ok(()) => crate::chinh::redraw(cx),
        Err(e) => say(cx, e),
    }
}
fn copy(cx: &mut App, n: u32) {
    dl(cx).menu = None;
    let Some(t) = dl(cx).tree.clone() else { return };
    cx.write_to_clipboard(ClipboardItem::new_string(t.path(n)));
    say(cx, "Đã chép đường dẫn");
}

/// Phím của tab. Trả `true` nếu đã xử lý.
pub fn key(k: &Keystroke, held: bool, window: &mut Window, cx: &mut App) -> bool {
    let d = dl(cx);
    if d.stage != Stage::Result {
        return false;
    }
    let typing = d.focus.as_ref().is_some_and(|f| f.is_focused(window));
    let (ctrl, alt) = (k.modifiers.control, k.modifiers.alt);
    if ctrl && k.key == "f" {
        if let Some(f) = d.focus.clone() {
            window.focus(&f, cx);
            crate::chinh::redraw(cx);
        }
        return true;
    }
    if typing {
        return false;
    }
    match k.key.as_str() {
        "escape" if matches!(d.del, Some(xoa::Del::Check(_))) => set(cx, |d| {
            xoa::cancel(d);
        }),
        "delete" if d.sel.is_some() && !ctrl && !alt && !k.modifiers.shift => {
            if let (false, Some(n)) = (held, d.sel) {
                xoa::ask(cx, n);
            }
        }
        "escape" if d.menu.is_some() => set(cx, |d| d.menu = None),
        "escape" if d.filters => set(cx, |d| d.filters = false),
        "escape" if d.sel.is_some() => set(cx, |d| d.sel = None),
        "escape" if d.q.active() => query(cx, |d| d.q = Query::default()),
        "backspace" => go_up(cx),
        "left" if alt => go_back(cx),
        "right" if alt => go_fwd(cx),
        _ => return false,
    }
    true
}

/* ---- mảnh giao diện dùng chung ---- */

fn round() -> Pixels {
    px(999.)
}
fn cut(d: Div) -> Div {
    d.min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis()
}
/// Nút icon vuông 30.
fn tool(id: &'static str, ic: &str, t: &'static str, on: bool, live: bool, p: &Palette, f: impl Fn(&mut App) + 'static) -> Stateful<Div> {
    let s3 = p.s3;
    div()
        .id(id)
        .size(px(30.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .when(on, |d| d.bg(s3))
        .when(!live, |d| d.opacity(0.35))
        .when(live, |d| d.cursor_pointer().hover(move |s| s.bg(s3)).on_click(move |_, _, cx| f(cx)))
        .tooltip(tip(t))
        .child(icon(ic, 16., p.t2))
}
/// Thanh chọn viên tròn đồng tâm: ngoài 32, trong 26.
fn seg(p: &Palette) -> Div {
    div().flex().flex_none().gap(px(2.)).p(px(3.)).rounded(round()).bg(p.s2)
}
fn seg_btn(id: impl Into<ElementId>, ic: Option<&str>, text: &str, on: bool, p: &Palette) -> Stateful<Div> {
    let (s3, c) = (p.s3, if on { p.t1 } else { p.t2 });
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(7.))
        .h(px(26.))
        .px(px(12.))
        .rounded(round())
        .cursor_pointer()
        .when(on, |d| d.bg(s3))
        .hover(move |s| s.bg(s3))
        .children(ic.map(|i| icon(i, 14., c)))
        .child(ui_text(12.5, on, 17., c).whitespace_nowrap().child(text.to_string()))
}
fn soft(id: &'static str, p: &Palette) -> Stateful<Div> {
    let l = p.line2;
    div().id(id).flex().items_center().justify_center().gap(px(7.)).h(px(32.)).rounded(px(10.)).bg(p.s3).cursor_pointer().hover(move |s| s.bg(l))
}
fn is_dark(p: &Palette) -> bool {
    p.s2.r + p.s2.g + p.s2.b < 1.5
}

/* ---- khung chính ---- */

pub fn pane(window: &mut Window, cx: &mut App) -> AnyElement {
    if dl(cx).focus.is_none() {
        let f = cx.focus_handle();
        dl(cx).focus = Some(f);
    }
    match dl(cx).stage {
        Stage::Home => home(window, cx),
        Stage::Scan => scanning(cx),
        Stage::Result => {
            need(cx);
            khung::result(window, cx)
        }
    }
}

fn home(window: &mut Window, cx: &mut App) -> AnyElement {
    let p = &theme(cx).css;
    struct D {
        l: char,
        name: String,
        total: u64,
        used: u64,
    }
    let ds: Vec<D> = model(cx)
        .drives
        .iter()
        .filter(|d| d.total > 0)
        .map(|d| D { l: d.letter, name: if d.label.is_empty() { if d.system { "Ổ hệ thống".into() } else { "Ổ đĩa".into() } } else { d.label.clone() }, total: d.total, used: d.total.saturating_sub(d.free) })
        .collect();
    let hot = dl(cx).hot.filter(|h| *h < ds.len());
    let err = dl(cx).err.clone();
    let (total, used) = ds.iter().fold((0, 0), |a, d| (a.0 + d.total, a.1 + d.used));
    let ww = f32::from(window.viewport_size().width);
    let lite = p.t2;

    // vòng chấm: mỗi ổ một cung theo dung lượng, 6 vòng
    let sect: Vec<(f32, f32, Rgba)> = ds.iter().enumerate().map(|(i, d)| (d.total as f32 / total.max(1) as f32, d.used as f32 / d.total.max(1) as f32, rgb(PALETTE[i % 8]))).collect();
    let off = p.s3;
    let ring = canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let d = f32::from(b.size.width.min(b.size.height));
            let (cx0, cy0) = (f32::from(b.center().x), f32::from(b.center().y));
            const TRACKS: usize = 6;
            let pitch = 0.202 * d / TRACKS as f32;
            let r0 = pitch * 0.325;
            let mut from = 0f32;
            for (i, (share, full, c)) in sect.iter().enumerate() {
                let sector = share * std::f32::consts::TAU;
                let span = sector - if sect.len() > 1 { 0.05 } else { 0. };
                let (mut lit, mut dim) = (vec![], vec![]);
                for t in 0..TRACKS {
                    let r = d / 2. - pitch * (t as f32 + 0.5);
                    let n = ((r * span) / pitch).round().max(0.) as usize;
                    let on = (n as f32 * full).round() as usize;
                    for k in 0..n {
                        let a = from + 0.025 + span * (k as f32 + 0.5) / n as f32 - std::f32::consts::FRAC_PI_2;
                        (if k < on { &mut lit } else { &mut dim }).push((cx0 + a.cos() * r, cy0 + a.sin() * r));
                    }
                }
                let a = if hot.is_some_and(|h| h != i) { 0.33 } else { 1. };
                fill_circles(window, &lit, r0, alpha(*c, a));
                fill_circles(window, &dim, r0, alpha(off, a));
                from += sector;
            }
        },
    )
    .absolute()
    .inset_0();
    let mid = match hot {
        Some(h) => {
            let (n, u) = parts(ds[h].total - ds[h].used);
            div().flex().flex_col().items_center().gap(px(8.)).child(pix(&n, u, 38., p.t1, lite)).child(ui_text(13., false, 18., rgb(PALETTE[h % 8])).child(format!("{}: còn trống", ds[h].l)))
        }
        None => div().flex().flex_col().items_center().gap(px(8.)).child(pix(&pct(used, total), "", 46., p.t1, lite)).child(ui_text(13., false, 18., lite).child("Đã dùng")),
    };
    let foot = |t: &'static str, b: u64| {
        let (n, u) = parts(b);
        div().flex().flex_col().gap(px(6.)).child(ui_text(13., false, 18., lite).child(t)).child(pix(&n, u, 34., p.t1, lite))
    };
    let hero = div()
        .flex_1()
        .flex_basis(px(0.))
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .gap(px(6.))
        .rounded(px(18.))
        .bg(p.s2)
        .px(px(26.))
        .py(px(20.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(icon("dl-disk", 18., lite))
                .child(ui_text(14., false, 20., lite).child("Tổng dung lượng"))
                .child(div().flex_1())
                .child(mono_text(14., true, 20., p.t1).child(size_of(total))),
        )
        .child(div().relative().flex_1().min_h_0().my(px(6.)).flex().items_center().justify_center().child(ring).child(mid))
        .child(div().flex().justify_between().child(foot("Đã dùng", used)).child(foot("Còn trống", total - used)));

    let s3 = p.s3;
    let cards = ds.iter().enumerate().map(|(i, d)| {
        let c = rgb(PALETTE[i % 8]);
        let lit = (64. * d.used as f32 / d.total as f32).round() as usize;
        let (n, u) = parts(d.used);
        let path = PathBuf::from(format!("{}:\\", d.l));
        let track = p.s3;
        div()
            .id(("dl-o", i))
            .flex_1()
            .min_h(px(112.))
            .flex()
            .flex_col()
            .justify_between()
            .px(px(18.))
            .pt(px(12.))
            .pb(px(14.))
            .rounded(px(18.))
            .bg(p.s2)
            .cursor_pointer()
            .hover(move |s| s.bg(s3))
            .on_hover(move |on, _, cx| {
                let on = *on;
                set(cx, |d| {
                    if on {
                        d.hot = Some(i);
                    } else if d.hot == Some(i) {
                        d.hot = None;
                    }
                });
            })
            .on_click(move |_, _, cx| start(cx, path.clone()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(div().size(px(10.)).rounded(px(5.)).flex_none().bg(c))
                    .child(cut(ui_text(14., true, 20., p.t1)).flex_1().child(format!("{} ({}:)", d.name, d.l)))
                    .child(div().size(px(28.)).flex_none().rounded(px(14.)).bg(p.s3).flex().items_center().justify_center().child(icon("dl-diag", 14., p.t1))),
            )
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(8.))
                    .child(pix(&n, u, 32., p.t1, p.t2))
                    .child(ui_text(12., false, 14., p.t3).child(format!("/ {}", size_of(d.total))))
                    .child(div().flex_1())
                    .child(mono_text(12., false, 14., p.t2).child(pct(d.used, d.total))),
            )
            .child(
                canvas(
                    |_, _, _| {},
                    move |b, _, window, _| {
                        let step = (f32::from(b.size.width) - 3.) / 63.;
                        for k in 0..64 {
                            let x = b.origin.x + px(step * k as f32);
                            window.paint_quad(fill(Bounds::new(point(x, b.origin.y), size(px(3.), b.size.height)), if k < lit { c } else { track }).corner_radii(px(1.5)));
                        }
                    },
                )
                .h(px(17.))
                .w_full(),
            )
    });
    let quick = |id: &'static str, ic: &'static str, t: &'static str, path: PathBuf| {
        div()
            .id(id)
            .flex_1()
            .h(px(42.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .rounded(round())
            .bg(p.s2)
            .cursor_pointer()
            .hover(move |s| s.bg(s3))
            .on_click(move |_, _, cx| start(cx, path.clone()))
            .child(icon(ic, 16., p.t1))
            .child(ui_text(13., false, 18., p.t1).child(t))
    };
    let me = std::env::var_os("USERPROFILE").map(PathBuf::from).filter(|d| d.is_dir());
    let down = me.as_ref().map(|m| m.join("Downloads")).filter(|d| d.is_dir());
    let ok = p.ok;
    let side = div()
        .flex_1()
        .flex_basis(px(0.))
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(div().id("dl-cac-o").flex_1().min_h_0().flex().flex_col().gap(px(10.)).overflow_y_scroll().children(cards))
        .when(!err.is_empty(), |d| d.child(ui_text(12., false, 17., p.warn).whitespace_normal().px(px(8.)).child(err)))
        .child(div().flex().flex_none().gap(px(10.)).children(me.map(|m| quick("dl-me", "dl-home", "Thư mục của tôi", m))).children(down.map(|m| quick("dl-down", "dl-download", "Tải về", m))))
        .child(
            div()
                .id("dl-pick")
                .flex_none()
                .h(px(56.))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(11.))
                .rounded(round())
                .bg(ok)
                .cursor_pointer()
                .hover(move |s| s.bg(alpha(ok, 0.88)))
                .on_click(|_, _, cx| pick(cx))
                .child(icon("dl-folder", 20., ink_on()))
                .child(ui_text(16., true, 22., ink_on()).child("Chọn thư mục")),
        );
    div().size_full().flex().gap(px(10.)).when(ww > 760., |d| d.child(hero)).child(side).into_any_element()
}

fn scanning(cx: &mut App) -> AnyElement {
    let p = &theme(cx).css;
    let d = cx.global::<Dl>();
    let (files, bytes) = d.ctl.as_ref().map_or((0, 0), |c| (c.files.load(Relaxed), c.bytes.load(Relaxed)));
    let s3 = p.s3;
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .child(
            svg().path("synk/tb-reload.svg").size(px(40.)).text_color(p.ok).with_animation("dl-quay", Animation::new(Duration::from_millis(900)).repeat(), |s, t| {
                s.with_transformation(Transformation::rotate(percentage(t)))
            }),
        )
        .child(cut(ui_text(14., true, 20., p.t1)).max_w(px(520.)).child(format!("Đang quét {}", d.root.display())))
        .child(mono_text(12., false, 17., p.t2).child(format!("{} file · {}", count(files), size_of(bytes))))
        .child(
            div()
                .id("dl-dung")
                .mt(px(4.))
                .px(px(18.))
                .py(px(8.))
                .rounded(round())
                .bg(p.s2)
                .cursor_pointer()
                .hover(move |s| s.bg(s3))
                .on_click(|_, _, cx| go_home(cx))
                .child(ui_text(13., false, 18., p.t1).child("Dừng")),
        )
        .into_any_element()
}

/// Bước chụp ảnh thử (`--chup-chinh`): quét thư mục trong SYNK_QUET, không có thì chỉ chụp màn chọn ổ.
pub fn dev(cx: &mut App, step: &str) {
    match step {
        "7c-dung-luong-ban-do" => {
            if let Some(v) = std::env::var_os("SYNK_QUET") {
                start(cx, v.into());
            }
        }
        "7d-dung-luong-danh-sach" => set(cx, |d| d.view = View::List),
        "7e-dung-luong-file-lon" => set(cx, |d| d.view = View::Big),
        "7f-dung-luong-bao-cao" => set(cx, |d| d.view = View::Report),
        "7g-dung-luong-tim" => query(cx, |d| {
            d.view = View::Map;
            d.found_map = true;
            d.q = Query { cat: Some(0), ..Query::default() };
        }),
        "7h-dung-luong-xoa" => {
            query(cx, |d| d.q = Query::default());
            if let Some(k) = dl(cx).tree.clone().and_then(|t| t.kids(ROOT).first().copied()) {
                set(cx, |d| d.sel = Some(k));
                xoa::ask(cx, k);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{age_text, count, luma, pct, size_of, swatch};

    #[test]
    fn so_kieu_viet() {
        assert_eq!(count(1234567), "1.234.567");
        assert_eq!(count(999), "999");
        assert_eq!(size_of(0), "0 B");
        assert_eq!(size_of(1536), "1,5 KB");
        assert_eq!(size_of(1 << 40), "1,00 TB");
        assert_eq!(pct(1, 100_000), "<0,1%");
        assert_eq!(pct(0, 0), "0,0%");
        assert_eq!(pct(1, 4), "25,0%");
    }

    #[test]
    fn mau_nhanh_doc_duoc() {
        for i in 0..8 {
            let s = swatch(i);
            for bg in s.tones.iter().chain([&s.base]) {
                assert!(luma(*bg).abs_diff(luma(s.text)) > 700, "nhánh {i}: chữ chìm trên {bg:06x}");
            }
        }
    }

    #[test]
    fn ngay_sua() {
        let n = 1_000_000_000;
        assert_eq!(age_text(n, n), "hôm nay");
        assert_eq!(age_text(n - 86_400 * 3, n), "3 ngày trước");
        assert_eq!(age_text(n - 86_400 * 730, n), "2,0 năm trước");
        assert_eq!(age_text(0, n), "—");
    }
}
