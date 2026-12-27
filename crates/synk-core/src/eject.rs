//! Giai đoạn 3 — lõi tháo ổ. Rust giữ trạng thái duy nhất (cửa sổ chính + khay cùng nhận event `eject`).
//! Tháo: flush → khoá volume (thử lại) → gỡ volume → CM_Request_Device_EjectW (đọc lý do từ chối).
//! Kết nối lại: CM_Setup_DevNode / quét lại cổng → chờ ổ hiện lại → kiểm tra cờ lỗi.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use windows::Win32::Devices::DeviceAndDriverInstallation::{CM_Request_Device_EjectW, CR_SUCCESS, PNP_VETO_TYPE};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Storage::FileSystem::FlushFileBuffers;
use windows::Win32::System::Ioctl::{FSCTL_DISMOUNT_VOLUME, FSCTL_IS_VOLUME_DIRTY, FSCTL_LOCK_VOLUME, IOCTL_STORAGE_MEDIA_REMOVAL};

use crate::blockers::{self, Holder};
use crate::closeapp;
use crate::devices::*;
use crate::drives;
use crate::util::*;

/// Đang tháo / kết nối lại: luồng số liệu không được mở ổ (handle của chính mình cũng chặn khoá volume).
pub static PAUSE: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Clone)]
pub struct Step {
    pub t: String,
    /// "" chờ · run · ok · err
    pub st: &'static str,
}

#[derive(Serialize, Clone)]
pub struct Blk {
    #[serde(flatten)]
    pub h: Holder,
    pub closing: bool,
    /// đóng lịch sự không được (quá 8 s hoặc app không có cửa sổ) → hiện nút Buộc tắt
    pub stuck: bool,
    pub msg: String,
}

#[derive(Serialize, Clone)]
pub struct State {
    /// live · ejecting · done · reconnecting
    pub phase: &'static str,
    pub letter: Option<char>,
    pub name: String,
    pub steps: Vec<Step>,
    pub steps_show: bool,
    pub note: String,
    pub blockers: Vec<Blk>,
    pub scanning: bool,
    pub scanned: bool,
    /// số tiến trình không xem được (SYSTEM/dịch vụ) — cần admin
    pub denied: usize,
    pub scan_ms: u64,
    /// S.ynk.exe đang chạy từ chính ổ này → tự chặn mình
    pub self_on_drive: bool,
    pub dev_id: String,
    pub serial: String,
    /// tăng mỗi lần bị chặn để giao diện lắc nút trượt
    pub blocked: u32,
    /// đang chạy "Đóng tất cả"
    pub closing_all: bool,
    /// 09/12: đang "dọn & tháo" (trượt khi còn app giữ ổ)
    pub cleaning: bool,
    /// 09/12: tên các tiến trình S.ynk đã tự tắt lần dọn gần nhất (hiện "Đã tự tắt: …")
    pub cleaned: Vec<String>,
    /// đang sao lưu trước khi tháo (giao diện hiện tiến độ + Bỏ qua / Huỷ tháo)
    pub backing: bool,
    /// sao lưu trước khi tháo chưa xong / chưa đủ: chờ người dùng chọn tháo tiếp hay dừng ("" = không có)
    pub bk_fail: String,
}

static ST: LazyLock<Mutex<State>> = LazyLock::new(|| {
    Mutex::new(State {
        phase: "live",
        letter: None,
        name: String::new(),
        steps: vec![],
        steps_show: false,
        note: String::new(),
        blockers: vec![],
        scanning: false,
        scanned: false,
        denied: 0,
        scan_ms: 0,
        self_on_drive: false,
        dev_id: String::new(),
        serial: String::new(),
        blocked: 0,
        closing_all: false,
        cleaning: false,
        cleaned: vec![],
        backing: false,
        bk_fail: String::new(),
    })
});

fn emit() {
    let s = ST.lock().unwrap().clone();
    crate::sink::emit(crate::sink::Event::Eject(s));
}
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let r = f(&mut ST.lock().unwrap());
    emit();
    r
}
fn letter_of(s: &str) -> Option<char> {
    s.chars().next().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_uppercase())
}

/* ------------------------------ quét app giữ ổ ------------------------------ */

