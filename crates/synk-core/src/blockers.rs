//! Lệnh `blockers`: app nào – file/thư mục nào đang giữ ổ.
//! Cách làm như Sysinternals Handle: lấy bảng handle toàn hệ thống, nhân bản từng handle loại File
//! sang tiến trình mình rồi hỏi đường dẫn. Hỏi đường dẫn chạy trong thread riêng có timeout vì
//! một số handle (pipe đồng bộ) có thể treo. Sau đó hỏi thêm Restart Manager để lấy tên app thân thiện.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::os::windows::io::AsRawHandle;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, DuplicateHandle, DUPLICATE_SAME_ACCESS, HANDLE};
use windows::Win32::Storage::FileSystem::{GetFileType, GetFinalPathNameByHandleW, FILE_TYPE_DISK, GETFINALPATHNAMEBYHANDLE_FLAGS};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, PROCESS_DUP_HANDLE, PROCESS_QUERY_LIMITED_INFORMATION,
};

use crate::util::*;

#[repr(C)]
#[derive(Clone, Copy)]
struct Entry {
    object: usize,
    pid: usize,
    handle: usize,
    access: u32,
    backtrace: u16,
    type_index: u16,
    attrs: u32,
    reserved: u32,
}

#[link(name = "ntdll")]
extern "system" {
    fn NtQuerySystemInformation(class: u32, buf: *mut c_void, len: u32, ret: *mut u32) -> i32;
}

const SYSTEM_EXTENDED_HANDLE_INFORMATION: u32 = 64;
const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC0000004u32 as i32;

fn snapshot() -> Result<Vec<Entry>, String> {
    let mut size: usize = 1 << 22;
    loop {
        let mut buf = vec![0u64; size / 8];
        let mut ret = 0u32;
        let st = unsafe {
            NtQuerySystemInformation(SYSTEM_EXTENDED_HANDLE_INFORMATION, buf.as_mut_ptr() as _, (buf.len() * 8) as u32, &mut ret)
        };
        if st == STATUS_INFO_LENGTH_MISMATCH {
            size = (ret as usize).max(size * 2) + 65536;
            if size > (1 << 30) {
                return Err("bảng handle quá lớn".into());
            }
            continue;
        }
        if st != 0 {
            return Err(format!("NtQuerySystemInformation lỗi 0x{:08X}", st as u32));
        }
        let count = buf[0] as usize;
        let base = unsafe { (buf.as_ptr() as *const u8).add(16) as *const Entry };
        return Ok((0..count).map(|i| unsafe { *base.add(i) }).collect());
    }
}

/// Thread hỏi đường dẫn; có thể bị treo -> bỏ và tạo thread mới.
struct Resolver {
    tx: Sender<usize>,
    rx: Receiver<Option<String>>,
}

fn resolve(h: HANDLE) -> Option<String> {
    unsafe {
        if GetFileType(h) != FILE_TYPE_DISK {
            return None;
        }
        let mut buf = [0u16; 1024];
        let n = GetFinalPathNameByHandleW(h, &mut buf, GETFINALPATHNAMEBYHANDLE_FLAGS(0));
        if n == 0 || n as usize >= buf.len() {
            return None;
        }
        Some(from_wide(&buf[..n as usize]))
    }
}

fn spawn_resolver() -> Resolver {
    let (tx_req, rx_req) = channel::<usize>();
    let (tx_res, rx_res) = channel();
    std::thread::spawn(move || {
        for h in rx_req {
            let r = resolve(HANDLE(h as *mut c_void));
            if tx_res.send(r).is_err() {
                break;
            }
        }
    });
    Resolver { tx: tx_req, rx: rx_res }
}

