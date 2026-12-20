//! Thao tác nhanh trên văn bản (thuần chuỗi, không I/O):
//! `upper`, `lower`, `title`, `base64`/`decode64`, `url`/`decodeurl`, `json`/`jsonmin`,
//! `reverse`, `sort`/`sortdesc`, `dedupe`, `trim`, `khong dau`, `count`, `sha256`/`hash`, `md5`
//! kèm bí danh tiếng Việt.
//!
//! Kích hoạt: từ khoá đúng ở đầu truy vấn, theo sau là khoảng trắng hoặc hết chuỗi.
//! Không kích hoạt từ dính liền (`base64x`). Phần đối số là chuỗi thô sau khoảng trắng đầu tiên
//! (an toàn Telex); từ khoá đứng một mình dùng văn bản bộ nhớ tạm (do nơi gọi truyền vào).
//! Đối số gõ tay hiểu `\n`, `\t`, `\\`; văn bản lấy từ bộ nhớ tạm giữ nguyên.

use super::hash;
use super::matcher;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickKind {
    Upper,
    Lower,
    Title,
    Base64Enc,
    Base64Dec,
    UrlEnc,
    UrlDec,
    JsonPretty,
    JsonMin,
    Reverse,
    SortAsc,
    SortDesc,
    Dedupe,
    Trim,
    NoDiacritics,
    Count,
    Sha256,
    Md5,
}

impl QuickKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Upper => "VIẾT HOA",
            Self::Lower => "viết thường",
            Self::Title => "Title Case",
            Self::Base64Enc => "Base64 mã hoá",
            Self::Base64Dec => "Base64 giải mã",
            Self::UrlEnc => "URL mã hoá",
            Self::UrlDec => "URL giải mã",
            Self::JsonPretty => "JSON làm đẹp",
            Self::JsonMin => "JSON rút gọn",
            Self::Reverse => "Đảo ngược",
            Self::SortAsc => "Sắp xếp A→Z",
            Self::SortDesc => "Sắp xếp Z→A",
            Self::Dedupe => "Bỏ dòng trùng",
            Self::Trim => "Gộp khoảng trắng",
            Self::NoDiacritics => "Bỏ dấu tiếng Việt",
            Self::Count => "Đếm từ / ký tự / dòng",
            Self::Sha256 => "SHA-256",
            Self::Md5 => "MD5",
        }
    }
}

struct Def {
    kind: QuickKind,
    keys: &'static [&'static str],
}

const DEFS: &[Def] = &[
    Def { kind: QuickKind::Upper, keys: &["upper", "uppercase", "hoa", "viet hoa", "in hoa"] },
    Def { kind: QuickKind::Lower, keys: &["lower", "lowercase", "thuong", "viet thuong", "in thuong"] },
    Def { kind: QuickKind::Title, keys: &["title", "titlecase", "title case", "tieu de"] },
    Def { kind: QuickKind::Base64Enc, keys: &["base64", "encode64", "b64", "ma hoa base64"] },
    Def { kind: QuickKind::Base64Dec, keys: &["decode64", "base64decode", "base64 decode", "giai ma base64"] },
    Def { kind: QuickKind::UrlEnc, keys: &["url", "urlencode", "encodeurl", "url encode"] },
    Def { kind: QuickKind::UrlDec, keys: &["decodeurl", "urldecode", "url decode"] },
    Def { kind: QuickKind::JsonPretty, keys: &["json", "jsonpretty", "json pretty", "lam dep json"] },
    Def { kind: QuickKind::JsonMin, keys: &["jsonmin", "jsoncompact", "json min", "json compact", "nen json"] },
    Def { kind: QuickKind::Reverse, keys: &["reverse", "daonguoc", "dao", "lat nguoc"] },
    Def { kind: QuickKind::SortAsc, keys: &["sort", "sorta", "sapxep", "sap xep", "sap xep a z"] },
    Def { kind: QuickKind::SortDesc, keys: &["sortdesc", "sortza", "sapxepz", "sap xep z a", "sap xep giam"] },
    Def { kind: QuickKind::Dedupe, keys: &["dedupe", "unique", "loctrung", "loc trung", "xoa trung"] },
    Def { kind: QuickKind::Trim, keys: &["trim", "gon", "normalize", "chuan hoa khoang trang"] },
    Def { kind: QuickKind::NoDiacritics, keys: &["khongdau", "khong dau", "bodau", "bo dau", "nodiacritics"] },
    Def { kind: QuickKind::Count, keys: &["count", "dem", "thongke", "thong ke"] },
    Def { kind: QuickKind::Sha256, keys: &["sha256", "hash", "hash256"] },
    Def { kind: QuickKind::Md5, keys: &["md5"] },
];