fn do_scan(l: char) {
    {
        let mut s = ST.lock().unwrap();
        if s.scanning || s.phase != "live" {
            return;
        }
        s.scanning = true;
    }
    let r = blockers::scan(l);
    let self_on = std::env::current_exe().map(|p| p.to_string_lossy().to_ascii_uppercase().starts_with(&format!("{l}:"))).unwrap_or(false);
    with(|s| {
        s.scanning = false;
        s.letter = Some(l);
        s.self_on_drive = self_on;
        match r {
            Ok(r) => {
                let old = std::mem::take(&mut s.blockers);
                // app cuối cùng vừa nhả ổ → câu "Còn … chưa đóng" hết đúng
                if !old.is_empty() && r.holders.is_empty() && s.note.starts_with("Còn ") {
                    s.note.clear();
                }
                s.blockers = r
                    .holders
                    .into_iter()
                    .map(|h| {
                        let prev = old.iter().find(|b| b.h.pid == h.pid);
                        Blk {
                            closing: prev.is_some_and(|b| b.closing),
                            stuck: prev.is_some_and(|b| b.stuck),
                            msg: prev.map(|b| b.msg.clone()).unwrap_or_default(),
                            h,
                        }
                    })
                    .collect();
                s.denied = r.denied;
                s.scan_ms = r.elapsed.as_millis() as u64;
                s.scanned = true;
            }
            Err(e) => s.note = format!("Quét app giữ ổ lỗi: {e}"),
        }
    });
}

pub fn ej_state() -> State {
    ST.lock().unwrap().clone()
}

pub fn ej_scan(letter: String) {
    let Some(l) = letter_of(&letter) else { return };
    std::thread::spawn(move || do_scan(l));
}

/* ------------------------------ đóng app ------------------------------ */

fn set_blk(pid: u32, f: impl FnOnce(&mut Blk)) {
    with(|s| {
        if let Some(b) = s.blockers.iter_mut().find(|b| b.h.pid == pid) {
            f(b)
        }
    });
}
fn still_there(pid: u32) -> bool {
    ST.lock().unwrap().blockers.iter().any(|b| b.h.pid == pid)
}

/// Cách đã dùng để đóng lịch sự 1 app.
enum Sent {
    /// Restart Manager đã nhận đóng app
    Rm,
    /// WM_CLOSE tới các cửa sổ này
    Windows(Vec<isize>),
    /// đã gửi Ctrl+C vào console
    Console,
    /// đã đóng cửa sổ thư mục Explorer
    Explorer,
    /// helper chạy nền (không cửa sổ, không console) — đã tắt thẳng
    Killed,
    /// không làm được gì — lý do đã ghi vào msg
    Nothing,
}

fn group_of(pid: u32) -> Option<(&'static str, String, Vec<u32>)> {
    ST.lock().unwrap().blockers.iter().find(|b| b.h.pid == pid).map(|b| (b.h.kind, b.h.exe.clone(), b.h.pids.clone()))
}

/// Bước lịch sự cho 1 dòng (không chờ). `explorer_done`: cửa sổ Explorer đã đóng trong lượt này rồi.
fn polite(l: char, pid: u32, explorer_done: &mut bool) -> Sent {
    let Some((kind, exe, pids)) = group_of(pid) else { return Sent::Nothing };
    set_blk(pid, |b| {
        b.closing = true;
        b.msg.clear();
    });
    if kind == "explorer" {
        if *explorer_done {
            return Sent::Explorer;
        }
        *explorer_done = true;
        return match closeapp::close_explorer_windows(l) {
            Ok(0) => {
                set_blk(pid, |b| b.msg = "Không còn cửa sổ Explorer nào mở ổ — Explorer có thể đang tạo ảnh xem trước, chờ vài giây rồi Quét lại".into());
                Sent::Nothing
            }
            Ok(_) => Sent::Explorer,
            Err(e) => {
                set_blk(pid, |b| b.msg = format!("Không đóng được cửa sổ Explorer: {e}"));
                Sent::Nothing
            }
        };
    }
    // 1) Restart Manager — chỉ tác dụng với app đã đăng ký với Windows (tự lưu / khôi phục đúng cách)
    let (tx, rx) = std::sync::mpsc::channel();
    let p2 = pids.clone();
    std::thread::spawn(move || {
        let _ = tx.send(closeapp::rm_shutdown(&p2));
    });
    match rx.recv_timeout(Duration::from_millis(2500)) {
        Ok(Ok(())) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            set_blk(pid, |b| b.msg = "Windows đang đóng app (Restart Manager) — app tự lưu, có thể hỏi bạn lưu file…".into());
            return Sent::Rm;
        }
        _ => {} // app chưa đăng ký với Restart Manager → bấm ✕ như bình thường
    }
    // 2) WM_CLOSE (như bấm ✕)
    let hw = closeapp::close_windows(&pids);
    if !hw.is_empty() {
        return Sent::Windows(hw);
    }
    // không có cửa sổ: thử Ctrl+C cho app dòng lệnh (gốc trước, rồi tới từng tiến trình con)
    if pids.iter().any(|&p| closeapp::console_ctrl_c(p)) {
        set_blk(pid, |b| b.msg = "Đã gửi Ctrl+C (như bấm trong cửa sổ dòng lệnh) — chờ app thoát…".into());
        return Sent::Console;
    }
    // không cửa sổ, không console = helper chạy nền (Crash Processor, Diagnosys…) — không có dữ liệu để lưu
    if closeapp::protected(&exe) {
        set_blk(pid, |b| {
            b.stuck = true;
            b.msg = "Tiến trình hệ thống — S.ynk không tắt được, thử khởi động lại máy".into();
        });
        return Sent::Nothing;
    }
    match closeapp::kill_all(&pids) {
        Ok(()) => {
            set_blk(pid, |b| b.msg = "Tiến trình chạy nền (không có cửa sổ) — đã tắt".into());
            Sent::Killed
        }
        Err(e) => {
            set_blk(pid, |b| {
                b.stuck = true;
                b.msg = e;
            });
            Sent::Nothing
        }
    }
}

