//! Vị trí cửa sổ Spotlight: nhớ vị trí logic (`spot-window.json`), khôi phục nếu còn nằm
//! trong vùng làm việc của màn hình, kẹp vào vùng nhìn thấy; mặc định giữa-trên màn hình con trỏ.
//! Cùng với kích thước chuẩn / gọn (680×520 hoặc 680×360).

use std::path::{Path, PathBuf};

use super::prefs;

pub const WIN_W: f32 = 680.;
pub const WIN_H: f32 = 520.;
pub const WIN_H_COMPACT: f32 = 360.;
pub const EDGE_MARGIN: f32 = 8.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pos {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkArea {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// Monitor phụ trách khôi phục: vùng làm việc theo px vật lý + tỉ lệ (DPI/96).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonitorGeom {
    pub work_phys: WorkArea,
    pub scale: f32,
}

/// Kết quả khôi phục: vị trí logic + chỉ số monitor đã chọn (dùng chung cho display_id và kẹp).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RestoredPos {
    pub pos: Pos,
    pub monitor_index: usize,
}

/// Vị trí đã lưu kèm thông tin monitor (scale + work vật lý) — tương thích file v1 chỉ có x/y.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowPlacement {
    pub pos: Pos,
    pub scale: Option<f32>,
    pub work_phys: Option<WorkArea>,
}

impl WorkArea {
    pub fn scaled(self, factor: f32) -> Self {
        Self { left: self.left / factor, top: self.top / factor, right: self.right / factor, bottom: self.bottom / factor }
    }

    pub fn width(&self) -> f32 {
        (self.right - self.left).max(0.)
    }

    pub fn height(&self) -> f32 {
        (self.bottom - self.top).max(0.)
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }
}

pub fn window_size(compact: bool) -> (f32, f32) {
    (WIN_W, if compact { WIN_H_COMPACT } else { WIN_H })
}

/// Kẹp góc trên-trái để toàn cửa sổ nằm trong vùng làm việc (cách mép 8 px).
/// Vùng nhỏ hơn cửa sổ thì ghim về mép trên-trái + 8 px.
pub fn clamp_to_work(pos: Pos, w: f32, h: f32, work: WorkArea) -> Pos {
    let xmin = work.left + EDGE_MARGIN;
    let ymin = work.top + EDGE_MARGIN;
    let xmax = (work.right - w - EDGE_MARGIN).max(xmin);
    let ymax = (work.bottom - h - EDGE_MARGIN).max(ymin);
    Pos { x: pos.x.clamp(xmin, xmax), y: pos.y.clamp(ymin, ymax) }
}

/// Hình học logic: chọn màn hình có phần giao lớn nhất (đủ ngưỡng nhìn thấy).
fn best_overlap_index(p: Pos, w: f32, h: f32, works: &[WorkArea], need_w: f32, need_h: f32) -> Option<usize> {
    let mut best: Option<(f32, usize)> = None;
    for (i, wa) in works.iter().enumerate() {
        let ox = (p.x + w).min(wa.right) - p.x.max(wa.left);
        let oy = (p.y + h).min(wa.bottom) - p.y.max(wa.top);
        if ox >= need_w && oy >= need_h {
            let overlap = ox.max(0.) * oy.max(0.);
            if best.is_none_or(|(bo, _)| overlap > bo) {
                best = Some((overlap, i));
            }
        }
    }
    best.map(|(_, i)| i)
}

fn clamp_phys(p: Pos, w: f32, h: f32, work: WorkArea, margin: f32) -> Pos {
    let xmin = work.left + margin;
    let ymin = work.top + margin;
    let xmax = (work.right - w - margin).max(xmin);
    let ymax = (work.bottom - h - margin).max(ymin);
    Pos { x: p.x.clamp(xmin, xmax), y: p.y.clamp(ymin, ymax) }
}

