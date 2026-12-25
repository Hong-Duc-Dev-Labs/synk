//! Cài đặt chung (`%LOCALAPPDATA%\S.ynk\chup.txt`, dạng `khoá=giá trị` mỗi dòng — giữ nguyên định dạng 0.9.0),
//! thư mục lưu ảnh / video và nhật ký số đo. Dời từ `capture.rs` (0.9.0) sang lõi ở 0.9.1.

use std::path::PathBuf;
use std::sync::Mutex;

pub fn settings_file() -> PathBuf {
    let d = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("S.ynk");
    let _ = std::fs::create_dir_all(&d);
    d.join("chup.txt")
}
pub fn setting(key: &str) -> Option<String> {
    std::fs::read_to_string(settings_file()).ok()?.lines().find_map(|l| l.strip_prefix(&format!("{key}=")).map(String::from))
}
pub fn set_setting(key: &str, val: &str) {
    let mut lines: Vec<String> = std::fs::read_to_string(settings_file()).unwrap_or_default().lines().filter(|l| !l.starts_with(&format!("{key}="))).map(String::from).collect();
    lines.push(format!("{key}={val}"));
    let _ = std::fs::write(settings_file(), lines.join("\n"));
}

/// ghi 1 dòng số đo vào %LOCALAPPDATA%\S.ynk\<file> (chup.log / dich.log), tối đa ~200 KB
/// Giờ nhắc tháo ổ cuối ngày, "HH:MM" (mặc định 17:30).
pub fn remind_at() -> String {
    setting("home_remind_at").filter(|v| minutes(v).is_some()).unwrap_or_else(|| "17:30".into())
}
/// Dời giờ nhắc đi `by` phút, vòng qua nửa đêm.
pub fn shift_remind(by: i32) {
    let now = minutes(&remind_at()).unwrap_or(0);
    let m = (now + by).rem_euclid(24 * 60);
    set_setting("home_remind_at", &format!("{:02}:{:02}", m / 60, m % 60));
}
fn minutes(v: &str) -> Option<i32> {
    let (h, m) = v.split_once(':')?;
    let (h, m) = (h.parse::<i32>().ok()?, m.parse::<i32>().ok()?);
    (v.len() == 5 && (0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}
#[cfg(test)]
mod remind_tests {
    use super::minutes;
    #[test]
    fn only_real_times_count() {
        assert_eq!(minutes("17:30"), Some(1050));
        assert_eq!((minutes("24:00"), minutes("7:30"), minutes("ab:cd"), minutes("")), (None, None, None, None));
    }
}

pub fn perf(file: &str, line: &str) {
    use std::io::Write;
    let p = settings_file().with_file_name(file);
    if std::fs::metadata(&p).map(|m| m.len() > 200_000).unwrap_or(false) {
        let _ = std::fs::remove_file(&p);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{} {line}", crate::cleanup::chrono_now());
    }
}

/// thư mục lưu ảnh / video (0.7.3: đổi được trong Cài đặt — khoá `savedir`; trống = Pictures\S.ynk). Nhớ tạm.
static SAVE_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
pub fn default_save_dir() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("Pictures").join("S.ynk")
}
pub fn save_dir() -> PathBuf {
    let mut g = SAVE_DIR.lock().unwrap();
    // thư mục nhớ tạm còn đó thì dùng; mất (vừa tháo ổ) thì tìm lại từ đầu
    if let Some(p) = g.as_ref().filter(|p| p.is_dir()) {
        return p.clone();
    }
    let custom = setting("savedir").filter(|s| !s.trim().is_empty()).map(PathBuf::from);
    let p = match custom {
        Some(c) if std::fs::create_dir_all(&c).is_ok() => c,
        Some(_) => {
            // thư mục riêng mất (rút ổ…) → tạm về mặc định; không nhớ, để cắm lại ổ là quay về thư mục riêng
            let d = default_save_dir();
            let _ = std::fs::create_dir_all(&d);
            return d;
        }
        None => default_save_dir(),
    };
    let _ = std::fs::create_dir_all(&p);
    *g = Some(p.clone());
    p
}
/// Cài đặt vừa đổi thư mục → đọc lại
pub fn reset_save_dir() {
    *SAVE_DIR.lock().unwrap() = None;
}
