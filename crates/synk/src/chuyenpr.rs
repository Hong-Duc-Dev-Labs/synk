//! Tab Premiere (1.0.7) — chuyển project Premiere `.prproj` giữa Pr 2022 và Pr 2026, tích hợp lõi PrDown
//! (`crates/prproj-core`, chép từ `DỰ ÁN CLAUDE\PrDown` 0.0.2 + thêm chế độ "tìm media trong thư mục").
//!
//! Luồng giống PrDown: chọn / kéo thả 1 file → đọc phiên bản → chọn chiều + cách sửa đường dẫn media →
//! xem trước (chạy thử trong bộ nhớ, chưa ghi gì) → Chuyển → file mới `<tên> (Pr2022).prproj` cạnh file gốc
//! (hoặc thư mục đã chọn). File gốc không bao giờ bị sửa / ghi đè; bản chuyển không qua tự kiểm tra thì không ghi.
//! Đọc / chạy thử / ghi đều ở luồng nền; kết quả cũ (người dùng đã đổi tuỳ chọn) bị bỏ nhờ số thế hệ `gen`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use prproj_core::info::{PR2022_PROJECT_VERSION, PR2026_PROJECT_VERSION};
use prproj_core::{ConvertOptions, ConvertReport, Lang, Localized, ProjectInfo, RelinkMode, Target};
use synk_ui::icons::icon;
use synk_ui::theme::{alpha, theme, Palette, FONT_MONO};
use synk_ui::widgets::controls::{Btn, Pill, Tone};

use crate::sys::log;

const L: Lang = Lang::Vi;
/// màu chữ "Pr" của Adobe Premiere (nền tím đậm, chữ tím nhạt) — như ô Pr ở Trang chủ
const PR_BG: u32 = 0x2a1a4a;
const PR_FG: u32 = 0xc8a6ff;
/// số file media thiếu hiện ra trước khi gộp "… và N file khác"
const MISSING_SHOWN: usize = 5;
/// giới hạn số file khi dò thư mục media (ổ cả triệu file thì dừng, báo)
const INDEX_MAX: usize = 300_000;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Rl {
    Off,
    #[default]
    Auto,
    Folder,
}

struct Loaded {
    path: PathBuf,
    xml: Arc<String>,
    info: ProjectInfo,
}

#[derive(Default)]
enum Stage {
    #[default]
    Empty,
    Reading(PathBuf),
    Failed(String),
    Ready(Loaded),
}

#[derive(Default)]
enum Outcome {
    #[default]
    None,
    Running,
    Done { dest: PathBuf, report: ConvertReport },
    Failed(String),
}

#[derive(Default)]
pub struct Pr {
    stage: Stage,
    target: Option<Target>,
    rl: Rl,
    /// thư mục media đã chọn + bảng tên file (chế độ Folder)
    folder: Option<(PathBuf, Arc<HashMap<String, String>>, bool)>,
    indexing: bool,
    preview: Option<Result<ConvertReport, String>>,
    out_dir: Option<PathBuf>,
    outcome: Outcome,
    /// đổi file / tuỳ chọn → tăng; kết quả nền mang số cũ thì bỏ
    gen: u64,
    /// file đã chuyển trong phiên (mới nhất đầu): (file mới, từ → sang)
    recent: Vec<(PathBuf, String)>,
}
impl Global for Pr {}

fn redraw(cx: &mut App) {
    crate::chinh::redraw(cx);
}

fn pr(cx: &mut App) -> &mut Pr {
    cx.default_global::<Pr>()
}

pub fn is_prproj(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("prproj"))
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

fn target_name(t: Target) -> &'static str {
    match t {
        Target::Pr2022 => "Pr 2022",
        Target::Pr2026 => "Pr 2026",
    }
}

fn allowed(info: &ProjectInfo, t: Target) -> bool {
    match t {
        Target::Pr2022 => info.project_version > PR2022_PROJECT_VERSION,
        Target::Pr2026 => info.project_version < PR2026_PROJECT_VERSION,
    }
}

