//! Recent captures: data for the tray strip, its actions, and the "copied to clipboard" card
//! shown at the screen corner after a capture (also while the main window is closed).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::capture::{self, HistItem};
use synk_core::rec;
use synk_ui::screens::tray_shots::{Item, Recents, MAX_ITEMS};
use synk_ui::theme::{theme, FONT_MONO, FONT_UI};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowDisplayAffinity, SetWindowLongPtrW, GWL_EXSTYLE, WDA_EXCLUDEFROMCAPTURE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST};

use crate::sys;

/// wide enough for the preview in the largest tray, small enough to keep memory low
const THUMB_W: u32 = 560;
const CHECK_FOR: Duration = Duration::from_millis(1400);
const CARD_FOR: Duration = Duration::from_secs(5);
const CARD_W: f32 = 300.;
const CARD_H: f32 = 64.;
const CARD_GAP: f32 = 12.;

#[derive(Clone)]
struct Thumb {
    img: Arc<Image>,
    /// pictures: original size; videos: thumbnail size
    w: u32,
    h: u32,
    /// videos only, milliseconds
    dur: u32,
}

#[derive(Default)]
struct Gd {
    list: Vec<HistItem>,
    total: usize,
    thumbs: HashMap<String, Thumb>,
    /// thumbnails being decoded
    pending: HashSet<String>,
    /// files that would not decode, with the size they had then
    failed: HashMap<String, u64>,
    /// the tray exists, so thumbnails are worth keeping
    tray: bool,
    /// bumped when the tray closes: older decode tasks drop their result
    epoch: u64,
    load_gen: u64,
    copied: Option<(String, Instant)>,
    card: Option<WindowHandle<Card>>,
    card_gen: u64,
}
impl Global for Gd {}

fn decode(path: &str, video: bool) -> Option<Thumb> {
    if video {
        let (img, dur) = crate::chup::load_vthumb(path)?;
        return Some(Thumb { img, w: 0, h: 0, dur });
    }
    let (png, w, h) = capture::thumbnail(std::path::Path::new(path), THUMB_W).ok()?;
    Some(Thumb { img: Arc::new(Image::from_bytes(ImageFormat::Png, png)), w, h, dur: 0 })
}

/// Saved captures without the video still being written.
fn history() -> Vec<HistItem> {
    let mut list = capture::history();
    if let Some(busy) = rec::recording() {
        list.retain(|i| std::path::Path::new(&i.path) != busy);
    }
    list
}

/// The tray is opening.
pub fn opened(cx: &mut App) {
    cx.default_global::<Gd>().tray = true;
    load(cx);
}

/// Read the save folder again, off the interface thread (it may sit on a sleeping drive).
pub fn load(cx: &mut App) {
    let g = cx.default_global::<Gd>();
    g.load_gen += 1;
    let gen = g.load_gen;
    let task = cx.background_spawn(async { history() });
    cx.spawn(async move |cx| {
        let list = task.await;
        cx.update(|cx| {
            if cx.default_global::<Gd>().load_gen == gen {
                apply(cx, list);
            }
        });
    })
    .detach();
}

fn apply(cx: &mut App, mut list: Vec<HistItem>) {
    let g = cx.default_global::<Gd>();
    g.total = list.len();
    list.truncate(MAX_ITEMS);
    g.thumbs.retain(|path, _| list.iter().any(|i| &i.path == path));
    g.list = list;
    if !g.tray {
        return;
    }
    let epoch = g.epoch;
    let want: Vec<(String, bool, u64)> = g
        .list
        .iter()
        .filter(|i| !g.thumbs.contains_key(&i.path) && !g.pending.contains(&i.path) && g.failed.get(&i.path) != Some(&i.bytes))
        .map(|i| (i.path.clone(), i.kind == "vid", i.bytes))
        .collect();
    for (path, video, bytes) in want {
        cx.default_global::<Gd>().pending.insert(path.clone());
        let p = path.clone();
        let task = cx.background_spawn(async move { decode(&p, video) });
        cx.spawn(async move |cx| {
            let thumb = task.await;
            cx.update(|cx| {
                let g = cx.default_global::<Gd>();
                if g.epoch != epoch {
                    return;
                }
                g.pending.remove(&path);
                match thumb {
                    Some(t) => {
                        g.thumbs.insert(path, t);
                    }
                    None => {
                        g.failed.insert(path, bytes);
                    }
                }
            });
        })
        .detach();
    }
}

/// Drop the decoded pictures when the tray closes.
pub fn unload(cx: &mut App) {
    let g = cx.default_global::<Gd>();
    g.tray = false;
    g.epoch += 1;
    g.thumbs.clear();
    g.pending.clear();
    g.failed.clear();
}

