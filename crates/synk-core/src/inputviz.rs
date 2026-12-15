//! Hiện phím / chuột lên màn hình (kiểu keyviz — chỉ học tính năng, mã viết riêng; keyviz là GPL-3.0).
//!
//! - [`hook`]: hook bàn phím + chuột cấp thấp trên một luồng riêng → gửi [`Ev`] qua callback.
//! - [`State`]: phím đang giữ, lịch sử tổ hợp (tự mờ sau `linger_ms`), trạng thái chuột (nút, cuộn, kéo).
//! - [`Config`]: lưu `%LOCALAPPDATA%\S.ynk\hienphim.json`.
//!
//! Riêng tư: không ghi phím ra file / log. Mặc định **chỉ hiện phím tắt** (có Ctrl / Alt / Win, hoặc phím đặc biệt
//! như Enter, Esc, F1…) → gõ chữ thường (kể cả mật khẩu) không hiện. Chế độ "mọi phím" phải bật tay.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

// ------------------------------------------------------------------ sự kiện

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Button {
    Left,
    Right,
    Middle,
    X1,
    X2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ev {
    /// `vk` = mã phím ảo Windows. `injected` = phím do phần mềm giả lập (vd S.ynk/AutoHotkey).
    Key { vk: u16, down: bool, injected: bool },
    Button { button: Button, down: bool, x: i32, y: i32 },
    /// dy > 0 = cuộn lên, dx > 0 = cuộn phải (đơn vị: nấc 120 của Windows).
    Wheel { dx: i32, dy: i32 },
    Move { x: i32, y: i32 },
}

// ------------------------------------------------------------------ tên phím

pub const VK_SHIFT: u16 = 0x10;
pub const VK_CONTROL: u16 = 0x11;
pub const VK_MENU: u16 = 0x12;

/// Gộp phím trái/phải về một (LShift/RShift → Shift…).
pub fn normalize(vk: u16) -> u16 {
    match vk {
        0xA0 | 0xA1 => VK_SHIFT,
        0xA2 | 0xA3 => VK_CONTROL,
        0xA4 | 0xA5 => VK_MENU,
        0x5C => 0x5B, // RWin → Win
        v => v,
    }
}

pub fn is_modifier(vk: u16) -> bool {
    matches!(normalize(vk), VK_SHIFT | VK_CONTROL | VK_MENU | 0x5B)
}

/// Phím "đặc biệt" vẫn hiện khi chỉ hiện phím tắt (không phải chữ / số / dấu gõ thường).
pub fn is_special(vk: u16) -> bool {
    matches!(vk,
        0x08 | 0x09 | 0x0D | 0x1B | 0x20 | 0x21..=0x28 | 0x2C | 0x2D | 0x2E | 0x70..=0x87 | 0xAD..=0xB3)
}

/// Thứ tự hiển thị phím bổ trợ: Ctrl, Win, Alt, Shift (như Windows ghi phím tắt).
fn modifier_rank(vk: u16) -> u8 {
    match normalize(vk) {
        VK_CONTROL => 0,
        0x5B => 1,
        VK_MENU => 2,
        VK_SHIFT => 3,
        _ => 9,
    }
}

pub fn key_label(vk: u16) -> String {
    let s = match normalize(vk) {
        VK_SHIFT => "Shift",
        VK_CONTROL => "Ctrl",
        VK_MENU => "Alt",
        0x5B => "Win",
        0x08 => "⌫",
        0x09 => "Tab",
        0x0D => "Enter",
        0x13 => "Pause",
        0x14 => "Caps",
        0x1B => "Esc",
        0x20 => "Space",
        0x21 => "PgUp",
        0x22 => "PgDn",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "←",
        0x26 => "↑",
        0x27 => "→",
        0x28 => "↓",
        0x2C => "PrtSc",
        0x2D => "Ins",
        0x2E => "Del",
        0x5D => "Menu",
        0x90 => "NumLk",
        0x91 => "ScrLk",
        0xAD => "Mute",
        0xAE => "Vol−",
        0xAF => "Vol+",
        0xB0 => "⏭",
        0xB1 => "⏮",
        0xB2 => "⏹",
        0xB3 => "⏯",
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "`",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        0xDE => "'",
        0x6A => "Num *",
        0x6B => "Num +",
        0x6D => "Num -",
        0x6E => "Num .",
        0x6F => "Num /",
        v @ 0x30..=0x39 | v @ 0x41..=0x5A => return (v as u8 as char).to_string(),
        v @ 0x60..=0x69 => return format!("Num {}", v - 0x60),
        v @ 0x70..=0x87 => return format!("F{}", v - 0x6F),
        v => return format!("0x{v:02X}"),
    };
    s.to_string()
}

pub fn button_label(b: Button) -> &'static str {
    match b {
        Button::Left => "Click",
        Button::Right => "Right Click",
        Button::Middle => "Middle Click",
        Button::X1 => "Back",
        Button::X2 => "Forward",
    }
}

