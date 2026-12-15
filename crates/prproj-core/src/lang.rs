//! Ngôn ngữ hiển thị (en / vi) và mọi câu chữ lõi trả ra cho UI / CLI.
//!
//! Lõi không trả chuỗi đã dịch: bước, ghi chú, lỗi, vấn đề tự kiểm tra là enum có kiểu; UI gọi
//! `.text(lang)`. `Display` của các kiểu này luôn là tiếng Anh (ngôn ngữ mặc định).

use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    Vi,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Vi];

    /// Chọn câu theo ngôn ngữ.
    pub fn pick<T>(self, en: T, vi: T) -> T {
        match self {
            Lang::En => en,
            Lang::Vi => vi,
        }
    }

    /// Tên ngôn ngữ viết bằng chính ngôn ngữ đó (cho ô chọn).
    pub fn native_name(self) -> &'static str {
        self.pick("English", "Tiếng Việt")
    }

    /// "en" / "vi" (cho cờ `--lang` của CLI).
    pub fn code(self) -> &'static str {
        self.pick("en", "vi")
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        match code.trim().to_ascii_lowercase().as_str() {
            "en" | "english" => Some(Lang::En),
            "vi" | "vn" | "vietnamese" => Some(Lang::Vi),
            _ => None,
        }
    }
}

/// Kiểu có câu chữ hiển thị theo ngôn ngữ.
pub trait Localized {
    fn text(&self, lang: Lang) -> String;
}

/// Cài `Display` = tiếng Anh cho các kiểu `Localized`.
macro_rules! display_en {
    ($($t:ty),*) => {$(
        impl fmt::Display for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.text(Lang::En))
            }
        }
    )*};
}

/// Một bước sửa trong chuỗi chuyển đổi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    SetProjectVersion(u32),
    ClampVersions,
    StripNewTags,
    FillEmptySettings,
    CleanProjectProps,
    FillAudioChainDefaults,
    RelinkMedia,
}

impl Localized for Step {
    fn text(&self, lang: Lang) -> String {
        match *self {
            Step::SetProjectVersion(v) => lang.pick(format!("Set Project Version to {v}"), format!("Đổi Project Version về {v}")),
            Step::ClampVersions => lang.pick("Lower tag versions to Pr 2022 level", "Hạ Version các thẻ về mức Pr 2022").into(),
            Step::StripNewTags => lang.pick("Remove tags Pr 2022 does not know", "Bỏ thẻ mới Pr 2022 không có").into(),
            Step::FillEmptySettings => lang.pick("Fill empty Video/AudioSettings", "Điền Video/AudioSettings rỗng").into(),
            Step::CleanProjectProps => lang.pick("Remove new Project properties", "Dọn thuộc tính Project mới").into(),
            Step::FillAudioChainDefaults => {
                lang.pick("Fill default AudioComponentChain fields", "Điền trường mặc định AudioComponentChain").into()
            }
            Step::RelinkMedia => lang.pick("Relink media paths", "Sửa đường dẫn media").into(),
        }
    }
}

/// Ghi chú kèm kết quả chuyển đổi (không chặn ghi file).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// Project Version giữa Pr 2022 và Pr 2026 nhưng không phải Pr 2025.
    UntestedTreatedAsPr2025(u32),
    /// Mới hơn Pr 2026.
    NewerThanPr2026(u32),
    /// Chiều 2022 → 2026.
    Pr2026UpgradesOnOpen,
}

impl Localized for Note {
    fn text(&self, lang: Lang) -> String {
        match *self {
            Note::UntestedTreatedAsPr2025(v) => lang.pick(
                format!("Project Version {v} has not been tested; handled like a Pr 2025 file (version number changed only)."),
                format!("Project Version {v} chưa từng thử; đã làm như file Pr 2025 (chỉ đổi số phiên bản)."),
            ),
            Note::NewerThanPr2026(v) => lang.pick(
                format!("Project Version {v} is newer than Pr 2026 and has not been tested - Pr 2022 may still find parts it cannot read."),
                format!("Project Version {v} mới hơn Pr 2026 - chưa từng thử, có thể còn chỗ Pr 2022 không đọc được."),
            ),
            Note::Pr2026UpgradesOnOpen => lang.pick(
                "Pr 2026 upgrades the file when it opens it (and asks to save a new copy) - PrDown only writes a copy and relinks media.",
                "Pr 2026 tự nâng cấp file khi mở (sẽ hỏi lưu bản mới) - PrDown chỉ chép ra bản mới và sửa đường dẫn media.",
            )
            .into(),
        }
    }
}

