//! Copy chữ (Windows OCR, offline) + Dịch (Google Dịch không cần khoá) — port từ app/src-tauri/src/dich.rs.
//! Chỉ gửi chữ ra ngoài khi người dùng bấm Dịch.
use windows::core::HSTRING;
use windows::Foundation::Uri;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{DataWriter, UnicodeEncoding};
use windows::Web::Http::{HttpClient, HttpStringContent};

pub struct OcrLine {
    pub text: String,
    pub h: f32,
    /// từng từ kèm khung (px của ảnh đưa vào)
    pub words: Vec<(String, [f32; 4])>,
}
pub struct OcrOut {
    pub lines: Vec<OcrLine>,
    pub lang: String,
}

fn e2s(e: windows::core::Error) -> String {
    format!("{} ({:#x})", e.message(), e.code().0)
}

/// đọc chữ từ ảnh RGBA (w×h). Ảnh nhỏ phóng ×2; chữ ra nhỏ thì đọc lại ×2.
pub fn ocr_rgba(rgba: &[u8], w: i32, h: i32) -> Result<OcrOut, String> {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    if w < 8 || h < 8 {
        return Err("vùng ảnh quá nhỏ để đọc chữ".into());
    }
    let mut bgra = rgba.to_vec();
    for p in bgra.chunks_exact_mut(4) {
        p.swap(0, 2);
        p[3] = 255;
    }
    let first = if w.max(h) <= 1000 { 2 } else { 1 };
    let mut out = ocr_bgra(&bgra, w as u32, h as u32, first)?;
    if first == 1 && w.max(h) <= 4000 {
        let mut hs: Vec<f32> = out.lines.iter().map(|l| l.h).collect();
        hs.sort_by(|a, b| a.total_cmp(b));
        if hs.get(hs.len() / 2).map(|&m| m < 13.0).unwrap_or(false) {
            out = ocr_bgra(&bgra, w as u32, h as u32, 2)?;
        }
    }
    Ok(out)
}

/// phóng ×2 song tuyến (chữ nhỏ OCR đọc chính xác hơn hẳn)
fn up2(src: &[u8], w: usize, h: usize) -> Vec<u8> {
    let (ow, oh) = (w * 2, h * 2);
    let mut o = vec![0u8; ow * oh * 4];
    for oy in 0..oh {
        let fy = ((oy as f32 + 0.5) / 2.0 - 0.5).max(0.0);
        let (y0, ty) = (fy as usize, fy.fract());
        let y1 = (y0 + 1).min(h - 1);
        for ox in 0..ow {
            let fx = ((ox as f32 + 0.5) / 2.0 - 0.5).max(0.0);
            let (x0, tx) = (fx as usize, fx.fract());
            let x1 = (x0 + 1).min(w - 1);
            for c in 0..4 {
                let g = |xx: usize, yy: usize| src[(yy * w + xx) * 4 + c] as f32;
                let v = (g(x0, y0) * (1.0 - tx) + g(x1, y0) * tx) * (1.0 - ty) + (g(x0, y1) * (1.0 - tx) + g(x1, y1) * tx) * ty;
                o[(oy * ow + ox) * 4 + c] = v as u8;
            }
        }
    }
    o
}

fn ocr_bgra(bgra: &[u8], w: u32, h: u32, sc: u32) -> Result<OcrOut, String> {
    if sc == 2 {
        let big = up2(bgra, w as usize, h as usize);
        return ocr_raw(&big, w * 2, h * 2, 2.0);
    }
    ocr_raw(bgra, w, h, 1.0)
}