fn mode(st: &Pr) -> RelinkMode {
    match st.rl {
        Rl::Off => RelinkMode::Off,
        Rl::Auto => RelinkMode::Auto,
        Rl::Folder => match &st.folder {
            Some((_, m, _)) => RelinkMode::Index(m.clone()),
            None => RelinkMode::Auto,
        },
    }
}

// ------------------------------------------------------------------ hành động

/// Chọn file bằng hộp thoại Windows.
pub fn choose_file(cx: &mut App) {
    let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Chọn file Premiere .prproj".into()) });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = rx.await {
            if let Some(p) = paths.into_iter().next() {
                cx.update(|cx| load(cx, p));
            }
        }
    })
    .detach();
}

/// Kéo thả vào cửa sổ chính: lấy file .prproj đầu tiên. Trả true nếu có file .prproj.
pub fn drop_paths(cx: &mut App, paths: &[PathBuf]) -> bool {
    match paths.iter().find(|p| is_prproj(p)) {
        Some(p) => {
            load(cx, p.clone());
            true
        }
        None => false,
    }
}

pub fn load(cx: &mut App, path: PathBuf) {
    log(format!("premiere: mo {}", path.display()));
    let st = pr(cx);
    st.gen += 1;
    let g = st.gen;
    st.preview = None;
    st.outcome = Outcome::None;
    if !is_prproj(&path) {
        st.stage = Stage::Failed(format!("{} không phải file .prproj.", file_name(&path)));
        redraw(cx);
        return;
    }
    st.stage = Stage::Reading(path.clone());
    redraw(cx);
    let p2 = path.clone();
    let task = cx.background_spawn(async move {
        let xml = prproj_core::io::read_xml(&p2)?;
        let info = prproj_core::inspect(&xml)?;
        Ok::<_, prproj_core::Error>((Arc::new(xml), info))
    });
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| {
            let st = pr(cx);
            if st.gen != g {
                return;
            }
            match r {
                Ok((xml, info)) => {
                    st.target = Some(Target::default_for(&info));
                    st.stage = Stage::Ready(Loaded { path, xml, info });
                    refresh_preview(cx);
                }
                Err(e) => st.stage = Stage::Failed(e.text(L)),
            }
            redraw(cx);
        });
    })
    .detach();
}

/// Chạy thử trong bộ nhớ với tuỳ chọn hiện tại (số media sẽ sửa + tự kiểm tra), chưa ghi gì.
fn refresh_preview(cx: &mut App) {
    let st = pr(cx);
    st.gen += 1;
    let g = st.gen;
    st.preview = None;
    st.outcome = Outcome::None;
    let Stage::Ready(l) = &st.stage else { return };
    let (xml, dir) = (l.xml.clone(), l.path.parent().map(Path::to_path_buf).unwrap_or_default());
    let mut opts = ConvertOptions::new(st.target.unwrap_or(Target::Pr2022));
    opts.relink = mode(st);
    let task = cx.background_spawn(async move { prproj_core::convert(&xml, &dir, &opts).map(|(_, r)| r).map_err(|e| e.text(L)) });
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| {
            let st = pr(cx);
            if st.gen == g {
                st.preview = Some(r);
                redraw(cx);
            }
        });
    })
    .detach();
    redraw(cx);
}

fn set_target(cx: &mut App, t: Target) {
    if pr(cx).target != Some(t) {
        pr(cx).target = Some(t);
        refresh_preview(cx);
    }
}

fn set_rl(cx: &mut App, rl: Rl) {
    if rl == Rl::Folder && pr(cx).folder.is_none() {
        pick_media_dir(cx);
        return;
    }
    if pr(cx).rl != rl {
        pr(cx).rl = rl;
        refresh_preview(cx);
    }
}