// ------------------------------------------------------------------ cấu hình

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Filter {
    /// Tổ hợp có Ctrl / Alt / Win, và phím đặc biệt (Enter, Esc, F1…). Mặc định.
    #[default]
    Shortcuts,
    /// Mọi phím (kể cả chữ gõ thường).
    All,
    /// Chỉ các phím trong `allowed` (mã VK) và tổ hợp chứa chúng.
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    Center,
    MiddleRight,
    BottomLeft,
    #[default]
    BottomCenter,
    BottomRight,
}

/// Kiểu phím vẽ trên màn hình.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum KeyStyle {
    /// Chữ trên nền tối bo góc, gọn.
    Minimal,
    /// Phím nổi có viền đáy (như keycap thật).
    #[default]
    Keycap,
    /// Phẳng, viền mảnh (phím laptop).
    Flat,
    /// 09/12: phím trắng chữ đen, đáy dày (kiểu Keyviz).
    Paper,
}

/// 09/12 — hiệu ứng tổ hợp phím xuất hiện (Keyviz: None · Fade · Wham · Grow · Slide).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Anim {
    None,
    Fade,
    #[default]
    Wham,
    Grow,
    Slide,
}

/// Kiểu chỉ báo chuột cạnh con trỏ (4 kiểu như ảnh tham khảo).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MouseVariant {
    /// Viền chuột trơn.
    Outline,
    /// Viền + bánh xe.
    #[default]
    Wheel,
    /// Hai nút tách rời, nút đang bấm tô màu.
    Split,
    /// Khiên (tròn đáy nhọn) + bánh xe + mũi tên cuộn.
    Shield,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub enabled: bool,
    pub filter: Filter,
    /// Mã VK cho bộ lọc Custom.
    pub allowed: Vec<u16>,
    /// Bỏ qua phím do phần mềm giả lập.
    pub ignore_injected: bool,
    /// Tổ hợp mờ đi sau bao lâu kể từ lần bấm cuối (ms).
    pub linger_ms: u64,
    /// Số tổ hợp giữ lại trên màn hình (lịch sử).
    pub max_history: usize,
    /// Đếm số lần bấm lặp lại cùng tổ hợp ("Ctrl + Z ×3").
    pub show_press_count: bool,
    pub anchor: Anchor,
    /// Lề tới mép màn hình (px logic).
    pub margin_x: f32,
    pub margin_y: f32,
    /// Cỡ chữ phím (px logic).
    pub key_size: f32,
    pub key_style: KeyStyle,
    /// Màu (hex "#rrggbb" / "#rrggbbaa").
    pub key_color: String,
    pub modifier_color: String,
    pub text_color: String,
    pub border_color: String,
    /// Chỉ báo chuột cạnh con trỏ.
    pub show_mouse: bool,
    pub mouse_variant: MouseVariant,
    pub mouse_size: f32,
    pub mouse_offset_x: f32,
    pub mouse_offset_y: f32,
    /// Khoá offset Y = X.
    pub mouse_offset_linked: bool,
    /// Vòng sáng khi click.
    pub show_clicks: bool,
    /// Đưa click / kéo / cuộn vào dải phím ("Ctrl + Click", "Alt + Drag").
    pub mouse_events_in_keys: bool,
    /// Kéo quá bao nhiêu px (vật lý) thì tính là Drag.
    pub drag_threshold: i32,
    /// Tự bật khi bắt đầu quay màn hình (GĐ 7).
    pub auto_with_recording: bool,
    /// Hiệu ứng xuất hiện + thời gian (ms).
    pub anim: Anim,
    pub anim_ms: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            filter: Filter::Shortcuts,
            allowed: Vec::new(),
            ignore_injected: false,
            linger_ms: 2000,
            max_history: 3,
            show_press_count: true,
            anchor: Anchor::BottomRight,
            margin_x: 40.,
            margin_y: 40.,
            key_size: 26.,
            key_style: KeyStyle::Keycap,
            key_color: "#1c1c1ef0".into(),
            modifier_color: "#2b2440f0".into(),
            text_color: "#ffffff".into(),
            border_color: "#ffffff33".into(),
            show_mouse: true,
            mouse_variant: MouseVariant::Wheel,
            mouse_size: 64.,
            mouse_offset_x: 40.,
            mouse_offset_y: 40.,
            mouse_offset_linked: true,
            show_clicks: true,
            mouse_events_in_keys: true,
            drag_threshold: 50,
            auto_with_recording: false,
            anim: Anim::Wham,
            anim_ms: 240,
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        base.join("S.ynk").join("hienphim.json")
    }

    pub fn load() -> Config {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|t| serde_json::from_str::<Config>(t.trim_start_matches('\u{feff}')).ok())
            .map(|mut c| {
                // 1.0.15: lề mặc định cũ 48 × 72 → mặc định mới 40 × 40 (người dùng chưa tự chỉnh)
                if c.margin_x == 48. && c.margin_y == 72. {
                    c.margin_x = 40.;
                    c.margin_y = 40.;
                }
                c
            })
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let p = Self::path();
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = p.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(tmp, p)
    }

    pub fn offset(&self) -> (f32, f32) {
        (self.mouse_offset_x, if self.mouse_offset_linked { self.mouse_offset_x } else { self.mouse_offset_y })
    }
}

