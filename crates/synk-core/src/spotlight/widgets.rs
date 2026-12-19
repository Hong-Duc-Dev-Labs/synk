//! Widget hệ thống dưới ô tìm kiếm Spotlight ("máy bạn lúc này"):
//! bộ cơ bản CPU / RAM / ổ trống / Top CPU / Top bộ nhớ + widget phụ (giờ, pin, mạng, GPU, nhiệt, uptime,
//! Bluetooth, ổ ngoài) + widget tùy biến do người dùng định nghĩa (lệnh PowerShell / cmd chạy theo chu kỳ).
//! Cấu hình lưu trong file cài đặt hiện có (`chup.txt`, khoá `spot_widgets`).
//! Số liệu tái dùng bộ đo sẵn có: `metrics`, `procs`, `drives`, `bluetooth`.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};

use crate::settings;

/// id các widget bật sẵn mặc định — hàng cơ bản gọn gàng.
pub const BASIC: &[&str] = &["cpu", "ram", "disk", "top_cpu", "top_mem"];

/// (id, tên tiếng Việt, mô tả) của widget có sẵn.
pub const BUILTINS: &[(&str, &str, &str)] = &[
    ("cpu", "CPU", "% sử dụng CPU"),
    ("ram", "Bộ nhớ", "RAM đang dùng (khớp Task Manager)"),
    ("disk", "Ổ đĩa trống", "Dung lượng trống ổ hệ thống"),
    ("top_cpu", "Top CPU", "3 tiến trình dùng CPU nhiều nhất"),
    ("top_mem", "Top bộ nhớ", "3 tiến trình dùng RAM nhiều nhất"),
    ("clock", "Giờ & ngày", "Đồng hồ và ngày tháng"),
    ("battery", "Pin", "Pin laptop và trạng thái sạc"),
    ("net", "Mạng", "Tốc độ mạng và tên card"),
    ("gpu", "GPU", "% sử dụng GPU"),
    ("temp", "Nhiệt độ", "Nhiệt CPU / SSD (nếu máy đo được)"),
    ("uptime", "Uptime", "Thời gian máy đã chạy"),
    ("bt", "Pin Bluetooth", "Pin thiết bị Bluetooth đang kết nối"),
    ("drives", "Ổ ngoài", "Ổ USB đang cắm và dung lượng trống"),
];

/// Các mốc chu kỳ cho widget tùy biến (giây).
pub const INTERVALS: &[u64] = &[5, 15, 30, 60, 300, 900];

fn default_true() -> bool {
    true
}

fn default_interval() -> u64 {
    30
}