/// Khôi phục vị trí cũ dạng logic (tương thích): chọn màn hình giao nhiều nhất rồi kẹp;
/// trả kèm chỉ số màn hình đã chọn để `display_id` và kẹp dùng cùng một monitor.
pub fn restore_position(saved: Option<Pos>, w: f32, h: f32, works: &[WorkArea]) -> Option<RestoredPos> {
    let p = saved?;
    if !p.x.is_finite() || !p.y.is_finite() {
        return None;
    }
    let need_w = w.min(80.);
    let need_h = h.min(40.);
    let idx = best_overlap_index(p, w, h, works, need_w, need_h)?;
    Some(RestoredPos { pos: clamp_to_work(p, w, h, works[idx]), monitor_index: idx })
}

/// Khôi phục theo bản ghi kèm monitor (px vật lý + scale):
/// - v2 (có scale): đổi logical đã lưu sang vật lý bằng scale lúc lưu, chọn monitor theo vùng
///   vật lý (ưu tiên đúng work cũ), kẹp bằng kích thước vật lý theo scale monitor đích, rồi
///   đổi về logical của monitor đích.
/// - v1/không scale: fallback cách cũ (so vùng logic từng monitor) nhưng trả lại chỉ số monitor.
pub fn restore_placement(saved: Option<&WindowPlacement>, w: f32, h: f32, monitors: &[MonitorGeom]) -> Option<RestoredPos> {
    let s = saved?;
    if !s.pos.x.is_finite() || !s.pos.y.is_finite() || monitors.is_empty() {
        return None;
    }
    let Some(saved_scale) = s.scale.filter(|x| x.is_finite() && *x > 0.1 && *x < 10.) else {
        let works: Vec<WorkArea> = monitors.iter().map(|m| m.work_phys.scaled(m.scale)).collect();
        return restore_position(Some(s.pos), w, h, &works);
    };
    let p_phys = Pos { x: s.pos.x * saved_scale, y: s.pos.y * saved_scale };
    let w_phys = w * saved_scale;
    let h_phys = h * saved_scale;
    // kiểm tra giao theo ngưỡng vật lý của từng monitor; tìm ứng viên giao nhiều nhất/ưu tiên work cũ
    let mut best: Option<(f32, bool, usize)> = None;
    for (i, m) in monitors.iter().enumerate() {
        if !(m.scale.is_finite() && m.scale > 0.1) {
            continue;
        }
        let wa = m.work_phys;
        let ox = (p_phys.x + w_phys).min(wa.right) - p_phys.x.max(wa.left);
        let oy = (p_phys.y + h_phys).min(wa.bottom) - p_phys.y.max(wa.top);
        let need_w = 80. * m.scale.min(saved_scale);
        let need_h = 40. * m.scale.min(saved_scale);
        if ox >= need_w && oy >= need_h {
            let overlap = ox.max(0.) * oy.max(0.);
            let preferred = s.work_phys.is_some_and(|pw| (pw.left - wa.left).abs() < 2. && (pw.top - wa.top).abs() < 2. && (pw.right - wa.right).abs() < 2. && (pw.bottom - wa.bottom).abs() < 2.);
            let better = match best {
                None => true,
                Some((bo, bp, _)) => (preferred && !bp) || (preferred == bp && overlap > bo),
            };
            if better {
                best = Some((overlap, preferred, i));
            }
        }
    }
    let (_, _, idx) = best?;
    let m = monitors.get(idx)?;
    if !(m.scale.is_finite() && m.scale > 0.1) {
        return None;
    }
    let margin = EDGE_MARGIN * m.scale;
    let clamped = clamp_phys(p_phys, w * m.scale, h * m.scale, m.work_phys, margin);
    Some(RestoredPos { pos: Pos { x: clamped.x / m.scale, y: clamped.y / m.scale }, monitor_index: idx })
}

/// Vị trí mặc định: giữa ngang, cách mép trên ~16 % chiều cao vùng làm việc (như bản cũ).
pub fn center_top(work: WorkArea, w: f32, h: f32) -> Pos {
    let x = ((work.left + work.right) / 2. - w / 2.).clamp(work.left + EDGE_MARGIN, (work.right - w - EDGE_MARGIN).max(work.left + EDGE_MARGIN));
    let y = (work.top + work.height() * 0.16).clamp(work.top + 24., (work.bottom - h - EDGE_MARGIN).max(work.top + 24.));
    Pos { x, y }
}

