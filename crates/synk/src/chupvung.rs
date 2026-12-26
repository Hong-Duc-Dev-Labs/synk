//! Lớp phủ chụp vùng: chụp đứng hình màn hình đang có con trỏ → cửa sổ phủ toàn màn hiện ảnh đó, làm tối;
//! kéo chuột khoanh vùng (thả = lưu + chép), bấm không kéo hoặc phím F = cả màn, Esc = huỷ.

use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::capture::{self, Shot};
use synk_core::textsel::{self, Word};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::sys;

static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// nhãn nổi khi rê chuột lên nút trong lớp phủ / thanh công cụ
struct Tip(SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(8.))
            .bg(rgb(0x1c1c1e))
            .border_1()
            .border_color(rgba(0xffffff2e))
            .text_size(px(11.5))
            .line_height(px(16.))
            .text_color(rgb(0xf2f2f5))
            .whitespace_nowrap()
            .child(self.0.to_string())
    }
}

/// tooltip cho `Stateful<Div>`: `el.tooltip(tip("Tên chức năng"))`
fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let t: SharedString = text.into();
    move |_, cx| AnyView::from(cx.new(|_| Tip(t.clone())))
}

struct Ctx {
    shot: Arc<Shot>,
    /// 1.0.21: ảnh nền lớp phủ trong bộ nhớ (trước: file tạm tên cố định → GPUI giữ ảnh theo đường dẫn, lần chụp sau hiện ảnh CŨ)
    /// 1.0.25: `RenderImage` dựng sẵn thay `Image` — `Image` giải mã ở nền nên 2–3 khung đầu cửa sổ phủ chỉ có nền trắng (nháy màn)
    png: Arc<RenderImage>,
    scale: f32,
    restore: Option<HWND>,
    /// 0 chụp ảnh · 1 quay video · 2 hút màu · 5 chụp + vẽ chú thích · 6 Lens (tìm ảnh) · 7 Lens (dịch, trình duyệt)
    mode: u8,
    /// 1.0.19: các màn (l, t, r, b px vật lý) — thanh công cụ / gợi ý bám màn, F = cả màn đang có con trỏ
    mons: Vec<(i32, i32, i32, i32)>,
}

struct Edit {
    shapes: Vec<crate::annot::Shape>,
    /// 1.0.13: nét vừa hoàn tác — Ctrl+Y lấy lại (Cap.svelte redo); vẽ nét mới thì xoá
    redo: Vec<crate::annot::Shape>,
    cur: Option<crate::annot::Shape>,
    tool: crate::annot::Kind,
    color: u32,
    wi: usize,
    /// kiểu mũi tên / kiểu chữ đang chọn
    ast: u8,
    tst: u8,
    /// chữ đang gõ (công cụ Chữ), Enter = đặt lên ảnh
    typing: Option<crate::annot::Shape>,
}

struct Ov {
    edit: Option<Edit>,
    c: Ctx,
    drag: Option<(f32, f32, f32, f32)>,
    cur: (f32, f32),
    focus: FocusHandle,
    done: bool,
    /// 1.0.12: bảng màu / độ dày đang mở
    pal: bool,
    /// 1.0.14: menu ▾ cạnh nút Dịch (ngôn ngữ đích · Dịch bằng Google Lens)
    tr_menu: bool,
    /// 1.0.20: đang kéo lại vùng (Cap.svelte `rz`): (cạnh, vùng lúc bắt đầu, điểm bấm)
    rz: Option<(u8, (f32, f32, f32, f32), (f32, f32))>,
    /// cạnh đang rê chuột trên (đổi con trỏ)
    hov: u8,
    /// 1.0.25: Google Lens trong lớp phủ — bản dịch vẽ đè lên ảnh (như Google Lens Dịch)
    tr: Option<TrLayer>,
    tr_busy: bool,
    /// thanh Chữ đang mở: kéo chuột = bôi đen, chép được cả chữ gốc lẫn bản dịch
    txt: bool,
    /// bấm Lưu: chép + lưu như Copy, rồi hỏi nơi lưu
    save_as: bool,
    /// từng từ đọc được của ảnh gốc (giữ lại để đổi qua lại với bản dịch)
    ocr_words: Vec<Word>,
    ocr_text: String,
    ocr_busy: bool,
    /// từng từ đang hiện (px logic): chữ gốc hoặc bản dịch
    words: Vec<Word>,
    /// khoảng từ đang bôi đen (đầu, cuối) theo thứ tự đọc
    tsel: Option<(usize, usize)>,
    /// từ bắt đầu kéo
    tanchor: Option<usize>,
    /// con trỏ đang trên chữ (đổi sang con trỏ chữ I)
    over_text: bool,
    /// thông báo nhỏ trong lớp phủ (tự tắt)
    notice: String,
    notice_gen: u64,
    /// lần đầu bấm thoát khi còn nét vẽ (bấm lại trong 3 giây mới bỏ)
    ask_drop: Option<std::time::Instant>,
}

/// một dòng bản dịch vẽ đè (toạ độ logic của cửa sổ phủ), fg/bg = RGB
#[derive(Clone)]
struct TrLine {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    text: String,
    fg: u32,
    bg: u32,
}

struct TrLayer {
    lines: Vec<TrLine>,
    /// ngôn ngữ người dùng yêu cầu (để biết có cần dịch lại khi đổi ngôn ngữ đích không)
    req: String,
    show: bool,
    /// cả bản dịch (nút Chép hết)
    text: String,
    /// từng từ của bản dịch, tính lúc vẽ lần đầu
    words: Vec<Word>,
}

struct TrRes {
    ocr: String,
    translated: String,
    lang: String,
    to: String,
    switched: bool,
    lines: Vec<TrLine>,
    lens: bool,
}

/// vùng chọn → JPEG nhỏ gọn gửi Google Lens (giống Chrome: tối đa 1600 px / 1,5 triệu điểm ảnh)
fn jpeg_for_lens(c: &Shot) -> Result<(Vec<u8>, &'static str, u32, u32), String> {
    let (w, h) = (c.w as u32, c.h as u32);
    if w == 0 || h == 0 || c.px.len() < (w as usize * h as usize * 4) {
        return Err("Ảnh rỗng".into());
    }
    let img = image::RgbaImage::from_raw(w, h, c.px.clone()).ok_or("Ảnh rỗng")?;
    let (area, lim) = (w as f64 * h as f64, 1600.0);
    let img = if area > 1_500_000.0 || w as f64 > lim || h as f64 > lim {
        let k = (1_500_000.0 / area).sqrt().min(lim / w as f64).min(lim / h as f64);
        let nw = ((w as f64 * k).round() as u32).max(1);
        let nh = ((h as f64 * k).round() as u32).max(1);
        image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let (nw, nh) = (img.width(), img.height());
    let rgb = image::DynamicImage::ImageRgba8(img).into_rgb8();
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85);
    enc.encode_image(&image::DynamicImage::ImageRgb8(rgb)).map_err(|e| e.to_string())?;
    Ok((out, "image/jpeg", nw, nh))
}

/// vẽ bản dịch lên ảnh đã cắt khi bấm Xong lúc đang hiện bản dịch (chữ + nền màu như đang thấy trong lớp phủ)
fn paint_translation(img: &mut Shot, lines: &[TrLine], ox: f32, oy: f32, sc: f32) {
    use windows::Win32::Foundation::{COLORREF, RECT};
    use windows::Win32::Graphics::Gdi::*;
    let (w, h) = (img.w, img.h);
    if lines.is_empty() || w <= 0 || h <= 0 || img.px.len() < (w as usize * h as usize * 4) {
        return;
    }
    let mut bgra = Vec::with_capacity(img.px.len());
    for p in img.px.chunks_exact(4) {
        bgra.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    let bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    unsafe {
        let Ok(bmp) = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0) else { return };
        if bits.is_null() {
            let _ = DeleteObject(bmp.into());
            return;
        }
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, bmp.into());
        SetBkMode(dc, TRANSPARENT);
        let face: Vec<u16> = "Segoe UI".encode_utf16().chain(Some(0)).collect();
        for l in lines {
            let x0 = (((l.x - ox) * sc).floor() as i32).clamp(0, w - 1);
            let y0 = (((l.y - oy) * sc).floor() as i32).clamp(0, h - 1);
            let x1 = ((((l.x + l.w) - ox) * sc).ceil() as i32).clamp(x0 + 1, w);
            let y1 = ((((l.y + l.h) - oy) * sc).ceil() as i32).clamp(y0 + 1, h);
            // nền chữ nới thêm chút như Google Lens để che hết chân chữ gốc
            let pad = ((l.h * 0.08).clamp(1.5, 4.) * sc).ceil() as i32;
            let bgc = ((l.bg & 255) << 16) | (l.bg & 0xff00) | ((l.bg >> 16) & 255);
            let br = CreateSolidBrush(COLORREF(bgc));
            let _ = FillRect(dc, &RECT { left: (x0 - pad).max(0), top: (y0 - pad).max(0), right: (x1 + pad).min(w), bottom: (y1 + pad).min(h) }, br);
            let _ = DeleteObject(br.into());
            let fs = (fit_fs(&l.text, l.w, l.h) * sc).max(6.).round() as i32;
            let font = CreateFontW(-fs, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, (DEFAULT_PITCH.0 as u32) | (FF_DONTCARE.0 as u32), windows::core::PCWSTR(face.as_ptr()));
            let of = SelectObject(dc, font.into());
            let fgc = ((l.fg & 255) << 16) | (l.fg & 0xff00) | ((l.fg >> 16) & 255);
            SetTextColor(dc, COLORREF(fgc));
            let mut text: Vec<u16> = l.text.encode_utf16().collect();
            let mut rc = RECT { left: x0 + 1, top: y0, right: x1 - 1, bottom: y1 };
            if rc.right > rc.left && rc.bottom > rc.top {
                DrawTextW(dc, &mut text, &mut rc, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
            }
            SelectObject(dc, of);
            let _ = DeleteObject(font.into());
        }
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        std::ptr::copy_nonoverlapping(bits as *const u8, bgra.as_mut_ptr(), bgra.len());
        let _ = DeleteObject(bmp.into());
    }
    for (p, s) in img.px.chunks_exact_mut(4).zip(bgra.chunks_exact(4)) {
        p[0] = s[2];
        p[1] = s[1];
        p[2] = s[0];
        p[3] = 255;
    }
}

fn lang_name(l: &str) -> String {
    match l.split(['-', '_']).next().unwrap_or("") {
        "vi" => "Tiếng Việt".into(),
        "en" => "English".into(),
        "ja" => "tiếng Nhật".into(),
        "ko" => "tiếng Hàn".into(),
        "zh" => "tiếng Trung".into(),
        "fr" => "tiếng Pháp".into(),
        "de" => "tiếng Đức".into(),
        "ru" => "tiếng Nga".into(),
        "th" => "tiếng Thái".into(),
        x if !x.is_empty() => x.to_string(),
        _ => "ngôn ngữ khác".into(),
    }
}

/// cỡ chữ vừa khung dòng (như Google Lens thu chữ cho vừa ô gốc)
fn fit_fs(text: &str, w: f32, h: f32) -> f32 {
    let units: f32 = text
        .chars()
        .map(|c| if c == ' ' { 0.32 } else if c.is_ascii() { 0.58 } else if (c as u32) < 0x2000 { 0.62 } else { 1.0 })
        .sum();
    let by_w = if units > 0. { w / units } else { h * 0.85 };
    (h * 0.86).min(by_w).clamp(5.5, 64.0)
}

