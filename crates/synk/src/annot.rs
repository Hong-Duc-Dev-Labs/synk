//! Vẽ chú thích lên ảnh chụp (port gọn từ Capture.svelte): mũi tên · chữ nhật · elip · bút · dạ quang · chữ · số · làm mờ (mosaic).
//! Toạ độ hình = px logic của lớp phủ; `apply` rasterize vào ảnh RGBA đã cắt (nhân `scale`).

use gpui_kit::*;
use synk_core::capture::Shot;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Arrow,
    Rect,
    Ellipse,
    Pen,
    Marker,
    Text,
    Num,
    Blur,
}

pub const KINDS: [(Kind, &str); 8] = [(Kind::Arrow, "Mũi tên"), (Kind::Rect, "Chữ nhật"), (Kind::Ellipse, "Elip"), (Kind::Pen, "Bút"), (Kind::Marker, "Dạ quang"), (Kind::Text, "Chữ"), (Kind::Num, "Số"), (Kind::Blur, "Làm mờ")];
pub const COLORS: [u32; 6] = [0xE5484D, 0xF5A524, 0xFFE14D, 0x46C37B, 0x3E8BFF, 0xFFFFFF];
pub const WIDTHS: [f32; 3] = [3., 5., 8.];
/// cỡ chữ theo 3 nấc độ dày
pub const SIZES: [f32; 3] = [20., 30., 44.];
/// kiểu mũi tên (`Shape::st`)
pub const ARROWS: [(&str, &str); 4] = [("cb-arrow", "Mũi tên thẳng"), ("cb-ar-curve", "Mũi tên cong: kéo vòng theo hướng muốn uốn"), ("cb-ar-both", "Mũi tên hai đầu"), ("cb-ar-elbow", "Mũi tên gấp khúc")];
/// kiểu chữ như story (`Shape::st`)
pub const TEXTS: [&str; 3] = ["Viền chữ", "Nền đặc bo tròn", "Nền mờ trong"];
const FACE: &str = "Segoe UI";

#[derive(Clone)]
pub struct Shape {
    pub kind: Kind,
    pub pts: Vec<(f32, f32)>,
    pub color: u32,
    pub w: f32,
    pub n: u32,
    /// kiểu con: [`ARROWS`] với mũi tên, [`TEXTS`] với chữ
    pub st: u8,
    /// độ cong của mũi tên cong: lệch khỏi đường thẳng (px, có dấu)
    pub bend: f32,
    pub text: String,
    pub trail: Vec<(f32, f32)>,
}

impl Shape {
    pub fn new(kind: Kind, p: (f32, f32), color: u32, w: f32, n: u32) -> Shape {
        Shape { kind, pts: vec![p, p], color, w, n, st: 0, bend: 0., text: String::new(), trail: vec![] }
    }
    pub fn drag(&mut self, p: (f32, f32)) {
        match self.kind {
            Kind::Pen | Kind::Marker => self.pts.push(p),
            _ => self.pts[1] = p,
        }
        if self.kind == Kind::Arrow && self.st == 1 {
            self.trail.push(p);
            self.bend = bend_of(&self.trail, self.pts[0], p);
        }
    }
}

/// Độ cong theo đường tay kéo (điểm lệch xa nhất so với đường thẳng a→b); kéo gần thẳng thì tự cong nhẹ lên trên.
fn bend_of(trail: &[(f32, f32)], a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    if len < 1. {
        return 0.;
    }
    let best = trail.iter().map(|p| ((p.0 - a.0) * dy - (p.1 - a.1) * dx) / len).fold(0f32, |m, d| if d.abs() > m.abs() { d } else { m });
    if best.abs() < len * 0.08 {
        return if dx < 0. { -len * 0.22 } else { len * 0.22 };
    }
    best.clamp(-len * 0.6, len * 0.6)
}