fn size_text(b: u64) -> String {
    if b >= 1_000_000 {
        let mb = b as f64 / 1e6;
        if b >= 100_000_000 {
            format!("{mb:.0} MB")
        } else {
            format!("{mb:.1} MB").replace('.', ",")
        }
    } else {
        format!("{} KB", (b + 512) / 1024)
    }
}

fn mmss(ms: u32) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

fn item(h: &HistItem, t: Option<&Thumb>, copied: bool) -> Item {
    let video = h.kind == "vid";
    let dur = t.filter(|t| video && t.dur > 0).map(|t| mmss(t.dur));
    let what = if video {
        match &dur {
            Some(d) => format!("Video {d}"),
            None => "Video".into(),
        }
    } else {
        match t {
            Some(t) => format!("Ảnh {} × {}", t.w, t.h),
            None => "Ảnh".into(),
        }
    };
    Item {
        key: h.path.clone().into(),
        name: h.name.clone().into(),
        thumb: t.map(|t| t.img.clone()),
        video,
        dur: dur.map(Into::into),
        info: format!("{what} · {}", size_text(h.bytes)).into(),
        copied,
    }
}

/// What the tray shows now; the tray fills in its own menu / preview state.
pub fn recents(cx: &App) -> Recents {
    let Some(g) = cx.try_global::<Gd>() else { return Recents::default() };
    let just = g.copied.as_ref().filter(|(_, at)| at.elapsed() < CHECK_FOR).map(|(p, _)| p.as_str());
    Recents {
        items: g.list.iter().map(|h| item(h, g.thumbs.get(&h.path), just == Some(h.path.as_str()))).collect(),
        total: g.total,
        ..Default::default()
    }
}

/// Copy a picture as a picture and a video as a file, then say so.
pub fn copy(cx: &mut App, path: String) {
    let video = capture::media_kind(std::path::Path::new(&path)) == Some("vid");
    let p = path.clone();
    let task = cx.background_spawn(async move {
        if video {
            capture::copy_as_file(&p)
        } else {
            capture::copy_file(std::path::Path::new(&p)).map(|_| ())
        }
    });
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| {
            let title = match r {
                Ok(()) => {
                    cx.default_global::<Gd>().copied = Some((path.clone(), Instant::now()));
                    if video { "Đã chép file video vào bộ nhớ đệm".to_string() } else { "Đã chép vào bộ nhớ đệm".to_string() }
                }
                Err(e) => e,
            };
            announce(cx, path, title);
        });
    })
    .detach();
}

/// A screenshot is already on the clipboard when this runs; a finished video is put there now.
pub fn captured(cx: &mut App, path: std::path::PathBuf) {
    let path = path.display().to_string();
    if capture::media_kind(std::path::Path::new(&path)) == Some("vid") {
        copy(cx, path);
    } else {
        announce(cx, path, "Đã chép vào bộ nhớ đệm".into());
    }
}

pub fn delete(cx: &mut App, path: String) {
    let task = cx.background_spawn(async move { synk_core::cleanup::cl_recycle(path.clone()).map_err(|e| (path, e)) });
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| {
            if let Err((path, e)) = r {
                announce(cx, path, e);
            }
            load(cx);
            crate::chup::reload(cx);
        });
    })
    .detach();
}

fn close_card(cx: &mut App) {
    if let Some(h) = cx.default_global::<Gd>().card.take() {
        let _ = h.update(cx, |_, window, _| window.remove_window());
    }
}

/// Screen rectangle of the "copied" card while it is up.
pub fn card_rect(cx: &mut App) -> Option<windows::Win32::Foundation::RECT> {
    let h = cx.default_global::<Gd>().card?;
    h.update(cx, |_, window, _| sys::hwnd_of(window).and_then(sys::client_and_window_rect).map(|(c, _)| c)).ok().flatten()
}

/// Show the card for `path` at the bottom right corner, above the tray if it is open.
pub fn announce(cx: &mut App, path: String, title: String) {
    load(cx);
    let g = cx.default_global::<Gd>();
    g.card_gen += 1;
    let gen = g.card_gen;
    let cached = g.thumbs.get(&path).cloned();
    let p = path.clone();
    let task = cx.background_spawn(async move {
        let found = capture::history().into_iter().find(|h| h.path == p);
        let thumb = found.as_ref().and_then(|h| cached.or_else(|| decode(&p, h.kind == "vid")));
        (found, thumb)
    });
    cx.spawn(async move |cx| {
        let (found, thumb) = task.await;
        cx.update(|cx| {
            if cx.default_global::<Gd>().card_gen != gen {
                return;
            }
            let it = match &found {
                Some(h) => item(h, thumb.as_ref(), false),
                None => missing(&path),
            };
            open_card(cx, it, title, gen);
        });
    })
    .detach();
}

