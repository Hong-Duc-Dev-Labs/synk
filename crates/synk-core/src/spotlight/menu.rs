//! Menu hành động cho một dòng kết quả Spotlight (thuần dữ liệu + vài lệnh shell).
//! `menu_items` quyết định hành động theo loại kết quả; phần kiểm tra đích thuần chuỗi có test.

use std::path::Path;

use super::{has_uri_scheme, is_shell_target, HitKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAction {
    Open,
    Reveal,
    CopyPath,
    CopyName,
    RunAsAdmin,
    Pin,
    Unpin,
    Hide,
    SetAlias,
    ClearAlias,
    CopyResult,
    CopyLink,
    /// dán nội dung mục (bộ nhớ tạm / thao tác nhanh / snippet / emoji) vào cửa sổ trước đó
    Paste,
    /// ghim / bỏ ghim mục lịch sử bộ nhớ tạm
    ClipPin,
    ClipUnpin,
    /// xoá mục khỏi lịch sử bộ nhớ tạm
    ClipDelete,
    /// gỡ cài đặt ứng dụng (có xác nhận)
    Uninstall,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub action: RowAction,
    pub label: String,
}

impl MenuItem {
    fn new(action: RowAction, label: &str) -> Self {
        Self { action, label: label.to_string() }
    }
}

/// Đích là đường dẫn tệp thật (không phải `shell:` hay URI).
pub fn is_file_path_target(target: &str) -> bool {
    let t = target.trim().trim_matches('"');
    if t.is_empty() || is_shell_target(t) || has_uri_scheme(t) {
        return false;
    }
    let b = t.as_bytes();
    let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/');
    let unc = t.starts_with(r"\\") || t.starts_with("//");
    drive || unc || t.contains('\\') || t.contains('/')
}

/// Chỉ chạy quyền admin cho tệp `.exe` / `.lnk` thật; ẩn với `shell:`, URI, URL.
pub fn can_run_as_admin(target: &str) -> bool {
    if !is_file_path_target(target) {
        return false;
    }
    let low = target.trim().trim_matches('"').to_ascii_lowercase();
    low.ends_with(".exe") || low.ends_with(".lnk")
}

/// Tên tệp để "Chép tên" (rỗng/không có thì trả nguyên chuỗi).
pub fn target_file_name(target: &str) -> String {
    let t = target.trim().trim_matches('"');
    Path::new(t)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| t.to_string())
}

/// Danh sách hành động của menu theo loại kết quả.
pub fn menu_items(kind: HitKind, payload: &str, favorite: bool, has_alias: bool) -> Vec<MenuItem> {
    let mut v: Vec<MenuItem> = Vec::new();
    let alias_items = |v: &mut Vec<MenuItem>| {
        v.push(MenuItem::new(RowAction::SetAlias, if has_alias { "Sửa bí danh…" } else { "Đặt bí danh…" }));
        if has_alias {
            v.push(MenuItem::new(RowAction::ClearAlias, "Xoá bí danh"));
        }
    };
    match kind {
        HitKind::App => {
            v.push(MenuItem::new(RowAction::Open, "Mở"));
            if is_file_path_target(payload) {
                v.push(MenuItem::new(RowAction::Reveal, "Mở thư mục chứa"));
            }
            v.push(MenuItem::new(RowAction::CopyPath, "Chép đường dẫn"));
            if can_run_as_admin(payload) {
                v.push(MenuItem::new(RowAction::RunAsAdmin, "Chạy quyền admin"));
            }
            v.push(MenuItem::new(if favorite { RowAction::Unpin } else { RowAction::Pin }, if favorite { "Bỏ ghim" } else { "Ghim" }));
            v.push(MenuItem::new(RowAction::Hide, "Ẩn khỏi tìm kiếm"));
            alias_items(&mut v);
            if super::uninstall::is_uninstall_eligible(payload) {
                v.push(MenuItem::new(RowAction::Uninstall, "Gỡ cài đặt…"));
            }
        }
        HitKind::Action => {
            v.push(MenuItem::new(RowAction::Open, "Chạy"));
            v.push(MenuItem::new(if favorite { RowAction::Unpin } else { RowAction::Pin }, if favorite { "Bỏ ghim" } else { "Ghim" }));
            v.push(MenuItem::new(RowAction::Hide, "Ẩn khỏi tìm kiếm"));
            alias_items(&mut v);
        }
        HitKind::Path => {
            v.push(MenuItem::new(RowAction::Open, "Mở"));
            if is_file_path_target(payload) {
                v.push(MenuItem::new(RowAction::Reveal, "Mở thư mục chứa"));
            }
            v.push(MenuItem::new(RowAction::CopyPath, "Chép đường dẫn"));
            v.push(MenuItem::new(RowAction::CopyName, "Chép tên"));
        }
        HitKind::File => {
            v.push(MenuItem::new(RowAction::Open, "Mở"));
            v.push(MenuItem::new(RowAction::Reveal, "Mở thư mục chứa"));
            v.push(MenuItem::new(RowAction::CopyPath, "Chép đường dẫn"));
            v.push(MenuItem::new(RowAction::CopyName, "Chép tên"));
        }
        HitKind::Url | HitKind::Web => {
            v.push(MenuItem::new(RowAction::Open, "Mở"));
            v.push(MenuItem::new(RowAction::CopyLink, "Chép liên kết"));
        }
        HitKind::Calc => {
            v.push(MenuItem::new(RowAction::CopyResult, "Chép kết quả"));
        }
        HitKind::Clip => {
            v.push(MenuItem::new(RowAction::Paste, "Dán"));
            v.push(MenuItem::new(RowAction::CopyResult, "Chép lại"));
            v.push(MenuItem::new(if favorite { RowAction::ClipUnpin } else { RowAction::ClipPin }, if favorite { "Bỏ ghim" } else { "Ghim" }));
            v.push(MenuItem::new(RowAction::ClipDelete, "Xoá khỏi lịch sử"));
        }
        HitKind::Quick | HitKind::Snippet | HitKind::Emoji => {
            v.push(MenuItem::new(RowAction::Paste, "Dán"));
            v.push(MenuItem::new(RowAction::CopyResult, if kind == HitKind::Emoji { "Chép biểu tượng" } else { "Chép lại" }));
        }
        HitKind::Command => {
            v.push(MenuItem::new(RowAction::Open, "Chạy"));
            v.push(MenuItem::new(RowAction::CopyResult, "Chép lệnh"));
        }
    }
    v
}

