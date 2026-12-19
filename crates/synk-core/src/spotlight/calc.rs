//! Máy tính nội tuyến cho Spotlight: cộng trừ nhân chia, luỹ thừa, ngoặc, vài hàm thông dụng,
//! kèm đổi đơn vị, phần trăm, đổi cơ số và ngày/giờ ngoại tuyến (không dùng thư viện ngoài).
//! Chỉ nhận biểu thức ASCII (chuẩn hoá × ÷ − , trước khi tính).
//!
//! Ngày: chấp nhận `dd/mm/yyyy` (định dạng VN) và `yyyy-mm-dd` (ISO); không nhận mm/dd/yyyy.
//! Múi giờ ngoại tuyến: giờ máy (local), UTC, VN (+7), US Eastern (-5), US Pacific (-8),
//! `utc±N`/`gmt±N` với N nguyên giờ — không có dữ liệu DST lịch sử/tương lai.

#[derive(Debug, Clone, PartialEq)]
pub struct EvalHit {
    /// biểu thức đã gửi vào máy tính (không gồm dấu `=` ép buộc)
    pub expr: String,
    pub value: f64,
    /// kết quả đã định dạng để hiển thị / chép
    pub text: String,
}

/// Mốc thời gian truyền vào để test thuần (không đọc đồng hồ hệ thống).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    /// giây Unix UTC
    pub unix_secs: i64,
    /// độ lệch giờ máy so với UTC (phút)
    pub local_offset_mins: i32,
}

impl Clock {
    pub fn utc(unix_secs: i64) -> Self {
        Self { unix_secs, local_offset_mins: 0 }
    }

    /// Mốc UTC cố định (giờ máy = UTC).
    pub fn at_utc(y: i32, m: u32, d: u32, hh: u32, mm: u32) -> Self {
        let unix_secs = days_from_civil(y, m, d) * 86_400 + hh as i64 * 3_600 + mm as i64 * 60;
        Self { unix_secs, local_offset_mins: 0 }
    }

    /// Đồng hồ hệ thống kèm độ lệch giờ máy (GetSystemTime/GetLocalTime).
    #[cfg(windows)]
    pub fn system() -> Self {
        use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
        let unix_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let (sys, loc) = unsafe { (GetSystemTime(), GetLocalTime()) };
        let wall_min = |t: &windows::Win32::Foundation::SYSTEMTIME| -> i64 {
            days_from_civil(t.wYear as i32, t.wMonth as u32, t.wDay as u32) * 1440 + t.wHour as i64 * 60 + t.wMinute as i64
        };
        let off = (wall_min(&loc) - wall_min(&sys)).clamp(-14 * 60, 14 * 60) as i32;
        Self { unix_secs, local_offset_mins: off }
    }

    #[cfg(not(windows))]
    pub fn system() -> Self {
        let unix_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Self { unix_secs, local_offset_mins: 0 }
    }
}

/// Nhập `2×3`, `10÷4`, `5−2` như bàn phím máy tính vẫn được.
fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        out.push(match c {
            '×' => '*',
            '÷' => '/',
            '−' => '-',
            ',' => '.',
            _ => c,
        });
    }
    out
}

pub fn eval(input: &str) -> Result<f64, String> {
    let s = normalize(input);
    if !s.is_ascii() {
        return Err("Chỉ tính được biểu thức số".into());
    }
    let mut p = Parser { s: s.as_bytes(), i: 0 };
    p.ws();
    if p.i >= p.s.len() {
        return Err("Biểu thức trống".into());
    }
    let v = p.expr()?;
    p.ws();
    if p.i != p.s.len() {
        return Err("Ký tự lạ trong biểu thức".into());
    }
    if !v.is_finite() {
        return Err("Kết quả không hợp lệ".into());
    }
    Ok(v)
}

/// Định dạng gọn: bỏ số 0 thừa, làm tròn 10 chữ số thập phân (0.1 + 0.2 → 0.3).
/// Trên 1e15 f64 không còn phần thập phân nên không nhân 1e10 (tránh tràn thành inf).
pub fn fmt(v: f64) -> String {
    let mut r = if v.abs() < 1e15 { (v * 1e10).round() / 1e10 } else { v };
    if r == 0. {
        r = 0.; // bỏ -0
    }
    if r.fract() == 0. && r.abs() < 1e15 {
        format!("{r:.0}")
    } else {
        format!("{r}")
    }
}

fn has_function(s: &str) -> bool {
    const FNS: [&str; 10] = ["sqrt", "abs", "round", "floor", "ceil", "sin", "cos", "tan", "log", "ln"];
    let lower = s.to_ascii_lowercase();
    FNS.iter().any(|f| lower.contains(f))
}

/// Có phải biểu thức nên tự động tính không (không ép bằng `=`)?
/// Cần ít nhất một chữ số và một dấu toán / hàm — để "42", "7zip", "v1.0" không bị tính nhầm.
pub fn looks_like_expression(s: &str) -> bool {
    let s = s.trim();
    if s.is_empty() || !s.chars().any(|c| c.is_ascii_digit()) {
        return false;
    }
    s.chars().any(|c| matches!(c, '+' | '-' | '*' | '/' | '%' | '^' | '(' | ')' | '×' | '÷' | '−')) || has_function(s)
}

// ---------------------------------------------------------------- ngày / giờ

pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    (y as i32, m as u32, d as u32)
}

fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn valid_date(y: i32, m: u32, d: u32) -> bool {
    (1..=9999).contains(&y) && (1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m)
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// Đọc ngày `dd/mm/yyyy` hoặc `yyyy-mm-dd`. Không nhận `mm/dd/yyyy`, cũng không nhận năm 1–3 chữ số.
pub fn parse_date(s: &str) -> Option<(i32, u32, u32)> {
    let s = s.trim();
    if let Some((a, b, c)) = s.split_once('/').and_then(|(a, rest)| rest.split_once('/').map(|(b, c)| (a, b, c))) {
        if !(all_digits(a) && all_digits(b) && all_digits(c)) || a.len() > 2 || b.len() > 2 || c.len() != 4 {
            return None;
        }
        let d: u32 = a.parse().ok()?;
        let m: u32 = b.parse().ok()?;
        let y: i32 = c.parse().ok()?;
        return valid_date(y, m, d).then_some((y, m, d));
    }
    let parts: Vec<&str> = s.split('-').collect();
    if parts.len() == 3 && parts[0].len() == 4 && all_digits(parts[0]) && all_digits(parts[1]) && all_digits(parts[2]) {
        let y: i32 = parts[0].parse().ok()?;
        let m: u32 = parts[1].parse().ok()?;
        let d: u32 = parts[2].parse().ok()?;
        return valid_date(y, m, d).then_some((y, m, d));
    }
    None
}

fn format_days(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{d:02}/{m:02}/{y:04}")
}

fn format_wall_secs(wall: i64) -> String {
    let days = wall.div_euclid(86_400);
    let rem = wall.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    format!("{d:02}/{m:02}/{y:04} {hh:02}:{mm:02}")
}

fn weekday_name(days: i64) -> &'static str {
    // 1970-01-01 là Thứ Năm; chỉ số 0 = Thứ Hai.
    const NAMES: [&str; 7] = ["Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy", "Chủ Nhật"];
    NAMES[((days + 3).rem_euclid(7)) as usize]
}

fn local_wall(clock: Clock) -> i64 {
    clock.unix_secs + clock.local_offset_mins as i64 * 60
}

fn local_today_days(clock: Clock) -> i64 {
    local_wall(clock).div_euclid(86_400)
}

fn date_hit(expr: &str, days: i64) -> EvalHit {
    EvalHit { expr: expr.to_string(), value: days as f64, text: format_days(days) }
}

fn dt_hit(expr: &str, wall: i64, value: f64, suffix: Option<&str>) -> EvalHit {
    let mut text = format_wall_secs(wall);
    if let Some(s) = suffix {
        text.push_str(" · ");
        text.push_str(s);
    }
    EvalHit { expr: expr.to_string(), value, text }
}

fn conv_sep(tok: &str) -> bool {
    matches!(tok, "to" | "in" | "->" | "→")
}

fn parse_zone(tok: &str, clock: Clock) -> Option<(i32, String)> {
    match tok {
        "local" | "may" | "giomay" => Some((clock.local_offset_mins, "giờ máy".into())),
        "utc" | "gmt" | "z" => Some((0, "UTC".into())),
        "vn" | "vietnam" | "ict" => Some((7 * 60, "VN (UTC+7)".into())),
        "us-east" | "useast" | "us_eastern" | "eastern" | "est" => Some((-5 * 60, "US Eastern (UTC-5)".into())),
        "us-pacific" | "uspacific" | "us_west" | "us-west" | "pacific" | "pst" => Some((-8 * 60, "US Pacific (UTC-8)".into())),
        _ => {
            let rest = tok.strip_prefix("utc").or_else(|| tok.strip_prefix("gmt"))?;
            let (sign, digits) = rest.strip_prefix('+').map(|r| (1, r)).or_else(|| rest.strip_prefix('-').map(|r| (-1, r)))?;
            if !all_digits(digits) || digits.len() > 2 {
                return None;
            }
            let h: i32 = digits.parse().ok()?;
            if h > 14 {
                return None;
            }
            let off = sign * h * 60;
            Some((off, format!("UTC{}{}", if sign > 0 { "+" } else { "-" }, h)))
        }
    }
}

fn parse_time(tok: &str) -> Option<(u32, u32)> {
    let (h, m) = tok.split_once(':')?;
    if !all_digits(h) || !all_digits(m) || h.len() > 2 || m.len() != 2 {
        return None;
    }
    let hh: u32 = h.parse().ok()?;
    let mm: u32 = m.parse().ok()?;
    (hh <= 23 && mm <= 59).then_some((hh, mm))
}

fn date_token_days(tok: &str, today: i64) -> Option<i64> {
    match tok {
        "today" => Some(today),
        "tomorrow" => Some(today + 1),
        "yesterday" => Some(today - 1),
        _ => parse_date(tok).map(|(y, m, d)| days_from_civil(y, m, d)),
    }
}

fn parse_date_like(tok: &str, clock: Clock) -> Option<EvalHit> {
    match tok {
        "today" => Some(date_hit("today", local_today_days(clock))),
        "tomorrow" => Some(date_hit("tomorrow", local_today_days(clock) + 1)),
        "yesterday" => Some(date_hit("yesterday", local_today_days(clock) - 1)),
        "now" => Some(dt_hit("now", local_wall(clock), clock.unix_secs as f64, None)),
        _ => parse_date(tok).map(|(y, m, d)| date_hit(tok, days_from_civil(y, m, d))),
    }
}

enum BaseDateTime {
    Date(i64),
    Now(i64),
}

