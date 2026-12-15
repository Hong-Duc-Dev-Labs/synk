//! Toán màu cho Hút màu (HutMau.svelte): HEX / HSL / OKLCH, tương phản WCAG, tên màu tiếng Việt, lịch sử 20 màu
//! (khoá `colors` trong chup.txt, ngăn bằng dấu phẩy).

pub type Rgb = [u8; 3];

pub fn hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

pub fn from_hex(h: &str) -> Option<Rgb> {
    let h = h.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// (h 0..360, s 0..100, l 0..100) làm tròn
pub fn hsl(c: Rgb) -> (i32, i32, i32) {
    let (r, g, b) = (c[0] as f64 / 255., c[1] as f64 / 255., c[2] as f64 / 255.);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((mx + mn) / 2., mx - mn);
    if d == 0. {
        return (0, 0, (l * 100.).round() as i32);
    }
    let s = d / (1. - (2. * l - 1.).abs());
    let h = if mx == r { ((g - b) / d).rem_euclid(6.) } else if mx == g { (b - r) / d + 2. } else { (r - g) / d + 4. };
    (((h * 60. + 360.) % 360.).round() as i32, (s * 100.).round() as i32, (l * 100.).round() as i32)
}

/// OKLCH (Björn Ottosson): (L 0..1, C, H độ)
pub fn oklch(c: Rgb) -> (f64, f64, f64) {
    let lin = |v: u8| {
        let v = v as f64 / 255.;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    let ll = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
    let a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
    let bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
    (ll, a.hypot(bb), (bb.atan2(a).to_degrees() + 360.) % 360.)
}

fn lum(c: Rgb) -> f64 {
    let f = |v: u8| {
        let v = v as f64 / 255.;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

/// tỉ lệ tương phản WCAG 2.1
pub fn ratio(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

pub fn grade(r: f64) -> &'static str {
    if r >= 7. { "AAA" } else if r >= 4.5 { "AA" } else if r >= 3. { "AA lớn" } else { "Kém" }
}

/// chữ đen (true) hay trắng trên nền màu này
pub fn ink_dark(c: Rgb) -> bool {
    (0.299 * c[0] as f64 + 0.587 * c[1] as f64 + 0.114 * c[2] as f64) / 255. > 0.6
}

pub fn name_of(c: Rgb) -> String {
    let (h, s, l) = hsl(c);
    if l >= 96 {
        return "Trắng".into();
    }
    if l <= 6 {
        return "Đen".into();
    }
    if s <= 8 {
        return if l > 70 { "Xám nhạt" } else if l < 30 { "Xám than" } else { "Xám" }.into();
    }
    const H: [(i32, &str); 16] = [(12, "Đỏ"), (30, "Cam đỏ"), (45, "Cam"), (62, "Vàng"), (80, "Vàng chanh"), (100, "Xanh chanh"), (150, "Xanh lá"), (175, "Xanh ngọc"), (200, "Xanh băng"), (225, "Xanh trời"), (255, "Xanh dương"), (280, "Tím than"), (305, "Tím"), (335, "Hồng"), (350, "Hồng đỏ"), (361, "Đỏ")];
    let mut n = H.iter().find(|(x, _)| h < *x).map(|(_, n)| *n).unwrap_or("Đỏ").to_string();
    if n == "Cam" && l < 35 {
        n = "Nâu".into();
    }
    let tone = if l > 78 { " nhạt" } else if l < 28 { " đậm" } else if s < 30 { " xỉn" } else { "" };
    n + tone
}

/// 4 dạng chép được: (nhãn, giá trị)
pub fn formats(c: Rgb) -> Vec<(&'static str, String)> {
    let (h, s, l) = hsl(c);
    let (ol, oc, oh) = oklch(c);
    vec![
        ("HEX", hex(c)),
        ("RGB", format!("rgb({} {} {})", c[0], c[1], c[2])),
        ("HSL", format!("hsl({h} {s}% {l}%)")),
        ("OKLCH", format!("oklch({:.1}% {:.3} {:.0})", ol * 100., oc, oh)),
    ]
}

const MAX: usize = 20;

pub fn history() -> Vec<String> {
    synk_core::settings::setting("colors").map(|v| v.split(',').filter(|h| from_hex(h).is_some()).take(MAX).map(String::from).collect()).unwrap_or_default()
}

pub fn push_history(h: &str) {
    let mut v = history();
    v.retain(|x| x != h);
    v.insert(0, h.to_string());
    v.truncate(MAX);
    synk_core::settings::set_setting("colors", &v.join(","));
}

pub fn clear_history() {
    synk_core::settings::set_setting("colors", "");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        assert_eq!(hex([184, 238, 138]), "#B8EE8A");
        assert_eq!(from_hex("#B8EE8A"), Some([184, 238, 138]));
        assert_eq!(from_hex("B8EE8A"), None);
    }
    #[test]
    fn hsl_known() {
        assert_eq!(hsl([255, 0, 0]), (0, 100, 50));
        assert_eq!(hsl([0, 0, 255]), (240, 100, 50));
        assert_eq!(hsl([128, 128, 128]), (0, 0, 50));
    }
    #[test]
    fn oklch_white_black() {
        let (l, c, _) = oklch([255, 255, 255]);
        assert!((l - 1.0).abs() < 0.01 && c < 0.01);
        assert!(oklch([0, 0, 0]).0 < 0.01);
    }
    #[test]
    fn contrast() {
        assert!((ratio([0, 0, 0], [255, 255, 255]) - 21.).abs() < 0.01);
        assert_eq!(grade(21.), "AAA");
        assert_eq!(grade(2.0), "Kém");
    }
    #[test]
    fn names() {
        assert_eq!(name_of([255, 255, 255]), "Trắng");
        assert_eq!(name_of([0, 0, 0]), "Đen");
        assert_eq!(name_of([255, 0, 0]), "Đỏ");
    }
}
