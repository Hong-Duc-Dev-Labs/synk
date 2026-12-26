//! Cài đặt giao diện của bản GPUI: `%LOCALAPPDATA%\S.ynk\ui.json` (kế hoạch mục 2.7 — thay localStorage của bản Svelte).
//! Chỉ các khoá khay dùng ở GĐ 3: chủ đề, màn chấm khay, cỡ khay, nấc sóng. Đọc bỏ BOM; khoá lạ giữ nguyên khi ghi.

use serde_json::{json, Map, Value};
use std::path::PathBuf;
use synk_ui::screens::home::{Layout, Row, Tile};

pub const TRAY_W: f32 = 296.;
pub const TRAY_H: f32 = 330.;
/// tauri.conf.json cửa sổ "tray": minWidth 240, minHeight 250, maxWidth 560
pub const TRAY_MIN: (f32, f32) = (240., 250.);
pub const TRAY_MAX_W: f32 = 560.;
/// Kho phát hành mặc định của S.ynk (GitHub Releases).
pub const DEFAULT_UPDATE_REPO: &str = "Hong-Duc-Dev-Labs/synk";

pub struct Cfg {
    raw: Map<String, Value>,
}

fn path() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join("S.ynk").join("ui.json")
}

impl Cfg {
    pub fn load() -> Self {
        let raw = std::fs::read_to_string(path())
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        Self { raw }
    }
    fn save(&self) {
        let p = path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, serde_json::to_string_pretty(&Value::Object(self.raw.clone())).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
    pub fn theme(&self) -> char {
        self.raw.get("theme").and_then(|v| v.as_str()).and_then(|s| s.chars().next()).unwrap_or(synk_ui::theme::DEFAULT_ID)
    }
    /// màn chấm khay; mặc định CPU (người dùng chọn 08/12, state.svelte.ts trayView)
    pub fn tray_view(&self) -> String {
        self.raw.get("tray_view").and_then(|v| v.as_str()).unwrap_or("cpu").to_string()
    }
    pub fn set_tray_view(&mut self, v: &str) {
        self.raw.insert("tray_view".into(), json!(v));
        self.save();
    }
    pub fn wave(&self) -> usize {
        // 09/12: mặc định thấp nhất (Chậm · 30 s, nhiều sóng nhất); khoá "wave2" để bỏ mức cũ đã lưu
        self.raw.get("wave2").and_then(|v| v.as_u64()).map(|v| v.min(4) as usize).unwrap_or(0)
    }
    pub fn set_wave(&mut self, lv: usize) {
        self.raw.insert("wave2".into(), json!(lv.min(4)));
        self.save();
    }
    /// cỡ khay (px logic), đã kẹp trong giới hạn
    pub fn tray_size(&self) -> (f32, f32) {
        let g = |k: &str, d: f32| self.raw.get(k).and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(d);
        clamp_size(g("tray_w", TRAY_W), g("tray_h", TRAY_H))
    }
    pub fn set_tray_size(&mut self, w: f32, h: f32) {
        let (w, h) = clamp_size(w, h);
        self.raw.insert("tray_w".into(), json!(w.round()));
        self.raw.insert("tray_h".into(), json!(h.round()));
        self.save();
    }
}

impl Cfg {
    pub fn set_theme(&mut self, id: char) {
        self.raw.insert("theme".into(), json!(id.to_string()));
        self.save();
    }
    pub fn accent(&self) -> synk_ui::theme::Accent {
        synk_ui::theme::Accent::parse(self.raw.get("accent").and_then(|v| v.as_str()))
    }
    pub fn set_accent(&mut self, a: synk_ui::theme::Accent) {
        match a.key() {
            Some(k) => self.raw.insert("accent".into(), json!(k)),
            None => self.raw.remove("accent"),
        };
        self.save();
    }
    /// Kiểu nút trượt tháo ổ (Cài đặt › Giao diện)
    pub fn slider(&self) -> synk_ui::widgets::truot::Kind {
        synk_ui::widgets::truot::Kind::parse(self.raw.get("slider").and_then(|v| v.as_str()).unwrap_or(""))
    }
    pub fn set_slider(&mut self, k: synk_ui::widgets::truot::Kind) {
        self.raw.insert("slider".into(), json!(k.key()));
        self.save();
    }
    /// Bố cục bento đã lưu: (id mẫu hoặc "custom", bố cục). Chưa lưu / hỏng → Mặc định.
    pub fn bento(&self) -> (String, Layout) {
        let id = self.raw.get("bento_preset").and_then(|v| v.as_str()).unwrap_or("def").to_string();
        let l = self.raw.get("bento").and_then(layout_from).unwrap_or_else(|| Layout::preset(&id));
        (id, l)
    }
    pub fn set_bento(&mut self, id: &str, l: &Layout) {
        self.raw.insert("bento_preset".into(), json!(id));
        self.raw.insert("bento".into(), layout_to(l));
        self.save();
    }
    /// 1.0.18: thẻ dưới trang chủ đang xem Âm thanh (thay Thiết bị)
    pub fn hview_au(&self) -> bool {
        self.raw.get("home_view").and_then(|v| v.as_str()) == Some("au")
    }
    pub fn set_hview_au(&mut self, on: bool) {
        self.raw.insert("home_view".into(), json!(if on { "au" } else { "dev" }));
        self.save();
    }
    /// 1.0.15: thứ tự ô tiện ích trang chủ (thiếu khoá → thêm cuối theo mặc định)
    pub fn home_tools(&self) -> Vec<String> {
        let mut v: Vec<String> = self.raw.get("home_tools").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).filter(|k| synk_ui::screens::home::TOOL_KEYS.contains(k)).map(String::from).collect()).unwrap_or_default();
        for k in synk_ui::screens::home::TOOL_KEYS {
            if !v.iter().any(|x| x == k) {
                v.push(k.to_string());
            }
        }
        v
    }
    pub fn set_home_tools(&mut self, v: &[String]) {
        self.raw.insert("home_tools".into(), json!(v));
        self.save();
    }
    /// Kho GitHub "chủ/tên" để kiểm tra bản mới. Có thể ghi đè bằng `update_repo` trong ui.json.
    pub fn update_repo(&self) -> String {
        self.raw
            .get("update_repo")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| s.contains('/'))
            .unwrap_or(DEFAULT_UPDATE_REPO)
            .to_string()
    }
    /// Tự kiểm tra bản mới mỗi lần mở cửa sổ chính (mặc định bật).
    pub fn update_auto(&self) -> bool {
        self.raw.get("update_auto").and_then(|v| v.as_bool()).unwrap_or(true)
    }
    pub fn set_update_auto(&mut self, on: bool) {
        self.raw.insert("update_auto".into(), json!(on));
        self.save();
    }
    /// Icon khay hiện % gì: "off" (logo) · "cpu" · "ram"
    pub fn tray_monitor(&self) -> String {
        match self.raw.get("tray_monitor").and_then(|v| v.as_str()) {
            Some("cpu") => "cpu".into(),
            Some("ram") => "ram".into(),
            _ => "off".into(),
        }
    }
    pub fn set_tray_monitor(&mut self, mode: &str) {
        let m = match mode {
            "cpu" => "cpu",
            "ram" => "ram",
            _ => "off",
        };
        self.raw.insert("tray_monitor".into(), json!(m));
        self.save();
    }
    /// Tooltip icon khay hiện CPU / RAM / mạng (mặc định bật)
    pub fn tray_tip(&self) -> bool {
        self.raw.get("tray_tip").and_then(|v| v.as_bool()).unwrap_or(true)
    }
    pub fn set_tray_tip(&mut self, on: bool) {
        self.raw.insert("tray_tip".into(), json!(on));
        self.save();
    }
    /// Ô monitor nhỏ nổi luôn trên cùng
    pub fn mini_mon(&self) -> bool {
        self.raw.get("mini_mon").and_then(|v| v.as_bool()).unwrap_or(false)
    }
    pub fn set_mini_mon(&mut self, on: bool) {
        self.raw.insert("mini_mon".into(), json!(on));
        self.save();
    }
    /// Vị trí ô monitor nổi (px logic)
    pub fn mini_pos(&self) -> Option<(f32, f32)> {
        let a = self.raw.get("mini_pos")?.as_array()?;
        Some((a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32))
    }
    pub fn set_mini_pos(&mut self, x: f32, y: f32) {
        if self.mini_pos().is_some_and(|(a, b)| (a - x).abs() < 0.5 && (b - y).abs() < 0.5) {
            return;
        }
        self.raw.insert("mini_pos".into(), json!([x.round(), y.round()]));
        self.save();
    }
}

