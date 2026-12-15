//! Biểu đồ nhịp kiểu Prism (lcd.ts smoothChart / stackChart): nét mảnh, 4 vạch ngang, nhãn trục có đơn vị,
//! vùng tô chuyển sắc, chấm cuối viền màu nền, `live` (thang Y bám dữ liệu, trượt dần) và rê chuột (vạch dọc + chấm +
//! nhãn nổi). Toạ độ rê chuột = toạ độ cửa sổ (canvas._hv cộng gốc canvas).

use super::{fill_circles, with_alpha};
use std::collections::HashMap;
use crate::theme::{theme, FONT_MONO};
use crate::widgets::kern;
use gpui_kit::{
    black, font, linear_color_stop, linear_gradient, point, px, size, App, Bounds, ContentMask, FontWeight, LineCap, LineJoin,
    Global, PathBuilder, PathStyle, Pixels, Point, Rgba, SharedString, StrokeOptions, TextAlign, TextRun, Window,
};

#[derive(Clone, Copy, Debug)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug)]
pub struct Series {
    pub data: Vec<f32>,
    pub min: f32,
    pub max: f32,
    pub color: Rgba,
    pub unit: &'static str,
    pub label: &'static str,
    /// tô vùng dưới đường (mặc định có)
    pub fill: bool,
    /// ngưỡng cảnh báo 0…1: đoạn trên ngưỡng tô màu warn
    pub warn_at: Option<f32>,
}

impl Series {
    pub fn new(data: Vec<f32>, max: f32, color: Rgba, unit: &'static str) -> Self {
        Self { data, min: 0., max, color, unit, label: "", fill: true, warn_at: None }
    }
    pub fn min(mut self, v: f32) -> Self {
        self.min = v;
        self
    }
    pub fn warn_at(mut self, v: f32) -> Self {
        self.warn_at = Some(v);
        self
    }
    pub fn no_fill(mut self) -> Self {
        self.fill = false;
        self
    }
    pub fn label(mut self, l: &'static str) -> Self {
        self.label = l;
        self
    }
}

/// Biểu đồ gắn vào màn chấm (lcd.ts Chart): vẽ từ cột `from`.
#[derive(Clone, Debug)]
pub struct Chart {
    pub from: i32,
    pub top: Option<f32>,
    pub bottom: Option<f32>,
    pub series: Vec<Series>,
    pub axes: bool,
    pub smooth: bool,
    /// độ trượt giữa 2 nhịp dữ liệu 0…1 ((now − lastTickAt) / stepMs)
    pub shift: f32,
    /// số điểm hiện + thang Y bám dữ liệu (lcd.ts `live`, = wavePts())
    pub live: Option<usize>,
    /// khoá nhớ thang `live` (canvas.id)
    pub tag: SharedString,
    /// vị trí chuột (toạ độ cửa sổ)
    pub hover: Option<(f32, f32)>,
    /// khoảng 2 điểm dữ liệu (clock.stepMs)
    pub step_ms: f32,
}

impl Chart {
    pub fn new(from: i32, series: Vec<Series>) -> Self {
        Self { from, top: None, bottom: None, series, axes: true, smooth: true, shift: 0., live: None, tag: "".into(), hover: None, step_ms: 500. }
    }
    pub fn opts(&self, scroll: bool) -> Opts<'_> {
        Opts {
            series: &self.series,
            axes: self.axes,
            smooth: self.smooth,
            shift: if scroll { self.shift } else { 0. },
            bg: None,
            live: self.live,
            tag: &self.tag,
            hover: self.hover,
            step_ms: self.step_ms,
        }
    }
}

pub struct Opts<'a> {
    pub series: &'a [Series],
    pub axes: bool,
    pub smooth: bool,
    pub shift: f32,
    pub bg: Option<Rgba>,
    pub live: Option<usize>,
    pub tag: &'a str,
    pub hover: Option<(f32, f32)>,
    pub step_ms: f32,
}

/// Thang `live` đang hiện của từng nhóm (lcd.ts liveRange) — trượt dần tới thang mới mỗi lần vẽ.
#[derive(Default)]
pub struct LiveRanges(HashMap<String, (f32, f32)>);
impl Global for LiveRanges {}