/// màu chữ/nền quanh khung (chuẩn hoá) khi Google Lens không gửi kèm màu
fn sample_colors(c: &Shot, lx: f32, ly: f32, lw: f32, lh: f32) -> (u32, u32) {
    let (w, h) = (c.w as f32, c.h as f32);
    let x0 = ((lx * w).floor() as i32 - 2).clamp(0, c.w - 1);
    let y0 = ((ly * h).floor() as i32 - 2).clamp(0, c.h - 1);
    let x1 = (((lx + lw) * w).ceil() as i32 + 2).clamp(0, c.w - 1);
    let y1 = (((ly + lh) * h).ceil() as i32 + 2).clamp(0, c.h - 1);
    let mut sum = [0u32; 3];
    let mut n = 0u32;
    let pts = {
        let mut v = Vec::with_capacity(((x1 - x0 + 1) * 2 + (y1 - y0 + 1) * 2) as usize);
        for x in x0..=x1 {
            v.push((x, y0));
            v.push((x, y1));
        }
        for y in y0..=y1 {
            v.push((x0, y));
            v.push((x1, y));
        }
        v
    };
    for (x, y) in pts {
        let i = ((y * c.w + x) * 4) as usize;
        for k in 0..3 {
            sum[k] += c.px[i + k] as u32;
        }
        n += 1;
    }
    if n == 0 {
        return (0x111111, 0xffffff);
    }
    let (r, g, b) = (sum[0] / n, sum[1] / n, sum[2] / n);
    let lum = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.;
    (if lum > 0.55 { 0x111111 } else { 0xffffff }, (r << 16) | (g << 8) | b)
}

/// cạnh của vùng chọn: bắc · nam · tây · đông (ghép bit cho góc)
const EN: u8 = 1;
const ES: u8 = 2;
const EW: u8 = 4;
const EE: u8 = 8;

/// Bắt đầu: chụp màn có con trỏ, mở lớp phủ. 1.0.10: chụp ảnh GIỮ cửa sổ S.ynk trên màn (để chụp được cả S.ynk khi
/// gửi góp ý); chỉ quay video (mode 1) mới thu cửa sổ chính.
pub fn start(cx: &mut App, delay_ms: u64, mode: u8) {
    if BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    sys::log("chup vung: bat dau");
    let hw = crate::chinh::main_hwnd(cx);
    let was_vis = mode == 1 && hw.map(|h| unsafe { IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() }).unwrap_or(false);
    if let (Some(h), true) = (hw, was_vis) {
        unsafe {
            let _ = ShowWindow(h, SW_MINIMIZE);
        }
    }
    let restore = if was_vis { hw } else { None };
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(delay_ms.max(350))).await;
        let r = cx
            .background_spawn(async {
                // 1.0.19: chụp CẢ màn hình ảo (mọi màn) để khoanh vùng kéo xuyên sang màn khác được
                let c = capture::grab().ok_or("Không chụp được màn hình".to_string())?;
                // 1.0.25: `RenderImage` chứa ảnh ở dạng BGRA (gpui đổi RGBA→BGRA khi giải mã), còn `Shot.px` là RGBA.
                // Đưa nguyên RGBA vào sẽ bị đỏ↔xanh → ảnh nền lớp phủ hiện như âm bản.
                let mut bgra = c.px.clone();
                for p in bgra.chunks_exact_mut(4) {
                    p.swap(0, 2);
                }
                let buf = image::RgbaImage::from_raw(c.w as u32, c.h as u32, bgra).ok_or("Ảnh chụp rỗng".to_string())?;
                let png = Arc::new(RenderImage::new(vec![image::Frame::new(buf)]));
                Ok::<_, String>((c, png))
            })
            .await;
        cx.update(|cx| match r {
            Ok((c, png)) => open(cx, Ctx { shot: Arc::new(c), png, scale: 1.0, restore, mode, mons: vec![] }),
            Err(e) => {
                BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
                crate::chup::fail_pub(cx, format!("Chưa chụp được: {e}"));
                if let Some(h) = restore {
                    show(h);
                }
            }
        });
    })
    .detach();
}

/// Hỏi nơi lưu rồi chép ảnh vừa chụp ra đó. Ảnh vẫn nằm trong thư viện và bộ nhớ đệm, huỷ hộp chọn cũng không mất.
fn ask_save(cx: &mut App, src: std::path::PathBuf) {
    static LAST: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);
    let last = LAST.lock().ok().and_then(|l| l.clone()).filter(|d| d.is_dir());
    let dir = last.or_else(|| src.parent().map(|p| p.to_path_buf())).unwrap_or_default();
    let name = src.file_name().map(|n| n.to_string_lossy().to_string());
    let rx = cx.prompt_for_new_path(&dir, name.as_deref());
    cx.spawn(async move |cx| {
        let msg = match rx.await {
            Ok(Ok(Some(mut to))) => {
                if to.extension().is_none() {
                    to.set_extension("png");
                }
                if let (Ok(mut l), Some(d)) = (LAST.lock(), to.parent()) {
                    *l = Some(d.to_path_buf());
                }
                let to2 = to.clone();
                match cx.background_spawn(async move { if to2 == src { Ok(0) } else { std::fs::copy(&src, &to2) } }).await {
                    Ok(_) => format!("Đã lưu ảnh vào {}", to.display()),
                    Err(e) => format!("Không lưu được vào {}: {e}", to.display()),
                }
            }
            Ok(Err(e)) => format!("Không mở được hộp chọn nơi lưu: {e}"),
            _ => return,
        };
        cx.update(|cx| crate::chup::say_pub(cx, msg));
    })
    .detach();
}

/// từng từ của một dòng bản dịch, đo bằng đúng phông đang vẽ
fn tr_words(lines: &[TrLine], window: &Window) -> Vec<Word> {
    let f = window.text_style().font();
    let mut out = Vec::new();
    for (line, l) in lines.iter().enumerate() {
        let fs = fit_fs(&l.text, l.w, l.h);
        let run = TextRun { len: l.text.len(), font: f.clone(), color: gpui_kit::black(), background_color: None, underline: None, strikethrough: None };
        let sh = window.text_system().shape_line(l.text.clone().into(), px(fs), &[run], None);
        let mut at = 0;
        for w in l.text.split_inclusive(' ') {
            let word = w.trim_end();
            if !word.is_empty() {
                let (a, b) = (f32::from(sh.x_for_index(at)), f32::from(sh.x_for_index(at + word.len())));
                out.push(Word { text: word.into(), sep: " ".into(), line, x: l.x + 1. + a, y: l.y, w: b - a, h: l.h });
            }
            at += w.len();
        }
    }
    out
}

fn show(h: HWND) {
    unsafe {
        let _ = ShowWindow(h, SW_RESTORE);
        let _ = SetForegroundWindow(h);
    }
}

/// Mọi màn hình (toàn màn, px vật lý).
fn monitors() -> Vec<(i32, i32, i32, i32)> {
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    use windows::core::BOOL;
    unsafe extern "system" fn cb(_: HMONITOR, _: HDC, r: *mut RECT, l: LPARAM) -> BOOL {
        let v = unsafe { &mut *(l.0 as *mut Vec<(i32, i32, i32, i32)>) };
        let r = unsafe { *r };
        v.push((r.left, r.top, r.right, r.bottom));
        BOOL(1)
    }
    let mut v: Vec<(i32, i32, i32, i32)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

fn open(cx: &mut App, mut c: Ctx) {
    // cửa sổ phủ trải cả màn hình ảo; tỉ lệ khởi đầu lấy theo màn có con trỏ (render đọc lại window.scale_factor())
    let s = sys::monitor_at(None).map(|m| m.scale).unwrap_or(1.);
    c.scale = s;
    c.mons = monitors();
    let rect = (c.shot.x, c.shot.y, c.shot.x + c.shot.w, c.shot.y + c.shot.h);
    let cur0 = {
        let (x, y) = sys::cursor();
        ((x - c.shot.x) as f32 / s, (y - c.shot.y) as f32 / s)
    };
    let bounds = Bounds {
        origin: point(px(c.shot.x as f32 / s), px(c.shot.y as f32 / s)),
        size: size(px(c.shot.w as f32 / s), px(c.shot.h as f32 / s)),
    };
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        focus: true,
        show: true,
        ..Default::default()
    };
    let restore = c.restore;
    let task = cx.open_window(opts, move |window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.new(|_| Ov { edit: None, c, drag: None, cur: cur0, focus, done: false, pal: false, tr_menu: false, rz: None, hov: 0, tr: None, tr_busy: false, txt: false, save_as: false, ocr_words: vec![], ocr_text: String::new(), ocr_busy: false, words: vec![], tsel: None, tanchor: None, over_text: false, notice: String::new(), notice_gen: 0, ask_drop: None })
    });
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| match r {
            Ok(w) => {
                let _ = w.update(cx, |_, window, _| {
                    if let Some(h) = sys::hwnd_of(window) {
                        place(h, rect);
                    }
                });
                // 1.0.19: cửa sổ trải nhiều màn khác DPI → Windows gửi WM_DPICHANGED và GPUI co cửa sổ theo khung gợi ý;
                // đặt lại lần nữa sau khi DPI đã ổn định để vẫn phủ kín mọi màn
                cx.spawn(async move |cx| {
                    for _ in 0..2 {
                        cx.background_executor().timer(std::time::Duration::from_millis(120)).await;
                        let _ = cx.update(|cx| {
                            let _ = w.update(cx, |_, window, _| {
                                if let Some(h) = sys::hwnd_of(window) {
                                    let ok = sys::client_and_window_rect(h).map(|(c, _)| (c.left, c.top, c.right, c.bottom) == rect).unwrap_or(true);
                                    if !ok {
                                        sys::log("chup vung: dat lai lop phu sau doi DPI");
                                        place(h, rect);
                                    }
                                }
                            });
                        });
                    }
                })
                .detach();
            }
            Err(e) => {
                BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
                sys::log(format!("chup vung: mo lop phu loi: {e}"));
                if let Some(h) = restore {
                    show(h);
                }
            }
        });
    })
    .detach();
}

pub(crate) fn place(h: HWND, (l, t, r, b): (i32, i32, i32, i32)) {
    let (dl, dt, dr, db) = match sys::client_and_window_rect(h) {
        Some((c, w)) => (c.left - w.left, c.top - w.top, w.right - c.right, w.bottom - c.bottom),
        None => (0, 0, 0, 0),
    };
    unsafe {
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), l - dl, t - dt, (r - l) + dl + dr, (b - t) + dt + db, SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(h);
    }
}