/// "#rrggbb" / "#rrggbbaa" → (r, g, b, a) 0–255. Sai định dạng → None.
pub fn parse_hex(s: &str) -> Option<(u8, u8, u8, u8)> {
    let h = s.trim().trim_start_matches('#');
    let b = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        6 => Some((b(0)?, b(2)?, b(4)?, 255)),
        8 => Some((b(0)?, b(2)?, b(4)?, b(6)?)),
        _ => None,
    }
}

// ------------------------------------------------------------------ trạng thái

/// Một tổ hợp đang hiện ("Ctrl + Shift + S").
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// Nhãn từng phím theo thứ tự hiển thị; `true` = phím bổ trợ.
    pub keys: Vec<(String, bool)>,
    pub count: u32,
    pub last: Instant,
    /// Vẫn đang giữ phím của tổ hợp này.
    pub held: bool,
    /// Lúc tổ hợp xuất hiện (chạy hiệu ứng vào).
    pub born: Instant,
}

impl Group {
    pub fn text(&self) -> String {
        self.keys.iter().map(|k| k.0.as_str()).collect::<Vec<_>>().join(" + ")
    }
}

#[derive(Debug, Clone, Default)]
pub struct MouseState {
    pub x: i32,
    pub y: i32,
    pub left: bool,
    pub right: bool,
    pub middle: bool,
    /// Lần cuộn gần nhất: (lúc, hướng dy>0 lên).
    pub wheel: Option<(Instant, i32)>,
    /// Lần click gần nhất (cho vòng sáng): (lúc, x, y).
    pub click: Option<(Instant, i32, i32)>,
    drag_from: Option<(i32, i32, Button)>,
    pub dragging: bool,
}

pub struct State {
    pub cfg: Config,
    /// Phím đang giữ (VK đã gộp trái/phải), theo thứ tự bấm.
    pressed: Vec<u16>,
    pub groups: Vec<Group>,
    pub mouse: MouseState,
}

impl State {
    /// Bỏ các phím "đang giữ" mà thực tế đã nhả (`is_down` hỏi hệ điều hành) — sự kiện nhả có thể bị mất khi
    /// khoá máy, hộp UAC, hoặc app chạy quyền admin đang nhận phím. Trả true nếu có thay đổi.
    pub fn release_stuck(&mut self, is_down: impl Fn(u16) -> bool, now: Instant) -> bool {
        let n = self.pressed.len();
        self.pressed.retain(|&v| is_down(v));
        if self.pressed.len() == n {
            return false;
        }
        if self.pressed.iter().all(|&v| is_modifier(v)) {
            for g in &mut self.groups {
                g.held = false;
                g.last = g.last.max(now);
            }
        }
        true
    }

    pub fn new(cfg: Config) -> State {
        State { cfg, pressed: Vec::new(), groups: Vec::new(), mouse: MouseState::default() }
    }

