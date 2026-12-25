//! Google Lens (endpoint Chrome Lens overlay dùng): đọc chữ + dịch ảnh, trả vị trí từng dòng để vẽ đè lên ảnh
//! như Google Lens. Dùng khoá công khai của Chrome Lens (cùng cách chrome-lens-py). Chỉ gửi ảnh khi người dùng
//! bấm Dịch / Copy chữ / Lens.

use crate::textsel::Word;
use windows::core::HSTRING;
use windows::Foundation::Uri;
use windows::Storage::Streams::{DataReader, DataWriter};
use windows::Web::Http::{HttpBufferContent, HttpClient, HttpMethod, HttpRequestMessage};

const URL: &str = "https://lensfrontend-pa.googleapis.com/v1/crupload";
const KEY: &str = "AIzaSyDr2UxVnv_U85AbhhY8XSHSIavUW0DC-sY";
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

/// Một dòng chữ trong ảnh: toạ độ chuẩn hoá 0..1 (x, y = góc trên-trái); fg/bg = RGB (0 = chưa có, chỗ vẽ tự lấy màu ảnh).
#[derive(Clone, Debug)]
pub struct LensLine {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub fg: u32,
    pub bg: u32,
}

pub struct LensOut {
    /// chữ đọc được (các dòng nối bằng xuống dòng)
    pub text: String,
    /// ngôn ngữ Google nhận ra (vi, en, …)
    pub lang: String,
    /// bản dịch đầy đủ ("" nếu không yêu cầu dịch hoặc ảnh không có chữ)
    pub translated: String,
    /// ngôn ngữ đích thực tế đã dịch ("" nếu không dịch)
    pub to: String,
    /// tự đổi ngôn ngữ đích (nguồn trùng đích → dịch sang ngôn ngữ kia)
    pub switched: bool,
    /// có bản dịch: các dòng đã dịch kèm khung dòng gốc; không có: các dòng chữ gốc kèm khung
    pub lines: Vec<LensLine>,
    /// từng từ của chữ gốc kèm khung 0..1, theo thứ tự đọc (để bôi đen)
    pub words: Vec<Word>,
}

fn e2s(e: windows::core::Error) -> String {
    format!("{} ({:#x})", e.message(), e.code().0)
}

/* ------------------------------ protobuf nhỏ (chỉ wire cần dùng) ------------------------------ */

fn pv(out: &mut Vec<u8>, mut n: u64) {
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            out.push(b);
            break;
        }
        out.push(b | 0x80);
    }
}
fn ptag(out: &mut Vec<u8>, f: u32, wire: u8) {
    pv(out, ((f as u64) << 3) | wire as u64);
}
fn pvar(out: &mut Vec<u8>, f: u32, v: u64) {
    ptag(out, f, 0);
    pv(out, v);
}
fn pbytes(out: &mut Vec<u8>, f: u32, b: &[u8]) {
    ptag(out, f, 2);
    pv(out, b.len() as u64);
    out.extend_from_slice(b);
}
fn pstr(out: &mut Vec<u8>, f: u32, s: &str) {
    if !s.is_empty() {
        pbytes(out, f, s.as_bytes());
    }
}
fn pmsg(out: &mut Vec<u8>, f: u32, b: &[u8]) {
    pbytes(out, f, b);
}

#[derive(Clone, Copy)]
enum Val<'a> {
    V(u64),
    F32(u32),
    B(&'a [u8]),
}

fn read_varint(b: &[u8], mut p: usize) -> Option<(u64, usize)> {
    let mut v = 0u64;
    let mut s = 0;
    loop {
        let c = *b.get(p)?;
        p += 1;
        v |= ((c & 0x7f) as u64) << s;
        if c & 0x80 == 0 {
            return Some((v, p));
        }
        s += 7;
        if s >= 64 {
            return None;
        }
    }
}