impl Ov {
    /// 1.0.19: màn chứa điểm logic (x, y) → khung (l, t, r, b) theo px logic của lớp phủ; không có màn nào → màn gần nhất
    fn mon(&self, x: f32, y: f32) -> (f32, f32, f32, f32) {
        let s = self.c.scale;
        let (px, py) = (self.c.shot.x + (x * s) as i32, self.c.shot.y + (y * s) as i32);
        let d = |m: &(i32, i32, i32, i32)| {
            let dx = (m.0 - px).max(px - m.2 + 1).max(0) as i64;
            let dy = (m.1 - py).max(py - m.3 + 1).max(0) as i64;
            dx * dx + dy * dy
        };
        match self.c.mons.iter().min_by_key(|m| d(m)) {
            Some(&(l, t, r, b)) => {
                let f = |v: i32, o: i32| (v - o) as f32 / s;
                (f(l, self.c.shot.x), f(t, self.c.shot.y), f(r, self.c.shot.x), f(b, self.c.shot.y))
            }
            None => (0., 0., self.c.shot.w as f32 / s, self.c.shot.h as f32 / s),
        }
    }

    /// màu điểm ảnh thật tại toạ độ logic (x, y)
    fn pixel(&self, x: f32, y: f32) -> [u8; 3] {
        let (px, py) = (((x * self.c.scale) as i32).clamp(0, self.c.shot.w - 1), ((y * self.c.scale) as i32).clamp(0, self.c.shot.h - 1));
        let i = ((py * self.c.shot.w + px) * 4) as usize;
        let p = &self.c.shot.px;
        [p[i], p[i + 1], p[i + 2]]
    }

    /// thông báo nhỏ trong lớp phủ, tự tắt sau 3,2 giây
    fn say(&mut self, cx: &mut Context<Self>, m: impl Into<String>) {
        self.notice = m.into();
        self.notice_gen += 1;
        let g = self.notice_gen;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(3200)).await;
            let _ = this.update(cx, |ov, cx| {
                if ov.notice_gen == g {
                    ov.notice.clear();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// vùng chọn hiện tại: toạ độ logic + hình chữ nhật pixel trong ảnh chụp
    fn sel_px(&self) -> Option<((f32, f32, f32, f32), (i32, i32, i32, i32))> {
        let (x0, y0, x1, y1) = self.sel()?;
        if x1 - x0 < 4. || y1 - y0 < 4. {
            return None;
        }
        let s = self.c.scale;
        let rg = ((x0 * s).round() as i32, (y0 * s).round() as i32, ((x1 - x0) * s).round() as i32, ((y1 - y0) * s).round() as i32);
        Some(((x0, y0, x1, y1), rg))
    }

    /// vùng chọn đổi: bỏ hết chữ đã đọc
    fn clear_text(&mut self) {
        self.hide_text();
        self.ocr_words.clear();
        self.ocr_text.clear();
    }

    /// đóng thanh Chữ (giữ chữ đã đọc để mở lại không phải chờ)
    fn hide_text(&mut self) {
        self.txt = false;
        self.show_words(vec![]);
    }

    fn show_words(&mut self, w: Vec<Word>) {
        self.words = w;
        self.tsel = None;
        self.tanchor = None;
        self.over_text = false;
    }

    /// đang ở chế độ chọn chữ (đã đọc được từng từ)
    fn text_on(&self) -> bool {
        self.txt && !self.words.is_empty()
    }

    fn tr_shown(&self) -> bool {
        self.tr.as_ref().is_some_and(|t| t.show)
    }

    /// Còn nét vẽ mà bấm Esc / chuột phải / ✕ / khoanh lại: lần đầu chỉ báo, true = chưa được bỏ.
    fn keep_drawing(&mut self, cx: &mut Context<Self>) -> bool {
        let n = self.edit.as_ref().map_or(0, |e| e.shapes.len());
        if n == 0 || self.ask_drop.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(3)) {
            self.ask_drop = None;
            return false;
        }
        self.ask_drop = Some(std::time::Instant::now());
        self.say(cx, format!("Còn {n} nét vẽ chưa lưu. Làm lại lần nữa để bỏ, Enter để chép ảnh"));
        true
    }

    /// thoát, bỏ ảnh đang khoanh
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.keep_drawing(cx) {
            self.finish(None, true, window, cx);
        }
    }

    /// nút X của thanh Chữ: về ảnh gốc
    fn close_text(&mut self, cx: &mut Context<Self>) {
        self.hide_text();
        self.tr_menu = false;
        if let Some(t) = self.tr.as_mut() {
            t.show = false;
        }
        cx.notify();
    }

    /// hiện chữ gốc để chọn; chưa đọc thì đọc
    fn show_orig(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_typing();
        if let Some(t) = self.tr.as_mut() {
            t.show = false;
        }
        self.pal = false;
        self.txt = true;
        self.show_words(self.ocr_words.clone());
        if self.ocr_words.is_empty() {
            self.run_ocr(window, cx);
        }
        cx.notify();
    }

    /// chép hết phần đang hiện (chữ gốc hoặc bản dịch)
    fn copy_all(&mut self, cx: &mut Context<Self>) {
        let tr = self.tr_shown();
        let t = if tr { self.tr.as_ref().map(|t| t.text.clone()).unwrap_or_default() } else { self.ocr_text.clone() };
        if t.trim().is_empty() {
            self.say(cx, "Chưa có chữ để chép");
            return;
        }
        let msg = match capture::set_text(&t) {
            Ok(_) => format!("Đã chép hết {} · dán bằng Ctrl+V", if tr { "bản dịch" } else { "chữ trong ảnh" }),
            Err(e) => format!("Không chép được chữ: {e}"),
        };
        self.say(cx, msg);
    }

    /// đặt chữ đang gõ lên ảnh
    fn commit_typing(&mut self) {
        let Some(ed) = self.edit.as_mut() else { return };
        if let Some(mut s) = ed.typing.take() {
            s.text = s.text.trim().to_string();
            s.n = 0;
            if !s.text.is_empty() {
                ed.redo.clear();
                ed.shapes.push(s);
            }
        }
    }

    /// phím khi đang gõ chữ lên ảnh; true = đã dùng phím này
    fn type_key(&mut self, k: &Keystroke, cx: &mut Context<Self>) -> bool {
        let Some(s) = self.edit.as_mut().and_then(|e| e.typing.as_mut()) else { return false };
        let ctrl = k.modifiers.control && !k.modifiers.alt;
        let add = |s: &mut crate::annot::Shape, t: &str, telex: bool| {
            for c in t.chars().filter(|c| !c.is_control()) {
                if s.text.chars().count() < 200 && !(telex && synk_core::telex::push(&mut s.text, c)) {
                    s.text.push(c);
                }
            }
        };
        match k.key.as_str() {
            "enter" => self.commit_typing(),
            "escape" => {
                if let Some(e) = self.edit.as_mut() {
                    e.typing = None;
                }
            }
            "backspace" if ctrl => s.text.clear(),
            "backspace" => {
                s.text.pop();
            }
            "space" => s.text.push(' '),
            "v" if ctrl => {
                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    add(s, &t.split_whitespace().collect::<Vec<_>>().join(" "), false);
                }
            }
            _ => {
                let altgr = k.modifiers.control && k.modifiers.alt;
                if altgr || !(k.modifiers.control || k.modifiers.alt || k.modifiers.platform) {
                    if let Some(c) = &k.key_char {
                        add(s, c, synk_core::spotlight::telex_enabled());
                    }
                }
            }
        }
        cx.notify();
        true
    }

    /// chọn công cụ vẽ = thôi chọn chữ (bản dịch vẫn nằm trên ảnh)
    fn set_tool(&mut self, k: crate::annot::Kind, cx: &mut Context<Self>) {
        self.commit_typing();
        self.hide_text();
        self.tr_menu = false;
        if let Some(e) = self.edit.as_mut() {
            e.tool = k;
        }
        cx.notify();
    }

    /// chép phần đang bôi đen
    fn copy_sel(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.tsel else { return };
        let t = textsel::text(&self.words, r);
        let msg = match capture::set_text(&t) {
            Ok(_) => format!("Đã chép {} từ đang bôi đen · dán bằng Ctrl+V", r.1 - r.0 + 1),
            Err(e) => format!("Không chép được chữ: {e}"),
        };
        self.say(cx, msg);
    }