fn is_drive_root(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

/// Chuẩn hoá đường dẫn để mở thư mục chứa: bỏ ngoặc kép bao ngoài, đổi `/` thành `\`,
/// và bỏ `\` ở cuối (trừ gốc ổ như `C:\`) để không làm hỏng tham số shell.
pub fn normalize_reveal_target(target: &str) -> String {
    let mut s = target.trim().trim_matches('"').replace('/', "\\");
    while s.ends_with('\\') && !is_drive_root(&s) {
        s.pop();
    }
    s
}

/// Mở Explorer và chọn tệp / thư mục đích bằng shell API (an toàn với mọi ký tự đường dẫn).
pub fn shell_reveal(target: &str) -> Result<(), String> {
    if !is_file_path_target(target) {
        return Err(format!("Không phải đường dẫn tệp: {target}"));
    }
    let clean = normalize_reveal_target(target);
    if clean.is_empty() {
        return Err(format!("Không phải đường dẫn tệp: {target}"));
    }
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems};
    let wide: Vec<u16> = clean.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let pidl = ILCreateFromPathW(PCWSTR(wide.as_ptr()));
        if pidl.is_null() {
            return Err(format!("Không mở được thư mục chứa: {clean}"));
        }
        let r = SHOpenFolderAndSelectItems(pidl, None, 0);
        ILFree(Some(pidl));
        r.map_err(|e| format!("Không mở được thư mục chứa: {e}"))
    }
}