fn ocr_raw(bgra: &[u8], w: u32, h: u32, sc: f32) -> Result<OcrOut, String> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .or_else(|_| OcrEngine::TryCreateFromLanguage(&Language::CreateLanguage(&HSTRING::from("en-US"))?))
        .map_err(|_| "Windows chưa có gói nhận chữ (OCR). Cài Ngôn ngữ › English trong Cài đặt Windows.".to_string())?;
    let lang = engine.RecognizerLanguage().and_then(|l| l.LanguageTag()).map(|t| t.to_string()).unwrap_or_default();
    let wr = DataWriter::new().map_err(e2s)?;
    wr.WriteBytes(bgra).map_err(e2s)?;
    let buf = wr.DetachBuffer().map_err(e2s)?;
    let bmp = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(&buf, BitmapPixelFormat::Bgra8, w as i32, h as i32, BitmapAlphaMode::Premultiplied).map_err(e2s)?;
    let res = engine.RecognizeAsync(&bmp).map_err(e2s)?.get().map_err(e2s)?;
    let mut lines = vec![];
    for l in res.Lines().map_err(e2s)? {
        let mut hmax = 0f32;
        let mut words = vec![];
        for wd in l.Words().map_err(e2s)? {
            let r = wd.BoundingRect().map_err(e2s)?;
            hmax = hmax.max(r.Height / sc);
            words.push((wd.Text().map(|t| t.to_string()).unwrap_or_default(), [r.X / sc, r.Y / sc, r.Width / sc, r.Height / sc]));
        }
        if !words.is_empty() {
            lines.push(OcrLine { text: l.Text().map(|t| t.to_string()).unwrap_or_default(), h: hmax, words });
        }
    }
    Ok(OcrOut { lines, lang })
}

/* ------------------------------ dịch ------------------------------ */

fn form_enc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

const GTX: &str = "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&dt=t&tl=";

fn gtx(client: &HttpClient, text: &str, to: &str) -> Result<(String, String), String> {
    let url = format!("{GTX}{}", form_enc(to));
    let body = HttpStringContent::CreateFromStringWithEncodingAndMediaType(&HSTRING::from(format!("q={}", form_enc(text))), UnicodeEncoding::Utf8, &HSTRING::from("application/x-www-form-urlencoded")).map_err(e2s)?;
    let resp = client.PostAsync(&Uri::CreateUri(&HSTRING::from(url)).map_err(e2s)?, &body).map_err(e2s)?.get().map_err(|e| format!("không kết nối được Google Dịch: {}", e.message()))?;
    let code = resp.StatusCode().map_err(e2s)?.0;
    if !(200..300).contains(&code) {
        return Err(if code == 429 { "Google Dịch tạm chặn vì gọi quá nhiều (mã 429) — thử lại sau ít phút".into() } else { format!("Google Dịch trả mã {code}") });
    }
    let s = resp.Content().map_err(e2s)?.ReadAsStringAsync().map_err(e2s)?.get().map_err(e2s)?.to_string();
    let v: serde_json::Value = serde_json::from_str(&s).map_err(|_| "Google Dịch trả dữ liệu lạ".to_string())?;
    let mut out = String::new();
    for seg in v.get(0).and_then(|a| a.as_array()).ok_or("Google Dịch trả dữ liệu lạ")? {
        if let Some(t) = seg.get(0).and_then(|t| t.as_str()) {
            out.push_str(t);
        }
    }
    let src = v.get(2).and_then(|s| s.as_str()).unwrap_or("").to_string();
    Ok((out, src))
}

/// dịch nhiều dòng (ngăn bằng xuống dòng) → bản dịch nối lại + ngôn ngữ nguồn Google nhận ra
pub fn translate(text: &str, to: &str) -> Result<(String, String), String> {
    let to = if matches!(to, "vi" | "en" | "ja" | "ko" | "zh-CN" | "fr" | "de") { to } else { "vi" };
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let client = HttpClient::new().map_err(e2s)?;
    gtx(&client, text, to).or_else(|_| gtx(&client, text, to))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "cần mạng"]
    fn thu_dich() {
        let r = super::translate("Hello world
Good morning, how are you?", "vi");
        println!("DỊCH: {r:?}");
        assert!(r.is_ok());
    }

    #[test]
    #[ignore = "cần mạng + ảnh thử"]
    fn thu_ocr_dich() {
        let f = std::fs::File::open(std::env::var("OCR_PNG").unwrap()).unwrap();
        let mut r = png::Decoder::new(std::io::BufReader::new(f)).read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let i = r.next_frame(&mut buf).unwrap();
        let px: Vec<u8> = match i.color_type {
            png::ColorType::Rgba => buf[..i.buffer_size()].to_vec(),
            _ => buf[..i.buffer_size()].chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        };
        let o = super::ocr_rgba(&px, i.width as i32, i.height as i32).unwrap();
        println!("OCR {} dòng ({})", o.lines.len(), o.lang);
        for l in o.lines.iter().take(8) { println!("  {}", l.text); }
        println!("DỊCH: {:?}", super::translate("Hello world\nGood morning", "vi"));
    }
}


