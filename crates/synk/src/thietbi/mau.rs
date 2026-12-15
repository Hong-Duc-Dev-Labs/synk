//! Dữ liệu + trạng thái "bản mẫu" của tab Thiết bị (thietbi.svelte.ts): phần chưa nối được phần cứng thật chỉ đổi trong bộ nhớ.

use gpui_kit::ScrollHandle;
use std::collections::HashMap;

pub struct Sec {
    pub k: &'static str,
    pub name: &'static str,
    pub ico: &'static str,
    pub d: &'static str,
}

pub const SECS_MX: [Sec; 4] = [
    Sec { k: "btn", name: "Nút bấm", ico: "command", d: "Gán việc cho từng nút, theo từng app" },
    Sec { k: "point", name: "Trỏ & cuộn", ico: "pointer", d: "Tốc độ trỏ, bánh xe, cuộn ngang" },
    Sec { k: "power", name: "Pin & kết nối", ico: "power", d: "Pin, Easy-Switch 3 máy" },
    Sec { k: "flow", name: "Flow", ico: "expand", d: "Dùng chung chuột giữa 2 máy" },
];
pub const SECS_VIPER: [Sec; 3] = [
    Sec { k: "dpi", name: "Độ nhạy", ico: "gauge", d: "Các mức DPI" },
    Sec { k: "power", name: "Pin & nguồn", ico: "power", d: "Pin, ngủ khi rảnh, tiết kiệm" },
    Sec { k: "poll", name: "Tần số gửi", ico: "pulse", d: "Độ mượt con trỏ" },
];
pub const SECS_SEIREN: [Sec; 4] = [
    Sec { k: "mic", name: "Micro", ico: "mic", d: "Gain, tai nghe, lọc ồn" },
    Sec { k: "light", name: "Đèn", ico: "sparkle", d: "Hiệu ứng, màu, độ sáng" },
    Sec { k: "alert", name: "Báo đỉnh", ico: "warn", d: "Đèn báo khi nói quá to" },
    Sec { k: "knob", name: "Núm & nút", ico: "ring", d: "Núm vặn, nút tắt tiếng" },
];
pub const SECS_TP35: [Sec; 4] = [
    Sec { k: "main", name: "Máy", ico: "dac", d: "Âm lượng, gain, đèn" },
    Sec { k: "eq", name: "EQ", ico: "pulse", d: "Chỉnh âm sắc" },
    Sec { k: "mic", name: "Mic", ico: "mic", d: "Mic trên tai nghe" },
    Sec { k: "flt", name: "Bộ lọc DAC", ico: "filter", d: "Chất âm, cân bằng L/R" },
];
pub fn secs(id: &str) -> &'static [Sec] {
    match id {
        "mx" => &SECS_MX,
        "viper" => &SECS_VIPER,
        "seiren" => &SECS_SEIREN,
        _ => &SECS_TP35,
    }
}

pub const EFFECTS: [&str; 7] = ["Fire", "Spectrum Cycling", "Starlight", "Static", "Tidal", "Wave", "Wheel"];
pub const SWATCHES: [&str; 8] = ["#44d62c", "#00d1ff", "#3d6bff", "#a64dff", "#ff2bd6", "#ff3b30", "#ff9f0a", "#ffffff"];
/// hiệu ứng → thông số có nghĩa: c = màu chính, c2 = màu phụ, s = tốc độ, d = hướng, n = mật độ
pub fn fx_params(e: &str) -> &'static str {
    match e {
        "Fire" | "Spectrum Cycling" => "s",
        "Starlight" => "c2sn",
        "Static" => "c",
        "Tidal" => "c2sd",
        _ => "sd", // Wave, Wheel
    }
}

#[derive(Clone)]
pub struct Light {
    pub on: bool,
    pub brightness: i32,
    pub effect: usize,
    pub peak: bool,
    pub peak_color: &'static str,
    pub off_display: bool,
    pub color: String,
    pub color2: String,
    pub speed: i32,
    pub dir_r: bool,
    pub density: i32,
    pub peak_db: i32,
    pub vol_ind: bool,
    pub vol_color: &'static str,
    pub off_muted: bool,
}