fn is_ws(c: char) -> bool {
    c.is_whitespace()
}

/// Nếu `raw` bắt đầu bằng từ khoá `kw` (không phân biệt hoa thường ASCII) và sau đó là
/// khoảng trắng hoặc hết chuỗi → trả phần sau từ khoá (chưa bỏ khoảng trắng phân cách).
fn after_keyword<'a>(raw: &'a str, kw: &str) -> Option<&'a str> {
    let head = raw.get(..kw.len())?;
    if !head.eq_ignore_ascii_case(kw) {
        return None;
    }
    let rest = &raw[kw.len()..];
    match rest.chars().next() {
        None => Some(rest),
        Some(c) if is_ws(c) => Some(rest),
        _ => None,
    }
}

/// Nhận diện thao tác nhanh ở đầu truy vấn. Trả `(loại, đối số)`:
/// `None` = không có đối số (từ khoá đứng một mình / chỉ có khoảng trắng) → dùng bộ nhớ tạm.
/// `Some(text)` = văn bản thô sau khoảng trắng phân cách (đã bỏ đúng 1 ký tự phân cách).
pub fn detect(raw: &str) -> Option<(QuickKind, Option<String>)> {
    let q = raw.trim_start();
    // ưu tiên từ khoá dài nhất để "title case" không bị "title" cắt ngang
    let mut best: Option<(usize, QuickKind, &str)> = None;
    for d in DEFS {
        for k in d.keys {
            if let Some(rest) = after_keyword(q, k) {
                let score = k.len();
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, d.kind, rest));
                }
            }
        }
    }
    let (_, kind, rest) = best?;
    let mut it = rest.chars();
    let arg = match it.next() {
        None => None,
        Some(sep) if is_ws(sep) => {
            let tail = it.as_str();
            if tail.chars().all(is_ws) {
                None
            } else {
                Some(tail.to_string())
            }
        }
        Some(_) => None,
    };
    Some((kind, arg))
}

/// Có phải truy vấn cần văn bản bộ nhớ tạm để hiển thị thao tác nhanh không (từ khoá đứng một mình)?
pub fn needs_clipboard(raw: &str) -> bool {
    matches!(detect(raw), Some((_, None)))
}

