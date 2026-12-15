//! Lõi PrDown: đọc file Premiere `.prproj` (XML nén gzip), nhận phiên bản và chuyển giữa Pr 2022 và Pr 2026.
//!
//! Chiều Pr 2026 → Pr 2022 là chuỗi bước đã kiểm chứng bằng Premiere 22.2 thật (08/12/2026):
//! mọi bước sửa thẳng trên văn bản XML để giữ nguyên định dạng file Premiere ghi ra.

pub mod check;
pub mod convert;
pub mod info;
pub mod io;
pub mod lang;
pub mod relink;
pub mod steps;

use std::fmt;
use std::path::PathBuf;

pub use check::CheckReport;
pub use convert::{convert, convert_file, ConvertOptions, ConvertReport, StepLog, Target};
pub use info::{inspect, PrRelease, ProjectInfo};
pub use lang::{FormatIssue, Lang, Localized, Note, Problem, Step, Unsupported};
pub use relink::{RelinkMode, RelinkReport};

/// Lỗi của lõi PrDown. `Display` = tiếng Anh; UI/CLI gọi `.text(lang)` để hiện đúng ngôn ngữ.
#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Format(FormatIssue),
    Exists(PathBuf),
    Unsupported(Unsupported),
    CheckFailed(Vec<Problem>),
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

impl Localized for Error {
    fn text(&self, lang: Lang) -> String {
        match self {
            Error::Io(e) => lang.pick(format!("cannot read/write the file: {e}"), format!("không đọc/ghi được file: {e}")),
            Error::Format(i) => {
                let i = i.text(lang);
                lang.pick(format!("not a valid .prproj file: {i}"), format!("file không phải .prproj hợp lệ: {i}"))
            }
            Error::Exists(p) => lang.pick(
                format!("the output file already exists, not overwriting: {}", p.display()),
                format!("file đích đã tồn tại, không ghi đè: {}", p.display()),
            ),
            Error::Unsupported(u) => u.text(lang),
            Error::CheckFailed(ps) => {
                let ps = lang::join_problems(ps, lang);
                lang.pick(
                    format!("the converted file failed the self-check, nothing was written: {ps}"),
                    format!("file chuyển xong không qua được tự kiểm tra, không ghi ra: {ps}"),
                )
            }
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text(Lang::En))
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            _ => None,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