/// Chọn thư mục đang chứa media → dò tên file (nền) → chế độ "Tìm trong thư mục".
fn pick_media_dir(cx: &mut App) {
    let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Chọn thư mục đang chứa media".into()) });
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = rx.await else { return };
        let Some(dir) = paths.into_iter().next() else { return };
        cx.update(|cx| {
            pr(cx).indexing = true;
            redraw(cx);
        });
        let d2 = dir.clone();
        let (map, cut) = cx.background_spawn(async move { prproj_core::relink::index_dir(&d2, INDEX_MAX) }).await;
        cx.update(|cx| {
            log(format!("premiere: do thu muc media {} → {} file{}", dir.display(), map.len(), if cut { " (cat)" } else { "" }));
            let st = pr(cx);
            st.indexing = false;
            st.folder = Some((dir, Arc::new(map), cut));
            st.rl = Rl::Folder;
            refresh_preview(cx);
        });
    })
    .detach();
}

fn pick_out_dir(cx: &mut App) {
    let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Chọn thư mục lưu file đã chuyển".into()) });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = rx.await {
            if let Some(d) = paths.into_iter().next() {
                cx.update(|cx| {
                    pr(cx).out_dir = Some(d);
                    pr(cx).outcome = Outcome::None;
                    redraw(cx);
                });
            }
        }
    })
    .detach();
}

fn can_convert(st: &Pr) -> bool {
    let Stage::Ready(l) = &st.stage else { return false };
    st.target.is_some_and(|t| allowed(&l.info, t))
        && !matches!(st.outcome, Outcome::Running)
        && matches!(&st.preview, Some(Ok(r)) if r.check.blocking_problems().is_empty())
}

fn convert(cx: &mut App) {
    let st = pr(cx);
    if !can_convert(st) {
        return;
    }
    let Stage::Ready(l) = &st.stage else { return };
    let path = l.path.clone();
    let from = l.info.release.text(L);
    let t = st.target.unwrap_or(Target::Pr2022);
    let mut opts = ConvertOptions::new(t);
    opts.relink = mode(st);
    let out = st.out_dir.clone();
    st.outcome = Outcome::Running;
    let g = st.gen;
    redraw(cx);
    let task = cx.background_spawn(async move {
        if let Some(d) = out.as_deref().filter(|d| !d.is_dir()) {
            return Err(format!("Thư mục lưu không còn: {} — chọn thư mục khác.", d.display()));
        }
        prproj_core::convert_file(&path, out.as_deref(), &opts).map_err(|e| e.text(L))
    });
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| {
            let st = pr(cx);
            if st.gen != g {
                return;
            }
            st.outcome = match r {
                Ok((dest, report)) => {
                    log(format!("premiere: da ghi {}", dest.display()));
                    st.recent.insert(0, (dest.clone(), format!("{from} → {}", target_name(t))));
                    st.recent.truncate(6);
                    Outcome::Done { dest, report }
                }
                Err(e) => {
                    log(format!("premiere: chuyen loi: {e}"));
                    Outcome::Failed(e)
                }
            };
            redraw(cx);
        });
    })
    .detach();
}

fn reveal(p: &Path) {
    let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", p.display())).spawn();
}

fn clear(cx: &mut App) {
    let st = pr(cx);
    st.gen += 1;
    st.stage = Stage::Empty;
    st.preview = None;
    st.outcome = Outcome::None;
    redraw(cx);
}

// ------------------------------------------------------------------ chữ

fn version_line(info: &ProjectInfo) -> String {
    let mut parts = vec![format!("Project Version {}", info.project_version)];
    if let Some(m) = info.modified_build() {
        parts.push(format!("lưu bằng {m}"));
    }
    if let Some(c) = info.created.as_deref().and_then(|s| s.split(" - ").next()) {
        parts.push(format!("tạo bằng {c}"));
    }
    parts.join(" · ")
}

fn media_summary(r: &ConvertReport, done: bool) -> String {
    let m = &r.relink;
    if m.total == 0 {
        return "Không có đường dẫn media nào trong file".into();
    }
    format!(
        "{} đường dẫn · {} {} · {} có sẵn · {} không tìm thấy",
        m.total,
        m.changed.len(),
        if done { "đã sửa" } else { "sẽ sửa" },
        m.found,
        m.missing.len()
    )
}

