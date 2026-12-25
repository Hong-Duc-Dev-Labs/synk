//! Kiểm tra và tự cập nhật từ GitHub Releases mặc định (`Hong-Duc-Dev-Labs/synk`), có thể ghi đè bằng `update_repo`.
//! Gọi `curl.exe` có sẵn trong Windows 10/11 (không thêm crate HTTP — build offline), chạy ở luồng nền.
//! Bản tải từ GitHub chỉ được cài khi tên asset khớp tag release và SHA256 khớp `checksums.txt` của chính release đó.
//! Gói trên ổ cứng (thư mục `update_dir` trong chup.txt) vẫn được ưu tiên nếu có và cũng phải khớp checksums.txt.

use gpui_kit::*;
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::SeqCst};

use crate::khay::CfgG;
use crate::sys::log;

pub const CUR: &str = env!("CARGO_PKG_VERSION");
/// Khoá cài đặt: bản người dùng bấm "Bỏ qua".
pub const SKIP: &str = "update_skip";
const CANCELLED: &str = "đã huỷ";

static STOP: AtomicBool = AtomicBool::new(false);
static PCT: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Debug, Default)]
pub enum Upd {
    #[default]
    Idle,
    Checking,
    Latest { at: String },
    Newer {
        ver: String,
        url: String,
        notes: String,
        at: String,
        /// URL asset `S.ynk-Setup-v<ver>.exe` của release (nếu release có đính kèm bộ cài)
        asset: Option<String>,
        /// URL asset `checksums.txt` / `SHA256SUMS.txt` của cùng release
        sum: Option<String>,
    },
    /// đang tải, 0–100 % (0 = chưa biết)
    Loading { ver: String, pct: u8 },
    /// tải xong, SHA256 khớp; `pkg` = đường dẫn bộ cài
    Ready { ver: String, pkg: String },
    /// chờ thoát app rồi cài
    Queued { ver: String, pkg: String },
    /// lỗi khi kiểm tra
    Err(String),
    /// lỗi khi tải bản mới
    Fail(String),
}

#[derive(Default)]
pub struct UpdG(pub Upd);
impl Global for UpdG {}

pub fn state(cx: &App) -> Upd {
    cx.try_global::<UpdG>().map(|g| g.0.clone()).unwrap_or_default()
}

fn now_hm() -> String {
    // giờ địa phương qua Win32 (không kéo chrono)
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:02}:{:02}", t.wHour, t.wMinute)
}