// ---------------------------------------------------------------- Google Lens (1.0.14, chép từ bản Tauri cap_lens)

fn b64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18 & 63) as usize] as char);
        o.push(T[(n >> 12 & 63) as usize] as char);
        o.push(if c.len() > 1 { T[(n >> 6 & 63) as usize] as char } else { '=' });
        o.push(if c.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    o
}

/// Gửi ảnh (PNG hoặc JPEG) lên Google Lens: ghi trang HTML tạm (tự POST ảnh lên lens.google.com) rồi mở bằng trình duyệt mặc định.
/// `translate` = mở để dịch (trang Lens mở ra thì bấm thẻ Dịch).
pub fn lens(img: &[u8], translate: bool) -> Result<(), String> {
    if img.len() < 64 || img.len() > 12_000_000 {
        return Err("ảnh không hợp lệ".into());
    }
    let mime = if img.starts_with(&[0x89, b'P', b'N', b'G']) { "image/png" } else { "image/jpeg" };
    let dir = std::env::temp_dir().join("synk-lens");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            if e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() > 86_400) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let file = dir.join(format!("lens-{t}.html"));
    let html = LENS_HTML
        .replace("{{ACTION}}", "https://lens.google.com/v3/upload?hl=vi")
        .replace("{{MIME}}", mime)
        .replace("{{B64}}", &b64(img))
        .replace("{{MODE}}", if translate { "Dịch bằng Google Lens — trang Lens mở ra thì bấm thẻ <b>Dịch</b>" } else { "Tìm bằng Google Lens" });
    std::fs::write(&file, html).map_err(|e| e.to_string())?;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let w = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (op, f) = (w("open"), w(&file.display().to_string()));
    let r = unsafe { ShellExecuteW(None, PCWSTR(op.as_ptr()), PCWSTR(f.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if r.0 as isize <= 32 {
        return Err("không mở được trình duyệt".into());
    }
    Ok(())
}

const LENS_HTML: &str = r#"<!doctype html><html lang="vi"><head><meta charset="utf-8"><title>S.ynk → Google Lens</title>
<style>body{font:15px "Segoe UI",sans-serif;background:#111;color:#ddd;display:grid;place-items:center;min-height:100vh;margin:0}
.c{text-align:center;max-width:640px}img{max-width:100%;max-height:50vh;border-radius:10px;margin:18px 0}a,button{color:#B8EE8A}
button{background:#222;border:1px solid #444;border-radius:8px;padding:8px 16px;font:inherit;cursor:pointer}</style></head>
<body><div class="c"><b>{{MODE}}</b><div id="m">Đang gửi ảnh lên Google Lens…</div><img id="p" alt="">
<form id="f" method="POST" enctype="multipart/form-data" action="{{ACTION}}"><input type="file" name="encoded_image" id="i" hidden></form>
<div id="x" hidden>Không tự chuyển được? <button id="b">Gửi lại</button> hoặc mở <a href="https://lens.google.com/">lens.google.com</a> rồi kéo ảnh này vào.</div></div>
<script>
const src="data:{{MIME}};base64,{{B64}}";document.getElementById('p').src=src;
async function go(){try{const blob=await (await fetch(src)).blob();const f=new File([blob],"synk.{{MIME}}".replace("image/",""),{type:"{{MIME}}"});
const dt=new DataTransfer();dt.items.add(f);document.getElementById('i').files=dt.files;document.getElementById('f').submit();}
catch(e){document.getElementById('m').textContent='Trình duyệt chặn tự gửi ảnh.';}setTimeout(()=>document.getElementById('x').hidden=false,4000);}
document.getElementById('b').onclick=go;go();
</script></body></html>"#;