/// Giải mã `\n`, `\t`, `\\` trong đối số gõ tay (ký tự khác giữ nguyên cả dấu `\`).
pub fn unescape_arg(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.peek().copied() {
                Some('n') => {
                    it.next();
                    out.push('\n');
                }
                Some('t') => {
                    it.next();
                    out.push('\t');
                }
                Some('\\') => {
                    it.next();
                    out.push('\\');
                }
                _ => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Chạy thao tác trên văn bản. Lỗi (base64/URL/JSON sai) trả `Err` — không bao giờ panic.
pub fn apply(kind: QuickKind, input: &str) -> Result<String, String> {
    match kind {
        QuickKind::Upper => Ok(input.to_uppercase()),
        QuickKind::Lower => Ok(input.to_lowercase()),
        QuickKind::Title => Ok(title_case(input)),
        QuickKind::Base64Enc => Ok(b64_encode(input.as_bytes())),
        QuickKind::Base64Dec => b64_decode_to_text(input),
        QuickKind::UrlEnc => Ok(percent_encode(input)),
        QuickKind::UrlDec => percent_decode(input),
        QuickKind::JsonPretty => json_format(input, true),
        QuickKind::JsonMin => json_format(input, false),
        QuickKind::Reverse => Ok(input.chars().rev().collect()),
        QuickKind::SortAsc => Ok(sort_lines(input, false)),
        QuickKind::SortDesc => Ok(sort_lines(input, true)),
        QuickKind::Dedupe => Ok(dedupe_lines(input)),
        QuickKind::Trim => Ok(input.split_whitespace().collect::<Vec<_>>().join(" ")),
        QuickKind::NoDiacritics => Ok(matcher::fold(input).into_iter().collect()),
        QuickKind::Count => Ok(count_stats(input)),
        QuickKind::Sha256 => Ok(hash::sha256_hex(input.as_bytes())),
        QuickKind::Md5 => Ok(hash::md5_hex(input.as_bytes())),
    }
}

/// Giới hạn an toàn cho đối số gõ tay / clipboard đưa vào thao tác nhanh (tránh xử lý chuỗi khổng lồ).
pub const MAX_INPUT_BYTES: usize = 200 * 1024;

fn title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut at_word_start = true;
    for c in s.chars() {
        if c.is_whitespace() {
            out.push(c);
            at_word_start = true;
        } else if at_word_start {
            out.extend(c.to_uppercase());
            at_word_start = false;
        } else {
            out.extend(c.to_lowercase());
        }
    }
    out
}

pub fn b64_encode(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(A[((n >> 18) & 63) as usize] as char);
        out.push(A[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(A[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(A[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn b64_decode(s: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 == 1 {
        return Err("Base64 không hợp lệ".into());
    }
    let mut vals: Vec<u8> = Vec::with_capacity(clean.len());
    let mut pad = 0usize;
    for (i, b) in clean.iter().enumerate() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => {
                // '=' chỉ được nằm ở cuối
                if clean[i + 1..].iter().any(|&x| x != b'=') {
                    return Err("Base64 không hợp lệ".into());
                }
                pad += 1;
                continue;
            }
            _ => return Err("Base64 không hợp lệ".into()),
        };
        if pad > 0 {
            return Err("Base64 không hợp lệ".into());
        }
        vals.push(v);
    }
    if pad > 2 || (pad > 0 && clean.len() % 4 != 0) {
        return Err("Base64 không hợp lệ".into());
    }
    let mut out = Vec::with_capacity(vals.len() * 3 / 4);
    for chunk in vals.chunks(4) {
        match chunk.len() {
            4 => {
                out.push((chunk[0] << 2) | (chunk[1] >> 4));
                out.push((chunk[1] << 4) | (chunk[2] >> 2));
                out.push((chunk[2] << 6) | chunk[3]);
            }
            3 => {
                out.push((chunk[0] << 2) | (chunk[1] >> 4));
                out.push((chunk[1] << 4) | (chunk[2] >> 2));
            }
            2 => {
                out.push((chunk[0] << 2) | (chunk[1] >> 4));
            }
            _ => return Err("Base64 không hợp lệ".into()),
        }
    }
    Ok(out)
}

fn b64_decode_to_text(s: &str) -> Result<String, String> {
    let bytes = b64_decode(s)?;
    String::from_utf8(bytes).map_err(|_| "Base64 không phải văn bản UTF-8 hợp lệ".into())
}

/// Percent-encode RFC 3986: chỉ giữ A-Z a-z 0-9 - _ . ~; byte khác thành %XX.
pub fn percent_encode(s: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(s.len() * 3);
    for &b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 15) as usize] as char);
            }
        }
    }
    out
}

pub fn percent_decode(s: &str) -> Result<String, String> {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    let hexv = |c: u8| -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    };
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%' {
            if i + 2 >= bytes.len() {
                return Err("URL mã hoá không hợp lệ".into());
            }
            let (Some(h), Some(l)) = (hexv(bytes[i + 1]), hexv(bytes[i + 2])) else {
                return Err("URL mã hoá không hợp lệ".into());
            };
            out.push((h << 4) | l);
            i += 3;
        } else {
            out.push(b);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "URL giải mã không phải UTF-8 hợp lệ".into())
}