/// So semver có đuôi pre-release: 1.0.0-alpha.2 > 1.0.0-alpha.1, 1.0.0 > 1.0.0-alpha.9.
pub fn newer(a: &str, b: &str) -> bool {
    fn split(v: &str) -> (Vec<u64>, Option<Vec<String>>) {
        let v = v.trim().trim_start_matches(['v', 'V']);
        let (core, pre) = match v.split_once('-') {
            Some((c, p)) => (c, Some(p.split('.').map(str::to_string).collect())),
            None => (v, None),
        };
        (core.split('.').map(|x| x.parse().unwrap_or(0)).collect(), pre)
    }
    let (ca, pa) = split(a);
    let (cb, pb) = split(b);
    for i in 0..3 {
        let (x, y) = (ca.get(i).copied().unwrap_or(0), cb.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    match (pa, pb) {
        (None, Some(_)) => true,
        (Some(_), None) | (None, None) => false,
        (Some(pa), Some(pb)) => {
            for (x, y) in pa.iter().zip(pb.iter()) {
                if x != y {
                    return match (x.parse::<u64>(), y.parse::<u64>()) {
                        (Ok(x), Ok(y)) => x > y,
                        (Ok(_), Err(_)) => false,
                        (Err(_), Ok(_)) => true,
                        _ => x > y,
                    };
                }
            }
            pa.len() > pb.len()
        }
    }
}

struct ReleaseInfo {
    ver: String,
    url: String,
    notes: String,
    asset: Option<String>,
    sum: Option<String>,
}

fn asset_url(release: &serde_json::Value, name: &str) -> Option<String> {
    release
        .get("assets")?
        .as_array()?
        .iter()
        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some(name))?
        .get("browser_download_url")
        .and_then(|u| u.as_str())
        .map(str::to_string)
}

fn fetch(repo: &str) -> Result<Option<ReleaseInfo>, String> {
    // /releases (không /latest): bản alpha là pre-release, /latest bỏ qua pre-release
    let url = format!("https://api.github.com/repos/{repo}/releases?per_page=10");
    let out = std::process::Command::new("curl.exe")
        .args(["-sS", "-L", "--max-time", "12", "-H", "Accept: application/vnd.github+json", "-H", "User-Agent: S.ynk-updater", &url])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map_err(|e| format!("không chạy được curl.exe: {e}"))?;
    if !out.status.success() {
        return Err(format!("không kết nối được GitHub ({})", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|_| "GitHub trả về dữ liệu lạ".to_string())?;
    if let Some(m) = v.get("message").and_then(|m| m.as_str()) {
        return Err(if m == "Not Found" { format!("không thấy kho {repo}") } else { m.to_string() });
    }
    let best = v
        .as_array()
        .ok_or("GitHub trả về dữ liệu lạ")?
        .iter()
        .filter(|r| !r.get("draft").and_then(|d| d.as_bool()).unwrap_or(false))
        .filter_map(|r| Some((r.get("tag_name")?.as_str()?.trim_start_matches('v').trim_start_matches('V').to_string(), r)))
        .max_by(|a, b| if newer(&a.0, &b.0) { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Less });
    Ok(best.map(|(ver, r)| {
        let asset = asset_url(r, &format!("S.ynk-Setup-v{ver}.exe"));
        let sum = asset.as_ref().and_then(|_| asset_url(r, "checksums.txt").or_else(|| asset_url(r, "SHA256SUMS.txt")));
        ReleaseInfo {
            url: r.get("html_url").and_then(|u| u.as_str()).unwrap_or_default().to_string(),
            notes: r.get("body").and_then(|u| u.as_str()).unwrap_or_default().chars().take(600).collect(),
            asset,
            sum,
            ver,
        }
    }))
}

pub fn is_local(pkg: &str) -> bool {
    if pkg.contains("://") {
        return false;
    }
    let l = pkg.to_ascii_lowercase();
    l.ends_with(".zip") || l.ends_with(".exe")
}

fn safe_ver(ver: &str) -> bool {
    !ver.is_empty()
        && ver.len() <= 32
        && !ver.starts_with('.')
        && !ver.contains("..")
        && ver.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

/// Thư mục chứa bản phát hành cục bộ — chỉ lấy từ cài đặt `update_dir` (chup.txt).
/// Không dò đường dẫn cứng của máy dev: máy khác không có thư mục đó, và ổ lạ không được tự chạy gói cài.
fn local_dirs() -> Vec<std::path::PathBuf> {
    synk_core::settings::setting("update_dir")
        .filter(|d| !d.trim().is_empty())
        .map(|d| vec![d.trim().into()])
        .unwrap_or_default()
}

/// SHA-256 thuần Rust (không thêm crate) để kiểm tra gói cài trước khi chạy.
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (i, v) in [a, b, c, d, e, f, g, hh].into_iter().enumerate() {
            h[i] = h[i].wrapping_add(v);
        }
    }
    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

fn sha256_hex(data: &[u8]) -> String {
    sha256(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// Kiểm tra gói cài khớp mã SHA256 ghi trong checksums.txt / SHA256SUMS.txt cùng thư mục.
fn verify_package(path: &std::path::Path) -> Result<(), String> {
    let dir = path.parent().ok_or_else(|| "đường dẫn gói không có thư mục cha".to_string())?;
    let fname = path.file_name().and_then(|s| s.to_str()).ok_or_else(|| "tên gói không hợp lệ".to_string())?;
    let mut expected: Option<String> = None;
    for name in ["checksums.txt", "SHA256SUMS.txt"] {
        let Ok(txt) = std::fs::read_to_string(dir.join(name)) else { continue };
        for line in txt.lines() {
            let mut it = line.split_whitespace();
            let (Some(hash), Some(file)) = (it.next(), it.next()) else { continue };
            if file.trim_start_matches('*').eq_ignore_ascii_case(fname) && hash.len() == 64 {
                expected = Some(hash.to_ascii_lowercase());
                break;
            }
        }
        if expected.is_some() {
            break;
        }
    }
    let expected = expected.ok_or_else(|| format!("thiếu mã SHA256 cho {fname} trong checksums.txt/SHA256SUMS.txt"))?;
    let bytes = std::fs::read(path).map_err(|e| format!("không đọc được {}: {e}", path.display()))?;
    let got = sha256_hex(&bytes);
    if got != expected {
        return Err(format!("SHA256 không khớp cho {fname} (mong đợi {expected}, tính được {got})"));
    }
    Ok(())
}

/// Bản mới nhất có gói cài trong thư mục cục bộ: `<dir>\<x.y.z>\S.ynk-Setup-v<x.y.z>.exe`
/// hoặc gói cũ `CAI-DAT-S.ynk-<x.y.z>.zip`; chỉ nhận gói có SHA256 khớp checksums.txt.
pub fn local_latest() -> Option<(String, std::path::PathBuf)> {
    let mut best: Option<(String, std::path::PathBuf)> = None;
    for dir in local_dirs() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                continue;
            }
            for pkg in [e.path().join(format!("S.ynk-Setup-v{name}.exe")), e.path().join(format!("CAI-DAT-S.ynk-{name}.zip"))] {
                if !pkg.is_file() {
                    continue;
                }
                match verify_package(&pkg) {
                    Ok(()) => {
                        if best.as_ref().map_or(true, |(v, _)| newer(&name, v)) {
                            best = Some((name.clone(), pkg));
                        }
                        break;
                    }
                    Err(err) => crate::sys::log(format!("cap nhat: bo qua {}: {err}", pkg.display())),
                }
            }
        }
    }
    best
}

/// Cài bản trong gói đã xác thực SHA256: bộ cài Inno chạy lặng lẽ (`/VERYSILENT`), hoặc gói zip cũ giải nén
/// vào %TEMP% rồi chạy `cai-dat.ps1`. Chạy tách rời nên sống sau khi S.ynk bị tắt.
pub fn install_local(pkg: &str, ver: &str) -> Result<(), String> {
    let path = std::path::Path::new(pkg);
    verify_package(path)?;
    if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
        let child = std::process::Command::new(path)
            .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
            .creation_flags(0x0000_0008) // DETACHED_PROCESS
            .spawn()
            .map_err(|e| format!("không chạy được bộ cài: {e}"))?;
        crate::sys::log(format!("cap nhat: chay bo cai {} (pid {})", path.display(), child.id()));
        return Ok(());
    }
    let cmd = format!(
        "$d=Join-Path $env:TEMP 'synk-upd'; if(Test-Path $d){{Remove-Item -Recurse -Force $d}}; Expand-Archive -Force -LiteralPath '{}' -DestinationPath $d; & (Join-Path $d 'S.ynk-{}\\cai-dat.ps1')",
        pkg.replace('\'', "''"),
        ver
    );
    std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-Command", &cmd])
        .creation_flags(0x0800_0000 | 0x0000_0008) // NO_WINDOW | DETACHED_PROCESS
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("không chạy được bộ cài: {e}"))
}