fn missing(path: &str) -> Item {
    let name: SharedString = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default().into();
    Item { key: path.to_string().into(), name: name.clone(), thumb: None, video: false, dur: None, info: name, copied: false }
}

fn open_card(cx: &mut App, it: Item, title: String, gen: u64) {
    close_card(cx);
    let Some(m) = sys::monitor_at(Some(sys::cursor())) else { return };
    let s = m.scale;
    let (w, h, gap) = ((CARD_W * s).round() as i32, (CARD_H * s).round() as i32, (CARD_GAP * s).round() as i32);
    let right = m.work.right - gap;
    let mut bottom = m.work.bottom - gap;
    // sit above the tray only when it is on this screen
    if let Some(t) = crate::khay::rect(cx) {
        if t.right > m.work.left && t.left < m.work.right && t.top < m.work.bottom && t.bottom > m.work.top {
            bottom = (t.top - gap).clamp(m.work.top + h + gap, bottom);
        }
    }
    let rect = (right - w, bottom - h, right, bottom);
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(rect.0 as f32 / s), px(rect.1 as f32 / s)),
            size: size(px(CARD_W), px(CARD_H)),
        })),
        titlebar: None,
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        focus: false,
        show: true,
        ..Default::default()
    };
    let task = cx.open_window(opts, move |_, cx| cx.new(|_| Card { it, title: title.into() }));
    cx.spawn(async move |cx| {
        let Ok(win) = task.await else { return };
        cx.update(|cx| {
            if cx.default_global::<Gd>().card_gen != gen {
                let _ = win.update(cx, |_, window, _| window.remove_window());
                return;
            }
            cx.default_global::<Gd>().card = Some(win);
            let _ = win.update(cx, |_, window, _| {
                if let Some(hw) = sys::hwnd_of(window) {
                    no_activate(hw);
                    sys::flat_corners(hw);
                    crate::hienphim::place(hw, (rect.0, rect.1, rect.2, rect.3, s));
                }
            });
        });
        // hide after a few seconds; the time starts over while the pointer is on the card
        let mut left = CARD_FOR;
        let step = Duration::from_millis(250);
        loop {
            cx.background_executor().timer(step).await;
            if cx.update(|cx| win.update(cx, |_, _, _| ())).is_err() {
                break;
            }
            let (x, y) = sys::cursor();
            let over = x >= rect.0 && x < rect.2 && y >= rect.1 && y < rect.3;
            left = if over { CARD_FOR } else { left.saturating_sub(step) };
            if left.is_zero() {
                cx.update(|cx| {
                    if cx.default_global::<Gd>().card_gen == gen {
                        close_card(cx);
                    }
                });
                break;
            }
        }
    })
    .detach();
}

/// The card must not take the keyboard away, and must stay out of the next screenshot.
pub(crate) fn no_activate(h: HWND) {
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0) as isize);
        let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
    }
}

struct Card {
    it: Item,
    title: SharedString,
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &theme(cx).css;
        let key = self.it.key.to_string();
        let key_r = key.clone();
        let show = |key: String, cx: &mut App| {
            cx.defer(move |cx| {
                close_card(cx);
                crate::khay::show_preview(cx, key);
            });
        };
        div()
            .id("shot-card")
            .size_full()
            .flex()
            .items_center()
            .gap(px(4.))
            .p(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_color(p.line2)
            .bg(p.s2)
            .font_family(FONT_UI)
            .child(
                div()
                    .id("shot-card-main")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| show(key.clone(), cx))
                    .on_mouse_down(MouseButton::Right, move |_, _, cx| show(key_r.clone(), cx))
                    .child(
                        div()
                            .flex_none()
                            .w(px(70.))
                            .h(px(44.))
                            .rounded(px(6.))
                            .overflow_hidden()
                            .bg(p.s3)
                            .when_some(self.it.thumb.clone(), |d, im| d.child(img(im).w_full().h_full().rounded(px(6.)).object_fit(ObjectFit::Cover))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().text_size(px(11.5)).line_height(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(self.title.clone()))
                            .child(div().text_size(px(10.)).line_height(px(14.)).font_family(FONT_MONO).text_color(p.t3).child(self.it.info.clone())),
                    ),
            )
            .child(
                div()
                    .id("shot-card-x")
                    .flex_none()
                    .size(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .text_size(px(11.))
                    .text_color(p.t3)
                    .hover(|s| s.bg(p.s3))
                    .on_click(|_, _, cx| cx.defer(close_card))
                    .child("✕"),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn sizes_and_durations_read_like_the_web() {
        assert_eq!(size_text(220_000), "215 KB");
        assert_eq!(size_text(48_000_000), "48,0 MB");
        assert_eq!(size_text(120_000_000), "120 MB");
        assert_eq!(mmss(84_500), "1:24");
    }
}