/// duyệt field của 1 message; trả false nếu dữ liệu hỏng
fn walk<'a>(b: &'a [u8], mut f: impl FnMut(u32, Val<'a>)) -> bool {
    let mut p = 0;
    while p < b.len() {
        let Some((key, np)) = read_varint(b, p) else { return false };
        p = np;
        let field = (key >> 3) as u32;
        let wire = (key & 7) as u8;
        p = match wire {
            0 => {
                let Some((v, np)) = read_varint(b, p) else { return false };
                f(field, Val::V(v));
                np
            }
            1 => {
                if p + 8 > b.len() {
                    return false;
                }
                p + 8
            }
            2 => {
                let Some((len, np)) = read_varint(b, p) else { return false };
                let len = len as usize;
                if np + len > b.len() {
                    return false;
                }
                f(field, Val::B(&b[np..np + len]));
                np + len
            }
            5 => {
                if p + 4 > b.len() {
                    return false;
                }
                let v = u32::from_le_bytes(b[p..p + 4].try_into().unwrap());
                f(field, Val::F32(v));
                p + 4
            }
            _ => return false,
        };
    }
    true
}

fn s_of(v: Val) -> String {
    match v {
        Val::B(b) => String::from_utf8_lossy(b).to_string(),
        _ => String::new(),
    }
}

fn rand64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    h.write_u32(std::process::id());
    h.finish() & 0x7fff_ffff_ffff_ffff
}

fn now_usec() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros() as u64).unwrap_or(0)
}

/// body protobuf `LensOverlayServerRequest` (objects_request: ảnh + bộ lọc OCR/dịch) — giống Chrome Lens overlay
fn build_request(img: &[u8], mime: &str, w: u32, h: u32, target: Option<&str>) -> Vec<u8> {
    let mut rid = Vec::new();
    pvar(&mut rid, 1, rand64()); // uuid
    pvar(&mut rid, 2, 1); // sequence_id
    pvar(&mut rid, 3, 1); // image_sequence_id
    pvar(&mut rid, 7, now_usec()); // time_usec
    if mime != "image/jpeg" {
        pstr(&mut rid, 13, mime);
    }

    let mut locale = Vec::new();
    pstr(&mut locale, 2, "US");
    pstr(&mut locale, 3, "America/New_York");

    let mut flt = Vec::new();
    match target {
        Some(t) => {
            pvar(&mut flt, 1, 2); // TRANSLATE
            let mut tr = Vec::new();
            pstr(&mut tr, 1, t);
            pmsg(&mut flt, 3, &tr);
        }
        None => pvar(&mut flt, 1, 7), // AUTO_FILTER
    }
    let mut filters = Vec::new();
    pmsg(&mut filters, 1, &flt);

    let mut render = Vec::new();
    pvar(&mut render, 2, 14); // RENDERING_ENV_LENS_OVERLAY

    let mut cc = Vec::new();
    pvar(&mut cc, 1, 3); // PLATFORM_WEB
    pvar(&mut cc, 2, 4); // SURFACE_CHROMIUM
    pmsg(&mut cc, 4, &locale);
    pmsg(&mut cc, 17, &filters);
    pmsg(&mut cc, 20, &render);

    let mut ctx = Vec::new();
    pmsg(&mut ctx, 3, &rid);
    pmsg(&mut ctx, 4, &cc);

    let mut payload = Vec::new();
    pbytes(&mut payload, 1, img);
    let mut meta = Vec::new();
    pvar(&mut meta, 1, w as u64);
    pvar(&mut meta, 2, h as u64);
    let mut image_data = Vec::new();
    pmsg(&mut image_data, 1, &payload);
    pmsg(&mut image_data, 3, &meta);

    let mut objects = Vec::new();
    pmsg(&mut objects, 1, &ctx);
    pmsg(&mut objects, 3, &image_data);

    let mut req = Vec::new();
    pmsg(&mut req, 1, &objects);
    req
}

/* ------------------------------ đọc phản hồi ------------------------------ */

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct BoxN {
    cx: f32,
    cy: f32,
    w: f32,
    h: f32,
}