/// Câu báo khi hết giờ chờ mà app vẫn giữ ổ.
fn stuck_msg(kind: &str, sent: &Sent) -> String {
    match sent {
        Sent::Windows(hw) if closeapp::hidden_to_tray(hw) => "App chỉ thu xuống khay, không thoát — thoát từ biểu tượng khay của app, hoặc Buộc tắt".into(),
        Sent::Windows(_) | Sent::Rm => "App chưa đóng — có thể đang chờ bạn bấm Lưu trong app (bấm tên app để mở)".into(),
        Sent::Console => "App dòng lệnh chưa thoát sau Ctrl+C — tắt trong cửa sổ dòng lệnh của nó, hoặc Buộc tắt".into(),
        Sent::Explorer if kind == "explorer" => "Explorer vẫn giữ ổ (thường do xem trước / ảnh thu nhỏ) — chờ vài giây rồi Quét lại".into(),
        _ => "App vẫn giữ ổ — Buộc tắt để nhả".into(),
    }
}

pub fn ej_close(letter: String, pid: u32) {
    let Some(l) = letter_of(&letter) else { return };
    std::thread::spawn(move || {
        let kind = group_of(pid).map(|g| g.0).unwrap_or("app");
        let sent = polite(l, pid, &mut false);
        // theo dõi tới 8 s: app đã nhả thì biến khỏi danh sách; quá hạn → hiện Buộc tắt
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(1200));
            do_scan(l);
            if !still_there(pid) {
                return;
            }
            // thu xuống khay thì báo ngay, không bắt chờ đủ 8 s
            if let Sent::Windows(hw) = &sent {
                if t0.elapsed() > Duration::from_millis(2400) && closeapp::hidden_to_tray(hw) {
                    break;
                }
            }
        }
        set_blk(pid, |b| {
            b.closing = false;
            if kind != "explorer" || matches!(sent, Sent::Nothing) {
                b.stuck = true;
            }
            if b.msg.is_empty() || matches!(sent, Sent::Console | Sent::Windows(_) | Sent::Rm) {
                b.msg = stuck_msg(kind, &sent);
            }
        });
    });
}