/// Một app đang giữ ổ — gửi thẳng cho giao diện.
#[derive(serde::Serialize, Clone, Debug)]
pub struct Holder {
    /// PID gốc của app (dòng hiển thị)
    pub pid: u32,
    /// cả nhóm: gốc + tiến trình con cùng app đang giữ ổ
    pub pids: Vec<u32>,
    /// tên tiến trình (Photoshop.exe)
    pub exe: String,
    /// tên thân thiện (FileDescription của exe, vd "Adobe Photoshop 2026")
    pub name: String,
    /// lý do ngắn: "mở 2 file", "đang mở thư mục", "chạy từ ổ"…
    pub why: String,
    /// file/thư mục đang mở (tối đa 20)
    pub paths: Vec<String>,
    /// explorer | console | app (có cửa sổ) | bg (không cửa sổ)
    /// | host (Claude / VS Code — đóng chỉ thu xuống khay, phải "thoát hẳn")
    /// | tool (tiến trình dòng lệnh chạy nền: node, esbuild, bash, cargo… — tự tắt khi trượt tháo)
    pub kind: &'static str,
    /// tool: tên app "chủ" gần nhất phía trên (vd "Claude") để giao diện ghi "của Claude"
    pub parent: String,
    /// app này có đang ghi (mở file, không chỉ thư mục)
    pub files: usize,
}

pub struct Scan {
    pub holders: Vec<Holder>,
    pub denied: usize,
    pub elapsed: Duration,
}

/// FileDescription trong thông tin phiên bản của exe.
fn describe(exe: &std::path::Path) -> Option<String> {
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    let w = wide(&exe.to_string_lossy());
    unsafe {
        let n = GetFileVersionInfoSizeW(PCWSTR(w.as_ptr()), None);
        if n == 0 {
            return None;
        }
        let mut buf = vec![0u8; n as usize];
        GetFileVersionInfoW(PCWSTR(w.as_ptr()), None, n, buf.as_mut_ptr() as _).ok()?;
        // bảng ngôn ngữ đầu tiên
        let mut p: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let tr = wide(r"\VarFileInfo\Translation");
        if !VerQueryValueW(buf.as_ptr() as _, PCWSTR(tr.as_ptr()), &mut p, &mut len).as_bool() || len < 4 {
            return None;
        }
        let lang = *(p as *const u16);
        let cp = *(p as *const u16).add(1);
        let key = wide(&format!(r"\StringFileInfo\{:04x}{:04x}\FileDescription", lang, cp));
        if !VerQueryValueW(buf.as_ptr() as _, PCWSTR(key.as_ptr()), &mut p, &mut len).as_bool() || len == 0 {
            return None;
        }
        let s = from_wide(std::slice::from_raw_parts(p as *const u16, len as usize)).trim().to_string();
        (!s.is_empty()).then_some(s)
    }
}

/// 09/12: app "chủ" theo dõi cả thư mục dự án (Claude giữ hàng nghìn handle thư mục), bấm ✕ chỉ thu xuống khay.
pub fn is_host(exe: &str) -> bool {
    matches!(exe.to_ascii_lowercase().as_str(), "claude.exe" | "code.exe" | "cursor.exe" | "windsurf.exe" | "code - insiders.exe")
}
/// 09/12: tiến trình dòng lệnh / công cụ build — không có dữ liệu người dùng để lưu, tắt thẳng được.
pub fn is_tool(exe: &str) -> bool {
    matches!(
        exe.to_ascii_lowercase().trim_end_matches(".exe"),
        "node" | "esbuild" | "bash" | "sh" | "git" | "git-remote-https" | "cargo" | "rustc" | "rustup" | "rust-analyzer"
            | "python" | "python3" | "pythonw" | "py" | "tail" | "npm" | "npx" | "pnpm" | "yarn" | "deno" | "bun" | "ssh"
            | "uv" | "rg" | "gh" | "make" | "cmake" | "ninja" | "link" | "cl" | "vite" | "tsc"
    )
}

fn kind_of(exe: &str) -> &'static str {
    if is_host(exe) {
        return "host";
    }
    if is_tool(exe) {
        return "tool";
    }
    match exe.to_ascii_lowercase().as_str() {
        "explorer.exe" => "explorer",
        "cmd.exe" | "powershell.exe" | "pwsh.exe" | "conhost.exe" | "windowsterminal.exe" | "wsl.exe" => "console",
        _ => "app",
    }
}

