//! Màn chấm sáng + biểu đồ (chép app/src/lib/lcd.ts). Vẽ bằng path GPUI (không dùng quad vì quad bị
//! làm tròn về điểm ảnh — chấm bán kính 2,17 px sẽ thành 2 px, lệch với canvas Chrome).

pub mod chart;
pub mod font;

use gpui_kit::{point, px, App, Bounds, Hsla, PathBuilder, Pixels, Point, Rgba, Window};
use std::collections::HashMap;

/// Chấm đang sáng: (cột, hàng) → màu. Ghi đè giữ màu sau cùng như Map của lcd.ts.
#[derive(Default, Clone)]
pub struct Lit(HashMap<(i32, i32), Rgba>);

impl Lit {
    pub fn set(&mut self, c: i32, r: i32, color: Rgba) {
        self.0.insert((c, r), color);
    }
    pub fn get(&self, c: i32, r: i32) -> Option<Rgba> {
        self.0.get(&(c, r)).copied()
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = (&(i32, i32), &Rgba)> {
        self.0.iter()
    }
}

/// Màu có độ trong (hexA của lcd.ts).
pub fn with_alpha(c: Rgba, a: f32) -> Rgba {
    Rgba { a, ..c }
}

fn key(c: Rgba) -> u32 {
    let b = |v: f32| (v.clamp(0., 1.) * 255.).round() as u32;
    b(c.r) << 24 | b(c.g) << 16 | b(c.b) << 8 | b(c.a)
}

/// Thêm hình tròn vào path (4 đường cong bậc 3 — sai lệch < 0,03 % bán kính).
pub fn add_circle(pb: &mut PathBuilder, c: Point<Pixels>, r: f32) {
    const K: f32 = 0.552_284_8;
    let (x, y) = (f32::from(c.x), f32::from(c.y));
    let p = |a: f32, b: f32| point(px(a), px(b));
    pb.move_to(p(x + r, y));
    pb.cubic_bezier_to(p(x, y + r), p(x + r, y + r * K), p(x + r * K, y + r));
    pb.cubic_bezier_to(p(x - r, y), p(x - r * K, y + r), p(x - r, y + r * K));
    pb.cubic_bezier_to(p(x, y - r), p(x - r, y - r * K), p(x - r * K, y - r));
    pb.cubic_bezier_to(p(x + r, y), p(x + r * K, y - r), p(x + r, y - r * K));
    pb.close();
}

/// Tô nhiều hình tròn cùng màu bằng 1 path.
pub fn fill_circles(window: &mut Window, centers: &[(f32, f32)], r: f32, color: impl Into<Hsla>) {
    if centers.is_empty() {
        return;
    }
    let mut pb = PathBuilder::fill();
    for &(x, y) in centers {
        add_circle(&mut pb, point(px(x), px(y)), r);
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color.into());
    }
}

/// Lưới màn chấm trong khung `b` (lcdHelper): cột/hàng = floor((W − 8) / pitch), căn giữa.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub b: Bounds<Pixels>,
    pub pitch: f32,
    pub cols: i32,
    pub rows: i32,
    /// chiều cao CSS (lẻ) mà canvas Chrome dùng để tính hàng + căn giữa; GPUI làm tròn khung về điểm ảnh
    h_css: f32,
}

impl Grid {
    pub fn new(b: Bounds<Pixels>, pitch: f32) -> Self {
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let cols = ((w - 8.) / pitch).floor().max(0.) as i32;
        let rows = ((h - 8.) / pitch).floor().max(0.) as i32;
        Self { b, pitch, cols, rows, h_css: h }
    }
    /// Đặt chiều cao CSS lẻ (Chrome giữ phần lẻ 1/64 px của bố cục; canvas vẽ từ mép đã làm tròn nhưng
    /// căn lưới theo chiều cao lẻ) — vd. khay: 65,625 thay vì 65.
    pub fn css_h(mut self, h: f32) -> Self {
        self.h_css = h;
        self.rows = ((h - 8.) / self.pitch).floor().max(0.) as i32;
        self
    }
    fn w(&self) -> f32 {
        f32::from(self.b.size.width)
    }
    fn h(&self) -> f32 {
        self.h_css
    }
    /// Tâm cột c (toạ độ cửa sổ).
    pub fn col_x(&self, c: i32) -> f32 {
        f32::from(self.b.origin.x) + (self.w() - self.cols as f32 * self.pitch) / 2. + self.pitch / 2. + c as f32 * self.pitch
    }
    pub fn row_y(&self, r: i32) -> f32 {
        f32::from(self.b.origin.y) + (self.h() - self.rows as f32 * self.pitch) / 2. + self.pitch / 2. + r as f32 * self.pitch
    }
    pub fn rad(&self) -> f32 {
        self.pitch * 0.31
    }
}

/// Vẽ màn chấm (lcdHelper.draw): chấm tắt ở cột < `cut`, rồi biểu đồ (nếu có) từ cột `cut`, rồi chấm sáng
/// (bán kính × 1,12 — che kín chấm tắt), gom theo màu.
pub fn paint_dots(window: &mut Window, cx: &mut App, g: &Grid, lit: &Lit, chart: Option<&chart::Chart>, off: Rgba) {
    let cut = chart.map(|c| c.from).unwrap_or(i32::MAX);
    let mut offs = Vec::with_capacity((g.cols.min(cut).max(0) * g.rows.max(0)) as usize);
    for r in 0..g.rows {
        for c in 0..g.cols.min(cut) {
            offs.push((g.col_x(c), g.row_y(r)));
        }
    }
    fill_circles(window, &offs, g.rad(), off);
    if let Some(ch) = chart {
        let x0 = g.col_x(0) + cut as f32 * g.pitch - g.pitch / 2.;
        let top = ch.top.unwrap_or(4.);
        let r = chart::R {
            x: x0,
            y: f32::from(g.b.origin.y) + top,
            w: f32::from(g.b.origin.x) + g.w() - x0 - 6.,
            h: g.h() - top - ch.bottom.unwrap_or(4.),
        };
        chart::smooth_chart(window, cx, r, &ch.opts(true));
    }
    let mut by_col: Vec<(u32, Rgba, Vec<(f32, f32)>)> = Vec::new();
    for (&(c, r), &col) in lit.iter() {
        if c < 0 || r < 0 || c >= g.cols || r >= g.rows {
            continue;
        }
        let k = key(col);
        let i = match by_col.iter().position(|e| e.0 == k) {
            Some(i) => i,
            None => {
                by_col.push((k, col, Vec::new()));
                by_col.len() - 1
            }
        };
        by_col[i].2.push((g.col_x(c), g.row_y(r)));
    }
    for (_, col, pts) in &by_col {
        fill_circles(window, pts, g.rad() * 1.12, *col);
    }
}