pub fn ej_kill(letter: String, pid: u32) {
    let Some(l) = letter_of(&letter) else { return };
    std::thread::spawn(move || {
        let (exe, pids) = group_of(pid).map(|g| (g.1, g.2)).unwrap_or_else(|| (String::new(), vec![pid]));
        if closeapp::protected(&exe) {
            set_blk(pid, |b| b.msg = "Tiến trình hệ thống — không buộc tắt (sẽ làm treo Windows)".into());
            return;
        }
        if let Err(e) = closeapp::kill_all(&pids) {
            set_blk(pid, |b| b.msg = e);
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
        do_scan(l);
    });
}

/// Bấm tên app: đưa cửa sổ của app lên trước để người dùng tự lưu / đóng.
pub fn ej_focus(pid: u32) -> bool {
    let pids = group_of(pid).map(|g| g.2).unwrap_or_else(|| vec![pid]);
    closeapp::focus(&pids)
}

/// Bấm đường dẫn: mở Explorer chọn sẵn file / thư mục đó (chỉ file đang được báo là giữ ổ).
pub fn ej_reveal(path: String) -> Result<(), String> {
    let known = ST.lock().unwrap().blockers.iter().any(|b| b.h.paths.iter().any(|p| *p == path));
    if !known || !std::path::Path::new(&path).exists() {
        return Err("Không còn thấy file / thư mục này".into());
    }
    use std::os::windows::process::CommandExt;
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// "Đóng tất cả" (người dùng đã xác nhận 1 lần trong giao diện): đóng lịch sự mọi app cùng lúc,
/// helper không cửa sổ tắt ngay, app còn sót sau 8 s thì buộc tắt. Explorer / tiến trình hệ thống không bao giờ buộc tắt.
pub fn ej_close_all(letter: String) {
    let Some(l) = letter_of(&letter) else { return };
    {
        let mut s = ST.lock().unwrap();
        if s.closing_all || s.phase != "live" {
            return;
        }
        s.closing_all = true;
    }
    std::thread::spawn(move || {
        let rows: Vec<u32> = ST.lock().unwrap().blockers.iter().map(|b| b.h.pid).collect();
        let mut explorer_done = false;
        let sent: Vec<(u32, Sent)> = rows.into_iter().map(|p| (p, polite(l, p, &mut explorer_done))).collect();
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(1200));
            do_scan(l);
            if !sent.iter().any(|(p, _)| still_there(*p)) {
                break;
            }
        }
        for (pid, how) in &sent {
            let Some((kind, exe, pids)) = group_of(*pid) else { continue };
            if kind == "explorer" || closeapp::protected(&exe) {
                set_blk(*pid, |b| {
                    b.closing = false;
                    if b.msg.is_empty() || kind == "explorer" {
                        b.msg = stuck_msg(kind, how);
                    }
                });
                continue;
            }
            match closeapp::kill_all(&pids) {
                Ok(()) => set_blk(*pid, |b| b.msg = "Không tự đóng sau 8 giây — đã buộc tắt".into()),
                Err(e) => set_blk(*pid, |b| {
                    b.closing = false;
                    b.stuck = true;
                    b.msg = e;
                }),
            }
        }
        std::thread::sleep(Duration::from_millis(600));
        ST.lock().unwrap().closing_all = false;
        do_scan(l);
    });
}

/* ------------------------------ 09/12: dọn & tháo (1 nút trượt) ------------------------------ */

fn shown_name(b: &Blk) -> String {
    let n = b.h.name.clone();
    if b.h.kind == "tool" && b.h.why.contains("Vite") { format!("{n} (Vite)") } else { n }
}

/// Tắt ngay mọi tiến trình dòng lệnh (kind "tool") đang giữ ổ — không hỏi (người dùng chốt 09/12), ghi lại tên.
pub fn ej_kill_tools(letter: String) {
    let Some(l) = letter_of(&letter) else { return };
    std::thread::spawn(move || {
        let names = kill_kinds(&["tool"], false);
        with(|s| s.cleaned = names);
        std::thread::sleep(Duration::from_millis(500));
        do_scan(l);
    });
}

/// App chạy nền đang mở file trên ổ (có thể đang render / chép): phải hỏi rồi mới được tắt.
pub fn needs_ask(h: &Holder) -> bool {
    h.kind == "bg" && h.files > 0
}

/// Tắt thẳng các dòng thuộc nhóm `kinds` (bỏ qua tiến trình hệ thống), trả về tên đã tắt.
/// `asked`: người dùng đã đồng ý tắt cả app nền đang mở file.
fn kill_kinds(kinds: &[&str], asked: bool) -> Vec<String> {
    let rows: Vec<Blk> = ST.lock().unwrap().blockers.iter().filter(|b| kinds.contains(&b.h.kind) && (asked || !needs_ask(&b.h))).cloned().collect();
    let mut done = vec![];
    for b in rows {
        if closeapp::protected(&b.h.exe) {
            continue;
        }
        if closeapp::kill_all(&b.h.pids).is_ok() {
            let mut n = shown_name(&b);
            if b.h.kind == "host" {
                n.push_str(" (thoát hẳn)");
            }
            if !done.contains(&n) {
                done.push(n);
            }
        }
    }
    done
}