fn parse_box(b: &[u8]) -> BoxN {
    let mut o = BoxN::default();
    walk(b, |f, v| {
        let Val::F32(x) = v else { return };
        match f {
            1 => o.cx = f32::from_bits(x),
            2 => o.cy = f32::from_bits(x),
            3 => o.w = f32::from_bits(x),
            4 => o.h = f32::from_bits(x),
            _ => {}
        }
    });
    o
}

fn parse_geom(b: &[u8]) -> Option<BoxN> {
    let mut o = None;
    walk(b, |f, v| {
        if f == 1 {
            if let Val::B(x) = v {
                o = Some(parse_box(x));
            }
        }
    });
    o
}

#[derive(Default)]
struct OcrLine {
    text: String,
    geo: Option<BoxN>,
    /// (chữ, phần ngăn với từ sau, khung)
    words: Vec<(String, String, Option<BoxN>)>,
}

fn parse_ocr_line(b: &[u8]) -> OcrLine {
    let mut words = Vec::new();
    let mut geo = None;
    walk(b, |f, v| match (f, v) {
        (1, Val::B(w)) => {
            let mut txt = String::new();
            let mut sep = String::new();
            let mut wg = None;
            walk(w, |f2, v2| match (f2, v2) {
                (2, v) => txt = s_of(v),
                (3, v) => sep = s_of(v),
                (4, Val::B(g)) => wg = parse_geom(g),
                _ => {}
            });
            if !txt.is_empty() {
                words.push((txt, sep, wg));
            }
        }
        (2, Val::B(g)) => {
            geo = parse_geom(g);
        }
        _ => {}
    });
    let mut text = String::new();
    for (t, s, _) in &words {
        text.push_str(t);
        text.push_str(s);
    }
    OcrLine { text: text.trim().to_string(), geo, words }
}

#[derive(Default)]
struct OcrPara {
    lines: Vec<OcrLine>,
    geo: Option<BoxN>,
}

#[derive(Default)]
struct TrLine {
    start: u32,
    end: u32,
    fg: u32,
    bg: u32,
}

#[derive(Default)]
struct TrData {
    code: u32,
    target: String,
    text: String,
    lines: Vec<TrLine>,
}

fn parse_translation(b: &[u8]) -> TrData {
    let mut d = TrData::default();
    walk(b, |f, v| match (f, v) {
        (1, Val::B(st)) => {
            walk(st, |f2, v2| {
                if f2 == 1 {
                    if let Val::V(n) = v2 {
                        d.code = n as u32;
                    }
                }
            });
        }
        (2, Val::B(_)) => d.target = s_of(v).trim().to_string(),
        (4, Val::B(_)) => d.text = s_of(v),
        (5, Val::B(l)) => {
            let mut l2 = TrLine::default();
            walk(l, |f2, v2| match (f2, v2) {
                (1, Val::V(n)) => l2.start = n as u32,
                (2, Val::V(n)) => l2.end = n as u32,
                (3, Val::B(st)) => {
                    walk(st, |f3, v3| {
                        if let Val::V(n) = v3 {
                            if f3 == 1 {
                                l2.fg = (n as u32) & 0xffffff;
                            } else if f3 == 2 {
                                l2.bg = (n as u32) & 0xffffff;
                            }
                        }
                    });
                }
                _ => {}
            });
            d.lines.push(l2);
        }
        _ => {}
    });
    d
}

struct Parsed {
    paras: Vec<OcrPara>,
    lang: String,
    trs: Vec<TrData>,
    err: u32,
}

