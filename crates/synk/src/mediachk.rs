//! 1.0.8 — dải "media Premiere ngoài ổ" trên thẻ ổ (web media.svelte.ts).
//! Cắm ổ → quét ngầm .prproj sửa trong 14 ngày (synk_core::media::mc_scan); rút ổ → xoá kết quả.
//! Bấm "Xem & gom" → hộp thoại liệt kê file ngoài ổ → chép hết vào <thư mục dự án>\_media-ngoai\ (không sửa .prproj).
use gpui_kit::*;
use synk_core::media::{self, Job, Proj};
use synk_ui::screens::home::Media;

use crate::sys::log;

#[derive(Default)]
pub struct Mc {
    letter: Option<char>,
    scanning: bool,
    collecting: bool,
    projects: Vec<Proj>,
    collected: usize,
    pub err: String,
    /// lần quét: kết quả của lần cũ (đã rút / đổi ổ) thì bỏ
    gen: u64,
}
impl Global for Mc {}

/// gọi mỗi lần vẽ Trang chủ với ổ đang theo dõi; đổi ổ → quét lại
pub fn track(cx: &mut App, letter: Option<char>) {
    let m = cx.default_global::<Mc>();
    if m.letter == letter {
        return;
    }
    m.letter = letter;
    m.projects.clear();
    m.collected = 0;
    m.err.clear();
    m.gen += 1;
    m.scanning = false;
    if let Some(l) = letter {
        scan(cx, l);
    }
}

fn scan(cx: &mut App, l: char) {
    let m = cx.default_global::<Mc>();
    m.scanning = true;
    let gen = m.gen;
    let t = cx.background_spawn(async move { media::mc_scan(l.to_string(), 14) });
    cx.spawn(async move |cx| {
        let r = t.await;
        cx.update(|cx| {
            let m = cx.default_global::<Mc>();
            if m.gen != gen {
                return;
            }
            m.scanning = false;
            match r {
                Ok(s) => {
                    log(format!("media: quet {} du an, {} co file ngoai o", s.scanned, s.projects.len()));
                    m.projects = s.projects;
                }
                Err(e) => {
                    log(format!("media: loi quet {e}"));
                    m.err = e;
                }
            }
            crate::chinh::redraw(cx);
        });
    })
    .detach();
}

fn out_files(m: &Mc) -> Vec<(&Proj, &media::MFile)> {
    m.projects.iter().flat_map(|p| p.files.iter().filter(|f| f.state == "out").map(move |f| (p, f))).collect()
}

pub fn fsz(b: u64) -> String {
    if b == 0 {
        "0 MB".into()
    } else if b >= 1_000_000_000 {
        format!("{:.1} GB", b as f64 / 1e9).replace('.', ",")
    } else if b >= 1_000_000 {
        format!("{} MB", (b as f64 / 1e6).round())
    } else {
        format!("{} KB", ((b as f64 / 1e3).round()).max(1.))
    }
}

/// trạng thái cho dải media trên thẻ ổ
pub fn home_media(cx: &App) -> Media {
    let Some(m) = cx.try_global::<Mc>() else { return Media::None };
    if m.scanning || m.collecting {
        return Media::Scanning;
    }
    let out = out_files(m);
    if !out.is_empty() {
        let np = m.projects.iter().filter(|p| p.files.iter().any(|f| f.state == "out")).count();
        let sz: u64 = out.iter().map(|(_, f)| f.size).sum();
        return Media::Out(np, out.len(), fsz(sz).into());
    }
    if m.collected > 0 {
        return Media::Collected(m.collected);
    }
    Media::None
}

/// (tiêu đề, danh sách dòng, tổng dung lượng) cho hộp thoại "Xem & gom"
pub fn dialog_data(cx: &App) -> Option<(String, Vec<String>, String)> {
    let m = cx.try_global::<Mc>()?;
    let out = out_files(m);
    if out.is_empty() {
        return None;
    }
    let sz: u64 = out.iter().map(|(_, f)| f.size).sum();
    let list = out
        .iter()
        .map(|(p, f)| {
            let name = f.path.rsplit('\\').next().unwrap_or(&f.path);
            format!("{name} · {} → {}", fsz(f.size), p.name)
        })
        .collect();
    Some((format!("Gom {} file ngoài ổ vào dự án?", out.len()), list, fsz(sz)))
}

/// chép mọi file ngoài ổ vào <thư mục dự án>\_media-ngoai\
pub fn collect_all(cx: &mut App) {
    let m = cx.default_global::<Mc>();
    if m.collecting {
        return;
    }
    let jobs: Vec<Job> = out_files(m).iter().map(|(p, f)| Job { project: p.path.clone(), file: f.path.clone() }).collect();
    if jobs.is_empty() {
        return;
    }
    m.collecting = true;
    let gen = m.gen;
    let n = jobs.len();
    log(format!("media: gom {n} file"));
    let t = cx.background_spawn(async move { media::mc_collect(jobs) });
    cx.spawn(async move |cx| {
        let r = t.await;
        cx.update(|cx| {
            let m = cx.default_global::<Mc>();
            if m.gen != gen {
                return;
            }
            m.collecting = false;
            match r {
                Ok(_) => {
                    for p in &mut m.projects {
                        for f in &mut p.files {
                            if f.state == "out" {
                                f.state = "copied";
                            }
                        }
                    }
                    m.collected = n;
                    log(format!("media: da gom {n} file"));
                }
                Err(e) => {
                    log(format!("media: loi gom {e}"));
                    m.err = e;
                }
            }
            crate::chinh::redraw(cx);
        });
    })
    .detach();
    crate::chinh::redraw(cx);
}
