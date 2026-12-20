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

impl WorkArea {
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

/// Kiểm tra vị trí đã lưu: nếu phần giao với một màn hình đủ thấy (≥ 80×40 hoặc toàn bộ cửa sổ
/// nếu cửa sổ nhỏ hơn) → trả vị trí đã kẹp vào màn hình đó; ngược lại `None` (căn giữa như mặc định).
pub fn restore_position(saved: Option<Pos>, w: f32, h: f32, works: &[WorkArea]) -> Option<Pos> {
    let p = saved?;
    if !p.x.is_finite() || !p.y.is_finite() {
        return None;
    }
    let need_w = w.min(80.);
    let need_h = h.min(40.);
    let mut best: Option<(f32, WorkArea)> = None;
    for wa in works {
        let ox = (p.x + w).min(wa.right) - p.x.max(wa.left);
        let oy = (p.y + h).min(wa.bottom) - p.y.max(wa.top);
        if ox >= need_w && oy >= need_h {
            let overlap = ox.max(0.) * oy.max(0.);
            if best.as_ref().is_none_or(|(b, _)| overlap > *b) {
                best = Some((overlap, *wa));
            }
        }
    }
    best.map(|(_, wa)| clamp_to_work(p, w, h, wa))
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

/// Parse chịu lỗi `{"version":1,"x":...,"y":...}`.
pub fn parse_pos(raw: &str) -> Option<Pos> {
    let v = serde_json::from_str::<serde_json::Value>(raw.trim_start_matches('\u{feff}')).ok()?;
    let x = v.get("x")?.as_f64()? as f32;
    let y = v.get("y")?.as_f64()? as f32;
    (x.is_finite() && y.is_finite()).then_some(Pos { x, y })
}

pub fn load_pos_from(path: &Path) -> Option<Pos> {
    parse_pos(&std::fs::read_to_string(path).ok()?)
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
        assert_eq!(got, Pos { x: 2100., y: 100. });
        // tràn ra ngoài mép phải màn 2 → kẹp vào màn 2
        let got = restore_position(Some(Pos { x: 3700., y: 900. }), 680., 520., &works).unwrap();
        assert_eq!(got, Pos { x: 3840. - 680. - 8., y: 1080. - 520. - 8. });
        // ngoài mọi màn hình → None (căn giữa như mặc định)
        assert!(restore_position(Some(Pos { x: -900., y: 50. }), 680., 520., &works).is_none());
        assert!(restore_position(Some(Pos { x: 5000., y: 3000. }), 680., 520., &works).is_none());
        // chỉ còn dải nhỏ < 80 px nhìn thấy → coi như mất vị trí
        assert!(restore_position(Some(Pos { x: -660., y: 100. }), 680., 520., &works).is_none());
        // còn ≥ 100 px nhìn thấy → kẹp lại vào màn hình
        let got = restore_position(Some(Pos { x: -560., y: 100. }), 680., 520., &works).unwrap();
        assert_eq!(got.x, 8.);
        assert!(restore_position(None, 680., 520., &works).is_none());
        assert!(restore_position(Some(Pos { x: f32::NAN, y: 0. }), 680., 520., &works).is_none());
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
        assert!(parse_pos("hỏng").is_none());
        assert!(parse_pos(r#"{"x":"a","y":1}"#).is_none());
        assert!(parse_pos(r#"{"x":1}"#).is_none());
        assert_eq!(parse_pos(r#"{"x":10,"y":20}"#), Some(Pos { x: 10., y: 20. }));
        assert!(load_pos_from(&d.join("khong-co.json")).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