fn solve_date(body: &str, clock: Clock) -> Option<EvalHit> {
    let expr = body.trim();
    let low = expr.to_ascii_lowercase();
    let toks: Vec<&str> = low.split_whitespace().collect();
    let today = local_today_days(clock);

    // 1 từ: today / tomorrow / yesterday / now
    if toks.len() == 1 {
        return parse_date_like(toks[0], clock);
    }

    // weekday <ngày>
    if toks.len() == 2 && toks[0] == "weekday" {
        let (y, m, d) = parse_date(toks[1])?;
        let days = days_from_civil(y, m, d);
        return Some(EvalHit { expr: expr.to_string(), value: days as f64, text: weekday_name(days).to_string() });
    }

    // days until|to|since <ngày>
    if toks.len() == 3 && toks[0] == "days" && matches!(toks[1], "until" | "to" | "since") {
        let (y, m, d) = parse_date(toks[2])?;
        let target = days_from_civil(y, m, d);
        let diff = if toks[1] == "since" { today - target } else { target - today };
        return Some(EvalHit { expr: expr.to_string(), value: diff as f64, text: format!("{diff} ngày") });
    }

    // <ngày> - <ngày>
    if toks.len() == 3 && (toks[1] == "-" || toks[1] == "−") {
        let a = date_token_days(toks[0], today)?;
        let b = date_token_days(toks[2], today)?;
        let diff = a - b;
        return Some(EvalHit { expr: expr.to_string(), value: diff as f64, text: format!("{diff} ngày") });
    }

    // <base> +/- <n> <đơn vị>
    if toks.len() == 4 && matches!(toks[1], "+" | "-" | "−") {
        let sign: i64 = if toks[1] == "+" { 1 } else { -1 };
        let n: i64 = toks[2].parse().ok()?;
        let base = match toks[0] {
            "today" => BaseDateTime::Date(today),
            "tomorrow" => BaseDateTime::Date(today + 1),
            "yesterday" => BaseDateTime::Date(today - 1),
            "now" => BaseDateTime::Now(local_wall(clock)),
            d => BaseDateTime::Date(days_from_civil(parse_date(d)?.0, parse_date(d)?.1, parse_date(d)?.2)),
        };
        let unit = toks[3];
        match base {
            BaseDateTime::Date(days) => {
                let mult = match unit {
                    "day" | "days" => 1,
                    "week" | "weeks" => 7,
                    _ => return None,
                };
                let out = days.checked_add(sign.checked_mul(n)?.checked_mul(mult)?)?;
                return Some(date_hit(expr, out));
            }
            BaseDateTime::Now(wall) => {
                let mult = match unit {
                    "second" | "seconds" | "sec" | "secs" | "s" => 1,
                    "minute" | "minutes" | "min" | "mins" => 60,
                    "hour" | "hours" | "hr" | "hrs" | "h" => 3600,
                    "day" | "days" => 86_400,
                    "week" | "weeks" => 604_800,
                    _ => return None,
                };
                let out = wall.checked_add(sign.checked_mul(n)?.checked_mul(mult)?)?;
                return Some(dt_hit(expr, out, out as f64, None));
            }
        }
    }

    // now [nguồn] to|in|-> đích  /  now <múi>
    if toks[0] == "now" && toks.len() > 1 {
        let rest = &toks[1..];
        let dst = match rest {
            [z] => parse_zone(z, clock)?,
            [sep, z] if conv_sep(sep) => parse_zone(z, clock)?,
            [src, sep, dst] if conv_sep(sep) => {
                parse_zone(src, clock)?;
                parse_zone(dst, clock)?
            }
            _ => return None,
        };
        let wall = clock.unix_secs + dst.0 as i64 * 60;
        return Some(dt_hit(expr, wall, clock.unix_secs as f64, Some(&dst.1)));
    }

    // HH:MM [nguồn] to|in|-> đích
    if toks.len() >= 3 {
        if let Some((hh, mm)) = parse_time(toks[0]) {
            let (src, dst) = match toks.len() {
                3 if conv_sep(toks[1]) => (parse_zone("local", clock)?, parse_zone(toks[2], clock)?),
                4 if conv_sep(toks[2]) => (parse_zone(toks[1], clock)?, parse_zone(toks[3], clock)?),
                _ => return None,
            };
            let wall_src = today * 86_400 + hh as i64 * 3600 + mm as i64 * 60;
            let utc = wall_src - src.0 as i64 * 60;
            let wall_dst = utc + dst.0 as i64 * 60;
            return Some(dt_hit(expr, wall_dst, wall_dst as f64, Some(&dst.1)));
        }
    }

    None
}

// ---------------------------------------------------------------- phần trăm

fn parse_leading_number(s: &str) -> Option<(f64, &str)> {
    let s = s.trim_start();
    let mut end = 0usize;
    let mut seen_digit = false;
    let mut seen_dot = false;
    for (i, c) in s.char_indices() {
        if i == 0 && matches!(c, '+' | '-' | '−') {
            end = i + c.len_utf8();
            continue;
        }
        if c.is_ascii_digit() {
            seen_digit = true;
            end = i + 1;
            continue;
        }
        if c == '.' && !seen_dot {
            seen_dot = true;
            end = i + 1;
            continue;
        }
        break;
    }
    if !seen_digit {
        return None;
    }
    let num: f64 = s[..end].replace('−', "-").parse().ok()?;
    if !num.is_finite() {
        return None;
    }
    Some((num, &s[end..]))
}

fn parse_percent_of(s: &str) -> Option<EvalHit> {
    let (pct, rest) = parse_leading_number(s)?;
    let mut r = rest.trim_start();
    if let Some(x) = r.strip_prefix('%') {
        r = x.trim_start();
    } else {
        let low = r.to_ascii_lowercase();
        if !low.starts_with("percent") {
            return None;
        }
        let after = &r["percent".len()..];
        if after.chars().next().is_some_and(|c| !c.is_whitespace()) {
            return None;
        }
        r = after.trim_start();
    }
    let low = r.to_ascii_lowercase();
    if !low.starts_with("of") {
        return None;
    }
    let after = &r[2..];
    if after.chars().next().is_some_and(|c| !c.is_whitespace()) {
        return None;
    }
    let expr = after.trim();
    if expr.is_empty() {
        return None;
    }
    let base = eval(expr).ok()?;
    let v = pct / 100.0 * base;
    if !v.is_finite() {
        return None;
    }
    Some(EvalHit { expr: s.trim().to_string(), value: v, text: fmt(v) })
}

// ---------------------------------------------------------------- cơ số

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NumBase {
    Dec,
    Hex,
    Bin,
    Oct,
}

impl NumBase {
    fn radix(self) -> u32 {
        match self {
            Self::Dec => 10,
            Self::Hex => 16,
            Self::Bin => 2,
            Self::Oct => 8,
        }
    }
}

fn parse_base_name(s: &str) -> Option<NumBase> {
    match s.trim().to_ascii_lowercase().as_str() {
        "dec" | "decimal" | "10" => Some(NumBase::Dec),
        "hex" | "hexadecimal" | "16" => Some(NumBase::Hex),
        "bin" | "binary" | "2" => Some(NumBase::Bin),
        "oct" | "octal" | "8" => Some(NumBase::Oct),
        _ => None,
    }
}

