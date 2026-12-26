//! Thẻ nhỏ ở góc màn hình khi cắm / rút thiết bị, cắm sạc, chuột sắp hết pin (bản web: DevToast.svelte).
//! Không giành bàn phím, tự ẩn sau vài giây, rê chuột vào thì giữ lại.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_ui::theme::{theme, FONT_MONO, FONT_UI};

use crate::sys;

const LIFE: Duration = Duration::from_secs(4);
const TICK: Duration = Duration::from_millis(250);
const MAX: usize = 3;
const W: f32 = 296.;
const H: f32 = 66.;
const GAP: f32 = 8.;
const EDGE: f32 = 16.;
/// pin từ mức này trở xuống (và không sạc) thì nhắc
const LOW: u8 = 20;
const REARM: u8 = 25;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    In,
    Out,
    Charge,
    Low,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Note {
    /// mỗi thiết bị một thẻ: sự kiện mới thay thẻ cũ
    pub key: String,
    pub kind: Kind,
    pub icon: &'static str,
    pub name: String,
    pub text: String,
    pub pct: Option<u8>,
}

/// Một thiết bị đang có mặt.
#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub key: String,
    pub icon: &'static str,
    pub name: String,
    /// dòng chữ khi vừa nhận
    pub hello: String,
}

/// Những gì đang cắm, chụp tại một thời điểm.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct State {
    pub items: Vec<Item>,
    /// chuột đang đọc được pin: (khoá, % pin, đang sạc)
    pub power: Vec<(String, Option<u8>, Option<bool>)>,
    /// đã nhắc pin yếu (nhắc lại chỉ sau khi sạc hoặc pin lên lại 25%)
    pub warned: Vec<String>,
}

/// So hai lần chụp. Lần đọc hụt (None) giữ giá trị cũ ở `new`, nên không báo nhầm.
pub fn diff(old: &State, new: &mut State) -> Vec<Note> {
    let mut out = Vec::new();
    let note = |i: &Item, kind, text: String, pct| Note { key: i.key.clone(), kind, icon: i.icon, name: i.name.clone(), text, pct };
    for i in &new.items {
        if !old.items.iter().any(|o| o.key == i.key) {
            out.push(note(i, Kind::In, i.hello.clone(), None));
        }
    }
    for i in &old.items {
        if !new.items.iter().any(|n| n.key == i.key) {
            out.push(note(i, Kind::Out, "Đã rút".into(), None));
        }
    }
    // thiết bị còn cắm mà lần này không đọc được pin: mang số cũ sang
    for p in &old.power {
        if new.items.iter().any(|i| i.key == p.0) && !new.power.iter().any(|n| n.0 == p.0) {
            new.power.push(p.clone());
        }
    }
    new.warned = old.warned.clone();
    new.warned.retain(|k| new.items.iter().any(|i| &i.key == k));
    for (key, pct, charging) in new.power.iter_mut() {
        if *charging == Some(true) || pct.is_some_and(|p| p >= REARM) {
            new.warned.retain(|k| k != key);
        }
        let Some((_, was_pct, was_charging)) = old.power.iter().find(|p| &p.0 == key) else { continue };
        *pct = pct.or(*was_pct);
        *charging = charging.or(*was_charging);
        let Some(i) = new.items.iter().find(|i| &i.key == key) else { continue };
        if *was_charging == Some(false) && *charging == Some(true) {
            out.push(note(i, Kind::Charge, "Đang sạc".into(), *pct));
        } else if *charging != Some(true) && !new.warned.contains(key) && was_pct.is_some_and(|p| p > LOW) && pct.is_some_and(|p| p <= LOW) {
            new.warned.push(key.clone());
            out.push(note(i, Kind::Low, "Pin yếu, nên cắm sạc".into(), *pct));
        }
    }
    out
}

#[derive(Default)]
struct Toast {
    last: Option<State>,
    notes: Vec<(Note, Duration)>,
    win: Option<WindowHandle<Cards>>,
    gen: u64,
}
impl Global for Toast {}

/// Gọi mỗi khi danh sách thiết bị có thể đã đổi. Lần đầu chỉ ghi nhận, không báo.
pub fn observe(cx: &mut App, mut state: State) {
    let t = cx.default_global::<Toast>();
    let notes = match &t.last {
        Some(old) => diff(old, &mut state),
        None => Vec::new(),
    };
    t.last = Some(state);
    if notes.is_empty() {
        return;
    }
    for n in notes {
        push(&mut t.notes, n);
    }
    show(cx);
}