fn norm_lines(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

/// Sắp xếp dòng: không phân biệt hoa/thường và dấu tiếng Việt, hoà thì theo chuỗi gốc (codepoint)
/// để thứ tự luôn xác định. Chuỗi rỗng → rỗng.
pub fn sort_lines(s: &str, desc: bool) -> String {
    if s.is_empty() {
        return String::new();
    }
    let norm = norm_lines(s);
    let mut lines: Vec<&str> = norm.split_terminator('\n').collect();
    let key = |l: &str| -> (String, String) { (matcher::fold(l).into_iter().collect(), l.to_string()) };
    lines.sort_by(|a, b| key(a).cmp(&key(b)));
    if desc {
        lines.reverse();
    }
    lines.join("\n")
}

/// Bỏ dòng trùng (giữ lần xuất hiện đầu).
pub fn dedupe_lines(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    let norm = norm_lines(s);
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut out: Vec<&str> = Vec::new();
    for l in norm.split('\n') {
        if seen.insert(l) {
            out.push(l);
        }
    }
    out.join("\n")
}

pub fn count_stats(s: &str) -> String {
    let words = s.split_whitespace().count();
    let chars = s.chars().filter(|c| *c != '\r').count();
    // `lines()` không sinh dòng ảo cho newline cuối ("a\n" → 1; rỗng → 0)
    let lines = norm_lines(s).lines().count();
    format!("{words} từ · {chars} ký tự · {lines} dòng")
}

// ---------------------------------------------------------------- JSON giữ nguyên thứ tự khoá

enum JVal {
    Str(String),
    Num(String),
    Lit(String),
    Arr(Vec<JVal>),
    Obj(Vec<(String, JVal)>),
}

struct JsonParser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> JsonParser<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\r' | b'\n') {
            self.i += 1;
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<JVal, String> {
        if depth > 256 {
            return Err("JSON lồng quá sâu".into());
        }
        self.ws();
        let Some(&c) = self.b.get(self.i) else { return Err("JSON thiếu giá trị".into()) };
        match c {
            b'{' => self.parse_obj(depth + 1),
            b'[' => self.parse_arr(depth + 1),
            b'"' => Ok(JVal::Str(self.parse_string()?)),
            b't' => {
                self.lit(b"true")?;
                Ok(JVal::Lit("true".into()))
            }
            b'f' => {
                self.lit(b"false")?;
                Ok(JVal::Lit("false".into()))
            }
            b'n' => {
                self.lit(b"null")?;
                Ok(JVal::Lit("null".into()))
            }
            b'-' | b'0'..=b'9' => Ok(JVal::Num(self.parse_number()?)),
            _ => Err("JSON không hợp lệ".into()),
        }
    }

    fn lit(&mut self, w: &[u8]) -> Result<(), String> {
        if self.b.get(self.i..self.i + w.len()) == Some(w) {
            self.i += w.len();
            Ok(())
        } else {
            Err("JSON không hợp lệ".into())
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        let start = self.i;
        if self.b.get(self.i) != Some(&b'"') {
            return Err("JSON không hợp lệ".into());
        }
        self.i += 1;
        while self.i < self.b.len() {
            match self.b[self.i] {
                b'"' => {
                    self.i += 1;
                    return String::from_utf8(self.b[start..self.i].to_vec()).map_err(|_| "JSON không hợp lệ".into());
                }
                b'\\' => {
                    self.i += 1;
                    let Some(&e) = self.b.get(self.i) else { return Err("JSON chuỗi chưa đóng".into()) };
                    match e {
                        b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => self.i += 1,
                        b'u' => {
                            let hex = self.b.get(self.i + 1..self.i + 5).ok_or("JSON escape \\u thiếu ký tự")?;
                            if !hex.iter().all(|c| c.is_ascii_hexdigit()) {
                                return Err("JSON escape \\u không hợp lệ".into());
                            }
                            self.i += 5;
                        }
                        _ => return Err("JSON escape không hợp lệ".into()),
                    }
                }
                c if c < 0x20 => return Err("JSON chuỗi chứa ký tự điều khiển".into()),
                _ => self.i += 1,
            }
        }
        Err("JSON chuỗi chưa đóng".into())
    }

    fn parse_number(&mut self) -> Result<String, String> {
        let start = self.i;
        if self.b.get(self.i) == Some(&b'-') {
            self.i += 1;
        }
        match self.b.get(self.i) {
            Some(b'0') => self.i += 1,
            Some(b'1'..=b'9') => {
                while matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                    self.i += 1;
                }
            }
            _ => return Err("JSON số không hợp lệ".into()),
        }
        if self.b.get(self.i) == Some(&b'.') {
            self.i += 1;
            if !matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                return Err("JSON số không hợp lệ".into());
            }
            while matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                self.i += 1;
            }
        }
        if matches!(self.b.get(self.i), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.b.get(self.i), Some(b'+' | b'-')) {
                self.i += 1;
            }
            if !matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                return Err("JSON số không hợp lệ".into());
            }
            while matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                self.i += 1;
            }
        }
        String::from_utf8(self.b[start..self.i].to_vec()).map_err(|_| "JSON không hợp lệ".into())
    }

    fn parse_arr(&mut self, depth: usize) -> Result<JVal, String> {
        self.i += 1;
        let mut out = Vec::new();
        self.ws();
        if self.b.get(self.i) == Some(&b']') {
            self.i += 1;
            return Ok(JVal::Arr(out));
        }
        loop {
            out.push(self.parse_value(depth)?);
            self.ws();
            match self.b.get(self.i) {
                Some(b',') => self.i += 1,
                Some(b']') => {
                    self.i += 1;
                    return Ok(JVal::Arr(out));
                }
                _ => return Err("JSON mảng không hợp lệ".into()),
            }
        }
    }

    fn parse_obj(&mut self, depth: usize) -> Result<JVal, String> {
        self.i += 1;
        let mut out = Vec::new();
        self.ws();
        if self.b.get(self.i) == Some(&b'}') {
            self.i += 1;
            return Ok(JVal::Obj(out));
        }
        loop {
            self.ws();
            let key = self.parse_string()?;
            self.ws();
            if self.b.get(self.i) != Some(&b':') {
                return Err("JSON đối tượng thiếu dấu :".into());
            }
            self.i += 1;
            let val = self.parse_value(depth)?;
            out.push((key, val));
            self.ws();
            match self.b.get(self.i) {
                Some(b',') => self.i += 1,
                Some(b'}') => {
                    self.i += 1;
                    return Ok(JVal::Obj(out));
                }
                _ => return Err("JSON đối tượng không hợp lệ".into()),
            }
        }
    }
}

