//! Sửa đường dẫn media để mở lên không bị offline.
//! Chỉ sửa nội dung thẻ `<FilePath>` và `<ActualMediaFilePath>`; đường dẫn cache (cfa/pek) để
//! nguyên - Premiere tự tạo lại.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use regex::{Captures, Regex};

static MEDIA_PATH_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"<(FilePath|ActualMediaFilePath)>([^<]*)</(?:FilePath|ActualMediaFilePath)>")
        .expect("regex đường dẫn media")
});

const LONG_PATH_PREFIX: &str = r"\\?\";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelinkMode {
    /// Giữ nguyên đường dẫn.
    Off,
    /// Media không có ở đường dẫn cũ mà có file cùng tên cạnh .prproj → trỏ về đó.
    Auto,
    /// Thay tiền tố đường dẫn (không phân biệt hoa thường), ví dụ `C:\Users\User\` → `C:\Users\Admin\`.
    Prefix { from: String, to: String },
    /// (S.ynk 1.0.7) Media không có ở đường dẫn cũ → tìm file cùng tên trong thư mục người dùng chọn (kể cả thư mục con).
    /// Bảng tên file (chữ thường) → đường dẫn dựng sẵn 1 lần bằng [`index_dir`].
    Index(Arc<HashMap<String, String>>),
}

