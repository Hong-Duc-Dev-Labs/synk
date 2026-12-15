//! Vẽ chú thích lên ảnh chụp (port gọn từ Capture.svelte): mũi tên · chữ nhật · elip · bút · dạ quang · số · làm mờ (mosaic).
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
    Num,
    Blur,
}

pub const KINDS: [(Kind, &str); 7] = [(Kind::Arrow, "Mũi tên"), (Kind::Rect, "Chữ nhật"), (Kind::Ellipse, "Elip"), (Kind::Pen, "Bút"), (Kind::Marker, "Dạ quang"), (Kind::Num, "Số"), (Kind::Blur, "Làm mờ")];
pub const COLORS: [u32; 6] = [0xE5484D, 0xF5A524, 0xFFE14D, 0x46C37B, 0x3E8BFF, 0xFFFFFF];
pub const WIDTHS: [f32; 3] = [3., 5., 8.];

#[derive(Clone)]
pub struct Shape {
    pub kind: Kind,
    pub pts: Vec<(f32, f32)>,
    pub color: u32,
    pub w: f32,
    pub n: u32,
}

impl Shape {
    pub fn new(kind: Kind, p: (f32, f32), color: u32, w: f32, n: u32) -> Shape {
        Shape { kind, pts: vec![p, p], color, w, n }
    }
    pub fn drag(&mut self, p: (f32, f32)) {
        match self.kind {
            Kind::Pen | Kind::Marker => self.pts.push(p),
            _ => self.pts[1] = p,
        }
    }
}

/// các đoạn thẳng tạo nên nét của hình (px logic)
pub fn segments(s: &Shape) -> Vec<((f32, f32), (f32, f32))> {
    let (a, b) = (s.pts[0], *s.pts.last().unwrap());
    match s.kind {
        Kind::Arrow => {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = dx.hypot(dy).max(0.001);
            let hl = (s.w * 5.).max(14.).min(len);
            let ang = dy.atan2(dx);
            let mut v = vec![(a, b)];
            for d in [0.45f32, -0.45] {
                let t = ang + std::f32::consts::PI + d;
                v.push((b, (b.0 + hl * t.cos(), b.1 + hl * t.sin())));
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
        Kind::Num => vec![],
    }
}

const DIGITS: [[u8; 5]; 10] = [[7, 5, 5, 5, 7], [2, 6, 2, 2, 7], [7, 1, 7, 4, 7], [7, 1, 7, 1, 7], [5, 5, 7, 1, 1], [7, 4, 7, 1, 7], [7, 4, 7, 5, 7], [7, 1, 1, 1, 1], [7, 5, 7, 5, 7], [7, 5, 7, 1, 7]];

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
                let blk = ((10. * sc) as i32).max(4);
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
                let txt = s.n.to_string();
                let cell = (2.5 * sc).max(2.);
                let tw = txt.len() as f32 * 4. * cell - cell;
                for (ci, ch) in txt.chars().enumerate() {
                    let d = ch.to_digit(10).unwrap_or(0) as usize;
                    for (ry, bits) in DIGITS[d].iter().enumerate() {
                        for rx in 0..3 {
                            if bits >> (2 - rx) & 1 == 1 {
                                let x0 = c.0 - tw / 2. + (ci as f32 * 4. + rx as f32) * cell;
                                let y0 = c.1 - 2.5 * cell + ry as f32 * cell;
                                for yy in (y0 as i32).max(0)..((y0 + cell).ceil() as i32).min(h) {
                                    for xx in (x0 as i32).max(0)..((x0 + cell).ceil() as i32).min(w) {
                                        let i = ((yy * w + xx) * 4) as usize;
                                        let dark = if s.color == 0xFFFFFF || s.color == 0xFFE14D { 0x111111 } else { 0xFFFFFF };
                                        blend(&mut img.px[i..], dark, 1.);
                                    }
                                }
                            }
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

/// vẽ xem trước (GPUI) — đặt làm lớp phủ tuyệt đối toàn cửa sổ
pub fn preview(shapes: Vec<Shape>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            for s in &shapes {
                match s.kind {
                    Kind::Num => {
                        let c = s.pts[0];
                        window.paint_quad(fill(Bounds::new(point(px(c.0 - 12.), px(c.1 - 12.)), size(px(24.), px(24.))), rgba_of(s.color, 1.)).corner_radii(px(12.)));
                    }
                    Kind::Blur => {
                        let (a, b) = (s.pts[0], *s.pts.last().unwrap());
                        window.paint_quad(fill(Bounds::new(point(px(a.0.min(b.0)), px(a.1.min(b.1))), size(px((a.0 - b.0).abs()), px((a.1 - b.1).abs()))), Rgba { r: 0.5, g: 0.5, b: 0.5, a: 0.55 }));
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
    fn blank(w: i32, h: i32) -> Shot {
        Shot { px: vec![0; (w * h * 4) as usize], w, h, x: 0, y: 0 }
    }
    #[core::prelude::v1::test]
    fn rect_draws_edges_not_center() {
        let mut s = blank(100, 100);
        apply(&mut s, &[Shape { kind: Kind::Rect, pts: vec![(20., 20.), (80., 80.)], color: 0xFF0000, w: 4., n: 0 }], 0., 0., 1.);
        assert_eq!(s.px[((20 * 100 + 50) * 4) as usize], 255);
        assert_eq!(s.px[((50 * 100 + 50) * 4) as usize], 0);
    }
    #[core::prelude::v1::test]
    fn num_and_blur_run() {
        let mut s = blank(100, 100);
        apply(&mut s, &[Shape::new(Kind::Num, (50., 50.), 0x3E8BFF, 3., 12), Shape { kind: Kind::Blur, pts: vec![(0., 0.), (30., 30.)], color: 0, w: 3., n: 0 }], 0., 0., 1.);
        assert!(s.px[((50 * 100 + 41) * 4 + 2) as usize] > 0);
    }
}