/// Chạy tệp `.exe` / `.lnk` với quyền Administrator (ShellExecuteW `runas`).
pub fn shell_run_as_admin(target: &str) -> Result<(), String> {
    if !can_run_as_admin(target) {
        return Err(format!("Không chạy quyền admin cho đích này: {target}"));
    }
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (op, f) = (wide("runas"), wide(target.trim().trim_matches('"')));
    let r = unsafe { ShellExecuteW(None, PCWSTR(op.as_ptr()), PCWSTR(f.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if (r.0 as isize) <= 32 {
        return Err(format!("Windows không chạy được với quyền admin: {target}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::uninstall::is_uninstall_eligible;
    use super::*;

    fn actions(kind: HitKind, payload: &str, fav: bool, alias: bool) -> Vec<RowAction> {
        menu_items(kind, payload, fav, alias).into_iter().map(|m| m.action).collect()
    }

    #[test]
    fn app_menu_actions_follow_target_kind() {
        let exe = r"C:\Program Files\App\app.exe";
        let a = actions(HitKind::App, exe, false, false);
        assert_eq!(
            a,
            vec![
                RowAction::Open,
                RowAction::Reveal,
                RowAction::CopyPath,
                RowAction::RunAsAdmin,
                RowAction::Pin,
                RowAction::Hide,
                RowAction::SetAlias,
                RowAction::Uninstall
            ]
        );
        let lnk = r"C:\Start\Google Chrome.lnk";
        assert!(actions(HitKind::App, lnk, false, false).contains(&RowAction::RunAsAdmin));

        // shell:AppsFolder và URI game: ẩn mở thư mục chứa + chạy admin
        let store = r"shell:AppsFolder\Claude_x!Claude";
        let a = actions(HitKind::App, store, false, false);
        assert!(!a.contains(&RowAction::Reveal));
        assert!(!a.contains(&RowAction::RunAsAdmin));
        assert!(a.contains(&RowAction::CopyPath));
        assert!(a.contains(&RowAction::Open));
        assert!(a.contains(&RowAction::Uninstall), "AppsFolder gỡ được qua đối chiếu registry");

        let steam = "steam://rungameid/570";
        let a = actions(HitKind::App, steam, true, true);
        assert!(!a.contains(&RowAction::Reveal));
        assert!(!a.contains(&RowAction::RunAsAdmin));
        assert!(!a.contains(&RowAction::Uninstall), "URI game không có gỡ cài đặt");
        assert!(a.contains(&RowAction::Unpin), "đang ghim thì hiện Bỏ ghim");
        assert!(a.contains(&RowAction::ClearAlias), "có bí danh thì hiện Xoá bí danh");
        assert!(is_uninstall_eligible(exe));
        assert!(is_uninstall_eligible(lnk));
    }

    #[test]
    fn new_kind_menus_and_manifest_labels() {
        let a = actions(HitKind::Clip, "abc123", true, false);
        assert_eq!(a, vec![RowAction::Paste, RowAction::CopyResult, RowAction::ClipUnpin, RowAction::ClipDelete]);
        let a = actions(HitKind::Clip, "abc123", false, false);
        assert!(a.contains(&RowAction::ClipPin));
        assert_eq!(actions(HitKind::Quick, "x", false, false), vec![RowAction::Paste, RowAction::CopyResult]);
        assert_eq!(actions(HitKind::Snippet, "x", false, false), vec![RowAction::Paste, RowAction::CopyResult]);
        assert_eq!(actions(HitKind::Emoji, "😀", false, false), vec![RowAction::Paste, RowAction::CopyResult]);
        assert_eq!(actions(HitKind::Command, "cmd:echo hi", false, false), vec![RowAction::Open, RowAction::CopyResult]);
        assert_eq!(actions(HitKind::File, r"C:\tmp\a.txt", false, false), vec![RowAction::Open, RowAction::Reveal, RowAction::CopyPath, RowAction::CopyName]);
    }

    #[test]
    fn other_kinds_menu_actions() {
        assert_eq!(
            actions(HitKind::Action, "cap-region", false, false),
            vec![RowAction::Open, RowAction::Pin, RowAction::Hide, RowAction::SetAlias]
        );
        assert_eq!(
            actions(HitKind::Path, r"C:\tmp\notes.txt", false, false),
            vec![RowAction::Open, RowAction::Reveal, RowAction::CopyPath, RowAction::CopyName]
        );
        assert_eq!(actions(HitKind::Url, "https://example.com", false, false), vec![RowAction::Open, RowAction::CopyLink]);
        assert_eq!(actions(HitKind::Web, "https://google.com/?q=a", false, false), vec![RowAction::Open, RowAction::CopyLink]);
        assert_eq!(actions(HitKind::Calc, "4", false, false), vec![RowAction::CopyResult]);

        let items = menu_items(HitKind::App, r"C:\a\b.exe", true, false);
        assert_eq!(items.iter().find(|i| i.action == RowAction::Unpin).unwrap().label, "Bỏ ghim");
        assert_eq!(items.iter().find(|i| i.action == RowAction::SetAlias).unwrap().label, "Đặt bí danh…");
    }

    #[test]
    fn reveal_path_normalization_handles_separators_and_trailing_backslash() {
        assert_eq!(normalize_reveal_target(r"  C:/Program Files/App/app.exe "), r"C:\Program Files\App\app.exe");
        assert_eq!(normalize_reveal_target("\"C:\\Folder\\\""), r"C:\Folder");
        assert_eq!(normalize_reveal_target(r"C:\Folder\\"), r"C:\Folder");
        assert_eq!(normalize_reveal_target(r"C:\"), r"C:\", "gốc ổ giữ nguyên");
        assert_eq!(normalize_reveal_target("C:/"), r"C:\");
        assert_eq!(normalize_reveal_target(r"\\server\share\dir\"), r"\\server\share\dir");
        assert_eq!(normalize_reveal_target("//server/share/dir/"), r"\\server\share\dir");
        assert_eq!(normalize_reveal_target(r"C:\Folder With, Comma\file.txt"), r"C:\Folder With, Comma\file.txt");
    }

    #[test]
    fn admin_target_check_is_strict() {
        assert!(can_run_as_admin(r"C:\Program Files\App\app.exe"));
        assert!(can_run_as_admin("c:\\x\\Shortcut.LNK"));
        assert!(!can_run_as_admin(r"shell:AppsFolder\Claude_x!Claude"));
        assert!(!can_run_as_admin("steam://rungameid/570"));
        assert!(!can_run_as_admin("https://example.com/a.exe"));
        assert!(!can_run_as_admin(r"C:\Program Files\App\app.exe".replace(".exe", ".txt").as_str()));
        assert!(!can_run_as_admin("app.exe"), "không có đường dẫn đầy đủ");
        assert!(!can_run_as_admin(""));
        assert!(is_file_path_target(r"\\server\share\file.lnk"));
        assert!(!is_file_path_target("C:relative.exe"));
        assert!(!is_file_path_target("notepad.exe"));
        assert_eq!(target_file_name(r"C:\tmp\notes.txt"), "notes.txt");
        assert_eq!(target_file_name(r"C:\tmp\a b.docx"), "a b.docx");
        assert_eq!(target_file_name("steam://rungameid/570"), "570");
    }
}