pub fn pos_file() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("S.ynk").join("spot-window.json")
}

/// Parse chịu lỗi `{"version":1|2,"x":...,"y":...,"monitor":{"scale":...,"work":[l,t,r,b]}}`.
pub fn parse_pos(raw: &str) -> Option<Pos> {
    parse_placement(raw).map(|p| p.pos)
}

pub fn parse_placement(raw: &str) -> Option<WindowPlacement> {
    let v = serde_json::from_str::<serde_json::Value>(raw.trim_start_matches('\u{feff}')).ok()?;
    let x = v.get("x")?.as_f64()? as f32;
    let y = v.get("y")?.as_f64()? as f32;
    if !(x.is_finite() && y.is_finite()) {
        return None;
    }
    let mut out = WindowPlacement { pos: Pos { x, y }, scale: None, work_phys: None };
    if let Some(mon) = v.get("monitor") {
        out.scale = mon.get("scale").and_then(|s| s.as_f64()).map(|s| s as f32).filter(|s| s.is_finite() && *s > 0.1 && *s < 10.);
        let work = mon.get("work").and_then(|w| w.as_array()).filter(|a| a.len() == 4).and_then(|a| {
            let l = a[0].as_f64()? as f32;
            let t = a[1].as_f64()? as f32;
            let r = a[2].as_f64()? as f32;
            let b = a[3].as_f64()? as f32;
            [l, t, r, b].iter().all(|v| v.is_finite()).then_some(WorkArea { left: l, top: t, right: r, bottom: b })
        });
        out.work_phys = work;
    }
    Some(out)
}

pub fn load_pos_from(path: &Path) -> Option<Pos> {
    parse_pos(&std::fs::read_to_string(path).ok()?)
}

pub fn load_placement_from(path: &Path) -> Option<WindowPlacement> {
    parse_placement(&std::fs::read_to_string(path).ok()?)
}

pub fn load_placement() -> Option<WindowPlacement> {
    load_placement_from(&pos_file())
}

pub fn save_placement_to(path: &Path, p: WindowPlacement) {
    if !p.pos.x.is_finite() || !p.pos.y.is_finite() {
        return;
    }
    let mut v = serde_json::json!({
        "version": 2,
        "x": (p.pos.x * 2.).round() / 2.,
        "y": (p.pos.y * 2.).round() / 2.,
    });
    if let Some(scale) = p.scale.filter(|s| s.is_finite() && *s > 0.1 && *s < 10.) {
        let mut mon = serde_json::json!({"scale": scale});
        if let Some(w) = p.work_phys {
            if [w.left, w.top, w.right, w.bottom].iter().all(|v| v.is_finite()) {
                mon["work"] = serde_json::json!([w.left, w.top, w.right, w.bottom]);
            }
        }
        v["monitor"] = mon;
    }
    if let Err(e) = prefs::write_atomic(path, &v.to_string()) {
        crate::settings::perf("spot.log", &format!("luu spot-window.json loi: {e}"));
    }
}

pub fn save_placement(p: WindowPlacement) {
    save_placement_to(&pos_file(), p);
}

pub fn save_pos_to(path: &Path, pos: Pos) {
    if !pos.x.is_finite() || !pos.y.is_finite() {
        return;
    }
    // làm tròn tới 0.5 px để file gọn, tránh đổi liên tục vì nhiễu DPI
    let data = serde_json::json!({"version": 1, "x": (pos.x * 2.).round() / 2., "y": (pos.y * 2.).round() / 2.}).to_string();
    if let Err(e) = prefs::write_atomic(path, &data) {
        crate::settings::perf("spot.log", &format!("luu spot-window.json loi: {e}"));
    }
}

pub fn load_pos() -> Option<Pos> {
    load_pos_from(&pos_file())
}