fn default_shell() -> String {
    "powershell".into()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct WidgetItem {
    pub id: String,
    #[serde(default)]
    pub on: bool,
    /// widget tùy biến: tên hiển thị
    #[serde(default)]
    pub name: String,
    /// widget tùy biến: lệnh / script
    #[serde(default)]
    pub cmd: String,
    /// "powershell" (mặc định) hoặc "cmd"
    #[serde(default = "default_shell")]
    pub shell: String,
    /// chu kỳ chạy (giây)
    #[serde(default = "default_interval")]
    pub secs: u64,
}

impl WidgetItem {
    pub fn is_custom(&self) -> bool {
        self.id.starts_with("custom-") || !self.cmd.is_empty()
    }

    pub fn label(&self) -> String {
        if self.is_custom() {
            return if self.name.trim().is_empty() { "Widget tùy biến".into() } else { self.name.trim().to_string() };
        }
        BUILTINS.iter().find(|b| b.0 == self.id).map(|b| b.1.to_string()).unwrap_or_else(|| self.id.clone())
    }

    pub fn desc(&self) -> String {
        if self.is_custom() {
            let sh = if self.shell == "cmd" { "cmd" } else { "PowerShell" };
            return format!("{sh} · mỗi {} · {} · {}", fmt_interval(self.secs), trunc(&self.cmd, 48), "dòng đầu kết quả");
        }
        BUILTINS.iter().find(|b| b.0 == self.id).map(|b| b.2.to_string()).unwrap_or_default()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SpotWidgetsCfg {
    /// bật/tắt cả hàng widget dưới ô tìm kiếm
    #[serde(default = "default_true")]
    pub bar: bool,
    #[serde(default)]
    pub items: Vec<WidgetItem>,
}

impl Default for SpotWidgetsCfg {
    fn default() -> Self {
        Self {
            bar: true,
            items: BUILTINS
                .iter()
                .map(|(id, _, _)| WidgetItem { id: (*id).to_string(), on: BASIC.contains(id), name: String::new(), cmd: String::new(), shell: default_shell(), secs: default_interval() })
                .collect(),
        }
    }
}

static CFG_CACHE: LazyLock<Mutex<Option<(Option<SystemTime>, u64, SpotWidgetsCfg)>>> = LazyLock::new(|| Mutex::new(None));

fn settings_meta() -> (Option<SystemTime>, u64) {
    match std::fs::metadata(settings::settings_file()) {
        Ok(m) => (m.modified().ok(), m.len()),
        Err(_) => (None, 0),
    }
}

/// Parse chịu lỗi: đọc `bar` và từng item riêng; item hỏng bị bỏ thay vì mất cả cấu hình.
/// Trả `(cfg, có mục bị bỏ/thiếu)`; `None` = không phải JSON object hợp lệ.
fn parse_cfg_lenient(s: &str) -> Option<(SpotWidgetsCfg, bool)> {
    let v: serde_json::Value = serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()?;
    let obj = v.as_object()?;
    let bad_bar = obj.get("bar").is_some_and(|b| !b.is_boolean());
    let bar = obj.get("bar").and_then(|b| b.as_bool()).unwrap_or(true);
    let mut items = Vec::new();
    let mut dropped = bad_bar;
    if let Some(arr) = obj.get("items").and_then(|x| x.as_array()) {
        for it in arr {
            match serde_json::from_value::<WidgetItem>(it.clone()) {
                Ok(w) => items.push(w),
                Err(_) => dropped = true,
            }
        }
    } else if obj.contains_key("items") {
        dropped = true;
    }
    Some((SpotWidgetsCfg { bar, items }, dropped))
}

impl SpotWidgetsCfg {
    /// Nạp từ file cài đặt (cache theo mtime+kích thước nên vẽ lại 30 fps không đọc file), bổ sung widget thiếu, bỏ mục rác.
    pub fn load() -> Self {
        let meta = settings_meta();
        if let Some((m, len, cfg)) = CFG_CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            if *m == meta.0 && *len == meta.1 {
                return cfg.clone();
            }
        }
        let raw = settings::setting("spot_widgets");
        let mut cfg = match raw.as_deref() {
            Some(s) => match parse_cfg_lenient(s) {
                Some((c, partial)) => {
                    if partial {
                        backup_raw(s);
                    }
                    c
                }
                None => {
                    // JSON hỏng: giữ bản gốc vào file sao lưu thay vì âm thầm mất widget tự định nghĩa
                    backup_raw(s);
                    SpotWidgetsCfg::default()
                }
            },
            None => SpotWidgetsCfg::default(),
        };
        cfg.reconcile();
        *CFG_CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((meta.0, meta.1, cfg.clone()));
        cfg
    }

    pub fn save(&self) -> String {
        // file đang hỏng / mất mục (người dùng sửa tay) → sao lưu bản cũ trước khi ghi đè
        if let Some(old) = settings::setting("spot_widgets") {
            if parse_cfg_lenient(&old).is_none_or(|(_, partial)| partial) {
                backup_raw(&old);
            }
        }
        let s = serde_json::to_string(self).unwrap_or_default();
        settings::set_setting("spot_widgets", &s);
        *CFG_CACHE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        s
    }

    pub fn reconcile(&mut self) {
        let mut seen: HashSet<String> = HashSet::new();
        let mut out: Vec<WidgetItem> = Vec::new();
        for mut it in self.items.drain(..) {
            if it.id.trim().is_empty() || !seen.insert(it.id.clone()) {
                continue;
            }
            let known = BUILTINS.iter().any(|b| b.0 == it.id);
            if !known && !it.is_custom() {
                continue;
            }
            if it.is_custom() {
                it.secs = it.secs.clamp(5, 86_400);
                if it.shell != "cmd" {
                    it.shell = "powershell".into();
                }
            }
            out.push(it);
        }
        let defaults = SpotWidgetsCfg::default();
        for d in defaults.items {
            if !seen.contains(&d.id) {
                out.push(d);
            }
        }
        self.items = out;
    }
}

static LAST_BACKUP: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));

fn backup_path() -> PathBuf {
    let stamp: String = crate::cleanup::chrono_now().chars().map(|c| if c == ':' { '-' } else if c == ' ' { '_' } else { c }).collect();
    settings::settings_file().with_file_name(format!("spot-widgets-backup-{stamp}.json"))
}

fn backup_raw(raw: &str) {
    let mut g = LAST_BACKUP.lock().unwrap_or_else(|e| e.into_inner());
    if g.as_deref() == Some(raw) {
        return;
    }
    *g = Some(raw.to_string());
    let _ = std::fs::write(backup_path(), raw);
}

pub fn fmt_interval(secs: u64) -> String {
    if secs < 60 {
        format!("{secs} giây")
    } else if secs < 3600 {
        format!("{} phút", secs / 60)
    } else {
        format!("{} giờ", secs / 3600)
    }
}

/// Dòng đầu tiên có nội dung (bỏ dòng trắng, cắt gọn độ dài).
pub fn first_line(s: &str, max_chars: usize) -> String {
    let line = s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    line.chars().take(max_chars).collect()
}