/// fitLive: lấy n + 1 điểm cuối; các đường cùng tag + đơn vị + thang dùng chung khoảng [đáy, đỉnh] + lề 18 %
/// (tối thiểu 8 % thang đầy đủ), kẹp trong thang gốc, trượt k = 0,18 từ khoảng cũ.
pub fn fit_live(ranges: &mut HashMap<String, (f32, f32)>, series: &[Series], n: usize, tag: &str) -> Vec<Series> {
    let mut vis: Vec<Series> = series
        .iter()
        .map(|s| {
            let k = s.data.len().saturating_sub(n + 1);
            Series { data: s.data[k..].to_vec(), ..s.clone() }
        })
        .collect();
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, s) in vis.iter().enumerate() {
        let g = format!("{tag}|{}|{}|{}", s.unit, s.min, s.max);
        match groups.iter_mut().find(|e| e.0 == g) {
            Some(e) => e.1.push(i),
            None => groups.push((g, vec![i])),
        }
    }
    for (g, list) in groups {
        let (mn0, mx0) = (vis[list[0]].min, vis[list[0]].max);
        let all = list.iter().flat_map(|&i| vis[i].data.iter().copied());
        let (mut lo, mut hi) = all.fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
        let span = (hi - lo).max((mx0 - mn0) * 0.08);
        let mid = (lo + hi) / 2.;
        lo = mid - span / 2. - span * 0.18;
        hi = mid + span / 2. + span * 0.18;
        if lo < mn0 {
            hi += mn0 - lo;
            lo = mn0;
        }
        if hi > mx0 {
            lo = mn0.max(lo - (hi - mx0));
            hi = mx0;
        }
        const K: f32 = 0.18;
        let r = match ranges.get(&g) {
            Some(&(a, b)) => (a + (lo - a) * K, b + (hi - b) * K),
            None => (lo, hi),
        };
        ranges.insert(g, r);
        for &i in &list {
            let s = &mut vis[i];
            s.min = r.0;
            s.max = r.1;
            s.warn_at = s.warn_at.filter(|&w| w != 0.).map(|w| ((w * (mx0 - mn0) + mn0 - r.0) / (r.1 - r.0)).clamp(0., 1.0001));
        }
    }
    vis
}

/// Làm mượt 5 điểm (1-2-3-2-1)/9.
pub fn smooth_pts(d: &[f32]) -> Vec<f32> {
    let n = d.len() as i64;
    let at = |i: i64| d[i.clamp(0, n - 1) as usize];
    (0..n).map(|i| (at(i - 2) + 2. * at(i - 1) + 3. * at(i) + 2. * at(i + 1) + at(i + 2)) / 9.).collect()
}

fn pt(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

/// Đường gấp khúc thẳng.
fn line_path(pb: &mut PathBuilder, p: &[(f32, f32)]) {
    for (i, &(x, y)) in p.iter().enumerate() {
        if i == 0 {
            pb.move_to(pt(x, y));
        } else {
            pb.line_to(pt(x, y));
        }
    }
}

/// Fritsch–Carlson: mượt mà không vọt quá đỉnh thật.
fn mono_path(pb: &mut PathBuilder, p: &[(f32, f32)]) {
    let n = p.len();
    if n < 2 {
        return;
    }
    let mut dx = vec![0f32; n - 1];
    let mut m = vec![0f32; n - 1];
    for i in 0..n - 1 {
        dx[i] = p[i + 1].0 - p[i].0;
        m[i] = (p[i + 1].1 - p[i].1) / dx[i];
    }
    let mut t = vec![0f32; n];
    t[0] = m[0];
    t[n - 1] = m[n - 2];
    for i in 1..n - 1 {
        t[i] = if m[i - 1] * m[i] <= 0. {
            0.
        } else {
            3. * (dx[i - 1] + dx[i]) / ((2. * dx[i] + dx[i - 1]) / m[i - 1] + (dx[i] + 2. * dx[i - 1]) / m[i])
        };
    }
    pb.move_to(pt(p[0].0, p[0].1));
    for i in 0..n - 1 {
        let h = dx[i] / 3.;
        pb.cubic_bezier_to(
            pt(p[i + 1].0, p[i + 1].1),
            pt(p[i].0 + h, p[i].1 + t[i] * h),
            pt(p[i + 1].0 - h, p[i + 1].1 - t[i + 1] * h),
        );
    }
}

fn path_of(smooth: bool, pb: &mut PathBuilder, p: &[(f32, f32)]) {
    if smooth {
        mono_path(pb, p)
    } else {
        line_path(pb, p)
    }
}

fn stroke(width: f32, round: bool) -> PathBuilder {
    PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: if round { LineJoin::Round } else { LineJoin::Miter },
        miter_limit: 10.,
    }))
}