fn check_summary(r: &ConvertReport) -> String {
    let c = &r.check;
    format!(
        "XML {} · tham chiếu hỏng {} · thẻ quá mới {} · chain âm thanh thiếu trường {}",
        if c.xml_error.is_none() { "ổn" } else { "hỏng" },
        c.dangling_refs,
        c.over_pr2022,
        c.incomplete_chains
    )
}

/// mô tả ngắn việc sẽ làm theo chiều đổi
fn plan_text(info: &ProjectInfo, t: Target) -> String {
    let v = info.project_version;
    match t {
        Target::Pr2022 if v >= 44 => "Hạ số phiên bản, bỏ thẻ Pr 2022 không hiểu, điền thiết lập trống + chain âm thanh — cách sửa đã thử bằng Premiere 22.2 thật.".into(),
        Target::Pr2022 => "Pr 2023–2025: chỉ cần hạ số phiên bản project về 40.".into(),
        Target::Pr2026 => "Pr 2026 tự nâng cấp khi mở — S.ynk chỉ chép ra file mới và sửa đường dẫn media.".into(),
    }
}

// ------------------------------------------------------------------ dựng giao diện

/// `.card`: nền s2, viền line, bo 18, đệm 14 × 16 (như tab Chụp)
fn card(p: &Palette) -> Div {
    div().flex().flex_col().px(px(16.)).py(px(14.)).rounded(px(18.)).bg(p.s2).border_1().border_color(p.line)
}

fn sec_title(p: &Palette, t: &str) -> Div {
    div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(t.to_string())
}

fn small(p: &Palette, t: impl Into<SharedString>) -> Div {
    div().text_size(px(10.5)).line_height(px(15.)).text_color(p.t3).child(t.into())
}

fn mono(p: &Palette, t: impl Into<SharedString>, c: Rgba) -> Div {
    let _ = p;
    div().font_family(FONT_MONO).text_size(px(10.5)).line_height(px(15.)).text_color(c).overflow_hidden().whitespace_nowrap().text_ellipsis().child(t.into())
}

/// ô "Pr" 38 × 38 kiểu biểu tượng Adobe
fn pr_badge(size: f32) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .rounded(px(size * 0.24))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(PR_BG))
        .border_1()
        .border_color(alpha(rgb(PR_FG), 0.35))
        .text_size(px(size * 0.42))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(PR_FG))
        .child("Pr")
}

/// nhóm chọn 1 có nút khoá (kiểu `.seg`, chữ UI 11/600) — `items`: (nhãn, bật được)
fn seg(p: &Palette, id: &'static str, items: &[(&str, bool)], on: usize, pick: impl Fn(usize, &mut App) + 'static) -> Stateful<Div> {
    let pick = std::rc::Rc::new(pick);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(2.))
        .h(px(30.))
        .p(px(3.))
        .border_1()
        .border_color(p.line)
        .rounded(px(999.))
        .bg(p.s1)
        .children(items.iter().enumerate().map(|(i, (t, en))| {
            let sel = i == on;
            let en = *en;
            let f = pick.clone();
            div()
                .id((id, i))
                .flex()
                .items_center()
                .h(px(22.))
                .px(px(11.))
                .rounded(px(999.))
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if sel { p.t1 } else { p.t3 })
                .when(sel, |d| d.bg(p.s3))
                .when(!en, |d| d.opacity(0.35))
                .when(en && !sel, |d| d.cursor_pointer().hover(|s| s.text_color(p.t1)).on_click(move |_, _, cx| f(i, cx)))
                .child(t.to_string())
        }))
}

/// vùng thả file khi chưa có file
fn drop_zone(p: &Palette, reading: Option<&Path>) -> Stateful<Div> {
    let (ok, ok_bg) = (p.ok, alpha(p.ok, 0.06));
    div()
        .id("pr-drop")
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .py(px(34.))
        .rounded(px(14.))
        .bg(p.s1)
        .border_1()
        .border_color(p.line2)
        .drag_over::<ExternalPaths>(move |s, _, _, _| s.border_color(ok).bg(ok_bg))
        .child(div().size(px(46.)).rounded(px(12.)).flex().items_center().justify_center().bg(p.s3).child(icon("cp-upload", 22., p.t2)))
        .child(match reading {
            Some(r) => div().text_size(px(13.)).text_color(p.t2).child(format!("Đang đọc {}…", file_name(r))),
            None => div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Kéo file .prproj vào đây"),
        })
        .when(reading.is_none(), |d| {
            d.child(small(p, "hoặc"))
                .child(Btn::new("pr-choose", "Chọn file…").pri().on_click(|_, _, cx| choose_file(cx)))
                .child(small(p, "Thả vào bất kỳ đâu trong cửa sổ S.ynk cũng được · file gốc không bị sửa"))
        })
}