/// thân mũi tên theo kiểu: đường gấp nhỏ từ a tới b
fn arrow_line(s: &Shape) -> Vec<(f32, f32)> {
    let (a, b) = (s.pts[0], s.pts[1]);
    let quad = |p: (f32, f32), c: (f32, f32), q: (f32, f32), n: usize| {
        (0..=n).map(move |i| {
            let t = i as f32 / n as f32;
            let u = 1. - t;
            (u * u * p.0 + 2. * u * t * c.0 + t * t * q.0, u * u * p.1 + 2. * u * t * c.1 + t * t * q.1)
        })
    };
    match s.st {
        1 => {
            let len = (b.0 - a.0).hypot(b.1 - a.1).max(0.001);
            let k = 2. * s.bend / len;
            let c = ((a.0 + b.0) / 2. + (b.1 - a.1) * k, (a.1 + b.1) / 2. - (b.0 - a.0) * k);
            quad(a, c, b, 32).collect()
        }
        3 => {
            let r = ((b.0 - a.0).abs() / 2.).min((b.1 - a.1).abs() / 2.).min(18.);
            if r < 3. {
                return vec![a, b];
            }
            let c = (b.0, a.1);
            let mut v = vec![a];
            v.extend(quad((c.0 - (b.0 - a.0).signum() * r, c.1), c, (c.0, c.1 + (b.1 - a.1).signum() * r), 8));
            v.push(b);
            v
        }
        _ => vec![a, b],
    }
}

/// các đoạn thẳng tạo nên nét của hình (px logic)
pub fn segments(s: &Shape) -> Vec<((f32, f32), (f32, f32))> {
    let (a, b) = (s.pts[0], *s.pts.last().unwrap());
    match s.kind {
        Kind::Arrow => {
            let line = arrow_line(s);
            let hl = (s.w * 5.).max(14.).min((b.0 - a.0).hypot(b.1 - a.1).max(0.001));
            let mut v: Vec<_> = line.windows(2).map(|w| (w[0], w[1])).collect();
            let mut head = |tip: (f32, f32), from: (f32, f32)| {
                let ang = (tip.1 - from.1).atan2(tip.0 - from.0) + std::f32::consts::PI;
                for d in [0.45f32, -0.45] {
                    v.push((tip, (tip.0 + hl * (ang + d).cos(), tip.1 + hl * (ang + d).sin())));
                }
            };
            head(b, line[line.len() - 2]);
            if s.st == 2 {
                head(a, line[1]);
            }
            v
        }
        Kind::Rect | Kind::Blur => {
            let (c, d) = ((a.0, b.1), (b.0, a.1));
            vec![(a, c), (c, b), (b, d), (d, a)]
        }
        Kind::Ellipse => {
            let (cx, cy, rx, ry) = ((a.0 + b.0) / 2., (a.1 + b.1) / 2., (b.0 - a.0).abs() / 2., (b.1 - a.1).abs() / 2.);
            let pts: Vec<(f32, f32)> = (0..=64).map(|i| {
                let t = i as f32 / 64. * std::f32::consts::TAU;
                (cx + rx * t.cos(), cy + ry * t.sin())
            }).collect();
            pts.windows(2).map(|w| (w[0], w[1])).collect()
        }
        Kind::Pen | Kind::Marker => s.pts.windows(2).map(|w| (w[0], w[1])).collect(),
        Kind::Num | Kind::Text => vec![],
    }
}

const DIGITS: [[u8; 5]; 10] = [[7, 5, 5, 5, 7], [2, 6, 2, 2, 7], [7, 1, 7, 4, 7], [7, 1, 7, 1, 7], [5, 5, 7, 1, 1], [7, 4, 7, 1, 7], [7, 4, 7, 5, 7], [7, 1, 1, 1, 1], [7, 5, 7, 5, 7], [7, 5, 7, 1, 7]];

/// cạnh 1 ô mờ (px logic) — vùng rất rộng thì ô to hơn để xem trước không phải vẽ quá nhiều ô. Dùng chung cho xem trước và ảnh lưu.
fn block(w: f32, h: f32) -> f32 {
    (w * h / 6000.).sqrt().max(10.)
}

/// các ô vuông tạo nên con số (toạ độ góc trên trái so với tâm, cạnh ô = `cell`)
fn digit_cells(n: u32, cell: f32) -> Vec<(f32, f32)> {
    let txt = n.to_string();
    let tw = txt.len() as f32 * 4. * cell - cell;
    let mut out = vec![];
    for (ci, ch) in txt.chars().enumerate() {
        let d = ch.to_digit(10).unwrap_or(0) as usize;
        for (ry, bits) in DIGITS[d].iter().enumerate() {
            for rx in 0..3 {
                if bits >> (2 - rx) & 1 == 1 {
                    out.push((-tw / 2. + (ci as f32 * 4. + rx as f32) * cell, (ry as f32 - 2.5) * cell));
                }
            }
        }
    }
    out
}