/// Vùng tô dưới đường cong, chuyển sắc dọc từ `a0` ở y = top xuống 0 ở y = top + h (như createLinearGradient(0, Y, 0, Y + H)).
/// GPUI trải gradient theo khung bao của path → thêm 1 đoạn suy biến ở y = top để khung bao bắt đầu đúng chỗ.
fn fill_under(window: &mut Window, smooth: bool, p: &[(f32, f32)], top: f32, h: f32, bottom: f32, color: Rgba, a0: f32) {
    let mut pb = PathBuilder::fill();
    path_of(smooth, &mut pb, p);
    let (fx, lx) = (p[0].0, p[p.len() - 1].0);
    pb.line_to(pt(lx, bottom));
    pb.line_to(pt(fx, bottom));
    pb.close();
    pb.move_to(pt(fx, top));
    pb.line_to(pt(fx + 0.01, top));
    pb.close();
    if let Ok(path) = pb.build() {
        let end = (h / (bottom - top)).clamp(0., 1.);
        window.paint_path(path, linear_gradient(180., linear_color_stop(with_alpha(color, a0), 0.), linear_color_stop(with_alpha(color, 0.), end)));
    }
}

/// Chữ 1 dòng, `y` = giữa (textBaseline 'middle' của canvas: đường chân = y + 0,3 em với JetBrains Mono —
/// typo ascender/descender 800/−200 chuẩn hoá về 1 em). `right` = căn phải tại x.
pub fn paint_text(window: &mut Window, cx: &mut App, s: &str, x: f32, y: f32, fs: f32, semibold: bool, color: Rgba, right: bool) -> f32 {
    let mut f = font(FONT_MONO);
    f.weight = if semibold { FontWeight::SEMIBOLD } else { FontWeight::NORMAL };
    f.features = kern();
    let run = TextRun { len: s.len(), font: f, color: color.into(), background_color: None, underline: None, strikethrough: None };
    let line = window.text_system().shape_line(SharedString::from(s.to_string()), px(fs), &[run], None);
    let w = f32::from(line.width);
    let base = y + 0.3 * fs;
    let lh = line.ascent + line.descent;
    let ox = if right { x - w } else { x };
    let _ = line.paint(pt(ox, base - f32::from(line.ascent)), lh, TextAlign::Left, None, window, cx);
    w
}

fn text_w(window: &Window, s: &str, fs: f32) -> f32 {
    text_w_w(window, s, fs, false)
}

fn text_w_w(window: &Window, s: &str, fs: f32, semibold: bool) -> f32 {
    let mut f = font(FONT_MONO);
    f.weight = if semibold { FontWeight::SEMIBOLD } else { FontWeight::NORMAL };
    f.features = kern();
    let run = TextRun { len: s.len(), font: f, color: black(), background_color: None, underline: None, strikethrough: None };
    f32::from(window.text_system().shape_line(SharedString::from(s.to_string()), px(fs), &[run], None).width)
}

/// Nhãn trục Y có đơn vị: 200 MB · 100 % · 1 Gb · 80°.
pub fn fmt_axis(v: f32, unit: &str) -> String {
    let n = |x: f32| {
        if x.abs() >= 10. || x == 0. {
            format!("{}", js_round(x))
        } else {
            format!("{x:.1}").replace('.', ",").replace(",0", "")
        }
    };
    match unit {
        "%" => format!("{} %", n(v)),
        "°C" => format!("{}°", n(v)),
        "MB/s" if v >= 1024. => format!("{} GB", n(v / 1024.)),
        "MB/s" => format!("{} MB", n(v)),
        "Mb/s" if v >= 1000. => format!("{} Gb", n(v / 1000.)),
        "Mb/s" => format!("{} Mb", n(v)),
        _ => n(v),
    }
}

/// Math.round của JS (nửa → lên).
fn js_round(x: f32) -> i64 {
    (x + 0.5).floor() as i64
}