pub fn save_pos(pos: Pos) {
    save_pos_to(&pos_file(), pos);
}

#[cfg(test)]
mod tests {
    use super::*;

    const M1: WorkArea = WorkArea { left: 0., top: 0., right: 1920., bottom: 1040. };
    const M2: WorkArea = WorkArea { left: 1920., top: 0., right: 3840., bottom: 1080. };

    #[test]
    fn clamp_keeps_window_visible_on_work_area() {
        let p = clamp_to_work(Pos { x: -500., y: -200. }, 680., 520., M1);
        assert_eq!(p, Pos { x: 8., y: 8. });
        let p = clamp_to_work(Pos { x: 5000., y: 5000. }, 680., 520., M1);
        assert_eq!(p, Pos { x: 1920. - 680. - 8., y: 1040. - 520. - 8. });
        let p = clamp_to_work(Pos { x: 300., y: 120. }, 680., 520., M1);
        assert_eq!(p, Pos { x: 300., y: 120. });
        // vùng nhỏ hơn cửa sổ → ghim mép trên-trái
        let tiny = WorkArea { left: 10., top: 10., right: 300., bottom: 200. };
        assert_eq!(clamp_to_work(Pos { x: 500., y: 500. }, 680., 520., tiny), Pos { x: 18., y: 18. });
    }