/// Dựng bảng tên file (chữ thường) → đường dẫn đầy đủ cho mọi file trong `dir` (đệ quy, tối đa `max` file).
/// Trùng tên ở nhiều thư mục: giữ file gần gốc nhất (duyệt theo chiều rộng). Trả (bảng, đã cắt vì quá `max`).
pub fn index_dir(dir: &Path, max: usize) -> (HashMap<String, String>, bool) {
    let mut map = HashMap::new();
    let mut queue = std::collections::VecDeque::from([dir.to_path_buf()]);
    let mut n = 0usize;
    while let Some(d) = queue.pop_front() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                queue.push_back(e.path());
            } else if ft.is_file() {
                n += 1;
                if n > max {
                    return (map, true);
                }
                map.entry(e.file_name().to_string_lossy().to_lowercase()).or_insert_with(|| e.path().to_string_lossy().into_owned());
            }
        }
    }
    (map, false)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RelinkReport {
    /// Số đường dẫn media khác nhau trong file.
    pub total: usize,
    /// Đã có sẵn ở đường dẫn cũ.
    pub found: usize,
    /// cũ → mới
    pub changed: BTreeMap<String, String>,
    /// Không tìm thấy ở đâu (sau khi sửa).
    pub missing: Vec<String>,
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Bỏ tiền tố `\\?\` để kiểm tra trên đĩa.
fn plain(path: &str) -> &str {
    path.strip_prefix(LONG_PATH_PREFIX).unwrap_or(path)
}

/// Media tổng hợp (Graphic, title "Upgraded"...) ghi mã số vào `<FilePath>` - không phải đường dẫn.
fn looks_like_path(s: &str) -> bool {
    s.contains(['\\', '/', ':'])
}

fn file_name_of(path: &str) -> Option<&str> {
    path.rsplit(['\\', '/']).next().filter(|s| !s.is_empty())
}

fn starts_with_ci(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len()
        && s.is_char_boundary(prefix.len())
        && s[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// Tính đường dẫn mới cho một đường dẫn cũ (đã bỏ escape). None = không đổi.
fn remap(old: &str, mode: &RelinkMode, project_dir: &Path) -> Option<String> {
    let p = plain(old);
    match mode {
        RelinkMode::Off => None,
        RelinkMode::Auto => {
            if Path::new(p).exists() {
                return None;
            }
            let candidate: PathBuf = project_dir.join(file_name_of(p)?);
            candidate.exists().then(|| candidate.to_string_lossy().into_owned())
        }
        RelinkMode::Prefix { from, to } => {
            starts_with_ci(p, from).then(|| format!("{to}{}", &p[from.len()..]))
        }
        RelinkMode::Index(map) => {
            if Path::new(p).exists() {
                return None;
            }
            map.get(&file_name_of(p)?.to_lowercase()).cloned()
        }
    }
}

pub fn relink(xml: &str, mode: &RelinkMode, project_dir: &Path) -> (String, RelinkReport) {
    let mut report = RelinkReport::default();
    let mut seen: BTreeMap<String, Option<String>> = BTreeMap::new();
    for c in MEDIA_PATH_TAG.captures_iter(xml) {
        let old = xml_unescape(&c[2]);
        if !looks_like_path(&old) || seen.contains_key(&old) {
            continue;
        }
        let new = remap(&old, mode, project_dir);
        seen.insert(old, new);
    }
    report.total = seen.len();
    for (old, new) in &seen {
        let final_path = new.as_deref().unwrap_or(plain(old));
        if let Some(n) = new {
            report.changed.insert(old.clone(), n.clone());
        }
        if Path::new(final_path).exists() {
            if new.is_none() {
                report.found += 1;
            }
        } else {
            report.missing.push(final_path.to_string());
        }
    }
    if report.changed.is_empty() {
        return (xml.to_string(), report);
    }
    let out = MEDIA_PATH_TAG.replace_all(xml, |c: &Captures| {
        let old = xml_unescape(&c[2]);
        match report.changed.get(&old) {
            Some(new) => format!("<{0}>{1}</{0}>", &c[1], xml_escape(new)),
            None => c[0].to_string(),
        }
    });
    (out.into_owned(), report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_mode_rewrites_both_tags_case_insensitive() {
        let xml = r"<FilePath>\\?\C:\Users\User\a &amp; b.mp4</FilePath><ActualMediaFilePath>c:\users\user\a &amp; b.mp4</ActualMediaFilePath><PeakFilePath>C:\Users\User\x.pek</PeakFilePath>";
        let mode = RelinkMode::Prefix { from: r"C:\Users\User\".into(), to: r"D:\M\".into() };
        let (out, rep) = relink(xml, &mode, Path::new("."));
        assert_eq!(rep.total, 2);
        assert_eq!(rep.changed.len(), 2);
        assert!(out.contains(r"<FilePath>D:\M\a &amp; b.mp4</FilePath>"));
        assert!(out.contains(r"<ActualMediaFilePath>D:\M\a &amp; b.mp4</ActualMediaFilePath>"));
        assert!(out.contains(r"<PeakFilePath>C:\Users\User\x.pek</PeakFilePath>"), "cache để nguyên");
    }

    #[test]
    fn auto_mode_finds_file_next_to_project() {
        let dir = std::env::temp_dir().join("prdown_relink_test");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("clip.mov"), b"x").unwrap();
        let xml = r"<FilePath>\\?\Q:\khong\co\clip.mov</FilePath><FilePath>Q:\khong\co\mat.mov</FilePath><FilePath>1196574294</FilePath>";
        let (out, rep) = relink(xml, &RelinkMode::Auto, &dir);
        assert_eq!(rep.changed.len(), 1);
        assert_eq!(rep.missing, vec![r"Q:\khong\co\mat.mov".to_string()]);
        assert!(out.contains(&dir.join("clip.mov").to_string_lossy().into_owned()));
    }

    #[test]
    fn index_mode_finds_file_in_subfolder_any_case() {
        let dir = std::env::temp_dir().join("prdown_index_test");
        std::fs::create_dir_all(dir.join("a").join("b")).unwrap();
        std::fs::write(dir.join("a").join("b").join("Clip.MOV"), b"x").unwrap();
        let (map, cut) = index_dir(&dir, 1000);
        assert!(!cut);
        let xml = r"<FilePath>Q:\cu\clip.mov</FilePath><FilePath>Q:\cu\mat.mov</FilePath>";
        let (out, rep) = relink(xml, &RelinkMode::Index(Arc::new(map)), Path::new("."));
        assert_eq!(rep.changed.len(), 1);
        assert_eq!(rep.missing, vec![r"Q:\cu\mat.mov".to_string()]);
        assert!(out.contains("Clip.MOV"));
    }
}