fn clip<R2>(window: &mut Window, x: f32, y: f32, w: f32, h: f32, f: impl FnOnce(&mut Window) -> R2) -> R2 {
    let b = Bounds { origin: pt(x, y), size: size(px(w), px(h)) };
    window.with_content_mask(Some(ContentMask { bounds: b }), f)
}

/// Vạch ngang 1 px tại y (canvas: round(y) + 0,5, nét 1).
fn hline(window: &mut Window, x: f32, y: f32, w: f32, color: Rgba) {
    let yy = y.round();
    let mut pb = PathBuilder::fill();
    pb.move_to(pt(x, yy));
    pb.line_to(pt(x + w, yy));
    pb.line_to(pt(x + w, yy + 1.));
    pb.line_to(pt(x, yy + 1.));
    pb.close();
    if let Ok(p) = pb.build() {
        window.paint_path(p, color);
    }
}

/// Chấm cuối: tròn đặc r = rad + viền màu nền 2 px (= tròn nền r+1, tròn màu r−1).
fn end_dot(window: &mut Window, x: f32, y: f32, rad: f32, color: Rgba, bg: Rgba) {
    fill_circles(window, &[(x, y)], rad + 1., bg);
    fill_circles(window, &[(x, y)], rad - 1., color);
}

/// Vạch dọc 1 px tại x (canvas: round(x) + 0,5).
fn vline(window: &mut Window, x: f32, y: f32, h: f32, color: Rgba) {
    let xx = x.round();
    let mut pb = PathBuilder::fill();
    pb.move_to(pt(xx, y));
    pb.line_to(pt(xx + 1., y));
    pb.line_to(pt(xx + 1., y + h));
    pb.line_to(pt(xx, y + h));
    pb.close();
    if let Ok(p) = pb.build() {
        window.paint_path(p, color);
    }
}

/// Hình chữ nhật bo góc (ctx.roundRect) bằng đường cong bậc 3.
fn round_rect(pb: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    const K: f32 = 0.552_284_8;
    let r = r.min(w / 2.).min(h / 2.);
    let k = r * K;
    pb.move_to(pt(x + r, y));
    pb.line_to(pt(x + w - r, y));
    pb.cubic_bezier_to(pt(x + w, y + r), pt(x + w - r + k, y), pt(x + w, y + r - k));
    pb.line_to(pt(x + w, y + h - r));
    pb.cubic_bezier_to(pt(x + w - r, y + h), pt(x + w, y + h - r + k), pt(x + w - r + k, y + h));
    pb.line_to(pt(x + r, y + h));
    pb.cubic_bezier_to(pt(x, y + h - r), pt(x + r - k, y + h), pt(x, y + h - r + k));
    pb.line_to(pt(x, y + r));
    pb.cubic_bezier_to(pt(x + r, y), pt(x, y + r - k), pt(x + r - k, y));
    pb.close();
}

/// "x giây trước" / "bây giờ".
fn ago(steps: usize, step_ms: f32) -> String {
    let a = js_round(steps as f32 * step_ms / 1000.);
    if a != 0 { format!("{a} giây trước") } else { "bây giờ".into() }
}

/// Nhãn nổi phẳng cạnh vạch rê chuột: bên phải vạch 10 px, tràn mép phải thì lật sang trái; dọc theo chuột, kẹp trong khung.
/// Chủ đề C (tipBars): dòng cao hơn, vạch màu đứng thay chấm, bo 12.
fn tooltip(window: &mut Window, cx: &mut App, x: f32, hy: f32, rows: &[(Option<Rgba>, String)], fs: f32, r: R) {
    let t = theme(cx).t;
    let big = t.tip_bars;
    let lh = if big { 18. } else { 15. };
    let bw = rows.iter().map(|(_, s)| text_w_w(window, s, fs, true)).fold(0., f32::max) + if big { 30. } else { 24. };
    let bh = rows.len() as f32 * lh + if big { 14. } else { 10. };
    let mut bx = x + 10.;
    let by = (r.y + 2.).max((hy - bh / 2.).min(r.y + r.h - bh - 2.));
    if bx + bw > r.x + r.w - 2. {
        bx = x - 10. - bw;
    }
    let rad = if big { 12. } else { 8. };
    let mut pb = PathBuilder::fill();
    round_rect(&mut pb, bx, by, bw, bh, rad);
    if let Ok(p) = pb.build() {
        window.paint_path(p, t.tip_bg);
    }
    if t.tip_line.a > 0. {
        let mut pb = stroke(1., true);
        round_rect(&mut pb, bx, by, bw, bh, rad);
        if let Ok(p) = pb.build() {
            window.paint_path(p, t.tip_line);
        }
    }
    for (k, (col, txt)) in rows.iter().enumerate() {
        let ty = by + if big { 16. } else { 12. } + k as f32 * lh;
        match col {
            Some(c) if big => {
                let mut pb = PathBuilder::fill();
                round_rect(&mut pb, bx + 10., ty - 6., 3., 12., 1.5);
                if let Ok(p) = pb.build() {
                    window.paint_path(p, *c);
                }
            }
            Some(c) => fill_circles(window, &[(bx + 11., ty)], 3., *c),
            None => fill_circles(window, &[(bx + 11., ty)], 2., t.axis),
        }
        let fg = if col.is_some() { t.tip_text } else { t.tip_dim };
        paint_text(window, cx, txt, bx + if big { 22. } else { 19. }, ty, fs, true, fg, false);
    }
}