fn push(list: &mut Vec<(Note, Duration)>, n: Note) {
    list.retain(|(o, _)| o.key != n.key);
    list.push((n, LIFE));
    if list.len() > MAX {
        list.remove(0);
    }
}

fn close(cx: &mut App) {
    if let Some(h) = cx.default_global::<Toast>().win.take() {
        let _ = h.update(cx, |_, window, _| window.remove_window());
    }
}

/// Dựng lại cửa sổ cho đúng số thẻ đang có (góc dưới phải của màn hình có con trỏ).
fn show(cx: &mut App) {
    close(cx);
    let t = cx.default_global::<Toast>();
    t.gen += 1;
    let (gen, notes) = (t.gen, t.notes.iter().map(|n| n.0.clone()).collect::<Vec<_>>());
    if notes.is_empty() {
        return;
    }
    let Some(m) = sys::monitor_at(Some(sys::cursor())) else {
        cx.default_global::<Toast>().notes.clear();
        return;
    };
    let s = m.scale;
    let height = notes.len() as f32 * (H + GAP) - GAP;
    let (w, h, edge) = ((W * s).round() as i32, (height * s).round() as i32, (EDGE * s).round() as i32);
    let right = m.work.right - edge;
    let mut bottom = m.work.bottom - edge;
    // đứng trên khay / thẻ "Đã chép" nếu đang mở ở góc này
    for r in [crate::khay::rect(cx), crate::ganday::card_rect(cx)].into_iter().flatten() {
        if r.right > m.work.left && r.left < m.work.right && r.top < m.work.bottom && r.bottom > m.work.top {
            bottom = bottom.min((r.top - (GAP * s).round() as i32).max(m.work.top + h));
        }
    }
    let rect = (right - w, bottom - h, right, bottom);
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds { origin: point(px(rect.0 as f32 / s), px(rect.1 as f32 / s)), size: size(px(W), px(height)) })),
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
    let task = cx.open_window(opts, move |_, cx| cx.new(|_| Cards { notes }));
    cx.spawn(async move |cx| {
        let Ok(win) = task.await else {
            cx.update(|cx| {
                if cx.default_global::<Toast>().gen == gen {
                    cx.default_global::<Toast>().notes.clear();
                }
            });
            return;
        };
        cx.update(|cx| {
            if cx.default_global::<Toast>().gen != gen {
                let _ = win.update(cx, |_, window, _| window.remove_window());
                return;
            }
            cx.default_global::<Toast>().win = Some(win);
            let _ = win.update(cx, |_, window, _| {
                if let Some(hw) = sys::hwnd_of(window) {
                    crate::ganday::no_activate(hw);
                    sys::flat_corners(hw);
                    crate::hienphim::place(hw, (rect.0, rect.1, rect.2, rect.3, s));
                }
            });
        });
        loop {
            cx.background_executor().timer(TICK).await;
            let stop = cx.update(|cx| {
                if cx.default_global::<Toast>().gen != gen {
                    return true;
                }
                let (x, y) = sys::cursor();
                let over = x >= rect.0 && x < rect.2 && y >= rect.1 && y < rect.3;
                let t = cx.default_global::<Toast>();
                for n in t.notes.iter_mut() {
                    n.1 = if over { LIFE } else { n.1.saturating_sub(TICK) };
                }
                let before = t.notes.len();
                t.notes.retain(|n| !n.1.is_zero());
                if t.notes.len() == before {
                    return false;
                }
                show(cx);
                true
            });
            if stop {
                break;
            }
        }
    })
    .detach();
}

struct Cards {
    notes: Vec<Note>,
}

