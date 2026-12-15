//! Nhận phiên bản Premiere của một .prproj.
//!
//! Thứ Premiere kiểm tra khi mở là `Version` của thẻ `<Project ObjectID="1" ...>`:
//! Pr 2022 (22.2) = 40, Pr 2025 (25.6) = 43, Pr 2026 (26.5) = 45 - đo trên file thật 08/12/2026.

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

use crate::lang::{FormatIssue, Lang, Localized};
use crate::{Error, Result};

pub const PROJECT_CLASS_ID: &str = "62ad66dd-0dcd-42da-a660-6d8fbde94876";
pub const PR2022_PROJECT_VERSION: u32 = 40;
pub const PR2025_PROJECT_VERSION: u32 = 43;
pub const PR2026_PROJECT_VERSION: u32 = 45;

static PROJECT_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r#"<Project ObjectID="1" ClassID="{PROJECT_CLASS_ID}" Version="(\d+)""#))
        .expect("regex Project")
});
static BUILD_CREATED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<MZ\.BuildVersion\.Created>([^<]*)<").expect("regex Created"));
static BUILD_MODIFIED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<MZ\.BuildVersion\.Modified>([^<]*)<").expect("regex Modified"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrRelease {
    Pr2022,
    Pr2025,
    Pr2026,
    /// Số Version chưa gặp (Pr 2023/2024 hoặc bản mới hơn 2026).
    Unknown(u32),
}

impl PrRelease {
    pub fn from_project_version(v: u32) -> Self {
        match v {
            PR2022_PROJECT_VERSION => Self::Pr2022,
            PR2025_PROJECT_VERSION => Self::Pr2025,
            PR2026_PROJECT_VERSION => Self::Pr2026,
            other => Self::Unknown(other),
        }
    }
}

impl fmt::Display for PrRelease {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pr2022 => f.write_str("Pr 2022"),
            Self::Pr2025 => f.write_str("Pr 2025"),
            Self::Pr2026 => f.write_str("Pr 2026"),
            Self::Unknown(_) => f.write_str(&self.text(Lang::En)),
        }
    }
}

impl Localized for PrRelease {
    fn text(&self, lang: Lang) -> String {
        match self {
            Self::Unknown(v) => lang.pick(
                format!("unknown Premiere version (Project Version {v})"),
                format!("bản Premiere chưa biết (Project Version {v})"),
            ),
            other => other.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectInfo {
    pub project_version: u32,
    pub release: PrRelease,
    /// Ví dụ "22.2.0x128 - 28/11/2026 10:13:06 CH".
    pub created: Option<String>,
    pub modified: Option<String>,
}

impl ProjectInfo {
    /// Số build ngắn của lần lưu cuối, ví dụ "26.5.3x7".
    pub fn modified_build(&self) -> Option<&str> {
        self.modified.as_deref().and_then(|s| s.split(" - ").next())
    }
}

pub fn inspect(xml: &str) -> Result<ProjectInfo> {
    let project_version = PROJECT_TAG
        .captures(xml)
        .and_then(|c| c[1].parse().ok())
        .ok_or_else(|| Error::Format(FormatIssue::NoProjectVersion))?;
    let grab = |re: &Regex| re.captures(xml).map(|c| c[1].to_string());
    Ok(ProjectInfo {
        project_version,
        release: PrRelease::from_project_version(project_version),
        created: grab(&BUILD_CREATED),
        modified: grab(&BUILD_MODIFIED),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_release() {
        let xml = format!(
            r#"<PremiereData Version="3"><Project ObjectID="1" ClassID="{PROJECT_CLASS_ID}" Version="45">
            <MZ.BuildVersion.Modified>26.5.3x7 - 08/12/2026</MZ.BuildVersion.Modified>"#
        );
        let info = inspect(&xml).unwrap();
        assert_eq!(info.release, PrRelease::Pr2026);
        assert_eq!(info.modified_build(), Some("26.5.3x7"));
        assert!(info.created.is_none());
    }
}