pub fn smooth_chart(window: &mut Window, cx: &mut App, r: R, o: &Opts) {
    let th = theme(cx);
    let (t, c) = (th.t, th.c);
    let fitted;
    let series: &[Series] = match o.live {
        Some(n) => {
            fitted = fit_live(&mut cx.default_global::<LiveRanges>().0, o.series, n, o.tag);
            &fitted
        }
        None => o.series,
    };
    let Some(s0) = series.first() else { return };
    let axes = o.axes && r.h >= 64.;
    let fs = if r.h >= 120. { 10. } else { 9.5 };
    let ticks = [0.25f32, 0.5, 0.75, 1.];
    let (mn0, span0) = (s0.min, s0.max - s0.min);
    let lab = |k: f32| {
        let v = mn0 + k * span0;
        let v = if (s0.unit == "%" || s0.unit == "°C") && span0 >= 4. { js_round(v) as f32 } else { v };
        fmt_axis(v, s0.unit)
    };
    let pad_l = if axes { ticks.iter().map(|&k| text_w(window, &lab(k), fs)).fold(0., f32::max).ceil() + 8. } else { 0. };
    let (x, y, w, h) = (r.x + pad_l, r.y + 4., r.w - pad_l - 6., r.h - 8.);
    if w <= 4. || h <= 4. {
        return;
    }
    let len = series.iter().map(|s| s.data.len()).max().unwrap_or(0);
    let sh = o.shift.clamp(0., 1.);
    let x_at = |i: f32| x + if len <= 1 { w } else { (i - sh) / (len as f32 - 1.) * w };
    for &k in &ticks {
        let yy = y + h - k * h;
        hline(window, x, yy, w, t.grid);
        if axes {
            paint_text(window, cx, &lab(k), x - 8., yy.round() + 0.5, fs, false, t.axis, true);
        }
    }
    let pts: Vec<Vec<(f32, f32)>> = series
        .iter()
        .map(|s| {
            let d = if o.smooth && o.live.is_none() { smooth_pts(&s.data) } else { s.data.clone() };
            let off = len - d.len();
            d.iter().enumerate().map(|(i, &v)| (x_at((i + off) as f32), y + h - ((v - s.min) / (s.max - s.min)).clamp(0., 1.) * h)).collect()
        })
        .collect();
    let bg = o.bg.unwrap_or(t.lcd_bg);
    clip(window, x, r.y, w, r.h, |window| {
        for (si, s) in series.iter().enumerate() {
            let p = &pts[si];
            if p.len() < 2 {
                continue;
            }
            if s.fill && t.fill {
                fill_under(window, o.smooth, p, y, h, y + h + 4., s.color, if si > 0 { 0.14 } else { 0.38 });
            }
            let lw = if !o.smooth { 1.25 } else if si > 0 { 1.5 } else { 1.75 };
            let mut pb = stroke(lw, o.smooth);
            path_of(o.smooth, &mut pb, p);
            let Ok(path) = pb.build() else { continue };
            match s.warn_at.filter(|&v| v > 0. && v < 1.) {
                // gradient cứng (warn ở trên ngưỡng) = vẽ 2 lần, mỗi lần cắt 1 nửa
                Some(wa) => {
                    let cut = y + (1. - wa) * h;
                    let path2 = path.clone();
                    clip(window, x, r.y, w, cut - r.y, |win| win.paint_path(path, c.warn));
                    clip(window, x, cut, w, r.y + r.h - cut, |win| win.paint_path(path2, s.color));
                }
                None => window.paint_path(path, s.color),
            }
        }
    });
    if r.h >= 40. && o.smooth {
        if let Some(&(lx, ly)) = pts[0].last() {
            end_dot(window, lx.min(x + w), ly, 4., s0.color, bg);
        }
    }
    if let Some((hx, hy)) = o.hover.filter(|&(hx, hy)| hx >= x && hx <= x + w && hy >= r.y && hy <= r.y + r.h && r.h >= 40.) {
        let i = js_round((hx - x) / w * (len as f32 - 1.) + sh).clamp(0, len as i64 - 1) as usize;
        let xi = x_at(i as f32);
        vline(window, xi, y, h, t.cursor);
        let mut rows: Vec<(Option<Rgba>, String)> = Vec::new();
        for (si, s) in series.iter().enumerate() {
            let off = len - s.data.len();
            let Some(j) = i.checked_sub(off) else { continue };
            let (px_, py_) = pts[si][j];
            end_dot(window, px_, py_, 3.5, s.color, bg);
            let v = s.data[j];
            let num = if v < 10. && s.unit != "%" && s.unit != "°C" { format!("{v:.1}").replace('.', ",") } else { js_round(v).to_string() };
            let mut txt = format!("{num} {}", s.unit).trim().to_string();
            if !s.label.is_empty() {
                txt = format!("{txt}  {}", s.label);
            }
            rows.push((Some(s.color), txt));
        }
        rows.push((None, ago(len - 1 - i, o.step_ms)));
        tooltip(window, cx, xi, hy, &rows, fs + 1., r);
    }
}