impl Render for Cards {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &theme(cx).css;
        div().size_full().flex().flex_col().gap(px(GAP)).font_family(FONT_UI).children(self.notes.iter().enumerate().map(|(ix, n)| {
            let tone = match n.kind {
                Kind::Low => p.bad,
                Kind::Out => p.t3,
                _ => p.ok,
            };
            let key = n.key.clone();
            div()
                .w_full()
                .h(px(H))
                .flex()
                .items_center()
                .gap(px(10.))
                .p(px(10.))
                .rounded(px(18.))
                .bg(p.s2)
                .border_1()
                .border_color(p.line2)
                // bo đồng tâm: thẻ 18 = ô icon 8 + đệm 10
                .child(div().size(px(36.)).flex_none().rounded(px(8.)).bg(p.s3).flex().items_center().justify_center().child(synk_ui::icons::lin(n.icon, 18., tone)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).whitespace_nowrap().overflow_hidden().text_ellipsis().child(n.name.clone()))
                        .child(div().text_size(px(11.)).text_color(p.t2).whitespace_nowrap().overflow_hidden().text_ellipsis().child(n.text.clone()))
                        .when_some(n.pct, |d, v| {
                            d.child(div().mt(px(2.)).h(px(3.)).rounded(px(2.)).bg(p.s3).child(div().h_full().rounded(px(2.)).w(relative(v.min(100) as f32 / 100.)).bg(tone)))
                        }),
                )
                .when_some(n.pct, |d, v| d.child(div().flex_none().font_family(FONT_MONO).text_size(px(12.)).text_color(if n.kind == Kind::Low { p.bad } else { p.t1 }).child(format!("{v}%"))))
                .child(
                    div()
                        .id(("note-x", ix))
                        .flex_none()
                        .self_start()
                        .size(px(20.))
                        .rounded(px(10.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.))
                        .text_color(p.t3)
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.6))
                        .child("✕")
                        .on_click(move |_, _, cx| {
                            let key = key.clone();
                            cx.defer(move |cx| {
                                cx.default_global::<Toast>().notes.retain(|x| x.0.key != key);
                                show(cx);
                            });
                        }),
                )
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::{diff, push, Item, Kind, Note, State};

    fn item(key: &str) -> Item {
        Item { key: key.into(), icon: "mouse", name: key.into(), hello: "Đã kết nối".into() }
    }
    fn state(keys: &[&str], power: Option<(u8, bool)>) -> State {
        State { items: keys.iter().map(|k| item(k)).collect(), power: power.map(|(p, c)| ("viper".to_string(), Some(p), Some(c))).into_iter().collect(), warned: Vec::new() }
    }
    fn kinds(old: &State, mut new: State) -> Vec<Kind> {
        diff(old, &mut new).into_iter().map(|n| n.kind).collect()
    }

    #[test]
    fn plug_and_unplug() {
        let a = state(&["viper"], None);
        assert_eq!(kinds(&a, state(&["viper", "tp35"], None)), [Kind::In]);
        assert_eq!(kinds(&a, state(&[], None)), [Kind::Out]);
        assert!(kinds(&a, a.clone()).is_empty());
    }

    #[test]
    fn charging_and_low_battery_only_on_change() {
        let a = state(&["viper"], Some((64, false)));
        assert_eq!(kinds(&a, state(&["viper"], Some((64, true)))), [Kind::Charge]);
        assert_eq!(kinds(&a, state(&["viper"], Some((20, false)))), [Kind::Low]);
        let low = state(&["viper"], Some((15, false)));
        assert!(kinds(&low, state(&["viper"], Some((14, false)))).is_empty());
    }

    #[test]
    fn missed_read_keeps_the_old_value() {
        let a = state(&["viper"], Some((64, true)));
        let mut asleep = state(&["viper"], None);
        asleep.power = vec![("viper".into(), None, None)];
        assert!(diff(&a, &mut asleep).is_empty());
        assert_eq!(asleep.power, a.power);
    }

    #[test]
    fn failed_read_of_a_plugged_mouse_stays_quiet_and_charging_still_shows() {
        let dongle = state(&["viper"], Some((64, false)));
        let mut unread = state(&["viper"], None);
        assert!(diff(&dongle, &mut unread).is_empty());
        assert_eq!(kinds(&unread, state(&["viper"], Some((64, true)))), [Kind::Charge]);
        // never read at startup: the first good read is not news
        assert!(kinds(&state(&["viper"], None), state(&["viper"], Some((64, true)))).is_empty());
    }

    #[test]
    fn low_battery_is_said_once_until_it_recovers() {
        let mut now = state(&["viper"], Some((21, false)));
        let mut said = Vec::new();
        for p in [20, 21, 20, 25, 20] {
            let mut next = state(&["viper"], Some((p, false)));
            said.push(diff(&now, &mut next).len());
            now = next;
        }
        assert_eq!(said, [1, 0, 0, 0, 1]);
    }

    #[test]
    fn one_card_per_device_and_at_most_three() {
        let mut list = Vec::new();
        for key in ["a", "b", "a", "c", "d"] {
            push(&mut list, Note { key: key.into(), kind: Kind::In, icon: "mouse", name: key.into(), text: String::new(), pct: None });
        }
        assert_eq!(list.iter().map(|n| n.0.key.as_str()).collect::<Vec<_>>(), ["a", "c", "d"]);
    }
}