fn trunc(s: &str, max_chars: usize) -> String {
    let one: String = s.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect();
    if one.chars().count() <= max_chars {
        one
    } else {
        let mut t: String = one.chars().take(max_chars.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

/// GB dạng thập phân nhẹ, đơn vị GiB (Windows hiển thị "GB" theo 1024³).
pub fn fmt_gb(bytes: u64) -> String {
    let g = bytes as f64 / 1024.0 / 1024.0 / 1024.0;
    if g >= 100.0 {
        format!("{g:.0} GB")
    } else {
        format!("{g:.1} GB")
    }
}

pub fn fmt_pct(v: f32) -> String {
    if v >= 10.0 {
        format!("{v:.0}%")
    } else {
        format!("{v:.1}%")
    }
}

pub fn fmt_mb(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        fmt_gb(bytes)
    } else {
        format!("{} MB", bytes / 1024 / 1024)
    }
}

pub fn fmt_speed(bits_per_sec: f64) -> String {
    let mb = bits_per_sec / 1e6;
    if mb >= 100.0 {
        format!("{mb:.0} Mb/s")
    } else if mb >= 1.0 {
        format!("{mb:.1} Mb/s")
    } else {
        format!("{:.0} Kb/s", bits_per_sec / 1e3)
    }
}

pub fn fmt_uptime(secs: u64) -> String {
    let d = secs / 86_400;
    let h = secs % 86_400 / 3600;
    let m = secs % 3600 / 60;
    if d > 0 {
        format!("{d} ngày {h} giờ")
    } else if h > 0 {
        format!("{h} giờ {m} phút")
    } else {
        format!("{m} phút")
    }
}

#[derive(Clone, Debug, Default)]
pub struct ProcInfo {
    pub name: String,
    pub cpu: f32,
    pub ram: u64,
}

#[derive(Clone, Debug, Default)]
pub struct CustomOut {
    pub text: String,
    /// true = lỗi (chạy không được / hết giờ / lệnh trả lỗi)
    pub err: bool,
    pub running: bool,
}

/// Ảnh chụp số liệu cho hàng widget (tạo ở luồng nền ~1 s/lần khi Spotlight mở).
#[derive(Clone, Debug, Default)]
pub struct WidgetData {
    pub cpu: f32,
    pub ram_used: u64,
    pub ram_total: u64,
    pub disk_free: u64,
    pub disk_total: u64,
    pub disk_letter: char,
    pub top_cpu: Vec<ProcInfo>,
    pub top_mem: Vec<ProcInfo>,
    pub time: String,
    pub date: String,
    /// (phần trăm pin, đang sạc, đã cắm sạc); None = không có pin
    pub battery: Option<(u8, bool, bool)>,
    pub net_down: f64,
    pub net_up: f64,
    pub net_name: String,
    pub gpu: Option<u32>,
    pub cpu_temp: Option<f32>,
    pub ssd_temp: Option<f32>,
    pub uptime_secs: u64,
    /// (tên thiết bị, pin %)
    pub bt: Vec<(String, Option<u8>)>,
    /// (chữ cái ổ, trống, tổng)
    pub ext_drives: Vec<(char, u64, u64)>,
    pub custom: HashMap<String, CustomOut>,
    pub has_metrics: bool,
}

impl WidgetData {
    pub fn any_enabled(cfg: &SpotWidgetsCfg) -> bool {
        cfg.bar && cfg.items.iter().any(|it| it.on)
    }
}

struct Slot {
    running: bool,
    text: String,
    err: bool,
    last: Option<Instant>,
    /// thế hệ lượt chạy: kết quả của lượt cũ không được ghi vào slot sau khi đóng/mở lại
    gen: u64,
}

static CUSTOM: LazyLock<Mutex<HashMap<String, Slot>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static CUSTOM_GEN: AtomicU64 = AtomicU64::new(1);
static SPOT_ACTIVE: AtomicBool = AtomicBool::new(false);

fn next_gen() -> u64 {
    CUSTOM_GEN.fetch_add(1, Ordering::SeqCst)
}

fn lock_custom() -> MutexGuard<'static, HashMap<String, Slot>> {
    CUSTOM.lock().unwrap_or_else(|e| e.into_inner())
}

/// Bật/tắt trạng thái Spotlight đang mở: đóng thì vô hiệu kết quả cũ để luồng nền không ghi đè hay chạy tiếp.
pub fn set_active(on: bool) {
    SPOT_ACTIVE.store(on, Ordering::SeqCst);
    if !on {
        invalidate_custom();
    }
}

fn invalidate_slots(map: &mut HashMap<String, Slot>) {
    for slot in map.values_mut() {
        slot.text.clear();
        slot.err = false;
        slot.last = None;
        slot.gen = next_gen();
    }
}

fn complete_slot(map: &mut HashMap<String, Slot>, id: &str, gen: u64, r: Result<String, String>) {
    let Some(s) = map.get_mut(id) else { return };
    if s.gen != gen {
        // kết quả của lượt cũ (trước khi đóng/mở lại): bỏ, nhưng nhả running để lượt mới chạy
        s.running = false;
        return;
    }
    s.running = false;
    match r {
        Ok(t) => {
            s.text = t;
            s.err = false;
        }
        Err(e) => {
            s.text = e;
            s.err = true;
        }
    }
}

const CUSTOM_TIMEOUT: Duration = Duration::from_secs(8);

#[cfg(windows)]
struct Job(windows::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Job {
    /// Gắn tiến trình con vào Job Object có KILL_ON_JOB_CLOSE để không sót tiến trình mồ côi.
    fn attach(child: &std::process::Child) -> Option<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        unsafe {
            let h = CreateJobObjectW(None, PCWSTR::null()).ok()?;
            let job = Job(h);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .ok()?;
            AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle() as _)).ok()?;
            Some(job)
        }
    }

    fn terminate(&self) {
        unsafe {
            let _ = windows::Win32::System::JobObjects::TerminateJobObject(self.0, 1);
        }
    }
}