fn err_box(p: &Palette, title: &str, body: String) -> Div {
    div()
        .flex()
        .gap(px(10.))
        .p(px(12.))
        .rounded(px(12.))
        .bg(alpha(p.bad, 0.08))
        .border_1()
        .border_color(alpha(p.bad, 0.3))
        .child(div().mt(px(4.)).size(px(8.)).flex_none().rounded(px(4.)).bg(p.bad))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(p.bad).child(title.to_string()))
                .child(div().text_size(px(11.)).line_height(px(16.)).text_color(p.t2).child(body)),
        )
}

fn missing_lines(p: &Palette, r: &ConvertReport) -> Vec<Div> {
    let m = &r.relink.missing;
    let mut v: Vec<Div> = m.iter().take(MISSING_SHOWN).map(|x| mono(p, format!("không thấy: {x}"), p.warn)).collect();
    if m.len() > MISSING_SHOWN {
        v.push(small(p, format!("… và {} file khác", m.len() - MISSING_SHOWN)));
    }
    v
}

pub fn pane(window: &Window, cx: &App) -> Div {
    let p = &theme(cx).css;
    let Some(st) = cx.try_global::<Pr>() else { return empty_pane(p, None) };
    let wide = f32::from(window.viewport_size().width) > 860.;

    let Stage::Ready(l) = &st.stage else {
        return match &st.stage {
            Stage::Reading(r) => empty_pane(p, Some(r)),
            Stage::Failed(e) => empty_pane(p, None).child(err_box(p, "Không mở được file", e.clone())),
            _ => empty_pane(p, None).children(recent_card(p, st)),
        };
    };
    let t = st.target.unwrap_or(Target::Pr2022);
    let folder = l.path.parent().map(|x| x.display().to_string()).unwrap_or_default();

    // ============ thẻ file
    let file_card = card(p).gap(px(12.)).child(
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(pr_badge(38.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).overflow_hidden().whitespace_nowrap().text_ellipsis().child(file_name(&l.path)))
                    .child(mono(p, folder, p.t3)),
            )
            .child(Pill::new(if matches!(l.info.release, prproj_core::PrRelease::Unknown(_)) { Tone::Warn } else { Tone::Ok }, l.info.release.text(L)))
            .child(Btn::new("pr-other", "Chọn file khác…").on_click(|_, _, cx| choose_file(cx)))
            .child(Btn::new("pr-close", "Đóng").ghost().on_click(|_, _, cx| clear(cx))),
    )
    .child(small(p, version_line(&l.info)));

    // ============ thẻ tuỳ chọn
    let targets = [Target::Pr2022, Target::Pr2026];
    let tseg = seg(
        p,
        "pr-target",
        &[("Pr 2022", allowed(&l.info, Target::Pr2022)), ("Pr 2026", allowed(&l.info, Target::Pr2026))],
        targets.iter().position(|x| *x == t).unwrap_or(0),
        move |i, cx| set_target(cx, targets[i]),
    );
    let rl_on = match st.rl {
        Rl::Off => 0,
        Rl::Auto => 1,
        Rl::Folder => 2,
    };
    let rseg = seg(p, "pr-relink", &[("Giữ nguyên", true), ("Tìm cạnh file", true), ("Tìm trong thư mục…", true)], rl_on, |i, cx| {
        set_rl(cx, [Rl::Off, Rl::Auto, Rl::Folder][i])
    });
    let rl_desc: Div = match st.rl {
        Rl::Off => small(p, "Không đổi đường dẫn nào — mở bằng máy có media ở đúng chỗ cũ."),
        Rl::Auto => small(p, "Media không còn ở chỗ cũ → tìm file cùng tên trong thư mục chứa .prproj."),
        Rl::Folder => match (&st.folder, st.indexing) {
            (_, true) => small(p, "Đang dò tên file trong thư mục…"),
            (Some((d, m, cut)), _) => div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon("cp-folder", 14., p.t2))
                .child(div().flex_1().min_w_0().child(mono(p, d.display().to_string(), p.t2)))
                .child(small(p, format!("{} file{}", m.len(), if *cut { " (dừng ở giới hạn)" } else { "" })))
                .child(Btn::new("pr-redir", "Đổi…").ghost().on_click(|_, _, cx| pick_media_dir(cx))),
            (None, _) => small(p, "Chọn thư mục đang chứa media — S.ynk tìm theo tên file, kể cả thư mục con."),
        },
    };
    let preview: Div = match &st.preview {
        None => small(p, "Đang chạy thử…"),
        Some(Err(e)) => err_box(p, "Chạy thử lỗi", e.clone()),
        Some(Ok(r)) => {
            let probs = r.check.blocking_problems();
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(div().flex().items_center().gap(px(6.)).child(div().text_size(px(11.)).text_color(p.t2).child("Media")).child(mono(p, media_summary(r, false), p.t1)))
                .children(missing_lines(p, r))
                .when(!probs.is_empty(), |d| {
                    d.child(err_box(p, "Không chuyển được file này", format!("Bản chuyển thử không qua tự kiểm tra: {}", prproj_core::lang::join_problems(&probs, L))))
                })
        }
    };
    let opts = card(p)
        .gap(px(12.))
        .flex_1()
        .min_w_0()
        .child(sec_title(p, "Chuyển sang"))
        .child(div().flex().items_center().gap(px(10.)).child(tseg))
        .child(small(p, plan_text(&l.info, t)))
        .child(div().h(px(1.)).bg(p.line))
        .child(sec_title(p, "Đường dẫn media"))
        .child(div().flex().child(rseg))
        .child(rl_desc)
        .child(preview);

    // ============ thẻ lưu + nút Chuyển
    let dest = prproj_core::io::output_path(&l.path, st.out_dir.as_deref(), t.label());
    let running = matches!(st.outcome, Outcome::Running);
    let save = card(p)
        .gap(px(12.))
        .when(wide, |d| d.w(px(330.)).flex_none())
        .child(sec_title(p, "Lưu file mới"))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon("cp-folder", 14., p.t2))
                .child(div().flex_1().min_w_0().child(match &st.out_dir {
                    Some(d) => mono(p, d.display().to_string(), p.t2),
                    None => div().text_size(px(11.)).text_color(p.t2).child("Cạnh file gốc"),
                }))
                .when(st.out_dir.is_some(), |d| {
                    d.child(Btn::new("pr-out-reset", "Cạnh file gốc").ghost().on_click(|_, _, cx| {
                        pr(cx).out_dir = None;
                        redraw(cx);
                    }))
                })
                .child(Btn::new("pr-out", "Đổi…").on_click(|_, _, cx| pick_out_dir(cx))),
        )
        .child(div().flex().flex_col().gap(px(2.)).child(small(p, "Tên file")).child(mono(p, file_name(&dest), p.t1)))
        .child(small(p, "Không bao giờ ghi đè: trùng tên thì thêm _2, _3…"))
        .child(div().flex_1())
        .child(
            Btn::new("pr-go", if running { "Đang chuyển…".to_string() } else { format!("Chuyển sang {}", target_name(t)) })
                .pri()
                .wide()
                .disabled(!can_convert(st))
                .on_click(|_, _, cx| convert(cx)),
        );

    let row = div().flex().gap(px(14.)).when(!wide, |d| d.flex_col()).child(opts).child(save);

    // ============ kết quả
    let result: Option<Div> = match &st.outcome {
        Outcome::None | Outcome::Running => None,
        Outcome::Failed(e) => Some(err_box(p, "Chưa ghi file", e.clone())),
        Outcome::Done { dest, report } => {
            let d2 = dest.clone();
            Some(
                card(p)
                    .gap(px(10.))
                    .border_color(alpha(p.ok, 0.35))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(div().size(px(38.)).flex_none().rounded(px(10.)).flex().items_center().justify_center().bg(alpha(p.ok, 0.12)).child(icon("cp-check", 20., p.ok)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Đã ghi file mới"))
                                    .child(mono(p, file_name(dest), p.t2)),
                            )
                            .child(Btn::new("pr-reveal", "Mở thư mục").on_click(move |_, _, _| reveal(&d2))),
                    )
                    .child(div().flex().flex_col().gap(px(3.)).children(report.steps.iter().map(|s| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(div().flex_1().text_size(px(11.)).text_color(p.t2).child(s.step.text(L)))
                            .child(div().font_family(FONT_MONO).text_size(px(11.)).text_color(if s.changes > 0 { p.t1 } else { p.t3 }).child(s.changes.to_string()))
                    })))
                    .child(div().h(px(1.)).bg(p.line))
                    .child(mono(p, format!("Media: {}", media_summary(report, true)), p.t2))
                    .children(missing_lines(p, report))
                    .child(mono(p, format!("Tự kiểm tra: {}", check_summary(report)), p.t2))
                    .children(report.notes.iter().map(|n| small(p, n.text(L)))),
            )
        }
    };

    div().flex().flex_col().gap(px(14.)).child(file_card).child(row).children(result).children(recent_card(p, st))
}

