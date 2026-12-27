//! Đưa mục đang chọn vào Thùng rác: kiểm tra + đo lại ở nền → hỏi → chuyển → bỏ khỏi cây (DiskMap.svelte).
//! Mọi luật an toàn nằm ở synk-core thungrac.rs; ở đây chỉ hỏi và cập nhật màn hình.

use super::*;
use synk_core::thungrac::{self, Ticket};
use synk_ui::widgets::dialog::{backdrop, Dialog};

#[derive(Clone)]
pub enum Del {
    /// đang kiểm tra; Esc = thôi
    Check(Arc<Ctl>),
    Ask(u32, Ticket),
    Moving,
}

/// Bấm nút thùng rác, chọn trong menu, hoặc phím Delete.
pub fn ask(cx: &mut App, n: u32) {
    set(cx, |d| d.menu = None);
    let d = dl(cx);
    let Some(t) = d.tree.clone() else { return };
    if d.del.is_some() || n == ROOT || t.inside(d.cur, n) {
        return; // đang bận, hoặc là thư mục đang đứng trong đó
    }
    let (gen, path, name) = (d.gen, t.path(n), t.name(n).to_string());
    let ctl = Arc::new(Ctl::default());
    d.del = Some(Del::Check(ctl.clone()));
    if t.is_dir(n) {
        hold(cx, format!("Đang kiểm tra {name}… (Esc để thôi)"));
    }
    let mine = ctl.clone();
    let (tx, rx) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(thungrac::prepare(&path, ctl));
    });
    cx.spawn(async move |cx| {
        let r = rx.recv().await.unwrap_or_else(|_| Err("Lỗi khi kiểm tra".into()));
        cx.update(|cx| {
            let d = dl(cx);
            // đã thôi, hoặc đã quét lại / về màn chọn ổ
            if d.gen != gen || !matches!(&d.del, Some(Del::Check(c)) if Arc::ptr_eq(c, &mine)) {
                return;
            }
            match r {
                Ok(t) => set(cx, |d| {
                    d.msg.clear();
                    d.del = Some(Del::Ask(n, t));
                }),
                Err(e) => {
                    d.del = None;
                    warn(cx, e);
                }
            }
        });
    })
    .detach();
}

/// Esc lúc đang kiểm tra. `true` = có gì để thôi.
pub fn cancel(d: &mut Dl) -> bool {
    match &d.del {
        Some(Del::Check(c)) => {
            c.stop();
            d.del = None;
            d.msg.clear();
            true
        }
        _ => false,
    }
}

fn go(cx: &mut App, n: u32, k: Ticket) {
    let d = dl(cx);
    let Some(t) = d.tree.clone() else { return };
    // số thứ tự trong cây phải vẫn chỉ đúng mục vừa hỏi
    if !t.path(n).eq_ignore_ascii_case(&k.path) {
        d.del = None;
        return;
    }
    let gen = d.gen;
    d.del = Some(Del::Moving);
    let name = t.name(n).to_string();
    hold(cx, format!("Đang chuyển {name} vào Thùng rác…"));
    let (tx, rx) = async_channel::bounded(1);
    let size = k.bytes;
    std::thread::spawn(move || {
        let r = thungrac::to_bin(&k).map(|()| {
            // cây có thể vài trăm MB: chép và sửa ở đây, không ở luồng giao diện
            let mut t = Arc::unwrap_or_clone(t);
            t.remove(n);
            Arc::new(t)
        });
        let _ = tx.send_blocking(r);
    });
    cx.spawn(async move |cx| {
        let r = rx.recv().await.unwrap_or_else(|_| Err("Lỗi khi chuyển vào Thùng rác".into()));
        cx.update(|cx| {
            dl(cx).del = None;
            match r {
                Ok(t) => {
                    crate::log(format!("dung luong: vao thung rac {}", size_of(size)));
                    if dl(cx).gen == gen {
                        gone(dl(cx), t, n);
                        if dl(cx).q.active() {
                            query(cx, |_| {});
                        }
                    }
                    let again = if dl(cx).gen == gen || dl(cx).stage == Stage::Home { "" } else { ". Lượt quét mới có thể còn hiện mục này" };
                    say(cx, format!("Đã chuyển {name} vào Thùng rác{again}"));
                }
                Err(e) => warn(cx, e),
            }
        });
    })
    .detach();
}

/// Thay cây mới (đã bỏ `n`) và buông mọi thứ tính từ cây cũ.
fn gone(d: &mut Dl, t: Arc<Tree>, n: u32) {
    let up = t.up(n).unwrap_or(ROOT);
    if t.inside(d.cur, n) {
        show(d, up);
    }
    d.back.retain(|k| !t.inside(*k, n));
    d.fwd.retain(|k| !t.inside(*k, n));
    // bỏ bước lùi / tiến dẫn về đúng chỗ đang đứng
    for v in [&mut d.back, &mut d.fwd] {
        v.dedup();
        if v.last() == Some(&d.cur) {
            v.pop();
        }
    }
    d.sel = d.sel.filter(|k| !t.inside(*k, n));
    d.menu = None;
    d.hint = None;
    d.lit = None;
    d.pinned = None;
    d.big = None;
    d.report = None;
    d.tiles = None;
    d.rev += 1;
    d.tree = Some(t);
}

pub fn dialog(window: &Window, cx: &mut App) -> Option<Div> {
    let Some(Del::Ask(n, k)) = cx.try_global::<Dl>()?.del.clone() else {
        return None;
    };
    let w = (f32::from(window.viewport_size().width) - 32.).min(420.);
    let mut body = String::from("Khôi phục được từ Thùng rác. Ổ chỉ trống thêm sau khi bạn dọn Thùng rác.");
    if k.cloud {
        body.push_str("\nMục này nằm trong OneDrive: nó sẽ mất trên cả các máy khác và trên web.");
    }
    let what = if k.dir { format!("Thư mục · {} · {} file", size_of(k.bytes), count(k.files as u64)) } else { format!("File · {}", size_of(k.bytes)) };
    let dg = Dialog::new("Chuyển vào Thùng rác?").list([k.path.clone(), what]).body(body).ok("Chuyển vào Thùng rác").danger(true).width(w).on_pick(move |id, _, cx| {
        // bấm đúp nút: lần hai không còn hộp nào để trả lời
        if !matches!(dl(cx).del, Some(Del::Ask(..))) {
            return;
        }
        if id == "ok" {
            go(cx, n, k.clone());
        } else {
            dl(cx).del = None;
        }
        crate::chinh::redraw(cx);
    });
    Some(div().absolute().inset_0().child(backdrop().child(dg)))
}