/// màu số trên nền tròn
fn digit_color(c: u32) -> u32 {
    if c == 0xFFFFFF || c == 0xFFE14D { 0x111111 } else { 0xFFFFFF }
}

/// chữ đen hay trắng trên nền màu `c`
pub fn ink(c: u32) -> u32 {
    let l = 0.299 * (c >> 16 & 255) as f32 + 0.587 * (c >> 8 & 255) as f32 + 0.114 * (c & 255) as f32;
    if l > 153. { 0x111111 } else { 0xFFFFFF }
}

/// Khung chữ theo cỡ chữ `z`: (lề ngang, cao khung, bán kính bo, độ dày viền chữ). Dùng chung cho xem trước và ảnh lưu.
fn text_box(z: f32) -> (f32, f32, f32, f32) {
    (z * 0.42, z * 1.5, z * 0.38, (z / 9.).max(1.5))
}

/// Mặt nạ chữ (0..255) cao `h` px, chữ nằm giữa theo chiều dọc, chừa `m` px hai bên. Trả (rộng cả lề, mặt nạ).
fn text_mask(text: &str, z: f32, h: i32, m: i32) -> Option<(i32, Vec<u8>)> {
    use windows::Win32::Foundation::{COLORREF, SIZE};
    use windows::Win32::Graphics::Gdi::*;
    let t: Vec<u16> = text.encode_utf16().collect();
    if t.is_empty() || h <= 0 {
        return None;
    }
    let face: Vec<u16> = FACE.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let dc = CreateCompatibleDC(None);
        let font = CreateFontW(-(z.round() as i32), 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, (DEFAULT_PITCH.0 as u32) | (FF_DONTCARE.0 as u32), windows::core::PCWSTR(face.as_ptr()));
        let of = SelectObject(dc, font.into());
        let mut sz = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &t, &mut sz);
        let w = (sz.cx + 2 * m).clamp(1, 16000);
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut out = None;
        if let Ok(bmp) = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0) {
            if !bits.is_null() {
                let ob = SelectObject(dc, bmp.into());
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, COLORREF(0xFFFFFF));
                let _ = TextOutW(dc, m, (h - sz.cy) / 2, &t);
                let _ = GdiFlush();
                let px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
                out = Some((w, px.chunks_exact(4).map(|p| p[1]).collect()));
                SelectObject(dc, ob);
            }
            let _ = DeleteObject(bmp.into());
        }
        SelectObject(dc, of);
        let _ = DeleteObject(font.into());
        let _ = DeleteDC(dc);
        out
    }
}

/// vẽ chữ lên ảnh; (x, y) = góc trên trái khung, `z` = cỡ chữ (px ảnh)
fn draw_text(img: &mut Shot, s: &Shape, x: f32, y: f32, z: f32) {
    let (padx, bh, rad, edge) = text_box(z);
    let m = padx.ceil() as i32;
    let bh = bh.round() as i32;
    let Some((bw, mask)) = text_mask(&s.text, z, bh, m) else { return };
    let (x, y) = (x.round() as i32, y.round() as i32);
    let r = edge.ceil() as i32;
    let ring: Vec<(i32, i32)> = (-r..=r).flat_map(|j| (-r..=r).map(move |i| (i, j))).filter(|(i, j)| ((i * i + j * j) as f32).sqrt() <= edge + 0.3).collect();
    let at = |i: i32, j: i32| if i < 0 || j < 0 || i >= bw || j >= bh { 0 } else { mask[(j * bw + i) as usize] };
    for j in 0..bh {
        for i in 0..bw {
            let (xx, yy) = (x + i, y + j);
            if xx < 0 || yy < 0 || xx >= img.w || yy >= img.h {
                continue;
            }
            let p = &mut img.px[((yy * img.w + xx) * 4) as usize..];
            if s.st == 0 {
                let o = ring.iter().map(|(a, b)| at(i + a, j + b)).max().unwrap_or(0);
                blend(p, ink(s.color), o as f32 / 255.);
            } else {
                // khung bo tròn, mép mịn
                let (hw, hh) = (bw as f32 / 2., bh as f32 / 2.);
                let (dx, dy) = (((i as f32 + 0.5 - hw).abs() - hw + rad).max(0.), ((j as f32 + 0.5 - hh).abs() - hh + rad).max(0.));
                let cov = (rad + 0.5 - dx.hypot(dy)).clamp(0., 1.);
                let (c, a) = if s.st == 1 { (s.color, 1.) } else { (0x111111, 0.55) };
                blend(p, c, cov * a);
            }
            blend(p, if s.st == 1 { ink(s.color) } else { s.color }, at(i, j) as f32 / 255.);
        }
    }
}