/// Chưa có file: thẻ giới thiệu + vùng thả.
fn empty_pane(p: &Palette, reading: Option<&Path>) -> Div {
    let intro = card(p)
        .gap(px(14.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(pr_badge(38.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Chuyển project Premiere"))
                        .child(div().text_size(px(10.)).text_color(p.t3).child("Mở file Pr 2026 / 2025 trên Pr 2022 và ngược lại · lõi PrDown")),
                ),
        )
        .child(drop_zone(p, reading))
        .child(
            div()
                .flex()
                .gap(px(8.))
                .children([
                    ("Pr 2026 / 2025 → Pr 2022", "Hạ phiên bản + sửa các thẻ Pr 2022 không đọc được — đã thử bằng Premiere 22.2 thật."),
                    ("Pr 2022 → Pr 2026", "Chép ra file mới, sửa đường dẫn media; Pr 2026 tự nâng cấp khi mở."),
                    ("Media không offline", "Tự tìm media cùng tên cạnh .prproj hoặc trong thư mục bạn chọn."),
                ]
                .into_iter()
                .map(|(h, b)| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .p(px(12.))
                        .rounded(px(12.))
                        .bg(p.s1)
                        .border_1()
                        .border_color(p.line)
                        .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(h))
                        .child(div().text_size(px(10.)).line_height(px(14.5)).text_color(p.t3).child(b))
                })),
        );
    div().flex().flex_col().gap(px(14.)).child(intro)
}

/// File đã chuyển trong phiên này.
fn recent_card(p: &Palette, st: &Pr) -> Option<Div> {
    if st.recent.is_empty() {
        return None;
    }
    Some(
        card(p)
            .gap(px(6.))
            .child(div().flex().items_center().child(sec_title(p, "Đã chuyển trong phiên này")).child(div().flex_1()).child(small(p, format!("{} file", st.recent.len()))))
            .children(st.recent.iter().enumerate().map(|(i, (f, how))| {
                let f2 = f.clone();
                div()
                    .id(("pr-recent", i))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .py(px(5.))
                    .px(px(8.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.s3))
                    .on_click(move |_, _, _| reveal(&f2))
                    .child(pr_badge(22.))
                    .child(div().flex_1().min_w_0().child(mono(p, file_name(f), p.t1)))
                    .child(small(p, how.clone()))
            })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn prproj_ext_any_case() {
        assert!(is_prproj(Path::new(r"C:\a\b.PRPROJ")));
        assert!(!is_prproj(Path::new(r"C:\a\b.prproj.bak")));
    }
}