/// Cùng dạng bento-state.svelte.ts lưu localStorage: {cols:[a,b], rows:[[{t:[…],h,w?}…],[…]]}
fn layout_to(l: &Layout) -> Value {
    let rows: Vec<Value> = l
        .rows
        .iter()
        .map(|col| {
            Value::Array(
                col.iter()
                    .map(|r| {
                        let mut o = json!({ "t": r.t.iter().map(|t| t.key()).collect::<Vec<_>>(), "h": r.h });
                        if let Some(w) = r.w {
                            o["w"] = json!(w);
                        }
                        o
                    })
                    .collect(),
            )
        })
        .collect();
    json!({ "cols": l.cols, "rows": rows })
}

fn layout_from(v: &Value) -> Option<Layout> {
    let f = |v: &Value| v.as_f64().map(|x| x as f32);
    let cols = v.get("cols")?.as_array()?;
    let cols = [f(cols.first()?)?, f(cols.get(1)?)?];
    let rows = v.get("rows")?.as_array()?;
    let mut out: [Vec<Row>; 2] = [Vec::new(), Vec::new()];
    for (c, col) in rows.iter().take(2).enumerate() {
        for r in col.as_array()? {
            let t: Vec<Tile> = r.get("t")?.as_array()?.iter().filter_map(|x| x.as_str().and_then(Tile::parse)).collect();
            if t.is_empty() || t.len() > 2 {
                return None;
            }
            let w = r.get("w").and_then(|w| w.as_array()).and_then(|w| Some([f(w.first()?)?, f(w.get(1)?)?]));
            out[c].push(Row { t, h: r.get("h").and_then(f).unwrap_or(0.), w });
        }
    }
    // 1.0.23: bố cục lưu từ bản cũ chưa có ô Tiện ích → chèn 1 hàng tự cao ngay dưới hàng có Thiết bị (web bento-core addTools)
    if !out.iter().flatten().any(|r| r.t.contains(&Tile::Tools)) {
        let at = (0..2).find_map(|c| out[c].iter().position(|r| r.t.contains(&Tile::Apps)).map(|i| (c, i + 1))).unwrap_or((0, out[0].len()));
        out[at.0].insert(at.1, Row { t: vec![Tile::Tools], h: 0., w: None });
    }
    // đủ 9 ô, không trùng, không cột rỗng — hỏng thì bỏ (về mẫu)
    let mut all: Vec<&str> = out.iter().flatten().flat_map(|r| r.t.iter().map(|t| t.key())).collect();
    all.sort();
    all.dedup();
    (all.len() == 9 && out.iter().flatten().map(|r| r.t.len()).sum::<usize>() == 9 && out.iter().all(|c| !c.is_empty())).then_some(Layout { cols, rows: out })
}