    /// 1.0.25: Copy chữ kiểu Google Lens — Lens đọc chữ (tiếng Việt / Trung / Nhật…) → chép vào clipboard +
    /// tô dấu nhẹ lên từng dòng chữ như Google Lens. Bấm lại để ẩn dấu. Lỗi mạng → Windows OCR dự phòng.
    fn run_ocr(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.done || self.ocr_busy {
            return;
        }
        let Some((sel, (cx0, cy0, cw, ch))) = self.sel_px() else {
            self.say(cx, "Hãy khoanh vùng chữ trước");
            return;
        };
        self.ocr_busy = true;
        self.say(cx, "Đang gửi ảnh vùng chọn lên Google Lens để đọc chữ…");
        let shot = self.c.shot.clone();
        let task = cx.background_spawn(async move {
            let c = shot.crop(cx0, cy0, cw, ch);
            // 1) Google Lens (đọc được mọi ngôn ngữ, trả khung từng dòng)
            if let Ok((jpg, mime, w, h)) = jpeg_for_lens(&c) {
                if let Ok(o) = synk_core::lens::scan(&jpg, mime, w, h, None) {
                    if !o.text.trim().is_empty() {
                        return Ok::<_, String>((o.text, o.words, false));
                    }
                }
            }
            // 2) dự phòng: Windows OCR
            let o = synk_core::dich::ocr_rgba(&c.px, c.w, c.h)?;
            let text = o.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
            if text.trim().is_empty() {
                return Err(format!("Không thấy chữ trong vùng này (OCR {})", o.lang));
            }
            let (w, h) = (c.w.max(1) as f32, c.h.max(1) as f32);
            let words = o
                .lines
                .into_iter()
                .enumerate()
                .flat_map(|(line, l)| l.words.into_iter().map(move |(text, b)| Word { text, sep: " ".into(), line, x: b[0] / w, y: b[1] / h, w: b[2] / w, h: b[3] / h }))
                .collect();
            Ok((text, words, true))
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |ov, cx| {
                ov.ocr_busy = false;
                match r {
                    Ok((text, words, fallback)) => {
                        let _ = capture::set_text(&text);
                        crate::chup::text_done(cx, text.clone(), String::new());
                        // vùng chọn đổi trong lúc chờ đọc chữ → khung chữ không còn khớp, bỏ
                        if !words.is_empty() && ov.sel() == Some(sel) {
                            let (sw, sh) = (sel.2 - sel.0, sel.3 - sel.1);
                            ov.ocr_words = words.into_iter().map(|w| Word { x: sel.0 + w.x * sw, y: sel.1 + w.y * sh, w: w.w * sw, h: w.h * sh, ..w }).collect();
                            ov.ocr_text = text.clone();
                            if ov.txt && !ov.tr_shown() {
                                ov.show_words(ov.ocr_words.clone());
                            }
                        }
                        let n = text.lines().filter(|l| !l.trim().is_empty()).count();
                        let msg = if fallback { format!("Đã chép {n} dòng chữ (Windows OCR — Google Lens lỗi)") } else { format!("Đã chép {n} dòng chữ · kéo chuột để bôi đen và chép riêng một đoạn") };
                        crate::chup::say_pub(cx, msg.clone());
                        ov.say(cx, msg);
                    }
                    Err(e) => ov.say(cx, format!("Lỗi đọc chữ: {e}")),
                }
            });
        })
        .detach();
    }

    /// 1.0.25: Dịch kiểu Google Lens — Lens đọc chữ + dịch + trả khung từng dòng → vẽ chữ dịch đè lên ảnh
    /// (chép bản dịch vào clipboard + cập nhật thẻ "Chữ trong ảnh"). Bấm lại để xem ảnh gốc / bản dịch.
    /// Văn bản vốn đã là ngôn ngữ đích → Lens tự dịch sang ngôn ngữ còn lại (vi ↔ en).
    /// Lỗi mạng → Windows OCR + Google Dịch chữ (không vẽ đè được).
    fn run_translate(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.done || self.tr_busy {
            return;
        }
        let want = if crate::chup::target_en(cx) { "en" } else { "vi" };
        if let Some(t) = self.tr.as_mut() {
            if t.req == want {
                t.show = true;
                let w = t.words.clone();
                self.txt = true;
                self.show_words(w);
                cx.notify();
                return;
            }
        }
        let Some((sel, (cx0, cy0, cw, ch))) = self.sel_px() else {
            self.say(cx, "Hãy khoanh vùng chữ trước");
            return;
        };
        self.tr_busy = true;
        self.commit_typing();
        self.pal = false;
        self.txt = true;
        self.say(cx, "Đang gửi ảnh vùng chọn lên Google Lens để dịch…");
        let shot = self.c.shot.clone();
        let task = cx.background_spawn(async move {
            let c = shot.crop(cx0, cy0, cw, ch);
            let mut lens_err = String::new();
            // 1) Google Lens: đọc chữ + dịch + khung từng dòng (mọi ngôn ngữ, kể cả tiếng Việt)
            if let Ok((jpg, mime, w, h)) = jpeg_for_lens(&c) {
                match synk_core::lens::scan(&jpg, mime, w, h, Some(want)) {
                    Ok(o) => {
                        if !o.translated.trim().is_empty() {
                            let mut lines = Vec::new();
                            for l in &o.lines {
                                if l.text.trim().is_empty() || l.w <= 0. || l.h <= 0. {
                                    continue;
                                }
                                let (fg, bg) = if l.fg != 0 && l.bg != 0 { (l.fg, l.bg) } else { sample_colors(&c, l.x, l.y, l.w, l.h) };
                                lines.push(TrLine {
                                    x: sel.0 + l.x * (sel.2 - sel.0),
                                    y: sel.1 + l.y * (sel.3 - sel.1),
                                    w: l.w * (sel.2 - sel.0),
                                    h: l.h * (sel.3 - sel.1),
                                    text: l.text.clone(),
                                    fg,
                                    bg,
                                });
                            }
                            return Ok::<_, String>(TrRes { ocr: o.text, translated: o.translated, lang: o.lang, to: o.to, switched: o.switched, lines, lens: true });
                        }
                        if o.text.trim().is_empty() {
                            return Err("Không thấy chữ trong vùng này".into());
                        }
                        lens_err = "Google Lens không trả bản dịch".into();
                    }
                    Err(e) => lens_err = e,
                }
            }
            // 2) dự phòng: Windows OCR + Google Dịch chữ
            let o = synk_core::dich::ocr_rgba(&c.px, c.w, c.h)?;
            let text = o.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
            if text.trim().is_empty() {
                return Err(format!("Không thấy chữ trong vùng này (OCR {}{})", o.lang, if lens_err.is_empty() { String::new() } else { format!(" · Google Lens: {lens_err}") }));
            }
            match synk_core::dich::translate(&text, want) {
                Ok((trd, src)) => {
                    // bản dịch giữ đúng số dòng thì vẽ đè được theo khung dòng của Windows OCR
                    let out: Vec<&str> = trd.lines().collect();
                    let (kx, ky) = ((sel.2 - sel.0) / c.w.max(1) as f32, (sel.3 - sel.1) / c.h.max(1) as f32);
                    let mut lines = Vec::new();
                    if out.len() == o.lines.len() {
                        for (l, t) in o.lines.iter().zip(out) {
                            let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                            for (_, b) in &l.words {
                                (x0, y0, x1, y1) = (x0.min(b[0]), y0.min(b[1]), x1.max(b[0] + b[2]), y1.max(b[1] + b[3]));
                            }
                            if x1 <= x0 || y1 <= y0 {
                                continue;
                            }
                            let (fg, bg) = sample_colors(&c, x0 / c.w as f32, y0 / c.h as f32, (x1 - x0) / c.w as f32, (y1 - y0) / c.h as f32);
                            lines.push(TrLine { x: sel.0 + x0 * kx, y: sel.1 + y0 * ky, w: (x1 - x0) * kx, h: (y1 - y0) * ky, text: t.trim().to_string(), fg, bg });
                        }
                    }
                    Ok(TrRes { ocr: text, translated: trd, lang: src, to: want.to_string(), switched: false, lines, lens: false })
                }
                Err(e) => Err(format!("dịch không được — {e}{}", if lens_err.is_empty() { String::new() } else { format!(" (Google Lens: {lens_err})") })),
            }
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |ov, cx| {
                ov.tr_busy = false;
                match r {
                    Ok(res) => {
                        let _ = capture::set_text(&res.translated);
                        crate::chup::text_done(cx, res.ocr.clone(), res.translated.clone());
                        if ov.sel() != Some(sel) {
                            return; // vùng chọn đổi trong lúc chờ: khung chữ không còn khớp
                        }
                        let msg = if res.switched {
                            format!("Chữ vốn là {} → dịch sang {} bằng Google Lens · đã chép bản dịch", lang_name(&res.lang), lang_name(&res.to))
                        } else if !res.lens {
                            "Đã dịch (Windows OCR + Google Dịch — Google Lens lỗi) · đặt bản dịch trong bộ nhớ đệm".to_string()
                        } else if res.lines.is_empty() {
                            format!("Đã dịch sang {} bằng Google Lens · đặt bản dịch trong bộ nhớ đệm", lang_name(&res.to))
                        } else {
                            format!("Đã dịch sang {} bằng Google Lens · đã chép · kéo chuột để chọn từng đoạn", lang_name(&res.to))
                        };
                        if res.lines.is_empty() {
                            ov.tr = None;
                        } else {
                            ov.tr = Some(TrLayer { lines: res.lines, req: want.to_string(), show: true, text: res.translated, words: vec![] });
                            ov.show_words(vec![]);
                        }
                        crate::chup::say_pub(cx, msg.clone());
                        ov.say(cx, msg);
                    }
                    Err(e) => {
                        let msg = format!("Lỗi dịch: {e}");
                        crate::chup::say_pub(cx, msg.clone());
                        ov.say(cx, msg);
                    }
                }
            });
        })
        .detach();
    }

    /// Quay màn hình: bấm trên thanh công cụ khi đã khoanh → quay đúng vùng chọn;
    /// chưa khoanh → quay cả màn đang có con trỏ (như F). Đang quay thì bấm lại để dừng.
    fn start_record(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.done {
            return;
        }
        if synk_core::rec::is_on() {
            synk_core::rec::stop();
            self.finish(None, true, window, cx);
            return;
        }
        self.c.mode = 1;
        let r = self.sel();
        self.finish(r, false, window, cx);
    }

    fn pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.done {
            return;
        }
        self.done = true;
        let c = self.pixel(self.cur.0, self.cur.1);
        let h = crate::mau::hex(c);
        crate::mau::push_history(&h);
        let _ = synk_core::capture::set_text(&h);
        let restore = self.c.restore;
        window.remove_window();
        BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
        if let Some(r) = restore {
            show(r);
        }
        crate::chup::say_pub(cx, format!("Đã hút {h} · đã chép vào bộ nhớ đệm"));
        crate::chup::color_picked(cx, h);
    }

    /// 1.0.20 (Cap.svelte edgeAt): điểm nằm trên cạnh / góc nào của vùng (±7 px) — chỉ khi đã khoanh xong (chế độ vẽ)
    fn edge_at(&self, x: f32, y: f32) -> u8 {
        let (Some(_), Some((x0, y0, x1, y1))) = (self.edit.as_ref(), self.sel()) else { return 0 };
        const T: f32 = 7.;
        if x < x0 - T || x > x1 + T || y < y0 - T || y > y1 + T {
            return 0;
        }
        let mut e = 0;
        if (y - y0).abs() <= T {
            e |= EN;
        } else if (y - y1).abs() <= T {
            e |= ES;
        }
        if (x - x0).abs() <= T {
            e |= EW;
        } else if (x - x1).abs() <= T {
            e |= EE;
        }
        e
    }

    /// Cap.svelte resizeTo: kéo cạnh / góc, giữ trong ảnh
    fn resize_to(&mut self, x: f32, y: f32) {
        let Some((e, (a0, b0, a1, b1), (px0, py0))) = self.rz else { return };
        let (dx, dy) = (x - px0, y - py0);
        let (mut x0, mut y0, mut x1, mut y1) = (a0, b0, a1, b1);
        if e & EW != 0 {
            x0 += dx;
        }
        if e & EE != 0 {
            x1 += dx;
        }
        if e & EN != 0 {
            y0 += dy;
        }
        if e & ES != 0 {
            y1 += dy;
        }
        let (w, h) = (self.c.shot.w as f32 / self.c.scale, self.c.shot.h as f32 / self.c.scale);
        let (l, r) = (x0.min(x1).max(0.), x0.max(x1).min(w));
        let (t, b) = (y0.min(y1).max(0.), y0.max(y1).min(h));
        self.drag = Some((l, t, r, b));
    }

    /// vùng đã khoanh theo px logic (x0,y0,x1,y1 sắp xếp)
    fn sel(&self) -> Option<(f32, f32, f32, f32)> {
        self.drag.map(|(a, b, c, d)| (a.min(c), b.min(d), a.max(c), b.max(d)))
    }

    /// kết thúc: `region` = vùng px logic (None = cả màn); None + `cancel` = huỷ
    fn finish(&mut self, region: Option<(f32, f32, f32, f32)>, cancel: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.done {
            return;
        }
        self.done = true;
        self.commit_typing();
        let save_as = self.save_as;
        sys::log(format!("chup vung: xong vung={region:?} huy={cancel} ti_le={} anh={}x{}@({},{})", self.c.scale, self.c.shot.w, self.c.shot.h, self.c.shot.x, self.c.shot.y));
        // 1.0.19: lớp phủ trải mọi màn → "cả màn" (F / bấm không kéo) = màn đang có con trỏ, không phải cả màn hình ảo
        let region = if cancel { region } else { region.or_else(|| Some(self.mon(self.cur.0, self.cur.1))) };
        let restore = self.c.restore;
        let shot = self.c.shot.clone();
        let s = self.c.scale;
        window.remove_window();
        BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
        if cancel {
            if let Some(h) = restore {
                show(h);
            }
            return;
        }
        if self.c.mode == 1 {
            let r = region.map(|(x0, y0, x1, y1)| [shot.x + (x0 * s).round() as i32, shot.y + (y0 * s).round() as i32, ((x1 - x0) * s).round() as i32, ((y1 - y0) * s).round() as i32]);
            let h = restore;
            cx.spawn(async move |_, cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(150)).await; // chờ lớp phủ tắt hẳn
                cx.update(|cx| {
                    // quay từ lớp phủ chụp (nút Quay màn hình): thu cửa sổ chính nếu đang hiện để không lọt vào video,
                    // quay xong hiện lại như chế độ quay thường
                    let h = h.or_else(|| {
                        let hw = crate::chinh::main_hwnd(cx)?;
                        if unsafe { IsWindowVisible(hw).as_bool() && !IsIconic(hw).as_bool() } {
                            unsafe {
                                let _ = ShowWindow(hw, SW_MINIMIZE);
                            }
                            Some(hw)
                        } else {
                            None
                        }
                    });
                    crate::quay::begin(cx, r, h);
                });
            })
            .detach();
            return;
        }
        if matches!(self.c.mode, 6 | 7) {
            let tr = self.c.mode == 7;
            let rg = region.map(|(x0, y0, x1, y1)| ((x0 * s).round() as i32, (y0 * s).round() as i32, ((x1 - x0) * s).round() as i32, ((y1 - y0) * s).round() as i32));
            let ann = self.edit.take().map(|e| e.shapes).filter(|v| !v.is_empty()).zip(region);
            let t = cx.background_spawn(async move {
                let mut c = match rg {
                    Some((x, y, w, h)) => shot.crop(x, y, w, h),
                    None => shot.crop(0, 0, shot.w, shot.h),
                };
                if let Some((sh, (x0, y0, _, _))) = ann {
                    crate::annot::apply(&mut c, &sh, x0, y0, s);
                }
                // 1.0.25: JPEG nhỏ (gửi nhanh, không vượt giới hạn 12 MB của Lens); kèm cả nét vẽ chú thích
                let bytes = match jpeg_for_lens(&c) {
                    Ok((b, ..)) => b,
                    Err(_) => c.png()?,
                };
                synk_core::dich::lens(&bytes, tr)
            });
            cx.spawn(async move |_, cx| {
                let r = t.await;
                cx.update(|cx| {
                    if let Some(h) = restore {
                        show(h);
                    }
                    crate::chup::say_pub(cx, match r {
                        Ok(()) => "Đã mở Google Lens trong trình duyệt".to_string(),
                        Err(e) => format!("Lỗi Google Lens: {e}"),
                    });
                });
            })
            .detach();
            return;
        }
        let rg = region.map(|(x0, y0, x1, y1)| ((x0 * s).round() as i32, (y0 * s).round() as i32, ((x1 - x0) * s).round() as i32, ((y1 - y0) * s).round() as i32));
        let ann = self.edit.take().map(|e| e.shapes).filter(|v| !v.is_empty()).zip(region);
        // 1.0.25: đang hiện bản dịch (Google Lens) → lưu ảnh kèm chữ dịch như đang thấy (như bản web trước)
        let trl: Vec<TrLine> = self.tr.as_ref().filter(|t| t.show).map(|t| t.lines.clone()).unwrap_or_default();
        let t = cx.background_spawn(async move {
            let mut c = match rg {
                Some((x, y, w, h)) => shot.crop(x, y, w, h),
                None => shot.crop(0, 0, shot.w, shot.h),
            };
            if let Some((sh, (x0, y0, _, _))) = ann {
                crate::annot::apply(&mut c, &sh, x0, y0, s);
            }
            if let (Some((x0, y0, _, _)), false) = (region, trl.is_empty()) {
                paint_translation(&mut c, &trl, x0, y0, s);
            }
            c.save_and_copy().map(|f| (f, c.w, c.h))
        });
        cx.spawn(async move |_, cx| {
            let r = t.await;
            cx.update(|cx| {
                if let Some(h) = restore {
                    show(h);
                }
                if let (true, Ok((f, ..))) = (save_as, &r) {
                    ask_save(cx, f.clone());
                }
                match r {
                    Ok((f, w, h)) => {
                        crate::chup::say_pub(cx, format!("Đã chụp {w} × {h}, đã chép vào bộ nhớ đệm · {}", f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
                        crate::ganday::captured(cx, f);
                    }
                    Err(e) => crate::chup::fail_pub(cx, e),
                }
                crate::chup::reload(cx);
            });
        })
        .detach();
    }
}