    #[test]
    fn restore_validates_against_multiple_monitors_and_rejects_offscreen() {
        let works = [M1, M2];
        // nằm trên màn 2
        let got = restore_position(Some(Pos { x: 2100., y: 100. }), 680., 520., &works).unwrap();
        assert_eq!(got.pos, Pos { x: 2100., y: 100. });
        assert_eq!(got.monitor_index, 1);
        // tràn ra ngoài mép phải màn 2 → kẹp vào màn 2
        let got = restore_position(Some(Pos { x: 3700., y: 900. }), 680., 520., &works).unwrap();
        assert_eq!(got.pos, Pos { x: 3840. - 680. - 8., y: 1080. - 520. - 8. });
        assert_eq!(got.monitor_index, 1);
        // ngoài mọi màn hình → None (căn giữa như mặc định)
        assert!(restore_position(Some(Pos { x: -900., y: 50. }), 680., 520., &works).is_none());
        assert!(restore_position(Some(Pos { x: 5000., y: 3000. }), 680., 520., &works).is_none());
        // chỉ còn dải nhỏ < 80 px nhìn thấy → coi như mất vị trí
        assert!(restore_position(Some(Pos { x: -660., y: 100. }), 680., 520., &works).is_none());
        // còn ≥ 100 px nhìn thấy → kẹp lại vào màn hình
        let got = restore_position(Some(Pos { x: -560., y: 100. }), 680., 520., &works).unwrap();
        assert_eq!(got.pos.x, 8.);
        assert_eq!(got.monitor_index, 0);
        assert!(restore_position(None, 680., 520., &works).is_none());
        assert!(restore_position(Some(Pos { x: f32::NAN, y: 0. }), 680., 520., &works).is_none());
    }
    #[test]
    fn mixed_dpi_restore_uses_saved_monitor_scale_and_returns_index() {
        // màn 1: 1920×1040 vật lý @100%; màn 2 bên phải: 1920×1080 vật lý @150%
        let mons = [
            MonitorGeom { work_phys: M1, scale: 1.0 },
            MonitorGeom { work_phys: M2, scale: 1.5 },
        ];
        // cửa sổ trên màn 2 tại physical (2100,100) → logical (1400, 66.67) theo scale 1.5
        let saved = WindowPlacement { pos: Pos { x: 1400., y: 200. / 3. }, scale: Some(1.5), work_phys: Some(M2) };
        let got = restore_placement(Some(&saved), 680., 520., &mons).unwrap();
        assert_eq!(got.monitor_index, 1, "phải chọn lại màn 2 dù logical x nằm trong dải logic màn 1");
        assert!((got.pos.x - 1400.).abs() < 0.01 && (got.pos.y - 200. / 3.).abs() < 0.01);
        // sát mép phải màn 2: physical 3700,900 → logical 2466.67,600; kẹp theo kích thước vật lý 680*1.5
        let saved = WindowPlacement { pos: Pos { x: 3700. / 1.5, y: 600. }, scale: Some(1.5), work_phys: Some(M2) };
        let got = restore_placement(Some(&saved), 680., 520., &mons).unwrap();
        assert_eq!(got.monitor_index, 1);
        let want_x = (3840. - 680. * 1.5 - 8. * 1.5) / 1.5;
        let want_y = (1080. - 520. * 1.5 - 8. * 1.5) / 1.5;
        assert!((got.pos.x - want_x).abs() < 0.01, "{} vs {}", got.pos.x, want_x);
        assert!((got.pos.y - want_y).abs() < 0.01);
        // ngoài mọi màn → None
        let off = WindowPlacement { pos: Pos { x: 9000., y: 9000. }, scale: Some(1.0), work_phys: Some(M1) };
        assert!(restore_placement(Some(&off), 680., 520., &mons).is_none());
        // file v1 không có monitor: fallback cách cũ (x 2100 nằm trên màn 2) và vẫn trả index
        let legacy = parse_placement(r#"{"version":1,"x":2100,"y":100}"#).unwrap();
        assert_eq!(legacy.scale, None);
        let got = restore_placement(Some(&legacy), 680., 520., &mons).unwrap();
        assert_eq!(got.monitor_index, 1);
        // scale hỏng bị bỏ (coi như v1)
        let bad = parse_placement(r#"{"x":10,"y":20,"monitor":{"scale":-2,"work":[1,2,3]}}"#).unwrap();
        assert_eq!((bad.pos, bad.scale, bad.work_phys), (Pos { x: 10., y: 20. }, None, None));
    }

    #[test]
    fn default_position_matches_previous_behavior() {
        let p = center_top(M1, 680., 520.);
        assert_eq!(p.x, (1920. - 680.) / 2.);
        assert_eq!(p.y, 1040. * 0.16);
        // màn nhỏ: kẹp trong vùng làm việc
        let small = WorkArea { left: 100., top: 50., right: 800., bottom: 500. };
        let p = center_top(small, 680., 520.);
        assert!(p.x >= small.left + 8. && p.x + 680. <= small.right + 0.1);
        assert!(p.y >= small.top + 8.);
        assert_eq!(window_size(false), (680., 520.));
        assert_eq!(window_size(true), (680., 360.));
    }

    #[test]
    fn pos_file_lenient_and_roundtrip() {
        let d = std::env::temp_dir().join(format!("synk-win-test-{}-{}", std::process::id(), prefs::now_secs()));
        let _ = std::fs::create_dir_all(&d);
        let p = d.join("spot-window.json");
        save_pos_to(&p, Pos { x: 123.26, y: -45.74 });
        assert_eq!(load_pos_from(&p), Some(Pos { x: 123.5, y: -45.5 }));
        assert!(!d.join("spot-window.json.tmp").exists());
        // v2 kèm monitor roundtrip + tương thích load_pos_from
        let pl = WindowPlacement { pos: Pos { x: 1400.25, y: 300.5 }, scale: Some(1.5), work_phys: Some(M2) };
        save_placement_to(&p, pl);
        assert_eq!(load_placement_from(&p), Some(WindowPlacement { pos: Pos { x: 1400.5, y: 300.5 }, scale: Some(1.5), work_phys: Some(M2) }));
        assert_eq!(load_pos_from(&p), Some(Pos { x: 1400.5, y: 300.5 }));
        assert!(parse_pos("hỏng").is_none());
        assert!(parse_pos(r#"{"x":"a","y":1}"#).is_none());
        assert!(parse_pos(r#"{"x":1}"#).is_none());
        assert_eq!(parse_pos(r#"{"x":10,"y":20}"#), Some(Pos { x: 10., y: 20. }));
        assert!(load_pos_from(&d.join("khong-co.json")).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