fn parse_int_in_base(s: &str, base: u32) -> Option<i128> {
    let s = s.trim();
    let (neg, digits) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    if digits.is_empty() {
        return None;
    }
    let mut v: i128 = 0;
    let mut any = false;
    for c in digits.chars() {
        if c == '_' {
            continue;
        }
        let d = c.to_digit(base)? as i128;
        any = true;
        v = v.checked_mul(base as i128)?.checked_add(d)?;
    }
    if !any {
        return None;
    }
    Some(if neg { -v } else { v })
}

fn prefixed_base(s: &str) -> Option<(NumBase, &str)> {
    // Kiểm tra theo byte trước khi cắt `&s[2..]`: ký tự đầu có thể là chữ nhiều byte
    // (tiếng Việt "má", "bảng"…) nên không được cắt chuỗi mù quáng.
    let b = s.as_bytes();
    if b.len() >= 2 && b[0] == b'0' {
        match b[1].to_ascii_lowercase() {
            b'x' => return Some((NumBase::Hex, &s[2..])),
            b'b' => return Some((NumBase::Bin, &s[2..])),
            b'o' => return Some((NumBase::Oct, &s[2..])),
            _ => {}
        }
    }
    None
}

fn parse_source_lit(tok: &str, explicit: Option<NumBase>) -> Option<i128> {
    let (neg, body) = if let Some(r) = tok.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = tok.strip_prefix('+') {
        (false, r)
    } else {
        (false, tok)
    };
    if let Some((base, digits)) = prefixed_base(body) {
        let v = parse_int_in_base(digits, base.radix())?;
        return Some(if neg { -v } else { v });
    }
    let base = explicit.unwrap_or(NumBase::Dec);
    parse_int_in_base(tok, base.radix())
}

fn format_base(v: i128, base: NumBase) -> String {
    match base {
        NumBase::Dec => v.to_string(),
        NumBase::Hex => {
            if v < 0 {
                format!("-0x{:X}", v.unsigned_abs())
            } else {
                format!("0x{:X}", v)
            }
        }
        NumBase::Bin => {
            if v < 0 {
                format!("-0b{:b}", v.unsigned_abs())
            } else {
                format!("0b{:b}", v)
            }
        }
        NumBase::Oct => {
            if v < 0 {
                format!("-0o{:o}", v.unsigned_abs())
            } else {
                format!("0o{:o}", v)
            }
        }
    }
}

fn parse_base_hit(body: &str) -> Option<EvalHit> {
    let toks: Vec<&str> = body.split_whitespace().collect();
    let (v, dst) = match toks.len() {
        3 if conv_sep(&toks[1].to_ascii_lowercase()) => {
            let v = parse_source_lit(toks[0], None)?;
            let dst = parse_base_name(toks[2])?;
            (v, dst)
        }
        4 if conv_sep(&toks[2].to_ascii_lowercase()) => {
            let src = parse_base_name(toks[1])?;
            let v = parse_source_lit(toks[0], Some(src))?;
            let dst = parse_base_name(toks[3])?;
            (v, dst)
        }
        _ => return None,
    };
    let text = format_base(v, dst);
    Some(EvalHit { expr: body.trim().to_string(), value: v as f64, text })
}

fn plain_base_hit(body: &str) -> Option<EvalHit> {
    let s = body.trim();
    if s.is_empty() || s.chars().any(char::is_whitespace) {
        return None;
    }
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let (base, digits) = prefixed_base(rest)?;
    if !digits.chars().all(|c| c.is_ascii_hexdigit() || c == '_') {
        return None;
    }
    let v = parse_int_in_base(digits, base.radix())?;
    let v = if neg { -v } else { v };
    Some(EvalHit { expr: s.to_string(), value: v as f64, text: v.to_string() })
}

// ---------------------------------------------------------------- đổi đơn vị