impl Render for Ov {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vs = window.viewport_size();
        let (vw, vh) = (f32::from(vs.width), f32::from(vs.height));
        // 1.0.19: cửa sổ trải nhiều màn — tỉ lệ thật là của GPUI (có thể đổi sau WM_DPICHANGED); ảnh vẽ kín cửa sổ nên vẫn 1:1 điểm ảnh
        self.c.scale = window.scale_factor();
        let dim = rgba(0x000000a0);
        let mut root = div()
            .id("cv")
            .size_full()
            .relative()
            .cursor(match self.rz.map(|r| r.0).unwrap_or(self.hov) {
                0 if self.over_text || self.tanchor.is_some() => CursorStyle::IBeam,
                0 => CursorStyle::Crosshair,
                EN | ES => CursorStyle::ResizeUpDown,
                EW | EE => CursorStyle::ResizeLeftRight,
                e if e == EN | EW || e == ES | EE => CursorStyle::ResizeUpLeftDownRight,
                _ => CursorStyle::ResizeUpRightDownLeft,
            })
            .track_focus(&self.focus)
            .child(img(self.c.png.clone()).absolute().top_0().left_0().w(px(vw)).h(px(vh)))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if this.type_key(&e.keystroke, cx) {
                    return;
                }
                let m = &e.keystroke.modifiers;
                if this.edit.is_some() && !(m.control || m.alt || m.platform) {
                    use crate::annot::Kind::*;
                    let k = match e.keystroke.key.as_str() {
                        "a" => Some(Arrow),
                        "r" => Some(Rect),
                        "e" => Some(Ellipse),
                        "p" => Some(Pen),
                        "h" => Some(Marker),
                        "t" => Some(Text),
                        "n" => Some(Num),
                        "b" => Some(Blur),
                        _ => None,
                    };
                    if let Some(k) = k {
                        this.set_tool(k, cx);
                        return;
                    }
                    if e.keystroke.key == "v" {
                        this.show_orig(window, cx);
                        return;
                    }
                }
                match e.keystroke.key.as_str() {
                "escape" if this.tsel.is_some() => {
                    this.tsel = None; // bỏ bôi đen trước, Esc lần nữa mới đóng
                    cx.notify();
                }
                "escape" if this.pal || this.tr_menu => {
                    this.pal = false;
                    this.tr_menu = false;
                    cx.notify();
                }
                "escape" if this.txt => this.close_text(cx),
                "escape" => this.leave(window, cx),
                "s" if this.edit.is_some() && e.keystroke.modifiers.control => {
                    this.save_as = true;
                    let r = this.sel();
                    this.finish(r, false, window, cx)
                }
                "c" if this.tsel.is_some() && e.keystroke.modifiers.control => this.copy_sel(cx),
                "c" if this.edit.is_some() && e.keystroke.modifiers.control => {
                    let r = this.sel(); // không bôi đen chữ: chép cả ảnh như nút Copy
                    this.finish(r, false, window, cx)
                }
                "a" if this.text_on() && e.keystroke.modifiers.control => {
                    this.tsel = Some((0, this.words.len() - 1));
                    this.copy_sel(cx);
                }
                "enter" if this.edit.is_some() => {
                    let r = this.sel();
                    this.finish(r, false, window, cx)
                }
                "z" if this.edit.is_some() && e.keystroke.modifiers.control => {
                    if let Some(ed) = this.edit.as_mut() {
                        if let Some(sh) = ed.shapes.pop() {
                            ed.redo.push(sh);
                        }
                    }
                    cx.notify();
                }
                "y" if this.edit.is_some() && e.keystroke.modifiers.control => {
                    if let Some(ed) = this.edit.as_mut() {
                        if let Some(sh) = ed.redo.pop() {
                            ed.shapes.push(sh);
                        }
                    }
                    cx.notify();
                }
                "f" | "enter" if this.c.mode != 2 && this.edit.is_none() => this.finish(None, false, window, cx),
                _ => {}
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, window, cx| {
                let (x, y) = (f32::from(e.position.x), f32::from(e.position.y));
                if this.c.mode == 2 {
                    this.cur = (x, y);
                    this.pick(window, cx);
                    return;
                }
                let clicks = e.click_count;
                // đang gõ chữ: bấm ra ngoài = đặt chữ
                if this.edit.as_ref().is_some_and(|e| e.typing.is_some()) {
                    this.commit_typing();
                    cx.notify();
                    return;
                }
                // 1.0.20: bấm trên cạnh / góc → kéo lại vùng (như web)
                let e = this.edge_at(x, y);
                sys::log(format!("chup vung: bam ({x:.0},{y:.0}) canh={e} vung={:?} ti_le={}", this.sel(), this.c.scale));
                if let (true, Some(s0)) = (e != 0, this.sel()) {
                    this.pal = false;
                    this.tr_menu = false;
                    this.tr = None;
                    this.clear_text();
                    this.rz = Some((e, s0, (x, y)));
                    cx.notify();
                    return;
                }
                // đang hiện dấu chữ: kéo = bôi đen, nháy đúp = 1 từ, nháy ba = cả dòng (không vẽ hình)
                if this.text_on() {
                    this.pal = false;
                    this.tr_menu = false;
                    this.tsel = None;
                    this.tanchor = None;
                    if let Some(i) = textsel::hit(&this.words, x, y) {
                        match clicks {
                            0 | 1 => this.tanchor = Some(i),
                            2 => this.tsel = Some((i, i)),
                            _ => this.tsel = Some(textsel::line_range(&this.words, i)),
                        }
                        if this.tsel.is_some() {
                            this.copy_sel(cx);
                        }
                    }
                    cx.notify();
                    return;
                }
                if let (Some(ed), Some((x0, y0, x1, y1))) = (this.edit.as_mut(), this.drag.map(|(a, b, c, d)| (a.min(c), b.min(d), a.max(c), b.max(d)))) {
                    if x >= x0 && x <= x1 && y >= y0 && y <= y1 {
                        use crate::annot::*;
                        if ed.tool == Kind::Num {
                            let n = ed.shapes.iter().filter(|s| s.kind == Kind::Num).count() as u32 + 1;
                            ed.redo.clear();
                            ed.shapes.push(Shape::new(Kind::Num, (x, y), ed.color, WIDTHS[ed.wi], n));
                        } else if ed.tool == Kind::Text {
                            // n = 1: đang gõ (vẽ dấu nháy)
                            ed.typing = Some(Shape { st: ed.tst, ..Shape::new(Kind::Text, (x, y), ed.color, SIZES[ed.wi], 1) });
                            this.pal = false;
                        } else {
                            ed.cur = Some(Shape { st: if ed.tool == Kind::Arrow { ed.ast } else { 0 }, ..Shape::new(ed.tool, (x, y), ed.color, WIDTHS[ed.wi], 0) });
                        }
                        cx.notify();
                    }
                    return;
                }
                this.tr = None;
                this.clear_text();
                this.drag = Some((x, y, x, y));
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                this.cur = (f32::from(e.position.x), f32::from(e.position.y));
                if this.c.mode == 2 {
                    cx.notify();
                    return;
                }
                if this.rz.is_some() {
                    if e.pressed_button == Some(MouseButton::Left) {
                        this.resize_to(this.cur.0, this.cur.1);
                    } else {
                        this.rz = None; // thả chuột ngoài cửa sổ
                    }
                    cx.notify();
                    return;
                }
                let drawing = this.edit.as_ref().map(|e| e.cur.is_some()).unwrap_or(false);
                let h = if drawing { 0 } else { this.edge_at(this.cur.0, this.cur.1) };
                if h != this.hov {
                    this.hov = h;
                    cx.notify();
                }
                if this.text_on() {
                    let (x, y) = this.cur;
                    let over = h == 0 && textsel::hit(&this.words, x, y).is_some();
                    let mut sel = this.tsel;
                    if e.pressed_button != Some(MouseButton::Left) {
                        this.tanchor = None; // thả chuột ngoài cửa sổ
                    } else if let (Some(a), Some(b)) = (this.tanchor, textsel::nearest(&this.words, x, y)) {
                        // chỉ bấm, chưa rê sang từ khác và chưa kéo thì chưa bôi đen
                        sel = Some((a.min(b), a.max(b)));
                    }
                    if over != this.over_text || sel != this.tsel {
                        this.over_text = over;
                        this.tsel = sel;
                        cx.notify();
                    }
                    return;
                }
                if let Some(ed) = this.edit.as_mut() {
                    if let Some(sh) = ed.cur.as_mut() {
                        sh.drag(this.cur);
                        cx.notify();
                    }
                    return;
                }
                if let (Some(d), true) = (this.drag.as_mut(), e.pressed_button == Some(MouseButton::Left)) {
                    d.2 = f32::from(e.position.x);
                    d.3 = f32::from(e.position.y);
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, e: &MouseUpEvent, window, cx| {
                if this.c.mode == 2 {
                    return;
                }
                if let Some((_, s0, _)) = this.rz.take() {
                    this.resize_to(f32::from(e.position.x), f32::from(e.position.y));
                    // vùng quá nhỏ → trả lại vùng cũ (Cap.svelte up)
                    if this.sel().map(|(a, b, c, d)| c - a < 4. || d - b < 4.).unwrap_or(true) {
                        this.drag = Some(s0);
                    }
                    cx.notify();
                    return;
                }
                if this.text_on() {
                    if this.tanchor.take().is_some() {
                        this.copy_sel(cx);
                        cx.notify();
                    }
                    return;
                }
                if let Some(ed) = this.edit.as_mut() {
                    if let Some(sh) = ed.cur.take() {
                        ed.shapes.push(sh);
                        cx.notify();
                    }
                    return;
                }
                if let Some(d) = this.drag.as_mut() {
                    d.2 = f32::from(e.position.x);
                    d.3 = f32::from(e.position.y);
                }
                match this.sel() {
                    // 1.0.11: chụp thường (0) cũng hiện thanh công cụ sau khi khoanh (vẽ · copy chữ · dịch · xong) như bản Tauri cũ
                    Some((x0, y0, x1, y1)) if matches!(this.c.mode, 0 | 5) && x1 - x0 >= 20. && y1 - y0 >= 20. => {
                        sys::log("chup vung: vao che do ve");
                        this.edit = Some(Edit { shapes: vec![], redo: vec![], cur: None, tool: crate::annot::Kind::Arrow, color: crate::annot::COLORS[0], wi: 0, ast: 0, tst: 1, typing: None });
                        cx.notify();
                    }
                    Some((x0, y0, x1, y1)) if x1 - x0 >= 6. && y1 - y0 >= 6. => this.finish(Some((x0, y0, x1, y1)), false, window, cx),
                    Some(_) => this.finish(None, false, window, cx), // bấm không kéo = cả màn
                    None => {}
                }
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, _: &MouseDownEvent, window, cx| this.leave(window, cx)));
        if self.c.mode == 2 {
            let (cxp, cyp) = self.cur;
            let (n, cell) = (11i32, 12.0f32);
            let ls = n as f32 * cell;
            let (_, _, mr, mb) = self.mon(cxp, cyp);
            let lx = if cxp + 24. + ls > mr { cxp - 24. - ls } else { cxp + 24. };
            let ly = if cyp + 24. + ls + 40. > mb { cyp - 24. - ls - 40. } else { cyp + 24. };
            let (ppx, ppy) = ((cxp * self.c.scale) as i32, (cyp * self.c.scale) as i32);
            let mut grid = div().flex().flex_col().border_1().border_color(rgb(0x3a3a3c));
            for dy in -(n / 2)..=(n / 2) {
                let mut row = div().flex();
                for dx in -(n / 2)..=(n / 2) {
                    let c = self.pixel((ppx + dx) as f32 / self.c.scale, (ppy + dy) as f32 / self.c.scale);
                    let mut cellv = div().size(px(cell)).bg(rgb(((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32));
                    if dx == 0 && dy == 0 {
                        cellv = cellv.border_1().border_color(rgb(0xffffff));
                    }
                    row = row.child(cellv);
                }
                grid = grid.child(row);
            }
            let c = self.pixel(cxp, cyp);
            root = root.child(
                div().absolute().top(px(ly)).left(px(lx)).flex().flex_col().gap(px(4.)).child(grid).child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(8.))
                        .py(px(4.))
                        .rounded(px(999.))
                        .bg(rgb(0x1c1c1e))
                        .child(div().size(px(14.)).rounded(px(7.)).bg(rgb(((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32)).border_1().border_color(rgb(0x6a6a6c)))
                        .child(div().text_size(px(12.)).text_color(rgb(0xffffff)).child(crate::mau::hex(c))),
                ),
            );
        }
        match self.sel() {
            None => root = root.child(div().absolute().top_0().left_0().size_full().bg(if self.c.mode == 2 { rgba(0x00000000) } else { dim })),
            Some((x0, y0, x1, y1)) => {
                root = root
                    .child(div().absolute().top_0().left_0().w(px(vw)).h(px(y0)).bg(dim))
                    .child(div().absolute().top(px(y1)).left_0().w(px(vw)).h(px((vh - y1).max(0.))).bg(dim))
                    .child(div().absolute().top(px(y0)).left_0().w(px(x0)).h(px((y1 - y0).max(0.))).bg(dim))
                    .child(div().absolute().top(px(y0)).left(px(x1)).w(px((vw - x1).max(0.))).h(px((y1 - y0).max(0.))).bg(dim))
                    .child(div().absolute().top(px(y0)).left(px(x0)).w(px(x1 - x0)).h(px(y1 - y0)).border_1().border_color(rgb(0x5cfb78)))
                    .child(
                        div()
                            .absolute()
                            .top(px((y0 - 24.).max(2.)))
                            .left(px(x0))
                            .px(px(6.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(rgb(0x1c1c1e))
                            .text_size(px(11.))
                            .text_color(rgb(0xffffff))
                            .child(format!("{} × {}", ((x1 - x0) * self.c.scale).round(), ((y1 - y0) * self.c.scale).round())),
                    );
            }
        }
        // 1.0.25: Google Lens — tô dấu chữ OCR (như Lens / Live Text) + chữ dịch vẽ đè lên ảnh (như Lens Dịch)
        if self.txt && self.words.is_empty() && self.tr.as_ref().is_some_and(|t| t.show && t.words.is_empty()) {
            let w = self.tr.as_ref().map(|t| tr_words(&t.lines, window)).unwrap_or_default();
            if let Some(t) = self.tr.as_mut() {
                t.words = w.clone();
            }
            self.words = w;
        }
        if self.text_on() && !self.tr_shown() {
            for (x, y, w, h) in textsel::bands(&self.words, (0, self.words.len() - 1)) {
                root = root.child(div().absolute().left(px((x - 2.).max(0.))).top(px((y - 2.).max(0.))).w(px(w + 4.)).h(px(h + 4.)).rounded(px(3.)).bg(rgba(0xffffff2e)));
            }
        }
        if let Some(tr) = self.tr.as_ref().filter(|t| t.show) {
            for l in &tr.lines {
                let fs = fit_fs(&l.text, l.w, l.h);
                let pad = (l.h * 0.08).clamp(1.5, 4.);
                root = root.child(
                    div()
                        .absolute()
                        .left(px(l.x - pad))
                        .top(px(l.y - pad))
                        .w(px(l.w + pad * 2.))
                        .h(px(l.h + pad * 2.))
                        .bg(rgb(l.bg))
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .px(px(pad + 1.))
                        .child(
                            div()
                                .w_full()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_size(px(fs))
                                .line_height(px(fs * 1.12))
                                .text_color(rgb(l.fg))
                                .child(l.text.clone()),
                        ),
                );
            }
        }
        if let Some(r) = self.tsel.filter(|_| self.text_on()) {
            for (x, y, w, h) in textsel::bands(&self.words, r) {
                root = root.child(div().absolute().left(px((x - 2.).max(0.))).top(px((y - 2.).max(0.))).w(px(w + 4.)).h(px(h + 4.)).rounded(px(3.)).bg(rgba(0x3e8bff80)));
            }
        }
        let mut bar_y: Option<(f32, f32)> = None; // thanh công cụ đang chiếm hàng nào
        if let (Some(ed), Some((x0, y0, x1, y1))) = (self.edit.as_ref(), self.sel()) {
            use crate::annot::*;
            let mut all = ed.shapes.clone();
            all.extend(ed.cur.clone());
            all.extend(ed.typing.clone());
            let sel = (x0, y0, x1, y1);
            let all = all
                .into_iter()
                .map(|s| {
                    let t = mosaic(&s, sel, |x, y| {
                        let c = self.pixel(x, y);
                        [c[0], c[1], c[2]]
                    });
                    (s, t)
                })
                .collect();
            root = root.child(preview(all));
            // 1.0.20: 8 tay nắm kéo lại vùng (Cap.svelte: tròn trắng r 4.5, viền đen mờ)
            let (mx, my) = ((x0 + x1) / 2., (y0 + y1) / 2.);
            for (hx, hy) in [(x0, y0), (mx, y0), (x1, y0), (x1, my), (x1, y1), (mx, y1), (x0, y1), (x0, my)] {
                root = root.child(div().absolute().left(px(hx - 5.)).top(px(hy - 5.)).size(px(10.)).rounded(px(5.)).bg(rgb(0xffffff)).border_1().border_color(rgba(0x0000008c)));
            }
            // 1.0.12 — thanh 2 dòng giống web (Cap.svelte .cap-bar.cb2): trên = công cụ vẽ (icon) + nút màu/độ dày;
            // dưới = Copy chữ · Dịch | Hoàn tác · Khoanh lại · Bỏ | Xong · X
            let fg = rgb(0xc9c9cf);
            let btn = |id: &'static str, ico: &'static str, on: bool, name: &'static str| {
                div()
                    .id(id)
                    .size(px(30.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .cursor_pointer()
                    .when(on, |d| d.bg(rgba(0xffffff24)))
                    .hover(|s| s.bg(rgba(0xffffff14)))
                    .child(synk_ui::icons::icon(ico, 17., if on { rgb(0xffffff) } else { fg }))
                    .tooltip(tip(name))
            };
            const ICO: [&str; 8] = ["cb-arrow", "cb-rect", "cb-ellipse", "cb-pen", "cb-marker", "cb-text", "cb-num", "cb-blur"];
            const TID: [&str; 8] = ["t0", "t1", "t2", "t3", "t4", "t5", "t6", "t7"];
            let mut tools = div().flex().flex_1().justify_between().gap(px(1.)).p(px(2.)).rounded(px(12.)).bg(rgba(0xffffff0d));
            for (i, (k, name)) in KINDS.iter().enumerate() {
                let k = *k;
                let name = *name;
                tools = tools.child(btn(TID[i], ICO[i], ed.tool == k && !self.text_on(), name).on_mouse_down(MouseButton::Left, cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.set_tool(k, cx);
                })));
            }
            // kiểu của công cụ đang chọn, hiện ngay cạnh: mũi tên thẳng / cong / hai đầu / gấp khúc, chữ viền / nền bo / nền mờ
            if ed.tool == Kind::Arrow && !self.txt {
                tools = tools.child(div().w(px(1.)).h(px(20.)).my(px(5.)).flex_none().bg(rgba(0xffffff1f)));
                for (i, (ico, name)) in ARROWS.iter().enumerate() {
                    tools = tools.child(btn(["a0", "a1", "a2", "a3"][i], ico, ed.ast as usize == i, name).on_mouse_down(MouseButton::Left, cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        if let Some(e) = this.edit.as_mut() {
                            e.ast = i as u8;
                        }
                        cx.notify();
                    })));
                }
            }
            if ed.tool == Kind::Text && !self.txt {
                tools = tools.child(div().w(px(1.)).h(px(20.)).my(px(5.)).flex_none().bg(rgba(0xffffff1f)));
                for (i, name) in TEXTS.iter().enumerate() {
                    let on = ed.tst as usize == i;
                    let aa = div().px(px(5.)).rounded(px(6.)).text_size(px(13.)).line_height(px(20.)).font_weight(FontWeight::BOLD).child("Aa");
                    let aa = match i {
                        0 => aa.text_color(rgb(ed.color)).border_1().border_color(rgb(ed.color)),
                        1 => aa.text_color(rgb(ink(ed.color))).bg(rgb(ed.color)),
                        _ => aa.text_color(rgb(ed.color)).bg(rgba(0xffffff24)),
                    };
                    tools = tools.child(
                        div().id(("aa", i)).h(px(30.)).px(px(4.)).flex_none().flex().items_center().rounded(px(8.)).cursor_pointer().when(on, |d| d.bg(rgba(0xffffff3d))).hover(|s| s.bg(rgba(0xffffff24))).child(aa).tooltip(tip(*name)).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                if let Some(e) = this.edit.as_mut() {
                                    e.tst = i as u8;
                                    if let Some(t) = e.typing.as_mut() {
                                        t.st = i as u8;
                                    }
                                }
                                cx.notify();
                            }),
                        ),
                    );
                }
            }
            let palb = div()
                .id("pal")
                .h(px(32.))
                .px(px(6.))
                .flex_none()
                .flex()
                .items_center()
                .rounded(px(10.))
                .cursor_pointer()
                .bg(rgba(0xffffff12))
                .when(self.pal, |d| d.bg(rgba(0xffffff24)))
                .hover(|s| s.bg(rgba(0xffffff14)))
                // nét vẽ đúng màu + độ dày đang chọn (trước là chấm tròn đỏ, trông như nút quay)
                .child(synk_ui::icons::icon(["cb-nib0", "cb-nib1", "cb-nib2"][ed.wi.min(2)], 24., rgb(ed.color)))
                .child(synk_ui::icons::icon("cb-caret", 12., fg))
                .tooltip(tip("Màu và độ dày nét"))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.pal = !this.pal;
                    this.tr_menu = false;
                    cx.notify();
                }));
            let row1 = div().flex().items_center().gap(px(4.)).child(tools).child(palb);
            let sep = || div().w(px(1.)).h(px(20.)).mx(px(2.)).flex_none().bg(rgba(0xffffff1f));
            let act = |id: &'static str, ico: &'static str, name: &'static str, f: fn(&mut Ov, &mut Window, &mut Context<Ov>)| {
                btn(id, ico, false, name).on_mouse_down(MouseButton::Left, cx.listener(move |this, _: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    f(this, w, cx);
                }))
            };
            let ok = div()
                .id("ok")
                .h(px(32.))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(5.))
                .pl(px(9.))
                .pr(px(12.))
                .rounded(px(10.))
                .bg(rgb(0xB8EE8A))
                .cursor_pointer()
                .hover(|s| s.opacity(0.92))
                .child(synk_ui::icons::icon("cb-copy", 17., rgb(0x111111)))
                .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0x111111)).child("Copy"))
                .tooltip(tip("Copy ảnh (Enter hoặc Ctrl+C), dán được ngay bằng Ctrl+V. Ảnh cũng nằm trong thư viện"))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let r = this.sel();
                    this.finish(r, false, window, cx);
                }));
            let sv = div()
                .id("sv")
                .h(px(32.))
                .flex_none()
                .ml_auto()
                .flex()
                .items_center()
                .gap(px(5.))
                .pl(px(9.))
                .pr(px(12.))
                .rounded(px(10.))
                .bg(rgba(0xffffff1a))
                .cursor_pointer()
                .hover(|s| s.bg(rgba(0xffffff2e)))
                .child(synk_ui::icons::icon("cb-save", 17., rgb(0xffffff)))
                .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xffffff)).child("Lưu"))
                .tooltip(tip("Lưu ra ổ đĩa hoặc thư mục bạn chọn (Ctrl+S)"))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.save_as = true;
                    let r = this.sel();
                    this.finish(r, false, window, cx);
                }));
            let tr_on = self.tr_shown();
            let lab = |id: &'static str, ico: &'static str, on: bool, text: &'static str, name: &'static str| {
                btn(id, ico, on, name).w_auto().px(px(7.)).gap(px(5.)).child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(if on { rgb(0xffffff) } else { fg }).child(text))
            };
            let group2 = div()
                .flex()
                .flex_none()
                .gap(px(1.))
                .p(px(2.))
                .rounded(px(12.))
                .bg(rgba(0xffffff0d))
                // Chữ và Dịch mở cùng một thanh phía trên vùng chọn: chọn, chép, đổi qua lại gốc / bản dịch (như Snipping Tool)
                .child(lab("ocr", "cb-ocr", self.txt && !tr_on, "Chữ", "Chọn, chép chữ trong ảnh (V). Ảnh vùng chọn được gửi lên Google Lens để đọc chữ").on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    if this.txt && !this.tr_shown() {
                        this.close_text(cx);
                    } else {
                        this.show_orig(w, cx);
                    }
                })))
                .child(lab("tr", "cb-tr", self.txt && tr_on, if self.tr_busy { "Đang dịch" } else { "Dịch" }, "Dịch chữ trong ảnh rồi chọn, chép được. Ảnh vùng chọn được gửi lên Google Lens").on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    if this.txt && this.tr_shown() {
                        this.close_text(cx);
                    } else {
                        this.run_translate(w, cx);
                    }
                })))
                .child(act("lens", "cb-search", "Tìm ảnh này bằng Google Lens (ảnh được gửi lên Google)", |this, w, cx| {
                    this.c.mode = 6;
                    let r = this.sel();
                    this.finish(r, false, w, cx);
                }));
            // nút quay màn hình: đang quay = dừng; chưa quay = quay đúng vùng đang khoanh
            let rec_on = synk_core::rec::is_on();
            let recb = div()
                .id("cb-rec")
                .h(px(30.))
                .pl(px(10.))
                .pr(px(12.))
                .gap(px(6.))
                .flex_none()
                .flex()
                .items_center()
                .rounded(px(999.))
                .cursor_pointer()
                .bg(rgb(0xe5383b))
                .hover(|s| s.bg(rgb(0xf24a4d)))
                .child(div().size(px(9.)).flex_none().rounded(px(if rec_on { 2. } else { 5. })).bg(rgb(0xffffff)))
                .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xffffff)).child(if rec_on { "Dừng" } else { "Quay" }))
                .tooltip(tip(if rec_on { "Dừng quay màn hình" } else { "Quay màn hình vùng chọn (có thanh Dừng & lưu / Bỏ video khi đang quay)" }))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    this.start_record(w, cx);
                }));
            let row2 = div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(group2)
                .child(recb)
                .child(sep())
                .child(act("un", "cb-undo", "Hoàn tác (Ctrl+Z)", |this, _, cx| {
                    if let Some(e) = this.edit.as_mut() {
                        if let Some(sh) = e.shapes.pop() {
                            e.redo.push(sh);
                        }
                    }
                    cx.notify();
                }))
                .child(act("re", "cb-redo", "Làm lại (Ctrl+Y)", |this, _, cx| {
                    if let Some(e) = this.edit.as_mut() {
                        if let Some(sh) = e.redo.pop() {
                            e.shapes.push(sh);
                        }
                    }
                    cx.notify();
                }))
                .child(act("rs", "cb-resel", "Khoanh vùng khác", |this, _, cx| {
                    if this.keep_drawing(cx) {
                        return;
                    }
                    this.edit = None;
                    this.drag = None;
                    this.pal = false;
                    this.tr = None;
                    this.clear_text();
                    cx.notify();
                }))
                .child(sv)
                .child(ok)
                .child(act("x", "fly-x", "Bỏ ảnh này và thoát (Esc)", |this, w, cx| this.leave(w, cx)));
            let tb = div()
                .id("cb2")
                .absolute()
                .flex()
                .flex_col()
                .gap(px(4.))
                .p(px(6.))
                .rounded(px(16.))
                .bg(rgba(0x16161af7))
                .border_1()
                .border_color(rgba(0xffffff1f))
                .cursor_default()
                .child(row1)
                .child(row2);
            const BAR_H: f32 = 84.;
            // 1.0.20: 372 → 404 — hàng dưới cần ~398 px (nhóm chữ 119 · 4 nút 120 · Xong ~73 · ✕ 30 · 2 vạch · khe 4), trước đó ✕ lòi ra ngoài mép
            // thêm nút Quay màn hình (30 + khe 4) → 438
            // Chữ + Dịch có nhãn, nút Quay, Lưu, Copy → 580
            const BAR_W: f32 = 580.;
            // 1.0.19: bám màn chứa đáy-giữa vùng chọn (vùng có thể trải 2 màn; khoảng trống giữa 2 màn lệch cỡ không hiện được)
            let (ml, mt, mr, mb) = self.mon((x0 + x1) / 2., y1.min(vh - 1.));
            let below = y1 + 10. + BAR_H < mb;
            let ty = if below {
                y1 + 10.
            } else if y0 - 10. - BAR_H > mt {
                y0 - 10. - BAR_H
            } else {
                y1.min(mb) - BAR_H - 8.
            };
            let half = BAR_W.min(mr - ml - 16.) / 2.;
            let tx = ((x0 + x1) / 2.).min(mr - 8. - half).max(ml + 8. + half) - half;
            bar_y = Some((ty, ty + BAR_H));
            root = root.child(tb.w(px(BAR_W)).top(px(ty)).left(px(tx)));
            // menu ▾ Dịch sang (Cap.svelte .cap-menu): Tiếng Việt / English + Dịch bằng Google Lens (trong app / trình duyệt)
            // thanh Chữ: trên vùng chọn, hết chỗ (hoặc thanh công cụ đã nằm trên) thì vào trong mép trên
            const TX_W: f32 = 404.;
            let txy = if y0 - 54. > mt && ty > y0 { y0 - 54. } else { (y0 + 10.).max(mt + 8.) };
            let txx = ((x0 + x1) / 2.).min(mr - 8. - TX_W / 2.).max(ml + 8. + TX_W / 2.) - TX_W / 2.;
            if self.txt {
                let pill = |id: &'static str, on: bool, text: &'static str| {
                    div()
                        .id(id)
                        .h(px(24.))
                        .px(px(11.))
                        .flex()
                        .items_center()
                        .rounded(px(999.))
                        .cursor_pointer()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .map(|d| if on { d.bg(rgb(0xf4f4f5)).text_color(rgb(0x111111)) } else { d.text_color(rgb(0xe4e4e7)).hover(|s| s.bg(rgba(0xffffff14))) })
                        .child(text)
                };
                root = root.child(
                    div()
                        .id("cap-tx")
                        .absolute()
                        .top(px(txy))
                        .left(px(txx))
                        .w(px(TX_W))
                        .h(px(44.))
                        .px(px(6.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .rounded(px(999.))
                        .bg(rgba(0x18181bf7))
                        .border_1()
                        .border_color(rgba(0xffffff1f))
                        .cursor_default()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(lab("tx-copy", "cb-copy", false, "Chép hết", "Chép toàn bộ phần đang hiện").rounded(px(999.)).on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.copy_all(cx);
                        })))
                        .child(
                            div()
                                .flex()
                                .p(px(3.))
                                .rounded(px(999.))
                                .bg(rgba(0xffffff14))
                                .child(pill("tx-src", !tr_on, if self.ocr_busy { "Đang đọc" } else { "Bản gốc" }).on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, w, cx| {
                                    cx.stop_propagation();
                                    this.show_orig(w, cx);
                                })))
                                .child(pill("tx-tr", tr_on, if self.tr_busy { "Đang dịch" } else { "Bản dịch" }).on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, w, cx| {
                                    cx.stop_propagation();
                                    this.run_translate(w, cx);
                                }))),
                        )
                        .child(lab("tx-lang", "cb-caret", self.tr_menu, if crate::chup::tr_en(cx) { "English" } else { "Tiếng Việt" }, "Dịch sang ngôn ngữ nào").rounded(px(999.)).on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.tr_menu = !this.tr_menu;
                            this.pal = false;
                            cx.notify();
                        })))
                        .child(btn("tx-x", "fly-x", false, "Đóng phần chữ (Esc)").on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.close_text(cx);
                        }))),
                );
            }
            if self.tr_menu {
                const MENU_H: f32 = 206.;
                let my = (txy + 50.).min(mb - MENU_H - 4.).max(mt + 4.);
                let tx = txx + TX_W - 314.;
                let en = crate::chup::tr_en(cx);
                let item = |id: &'static str, on: bool, text: &'static str| {
                    div()
                        .id(id)
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .h(px(28.))
                        .px(px(8.))
                        .rounded(px(8.))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgba(0xffffff14)))
                        .text_size(px(12.5))
                        .text_color(rgb(0xe6e6ea))
                        .child(div().w(px(16.)).flex_none().when(on, |d| d.child(synk_ui::icons::icon("cb-check", 14., rgb(0xB8EE8A)))))
                        .child(text)
                };
                root = root.child(
                    div()
                        .id("cap-menu")
                        .absolute()
                        .top(px(my))
                        .left(px(tx))
                        .w(px(314.))
                        .flex()
                        .flex_col()
                        .p(px(6.))
                        .rounded(px(12.))
                        .bg(rgba(0x18181bfa))
                        .border_1()
                        .border_color(rgba(0xffffff1f))
                        .cursor_default()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(div().px(px(8.)).py(px(3.)).text_size(px(11.)).text_color(rgb(0x8e8e96)).child("Dịch sang"))
                        .child(item("to-vi", !en, "Tiếng Việt (tự nhận ngôn ngữ gốc)").on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, w, cx| {
                            cx.stop_propagation();
                            crate::chup::set_tr_en(cx, false);
                            this.tr_menu = false;
                            if this.tr.is_some() {
                                this.tr = None;
                                this.run_translate(w, cx);
                            }
                            cx.notify();
                        })))
                        .child(item("to-en", en, "English").on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, w, cx| {
                            cx.stop_propagation();
                            crate::chup::set_tr_en(cx, true);
                            this.tr_menu = false;
                            if this.tr.is_some() {
                                this.tr = None;
                                this.run_translate(w, cx);
                            }
                            cx.notify();
                        })))
                        .child(div().mx(px(6.)).my(px(3.)).h(px(1.)).bg(rgba(0xffffff14)))
                        .child(item("lens-tr", false, "Dịch bằng Google Lens · vẽ đè lên ảnh").on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, w, cx| {
                            cx.stop_propagation();
                            this.tr_menu = false;
                            this.tr = None;
                            this.run_translate(w, cx);
                        })))
                        .child(item("lens-web", false, "Mở Google Lens trong trình duyệt — dịch trang").on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, w, cx| {
                            cx.stop_propagation();
                            this.tr_menu = false;
                            this.c.mode = 7;
                            let r = this.sel();
                            this.finish(r, false, w, cx);
                        })))
                        .child(div().px(px(8.)).pt(px(5.)).pb(px(3.)).text_size(px(10.5)).line_height(px(14.)).text_color(rgb(0x9a9aa3)).child("Ảnh vùng chọn được gửi lên Google Lens khi Dịch / Copy chữ / tìm ảnh.")),
                );
            }
            // bảng màu + độ dày (web .cap-pal): mở dưới thanh, sát đáy thì mở lên trên
            if self.pal {
                let mut colors = div().flex().gap(px(4.)).justify_center();
                for (i, c) in COLORS.iter().enumerate() {
                    let c = *c;
                    let on = ed.color == c;
                    colors = colors.child(
                        div()
                            .id(["c0", "c1", "c2", "c3", "c4", "c5"][i])
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(8.))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(0xffffff14)))
                            .child(div().size(px(18.)).rounded(px(9.)).bg(rgb(c)).map(|d| if on { d.border_2().border_color(rgb(0xffffff)) } else { d.border_1().border_color(rgba(0xffffff40)) }))
                            .tooltip(tip(format!("#{:06X}", c)))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                if let Some(e) = this.edit.as_mut() {
                                    e.color = c;
                                    if let Some(t) = e.typing.as_mut() {
                                        t.color = c;
                                    }
                                }
                                cx.notify();
                            })),
                    );
                }
                let mut widths = div().flex().gap(px(4.)).justify_center();
                for i in 0..WIDTHS.len() {
                    let on = ed.wi == i;
                    let s = 4. + i as f32 * 3.;
                    widths = widths.child(
                        div()
                            .id(("wd", i))
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(8.))
                            .cursor_pointer()
                            .when(on, |d| d.bg(rgba(0xffffff24)))
                            .hover(|s| s.bg(rgba(0xffffff14)))
                            .child(div().size(px(s)).rounded(px(s / 2.)).bg(if on { rgb(0xffffff) } else { fg }))
                            .tooltip(tip(format!("Độ dày nét: {}", ["mảnh", "vừa", "dày"][i])))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                if let Some(e) = this.edit.as_mut() {
                                    e.wi = i;
                                    if let Some(t) = e.typing.as_mut() {
                                        t.w = SIZES[i];
                                    }
                                }
                                cx.notify();
                            })),
                    );
                }
                const PAL_H: f32 = 86.;
                let py = if below && ty + BAR_H + 8. + PAL_H < mb { ty + BAR_H + 8. } else { (ty - 8. - PAL_H).max(mt + 4.) };
                root = root.child(
                    div()
                        .id("cap-pal")
                        .absolute()
                        .top(px(py))
                        .left(px(tx))
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .p(px(8.))
                        .rounded(px(12.))
                        .bg(rgba(0x18181bfa))
                        .border_1()
                        .border_color(rgba(0xffffff1f))
                        .cursor_default()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(colors)
                        .child(widths),
                );
            }
        }
        if self.drag.is_none() {
            // 1.0.19: dòng gợi ý hiện giữa màn đang có con trỏ
            let (ml, mt, mr, _) = self.mon(self.cur.0, self.cur.1);
            let rec_on = synk_core::rec::is_on();
            // nút quay ngay trong dòng gợi ý (chưa khoanh vùng): quay cả màn đang có con trỏ; đang quay thì dừng
            let rec_hint = (self.c.mode != 2).then(|| {
                div()
                    .id("rec-hint")
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .ml(px(6.))
                    .px(px(9.))
                    .py(px(3.))
                    .rounded(px(999.))
                    .bg(rgba(0xd94848e6))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0xe35a5a)))
                    .child(synk_ui::icons::icon(if rec_on { "cb-ok" } else { "cp-cam" }, 13., rgb(0xffffff)))
                    .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xffffff)).child(if rec_on { "Dừng quay" } else { "Quay màn hình" }))
                    .tooltip(tip(if rec_on { "Dừng quay màn hình" } else { "Quay màn hình cả màn đang có con trỏ (có thanh Dừng & lưu / Bỏ video khi đang quay)" }))
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, w, cx| {
                        cx.stop_propagation();
                        this.start_record(w, cx);
                    }))
            });
            root = root.child(
                div()
                    .absolute()
                    .top(px(mt + 24.))
                    .left(px((ml + mr) / 2. - 370.))
                    .w(px(740.))
                    .py(px(5.))
                    .pl(px(14.))
                    .pr(px(if rec_hint.is_some() { 5. } else { 14. }))
                    .rounded(px(999.))
                    .bg(rgb(0x1c1c1e))
                    .text_size(px(12.))
                    .text_color(rgb(0xffffff))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .child(div().min_w_0().whitespace_nowrap().overflow_hidden().child(match self.c.mode { 1 => "Kéo chọn vùng để QUAY · F = cả màn · Esc = huỷ", 5 => "Kéo chọn vùng để chụp rồi VẼ CHÚ THÍCH · Esc = huỷ", 2 => "Rê chuột tới màu cần hút · bấm = chép HEX · Esc = huỷ", _ => "Kéo chọn vùng → vẽ · Google Lens: chép chữ · dịch (vẽ đè) · tìm ảnh · F = cả màn · Esc = huỷ" }))
                    .when_some(rec_hint, |d, b| d.child(b)),
            );
        }
        // hiện cả khi đã khoanh vùng (Đang dịch, Lỗi dịch, Đã chép…): lúc đó nằm sát đáy màn cho khỏi che ảnh
        if !self.notice.is_empty() {
            let (nx, ny) = self.sel().map(|r| ((r.0 + r.2) / 2., r.3.min(vh - 1.))).unwrap_or(self.cur);
            let (ml, mt, mr, mb) = self.mon(nx, ny);
            // không đè lên thanh công cụ: thử đáy, rồi đỉnh, rồi giữa màn
            let free = |t: f32| bar_y.is_none_or(|(a, b)| t + 40. < a || t > b + 6.);
            let top = if self.drag.is_none() { mt + 58. } else { [mb - 64., mt + 16., (mt + mb) / 2.].into_iter().find(|t| free(*t)).unwrap_or(mb - 64.) };
            root = root.child(
                div()
                    .absolute()
                    .top(px(top))
                    .left(px((ml + mr) / 2. - 290.))
                    .w(px(580.))
                    .py(px(6.))
                    .rounded(px(999.))
                    .bg(rgba(0x1f2a1cff))
                    .border_1()
                    .border_color(rgba(0xB8EE8A66))
                    .text_size(px(12.))
                    .text_color(rgb(0xB8EE8A))
                    .flex()
                    .justify_center()
                    .child(self.notice.clone()),
            );
        }
        root
    }
}
