//! Font chấm 5×7 + chữ số co giãn lấp khung (chép đúng app/src/lib/lcd.ts: G, text, textW, fitDims, textFit, CHECK).

use super::Lit;
use gpui_kit::Rgba;

const G: &[(char, [&str; 7])] = &[
    ('0', ["01110", "10001", "10011", "10101", "11001", "10001", "01110"]),
    ('1', ["00100", "01100", "00100", "00100", "00100", "00100", "01110"]),
    ('2', ["01110", "10001", "00001", "00010", "00100", "01000", "11111"]),
    ('3', ["11110", "00001", "00001", "01110", "00001", "00001", "11110"]),
    ('4', ["00010", "00110", "01010", "10010", "11111", "00010", "00010"]),
    ('5', ["11111", "10000", "11110", "00001", "00001", "10001", "01110"]),
    ('6', ["00110", "01000", "10000", "11110", "10001", "10001", "01110"]),
    ('7', ["11111", "00001", "00010", "00100", "01000", "01000", "01000"]),
    ('8', ["01110", "10001", "10001", "01110", "10001", "10001", "01110"]),
    ('9', ["01110", "10001", "10001", "01111", "00001", "00010", "01100"]),
    ('-', ["00000", "00000", "00000", "11111", "00000", "00000", "00000"]),
    ('O', ["01110", "10001", "10001", "10001", "10001", "10001", "01110"]),
    ('K', ["10001", "10010", "10100", "11000", "10100", "10010", "10001"]),
    (' ', ["00000", "00000", "00000", "00000", "00000", "00000", "00000"]),
];

/// Dấu tích 11×8 (lcd.ts CHECK).
pub const CHECK: [&str; 8] =
    ["00000000001", "00000000011", "00000000110", "10000001100", "11000011000", "01100110000", "00111100000", "00011000000"];

fn glyph(ch: char) -> &'static [&'static str; 7] {
    G.iter().find(|(c, _)| *c == ch).map(|(_, g)| g).unwrap_or(&G[G.len() - 1].1)
}

fn on(g: &[&str; 7], x: usize, y: usize) -> bool {
    g[y].as_bytes()[x] == b'1'
}

/// Chữ cỡ `scale` (mỗi chấm font = scale×scale chấm màn) từ cột c0, hàng r0; trả cột kế tiếp.
pub fn text(lit: &mut Lit, s: &str, c0: i32, r0: i32, scale: i32, color: Rgba) -> i32 {
    let mut c = c0;
    for ch in s.chars() {
        let g = glyph(ch);
        for y in 0..7 {
            for x in 0..5 {
                if on(g, x, y) {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            lit.set(c + x as i32 * scale + sx, r0 + y as i32 * scale + sy, color);
                        }
                    }
                }
            }
        }
        c += 6 * scale;
    }
    c
}

pub fn text_w(s: &str, scale: i32) -> i32 {
    s.chars().count() as i32 * 6 * scale - scale
}

/// Chia chiều cao h chấm cho 7 hàng font, bề rộng cho 5 cột: nét đều s chấm, chấm dư dồn vào hàng/cột "thân".
#[derive(Debug, PartialEq)]
pub struct Dims {
    pub s: i32,
    pub rh: [i32; 7],
    pub cw: [i32; 5],
    pub w: i32,
}

pub fn fit_dims(h: i32) -> Dims {
    let s = (h / 7).max(1);
    let mut rh = [s; 7];
    let mut cw = [s; 5];
    let extra_r = (h - 7 * s).max(0) as usize;
    for &i in [1usize, 5, 2, 4, 0, 6, 3].iter().take(extra_r) {
        rh[i] += 1;
    }
    let w = (5 * s).max((h as f64 * 5.0 / 7.0).round() as i32); // Math.round (dương → như round-half-up)
    let extra_c = (w - 5 * s).clamp(0, 5) as usize;
    for &i in [1usize, 3, 2, 0, 4].iter().take(extra_c) {
        cw[i] += 1;
    }
    Dims { s, rh, cw, w: cw.iter().sum() }
}

pub fn text_fit_w(s: &str, h: i32) -> i32 {
    let d = fit_dims(h);
    s.chars().count() as i32 * (d.w + d.s) - d.s
}

/// Chữ số co giãn lấp khung cao h chấm.
pub fn text_fit(lit: &mut Lit, s: &str, c0: i32, r0: i32, h: i32, color: Rgba) -> i32 {
    let d = fit_dims(h);
    let mut c = c0;
    for ch in s.chars() {
        let g = glyph(ch);
        let mut y = r0;
        for gy in 0..7 {
            let mut x = c;
            for gx in 0..5 {
                if on(g, gx, gy) {
                    for a in 0..d.cw[gx] {
                        for b in 0..d.rh[gy] {
                            lit.set(x + a, y + b, color);
                        }
                    }
                }
                x += d.cw[gx];
            }
            y += d.rh[gy];
        }
        c += d.w + d.s;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_dims_khop_ts() {
        // giá trị tính tay theo lcd.ts: h=18 → s=2, dư 4 hàng → rh[1,5,2,4]+1; w=round(12.857)=13 → dư 3 cột → cw[1,3,2]+1
        let d = fit_dims(18);
        assert_eq!(d.s, 2);
        assert_eq!(d.rh, [2, 3, 3, 2, 3, 3, 2]);
        assert_eq!(d.cw, [2, 3, 3, 3, 2]);
        assert_eq!(d.w, 13);
        assert_eq!(text_fit_w("66", 18), 2 * 15 - 2);
        // h=7 → s=1, không dư
        assert_eq!(fit_dims(7), Dims { s: 1, rh: [1; 7], cw: [1; 5], w: 5 });
    }

    #[test]
    fn text_dem_cham() {
        let mut lit = Lit::default();
        let end = text(&mut lit, "1", 0, 0, 1, Rgba::default());
        assert_eq!(end, 6);
        assert_eq!(lit.len(), 2 + 1 + 1 + 1 + 1 + 1 + 3); // số '1' có 10 chấm
        assert_eq!(text_w("12", 2), 22);
    }
}

/// 09/12 — màn "✓ OK" khi tháo xong (frames.ts frameDone): dấu tích + OK, cỡ to nhất vừa màn, canh trái (cột 1) như số tốc độ.
pub fn done_mark(lit: &mut Lit, cols: i32, rows: i32, color: Rgba) {
    let cw = CHECK[0].len() as i32;
    let fits = |k: i32| 8 * k <= rows - 2 && cw * k + 3 * k + text_w("OK", k) <= cols - 2;
    let mut s = 1;
    while fits(s + 1) {
        s += 1;
    }
    let (x0, y0) = (1, (rows - 8 * s).div_euclid(2));
    for (y, row) in CHECK.iter().enumerate() {
        for (x, v) in row.chars().enumerate() {
            if v == '1' {
                for a in 0..s {
                    for b in 0..s {
                        lit.set(x0 + x as i32 * s + a, y0 + y as i32 * s + b, color);
                    }
                }
            }
        }
    }
    text(lit, "OK", x0 + cw * s + 3 * s, (rows - 7 * s).div_euclid(2), s, color);
}