    fn mods_held(&self) -> Vec<u16> {
        let mut m: Vec<u16> = self.pressed.iter().copied().filter(|&v| is_modifier(v)).collect();
        m.sort_by_key(|&v| modifier_rank(v));
        m
    }

    /// Có hiện tổ hợp này không (theo bộ lọc).
    fn passes(&self, mods: &[u16], key: Option<u16>) -> bool {
        match self.cfg.filter {
            Filter::All => true,
            Filter::Shortcuts => {
                // Shift + chữ = gõ chữ hoa → không tính là phím tắt.
                let strong = mods.iter().any(|&m| m != VK_SHIFT);
                strong || key.is_some_and(is_special)
            }
            Filter::Custom => key.is_some_and(|k| self.cfg.allowed.contains(&k)),
        }
    }

    fn push_group(&mut self, keys: Vec<(String, bool)>, now: Instant) {
        if let Some(g) = self.groups.last_mut() {
            if g.keys == keys && now.duration_since(g.last) < Duration::from_millis(self.cfg.linger_ms) {
                g.count += 1;
                g.last = now;
                g.held = true;
                return;
            }
        }
        for g in &mut self.groups {
            g.held = false;
        }
        self.groups.push(Group { keys, count: 1, last: now, held: true, born: now });
        let max = self.cfg.max_history.max(1);
        if self.groups.len() > max {
            let cut = self.groups.len() - max;
            self.groups.drain(..cut);
        }
    }

    fn mouse_group(&mut self, label: &str, now: Instant) {
        if !self.cfg.mouse_events_in_keys {
            return;
        }
        let mods = self.mods_held();
        // Click trơn không có phím bổ trợ: chỉ hiện ở chế độ "mọi phím" (không thì quá nhiều).
        if mods.is_empty() && self.cfg.filter != Filter::All {
            return;
        }
        let mut keys: Vec<(String, bool)> = mods.iter().map(|&m| (key_label(m), true)).collect();
        keys.push((label.to_string(), false));
        self.push_group(keys, now);
    }

    /// Áp một sự kiện. Trả về true nếu cần vẽ lại.
    pub fn apply(&mut self, ev: Ev, now: Instant) -> bool {
        match ev {
            Ev::Key { injected: true, .. } if self.cfg.ignore_injected => false,
            Ev::Key { vk, down: true, .. } => {
                let vk = normalize(vk);
                if self.pressed.contains(&vk) {
                    // phím lặp khi giữ: chỉ làm mới thời gian để tổ hợp không mờ đi
                    if let Some(g) = self.groups.last_mut().filter(|g| g.held) {
                        g.last = now;
                    }
                    return false;
                }
                self.pressed.push(vk);
                if is_modifier(vk) {
                    return false; // chờ phím chính; Ctrl đứng riêng không hiện
                }
                let mods = self.mods_held();
                if !self.passes(&mods, Some(vk)) {
                    return false;
                }
                let mut keys: Vec<(String, bool)> = mods.iter().map(|&m| (key_label(m), true)).collect();
                keys.push((key_label(vk), false));
                self.push_group(keys, now);
                true
            }
            Ev::Key { vk, down: false, .. } => {
                let vk = normalize(vk);
                self.pressed.retain(|&v| v != vk);
                let mut changed = false;
                if self.pressed.iter().all(|&v| is_modifier(v)) {
                    for g in &mut self.groups {
                        changed |= g.held;
                        g.held = false;
                        g.last = g.last.max(now);
                    }
                }
                changed
            }
            Ev::Button { button, down, x, y } => {
                let m = &mut self.mouse;
                match button {
                    Button::Left => m.left = down,
                    Button::Right => m.right = down,
                    Button::Middle => m.middle = down,
                    _ => {}
                }
                if down {
                    m.click = Some((now, x, y));
                    m.drag_from = Some((x, y, button));
                    m.dragging = false;
                    self.mouse_group(button_label(button), now);
                } else {
                    m.drag_from = None;
                    m.dragging = false;
                }
                true
            }
            Ev::Wheel { dy, .. } => {
                self.mouse.wheel = Some((now, dy.signum()));
                if dy != 0 {
                    self.mouse_group(if dy > 0 { "Scroll ↑" } else { "Scroll ↓" }, now);
                }
                true
            }
            Ev::Move { x, y } => {
                self.mouse.x = x;
                self.mouse.y = y;
                if let Some((fx, fy, b)) = self.mouse.drag_from {
                    let t = self.cfg.drag_threshold.max(1);
                    if !self.mouse.dragging && ((x - fx).pow(2) + (y - fy).pow(2)) >= t * t {
                        self.mouse.dragging = true;
                        let label = if b == Button::Left { "Drag".to_string() } else { format!("{} Drag", button_label(b)) };
                        // thay "Click" vừa thêm bằng "Drag" (cùng phím bổ trợ)
                        if let Some(g) = self.groups.last_mut().filter(|g| g.keys.last().is_some_and(|k| k.0 == button_label(b))) {
                            if let Some(k) = g.keys.last_mut() {
                                k.0 = label;
                            }
                            g.last = now;
                        }
                    }
                }
                self.cfg.show_mouse
            }
        }
    }