fn emit_json(v: &JVal, pretty: bool, indent: usize, out: &mut String) {
    match v {
        JVal::Str(s) | JVal::Num(s) | JVal::Lit(s) => out.push_str(s),
        JVal::Arr(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, it) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if pretty {
                    out.push('\n');
                    push_indent(out, indent + 1);
                }
                emit_json(it, pretty, indent + 1, out);
            }
            if pretty {
                out.push('\n');
                push_indent(out, indent);
            }
            out.push(']');
        }
        JVal::Obj(items) => {
            if items.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (i, (k, val)) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if pretty {
                    out.push('\n');
                    push_indent(out, indent + 1);
                }
                out.push_str(k);
                out.push(':');
                if pretty {
                    out.push(' ');
                }
                emit_json(val, pretty, indent + 1, out);
            }
            if pretty {
                out.push('\n');
                push_indent(out, indent);
            }
            out.push('}');
        }
    }
}

fn push_indent(out: &mut String, level: usize) {
    for _ in 0..level * 2 {
        out.push(' ');
    }
}

/// Làm đẹp (thụt 2 dấu cách) hoặc rút gọn JSON, kiểm tra cú pháp chặt và giữ nguyên thứ tự khoá.
pub fn json_format(input: &str, pretty: bool) -> Result<String, String> {
    let mut p = JsonParser { b: input.as_bytes(), i: 0 };
    let v = p.parse_value(0)?;
    p.ws();
    if p.i != p.b.len() {
        return Err("JSON còn ký tự thừa".into());
    }
    let mut out = String::with_capacity(input.len() + 32);
    emit_json(&v, pretty, 0, &mut out);
    Ok(out)
}