#[derive(Clone)]
pub struct Mic {
    pub rate: usize, // 0 = 44,1 · 1 = 48 · 2 = 96
    pub hpf: bool,
    pub adv_gain: bool,
    pub radio: bool,
    pub gate: bool,
    pub dial_head: bool,
    pub multi: bool,
    pub monitor: i32,
    pub light: Light,
}

pub struct Band {
    pub f: i32,
    pub g: f32,
    pub q: f32,
    pub t: &'static str,
}

pub const EQ_F: [i32; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

pub struct PresetInfo {
    pub name: &'static str,
    pub g: usize,
    pub why: &'static str,
    pub b: [f32; 10],
}
pub const PRESET_GROUPS: [&str; 4] = ["Game", "Phim", "Nhạc", "Cơ bản"];
pub const PRESETS: [PresetInfo; 15] = [
    PresetInfo { name: "Delta Force", g: 0, why: "Bước chân + tiếng nạp đạn rõ (2–4 kHz), giảm ù tiếng nổ / xe (dưới 100 Hz)", b: [-4., -3., -1., 0., 0., 1.5, 3.5, 4., 1., -1.] },
    PresetInfo { name: "Arena Breakout", g: 0, why: "Nghe bước chân trong nhà (1–4 kHz), dịu tiếng súng chói (16 kHz)", b: [-4., -3., -1., -0.5, 0., 2., 4., 3.5, 0., -2.] },
    PresetInfo { name: "VALORANT", g: 0, why: "Giữ \"thịch\" bước chân (~125 Hz) + độ rõ 1,5–2,5 kHz, giảm chói skill", b: [-3., -1., 2., 1., 0., 1., 3.5, 2.5, -1., -2.5] },
    PresetInfo { name: "CS2", g: 0, why: "Cắt sub-bass < 100 Hz, +2–3 kHz cho bước chân và hướng âm", b: [-5., -4., -2., 0., 0., 1.5, 3.5, 3., 0.5, -1.] },
    PresetInfo { name: "PUBG", g: 0, why: "Bước chân / xe từ xa ~1,9–2,4 kHz", b: [-3., -2., -1., 0., 0., 1., 4., 3., 0., -1.5] },
    PresetInfo { name: "Game nhập vai", g: 0, why: "Không gian rộng, bass vừa, nhạc nền dày — cho game cốt truyện", b: [3., 2.5, 1., 0., -0.5, 0., 1., 2., 2., 1.5] },
    PresetInfo { name: "Rạp phim", g: 1, why: "Bass sâu cho cháy nổ, thoại rõ, không khí trong trẻo", b: [4., 3., 1.5, 0., -1., 0., 1.5, 1.5, 1., 1.5] },
    PresetInfo { name: "Xem đêm", g: 1, why: "Nén bass + đẩy thoại: vặn nhỏ vẫn nghe rõ lời, không giật mình tiếng nổ", b: [-4., -3., -1.5, 0., 1., 2., 2., 1., 0., -1.] },
    PresetInfo { name: "HiFi", g: 2, why: "Gần đường Harman: bass ấm nhẹ, trung trung tính", b: [3., 2.5, 1.5, 0., -0.5, 0., 0.5, 1., 0.5, 0.] },
    PresetInfo { name: "EDM", g: 2, why: "Sub-bass + treble sáng cho nhạc điện tử", b: [5., 4.5, 3., 0., -1., -1., 0., 1.5, 3., 3.] },
    PresetInfo { name: "Acoustic", g: 2, why: "Giọng hát + guitar mộc, mid ấm", b: [1., 1., 0.5, 0., 0.5, 1., 1.5, 1.5, 1., 0.5] },
    PresetInfo { name: "Phẳng", g: 3, why: "Tắt chỉnh — nghe đúng như bản gốc", b: [0.; 10] },
    PresetInfo { name: "Tăng bass", g: 3, why: "Thêm trầm", b: [5., 4.5, 3.5, 1.5, 0., 0., 0., 0., 0., 0.] },
    PresetInfo { name: "Chữ V", g: 3, why: "Trầm + bổng, lõm trung", b: [4., 3., 1.5, 0., -2., -2., 0., 1.5, 3., 3.5] },
    PresetInfo { name: "Giọng nói", g: 3, why: "Podcast, họp, video hướng dẫn", b: [-3., -2., -1., 0., 1.5, 3., 3.5, 2., 0., -1.] },
];

pub struct Led {
    pub k: &'static str,
    pub name: &'static str,
    pub color: &'static str,
    pub label: &'static str,
}
pub const LEDS: [Led; 5] = [
    Led { k: "r", name: "Đỏ", color: "#ff4a3d", label: "44,1 · 48 kHz" },
    Led { k: "g", name: "Xanh lá", color: "#35e07a", label: "88,2 · 96 kHz" },
    Led { k: "b", name: "Xanh dương", color: "#3d8bff", label: "176,4 · 192 kHz" },
    Led { k: "y", name: "Vàng chanh", color: "#d4f03c", label: "≥ 352,8 kHz" },
    Led { k: "i", name: "Xanh băng", color: "#8ff0ff", label: "DSD" },
];

pub const DAC_FILTERS: [(&str, &str, &str); 5] = [
    ("FAST-LL", "Nhanh · trễ thấp", "Tiếng dày, ấm, chắc — hợp giọng hát và nhạc chậm."),
    ("FAST-PC", "Nhanh · bù pha", "Tự nhiên, nhịp gọn — hợp nhạc tiết tấu nhanh, mạnh."),
    ("SLOW-LL", "Chậm · trễ thấp", "Âm trường rộng, nhiều chi tiết — hợp giao hưởng."),
    ("SLOW-PC", "Chậm · bù pha", "Trong, tự nhiên, thiên kiểm âm."),
    ("NON OS", "Không nội suy", "Giữ đúng tần số mẫu gốc, không lọc nội suy."),
];

/// đáp ứng xung MINH HOẠ (dạng chuẩn của từng loại lọc, không đo từ máy)
pub fn impulse(i: usize, n: usize) -> Vec<f32> {
    let sinc = |u: f32| if u == 0. { 1. } else { (std::f32::consts::PI * u).sin() / (std::f32::consts::PI * u) };
    (0..=n)
        .map(|k| {
            let k = k as f32;
            match i {
                0 => {
                    let u = (k - 70.) / 26.;
                    if u < -1. { 0. } else { sinc(u) * (-u.max(0.) / 5.).exp() }
                }
                1 => {
                    let u = (k - 300.) / 16.;
                    sinc(u) * (-u.abs() / 4.5).exp()
                }
                2 => {
                    let u = (k - 70.) / 24.;
                    if u < -1. { 0. } else { sinc(u) * (-u.max(0.) / 0.9).exp() }
                }
                3 => {
                    let u = (k - 300.) / 22.;
                    sinc(u) * (-u.abs() / 0.7).exp()
                }
                _ => {
                    let u = (k - 300.) / 60.;
                    if u.abs() <= 1. {
                        (1. + (std::f32::consts::PI * u).cos()) / 2.
                    } else if u > 1. && u < 2.2 {
                        -0.06 * (std::f32::consts::PI * (u - 1.) / 1.2).sin()
                    } else {
                        0.
                    }
                }
            }
        })
        .collect()
}

#[derive(Clone)]
pub struct Dac {
    pub eq_on: bool,
    pub preamp: f32,
    pub preset: String,
    pub bands: Vec<(i32, f32, f32, &'static str)>,
    pub led: bool,
    pub gain_high: bool,
    pub mode_h: bool,
    pub balance: i32,
    pub mic_offset: i32,
    pub listen: bool,
    pub filter: usize,
    /// luồng phát giả: (uac 1/2, dsd, kHz, bit)
    pub stream: (u8, bool, f32, u8),
    /// 1.0.18: Loudness (bù trầm + bổng khi nghe nhỏ) — bản mẫu, chưa có lệnh ghi vào máy
    pub loud: bool,
    /// 0 nhẹ · 1 vừa · 2 mạnh
    pub loud_lv: usize,
    /// 1.0.28: lọc ồn ENC (lệnh 0x1B, theo giao thức Walkplay)
    pub enc: bool,
}

/// 1.0.18: mức Loudness → (tên, dB trầm dưới 100 Hz, dB bổng trên 10 kHz)
pub const LOUD: [(&str, f32, f32); 3] = [("Nhẹ", 3., 1.5), ("Vừa", 6., 3.), ("Mạnh", 9., 4.5)];

/// `ledOf` của web: màu đèn theo luồng phát
pub fn led_of(s: (u8, bool, f32, u8)) -> (&'static str, &'static str, &'static str, bool) {
    if s.0 == 1 {
        return ("u1", "#ff4a3d", "Đỏ nháy chậm", true);
    }
    let l = if s.1 {
        &LEDS[4]
    } else if s.2 >= 352.8 {
        &LEDS[3]
    } else if s.2 >= 176.4 {
        &LEDS[2]
    } else if s.2 >= 88.2 {
        &LEDS[1]
    } else {
        &LEDS[0]
    };
    (l.k, l.color, l.name, false)
}

// ----------------------------------------------------------------- MX Master 3
pub const MX_BTNS: [(&str, &str, f32, f32, f32, f32, bool); 6] = [
    // (khoá, tên, x chấm, y chấm, x nhãn, y nhãn, nhãn nằm bên phải)
    ("middle", "Nút bánh xe", 55.5, 25., 80., 20., true),
    ("shift", "Nút trên", 55.5, 41.5, 80., 39., true),
    ("hscroll", "Bánh xe ngón cái", 39.3, 48., 80., 58., true),
    ("fwd", "Nút tiến", 38.6, 39.5, 16., 36., false),
    ("gesture", "Nút ngón cái", 30.5, 56.8, 16., 55., false),
    ("back", "Nút lùi", 39.8, 58., 16., 74., false),
];
pub const MX_ACTS: [(&str, &[(&str, &str)]); 5] = [
    ("Mặc định", &[("middle", "Nút giữa"), ("shift", "Đổi chế độ cuộn"), ("fwd", "Tiến"), ("back", "Lùi"), ("hscroll", "Cuộn ngang"), ("vdesk", "Cử chỉ · màn hình ảo")]),
    ("Sửa", &[("undo", "Hoàn tác"), ("redo", "Làm lại"), ("copy", "Sao chép"), ("paste", "Dán")]),
    ("Theo app", &[("pan", "Kéo khung nhìn (giữ + rê)"), ("brush", "Cỡ cọ"), ("timeline", "Cuộn timeline ngang"), ("tabs", "Chuyển tab"), ("zoom", "Phóng to / thu nhỏ")]),
    ("S.ynk", &[("snap", "Chụp màn hình (S.ynk)"), ("micmute", "Tắt tiếng mic"), ("media", "Phát / dừng nhạc")]),
    ("Khác", &[("none", "Không làm gì")]),
];
pub fn act_name(a: &str) -> &'static str {
    MX_ACTS.iter().flat_map(|g| g.1.iter()).find(|x| x.0 == a).map(|x| x.1).unwrap_or("—")
}

/// (khoá, tên, chữ ngắn, màu, nhóm, đang mở)
pub const MX_APPS: &[(&str, &str, &str, &str, &str, bool)] = &[
    ("browser", "Trình duyệt mặc định", "W", "#B8EE8A", "Trình duyệt", true),
    ("ps", "Adobe Photoshop", "Ps", "#31a8ff", "Thiết kế", true),
    ("pr", "Adobe Premiere Pro", "Pr", "#9999ff", "Video & âm thanh", true),
    ("ai", "Adobe Illustrator", "Ai", "#ff9a00", "Thiết kế", false),
    ("ae", "Adobe After Effects", "Ae", "#d291ff", "Video & âm thanh", false),
    ("id", "Adobe InDesign", "Id", "#ff3366", "Thiết kế", false),
    ("lr", "Adobe Lightroom Classic", "Lr", "#31a8ff", "Thiết kế", false),
    ("me", "Adobe Media Encoder", "Me", "#9999ff", "Video & âm thanh", false),
    ("au", "Adobe Audition", "Au", "#00e4bb", "Video & âm thanh", false),
    ("figma", "Figma", "F", "#a259ff", "Thiết kế", true),
    ("blender", "Blender", "B", "#ea7600", "Thiết kế", false),
    ("c4d", "Cinema 4D", "C4", "#3b6fe0", "Thiết kế", false),
    ("canva", "Canva", "Ca", "#00c4cc", "Thiết kế", false),
    ("resolve", "DaVinci Resolve", "Dv", "#e8603c", "Video & âm thanh", false),
    ("capcut", "CapCut", "Cc", "#e6e6e6", "Video & âm thanh", false),
    ("obs", "OBS Studio", "O", "#9aa0b4", "Video & âm thanh", false),
    ("vlc", "VLC", "V", "#ff8800", "Video & âm thanh", false),
    ("spotify", "Spotify", "S", "#1ed760", "Video & âm thanh", true),
    ("edge", "Microsoft Edge", "E", "#2fc2e0", "Trình duyệt", false),
    ("chrome", "Google Chrome", "C", "#f4c20d", "Trình duyệt", true),
    ("coccoc", "Cốc Cốc", "Cc", "#3fb94e", "Trình duyệt", false),
    ("firefox", "Firefox", "Ff", "#ff7139", "Trình duyệt", false),
    ("arc", "Arc", "A", "#ff5c8a", "Trình duyệt", false),
    ("vscode", "Visual Studio Code", "VS", "#3ca5f0", "Code", true),
    ("cursor", "Cursor", "Cu", "#d6d6d6", "Code", false),
    ("claude", "Claude", "Cl", "#d97757", "Code", true),
    ("terminal", "Windows Terminal", ">_", "#9aa0b4", "Code", false),
    ("word", "Microsoft Word", "W", "#2b7cd3", "Văn phòng", false),
    ("excel", "Microsoft Excel", "X", "#21a366", "Văn phòng", false),
    ("ppt", "Microsoft PowerPoint", "P", "#d35230", "Văn phòng", false),
    ("notion", "Notion", "N", "#e6e6e6", "Văn phòng", false),
    ("obsidian", "Obsidian", "Ob", "#a88bfa", "Văn phòng", false),
    ("acrobat", "Adobe Acrobat", "Ac", "#ff4b4b", "Văn phòng", false),
    ("zalo", "Zalo", "Z", "#0a7cff", "Chat & họp", true),
    ("telegram", "Telegram", "Tg", "#2aabee", "Chat & họp", false),
    ("discord", "Discord", "D", "#5865f2", "Chat & họp", false),
    ("messenger", "Messenger", "M", "#a334fa", "Chat & họp", false),
    ("zoom", "Zoom", "Zm", "#2d8cff", "Chat & họp", false),
    ("teams", "Microsoft Teams", "T", "#7b83eb", "Chat & họp", false),
    ("steam", "Steam", "St", "#66c0f4", "Game & giải trí", false),
    ("df", "Delta Force", "DF", "#c8d400", "Game & giải trí", false),
    ("valorant", "VALORANT", "Va", "#ff4655", "Game & giải trí", false),
    ("explorer", "File Explorer", "Fe", "#f6c544", "Hệ thống", true),
    ("synk", "S.ynk", "S", "#5cfb78", "Hệ thống", true),
];
pub const MX_GROUPS: [&str; 8] = ["Thiết kế", "Video & âm thanh", "Trình duyệt", "Code", "Văn phòng", "Chat & họp", "Game & giải trí", "Hệ thống"];
pub fn app_info(k: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str, &'static str, bool)> {
    MX_APPS.iter().find(|a| a.0 == k)
}

pub type BtnMap = [String; 6]; // theo thứ tự MX_BTNS

fn map_of(v: [&str; 6]) -> BtnMap {
    v.map(|s| s.to_string())
}

#[derive(Clone)]
pub struct Mx {
    /// khoá app ("all" + các app có bộ nút riêng) → việc từng nút
    pub apps: Vec<String>,
    pub map: HashMap<String, BtnMap>,
    pub speed: i32,
    pub accel: bool,
    pub smart_shift: bool,
    pub shift_at: i32,
    pub natural: bool,
    pub smooth: bool,
    pub wheel_speed: i32,
    pub h_speed: i32,
    pub h_invert: bool,
    pub flow_on: bool,
    pub flow_ctrl: bool,
    pub flow_clip: bool,
    pub channels: [(&'static str, &'static str); 3],
}

impl Default for Mx {
    fn default() -> Self {
        let mut map = HashMap::new();
        // thứ tự: middle, shift, hscroll, fwd, gesture, back
        map.insert("all".into(), map_of(["middle", "shift", "hscroll", "fwd", "vdesk", "back"]));
        map.insert("ps".into(), map_of(["pan", "shift", "brush", "redo", "vdesk", "undo"]));
        map.insert("pr".into(), map_of(["pan", "shift", "timeline", "redo", "vdesk", "undo"]));
        map.insert("browser".into(), map_of(["middle", "shift", "tabs", "fwd", "vdesk", "back"]));
        Mx {
            apps: ["all", "browser", "ps", "pr"].map(String::from).to_vec(),
            map,
            speed: 50,
            accel: true,
            smart_shift: true,
            shift_at: 12,
            natural: false,
            smooth: true,
            wheel_speed: 50,
            h_speed: 50,
            h_invert: false,
            flow_on: false,
            flow_ctrl: false,
            flow_clip: true,
            channels: [("Máy này", "Bolt"), ("MacBook", "Bluetooth"), ("", "")],
        }
    }
}

#[derive(Clone)]
pub struct MouseM {
    /// các mức DPI đã lưu (đọc từ chuột; sửa/thêm/bớt ghi thật bằng `set_dpi_stages`)
    pub stages: Vec<u16>,
    /// id từng mức trong bộ nhớ chuột (1..5)
    pub stage_ids: Vec<u8>,
    pub stage_on: usize,
    pub seeded: bool,
    pub stages_on: bool,
    pub sleep_min: i32,
    pub low_power: i32,
}

pub struct Mau {
    pub mouse: MouseM,
    pub mic: Mic,
    pub dac: Dac,
    pub mx: Mx,
    pub ui: Ui,
}

/// Trạng thái giao diện (chip đang chọn, popup, giá trị đang kéo…)
pub struct Ui {
    pub scroll: ScrollHandle,
    pub sec: usize,
    /// giá trị đang kéo (khoá → số) — hiện thay giá trị thật cho tới khi thả
    pub live: HashMap<String, f32>,
    pub mx_app: String,
    pub mx_open: Option<usize>,
    pub mx_adding: bool,
    pub slot2: bool,
    pub eq_sel: usize,
    pub pg: usize,
    pub ab: bool,
    pub adv: bool,
    pub recent: Vec<String>,
    pub t0: std::time::Instant,
    pub ticker: bool,
    pub sim: bool,
    pub vol_show_until: Option<std::time::Instant>,
    pub pre_dpi_edit: Option<usize>,
    pub bat_hist: Vec<(std::time::Instant, u8)>,
    /// EQ đang kéo: (tần số, dB) từng điểm; chưa thả thì chưa vào bands
    pub eq_live: Option<Vec<(i32, f32)>>,
    pub eq_drag: Option<usize>,
}

impl Default for Mau {
    fn default() -> Self {
        Mau {
            mouse: MouseM { stages: vec![400, 800, 1600, 3200, 6400], stage_ids: vec![1, 2, 3, 4, 5], stage_on: 3, seeded: false, stages_on: true, sleep_min: 2, low_power: 30 },
            mic: Mic {
                rate: 2,
                hpf: false,
                adv_gain: false,
                radio: false,
                gate: false,
                dial_head: false,
                multi: true,
                monitor: 0,
                light: Light {
                    on: true,
                    brightness: 100,
                    effect: 5,
                    peak: true,
                    peak_color: "#ff3b30",
                    off_display: false,
                    color: "#44d62c".into(),
                    color2: "#00d1ff".into(),
                    speed: 3,
                    dir_r: true,
                    density: 3,
                    peak_db: -3,
                    vol_ind: true,
                    vol_color: "#ffffff",
                    off_muted: true,
                },
            },
            dac: Dac {
                eq_on: true,
                preamp: 0.,
                preset: "Phẳng".into(),
                bands: EQ_F.iter().map(|&f| (f, 0., 0.75, "PK")).collect(),
                led: true,
                gain_high: true,
                mode_h: true,
                balance: 0,
                mic_offset: 0,
                listen: false,
                filter: 0,
                stream: (2, false, 96., 24),
                loud: false,
                loud_lv: 1,
                enc: false,
            },
            mx: Mx::default(),
            ui: Ui {
                scroll: ScrollHandle::new(),
                sec: 0,
                live: HashMap::new(),
                mx_app: "all".into(),
                mx_open: None,
                mx_adding: false,
                slot2: false,
                eq_sel: usize::MAX,
                pg: 3, // nhóm "Cơ bản" chứa mẫu Phẳng mặc định
                ab: false,
                adv: false,
                recent: Vec::new(),
                t0: std::time::Instant::now(),
                ticker: false,
                sim: false,
                vol_show_until: None,
                pre_dpi_edit: None,
                bat_hist: Vec::new(),
                eq_live: None,
                eq_drag: None,
            },
        }
    }
}