fn parse_response(b: &[u8]) -> Option<Parsed> {
    let mut p = Parsed { paras: vec![], lang: String::new(), trs: vec![], err: 0 };
    let ok = walk(b, |f, v| {
        if f == 1 {
            if let Val::B(e) = v {
                walk(e, |f2, v2| {
                    if f2 == 1 {
                        if let Val::V(n) = v2 {
                            p.err = n as u32;
                        }
                    }
                });
            }
        } else if f == 2 {
            if let Val::B(objs) = v {
                walk(objs, |f2, v2| match (f2, v2) {
                    (3, Val::B(text)) => {
                        walk(text, |f3, v3| match (f3, v3) {
                            (1, Val::B(layout)) => {
                                walk(layout, |f4, v4| {
                                    if f4 == 1 {
                                        if let Val::B(pb) = v4 {
                                            let mut para = OcrPara::default();
                                            walk(pb, |f5, v5| match (f5, v5) {
                                                (2, Val::B(lb)) => {
                                                    para.lines.push(parse_ocr_line(lb));
                                                }
                                                (3, Val::B(gb)) => {
                                                    para.geo = parse_geom(gb);
                                                }
                                                _ => {}
                                            });
                                            p.paras.push(para);
                                        }
                                    }
                                });
                            }
                            (2, Val::B(_)) => p.lang = s_of(v3).trim().to_string(),
                            _ => {}
                        });
                    }
                    // deep_gleams: mỗi phần tử ứng với 1 paragraph cùng chỉ số (như Chrome); không dịch → mặc định
                    (4, Val::B(gb)) => {
                        let mut tr = None;
                        walk(gb, |f3, v3| {
                            if f3 == 10 {
                                if let Val::B(tb) = v3 {
                                    tr = Some(parse_translation(tb));
                                }
                            }
                        });
                        p.trs.push(tr.unwrap_or_default());
                    }
                    _ => {}
                });
            }
        }
    });
    if ok { Some(p) } else { None }
}

fn utf16_slice(s: &str, start: u32, end: u32) -> String {
    let mut out = String::new();
    let mut i = 0u32;
    for ch in s.chars() {
        let n = ch.len_utf16() as u32;
        if i >= start && i < end {
            out.push(ch);
        }
        i += n;
        if i >= end {
            break;
        }
    }
    out
}

fn line_from_box(text: String, b: BoxN, fg: u32, bg: u32) -> LensLine {
    LensLine { text, x: b.cx - b.w / 2., y: b.cy - b.h / 2., w: b.w, h: b.h, fg, bg }
}

fn base_lang(s: &str) -> &str {
    s.split(['-', '_']).next().unwrap_or("")
}

fn union_box(lines: &[OcrLine], fallback: Option<BoxN>) -> Option<BoxN> {
    lines.iter().filter_map(|l| l.geo).fold(None, |acc: Option<BoxN>, b| match acc {
        None => Some(b),
        Some(a) => {
            let (x0, y0) = ((a.cx - a.w / 2.).min(b.cx - b.w / 2.), (a.cy - a.h / 2.).min(b.cy - b.h / 2.));
            let (x1, y1) = ((a.cx + a.w / 2.).max(b.cx + b.w / 2.), (a.cy + a.h / 2.).max(b.cy + b.h / 2.));
            Some(BoxN { cx: (x0 + x1) / 2., cy: (y0 + y1) / 2., w: x1 - x0, h: y1 - y0 })
        }
    })
    .or(fallback)
}

/// Từng từ kèm khung. Từ thiếu khung thì chia khung của dòng theo số ký tự.
fn words_of(p: &Parsed) -> Vec<Word> {
    let mut out = Vec::new();
    let mut line = 0;
    for l in p.paras.iter().flat_map(|q| &q.lines) {
        let n: usize = l.words.iter().map(|w| w.0.chars().count() + w.1.chars().count()).sum();
        let mut at = 0;
        let before = out.len();
        for (t, s, g) in &l.words {
            let len = t.chars().count();
            let b = g.filter(|b| b.w > 0. && b.h > 0.).or_else(|| {
                let b = l.geo?;
                let k = b.w / n.max(1) as f32;
                Some(BoxN { cx: b.cx - b.w / 2. + (at as f32 + len as f32 / 2.) * k, w: len as f32 * k, ..b })
            });
            at += len + s.chars().count();
            if let Some(b) = b {
                out.push(Word { text: t.clone(), sep: s.clone(), line, x: b.cx - b.w / 2., y: b.cy - b.h / 2., w: b.w, h: b.h });
            }
        }
        if out.len() > before {
            line += 1;
        }
    }
    out
}