/// Vấn đề tự kiểm tra chặn việc ghi file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    BrokenXml(String),
    TagsNewerThanPr2022(usize),
    IncompleteAudioChains(usize),
}

impl Localized for Problem {
    fn text(&self, lang: Lang) -> String {
        match self {
            Problem::BrokenXml(e) => lang.pick(format!("broken XML: {e}"), format!("XML hỏng: {e}")),
            Problem::TagsNewerThanPr2022(n) => lang.pick(
                format!("{n} tags still have versions newer than Pr 2022"),
                format!("{n} thẻ còn phiên bản mới hơn Pr 2022"),
            ),
            Problem::IncompleteAudioChains(n) => lang.pick(
                format!("{n} AudioComponentChain entries still miss fields"),
                format!("{n} AudioComponentChain còn thiếu trường"),
            ),
        }
    }
}

/// Lý do file không phải .prproj đọc được.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatIssue {
    Gzip(String),
    NotUtf8,
    NoPremiereData,
    NoProjectVersion,
}

impl Localized for FormatIssue {
    fn text(&self, lang: Lang) -> String {
        match self {
            FormatIssue::Gzip(e) => lang.pick(format!("gzip decompression failed: {e}"), format!("giải nén gzip lỗi: {e}")),
            FormatIssue::NotUtf8 => lang.pick("content is not UTF-8", "nội dung không phải UTF-8").into(),
            FormatIssue::NoPremiereData => lang.pick("no <PremiereData> tag found", "không thấy thẻ <PremiereData>").into(),
            FormatIssue::NoProjectVersion => lang
                .pick("no <Project ObjectID=\"1\"> tag with a Version", "không thấy thẻ <Project ObjectID=\"1\"> có Version")
                .into(),
        }
    }
}

/// Chiều đổi không có nghĩa với file này.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsupported {
    AlreadyPr2022,
    OlderThanPr2022(u32),
    AlreadyPr2026,
}

impl Localized for Unsupported {
    fn text(&self, lang: Lang) -> String {
        match *self {
            Unsupported::AlreadyPr2022 => {
                lang.pick("The file is already Pr 2022; nothing to convert.", "File đã là Pr 2022, không cần chuyển.").into()
            }
            Unsupported::OlderThanPr2022(v) => lang.pick(
                format!("The file is older than Pr 2022 (Project Version {v}) - Pr 2022 opens it as is."),
                format!("File cũ hơn Pr 2022 (Project Version {v}) - Pr 2022 tự mở được."),
            ),
            Unsupported::AlreadyPr2026 => {
                lang.pick("The file is already Pr 2026; nothing to convert.", "File đã là Pr 2026, không cần chuyển.").into()
            }
        }
    }
}

display_en!(Step, Note, Problem, FormatIssue, Unsupported);

/// Nối danh sách vấn đề thành một câu.
pub fn join_problems(problems: &[Problem], lang: Lang) -> String {
    problems.iter().map(|p| p.text(lang)).collect::<Vec<_>>().join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_is_english() {
        assert_eq!(Step::RelinkMedia.to_string(), "Relink media paths");
        assert_eq!(Step::RelinkMedia.text(Lang::Vi), "Sửa đường dẫn media");
        assert_eq!(Unsupported::AlreadyPr2026.to_string(), "The file is already Pr 2026; nothing to convert.");
    }

    #[test]
    fn codes_round_trip() {
        for l in Lang::ALL {
            assert_eq!(Lang::from_code(l.code()), Some(l));
        }
        assert_eq!(Lang::from_code(" VI "), Some(Lang::Vi));
        assert_eq!(Lang::from_code("fr"), None);
        assert_eq!(Lang::default(), Lang::En);
    }

    #[test]
    fn lang_serializes_lowercase() {
        assert_eq!(serde_json::to_string(&Lang::Vi).unwrap(), "\"vi\"");
        assert_eq!(serde_json::from_str::<Lang>("\"en\"").unwrap(), Lang::En);
    }
}