/// Dung lượng file sắp tải (byte), hỏi đầu trả lời của máy chủ; không biết thì None.
fn remote_len(url: &str) -> Option<u64> {
    let out = std::process::Command::new("curl.exe").args(["-fsSLI", "--max-time", "15", url]).creation_flags(0x0800_0000).output().ok()?;
    last_len(&String::from_utf8_lossy(&out.stdout))
}
/// Content-Length của chặng cuối (GitHub chuyển hướng nên có nhiều khối đầu).
fn last_len(head: &str) -> Option<u64> {
    head.lines().filter_map(|l| l.split_once(':')).filter(|(k, _)| k.trim().eq_ignore_ascii_case("content-length")).last()?.1.trim().parse().ok().filter(|n| *n > 0)
}

/// Tải `url` ra `out`; `total` để tính phần trăm, bấm Huỷ là dừng và xoá phần đã tải.
fn curl_get(url: &str, out: &std::path::Path, total: Option<u64>) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("địa chỉ tải không dùng HTTPS".to_string());
    }
    let _ = std::fs::remove_file(out);
    let mut res = std::process::Command::new("curl.exe")
        .args(["-fsSL", "--retry", "2", "--retry-delay", "1", "--max-time", "900", "-o"])
        .arg(out)
        .arg(url)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("không chạy được curl.exe: {e}"))?;
    while res.try_wait().map_err(|e| e.to_string())?.is_none() {
        if STOP.load(SeqCst) {
            let _ = res.kill();
            let _ = res.wait();
            let _ = std::fs::remove_file(out);
            return Err(CANCELLED.into());
        }
        if let (Some(t), Ok(m)) = (total, std::fs::metadata(out)) {
            PCT.store((m.len() * 100 / t).min(100) as u8, SeqCst);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let res = res.wait_with_output().map_err(|e| e.to_string())?;
    if !res.status.success() {
        let _ = std::fs::remove_file(out);
        let err = String::from_utf8_lossy(&res.stderr);
        return Err(format!("tải thất bại ({}) từ {url}: {}", res.status.code().map(|c| c.to_string()).unwrap_or_else(|| "lỗi".into()), err.trim()));
    }
    Ok(())
}

/// Tải bộ cài + checksums của một release vào `%LOCALAPPDATA%\S.ynk\update\<ver>\`, xác thực SHA256 rồi trả đường dẫn.
pub fn download_release(asset: &str, sum: &str, ver: &str) -> Result<std::path::PathBuf, String> {
    if !safe_ver(ver) {
        return Err(format!("số phiên bản không hợp lệ: {ver}"));
    }
    let dir = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into()))
        .join("S.ynk")
        .join("update")
        .join(ver);
    std::fs::create_dir_all(&dir).map_err(|e| format!("không tạo được {}: {e}", dir.display()))?;
    let pkg = dir.join(format!("S.ynk-Setup-v{ver}.exe"));
    curl_get(asset, &pkg, remote_len(asset))?;
    if let Err(e) = curl_get(sum, &dir.join("checksums.txt"), None) {
        let _ = std::fs::remove_file(&pkg);
        return Err(e);
    }
    if let Err(e) = verify_package(&pkg) {
        let _ = std::fs::remove_file(&pkg);
        return Err(e);
    }
    Ok(pkg)
}