    /// Bỏ tổ hợp đã quá hạn. Trả về true nếu có thay đổi.
    pub fn expire(&mut self, now: Instant) -> bool {
        let linger = Duration::from_millis(self.cfg.linger_ms);
        let n = self.groups.len();
        self.groups.retain(|g| g.held || now.duration_since(g.last) < linger);
        n != self.groups.len()
    }

    /// 0.0–1.0 độ mờ của tổ hợp (mờ dần 300 ms cuối).
    pub fn opacity(&self, g: &Group, now: Instant) -> f32 {
        if g.held {
            return 1.0;
        }
        let left = self.cfg.linger_ms as f32 - now.duration_since(g.last).as_millis() as f32;
        (left / 300.0).clamp(0.0, 1.0)
    }

    /// Còn cần vẽ hiệu ứng theo thời gian (mờ dần / vòng click / mũi tên cuộn)?
    pub fn animating(&self, now: Instant) -> bool {
        let recent = |t: Instant| now.duration_since(t) < Duration::from_millis(450);
        self.groups.iter().any(|g| !g.held)
            || self.mouse.click.is_some_and(|c| recent(c.0))
            || self.mouse.wheel.is_some_and(|w| recent(w.0))
    }

    /// Bao lâu nữa cần vẽ khung kế tiếp: 16 ms khi đang có hiệu ứng (mờ dần, click, cuộn); khi chỉ có tổ hợp đang
    /// chờ thì ngủ tới lúc tổ hợp sớm nhất bắt đầu mờ; `None` = không còn gì động → dừng hẳn.
    pub fn next_frame(&self, now: Instant) -> Option<Duration> {
        const FRAME: Duration = Duration::from_millis(16);
        let recent = |t: Instant| now.duration_since(t) < Duration::from_millis(450);
        if self.mouse.click.is_some_and(|c| recent(c.0)) || self.mouse.wheel.is_some_and(|w| recent(w.0)) {
            return Some(FRAME);
        }
        let fade_at = Duration::from_millis(self.cfg.linger_ms.saturating_sub(300));
        self.groups
            .iter()
            .filter(|g| !g.held)
            .map(|g| fade_at.saturating_sub(now.duration_since(g.last)).max(FRAME))
            .min()
    }
}

// ------------------------------------------------------------------ hook Windows

pub mod hook {
    //! Hook WH_KEYBOARD_LL + WH_MOUSE_LL trên luồng riêng có vòng message. Callback chạy trên luồng hook — phải nhanh
    //! (chỉ đẩy vào kênh), Windows bỏ hook nếu callback quá ~1 s.

    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::OnceLock;
    use std::sync::Mutex;

    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::*;

    use super::{Button, Ev};

    type Cb = Box<dyn Fn(Ev) + Send + Sync>;
    static CB: OnceLock<Mutex<Option<Cb>>> = OnceLock::new();
    static THREAD: AtomicU32 = AtomicU32::new(0);

    fn emit(e: Ev) {
        if let Some(m) = CB.get() {
            if let Ok(g) = m.lock() {
                if let Some(cb) = g.as_ref() {
                    cb(e);
                }
            }
        }
    }

    unsafe extern "system" fn kb(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 {
            let k = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
            let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            let injected = k.flags.0 & LLKHF_INJECTED.0 != 0;
            emit(Ev::Key { vk: k.vkCode as u16, down, injected });
        }
        unsafe { CallNextHookEx(None, code, w, l) }
    }