/// Rút gọn kết quả để hiện trên một dòng tiêu đề (không đổi payload thật).
pub fn one_line_preview(s: &str, max_chars: usize) -> String {
    let flat: String = s.chars().map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c }).collect();
    let n = flat.chars().count();
    if n <= max_chars {
        flat
    } else {
        let cut: String = flat.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyword_detection_is_token_exact_and_telex_raw() {
        assert_eq!(detect("upper abc"), Some((QuickKind::Upper, Some("abc".into()))));
        assert_eq!(detect("UPPER  xin chào"), Some((QuickKind::Upper, Some(" xin chào".into()))));
        assert_eq!(detect("hoa"), Some((QuickKind::Upper, None)));
        assert_eq!(detect("hoa   "), Some((QuickKind::Upper, None)));
        // Không kích hoạt từ dính liền / hậu tố
        assert!(detect("base64x").is_none());
        assert!(detect("xbase64 a").is_none());
        assert!(detect("sortdesc").is_some());
        // Từ khoá nhiều chữ: ưu tiên dài nhất
        assert_eq!(detect("khong dau hello"), Some((QuickKind::NoDiacritics, Some("hello".into()))));
        assert_eq!(detect("sap xep z a"), Some((QuickKind::SortDesc, None))); // "sap xep z a" là từ khoá dài
        assert!(detect("maintenance").is_none());
        assert_eq!(detect("json {\"a\":1}"), Some((QuickKind::JsonPretty, Some("{\"a\":1}".into()))));
        assert_eq!(detect("decode64 aGVsbG8="), Some((QuickKind::Base64Dec, Some("aGVsbG8=".into()))));
        assert_eq!(detect("url xin chào"), Some((QuickKind::UrlEnc, Some("xin chào".into()))));
    }

    #[test]
    fn transforms_upper_lower_title_reverse() {
        assert_eq!(apply(QuickKind::Upper, "Xin chào đức").unwrap(), "XIN CHÀO ĐỨC");
        assert_eq!(apply(QuickKind::Lower, "Xin CHÀO ĐỨC").unwrap(), "xin chào đức");
        assert_eq!(apply(QuickKind::Title, "xin chào  thế giới").unwrap(), "Xin Chào  Thế Giới");
        assert_eq!(apply(QuickKind::Reverse, "a😀b").unwrap(), "b😀a");
        assert_eq!(apply(QuickKind::Reverse, "").unwrap(), "");
        assert_eq!(apply(QuickKind::NoDiacritics, "Xin chào Đức Ở Huế").unwrap(), "xin chao duc o hue");
    }

    #[test]
    fn base64_roundtrip_utf8_and_invalid() {
        assert_eq!(apply(QuickKind::Base64Enc, "hello").unwrap(), "aGVsbG8=");
        assert_eq!(apply(QuickKind::Base64Enc, "xin chào 😀").unwrap(), b64_encode("xin chào 😀".as_bytes()));
        let enc = apply(QuickKind::Base64Enc, "xin chào 😀").unwrap();
        assert_eq!(apply(QuickKind::Base64Dec, &enc).unwrap(), "xin chào 😀");
        assert_eq!(apply(QuickKind::Base64Enc, "").unwrap(), "");
        assert_eq!(apply(QuickKind::Base64Dec, "").unwrap(), "");
        // không có padding vẫn giải được
        assert_eq!(apply(QuickKind::Base64Dec, "aGVsbG8").unwrap(), "hello");
        assert!(apply(QuickKind::Base64Dec, "a").is_err());
        assert!(apply(QuickKind::Base64Dec, "!!!!").is_err());
        assert!(apply(QuickKind::Base64Dec, "aGVsbG8=x").is_err());
        assert!(apply(QuickKind::Base64Dec, "//8=").is_err(), "byte không phải UTF-8");
    }

    #[test]
    fn url_roundtrip_and_invalid() {
        assert_eq!(apply(QuickKind::UrlEnc, "xin chào").unwrap(), "xin%20ch%C3%A0o");
        assert_eq!(apply(QuickKind::UrlEnc, "a/b?c=d&e").unwrap(), "a%2Fb%3Fc%3Dd%26e");
        assert_eq!(apply(QuickKind::UrlDec, "xin%20ch%C3%A0o").unwrap(), "xin chào");
        assert_eq!(apply(QuickKind::UrlEnc, "").unwrap(), "");
        assert_eq!(apply(QuickKind::UrlDec, "a+b").unwrap(), "a+b", "dấu + giữ nguyên");
        assert!(apply(QuickKind::UrlDec, "%E0%A4%A").is_err());
        assert!(apply(QuickKind::UrlDec, "%zz").is_err());
        assert!(apply(QuickKind::UrlDec, "%FF").is_err());
    }

    #[test]
    fn json_validation_pretty_minify_preserves_order() {
        let src = r#" { "b" : 1, "a": [true, null, -2.5e3, "xin chào"], "o": {} } "#;
        assert_eq!(
            apply(QuickKind::JsonMin, src).unwrap(),
            r#"{"b":1,"a":[true,null,-2.5e3,"xin chào"],"o":{}}"#
        );
        let pretty = apply(QuickKind::JsonPretty, src).unwrap();
        assert_eq!(
            pretty,
            "{\n  \"b\": 1,\n  \"a\": [\n    true,\n    null,\n    -2.5e3,\n    \"xin chào\"\n  ],\n  \"o\": {}\n}"
        );
        assert_eq!(apply(QuickKind::JsonMin, r#" "a\"b" "#).unwrap(), r#""a\"b""#);
        assert_eq!(apply(QuickKind::JsonMin, "123").unwrap(), "123");
        assert!(apply(QuickKind::JsonMin, "{\"a\":1,}").is_err());
        assert!(apply(QuickKind::JsonMin, "{\"a\":1} x").is_err());
        assert!(apply(QuickKind::JsonMin, "{'a':1}").is_err());
        assert!(apply(QuickKind::JsonMin, "[1 2]").is_err());
        assert!(apply(QuickKind::JsonPretty, "01").is_err());
        assert!(apply(QuickKind::JsonMin, "").is_err());
    }

    #[test]
    fn sort_dedupe_trim_count_deterministic() {
        let inp = "b\nA\ná\nB\na";
        assert_eq!(sort_lines(inp, false), "A\na\ná\nB\nb");
        assert_eq!(sort_lines(inp, false), sort_lines(inp, false), "ổn định");
        assert_eq!(sort_lines(inp, true), "b\nB\ná\na\nA");
        assert_eq!(sort_lines("", false), "");
        assert_eq!(sort_lines("b\r\na", false), "a\nb");
        // newline cuối không tạo dòng rỗng ảo đứng đầu
        assert_eq!(sort_lines("b\na\n", false), "a\nb");
        assert_eq!(sort_lines("b\na\n", true), "b\na");
        // đếm dòng: kết thúc bằng xuống dòng không dư 1
        assert_eq!(count_stats("a\n"), "1 từ · 2 ký tự · 1 dòng");
        assert_eq!(count_stats("a\r\nb\r\n"), "2 từ · 4 ký tự · 2 dòng");
        assert_eq!(count_stats(""), "0 từ · 0 ký tự · 0 dòng");
        assert_eq!(count_stats("  "), "0 từ · 2 ký tự · 1 dòng");
        assert_eq!(dedupe_lines("a\nb\na\nc\nb"), "a\nb\nc");
        assert_eq!(dedupe_lines(""), "");
        assert_eq!(apply(QuickKind::Trim, "  xin   chào \n\t bạn  ").unwrap(), "xin chào bạn");
        assert_eq!(apply(QuickKind::Count, "xin chào bạn\nhello").unwrap(), "4 từ · 18 ký tự · 2 dòng");
        assert_eq!(apply(QuickKind::Count, "").unwrap(), "0 từ · 0 ký tự · 0 dòng");
    }

    #[test]
    fn hashes_and_argument_unescape() {
        assert_eq!(apply(QuickKind::Sha256, "abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(apply(QuickKind::Md5, "abc").unwrap(), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(unescape_arg(r"b\na"), "b\na");
        assert_eq!(unescape_arg(r"a\tb\\c"), "a\tb\\c");
        assert_eq!(unescape_arg(r"c:\Users\x"), r"c:\Users\x");
        // sort nhận chuỗi escape \n từ truy vấn
        assert_eq!(apply(QuickKind::SortAsc, &unescape_arg(r"b\na")).unwrap(), "a\nb");
        assert_eq!(one_line_preview("a\nb", 10), "a b");
        assert_eq!(one_line_preview("abcdef", 4), "abc…");
        assert!(needs_clipboard("upper"));
        assert!(!needs_clipboard("upper x"));
        assert!(!needs_clipboard("base64x"));
    }
}