fn outline(p: &Parsed, to: Option<&str>, switched: bool) -> LensOut {
    let mut text_parts = Vec::new();
    for para in &p.paras {
        let ls: Vec<&str> = para.lines.iter().map(|l| l.text.as_str()).filter(|t| !t.is_empty()).collect();
        if !ls.is_empty() {
            text_parts.push(ls.join("\n"));
        }
    }
    let text = text_parts.join("\n");
    let mut translated = String::new();
    let mut actual_to = String::new();
    let mut out_lines = Vec::new();
    // trs[i] ↔ paras[i] (cùng chỉ số paragraph như Chrome)
    for (gi, tr) in p.trs.iter().enumerate() {
        let para = p.paras.get(gi);
        if tr.code != 1 || tr.text.is_empty() {
            continue;
        }
        if !translated.is_empty() {
            translated.push('\n');
        }
        translated.push_str(&tr.text);
        if actual_to.is_empty() {
            actual_to = tr.target.clone();
        }
        if para.is_none() {
            continue;
        }
        let para = para.unwrap();
        if tr.lines.is_empty() {
            if let Some(b) = union_box(&para.lines, para.geo) {
                out_lines.push(line_from_box(tr.text.clone(), b, 0, 0));
            }
        } else {
            for (j, tl) in tr.lines.iter().enumerate() {
                let lt = utf16_slice(&tr.text, tl.start, tl.end).trim().to_string();
                if lt.is_empty() {
                    continue;
                }
                let b = para.lines.get(j).and_then(|l| l.geo).or(para.geo);
                if let Some(b) = b {
                    out_lines.push(line_from_box(lt, b, tl.fg, tl.bg));
                }
            }
        }
    }
    if translated.is_empty() {
        // không có bản dịch → trả dòng OCR gốc (dấu chữ kiểu Lens)
        for para in &p.paras {
            for l in &para.lines {
                if !l.text.is_empty() {
                    if let Some(b) = l.geo.or(para.geo) {
                        out_lines.push(line_from_box(l.text.clone(), b, 0, 0));
                    }
                }
            }
        }
    }
    let has_tr = !translated.is_empty();
    LensOut {
        text,
        lang: p.lang.clone(),
        translated: if has_tr { translated } else { String::new() },
        to: if has_tr { if actual_to.is_empty() { to.unwrap_or("").to_string() } else { actual_to } } else { String::new() },
        switched,
        lines: out_lines,
        words: words_of(p),
    }
}

/* ------------------------------ HTTP ------------------------------ */