/// Trượt khi còn app giữ ổ (giao diện đã hỏi 1 lần nếu có Claude / VS Code — `quit_hosts`):
/// 1) tắt tiến trình dòng lệnh + helper nền không cửa sổ · 2) thoát hẳn host · 3) đóng lịch sự app có cửa sổ, chờ ≤ 8 s
/// → còn app chưa đóng thì dừng, báo tên (không buộc tắt app có dữ liệu); hết sạch thì tháo luôn.
pub fn ej_clean_eject(letter: String, quit_hosts: bool, skip_backup: bool) {
    let Some(l) = letter_of(&letter) else { return };
    {
        let mut s = ST.lock().unwrap();
        if s.cleaning || s.closing_all || s.phase != "live" {
            return;
        }
        s.cleaning = true;
        s.note.clear();
    }
    emit();
    std::thread::spawn(move || {
        let mut kinds = vec!["tool", "bg"];
        if quit_hosts {
            kinds.push("host");
        }
        let mut cleaned = kill_kinds(&kinds, quit_hosts);
        with(|s| s.cleaned = cleaned.clone());
        std::thread::sleep(Duration::from_millis(600));
        do_scan(l);
        // app có cửa sổ / Explorer / console: đóng lịch sự (app tự hỏi lưu)
        let rows: Vec<u32> = ST.lock().unwrap().blockers.iter().filter(|b| !matches!(b.h.kind, "tool" | "bg" | "host")).map(|b| b.h.pid).collect();
        let mut explorer_done = false;
        let sent: Vec<u32> = rows.into_iter().inspect(|&p| { let _ = polite(l, p, &mut explorer_done); }).collect();
        let t0 = Instant::now();
        while !sent.is_empty() && t0.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(1000));
            do_scan(l);
            if !sent.iter().any(|p| still_there(*p)) {
                break;
            }
        }
        if !sent.is_empty() {
            do_scan(l);
        }
        // tool / helper mới nảy ra trong lúc chờ (vd node tự khởi động lại) → tắt nốt
        let more = kill_kinds(&["tool", "bg"], quit_hosts);
        for n in more {
            if !cleaned.contains(&n) {
                cleaned.push(n);
            }
        }
        if !cleaned.is_empty() {
            std::thread::sleep(Duration::from_millis(500));
            do_scan(l);
        }
        let left: Vec<String> = ST.lock().unwrap().blockers.iter().map(|b| b.h.name.clone()).collect();
        with(|s| {
            s.cleaning = false;
            s.cleaned = cleaned;
            if !left.is_empty() {
                s.blocked += 1;
                s.note = format!("Còn {} chưa đóng: {} — lưu / đóng rồi trượt lại", left.len(), left.join(", "));
            }
        });
        if left.is_empty() {
            run_eject(l, skip_backup);
        }
    });
}

/* ------------------------------ tháo ------------------------------ */

fn steps(list: &[String]) -> Vec<Step> {
    list.iter().map(|t| Step { t: t.clone(), st: "" }).collect()
}
fn step(i: usize, st: &'static str) {
    with(|s| {
        if let Some(x) = s.steps.get_mut(i) {
            x.st = st
        }
    });
}
fn step_text(i: usize, t: String) {
    with(|s| {
        if let Some(x) = s.steps.get_mut(i) {
            x.t = t
        }
    });
}
fn hide_steps_later(ms: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(ms));
        with(|s| {
            if s.phase == "live" || s.phase == "done" {
                s.steps_show = false
            }
        });
    });
}

pub fn veto_text(v: i32) -> &'static str {
    match v {
        1 => "thiết bị cũ (legacy)",
        2 => "đang chờ đóng",
        3 => "một ứng dụng Windows đang dùng ổ",
        4 => "một dịch vụ Windows đang dùng ổ",
        5 => "còn file / thư mục đang mở trên ổ",
        6 => "thiết bị khác phụ thuộc vào ổ",
        7 => "driver từ chối",
        8 => "yêu cầu không hợp lệ",
        9 => "thiếu nguồn điện",
        10 => "không được phép tắt",
        11 => "driver cũ",
        12 => "không đủ quyền",
        13 => "ổ đã được tháo rồi",
        _ => "không rõ lý do",
    }
}

pub fn ej_eject(letter: String, skip_backup: bool) {
    let Some(l) = letter_of(&letter) else { return };
    {
        let s = ST.lock().unwrap();
        if s.phase != "live" {
            return;
        }
    }
    std::thread::spawn(move || run_eject(l, skip_backup));
}

/// Người dùng bấm "Bỏ qua" lúc đang sao lưu trước khi tháo.
static BK_SKIP: AtomicBool = AtomicBool::new(false);

/// Đang sao lưu trước khi tháo: `skip` = thôi sao lưu, tháo luôn; không thì huỷ tháo.
pub fn ej_backup_stop(skip: bool) {
    BK_SKIP.store(skip, Ordering::SeqCst);
    crate::backup::bk_cancel();
}