#[cfg(windows)]
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(windows)]
fn oem_decode(bytes: &[u8]) -> String {
    unsafe {
        use windows::Win32::Globalization::{GetOEMCP, MultiByteToWideChar, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};
        let cp = GetOEMCP();
        let flags = MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0);
        let n = MultiByteToWideChar(cp, flags, bytes, None);
        if n > 0 {
            let mut w = vec![0u16; n as usize];
            let got = MultiByteToWideChar(cp, flags, bytes, Some(&mut w));
            if got > 0 {
                w.truncate(got as usize);
                return crate::util::from_wide(&w);
            }
        }
    }
    String::from_utf8_lossy(bytes).to_string()
}

/// Giải mã output: ưu tiên prefix UTF-8 hợp lệ (không bỏ cả dòng đầu vì phần sau lỗi/cắt 64 KB),
/// hết prefix mới thử codepage OEM.
fn decode_output(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(e) => {
            let valid = e.valid_up_to();
            let prefix = &bytes[..valid];
            // prefix có ký tự UTF-8 nhiều byte, hoặc chỉ thiếu phần cuối: giữ prefix thay vì coi cả chuỗi là OEM
            if prefix.iter().any(|b| *b >= 0x80) || e.error_len().is_none() {
                if let Ok(s) = std::str::from_utf8(prefix) {
                    return s.to_string();
                }
            }
            #[cfg(windows)]
            {
                oem_decode(bytes)
            }
            #[cfg(not(windows))]
            {
                String::from_utf8_lossy(bytes).to_string()
            }
        }
    }
}

fn read_capped(mut pipe: impl Read) -> Vec<u8> {
    const CAP: usize = 64 * 1024;
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match pipe.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if out.len() < CAP {
                    let take = (CAP - out.len()).min(n);
                    out.extend_from_slice(&buf[..take]);
                }
            }
        }
    }
    out
}

fn shell_command(shell: &str, cmd: &str) -> std::process::Command {
    use std::process::Command;
    let mut c = if shell == "cmd" {
        let mut c = Command::new("cmd");
        // raw_arg: giữ nguyên dấu " trong lệnh người dùng; /S bỏ cặp ngoặc ngoài cùng; chcp 65001 để tiếng Việt ra UTF-8
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.raw_arg(format!("/D /S /C \"chcp 65001>nul & {cmd}\""));
        }
        #[cfg(not(windows))]
        {
            c.args(["/C", cmd]);
        }
        c
    } else {
        let mut c = Command::new("powershell");
        // script qua biến môi trường để không phá `using`/`param` ở đầu script; UTF8 không BOM cho $OutputEncoding
        let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8;$OutputEncoding=New-Object System.Text.UTF8Encoding($false);$ProgressPreference='SilentlyContinue';& ([scriptblock]::Create($env:SYNK_WIDGET_CMD))";
        c.env("SYNK_WIDGET_CMD", cmd);
        c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]);
        c
    };
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW | CREATE_SUSPENDED: gắn Job Object xong mới resume để không lọt tiến trình ngoài job
        c.creation_flags(0x0800_0000 | 0x0000_0004);
    }
    c
}