fn post(body: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let client = HttpClient::new().map_err(e2s)?;
    let uri = Uri::CreateUri(&HSTRING::from(URL)).map_err(e2s)?;
    let wr = DataWriter::new().map_err(e2s)?;
    wr.WriteBytes(body).map_err(e2s)?;
    let ibuf = wr.DetachBuffer().map_err(e2s)?;
    let content = HttpBufferContent::CreateFromBuffer(&ibuf).map_err(e2s)?;
    let ct = windows::Web::Http::Headers::HttpMediaTypeHeaderValue::Parse(&HSTRING::from("application/x-protobuf")).map_err(e2s)?;
    content.Headers().map_err(e2s)?.SetContentType(&ct).map_err(e2s)?;
    let req = HttpRequestMessage::new().map_err(e2s)?;
    req.SetMethod(&HttpMethod::Post().map_err(e2s)?).map_err(e2s)?;
    req.SetRequestUri(&uri).map_err(e2s)?;
    {
        let h = req.Headers().map_err(e2s)?;
        h.Append(&HSTRING::from("X-Goog-Api-Key"), &HSTRING::from(KEY)).map_err(e2s)?;
        h.Append(&HSTRING::from("User-Agent"), &HSTRING::from(UA)).map_err(e2s)?;
        h.Append(&HSTRING::from("Accept"), &HSTRING::from("*/*")).map_err(e2s)?;
        h.Append(&HSTRING::from("Accept-Encoding"), &HSTRING::from("identity")).map_err(e2s)?;
    }
    req.SetContent(&content).map_err(e2s)?;
    let resp = client.SendRequestAsync(&req).map_err(|e| format!("không kết nối được Google Lens: {}", e.message()))?.get().map_err(|e| format!("không kết nối được Google Lens: {}", e.message()))?;
    let code = resp.StatusCode().map_err(e2s)?.0;
    if !(200..300).contains(&code) {
        return Err(if code == 429 { "Google Lens tạm chặn vì gọi quá nhiều (mã 429) — thử lại sau ít phút".into() } else { format!("Google Lens trả mã {code}") });
    }
    let rb: windows::Storage::Streams::IBuffer = resp.Content().map_err(e2s)?.ReadAsBufferAsync().map_err(e2s)?.get().map_err(e2s)?;
    let rd = DataReader::FromBuffer(&rb).map_err(e2s)?;
    let n = rb.Length().map_err(e2s)? as usize;
    let mut out = vec![0u8; n];
    rd.ReadBytes(&mut out).map_err(e2s)?;
    Ok(out)
}

fn call(img: &[u8], mime: &str, w: u32, h: u32, to: Option<&str>) -> Result<(LensOut, bool), String> {
    let body = build_request(img, mime, w, h, to);
    let resp = post(&body)?;
    let p = parse_response(&resp).ok_or_else(|| "Google Lens trả dữ liệu lạ".to_string())?;
    if p.err != 0 {
        return Err(format!("Google Lens báo lỗi (mã {})", p.err));
    }
    let same = p.trs.iter().any(|x| x.code == 4);
    Ok((outline(&p, to, false), same))
}