/// Lớp biểu đồ chồng (phân bổ RAM).
#[derive(Clone, Debug)]
pub struct Layer {
    pub data: Vec<f32>,
    pub color: Rgba,
    pub label: &'static str,
}

/// stackChart: các lớp cộng dồn từ dưới lên; `b` = khung canvas.
#[allow(clippy::too_many_arguments)]
pub fn stack_chart(
    window: &mut Window,
    cx: &mut App,
    b: Bounds<Pixels>,
    layers: &[Layer],
    max: f32,
    unit: &str,
    bg: Option<Rgba>,
    shift: f32,
    hover: Option<(f32, f32)>,
) {
    let t = theme(cx).t;
    let (bx, by) = (f32::from(b.origin.x), f32::from(b.origin.y));
    let (wc, hc) = (f32::from(b.size.width), f32::from(b.size.height));
    let fs = 10.;
    let ticks = [0.25f32, 0.5, 0.75, 1.];
    let lab = |k: f32| format!("{} {unit}", js_round(k * max));
    let pad_l = ticks.iter().map(|&k| text_w(window, &lab(k), fs)).fold(0., f32::max).ceil() + 8.;
    let (x, y, w, h) = (bx + 4. + pad_l, by + 6., wc - 4. - pad_l - 6., hc - 12.);
    if w <= 4. || h <= 4. || layers.is_empty() {
        return;
    }
    for &k in &ticks {
        let yy = y + h - k * h;
        hline(window, x, yy, w, t.grid);
        paint_text(window, cx, &lab(k), x - 8., yy.round() + 0.5, fs, false, t.axis, true);
    }
    let len = layers.iter().map(|l| l.data.len()).max().unwrap_or(0);
    let sh = shift.clamp(0., 1.);
    let x_at = |i: f32| x + if len <= 1 { w } else { (i - sh) / (len as f32 - 1.) * w };
    let y_at = |v: f32| y + h - (v / max).clamp(0., 1.) * h;
    let sm: Vec<Vec<f32>> = layers.iter().map(|l| smooth_pts(&l.data)).collect();
    let mut cum: Vec<Vec<f32>> = Vec::new();
    for (k, a) in sm.iter().enumerate() {
        let row: Vec<f32> = a.iter().enumerate().map(|(i, v)| v + if k > 0 { cum[k - 1][i] } else { 0. }).collect();
        cum.push(row);
    }
    let bg = bg.unwrap_or(t.lcd_bg);
    clip(window, x, by, w, hc, |window| {
        for k in (0..layers.len()).rev() {
            let top: Vec<(f32, f32)> = cum[k].iter().enumerate().map(|(i, &v)| (x_at(i as f32), y_at(v))).collect();
            let col = layers[k].color;
            // nền che lớp trên + chuyển sắc 0,42 → 0,10
            let mut pb = PathBuilder::fill();
            mono_path(&mut pb, &top);
            pb.line_to(pt(top[top.len() - 1].0, y + h + 4.));
            pb.line_to(pt(top[0].0, y + h + 4.));
            pb.close();
            let mut pb2 = PathBuilder::fill();
            mono_path(&mut pb2, &top);
            pb2.line_to(pt(top[top.len() - 1].0, y + h + 4.));
            pb2.line_to(pt(top[0].0, y + h + 4.));
            pb2.close();
            pb2.move_to(pt(top[0].0, y));
            pb2.line_to(pt(top[0].0 + 0.01, y));
            pb2.close();
            if let (Ok(p1), Ok(p2)) = (pb.build(), pb2.build()) {
                window.paint_path(p1, bg);
                // gradient 0 → 1 trên đoạn y … y+h; khung bao path tới y+h+4 → điểm cuối ở h/(h+4), sau đó giữ 0,10
                let end = h / (h + 4.);
                window.paint_path(p2, linear_gradient(180., linear_color_stop(with_alpha(col, 0.42), 0.), linear_color_stop(with_alpha(col, 0.1), end)));
            }
            let mut ps = stroke(1.75, true);
            mono_path(&mut ps, &top);
            if let Ok(p) = ps.build() {
                window.paint_path(p, col);
            }
        }
    });
    for (k, l) in layers.iter().enumerate() {
        let i = len - 1;
        end_dot(window, x_at(i as f32).min(x + w), y_at(cum[k][i]), 3.5, l.color, bg);
    }
    if let Some((hx, hy)) = hover.filter(|&(hx, _)| hx >= x && hx <= x + w) {
        let i = js_round((hx - x) / w * (len as f32 - 1.) + sh).clamp(0, len as i64 - 1) as usize;
        let xi = x_at(i as f32);
        vline(window, xi, y, h, t.cursor);
        let mut rows: Vec<(Option<Rgba>, String)> = Vec::new();
        for k in (0..layers.len()).rev() {
            let l = &layers[k];
            end_dot(window, xi, y_at(cum[k][i]), 3.5, l.color, bg);
            rows.push((Some(l.color), format!("{} {unit}  {}", format!("{:.1}", l.data[i]).replace('.', ","), l.label)));
        }
        rows.push((None, ago(len - 1 - i, 500.)));
        tooltip(window, cx, xi, hy, &rows, fs + 1., R { x: bx, y: by, w: wc, h: hc });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nhan_truc() {
        assert_eq!(fmt_axis(100., "%"), "100 %");
        assert_eq!(fmt_axis(2.5, "MB/s"), "2,5 MB");
        assert_eq!(fmt_axis(2048., "MB/s"), "2 GB");
        assert_eq!(fmt_axis(4.0, ""), "4");
        assert_eq!(fmt_axis(80., "°C"), "80°");
    }

    #[test]
    fn thang_live() {
        let mut m = HashMap::new();
        let s = vec![Series::new((0..30).map(|i| 40. + (i % 5) as f32).collect(), 100., Rgba::default(), "%").warn_at(0.5)];
        let v = fit_live(&mut m, &s, 22, "");
        assert_eq!(v[0].data.len(), 23);
        // dữ liệu 40…44 → span = max(4, 8) = 8, giữa 42 → [42 − 4 − 1,44; 42 + 4 + 1,44]
        assert!((v[0].min - 36.56).abs() < 1e-3 && (v[0].max - 47.44).abs() < 1e-3);
        assert!((v[0].warn_at.unwrap() - 1.0001).abs() < 1e-6);
        assert_eq!(ago(4, 500.), "2 giây trước");
        assert_eq!(ago(0, 500.), "bây giờ");
    }

    #[test]
    fn lam_muot() {
        let s = smooth_pts(&[0., 9., 0.]);
        assert!((s[1] - (0. + 0. + 27. + 0. + 0.) / 9.).abs() < 1e-6);
    }
}