#[cfg(windows)]
fn resume_child_threads(pid: u32) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32};
    use windows::Win32::System::Threading::{OpenThread, ResumeThread, THREAD_SUSPEND_RESUME};
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) else { return false };
        let mut te = THREADENTRY32 { dwSize: std::mem::size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut found = false;
        if Thread32First(snap, &mut te).is_ok() {
            loop {
                if te.th32OwnerProcessID == pid {
                    if let Ok(th) = OpenThread(THREAD_SUSPEND_RESUME, false, te.th32ThreadID) {
                        if ResumeThread(th) != u32::MAX {
                            found = true;
                        }
                        let _ = CloseHandle(th);
                    }
                }
                if Thread32Next(snap, &mut te).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}

/// chạy lệnh (không hiện cửa sổ console), giới hạn cả thời gian chạy lẫn đọc pipe, trả dòng đầu stdout.
fn run_cmd(shell: &str, cmd: &str, timeout: Duration) -> Result<String, String> {
    let mut c = shell_command(shell, cmd);
    let mut child = c.spawn().map_err(|e| format!("không chạy được: {e}"))?;
    #[cfg(windows)]
    let job = match Job::attach(&child) {
        Some(j) => {
            if !resume_child_threads(child.id()) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("không chạy được lệnh".into());
            }
            j
        }
        None => {
            let _ = child.kill();
            let _ = child.wait();
            return Err("không tạo được Job Object".into());
        }
    };
    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let (tx, rx) = mpsc::channel::<(bool, Vec<u8>)>();
    let tx_out = tx.clone();
    let tx_err = tx.clone();
    drop(tx);
    let t_out = std::thread::spawn(move || {
        let bytes = out_pipe.take().map(read_capped).unwrap_or_default();
        let _ = tx_out.send((true, bytes));
    });
    let t_err = std::thread::spawn(move || {
        let bytes = err_pipe.take().map(read_capped).unwrap_or_default();
        let _ = tx_err.send((false, bytes));
    });

    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    let mut wait_err: Option<String> = None;
    let mut status = None;
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                status = Some(st);
                break;
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            Err(e) => {
                wait_err = Some(e.to_string());
                break;
            }
        }
    }
    // Kết thúc shell (hoặc quá giờ) thì dọn cả cây tiến trình để pipe được đóng, tránh treo đọc
    #[cfg(windows)]
    job.terminate();
    if timed_out || wait_err.is_some() {
        let _ = child.kill();
        let _ = child.wait();
    }

    // Đọc output có hạn chót: tiến trình con cầm pipe (vd start /b, adb) không làm widget kẹt "Đang chạy…"
    let drain = if timed_out { Duration::from_millis(150) } else { Duration::from_millis(500) };
    let drain_end = Instant::now() + drain;
    let mut out_bytes = Vec::new();
    let mut err_bytes = Vec::new();
    let mut got = 0;
    while got < 2 {
        let rem = drain_end.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            break;
        }
        match rx.recv_timeout(rem) {
            Ok((is_out, b)) => {
                if is_out {
                    out_bytes = b;
                } else {
                    err_bytes = b;
                }
                got += 1;
            }
            Err(_) => break,
        }
    }
    // thread đọc vẫn kẹt (nếu Job không gắn được) thì bỏ mặc, không join vô hạn
    if got == 2 {
        let _ = t_out.join();
        let _ = t_err.join();
    }

    if let Some(e) = wait_err {
        return Err(e);
    }
    if timed_out {
        return Err("quá thời gian".into());
    }
    let st = status.ok_or_else(|| "không rõ trạng thái".to_string())?;
    let out = decode_output(&out_bytes);
    let err = decode_output(&err_bytes);
    let line = first_line(&out, 64);
    if st.success() {
        if line.is_empty() {
            return Err("không có kết quả".into());
        }
        return Ok(line);
    }
    let e = first_line(&err, 48);
    Err(if e.is_empty() { format!("lỗi mã {}", st.code().unwrap_or(-1)) } else { e })
}

/// Drop guard cho luồng chạy widget: panic hay lỗi gì cũng nhả `running` của đúng thế hệ.
struct RunGuard {
    id: String,
    gen: u64,
}

impl Drop for RunGuard {
    fn drop(&mut self) {
        let mut g = lock_custom();
        if let Some(s) = g.get_mut(&self.id) {
            if s.gen == self.gen {
                s.running = false;
            }
        }
    }
}

/// Chạy nền các widget tùy biến đến hạn và trả kết quả đã có (không chặn UI).
pub fn poll_custom(items: &[WidgetItem]) -> HashMap<String, CustomOut> {
    if !SPOT_ACTIVE.load(Ordering::SeqCst) {
        return items.iter().filter(|i| i.is_custom()).map(|i| (i.id.clone(), CustomOut::default())).collect();
    }
    let mut g = lock_custom();
    for it in items.iter().filter(|i| i.is_custom() && i.on && !i.cmd.trim().is_empty()) {
        let due = g.get(&it.id).is_none_or(|s| !s.running && s.last.is_none_or(|t| t.elapsed() >= Duration::from_secs(it.secs.max(1))));
        if due {
            let gen = next_gen();
            let slot = g.entry(it.id.clone()).or_insert_with(|| Slot { running: false, text: String::new(), err: false, last: None, gen });
            slot.running = true;
            slot.last = Some(Instant::now());
            slot.gen = gen;
            let (id, cmd, sh) = (it.id.clone(), it.cmd.trim().to_string(), it.shell.clone());
            let id_thread = id.clone();
            let spawned = std::thread::Builder::new().name("synk-spot-widget".into()).spawn(move || {
                let _guard = RunGuard { id: id_thread.clone(), gen };
                let r = run_cmd(&sh, &cmd, CUSTOM_TIMEOUT);
                complete_slot(&mut lock_custom(), &id_thread, gen, r);
            });
            if spawned.is_err() {
                complete_slot(&mut g, &id, gen, Err("không tạo được luồng".into()));
            }
        }
    }
    items
        .iter()
        .filter(|i| i.is_custom())
        .map(|i| {
            let out = g.get(&i.id).map(|s| CustomOut { text: if s.text.is_empty() && s.running { "Đang chạy…".into() } else { s.text.clone() }, err: s.err, running: s.running }).unwrap_or(CustomOut { text: "Đang chạy…".into(), err: false, running: true });
            (i.id.clone(), out)
        })
        .collect()
}