#[derive(Clone, Copy, PartialEq, Eq)]
enum UnitCat {
    Length,
    Mass,
    Data,
    Temp,
    Speed,
    Time,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TempScale {
    C,
    F,
    K,
}

#[derive(Clone, Copy)]
struct Unit {
    cat: UnitCat,
    /// hệ số về đơn vị gốc (mét / kg / byte / m/s / giây); nhiệt độ dùng bảng riêng
    factor: f64,
    display: &'static str,
    temp: Option<TempScale>,
}

fn unit(cat: UnitCat, factor: f64, display: &'static str) -> Unit {
    Unit { cat, factor, display, temp: None }
}

fn temp_unit(scale: TempScale) -> Unit {
    let d = match scale {
        TempScale::C => "°C",
        TempScale::F => "°F",
        TempScale::K => "K",
    };
    Unit { cat: UnitCat::Temp, factor: 1.0, display: d, temp: Some(scale) }
}

fn lookup_unit(raw: &str) -> Option<Unit> {
    let low = raw.trim().to_lowercase();
    let s = low.trim_start_matches(['°', 'º', ' ']);
    let u = match s {
        // độ dài (gốc: mét)
        "mm" | "milimet" | "millimeter" | "millimeters" => unit(UnitCat::Length, 0.001, "mm"),
        "cm" | "centimet" | "centimeter" | "centimeters" => unit(UnitCat::Length, 0.01, "cm"),
        "m" | "met" | "meter" | "meters" | "metre" | "metres" => unit(UnitCat::Length, 1.0, "m"),
        "km" | "kilomet" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => unit(UnitCat::Length, 1000.0, "km"),
        "in" | "inch" | "inches" => unit(UnitCat::Length, 0.0254, "in"),
        "ft" | "foot" | "feet" => unit(UnitCat::Length, 0.3048, "ft"),
        "yd" | "yard" | "yards" => unit(UnitCat::Length, 0.9144, "yd"),
        "mi" | "mile" | "miles" => unit(UnitCat::Length, 1609.344, "mi"),
        // khối lượng (gốc: kg)
        "mg" | "milligram" | "milligrams" => unit(UnitCat::Mass, 1e-6, "mg"),
        "g" | "gram" | "grams" => unit(UnitCat::Mass, 0.001, "g"),
        "kg" | "kilogram" | "kilograms" => unit(UnitCat::Mass, 1.0, "kg"),
        "lb" | "lbs" | "pound" | "pounds" => unit(UnitCat::Mass, 0.45359237, "lb"),
        "oz" | "ounce" | "ounces" => unit(UnitCat::Mass, 0.028349523125, "oz"),
        "t" | "ton" | "tons" | "tonne" | "tonnes" => unit(UnitCat::Mass, 1000.0, "t"),
        // dữ liệu (gốc: byte)
        "b" | "byte" | "bytes" => unit(UnitCat::Data, 1.0, "B"),
        "kb" | "kilobyte" | "kilobytes" => unit(UnitCat::Data, 1e3, "KB"),
        "mb" | "megabyte" | "megabytes" => unit(UnitCat::Data, 1e6, "MB"),
        "gb" | "gigabyte" | "gigabytes" => unit(UnitCat::Data, 1e9, "GB"),
        "tb" | "terabyte" | "terabytes" => unit(UnitCat::Data, 1e12, "TB"),
        "kib" | "kibibyte" | "kibibytes" => unit(UnitCat::Data, 1024.0, "KiB"),
        "mib" | "mebibyte" | "mebibytes" => unit(UnitCat::Data, 1024.0 * 1024.0, "MiB"),
        "gib" | "gibibyte" | "gibibytes" => unit(UnitCat::Data, 1024.0 * 1024.0 * 1024.0, "GiB"),
        "tib" | "tebibyte" | "tebibytes" => unit(UnitCat::Data, 1024.0f64.powi(4), "TiB"),
        "bit" | "bits" => unit(UnitCat::Data, 0.125, "bit"),
        "kbit" | "kilobit" | "kilobits" => unit(UnitCat::Data, 125.0, "Kbit"),
        "mbit" | "megabit" | "megabits" => unit(UnitCat::Data, 125_000.0, "Mbit"),
        "gbit" | "gigabit" | "gigabits" => unit(UnitCat::Data, 125_000_000.0, "Gbit"),
        // nhiệt độ
        "c" | "celsius" | "do c" | "doc" => temp_unit(TempScale::C),
        "f" | "fahrenheit" | "do f" | "dof" => temp_unit(TempScale::F),
        "k" | "kelvin" => temp_unit(TempScale::K),
        // tốc độ (gốc: m/s)
        "km/h" | "kmh" | "kph" | "km/hr" => unit(UnitCat::Speed, 1.0 / 3.6, "km/h"),
        "m/s" | "mps" => unit(UnitCat::Speed, 1.0, "m/s"),
        "mph" | "mi/h" => unit(UnitCat::Speed, 0.44704, "mph"),
        // thời gian (gốc: giây)
        "s" | "sec" | "secs" | "second" | "seconds" => unit(UnitCat::Time, 1.0, "s"),
        "min" | "mins" | "minute" | "minutes" => unit(UnitCat::Time, 60.0, "min"),
        "h" | "hr" | "hrs" | "hour" | "hours" => unit(UnitCat::Time, 3600.0, "h"),
        "day" | "days" => unit(UnitCat::Time, 86_400.0, "day"),
        "week" | "weeks" => unit(UnitCat::Time, 604_800.0, "week"),
        _ => return None,
    };
    Some(u)
}

fn temp_to_c(v: f64, s: TempScale) -> f64 {
    match s {
        TempScale::C => v,
        TempScale::F => (v - 32.0) * 5.0 / 9.0,
        TempScale::K => v - 273.15,
    }
}

fn temp_from_c(v: f64, s: TempScale) -> f64 {
    match s {
        TempScale::C => v,
        TempScale::F => v * 9.0 / 5.0 + 32.0,
        TempScale::K => v + 273.15,
    }
}

fn parse_unit_conv(body: &str) -> Option<(f64, Unit, Unit)> {
    let (num, rest) = parse_leading_number(body)?;
    let rest = rest.trim_start();
    if rest.is_empty() {
        return None;
    }
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let from = lookup_unit(&rest[..end])?;
    let mut tail = rest[end..].trim_start();
    if tail.is_empty() {
        return None;
    }
    if let Some(r) = tail.strip_prefix("->").or_else(|| tail.strip_prefix('→')) {
        tail = r.trim_start();
    } else {
        let e = tail.find(char::is_whitespace).unwrap_or(tail.len());
        let word = tail[..e].to_ascii_lowercase();
        if word != "to" && word != "in" {
            return None;
        }
        tail = tail[e..].trim_start();
    }
    if tail.is_empty() || tail.chars().any(char::is_whitespace) {
        return None;
    }
    let to = lookup_unit(tail)?;
    if from.cat != to.cat {
        return None;
    }
    Some((num, from, to))
}

fn unit_conv_hit(body: &str) -> Option<EvalHit> {
    let (num, from, to) = parse_unit_conv(body)?;
    let out = match (from.temp, to.temp) {
        (Some(a), Some(b)) => temp_from_c(temp_to_c(num, a), b),
        (None, None) => num * from.factor / to.factor,
        _ => return None,
    };
    if !out.is_finite() {
        return None;
    }
    Some(EvalHit { expr: body.trim().to_string(), value: out, text: format!("{} {}", fmt(out), to.display) })
}

fn math_hit(body: &str) -> Option<EvalHit> {
    let value = eval(body).ok()?;
    Some(EvalHit { expr: body.to_string(), value, text: fmt(value) })
}

fn try_special(body: &str, clock: Clock) -> Option<EvalHit> {
    parse_percent_of(body)
        .or_else(|| solve_date(body, clock))
        .or_else(|| parse_base_hit(body))
        .or_else(|| plain_base_hit(body))
        .or_else(|| unit_conv_hit(body))
}

/// `query` → kết quả máy tính nếu hợp lệ. `=` đầu chuỗi ép tính (kể cả `=42`).
pub fn query(raw: &str) -> Option<EvalHit> {
    query_at(raw, Clock::system())
}

/// Như [`query`] nhưng mốc thời gian do người gọi truyền vào (test thuần, không đọc đồng hồ).
pub fn query_at(raw: &str, clock: Clock) -> Option<EvalHit> {
    let trimmed = raw.trim();
    let (forced, body) = match trimmed.strip_prefix('=') {
        Some(b) => (true, b.trim()),
        None => (false, trimmed),
    };
    if body.is_empty() {
        return None;
    }
    if let Some(h) = try_special(body, clock) {
        return Some(h);
    }
    if forced || looks_like_expression(body) {
        return math_hit(body);
    }
    None
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.s.get(self.i).copied()
    }
    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expr(&mut self) -> Result<f64, String> {
        let mut v = self.term()?;
        loop {
            match self.peek() {
                Some(b'+') => {
                    self.i += 1;
                    v += self.term()?;
                }
                Some(b'-') => {
                    self.i += 1;
                    v -= self.term()?;
                }
                _ => return Ok(v),
            }
        }
    }
    fn term(&mut self) -> Result<f64, String> {
        let mut v = self.unary()?;
        loop {
            match self.peek() {
                Some(b'*') => {
                    self.i += 1;
                    v *= self.unary()?;
                }
                Some(b'/') => {
                    self.i += 1;
                    let d = self.unary()?;
                    if d == 0. {
                        return Err("Không chia cho 0".into());
                    }
                    v /= d;
                }
                Some(b'%') => {
                    self.i += 1;
                    let d = self.unary()?;
                    if d == 0. {
                        return Err("Không chia cho 0".into());
                    }
                    v %= d;
                }
                _ => return Ok(v),
            }
        }
    }
    fn unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(b'+') => {
                self.i += 1;
                self.unary()
            }
            Some(b'-') => {
                self.i += 1;
                Ok(-self.unary()?)
            }
            _ => self.power(),
        }
    }
    fn power(&mut self) -> Result<f64, String> {
        let base = self.primary()?;
        if self.peek() == Some(b'^') {
            self.i += 1;
            let exp = self.unary()?;
            return Ok(base.powf(exp));
        }
        Ok(base)
    }
    fn primary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(b'(') => {
                self.i += 1;
                let v = self.expr()?;
                if !self.eat(b')') {
                    return Err("Thiếu dấu )".into());
                }
                Ok(v)
            }
            Some(c) if c.is_ascii_digit() || c == b'.' => self.number(),
            Some(c) if c.is_ascii_alphabetic() => self.ident(),
            Some(_) => Err("Biểu thức không hợp lệ".into()),
            None => Err("Biểu thức dở dang".into()),
        }
    }
    fn number(&mut self) -> Result<f64, String> {
        let start = self.i;
        let mut dot = false;
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c.is_ascii_digit() {
                self.i += 1;
            } else if c == b'.' && !dot {
                dot = true;
                self.i += 1;
            } else {
                break;
            }
        }
        // số mũ dạng 1e3 / 2.5e-2
        if self.i < self.s.len() && (self.s[self.i] == b'e' || self.s[self.i] == b'E') {
            let mut j = self.i + 1;
            if j < self.s.len() && (self.s[j] == b'+' || self.s[j] == b'-') {
                j += 1;
            }
            if j < self.s.len() && self.s[j].is_ascii_digit() {
                while j < self.s.len() && self.s[j].is_ascii_digit() {
                    j += 1;
                }
                self.i = j;
            }
        }
        let txt = std::str::from_utf8(&self.s[start..self.i]).map_err(|_| "Số không hợp lệ".to_string())?;
        txt.parse::<f64>().map_err(|_| "Số không hợp lệ".into())
    }
    fn ident(&mut self) -> Result<f64, String> {
        let start = self.i;
        while self.i < self.s.len() && self.s[self.i].is_ascii_alphabetic() {
            self.i += 1;
        }
        let name = std::str::from_utf8(&self.s[start..self.i]).unwrap_or("").to_ascii_lowercase();
        if name == "pi" {
            return Ok(std::f64::consts::PI);
        }
        if name == "e" {
            return Ok(std::f64::consts::E);
        }
        if !self.eat(b'(') {
            return Err(format!("Hàm {name} cần dấu ("));
        }
        let arg = self.expr()?;
        if !self.eat(b')') {
            return Err("Thiếu dấu )".into());
        }
        let v = match name.as_str() {
            "sqrt" => arg.sqrt(),
            "abs" => arg.abs(),
            "round" => arg.round(),
            "floor" => arg.floor(),
            "ceil" => arg.ceil(),
            "sin" => arg.sin(),
            "cos" => arg.cos(),
            "tan" => arg.tan(),
            "log" => arg.log10(),
            "ln" => arg.ln(),
            _ => return Err(format!("Không biết hàm {name}")),
        };
        if !v.is_finite() {
            return Err("Kết quả không hợp lệ".into());
        }
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q_at(s: &str, c: Clock) -> Option<EvalHit> {
        query_at(s, c)
    }

    fn text_at(s: &str, c: Clock) -> Option<String> {
        q_at(s, c).map(|h| h.text)
    }

    fn fixed() -> Clock {
        Clock::at_utc(2026, 12, 20, 10, 30)
    }

    #[test]
    fn arithmetic_and_precedence() {
        assert_eq!(eval("2+3*4").unwrap(), 14.);
        assert_eq!(eval("(2+3)*4").unwrap(), 20.);
        assert_eq!(eval("10-4-3").unwrap(), 3.);
        assert_eq!(eval("10/4").unwrap(), 2.5);
        assert_eq!(eval("10%3").unwrap(), 1.);
        assert_eq!(eval("-3+5").unwrap(), 2.);
        assert_eq!(eval("2*-3").unwrap(), -6.);
        assert_eq!(eval("1e3+2").unwrap(), 1002.);
    }

    #[test]
    fn powers_and_functions() {
        assert_eq!(eval("2^10").unwrap(), 1024.);
        assert_eq!(eval("2^3^2").unwrap(), 512.); // luỹ thừa phải kết hợp bên phải
        assert_eq!(eval("-2^2").unwrap(), -4.);
        assert_eq!(eval("2^-1").unwrap(), 0.5);
        assert_eq!(eval("sqrt(16)").unwrap(), 4.);
        assert_eq!(eval("round(2.6)").unwrap(), 3.);
        assert_eq!(eval("abs(-7)").unwrap(), 7.);
        assert!((eval("sin(pi/2)").unwrap() - 1.).abs() < 1e-9);
    }

    #[test]
    fn unicode_operators_and_formatting() {
        assert_eq!(eval("2×3").unwrap(), 6.);
        assert_eq!(eval("10÷4").unwrap(), 2.5);
        assert_eq!(fmt(0.1 + 0.2), "0.3");
        assert_eq!(fmt(4.0), "4");
        assert_eq!(fmt(-0.0), "0");
        assert_eq!(fmt(1. / 3.), "0.3333333333");
    }

    #[test]
    fn large_finite_values_do_not_overflow() {
        let s = fmt(1e300);
        assert!(!s.to_ascii_lowercase().contains("inf"), "1e300 không được thành inf: {s}");
        assert_eq!(s.parse::<f64>().unwrap(), 1e300);
        let neg = fmt(-1e300);
        assert!(!neg.to_ascii_lowercase().contains("inf"), "-1e300 không được thành -inf: {neg}");
        assert_eq!(neg.parse::<f64>().unwrap(), -1e300);
        assert_eq!(fmt(1e20).parse::<f64>().unwrap(), 1e20);
    }

    #[test]
    fn rejects_bad_expressions() {
        assert!(eval("1/0").is_err());
        assert!(eval("2+").is_err());
        assert!(eval("(1+2").is_err());
        assert!(eval("foo(2)").is_err());
        assert!(eval("2 3").is_err());
        assert!(eval("").is_err());
    }

    #[test]
    fn query_only_triggers_on_math() {
        assert_eq!(query("2+2").map(|h| h.text), Some("4".into()));
        assert_eq!(query("=42").map(|h| h.text), Some("42".into()));
        assert_eq!(query("  = sqrt(81) ").map(|h| h.text), Some("9".into()));
        assert!(query("42").is_none(), "số trần không tự thành máy tính");
        assert!(query("7zip").is_none());
        assert!(query("v1.0").is_none());
        assert!(query("chup man hinh").is_none());
        assert!(query("2+").is_none());
        assert!(query("1/0").is_none());
        assert!(query("=").is_none());
    }

    #[test]
    fn unit_conversions() {
        let one = |s: &str| query(s).map(|h| h.text).unwrap_or_default();
        assert_eq!(one("10 cm to in"), "3.937007874 in");
        assert!(one("5kg in lb").starts_with("11.0231131092 lb"), "{}", one("5kg in lb"));
        assert_eq!(one("1gb to mb"), "1000 MB");
        assert_eq!(one("1024 mb to gb"), "1.024 GB");
        assert_eq!(one("1 gib to mib"), "1024 MiB");
        assert_eq!(one("1 mbit to kb"), "125 KB");
        assert_eq!(one("100 c to f"), "212 °F");
        assert_eq!(one("100C to F"), "212 °F");
        assert_eq!(one("32f to c"), "0 °C");
        assert_eq!(one("0c to k"), "273.15 K");
        assert_eq!(one("300 k to c"), "26.85 °C");
        assert_eq!(one("-40 c to f"), "-40 °F");
        assert_eq!(one("2 hours to minutes"), "120 min");
        assert_eq!(one("1 day to hours"), "24 h");
        assert_eq!(one("1 m/s to km/h"), "3.6 km/h");
        assert_eq!(one("60 mph to km/h"), "96.56064 km/h");
        assert!(one("10 km to miles").starts_with("6.2137119224 mi"));
        assert_eq!(one("2 kg to g"), "2000 g");
        assert_eq!(one("1 lb to oz"), "16 oz");
        assert_eq!(one("10 cm -> in"), "3.937007874 in");

        // không kích hoạt nhầm
        assert!(query("10 cm to kg").is_none(), "khác nhóm đơn vị");
        assert!(query("10 cm").is_none(), "thiếu từ khoá đổi");
        assert!(query("10 in").is_none());
        assert!(query("7zip").is_none());
        assert!(query("v1.0").is_none());
        assert!(query("10:30").is_none());
        assert!(query("10 cm in").is_none());
        assert!(query("=10 cm to in").is_some(), "ép bằng = vẫn đổi đơn vị");
    }

    #[test]
    fn percentages() {
        assert_eq!(query("20% of 50").map(|h| h.text), Some("10".into()));
        assert_eq!(query("15% of 200").map(|h| h.text), Some("30".into()));
        assert_eq!(query("20 percent of 50").map(|h| h.text), Some("10".into()));
        assert_eq!(query("12.5% of 80").map(|h| h.text), Some("10".into()));
        assert_eq!(query("=20% of 50").map(|h| h.text), Some("10".into()));
        // modulo thường không bị phá
        assert_eq!(query("10%3").map(|h| h.text), Some("1".into()));
        assert_eq!(query("10 % 3").map(|h| h.text), Some("1".into()));
        assert!(query("20% of").is_none());
        assert!(query("20 percent").is_none());
    }

    #[test]
    fn vietnamese_and_multibyte_tokens_do_not_panic() {
        // Hồi quy: prefixed_base từng cắt &s[..2] giữa ký tự nhiều byte → panic UI.
        for s in ["má", "bảng", "máy", "=máy", "bảng to dec", "máy to dec", "bảng to hex", "máy tính bỏ túi to dec"] {
            let _ = query(s);
        }
        assert!(query("má").is_none());
        assert!(query("bảng").is_none());
        assert!(query("=máy").is_none());
        assert!(query("má to dec").is_none());
        assert!(query("máy to dec").is_none());
        assert!(query("bảng to hex").is_none());
        // Token bắt đầu bằng ký tự đa byte vẫn không bị hiểu nhầm thành cơ số có tiền tố.
        assert!(parse_source_lit("má", None).is_none());
        assert!(parse_source_lit("bảng", None).is_none());
        assert!(prefixed_base("má").is_none());
        assert_eq!(prefixed_base("0x1f"), Some((NumBase::Hex, "1f")));
        assert_eq!(prefixed_base("0B101"), Some((NumBase::Bin, "101")));
    }

    #[test]
    fn number_bases() {
        let one = |s: &str| query(s).map(|h| h.text).unwrap_or_default();
        assert_eq!(one("0x1f to dec"), "31");
        assert_eq!(one("0xFF to dec"), "255");
        assert_eq!(one("255 to hex"), "0xFF");
        assert_eq!(one("10 to hex"), "0xA");
        assert_eq!(one("0b1010 to dec"), "10");
        assert_eq!(one("1010 bin to dec"), "10");
        assert_eq!(one("0o17 to dec"), "15");
        assert_eq!(one("255 to bin"), "0b11111111");
        assert_eq!(one("255 to oct"), "0o377");
        assert_eq!(one("0x1f to bin"), "0b11111");
        assert_eq!(one("1010 bin to hex"), "0xA");
        assert_eq!(one("0x1f"), "31");
        assert_eq!(one("0b1010"), "10");
        assert_eq!(one("0o17"), "15");
        assert_eq!(one("=0x1f"), "31");
        assert!(query("0x1g to dec").is_none());
        assert!(query("0x1f to khac").is_none());
        assert!(query("0b").is_none());
    }

    #[test]
    fn dates_arithmetic_and_differences() {
        let c = fixed();
        assert_eq!(text_at("today", c).as_deref(), Some("20/12/2026"));
        assert_eq!(text_at("tomorrow", c).as_deref(), Some("21/12/2026"));
        assert_eq!(text_at("yesterday", c).as_deref(), Some("19/12/2026"));
        assert_eq!(text_at("TODAY", c).as_deref(), Some("20/12/2026"));
        assert_eq!(text_at("today + 3 days", c).as_deref(), Some("23/12/2026"));
        assert_eq!(text_at("today - 10 days", c).as_deref(), Some("10/12/2026"));
        assert_eq!(text_at("tomorrow + 1 day", c).as_deref(), Some("22/12/2026"));
        assert_eq!(text_at("25/12/2026 + 3 days", c).as_deref(), Some("28/12/2026"));
        assert_eq!(text_at("now + 2 weeks", c).as_deref(), Some("03/01/2027 10:30"));
        assert_eq!(text_at("now + 2 hours", c).as_deref(), Some("20/12/2026 12:30"));
        assert_eq!(text_at("25/12/2026 - today", c).as_deref(), Some("5 ngày"));
        assert_eq!(text_at("today - 25/12/2026", c).as_deref(), Some("-5 ngày"));
        assert_eq!(text_at("2026-12-25 - 2026-12-20", c).as_deref(), Some("5 ngày"));
        assert_eq!(text_at("days until 25/12/2026", c).as_deref(), Some("5 ngày"));
        assert_eq!(text_at("days since 15/12/2026", c).as_deref(), Some("5 ngày"));
        assert_eq!(text_at("weekday 25/12/2026", c).as_deref(), Some("Thứ Sáu"));
        assert_eq!(text_at("weekday 20/12/2026", c).as_deref(), Some("Chủ Nhật"));
        assert_eq!(text_at("weekday 2026-12-21", c).as_deref(), Some("Thứ Hai"));
        // dd/mm/yyyy: 12/25/2026 không hợp lệ (tháng 25) — không tự đoán mm/dd
        assert!(parse_date("25/13/2026").is_none());
        assert!(parse_date("31/02/2026").is_none());
        assert!(parse_date("12/25/2026").is_none());
        // Năm phải đủ 4 chữ số: "1/2/3" là phép chia, "20/12/26" không phải ngày.
        assert!(parse_date("1/2/3").is_none());
        assert!(parse_date("20/12/26").is_none());
        assert!(parse_date("20/12/0000").is_none(), "năm 0 không hợp lệ");
        assert_eq!(query("1/2/3").map(|h| h.text), Some("0.1666666667".into()));
        assert!(query("25/12/26 - today").is_none());
        assert_eq!(text_at("20/12/2026 - 19/12/2026", c).as_deref(), Some("1 ngày"));
        assert_eq!(parse_date("29/02/2028"), Some((2028, 2, 29)));
        assert!(parse_date("29/02/2026").is_none());
        assert!(query("today + x days").is_none());
        assert!(query("today / 2").is_none());
        assert_eq!(text_at("=today", c).as_deref(), Some("20/12/2026"));
    }

    #[test]
    fn timezones_and_local_clock() {
        let c = fixed(); // 10:30 UTC
        assert_eq!(text_at("now", c).as_deref(), Some("20/12/2026 10:30"));
        assert_eq!(text_at("now to vn", c).as_deref(), Some("20/12/2026 17:30 · VN (UTC+7)"));
        assert_eq!(text_at("now utc to vn", c).as_deref(), Some("20/12/2026 17:30 · VN (UTC+7)"));
        assert_eq!(text_at("now to utc", c).as_deref(), Some("20/12/2026 10:30 · UTC"));
        assert_eq!(text_at("now to us-pacific", c).as_deref(), Some("20/12/2026 02:30 · US Pacific (UTC-8)"));
        assert_eq!(text_at("now to us-east", c).as_deref(), Some("20/12/2026 05:30 · US Eastern (UTC-5)"));
        assert_eq!(text_at("now to utc+7", c).as_deref(), Some("20/12/2026 17:30 · UTC+7"));
        assert_eq!(text_at("16:30 utc to vn", c).as_deref(), Some("20/12/2026 23:30 · VN (UTC+7)"));
        assert_eq!(text_at("09:30 vn to utc", c).as_deref(), Some("20/12/2026 02:30 · UTC"));
        // giờ máy +7: cùng mốc UTC 03:30 → giờ máy 10:30, đổi sang UTC ra 03:30
        let local_vn = Clock { unix_secs: Clock::at_utc(2026, 12, 20, 3, 30).unix_secs, local_offset_mins: 7 * 60 };
        assert_eq!(text_at("now", local_vn).as_deref(), Some("20/12/2026 10:30"));
        assert_eq!(text_at("now to utc", local_vn).as_deref(), Some("20/12/2026 03:30 · UTC"));
        assert_eq!(text_at("today", local_vn).as_deref(), Some("20/12/2026"));
        assert_eq!(text_at("16:30 vn to utc", local_vn).as_deref(), Some("20/12/2026 09:30 · UTC"));
        assert!(query("now to mars").is_none());
        assert!(query("now to utc+99").is_none());
        assert!(query("25:00 utc to vn").is_none());
    }
}