/// Tải và xác thực bản trên GitHub Releases ở nền. `then_install`: xong là cài luôn, không thì dừng ở "Đã tải xong".
pub fn download(cx: &mut App, asset: &str, sum: &str, ver: &str, then_install: bool, redraw: fn(&mut App)) {
    let before = state(cx);
    if matches!(before, Upd::Loading { .. } | Upd::Checking) {
        return;
    }
    STOP.store(false, SeqCst);
    PCT.store(0, SeqCst);
    cx.set_global(UpdG(Upd::Loading { ver: ver.to_string(), pct: 0 }));
    redraw(cx);
    let (asset, sum, v_task, ver) = (asset.to_string(), sum.to_string(), ver.to_string(), ver.to_string());
    let task = cx.background_spawn(async move { download_release(&asset, &sum, &v_task) });
    cx.spawn(async move |cx| loop {
        cx.background_executor().timer(std::time::Duration::from_millis(200)).await;
        let go = cx.update(|cx| {
            let Upd::Loading { ver, pct } = state(cx) else { return false };
            let now = PCT.load(SeqCst);
            if now != pct {
                cx.set_global(UpdG(Upd::Loading { ver, pct: now }));
                redraw(cx);
            }
            true
        });
        if !go {
            break;
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        let r = task.await;
        cx.update(|cx| {
            match r {
                Ok(pkg) => {
                    let pkg = pkg.to_string_lossy().to_string();
                    log(format!("cap nhat: đã tải bản {ver}"));
                    cx.set_global(UpdG(Upd::Ready { ver: ver.clone(), pkg: pkg.clone() }));
                    if then_install {
                        install_now(cx, &pkg, &ver);
                    }
                }
                Err(e) if e == CANCELLED => cx.set_global(UpdG(before)),
                Err(e) => {
                    log(format!("cap nhat: không tải được bản {ver}: {e}"));
                    cx.set_global(UpdG(Upd::Fail(e)));
                }
            }
            redraw(cx);
        });
    })
    .detach();
}

pub fn cancel() {
    STOP.store(true, SeqCst);
}

/// Việc đang chạy mà tắt app là hỏng (video dở, bản sao lưu dở, ổ đang tháo).
fn busy_with(cx: &App) -> Option<&'static str> {
    let ej = &crate::model::model(cx).ej;
    if synk_core::rec::is_on() {
        Some("quay màn hình")
    } else if ej.cleaning || ej.backing || matches!(ej.phase, "ejecting" | "reconnecting") {
        Some("tháo ổ")
    } else if crate::caidat::backing_up(cx) {
        Some("sao lưu")
    } else {
        None
    }
}