static BT_CACHE: LazyLock<Mutex<(Option<Instant>, Vec<(String, Option<u8>)>)>> = LazyLock::new(|| Mutex::new((None, Vec::new())));

fn bt_now() -> Vec<(String, Option<u8>)> {
    let mut g = BT_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if g.0.is_none_or(|t| t.elapsed() >= Duration::from_secs(10)) {
        // chỉ thiết bị đang kết nối thật (DevNode Started) và có pin
        let v = crate::bluetooth::list().into_iter().filter(|d| d.connected && d.battery.is_some()).take(3).map(|d| (d.name, d.battery)).collect();
        *g = (Some(Instant::now()), v);
    }
    g.1.clone()
}

fn battery_now() -> Option<(u8, bool, bool)> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    if s.BatteryFlag == 128 || s.BatteryFlag == 255 || s.BatteryLifePercent == 255 {
        return None;
    }
    let plugged = s.ACLineStatus == 1;
    let charging = (s.BatteryFlag & 8) != 0;
    Some((s.BatteryLifePercent, charging, plugged))
}

/// Xoá kết quả widget tùy biến khi đóng Spotlight để lần mở sau không hiện kết quả cũ như mới;
/// giữ `running` và tăng thế hệ để luồng cũ không ghi đè slot mới.
pub fn invalidate_custom() {
    let mut g = lock_custom();
    invalidate_slots(&mut g);
}

/// Ảnh chụp nhanh lúc mở Spotlight: bỏ phần đo nặng (danh sách tiến trình, Bluetooth, widget tùy biến)
/// để hàng widget có ngay CPU / RAM / ổ trống / giờ thay vì số 0 trong lần đo đầu.
pub fn collect_fast(cfg: &SpotWidgetsCfg) -> WidgetData {
    collect_inner(cfg, false)
}

/// Gom số liệu đầy đủ cho hàng widget (chạy ở luồng nền ~1 s/lần khi Spotlight mở). Chỉ đo thứ đang bật.
pub fn collect(cfg: &SpotWidgetsCfg) -> WidgetData {
    collect_inner(cfg, true)
}