/// Đóng câu hỏi "sao lưu chưa đủ" (không tháo).
pub fn ej_backup_dismiss() {
    with(|s| s.bk_fail.clear());
}

/// Sao lưu trước khi tháo. true = tháo tiếp được. Chạy sau khi các app đã đóng nên chép được bản vừa lưu.
fn backup_first(l: char, name: &str) -> bool {
    BK_SKIP.store(false, Ordering::SeqCst);
    with(|s| {
        s.phase = "ejecting";
        s.letter = Some(l);
        s.name = name.to_string();
        s.note.clear();
        s.backing = true;
        s.steps = vec![Step { t: "Đang sao lưu trước khi tháo".into(), st: "run" }];
        s.steps_show = true;
    });
    let label = if name.is_empty() { "Ổ USB".to_string() } else { name.to_string() }; // cùng tên thư mục với nút Sao lưu ngay
    let bad = match crate::backup::bk_run(l.to_string(), Some(label)) {
        Ok(r) => r.problem(),
        Err(_) if BK_SKIP.load(Ordering::SeqCst) => None,
        Err(e) => Some(e),
    };
    let Some(why) = bad else {
        with(|s| s.backing = false);
        return true;
    };
    with(|s| {
        s.backing = false;
        s.phase = "live";
        s.steps_show = false;
        if why == "đã huỷ" {
            s.note = format!("Đã dừng sao lưu, ổ {l}: vẫn đang cắm");
        } else {
            s.bk_fail = why.clone();
            s.note = format!("Sao lưu chưa đủ nên chưa tháo: {why}");
        }
    });
    do_scan(l);
    false
}