/// Chạy bộ cài rồi thoát để nó thay file.
pub fn install_now(cx: &mut App, pkg: &str, ver: &str) {
    if let Some(w) = busy_with(cx) {
        let m = format!("Đang {w} nên chưa cài bản {ver}. Xong việc rồi bấm Cài lại ở Cài đặt › Giới thiệu.");
        std::thread::spawn(move || crate::sys::tell_user(&m));
        return;
    }
    match install_local(pkg, ver) {
        Ok(()) => cx.quit(),
        Err(e) => {
            log(format!("cai ban cap nhat loi: {e}"));
            crate::sys::tell_user(&format!("Không cài được bản {ver}:\n{e}"));
        }
    }
}

/// Để dành bản đã tải, cài lúc người dùng thoát app.
pub fn queue(cx: &mut App, redraw: fn(&mut App)) {
    if let Upd::Ready { ver, pkg } = state(cx) {
        cx.set_global(UpdG(Upd::Queued { ver, pkg }));
        redraw(cx);
    }
}

/// Gọi ngay trước khi thoát hẳn.
pub fn on_quit(cx: &App) {
    if let Upd::Queued { ver, pkg } = state(cx) {
        if let Err(e) = install_local(&pkg, &ver) {
            log(format!("cai ban cap nhat loi: {e}"));
        }
    }
}