fn collect_inner(cfg: &SpotWidgetsCfg, heavy: bool) -> WidgetData {
    let on: HashSet<&str> = cfg.items.iter().filter(|i| i.on).map(|i| i.id.as_str()).collect();
    let m = crate::metrics::latest();
    let mut d = WidgetData { has_metrics: m.is_some(), ram_total: crate::metrics::ram_total(), ..Default::default() };

    let now = crate::cleanup::chrono_now(); // "YYYY-MM-DD HH:MM:SS"
    if now.len() >= 19 {
        d.date = format!("{}/{}/{}", &now[8..10], &now[5..7], &now[0..4]);
        d.time = format!("{}:{}", &now[11..13], &now[14..16]);
    }

    if let Some(m) = m {
        d.cpu = m.cpu;
        d.ram_used = m.ram_used;
        d.net_down = m.net_down;
        d.net_up = m.net_up;
        d.net_name = m.net_name.clone();
        d.gpu = m.gpu.as_ref().map(|g| g.util);
        d.cpu_temp = m.cpu_temp;
        // widget "Nhiệt độ" dùng nhiệt SSD ổ hệ thống (Metrics.ssd_temp vẫn là ổ USB đang theo dõi)
        d.ssd_temp = m.sys_ssd_temp;
        if let Some(drv) = m.drives.iter().find(|x| x.system).or_else(|| m.drives.iter().find(|x| x.letter == 'C')) {
            d.disk_letter = drv.letter;
            d.disk_free = drv.free;
            d.disk_total = drv.total;
        }
        d.ext_drives = m.drives.iter().filter(|x| x.usb && x.total > 0).map(|x| (x.letter, x.free, x.total)).collect();
    }
    // dung lượng trống ổ hệ thống luôn lấy số mới (syscall rẻ) thay vì chờ metrics làm mới 60 giây
    let letter = if d.disk_letter == '\0' {
        std::env::var("SystemDrive").ok().and_then(|s| s.chars().next()).unwrap_or('C').to_ascii_uppercase()
    } else {
        d.disk_letter
    };
    if let Some((free, total)) = crate::drives::free(letter) {
        d.disk_letter = letter.to_ascii_uppercase();
        d.disk_free = free;
        d.disk_total = total;
    }

    if heavy && (on.contains("top_cpu") || on.contains("top_mem")) {
        let apps = crate::procs::snapshot_all().apps;
        let mut all: Vec<ProcInfo> = apps.iter().map(|a| ProcInfo { name: a.name.clone(), cpu: a.cpu, ram: a.ram }).collect();
        all.sort_by(|a, b| b.ram.cmp(&a.ram));
        d.top_mem = all.iter().take(3).cloned().collect();
        if on.contains("top_cpu") {
            all.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
            d.top_cpu = all.into_iter().filter(|p| p.cpu > 0.05).take(3).collect();
        }
    }
    if on.contains("battery") {
        d.battery = battery_now();
    }
    if on.contains("uptime") {
        d.uptime_secs = sysinfo::System::uptime();
    }
    if heavy && on.contains("bt") {
        d.bt = bt_now();
    }
    if heavy && cfg.items.iter().any(|i| i.is_custom() && i.on) {
        d.custom = poll_custom(&cfg.items);
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_keep_only_basic_widgets_on_and_include_every_builtin() {
        let c = SpotWidgetsCfg::default();
        assert!(c.bar);
        for (id, _, _) in BUILTINS {
            let it = c.items.iter().find(|i| i.id == *id).unwrap_or_else(|| panic!("thiếu widget {id}"));
            assert_eq!(it.on, BASIC.contains(id), "mặc định chỉ bật bộ cơ bản ({id})");
        }
        assert_eq!(c.items.iter().filter(|i| i.on).count(), BASIC.len());
    }

    #[test]
    fn reconcile_keeps_custom_order_and_appends_missing_builtins() {
        let mut c = SpotWidgetsCfg {
            bar: false,
            items: vec![
                WidgetItem { id: "clock".into(), on: true, ..WidgetItem { id: String::new(), on: false, name: String::new(), cmd: String::new(), shell: default_shell(), secs: 30 } },
                WidgetItem { id: "custom-1".into(), on: true, name: "Server".into(), cmd: "echo ok".into(), shell: "cmd".into(), secs: 10 },
                WidgetItem { id: "bogus".into(), on: true, ..WidgetItem { id: String::new(), on: false, name: String::new(), cmd: String::new(), shell: default_shell(), secs: 30 } },
                WidgetItem { id: "clock".into(), on: false, ..WidgetItem { id: String::new(), on: false, name: String::new(), cmd: String::new(), shell: default_shell(), secs: 30 } },
            ],
        };
        c.reconcile();
        assert!(!c.bar);
        assert_eq!(c.items[0].id, "clock");
        assert!(c.items[0].on);
        assert_eq!(c.items[1].id, "custom-1");
        assert!(c.items[1].is_custom());
        assert!(!c.items.iter().any(|i| i.id == "bogus"), "bỏ mục lạ không phải widget có sẵn");
        assert_eq!(c.items.iter().filter(|i| i.id == "clock").count(), 1, "khử trùng id");
        assert!(c.items.iter().any(|i| i.id == "cpu" && i.on), "widget cơ bản còn thiếu được thêm lại (bật mặc định)");
        assert!(c.items.iter().any(|i| i.id == "gpu" && !i.on), "widget phụ còn thiếu được thêm lại (tắt mặc định)");
    }

    #[test]
    fn custom_item_needs_non_empty_cmd_to_count_as_custom() {
        let c = SpotWidgetsCfg::default();
        assert!(!c.items[0].is_custom());
        assert_eq!(c.items[0].label(), "CPU");
        let w = WidgetItem { id: "custom-x".into(), on: true, name: "  Thời tiết  ".into(), cmd: "curl".into(), shell: "cmd".into(), secs: 15 };
        assert!(w.is_custom());
        assert_eq!(w.label(), "Thời tiết");
        assert!(w.desc().contains("mỗi 15 giây"));
    }

    #[test]
    fn first_line_skips_blank_and_truncates() {
        assert_eq!(first_line("\n  \n  xin chào \n dòng 2", 64), "xin chào");
        assert_eq!(first_line("abcdefgh", 5), "abcde");
        assert_eq!(first_line("\n\n", 10), "");
    }

    #[test]
    fn custom_cmd_returns_first_line_and_times_out() {
        assert_eq!(run_cmd("cmd", "echo xin chao& echo dong hai", Duration::from_secs(5)).unwrap(), "xin chao");
        let e = run_cmd("cmd", "ping -n 6 127.0.0.1 >nul", Duration::from_millis(250)).unwrap_err();
        assert_eq!(e, "quá thời gian");
    }

    #[test]
    fn custom_cmd_keeps_quotes_and_reads_vietnamese_from_both_shells() {
        assert_eq!(run_cmd("cmd", r#"echo "xin chao""#, Duration::from_secs(8)).unwrap(), "\"xin chao\"");
        assert_eq!(run_cmd("cmd", "echo Xin chào", Duration::from_secs(8)).unwrap(), "Xin chào");
        assert_eq!(run_cmd("powershell", "Write-Output 'Xin chào'", Duration::from_secs(15)).unwrap(), "Xin chào");
        // script bắt đầu bằng param/using vẫn chạy vì truyền qua biến môi trường
        assert_eq!(run_cmd("powershell", "param([string]$x='ok') Write-Output \"Xin chào $x\"", Duration::from_secs(15)).unwrap(), "Xin chào ok");
    }

    #[test]
    fn custom_cmd_child_holding_pipe_does_not_hang() {
        let t = Instant::now();
        let out = run_cmd("cmd", r#"start /b powershell -NoProfile -Command "Start-Sleep 20" & echo done"#, Duration::from_secs(5));
        assert_eq!(out.unwrap(), "done");
        assert!(t.elapsed() < Duration::from_secs(4), "phải dọn cây tiến trình và trả về nhanh, mất {:?}", t.elapsed());
    }

    #[test]
    fn decode_output_keeps_valid_utf8_prefix_before_bad_bytes() {
        let mut b = "Xin chào".as_bytes().to_vec();
        b.extend_from_slice(&[0xff, 0xfe]);
        assert_eq!(decode_output(&b), "Xin chào");
        assert_eq!(decode_output("trọn vẹn".as_bytes()), "trọn vẹn");
    }

    #[test]
    fn lenient_cfg_keeps_good_items_when_one_is_broken() {
        let raw = r#"{"bar":true,"items":[{"id":"clock","on":true},{"id":"custom-1","on":true,"name":"A","cmd":"echo ok","shell":"cmd","secs":10},{"broken":123}]}"#;
        let (cfg, partial) = parse_cfg_lenient(raw).expect("JSON object hợp lệ");
        assert!(partial, "phải báo có mục hỏng để sao lưu");
        assert_eq!(cfg.items.len(), 2);
        assert_eq!(cfg.items[0].id, "clock");
        assert_eq!(cfg.items[1].id, "custom-1");
        assert!(parse_cfg_lenient("không phải json").is_none());
    }

    #[test]
    fn widget_slot_generation_drops_stale_results_and_keeps_running() {
        let mut m: HashMap<String, Slot> = HashMap::new();
        let g1 = next_gen();
        m.insert("custom-1".into(), Slot { running: true, text: String::new(), err: false, last: None, gen: g1 });
        complete_slot(&mut m, "custom-1", g1, Ok("lượt 1".into()));
        assert_eq!(m["custom-1"].text, "lượt 1");
        assert!(!m["custom-1"].running);

        // lượt 2 đang chạy → đóng Spotlight: xoá text/err/last, tăng thế hệ, giữ running
        let g2 = next_gen();
        let s = m.get_mut("custom-1").unwrap();
        s.running = true;
        s.gen = g2;
        s.text = "cũ".into();
        s.err = true;
        invalidate_slots(&mut m);
        let s = &m["custom-1"];
        assert!(s.text.is_empty() && !s.err && s.last.is_none(), "invalidate chỉ xoá kết quả hiển thị");
        assert!(s.running, "giữ running để không chạy trùng lệnh");
        assert_ne!(s.gen, g2);

        // kết quả lượt cũ về muộn: bỏ, không ghi vào slot, nhả running để lượt mới chạy
        complete_slot(&mut m, "custom-1", g2, Ok("kết quả cũ".into()));
        let s = &m["custom-1"];
        assert!(s.text.is_empty(), "kết quả cũ không được ghi đè slot mới");
        assert!(!s.running);

        // lượt mới ghi bình thường
        let g3 = next_gen();
        let s = m.get_mut("custom-1").unwrap();
        s.running = true;
        s.gen = g3;
        complete_slot(&mut m, "custom-1", g3, Ok("mới".into()));
        assert_eq!(m["custom-1"].text, "mới");
        assert!(!m["custom-1"].running);
    }

    #[test]
    fn reconcile_clamps_manual_interval_to_five_seconds() {
        let mut c = SpotWidgetsCfg {
            bar: true,
            items: vec![WidgetItem { id: "custom-1".into(), on: true, name: "A".into(), cmd: "echo ok".into(), shell: "cmd".into(), secs: 1 }],
        };
        c.reconcile();
        assert_eq!(c.items[0].secs, 5);
    }

    #[test]
    fn format_helpers_are_readable() {
        assert_eq!(fmt_gb(8 * 1024 * 1024 * 1024), "8.0 GB");
        assert_eq!(fmt_gb(200 * 1024 * 1024 * 1024), "200 GB");
        assert_eq!(fmt_mb(512 * 1024 * 1024), "512 MB");
        assert_eq!(fmt_speed(12.3e6), "12.3 Mb/s");
        assert_eq!(fmt_uptime(2 * 86400 + 3 * 3600), "2 ngày 3 giờ");
        assert_eq!(fmt_interval(300), "5 phút");
        assert_eq!(fmt_pct(22.8), "23%");
        assert_eq!(fmt_pct(0.5), "0.5%");
    }
}
