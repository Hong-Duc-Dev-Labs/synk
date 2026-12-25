//! Trạng thái xác nhận trong dòng (destructive action / gỡ cài đặt) — thuần, đồng hồ tiêm được để test.
//! Lần Enter đầu bật xác nhận; Enter lần nữa trong thời hạn mới thực thi; hết hạn / Esc / đổi lựa chọn thì huỷ.

pub const ACTION_CONFIRM_MS: u64 = 4_500;
pub const UNINSTALL_CONFIRM_MS: u64 = 5_000;
/// Lần kích hoạt thứ hai đến sớm hơn ngần này = nhấp đúp theo thói quen, không phải xác nhận.
pub const MIN_GAP_MS: u64 = 700;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmState {
    /// khoá mục đang chờ xác nhận (vd `action:shutdown`, hoặc `uninstall:<path>`)
    pub key: String,
    pub prompt: String,
    /// mốc hết hạn (ms, theo đồng hồ truyền vào)
    pub deadline_ms: u64,
    /// lúc bắt đầu hỏi
    pub asked_ms: u64,
}

impl ConfirmState {
    pub fn start(key: &str, prompt: &str, now_ms: u64, timeout_ms: u64) -> Self {
        Self { key: key.to_string(), prompt: prompt.to_string(), deadline_ms: now_ms.saturating_add(timeout_ms), asked_ms: now_ms }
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
    matches!(id, "logoff" | "restart" | "shutdown" | "recycle")
}

pub fn action_confirm_prompt(title: &str) -> String {
    format!("Nhấn Enter hoặc bấm lần nữa để {}… (Esc huỷ)", title.to_lowercase())
}

pub fn uninstall_confirm_prompt(app_name: &str) -> String {
    format!("Nhấn Enter lần nữa để gỡ {app_name}… (Esc huỷ)")
}

/// Quyết định khi kích hoạt một mục cần xác nhận: lần đầu (hoặc hết hạn / khác khoá) → bật chờ;
/// lần nữa đúng khoá còn hạn → cho phép thực thi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfirmDecision {
    Start(ConfirmState),
    Execute,
}

pub fn decide_confirm(existing: Option<&ConfirmState>, key: &str, prompt: &str, now_ms: u64, timeout_ms: u64) -> ConfirmDecision {
    match existing {
        Some(c) if c.for_key(key) && c.alive(now_ms) && now_ms.saturating_sub(c.asked_ms) < MIN_GAP_MS => ConfirmDecision::Start(c.clone()),
        Some(c) if c.for_key(key) && c.alive(now_ms) => ConfirmDecision::Execute,
        _ => ConfirmDecision::Start(ConfirmState::start(key, prompt, now_ms, timeout_ms)),
    }
}

/// Khoá của mục đích đang chờ xác nhận (nếu còn hạn và đúng khoá) — dùng để kiểm tra
/// `confirm_hit` thay vì dòng đang chọn.
pub fn pending_target<'a>(state: Option<&ConfirmState>, target_key: Option<&'a str>, now_ms: u64) -> Option<&'a str> {
    let c = state?;
    let k = target_key?;
    (c.alive(now_ms) && c.for_key(k)).then_some(k)
}

/// Sự kiện lặp phím (giữ phím) không được xác nhận / bắt đầu xác nhận phá huỷ:
/// đang chờ xác nhận thì bỏ mọi repeat; Enter / Ctrl+số repeat luôn bị bỏ.
pub fn should_ignore_repeat(is_held: bool, awaiting_confirm: bool, key: &str, ctrl: bool) -> bool {
    if !is_held {
        return false;
    }
    if awaiting_confirm {
        return true;
    }
    key == "enter" || (ctrl && key.len() == 1 && key.chars().all(|c| c.is_ascii_digit()))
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
        assert_eq!(c.prompt, "Nhấn Enter hoặc bấm lần nữa để tắt máy… (Esc huỷ)");
        // tràn số an toàn
        let c = ConfirmState::start("k", "p", u64::MAX - 10, 500);
        assert!(!c.alive(u64::MAX));
    }

    #[test]
    fn destructive_classification() {
        assert!(needs_action_confirm("logoff"));
        assert!(needs_action_confirm("restart"));
        assert!(needs_action_confirm("shutdown"));
        assert!(needs_action_confirm("recycle"), "dọn thùng rác là hành động phá huỷ, phải xác nhận");
        for id in ["lock", "sleep", "mute", "screen-off", "snap-left", "cap-region", "snap-center"] {
            assert!(!needs_action_confirm(id), "{id} không cần xác nhận");
        }
    }

    #[test]
    fn confirm_decision_timeout_key_and_repeat_rules() {
        let d1 = decide_confirm(None, "action:shutdown", "p", 1000, 4500);
        let ConfirmDecision::Start(c) = d1 else { panic!("lần đầu phải hỏi") };
        assert_eq!(c.key, "action:shutdown");
        assert_eq!(decide_confirm(Some(&c), "action:shutdown", "p", 2000, 4500), ConfirmDecision::Execute);
        assert_eq!(decide_confirm(Some(&c), "action:shutdown", "p", 1200, 4500), ConfirmDecision::Start(c.clone()), "nhấp đúp không được tính là xác nhận");
        assert!(matches!(decide_confirm(Some(&c), "action:restart", "p", 2000, 4500), ConfirmDecision::Start(_)), "khác khoá phải hỏi lại");
        let late = 1000 + 4500;
        assert!(matches!(decide_confirm(Some(&c), "action:shutdown", "p", late, 4500), ConfirmDecision::Start(_)), "hết hạn phải hỏi lại");
        // mục đích phải đúng khoá đã lưu, không lấy dòng đang chọn
        assert_eq!(pending_target(Some(&c), Some("action:shutdown"), 2000), Some("action:shutdown"));
        assert_eq!(pending_target(Some(&c), Some("action:restart"), 2000), None);
        assert_eq!(pending_target(Some(&c), Some("action:shutdown"), late), None);
        assert_eq!(pending_target(None, Some("action:shutdown"), 2000), None);
        assert_eq!(pending_target(Some(&c), None, 2000), None);
        // repeat: Enter / Ctrl+số luôn bỏ; đang chờ xác nhận bỏ mọi repeat; mũi tên repeat vẫn dùng được
        assert!(should_ignore_repeat(true, false, "enter", false));
        assert!(should_ignore_repeat(true, true, "enter", false));
        assert!(should_ignore_repeat(true, true, "down", false));
        assert!(should_ignore_repeat(true, false, "1", true));
        assert!(!should_ignore_repeat(false, true, "enter", false), "nhấn mới (không repeat) mới xác nhận");
        assert!(!should_ignore_repeat(true, false, "down", false));
        assert!(!should_ignore_repeat(true, false, "1", false));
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