/// 1 ô mờ khi xem trước: x, y, w, h (px logic), màu
pub type Tile = (f32, f32, f32, f32, [u8; 3]);

/// Ô mờ của hình `s` để vẽ ngay trong lúc kéo, cắt theo vùng chọn (x0, y0, x1, y1). `pixel` đọc màu ảnh chụp tại điểm logic.
pub fn mosaic(s: &Shape, sel: (f32, f32, f32, f32), pixel: impl Fn(f32, f32) -> [u8; 3]) -> Vec<Tile> {
    if s.kind != Kind::Blur {
        return vec![];
    }
    let (a, b) = (s.pts[0], *s.pts.last().unwrap());
    let (x0, y0, x1, y1) = (a.0.min(b.0).max(sel.0), a.1.min(b.1).max(sel.1), a.0.max(b.0).min(sel.2), a.1.max(b.1).min(sel.3));
    if x1 <= x0 || y1 <= y0 {
        return vec![];
    }
    let blk = block(x1 - x0, y1 - y0);
    let mut out = vec![];
    let mut y = y0;
    while y < y1 {
        let h = blk.min(y1 - y);
        let mut x = x0;
        while x < x1 {
            let w = blk.min(x1 - x);
            let mut sum = [0u32; 3];
            for j in 0..5 {
                for i in 0..5 {
                    let c = pixel(x + w * (i as f32 + 0.5) / 5., y + h * (j as f32 + 0.5) / 5.);
                    for k in 0..3 {
                        sum[k] += c[k] as u32;
                    }
                }
            }
            out.push((x, y, w, h, sum.map(|v| (v / 25) as u8)));
            x += blk;
        }
        y += blk;
    }
    out
}

fn blend(px: &mut [u8], c: u32, a: f32) {
    let col = [(c >> 16) as f32, (c >> 8 & 255) as f32, (c & 255) as f32];
    for i in 0..3 {
        px[i] = (px[i] as f32 * (1. - a) + col[i] * a).round() as u8;
    }
}