/// Quét app đang mở file/thư mục trên ổ `letter`. Mất ~0,3 s.
pub fn scan(letter: char) -> Result<Scan, String> {
    let t0 = Instant::now();
    let me = unsafe { GetCurrentProcessId() } as usize;
    let probe_file = std::fs::File::open(std::env::current_exe().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let my_handle = probe_file.as_raw_handle() as usize;

    let entries = snapshot()?;
    let file_type = entries
        .iter()
        .find(|e| e.pid == me && e.handle == my_handle)
        .map(|e| e.type_index)
        .ok_or("không xác định được kiểu File")?;
    drop(probe_file);

    let prefix = format!("{}:", letter).to_ascii_uppercase();
    let mut found: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    let mut procs: BTreeMap<usize, Option<HANDLE>> = BTreeMap::new();
    let mut resolver = spawn_resolver();
    let mut denied = 0usize;

    for e in entries.iter().filter(|e| e.type_index == file_type && e.pid != me && e.pid > 4) {
        let ph = *procs.entry(e.pid).or_insert_with(|| unsafe {
            let r = OpenProcess(PROCESS_DUP_HANDLE | PROCESS_QUERY_LIMITED_INFORMATION, false, e.pid as u32).ok();
            if r.is_none() {
                denied += 1;
            }
            r
        });
        let Some(ph) = ph else { continue };
        let mut dup = HANDLE::default();
        let ok = unsafe { DuplicateHandle(ph, HANDLE(e.handle as *mut c_void), GetCurrentProcess(), &mut dup, 0, false, DUPLICATE_SAME_ACCESS) };
        if ok.is_err() {
            continue;
        }
        if resolver.tx.send(dup.0 as usize).is_err() {
            resolver = spawn_resolver();
            continue;
        }
        match resolver.rx.recv_timeout(Duration::from_millis(250)) {
            Ok(path) => {
                unsafe {
                    let _ = CloseHandle(dup);
                }
                if let Some(p) = path {
                    let p = p.strip_prefix(r"\\?\").unwrap_or(&p).to_string();
                    if p.to_ascii_uppercase().starts_with(&prefix) {
                        let v = found.entry(e.pid as u32).or_default();
                        if !v.contains(&p) {
                            v.push(p);
                        }
                    }
                }
            }
            Err(_) => resolver = spawn_resolver(),
        }
    }
    for h in procs.values().flatten() {
        unsafe {
            let _ = CloseHandle(*h);
        }
    }

    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always).with_cwd(UpdateKind::Always),
    );
    let on_drive = |p: &std::path::Path| p.to_string_lossy().to_ascii_uppercase().starts_with(&prefix);
    let mut notes: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for (pid, p) in sys.processes() {
        let pid = pid.as_u32();
        if pid as usize == me {
            continue;
        }
        if p.exe().is_some_and(|x| on_drive(x)) {
            notes.entry(pid).or_default().push("chạy từ ổ".into());
        }
        if let Some(cwd) = p.cwd().filter(|x| on_drive(x)) {
            notes.entry(pid).or_default().push(format!("đang ở thư mục {}", cwd.display()));
        }
    }

    let mut pids: Vec<u32> = found.keys().chain(notes.keys()).copied().collect();
    pids.sort();
    pids.dedup();

    // Gộp theo app gốc: tiến trình con cùng tên exe (Electron renderer/utility, Chrome…) về tiến trình cha cao nhất
    // cùng tên → 1 dòng / app; đóng / buộc tắt tác động lên cả nhóm.
    // Tiến trình con KHÁC tên (esbuild → node/vite) chỉ gộp khi cha cũng đang giữ ổ, và không bao giờ gộp vào
    // shell / terminal / Explorer / dịch vụ / Claude, VS Code (host) / tool (đóng cha đó sẽ kéo theo thứ không liên quan).
    // Tiến trình con CÙNG tên với rào (renderer của claude.exe) vẫn gộp về cha.
    let holding: std::collections::HashSet<u32> = pids.iter().copied().collect();
    let lname = |p: u32| sys.process(Pid::from_u32(p)).map(|x| x.name().to_ascii_lowercase());
    let barrier = |p: u32| {
        lname(p).is_none_or(|n| {
            let n = n.to_string_lossy();
            kind_of(&n) != "app" || crate::closeapp::protected(&n) || n == "openconsole.exe"
        })
    };
    let root_of = |pid: u32| -> u32 {
        let mut cur = pid;
        for _ in 0..16 {
            let Some(par) = sys.process(Pid::from_u32(cur)).and_then(|p| p.parent()).map(|p| p.as_u32()) else { break };
            if par == cur || par <= 4 || par as usize == me || lname(cur).is_none() || (barrier(par) && lname(par) != lname(cur)) {
                break;
            }
            if lname(par) != lname(cur) && !holding.contains(&par) {
                break;
            }
            cur = par;
        }
        cur
    };
    let mut groups: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for pid in pids {
        let r = root_of(pid);
        let g = groups.entry(r).or_default();
        if !g.contains(&r) {
            g.push(r);
        }
        if !g.contains(&pid) {
            g.push(pid);
        }
    }
    let windowed = crate::closeapp::pids_with_window();

    let mut holders: Vec<Holder> = groups
        .into_iter()
        .map(|(pid, members)| {
            let proc_ = sys.process(Pid::from_u32(pid));
            let exe = proc_.map(|p| p.name().to_string_lossy().to_string()).unwrap_or_else(|| "?".into());
            let name = proc_.and_then(|p| p.exe()).and_then(describe).unwrap_or_else(|| exe.trim_end_matches(".exe").to_string());
            let mut paths: Vec<String> = Vec::new();
            let mut note: Vec<String> = Vec::new();
            for m in &members {
                for p in found.remove(m).unwrap_or_default() {
                    if !paths.contains(&p) {
                        paths.push(p);
                    }
                }
                for n in notes.remove(m).unwrap_or_default() {
                    if !note.contains(&n) {
                        note.push(n);
                    }
                }
            }
            let has_window = members.iter().any(|m| windowed.contains(m));
            let nfiles = paths.iter().filter(|p| std::path::Path::new(p).is_file()).count();
            let ndirs = paths.len() - nfiles;
            let mut why = Vec::new();
            if nfiles > 0 {
                why.push(format!("mở {nfiles} file"));
            }
            if ndirs > 0 {
                why.push(if ndirs == 1 { "đang mở thư mục".to_string() } else { format!("mở {ndirs} thư mục") });
            }
            why.extend(note.iter().map(|n| if n.starts_with("đang ở") { "đang ở thư mục trên ổ".to_string() } else { n.clone() }));
            let mut shown = paths.clone();
            for n in &note {
                if let Some(d) = n.strip_prefix("đang ở thư mục ") {
                    if !shown.iter().any(|x| x == d) {
                        shown.push(d.to_string());
                    }
                }
            }
            shown.truncate(20);
            let mut kind = kind_of(&exe);
            // tool: tìm app "chủ" phía trên (Claude / VS Code) để ghi "của Claude"
            let mut parent = String::new();
            if kind == "tool" {
                let mut cur = pid;
                for _ in 0..16 {
                    let Some(par) = sys.process(Pid::from_u32(cur)).and_then(|p| p.parent()).map(|p| p.as_u32()) else { break };
                    if par == cur || par <= 4 {
                        break;
                    }
                    if let Some(pp) = sys.process(Pid::from_u32(par)) {
                        let n = pp.name().to_string_lossy().to_string();
                        if is_host(&n) {
                            parent = pp.exe().and_then(describe).unwrap_or_else(|| n.trim_end_matches(".exe").to_string());
                            break;
                        }
                    }
                    cur = par;
                }
            }
            if kind == "app" && !has_window {
                kind = "bg"; // không có cửa sổ: app dòng lệnh (Claude Code, node…) hoặc helper chạy nền
            }
            if members.len() > 1 {
                why.push(format!("{} tiến trình", members.len()));
            }
            Holder { pid, pids: members, kind, parent, exe, name, why: why.join(" · "), paths: shown, files: nfiles }
        })
        .collect();
    // app đang mở file lên đầu, Explorer cuối
    holders.sort_by_key(|h| (h.kind == "tool", h.files == 0, h.kind == "explorer", h.name.to_lowercase()));
    Ok(Scan { holders, denied, elapsed: t0.elapsed() })
}