fn run_eject(l: char, skip_backup: bool) {
    let d = drives::info(l);
    let name = d.as_ref().map(|d| if d.product.is_empty() { d.label.clone() } else { d.product.clone() }).unwrap_or_default();
    let serial = d.map(|d| d.serial).unwrap_or_default();
    with(|s| s.bk_fail.clear());
    if !skip_backup && crate::backup::wanted(l, &serial) && !backup_first(l, &name) {
        return;
    }
    *AFTER.lock().unwrap() = After { gone: false, since: None };
    let nf = crate::fonts::count(); // 0.9: font nạp từ ổ → bước gỡ đứng đầu
    let off = usize::from(nf > 0);
    with(|s| {
        s.phase = "ejecting";
        s.letter = Some(l);
        s.name = name.clone();
        s.note.clear();
        let mut list: Vec<String> = if nf > 0 { vec![format!("Gỡ {nf} font tạm của ổ")] } else { vec![] };
        list.extend([
            "Ghi nốt bộ nhớ đệm xuống ổ".into(),
            "Kiểm tra lại app giữ file".into(),
            format!("Khoá & gỡ volume {l}:"),
            "Ngắt thiết bị USB".into(),
            "Có thể rút cáp".into(),
        ]);
        s.steps = steps(&list);
        s.steps_show = true;
    });
    // tab Dung lượng đang quét ổ này thì dừng, buông mọi thư mục; tháo xong hoặc hỏng mới cho quét lại
    let _hold = crate::dungluong::hold_drive(l);
    PAUSE.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(600)); // chờ luồng số liệu buông handle (nhịp 0,5 s)
    if off == 1 {
        step(0, "run");
        crate::fonts::unload_for_eject(l);
        std::thread::sleep(Duration::from_millis(300)); // để GDI nhả file font
        step(0, "ok");
    }

    let fail = |i: usize, msg: String| {
        PAUSE.store(false, Ordering::SeqCst);
        with(|s| {
            if let Some(x) = s.steps.get_mut(i) {
                x.st = "err";
            }
            s.phase = "live";
            s.note = msg;
            s.blocked += 1;
        });
        hide_steps_later(5000);
        crate::fonts::reload_after_fail(l);
        do_scan(l);
    };

    // nút thiết bị nhận lệnh eject (thiết bị USB cha của đĩa)
    let devinst = disk_number(l).ok().and_then(disk_devinst);
    let target = devinst.and_then(parent).or(devinst);

    step(0 + off, "run");
    let h = match open_volume(l, GENERIC_READ.0 | GENERIC_WRITE.0) {
        Ok(h) => h,
        Err(e) => return fail(0 + off, format!("Không mở được ổ {l}: ({})", err_text(&e))),
    };
    let _ = unsafe { FlushFileBuffers(h.0) };
    step(0 + off, "ok");

    step(1 + off, "run");
    let mut locked = false;
    for _ in 0..12 {
        // 09/12: 5 → 12 lần (3,6 s) — sau khi vừa tắt tiến trình, Windows nhả handle chậm
        if ioctl(&h, FSCTL_LOCK_VOLUME, &[], &mut []).is_ok() {
            locked = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    if !locked {
        drop(h);
        return fail(1 + off, "Còn app giữ ổ — đóng các app trong danh sách rồi trượt lại".into());
    }
    step(1 + off, "ok");

    step(2 + off, "run");
    let _ = ioctl(&h, FSCTL_DISMOUNT_VOLUME, &[], &mut []);
    let _ = ioctl(&h, IOCTL_STORAGE_MEDIA_REMOVAL, &[0u8], &mut []);
    drop(h); // handle của chính mình cũng chặn eject
    step(2 + off, "ok");

    step(3 + off, "run");
    let Some(target) = target else {
        return fail(3 + off, "Không tìm thấy thiết bị USB của ổ để ngắt".into());
    };
    let dev_id = device_id(target);
    let mut last = String::new();
    let mut ok = false;
    for _ in 0..3 {
        let mut veto = PNP_VETO_TYPE(0);
        let mut vname = [0u16; 512];
        let cr = unsafe { CM_Request_Device_EjectW(target, Some(&mut veto), Some(&mut vname), 0) };
        if cr == CR_SUCCESS && veto.0 == 0 {
            ok = true;
            break;
        }
        let who = from_wide(&vname);
        last = format!("Windows từ chối ngắt: {}{}", veto_text(veto.0), if who.is_empty() { String::new() } else { format!(" ({who})") });
        std::thread::sleep(Duration::from_millis(500));
    }
    if !ok {
        return fail(3 + off, last);
    }
    step(3 + off, "ok");
    step(4 + off, "ok");
    PAUSE.store(false, Ordering::SeqCst);
    AFTER.lock().unwrap().since = Some(Instant::now());
    with(|s| {
        s.phase = "done";
        s.dev_id = dev_id;
        s.serial = serial;
        s.blockers.clear();
    });
    hide_steps_later(2400);
}

/* ------------------------------ cắm lại sau khi tháo ------------------------------ */

/// Theo dõi ổ vừa tháo: đã thật sự biến mất khỏi danh sách chưa, tháo xong từ lúc nào.
struct After {
    gone: bool,
    since: Option<Instant>,
}
static AFTER: Mutex<After> = Mutex::new(After { gone: false, since: None });

/// Còn ổ USB khác đang cắm: giữ chữ "rút cáp" chừng này rồi chuyển sang ổ đó.
const DONE_HOLD: Duration = Duration::from_secs(8);

fn is_ejected(d: &drives::Drive, serial: &str, letter: Option<char>) -> bool {
    let serial = serial.trim();
    if serial.is_empty() { Some(d.letter) == letter } else { d.serial.trim().eq_ignore_ascii_case(serial) }
}

/// Ổ để quay về trạng thái dùng được sau khi tháo. Danh sách ngay sau khi tháo có thể còn cũ, nên ổ vừa tháo
/// chỉ được tính là "cắm lại" khi trước đó đã thấy nó biến mất (`gone`).
fn next_live(list: &[drives::Drive], serial: &str, letter: Option<char>, gone: bool, held: bool) -> Option<char> {
    let ready = || list.iter().filter(|d| d.usb && d.total > 0);
    if let Some(d) = ready().find(|d| is_ejected(d, serial, letter)) {
        return gone.then_some(d.letter);
    }
    if held { ready().next().map(|d| d.letter) } else { None }
}

/// Luồng số liệu gọi mỗi nhịp: rút cáp rồi cắm lại (hoặc còn ổ USB khác) thì tự về "live", không phải mở lại app.
pub fn on_drives(list: &[drives::Drive]) {
    let l = {
        let mut s = ST.lock().unwrap();
        if s.phase != "done" {
            return;
        }
        let mut a = AFTER.lock().unwrap();
        if !list.iter().any(|d| is_ejected(d, &s.serial, s.letter)) {
            a.gone = true;
        }
        let held = a.since.is_none_or(|t| t.elapsed() >= DONE_HOLD);
        let Some(l) = next_live(list, &s.serial, s.letter, a.gone, held) else { return };
        s.phase = "live";
        s.letter = Some(l);
        s.name.clear();
        s.note.clear();
        s.steps.clear();
        s.steps_show = false;
        s.blockers.clear();
        s.scanned = false;
        s.cleaned.clear();
        l
    };
    emit();
    std::thread::spawn(move || do_scan(l));
}

/* ------------------------------ kết nối lại ------------------------------ */

pub fn ej_reconnect() {
    {
        let s = ST.lock().unwrap();
        if s.phase != "done" {
            return;
        }
    }
    std::thread::spawn(move || run_reconnect());
}

fn run_reconnect() {
    let (old, dev_id, serial) = {
        let s = ST.lock().unwrap();
        (s.letter.unwrap_or('?'), s.dev_id.clone(), s.serial.clone())
    };
    with(|s| {
        s.phase = "reconnecting";
        s.note.clear();
        s.steps = steps(&[
            "Bật lại cổng USB của ổ (không cần rút cáp)".into(),
            "Chờ Windows nhận ổ".into(),
            format!("Trả lại chữ {old}:"),
            "Kiểm tra cờ lỗi ổ".into(),
            "Đã kết nối lại".into(),
        ]);
        s.steps_show = true;
    });
    let fail = |i: usize, msg: String| {
        with(|s| {
            if let Some(x) = s.steps.get_mut(i) {
                x.st = "err";
            }
            s.phase = "done";
            s.note = msg;
        });
        hide_steps_later(6000);
    };

    step(0, "run");
    if let Err(code) = restart(&dev_id) {
        return fail(0, format!("Windows không cho bật lại cổng (mã {code}) — rút cáp ra rồi cắm lại"));
    }
    step(0, "ok");

    step(1, "run");
    let t0 = Instant::now();
    let found = loop {
        let hit = drives::list().into_iter().find(|d| d.usb && (serial.is_empty() || d.serial == serial));
        if hit.is_some() || t0.elapsed() > Duration::from_secs(15) {
            break hit;
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    let Some(d) = found else {
        return fail(1, "Chờ 15 s chưa thấy ổ — rút cáp ra rồi cắm lại".into());
    };
    step(1, "ok");

    let l = d.letter;
    step_text(2, if l == old { format!("Trả lại chữ {l}: (như trước)") } else { format!("Windows cấp chữ {l}: (trước là {old}:)") });
    step(2, "ok");

    step(3, "run");
    let dirty = open_volume(l, GENERIC_READ.0).ok().and_then(|h| {
        let mut out = [0u8; 4];
        ioctl(&h, FSCTL_IS_VOLUME_DIRTY, &[], &mut out).ok().map(|_| u32_at(&out, 0) & 1 != 0)
    });
    step_text(
        3,
        match dirty {
            Some(false) => "Kiểm tra cờ lỗi ổ: sạch".into(),
            Some(true) => "Ổ báo cờ lỗi — nên chạy kiểm tra lỗi (chkdsk)".into(),
            None => "Kiểm tra cờ lỗi ổ: không đọc được, bỏ qua".into(),
        },
    );
    step(3, if dirty == Some(true) { "err" } else { "ok" });
    step_text(4, format!("Đã kết nối lại · {l}: sẵn sàng"));
    step(4, "ok");
    with(|s| {
        s.phase = "live";
        s.letter = Some(l);
    });
    hide_steps_later(2400);
    do_scan(l);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usb(letter: char, serial: &str, total: u64) -> drives::Drive {
        drives::Drive {
            letter,
            label: String::new(),
            fs: String::new(),
            total,
            free: 0,
            vendor: String::new(),
            product: String::new(),
            serial: serial.into(),
            bus: "USB".into(),
            usb: true,
            system: false,
            policy: None,
        }
    }

    #[test]
    fn stale_list_right_after_eject_stays_done() {
        assert_eq!(next_live(&[usb('G', "A1", 4)], "A1", Some('G'), false, true), None);
    }

    #[test]
    fn replugged_drive_goes_live_even_with_new_letter() {
        assert_eq!(next_live(&[usb('H', " a1 ", 4)], "A1", Some('G'), true, false), Some('H'));
    }

    #[test]
    fn drive_without_serial_is_matched_by_letter() {
        assert_eq!(next_live(&[usb('G', "", 4)], "", Some('G'), true, false), Some('G'));
    }

    #[test]
    fn unready_volume_waits() {
        assert_eq!(next_live(&[usb('G', "A1", 0)], "A1", Some('G'), true, true), None);
    }

    #[test]
    fn other_usb_drive_takes_over_after_hold() {
        let list = [usb('H', "B2", 1)];
        assert_eq!(next_live(&list, "A1", Some('G'), true, false), None);
        assert_eq!(next_live(&list, "A1", Some('G'), true, true), Some('H'));
    }
}