    unsafe extern "system" fn ms(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 {
            let m = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) };
            let (x, y) = (m.pt.x, m.pt.y);
            let hi = ((m.mouseData >> 16) & 0xFFFF) as u16 as i16 as i32;
            let e = match w.0 as u32 {
                WM_MOUSEMOVE => Some(Ev::Move { x, y }),
                WM_LBUTTONDOWN => Some(Ev::Button { button: Button::Left, down: true, x, y }),
                WM_LBUTTONUP => Some(Ev::Button { button: Button::Left, down: false, x, y }),
                WM_RBUTTONDOWN => Some(Ev::Button { button: Button::Right, down: true, x, y }),
                WM_RBUTTONUP => Some(Ev::Button { button: Button::Right, down: false, x, y }),
                WM_MBUTTONDOWN => Some(Ev::Button { button: Button::Middle, down: true, x, y }),
                WM_MBUTTONUP => Some(Ev::Button { button: Button::Middle, down: false, x, y }),
                WM_XBUTTONDOWN | WM_XBUTTONUP => Some(Ev::Button {
                    button: if hi == 1 { Button::X1 } else { Button::X2 },
                    down: w.0 as u32 == WM_XBUTTONDOWN,
                    x,
                    y,
                }),
                WM_MOUSEWHEEL => Some(Ev::Wheel { dx: 0, dy: hi / 120 + hi.signum() * (hi.abs() < 120) as i32 }),
                WM_MOUSEHWHEEL => Some(Ev::Wheel { dx: hi.signum(), dy: 0 }),
                _ => None,
            };
            if let Some(e) = e {
                emit(e);
            }
        }
        unsafe { CallNextHookEx(None, code, w, l) }
    }

    pub fn running() -> bool {
        THREAD.load(Ordering::SeqCst) != 0
    }

    /// Bật hook (gọi lại khi đang chạy thì chỉ thay callback).
    pub fn start(cb: impl Fn(Ev) + Send + Sync + 'static) {
        let m = CB.get_or_init(|| Mutex::new(None));
        if let Ok(mut g) = m.lock() {
            *g = Some(Box::new(cb));
        }
        if running() {
            return;
        }
        std::thread::Builder::new()
            .name("synk-hienphim-hook".into())
            .spawn(|| unsafe {
                THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
                let hmod = GetModuleHandleW(None).ok();
                let hk = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb), hmod.map(|h| h.into()), 0);
                let hm = SetWindowsHookExW(WH_MOUSE_LL, Some(ms), hmod.map(|h| h.into()), 0);
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if let Ok(h) = hk {
                    let _ = UnhookWindowsHookEx(h);
                }
                if let Ok(h) = hm {
                    let _ = UnhookWindowsHookEx(h);
                }
                THREAD.store(0, Ordering::SeqCst);
            })
            .ok();
    }

    /// Tắt hook (luồng hook thoát vòng message và gỡ hook).
    pub fn stop() {
        let t = THREAD.load(Ordering::SeqCst);
        if t != 0 {
            unsafe {
                let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(m) = CB.get() {
            if let Ok(mut g) = m.lock() {
                *g = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(st: &mut State, vk: u16, down: bool, t: Instant) -> bool {
        st.apply(Ev::Key { vk, down, injected: false }, t)
    }

    #[test]
    fn stuck_keys_are_released() {
        let t = Instant::now();
        let mut st = State::new(Config::default());
        key(&mut st, 0xA2, true, t); // Ctrl + S, rồi mất sự kiện nhả cả hai
        key(&mut st, 0x53, true, t);
        assert!(st.groups[0].held);
        assert!(!st.release_stuck(|_| true, t), "phím vẫn giữ thật → không đổi");
        assert!(st.release_stuck(|_| false, t));
        assert!(!st.groups[0].held, "nhả hết → bắt đầu mờ dần");
        key(&mut st, 0x53, true, t); // S một mình sau đó không còn dính Ctrl
        assert_eq!(st.groups.len(), 1, "S thường không phải phím tắt");
    }

    #[test]
    fn next_frame_sleeps_until_fade() {
        let t = Instant::now();
        let mut st = State::new(Config::default()); // linger 2000 ms → mờ từ 1700 ms
        assert_eq!(st.next_frame(t), None);
        key(&mut st, 0x0D, true, t);
        assert_eq!(st.next_frame(t), None, "đang giữ → không cần vẽ");
        key(&mut st, 0x0D, false, t);
        assert_eq!(st.next_frame(t), Some(Duration::from_millis(1700)));
        assert_eq!(st.next_frame(t + Duration::from_millis(1800)), Some(Duration::from_millis(16)));
    }

    #[test]
    fn shortcut_filter_hides_plain_typing() {
        let t = Instant::now();
        let mut st = State::new(Config::default());
        key(&mut st, 0x41, true, t); // A
        key(&mut st, 0x41, false, t);
        assert!(st.groups.is_empty(), "gõ chữ thường không hiện");
        key(&mut st, 0xA0, true, t); // LShift + A = chữ hoa → không hiện
        key(&mut st, 0x41, true, t);
        assert!(st.groups.is_empty());
        key(&mut st, 0x41, false, t);
        key(&mut st, 0xA0, false, t);
        key(&mut st, 0x0D, true, t); // Enter = phím đặc biệt → hiện
        assert_eq!(st.groups.last().unwrap().text(), "Enter");
    }

    #[test]
    fn combo_order_and_repeat_count() {
        let t = Instant::now();
        let mut st = State::new(Config::default());
        key(&mut st, 0xA0, true, t); // Shift trước
        key(&mut st, 0xA2, true, t); // rồi Ctrl
        key(&mut st, 0x53, true, t); // S
        assert_eq!(st.groups[0].text(), "Ctrl + Shift + S");
        key(&mut st, 0x53, false, t);
        key(&mut st, 0x53, true, t + Duration::from_millis(100));
        assert_eq!(st.groups.len(), 1);
        assert_eq!(st.groups[0].count, 2);
        // giữ phím (auto-repeat) không tăng đếm
        key(&mut st, 0x53, true, t + Duration::from_millis(150));
        assert_eq!(st.groups[0].count, 2);
    }

    #[test]
    fn history_limit_and_expiry() {
        let t = Instant::now();
        let mut st = State::new(Config { max_history: 2, linger_ms: 1000, ..Config::default() });
        for vk in [0x70u16, 0x71, 0x72] {
            key(&mut st, vk, true, t);
            key(&mut st, vk, false, t);
        }
        assert_eq!(st.groups.iter().map(Group::text).collect::<Vec<_>>(), ["F2", "F3"]);
        assert!(!st.expire(t + Duration::from_millis(500)));
        assert!(st.expire(t + Duration::from_millis(1200)));
        assert!(st.groups.is_empty());
    }

    #[test]
    fn mouse_click_with_modifier_then_drag() {
        let t = Instant::now();
        let mut st = State::new(Config { drag_threshold: 10, ..Config::default() });
        key(&mut st, 0xA4, true, t); // Alt
        st.apply(Ev::Button { button: Button::Left, down: true, x: 100, y: 100 }, t);
        assert_eq!(st.groups.last().unwrap().text(), "Alt + Click");
        st.apply(Ev::Move { x: 105, y: 100 }, t);
        assert!(!st.mouse.dragging);
        st.apply(Ev::Move { x: 120, y: 100 }, t);
        assert!(st.mouse.dragging);
        assert_eq!(st.groups.last().unwrap().text(), "Alt + Drag");
        // click trơn (không phím bổ trợ) ở chế độ phím tắt: không thêm tổ hợp
        key(&mut st, 0xA4, false, t);
        st.apply(Ev::Button { button: Button::Left, down: false, x: 120, y: 100 }, t);
        let n = st.groups.len();
        st.apply(Ev::Button { button: Button::Left, down: true, x: 1, y: 1 }, t);
        assert_eq!(st.groups.len(), n);
        assert!(st.mouse.left);
    }

    #[test]
    fn labels_and_colors() {
        assert_eq!(key_label(0xA3), "Ctrl");
        assert_eq!(key_label(0x75), "F6");
        assert_eq!(key_label(0x61), "Num 1");
        assert_eq!(key_label(0x5A), "Z");
        assert_eq!(parse_hex("#ff8000"), Some((255, 128, 0, 255)));
        assert_eq!(parse_hex("1c1c1ef0"), Some((0x1c, 0x1c, 0x1e, 0xf0)));
        assert_eq!(parse_hex("#abc"), None);
    }

    #[test]
    fn config_defaults_and_partial_json() {
        let c: Config = serde_json::from_str(r#"{"enabled": true, "mouse_variant": "shield"}"#).unwrap();
        assert!(c.enabled);
        assert_eq!(c.mouse_variant, MouseVariant::Shield);
        assert_eq!(c.filter, Filter::Shortcuts);
        assert_eq!(c.offset(), (40., 40.));
    }
}
