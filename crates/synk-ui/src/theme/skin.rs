//! Luật màu riêng từng chủ đề (app/src/themes.css) — phần không phải biến màu nên tokens.rs không sinh được.
//! Chép tay theo từng luật CSS; thêm dần khi dựng màn tương ứng (ghi kèm dòng CSS gốc).

use super::Theme;
use gpui_kit::{rgb, Rgba};

/// Tab đang chọn trên thanh tiêu đề: (nền, chữ, nét icon).
/// app.css `.tabs button.on{background:var(--s3);color:var(--t1)}` + themes.css `.th-x .tabs button.on{…}`.
pub fn tab_on(th: &Theme) -> (Rgba, Rgba, Rgba) {
    let p = &th.css;
    let ink = rgb(0x111111);
    match th.id {
        'a' | 'd' => (rgb(0xffffff), ink, ink),
        'b' => (p.ok, ink, ink),
        _ => (p.s3, p.t1, p.t1), // C: nền s3, icon t1 (themes.css:72-73)
    }
}

/// Nút chính `.btn.pri`: (nền, viền, chữ). themes.css `.th .btn.pri{background:var(--ok);…;color:#111}`, C: `#f2f2f2 / #000`.
pub fn btn_pri(th: &Theme) -> (Rgba, Rgba, Rgba) {
    match th.id {
        'c' => (rgb(0xf2f2f2), rgb(0xf2f2f2), rgb(0x000000)),
        _ => (th.css.ok, th.css.ok, rgb(0x111111)),
    }
}

/// Thanh chỉ số `.mbar`: (cao, gạch chéo trên phần đầy, hiện vạch mốc `s`).
/// app.css 6 px · B `.th-b .mbar{height:8px}` + gạch chéo · C `.th-c .mbar{height:3px}` + ẩn `s`.
pub fn mbar(th: &Theme) -> (f32, bool, bool) {
    match th.id {
        'b' => (8., true, true),
        'c' => (3., false, false),
        _ => (6., false, true),
    }
}

/// Màu hộp thoại (ui-standard.css .dlg…; D: thẻ kem chữ đen).
pub struct DlgSkin {
    pub bg: Rgba,
    pub border: Rgba,
    pub title: Rgba,
    pub list_fg: Rgba,
    pub list_bg: Rgba,
    pub body: Rgba,
}

pub fn dialog(th: &Theme) -> DlgSkin {
    let p = &th.css;
    match th.id {
        'd' => DlgSkin {
            bg: p.card_l.unwrap_or(rgb(0xffffff)),
            border: Rgba { r: 0., g: 0., b: 0., a: 0. },
            title: p.ink.unwrap_or(rgb(0x111111)),
            list_fg: p.ink.unwrap_or(rgb(0x111111)),
            list_bg: Rgba { r: 0., g: 0., b: 0., a: 0.05 },
            body: p.ink3.unwrap_or(rgb(0x555555)),
        },
        _ => DlgSkin { bg: p.s1, border: p.line2, title: p.t1, list_fg: p.t1, list_bg: p.s2, body: p.t2 },
    }
}

/// Ô chỉ số khay `.mini-sens > div` (c = màu loại CAT, on = đang lên màn chấm).
pub struct MiniSkin {
    pub bg: Rgba,
    pub border: Rgba,
    /// D: viền trong 2 px màu loại (box-shadow inset)
    pub inset: Option<Rgba>,
    /// màu `.k` (icon theo currentColor khi đang chọn)
    pub k: Rgba,
    pub v: Rgba,
    pub chip_ok: Rgba,
    pub chip_warn: Rgba,
    pub chip_bad: Rgba,
    pub chip_na: Rgba,
}

/// app.css:273-279 (`.mini-sens > div` nền s2, viền line; `.on` nền mix(c 6 %, s2), viền c 50 %, `.k` màu c)
/// + themes.css: A/B/D viền trong suốt (23, 48, 85) · B `.on` nền đặc c, chữ #111 (61-62) ·
/// D nền card-l, `.k` ink3, `.v` ink, `.on` nền trắng + viền trong 2 px c, chip ok #2c9e4b / na ink3 (85-96).
pub fn mini_cell(th: &Theme, c: Rgba, on: bool) -> MiniSkin {
    let p = &th.css;
    let clear = Rgba { r: 0., g: 0., b: 0., a: 0. };
    let mix = |a: Rgba, b: Rgba, k: f32| Rgba { r: a.r * k + b.r * (1. - k), g: a.g * k + b.g * (1. - k), b: a.b * k + b.b * (1. - k), a: 1. };
    let mut s = MiniSkin {
        bg: p.s2,
        border: if th.id == 'c' { p.line } else { clear },
        inset: None,
        k: p.t3,
        v: p.t1,
        chip_ok: p.ok,
        chip_warn: p.warn,
        chip_bad: p.bad,
        chip_na: p.t3,
    };
    if th.id == 'd' {
        let ink = p.ink.unwrap_or(rgb(0x141414));
        let ink3 = p.ink3.unwrap_or(rgb(0x6b6b65));
        s.bg = p.card_l.unwrap_or(rgb(0xf2f2ec));
        s.k = ink3;
        s.v = ink;
        s.chip_ok = rgb(0x1f7a38);
        s.chip_warn = rgb(0x8a5a00);
        s.chip_bad = rgb(0xc62828);
        s.chip_na = ink3;
        if on {
            s.bg = rgb(0xffffff);
            s.inset = Some(c);
            s.k = ink;
        }
        return s;
    }
    if on {
        match th.id {
            'b' => {
                let ink = rgb(0x111111);
                s.bg = c;
                s.border = c;
                s.k = ink;
                s.v = ink;
                s.chip_ok = ink;
                s.chip_warn = ink;
                s.chip_bad = ink;
                s.chip_na = ink;
            }
            _ => {
                s.bg = mix(c, p.s2, 0.06);
                if th.id == 'c' {
                    s.border = Rgba { a: c.a * 0.5, ..c };
                }
                s.k = c;
            }
        }
    }
    s
}