/// Kiểm tra (nút "Kiểm tra", tự kiểm khi mở cửa sổ chính và định kỳ). Ưu tiên gói trên ổ cục bộ, rồi GitHub Releases.
pub fn check(cx: &mut App, redraw: fn(&mut App)) {
    let repo = cx.global::<CfgG>().0.update_repo();
    // đang tải, đã tải xong hoặc đang chờ cài: giữ nguyên, lượt kiểm tra định kỳ không được đè lên
    if matches!(state(cx), Upd::Checking | Upd::Loading { .. } | Upd::Ready { .. } | Upd::Queued { .. }) {
        return;
    }
    let had_newer = matches!(state(cx), Upd::Newer { .. });
    if !had_newer {
        cx.set_global(UpdG(Upd::Checking));
        redraw(cx);
    }
    let task = cx.background_spawn(async move {
        if let Some((v, zip)) = local_latest() {
            if newer(&v, CUR) {
                return Ok(Some((v, zip.display().to_string(), "Bản cài trên ổ cứng (không cần mạng).".to_string(), None, None)));
            }
        }
        fetch(&repo).map(|o| {
            o.filter(|r| newer(&r.ver, CUR))
                .map(|r| (r.ver, r.url, r.notes, r.asset, r.sum))
        })
    });
    cx.spawn(async move |cx| {
        let r: Result<Option<(String, String, String, Option<String>, Option<String>)>, String> = task.await;
        cx.update(|cx| {
            let at = now_hm();
            let s = match r {
                Ok(Some((ver, url, notes, asset, sum))) => Upd::Newer { ver, url, notes, at, asset, sum },
                Ok(None) => Upd::Latest { at },
                Err(e) => Upd::Err(e),
            };
            log(format!("cap nhat: {s:?}"));
            cx.set_global(UpdG(s));
            redraw(cx);
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::{is_local, newer, sha256_hex, verify_package};

    #[::core::prelude::v1::test]
    fn sha256_vectors() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
        assert!(!is_local("https://github.com/x/y/releases/tag/v1"));
        assert!(is_local("C:\\S.ynk-Setup-v1.0.26.exe"));
        assert!(is_local("CAI-DAT-S.ynk-1.0.25.zip"));
    }

    #[::core::prelude::v1::test]
    fn github_asset_url_is_not_local_and_versions_are_safe() {
        assert!(!is_local("https://github.com/Hong-Duc-Dev-Labs/synk/releases/download/v1.0.30/S.ynk-Setup-v1.0.30.exe"));
        assert!(super::safe_ver("1.0.30"));
        assert!(super::safe_ver("1.0.30-beta.1"));
        assert!(!super::safe_ver("../1.0.30"));
        assert!(!super::safe_ver("1.0.30/evil"));
        assert!(!super::safe_ver(""));
    }

    #[::core::prelude::v1::test]
    fn package_checksum_must_match() {
        let dir = std::env::temp_dir().join(format!("synk-checksum-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pkg = dir.join("S.ynk-Setup-v1.0.26.exe");
        std::fs::write(&pkg, b"installer-bytes").unwrap();
        let hash = sha256_hex(b"installer-bytes");
        std::fs::write(dir.join("checksums.txt"), format!("{hash}  S.ynk-Setup-v1.0.26.exe\n")).unwrap();
        assert!(verify_package(&pkg).is_ok());
        std::fs::write(&pkg, b"tampered").unwrap();
        assert!(verify_package(&pkg).is_err());
        std::fs::write(&pkg, b"installer-bytes").unwrap();
        std::fs::write(dir.join("checksums.txt"), "0000  other.exe\n").unwrap();
        assert!(verify_package(&pkg).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[::core::prelude::v1::test]
    fn release_assets_are_matched_by_expected_names() {
        let r = serde_json::json!({
            "assets": [
                {"name": "S.ynk-Setup-v1.0.30.exe", "browser_download_url": "https://example.test/setup.exe"},
                {"name": "checksums.txt", "browser_download_url": "https://example.test/checksums.txt"}
            ]
        });
        assert_eq!(super::asset_url(&r, "S.ynk-Setup-v1.0.30.exe").as_deref(), Some("https://example.test/setup.exe"));
        assert_eq!(super::asset_url(&r, "checksums.txt").as_deref(), Some("https://example.test/checksums.txt"));
        assert!(super::asset_url(&r, "other.exe").is_none());
    }
    #[::core::prelude::v1::test]
    fn size_comes_from_the_last_hop() {
        let h = "HTTP/1.1 302 Found\r\nContent-Length: 0\r\n\r\nHTTP/1.1 200 OK\r\ncontent-length: 52428800\r\n";
        assert_eq!(super::last_len(h), Some(52_428_800));
        assert_eq!(super::last_len("HTTP/1.1 200 OK\r\n"), None);
    }
    #[::core::prelude::v1::test]
    fn semver() {
        assert!(newer("1.0.0-alpha.2", "1.0.0-alpha.1"));
        assert!(newer("1.0.0-alpha.10", "1.0.0-alpha.9"));
        assert!(newer("1.0.0", "1.0.0-alpha.9"));
        assert!(newer("v1.1.0", "1.0.5"));
        assert!(!newer("1.0.0-alpha.1", "1.0.0-alpha.1"));
        assert!(!newer("0.9.0", "1.0.0-alpha.1"));
        assert!(newer("1.0.0-beta.1", "1.0.0-alpha.3"));
    }
}