#[cfg(test)]
mod test_bento {
    use super::*;

    fn keys(l: &Layout) -> Vec<Vec<String>> {
        l.rows.iter().map(|c| c.iter().map(|r| r.t.iter().map(|t| t.key()).collect::<Vec<_>>().join("|")).collect()).collect()
    }

    #[::core::prelude::v1::test]
    fn bo_cuc_cu_8_o_tu_them_tien_ich() {
        let v = json!({"cols":[0.69,0.31],"rows":[[{"t":["hero"],"h":0},{"t":["apps"],"h":1}],[{"t":["cpu","gpu"],"h":0},{"t":["ram","ssd"],"h":0},{"t":["net"],"h":0},{"t":["drives"],"h":1}]]});
        let l = layout_from(&v).expect("bố cục cũ phải đọc được");
        assert_eq!(keys(&l)[0], vec!["hero", "apps", "tools"]);
        // ghi rồi đọc lại giữ nguyên
        let l2 = layout_from(&layout_to(&l)).unwrap();
        assert_eq!(keys(&l2), keys(&l));
    }

    #[::core::prelude::v1::test]
    fn moi_mau_du_9_o() {
        for (id, _, _) in synk_ui::screens::home::PRESETS {
            let l = Layout::preset(id);
            assert_eq!(l.rows.iter().flatten().map(|r| r.t.len()).sum::<usize>(), 9, "{id}");
            assert!(layout_from(&layout_to(&l)).is_some(), "{id}");
        }
    }

    #[::core::prelude::v1::test]
    fn hong_thi_bo() {
        let v = json!({"cols":[0.5,0.5],"rows":[[{"t":["hero","apps","cpu"],"h":0}],[]]});
        assert!(layout_from(&v).is_none());
    }
}

pub fn clamp_size(w: f32, h: f32) -> (f32, f32) {
    (w.clamp(TRAY_MIN.0, TRAY_MAX_W), h.max(TRAY_MIN.1))
}
