//! Trạng thái xác nhận trong dòng (destructive action / gỡ cài đặt) — thuần, đồng hồ tiêm được để test.
//! Lần Enter đầu bật xác nhận; Enter lần nữa trong thời hạn mới thực thi; hết hạn / Esc / đổi lựa chọn thì huỷ.

pub const ACTION_CONFIRM_MS: u64 = 4_500;
pub const UNINSTALL_CONFIRM_MS: u64 = 5_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmState {
    /// khoá mục đang chờ xác nhận (vd `action:shutdown`, hoặc `uninstall:<path>`)
    pub key: String,
    pub prompt: String,
    /// mốc hết hạn (ms, theo đồng hồ truyền vào)
    pub deadline_ms: u64,
}

impl ConfirmState {
    pub fn start(key: &str, prompt: &str, now_ms: u64, timeout_ms: u64) -> Self {
        Self { key: key.to_string(), prompt: prompt.to_string(), deadline_ms: now_ms.saturating_add(timeout_ms) }
    }

    pub fn alive(&self, now_ms: u64) -> bool {
        now_ms < self.deadline_ms
    }

    pub fn for_key(&self, key: &str) -> bool {
        self.key == key
    }
}

/// Các hành động hệ thống phá huỷ cần xác nhận trước khi chạy.
pub fn needs_action_confirm(id: &str) -> bool {
    matches!(id, "logoff" | "restart" | "shutdown")
}

pub fn action_confirm_prompt(title: &str) -> String {
    format!("Nhấn Enter lần nữa để {}… (Esc huỷ)", title.to_lowercase())
}

pub fn uninstall_confirm_prompt(app_name: &str) -> String {
    format!("Nhấn Enter lần nữa để gỡ {app_name}… (Esc huỷ)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmation_alive_until_deadline_and_key_bound() {
        let c = ConfirmState::start("action:shutdown", &action_confirm_prompt("Tắt máy"), 1000, 4500);
        assert!(c.alive(1000));
        assert!(c.alive(5499));
        assert!(!c.alive(5500), "hết hạn đúng mốc");
        assert!(!c.alive(9000));
        assert!(c.for_key("action:shutdown"));
        assert!(!c.for_key("action:restart"));
        assert_eq!(c.prompt, "Nhấn Enter lần nữa để tắt máy… (Esc huỷ)");
        // tràn số an toàn
        let c = ConfirmState::start("k", "p", u64::MAX - 10, 500);
        assert!(!c.alive(u64::MAX));
    }

    #[test]
    fn destructive_classification() {
        assert!(needs_action_confirm("logoff"));
        assert!(needs_action_confirm("restart"));
        assert!(needs_action_confirm("shutdown"));
        for id in ["lock", "sleep", "recycle", "mute", "screen-off", "snap-left", "cap-region", "snap-center"] {
            assert!(!needs_action_confirm(id), "{id} không cần xác nhận");
        }
    }

    #[test]
    fn uninstall_prompt_contains_name_and_timeout_is_five_seconds() {
        let p = uninstall_confirm_prompt("Notepad++");
        assert!(p.contains("Notepad++"));
        assert!(p.contains("Esc"));
        assert_eq!(UNINSTALL_CONFIRM_MS, 5000);
        assert_eq!(ACTION_CONFIRM_MS, 4500);
    }
}