/// vẽ các hình lên `img` (đã cắt từ vùng có góc trên trái (ox, oy) px logic), `sc` = px ảnh / px logic
pub fn apply(img: &mut Shot, shapes: &[Shape], ox: f32, oy: f32, sc: f32) {
    let (w, h) = (img.w, img.h);
    let m = |p: (f32, f32)| ((p.0 - ox) * sc, (p.1 - oy) * sc);
    for s in shapes {
        match s.kind {
            Kind::Blur => {
                let (a, b) = (m(s.pts[0]), m(*s.pts.last().unwrap()));
                let (x0, x1, y0, y1) = ((a.0.min(b.0) as i32).clamp(0, w), (a.0.max(b.0) as i32).clamp(0, w), (a.1.min(b.1) as i32).clamp(0, h), (a.1.max(b.1) as i32).clamp(0, h));
                let blk = ((block((x1 - x0) as f32 / sc, (y1 - y0) as f32 / sc) * sc) as i32).max(4);
                let mut by = y0;
                while by < y1 {
                    let mut bx = x0;
                    while bx < x1 {
                        let (ex, ey) = ((bx + blk).min(x1), (by + blk).min(y1));
                        let (mut sum, mut n) = ([0u32; 3], 0u32);
                        for yy in by..ey { for xx in bx..ex { let i = ((yy * w + xx) * 4) as usize; for k in 0..3 { sum[k] += img.px[i + k] as u32; } n += 1; } }
                        if n > 0 { for yy in by..ey { for xx in bx..ex { let i = ((yy * w + xx) * 4) as usize; for k in 0..3 { img.px[i + k] = (sum[k] / n) as u8; } } } }
                        bx += blk;
                    }
                    by += blk;
                }
            }
            Kind::Text => {
                let p = m(s.pts[0]);
                draw_text(img, s, p.0, p.1, s.w * sc);
            }
            Kind::Num => {
                let c = m(s.pts[0]);
                let r = 12. * sc;
                for yy in ((c.1 - r - 1.) as i32).max(0)..((c.1 + r + 2.) as i32).min(h) {
                    for xx in ((c.0 - r - 1.) as i32).max(0)..((c.0 + r + 2.) as i32).min(w) {
                        let d = ((xx as f32 + 0.5 - c.0).hypot(yy as f32 + 0.5 - c.1) - r).clamp(-0.5, 0.5);
                        let cov = 0.5 - d;
                        if cov > 0. { blend(&mut img.px[((yy * w + xx) * 4) as usize..], s.color, cov); }
                    }
                }
                let cell = (2.5 * sc).max(2.);
                for (dx, dy) in digit_cells(s.n, cell) {
                    let (x0, y0) = (c.0 + dx, c.1 + dy);
                    for yy in (y0 as i32).max(0)..((y0 + cell).ceil() as i32).min(h) {
                        for xx in (x0 as i32).max(0)..((x0 + cell).ceil() as i32).min(w) {
                            blend(&mut img.px[((yy * w + xx) * 4) as usize..], digit_color(s.color), 1.);
                        }
                    }
                }
            }
            _ => {
                let segs: Vec<_> = segments(s).into_iter().map(|(a, b)| (m(a), m(b))).collect();
                let rad = if s.kind == Kind::Marker { s.w * 3. * sc / 2. } else { s.w * sc / 2. };
                let alpha = if s.kind == Kind::Marker { 0.4 } else { 1. };
                let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for (a, b) in &segs { for p in [a, b] { x0 = x0.min(p.0); y0 = y0.min(p.1); x1 = x1.max(p.0); y1 = y1.max(p.1); } }
                let (bx0, by0, bx1, by1) = (((x0 - rad - 1.) as i32).max(0), ((y0 - rad - 1.) as i32).max(0), ((x1 + rad + 2.) as i32).min(w), ((y1 + rad + 2.) as i32).min(h));
                for yy in by0..by1 {
                    for xx in bx0..bx1 {
                        let p = (xx as f32 + 0.5, yy as f32 + 0.5);
                        let mut dmin = f32::MAX;
                        for (a, b) in &segs {
                            let (vx, vy, wx, wy) = (b.0 - a.0, b.1 - a.1, p.0 - a.0, p.1 - a.1);
                            let l2 = vx * vx + vy * vy;
                            let t = if l2 == 0. { 0. } else { ((wx * vx + wy * vy) / l2).clamp(0., 1.) };
                            dmin = dmin.min((wx - t * vx).hypot(wy - t * vy));
                        }
                        let cov = (rad + 0.5 - dmin).clamp(0., 1.);
                        if cov > 0. { blend(&mut img.px[((yy * w + xx) * 4) as usize..], s.color, cov * alpha); }
                    }
                }
            }
        }
    }
}

fn rgba_of(c: u32, a: f32) -> Rgba {
    Rgba { r: ((c >> 16) & 255) as f32 / 255., g: ((c >> 8) & 255) as f32 / 255., b: (c & 255) as f32 / 255., a }
}

