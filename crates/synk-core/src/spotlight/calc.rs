//! Máy tính nội tuyến cho Spotlight: cộng trừ nhân chia, luỹ thừa, ngoặc, vài hàm thông dụng.
//! Không dùng thư viện ngoài; chỉ nhận biểu thức ASCII (chuẩn hoá × ÷ − , trước khi tính).

#[derive(Debug, Clone, PartialEq)]
pub struct EvalHit {
    /// biểu thức đã gửi vào máy tính (không gồm dấu `=` ép buộc)
    pub expr: String,
    pub value: f64,
    /// kết quả đã định dạng để hiển thị / chép
    pub text: String,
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

/// `query` → kết quả máy tính nếu hợp lệ. `=` đầu chuỗi ép tính (kể cả `=42`).
pub fn query(raw: &str) -> Option<EvalHit> {
    let trimmed = raw.trim();
    let (forced, body) = match trimmed.strip_prefix('=') {
        Some(b) => (true, b.trim()),
        None => (false, trimmed),
    };
    if body.is_empty() {
        return None;
    }
    if !forced && !looks_like_expression(body) {
        return None;
    }
    let value = eval(body).ok()?;
    Some(EvalHit { expr: body.to_string(), value, text: fmt(value) })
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
}