/// đọc chữ + (tuỳ chọn) dịch ảnh bằng Google Lens. `to`: mã ngôn ngữ đích ("vi", "en", …) hoặc None = chỉ đọc chữ.
/// Văn bản đã ở đúng ngôn ngữ đích (Google Lens trả SAME_LANGUAGE = 4) → tự dịch sang ngôn ngữ còn lại (vi ↔ en).
pub fn scan(img: &[u8], mime: &str, w: u32, h: u32, to: Option<&str>) -> Result<LensOut, String> {
    if img.len() < 32 {
        return Err("ảnh quá nhỏ".into());
    }
    let (out, same_code) = call(img, mime, w, h, to)?;
    let Some(t) = to else { return Ok(out) };
    if !out.translated.is_empty() {
        return Ok(out);
    }
    let same = same_code || (!out.lang.is_empty() && base_lang(&out.lang).eq_ignore_ascii_case(base_lang(t)));
    if same {
        let alt = if base_lang(t).eq_ignore_ascii_case("vi") { "en" } else { "vi" };
        if let Ok((mut o2, _)) = call(img, mime, w, h, Some(alt)) {
            if !o2.translated.is_empty() {
                o2.switched = true;
                return Ok(o2);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_resp(lang: &str, tr: Option<&str>, target: &str) -> Vec<u8> {
        // word: plain_text + separator + geometry
        let mut word = Vec::new();
        pstr(&mut word, 2, "Xin chào");
        pstr(&mut word, 3, " ");
        let mut bbox = Vec::new();
        for (f, v) in [(1u32, 0.5f32), (2, 0.5), (3, 0.5), (4, 0.2)] {
            ptag(&mut bbox, f, 5);
            bbox.extend_from_slice(&v.to_le_bytes());
        }
        let mut geom = Vec::new();
        pmsg(&mut geom, 1, &bbox);
        pmsg(&mut word, 4, &geom);

        let mut line = Vec::new();
        pmsg(&mut line, 1, &word);
        pmsg(&mut line, 2, &geom);
        let mut para = Vec::new();
        pmsg(&mut para, 2, &line);
        pmsg(&mut para, 3, &geom);
        let mut layout = Vec::new();
        pmsg(&mut layout, 1, &para);
        let mut text = Vec::new();
        pmsg(&mut text, 1, &layout);
        pstr(&mut text, 2, lang);

        let mut objs = Vec::new();
        pmsg(&mut objs, 3, &text);
        if let Some(t) = tr {
            let mut style = Vec::new();
            pvar(&mut style, 1, 0xff121212);
            pvar(&mut style, 2, 0xfffbfbfb);
            let mut tl = Vec::new();
            pvar(&mut tl, 1, 0);
            pvar(&mut tl, 2, t.encode_utf16().count() as u64);
            pmsg(&mut tl, 3, &style);
            let mut td = Vec::new();
            let mut code = Vec::new();
            pvar(&mut code, 1, 1);
            pmsg(&mut td, 1, &code);
            pstr(&mut td, 2, target);
            pstr(&mut td, 4, t);
            pmsg(&mut td, 5, &tl);
            let mut gleam = Vec::new();
            pmsg(&mut gleam, 10, &td);
            pmsg(&mut objs, 4, &gleam);
        }
        let mut resp = Vec::new();
        pmsg(&mut resp, 2, &objs);
        resp
    }

    #[test]
    fn doc_phan_hoi_lens() {
        let r = parse_response(&fake_resp("vi", Some("Hello"), "en")).unwrap();
        assert_eq!(r.lang, "vi");
        let o = outline(&r, Some("en"), false);
        assert_eq!(o.text, "Xin chào");
        assert_eq!(o.translated, "Hello");
        assert_eq!(o.lines.len(), 1);
        let l = &o.lines[0];
        assert!((l.w - 0.5).abs() < 1e-5 && (l.x - 0.25).abs() < 1e-5);
        assert_eq!(l.fg, 0x121212);
        assert_eq!(l.bg, 0xfbfbfb);
    }

    #[test]
    fn words_without_a_box_share_the_line_box() {
        let line = OcrLine {
            text: "ab cd".into(),
            geo: Some(BoxN { cx: 0.5, cy: 0.5, w: 0.5, h: 0.1 }),
            words: vec![("ab".into(), " ".into(), None), ("cd".into(), String::new(), Some(BoxN { cx: 0.7, cy: 0.5, w: 0.1, h: 0.1 }))],
        };
        let p = Parsed { paras: vec![OcrPara { lines: vec![OcrLine::default(), line], geo: None }], lang: "vi".into(), trs: vec![], err: 0 };
        let w = words_of(&p);
        assert_eq!(w.len(), 2);
        assert!((w[0].x - 0.25).abs() < 1e-5 && (w[0].w - 0.2).abs() < 1e-5);
        assert!((w[1].x - 0.65).abs() < 1e-5);
        assert_eq!((w[0].line, w[1].line), (0, 0));
        assert_eq!(crate::textsel::text(&w, (0, 1)), "ab cd");
    }

    #[test]
    fn cat_utf16() {
        let s = "Hello 𠮷 world";
        let n = s.encode_utf16().count() as u32;
        assert_eq!(utf16_slice(s, 0, 5), "Hello");
        assert_eq!(utf16_slice(s, n - 5, n), "world");
    }

    #[test]
    #[ignore = "cần mạng + ảnh thử"]
    fn thu_lens() {
        let f = std::env::var("LENS_IMG").unwrap();
        let b = std::fs::read(&f).unwrap();
        let o = scan(&b, "image/png", 520, 140, Some("en")).unwrap();
        println!("OCR: {:?}\nDỊCH: {:?} ({})", o.text, o.translated, o.to);
        assert!(o.text.contains("Việt Nam"));
        assert!(!o.translated.is_empty());
    }
}