/// vẽ xem trước (GPUI) — đặt làm lớp phủ tuyệt đối toàn cửa sổ. Mỗi hình kèm các ô mờ của nó ([`mosaic`]).
pub fn preview(shapes: Vec<(Shape, Vec<Tile>)>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, cx| {
            for (s, tiles) in &shapes {
                match s.kind {
                    Kind::Text => {
                        let (padx, bh, rad, edge) = text_box(s.w);
                        let typing = s.n == 1; // đang gõ: có dấu nháy, chưa có chữ thì hiện lời nhắc
                        let shown: SharedString = if s.text.is_empty() { "Gõ chữ, Enter".into() } else { s.text.clone().into() };
                        let shape = |c: Rgba| {
                            let run = TextRun { len: shown.len(), font: font(FACE).bold(), color: c.into(), background_color: None, underline: None, strikethrough: None };
                            window.text_system().shape_line(shown.clone(), px(s.w), &[run], None)
                        };
                        let main = if s.st == 1 { ink(s.color) } else { s.color };
                        let line = shape(rgba_of(main, if s.text.is_empty() { 0.55 } else { 1. }));
                        let halo = (s.st == 0).then(|| shape(rgba_of(ink(s.color), 1.)));
                        let tw = f32::from(line.width);
                        let (x, y) = s.pts[0];
                        if s.st != 0 {
                            let bg = if s.st == 1 { rgba_of(s.color, 1.) } else { rgba_of(0x111111, 0.55) };
                            window.paint_quad(fill(Bounds::new(point(px(x), px(y)), size(px(tw + padx * 2.), px(bh))), bg).corner_radii(px(rad)));
                        }
                        if let Some(h) = halo {
                            for i in 0..16 {
                                let a = i as f32 / 16. * std::f32::consts::TAU;
                                let _ = h.paint(point(px(x + padx + edge * a.cos()), px(y + edge * a.sin())), px(bh), TextAlign::Left, None, window, cx);
                            }
                        }
                        let _ = line.paint(point(px(x + padx), px(y)), px(bh), TextAlign::Left, None, window, cx);
                        if typing {
                            let cx0 = x + padx + if s.text.is_empty() { 0. } else { tw + 1. };
                            window.paint_quad(fill(Bounds::new(point(px(cx0), px(y + bh * 0.2)), size(px(2.), px(bh * 0.6))), rgba_of(main, 1.)));
                        }
                    }
                    Kind::Num => {
                        let c = s.pts[0];
                        window.paint_quad(fill(Bounds::new(point(px(c.0 - 12.), px(c.1 - 12.)), size(px(24.), px(24.))), rgba_of(s.color, 1.)).corner_radii(px(12.)));
                        for (dx, dy) in digit_cells(s.n, 2.5) {
                            window.paint_quad(fill(Bounds::new(point(px(c.0 + dx), px(c.1 + dy)), size(px(2.5), px(2.5))), rgba_of(digit_color(s.color), 1.)));
                        }
                    }
                    Kind::Blur => {
                        for (x, y, w, h, c) in tiles {
                            let c = ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32;
                            window.paint_quad(fill(Bounds::new(point(px(*x), px(*y)), size(px(*w), px(*h))), rgba_of(c, 1.)));
                        }
                    }
                    _ => {
                        let wdt = if s.kind == Kind::Marker { s.w * 3. } else { s.w };
                        let mut pb = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions { line_width: wdt, line_cap: LineCap::Round, line_join: LineJoin::Round, miter_limit: 10. }));
                        for (a, b) in segments(s) {
                            pb.move_to(point(px(a.0), px(a.1)));
                            pb.line_to(point(px(b.0), px(b.1)));
                        }
                        if let Ok(p) = pb.build() {
                            window.paint_path(p, rgba_of(s.color, if s.kind == Kind::Marker { 0.4 } else { 1. }));
                        }
                    }
                }
            }
        },
    )
    .absolute()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sh(kind: Kind, pts: Vec<(f32, f32)>, color: u32, w: f32) -> Shape {
        Shape { pts, ..Shape::new(kind, (0., 0.), color, w, 0) }
    }
    fn blank(w: i32, h: i32) -> Shot {
        Shot { px: vec![0; (w * h * 4) as usize], w, h, x: 0, y: 0 }
    }
    #[core::prelude::v1::test]
    fn rect_draws_edges_not_center() {
        let mut s = blank(100, 100);
        apply(&mut s, &[sh(Kind::Rect, vec![(20., 20.), (80., 80.)], 0xFF0000, 4.)], 0., 0., 1.);
        assert_eq!(s.px[((20 * 100 + 50) * 4) as usize], 255);
        assert_eq!(s.px[((50 * 100 + 50) * 4) as usize], 0);
    }
    #[core::prelude::v1::test]
    fn mosaic_averages_and_stays_inside_the_selection() {
        let s = sh(Kind::Blur, vec![(50., 40.), (5., -20.)], 0, 3.);
        // sọc đen trắng rộng 2 px: mờ rồi thì không còn ô nào giữ nguyên sọc
        let t = mosaic(&s, (10., 0., 200., 200.), |x, _| if (x as i32 / 2) % 2 == 0 { [0; 3] } else { [255; 3] });
        assert_eq!(t.len(), 16);
        assert!(t.iter().all(|t| t.0 >= 10. && t.1 >= 0. && t.0 + t.2 <= 50. && t.1 + t.3 <= 40.));
        assert!(t.iter().all(|t| t.4[0] > 40 && t.4[0] < 215), "{:?}", t[0]);
        assert!(mosaic(&s, (100., 100., 200., 200.), |_, _| [0; 3]).is_empty());
    }
    #[core::prelude::v1::test]
    fn huge_blur_keeps_the_preview_light() {
        let s = sh(Kind::Blur, vec![(0., 0.), (3840., 2160.)], 0, 3.);
        assert!(mosaic(&s, (0., 0., 3840., 2160.), |_, _| [9; 3]).len() < 6500);
    }
    #[core::prelude::v1::test]
    fn numbers_have_digits() {
        assert_eq!(digit_cells(1, 2.5).len(), 8);
        assert!(digit_cells(12, 2.5).iter().all(|c| c.0.abs() <= 9. && c.1.abs() <= 7.));
    }
    #[core::prelude::v1::test]
    fn num_and_blur_run() {
        let mut s = blank(100, 100);
        apply(&mut s, &[Shape::new(Kind::Num, (50., 50.), 0x3E8BFF, 3., 12), sh(Kind::Blur, vec![(0., 0.), (30., 30.)], 0, 3.)], 0., 0., 1.);
        assert!(s.px[((50 * 100 + 41) * 4 + 2) as usize] > 0);
    }
    #[core::prelude::v1::test]
    fn curved_arrow_follows_the_hand() {
        let mut s = Shape::new(Kind::Arrow, (0., 0.), 0, 3., 0);
        s.st = 1;
        s.drag((50., 30.));
        s.drag((100., 0.));
        let l = arrow_line(&s);
        assert!((l[16].1 - 30.).abs() < 0.1 && l[32] == (100., 0.), "{:?}", l[16]);
        let mut s = Shape { st: 1, ..Shape::new(Kind::Arrow, (0., 0.), 0, 3., 0) };
        s.drag((100., 0.));
        assert!(arrow_line(&s)[16].1 < -15.); // kéo thẳng: tự cong lên
    }
    #[core::prelude::v1::test]
    fn arrow_styles_have_their_heads() {
        let seg = |st| segments(&Shape { st, ..sh(Kind::Arrow, vec![(0., 0.), (100., 80.)], 0, 3.) }).len();
        assert_eq!((seg(0), seg(2)), (3, 5));
        assert!(arrow_line(&Shape { st: 3, ..sh(Kind::Arrow, vec![(0., 0.), (100., 80.)], 0, 3.) }).iter().all(|p| p.1 == 0. || p.0 > 80.));
    }
    #[core::prelude::v1::test]
    fn text_is_drawn_inside_a_rounded_box() {
        let put = |st| {
            let mut i = blank(260, 60);
            let s = Shape { st, text: "Tháo ổ ở đây".into(), ..sh(Kind::Text, vec![(10., 5.)], 0xE5484D, 30.) };
            apply(&mut i, &[s], 0., 0., 1.);
            i
        };
        let at = |i: &Shot, x: i32, y: i32| i.px[((y * 260 + x) * 4) as usize];
        let b = put(1);
        assert_eq!((at(&b, 10, 5), at(&b, 30, 7)), (0, 0xE5)); // góc bo tròn, mép trên là nền đặc
        let white = |i: &Shot| i.px.chunks_exact(4).filter(|p| p[0] > 240 && p[1] > 240 && p[2] > 240).count();
        assert!(white(&b) > 300, "{}", white(&b)); // có chữ trắng trong khung
        assert!(white(&put(0)) > 300 && at(&put(0), 12, 7) == 0); // viền chữ trắng, không có nền
    }
}
