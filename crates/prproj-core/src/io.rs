//! Đọc / ghi file .prproj (gzip) và đặt tên file đích không trùng.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use regex::Regex;

use crate::lang::FormatIssue;
use crate::{Error, Result};

const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

/// Đọc file .prproj và trả về XML. Nhận cả file đã giải nén (XML thuần).
pub fn read_xml(path: &Path) -> Result<String> {
    let raw = fs::read(path)?;
    let bytes = if raw.starts_with(&GZIP_MAGIC) {
        let mut out = Vec::with_capacity(raw.len() * 12);
        GzDecoder::new(raw.as_slice())
            .read_to_end(&mut out)
            .map_err(|e| Error::Format(FormatIssue::Gzip(e.to_string())))?;
        out
    } else {
        raw
    };
    let xml = String::from_utf8(bytes).map_err(|_| Error::Format(FormatIssue::NotUtf8))?;
    if !xml.contains("<PremiereData") {
        return Err(Error::Format(FormatIssue::NoPremiereData));
    }
    Ok(xml)
}

/// Ghi XML ra file .prproj mới (gzip). Không bao giờ ghi đè: file đã có thì báo lỗi.
pub fn write_xml_new(path: &Path, xml: &str) -> Result<()> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => Error::Exists(path.to_path_buf()),
            _ => Error::Io(e),
        })?;
    let mut enc = GzEncoder::new(file, Compression::default());
    enc.write_all(xml.as_bytes())?;
    enc.finish()?.sync_all()?;
    Ok(())
}

static VERSION_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r" \(Pr\d{4}\)(?:_\d+)?$").expect("regex hậu tố"));

/// Tên file đích: `<tên gốc> (Pr2022).prproj` cạnh file gốc (hoặc trong `out_dir`).
/// Bỏ hậu tố phiên bản cũ nếu có; trùng tên thì thêm `_2`, `_3`…
pub fn output_path(input: &Path, out_dir: Option<&Path>, label: &str) -> PathBuf {
    let stem = input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let base = VERSION_SUFFIX.replace(&stem, "").into_owned();
    let dir = out_dir
        .map(Path::to_path_buf)
        .or_else(|| input.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let mut candidate = dir.join(format!("{base} ({label}).prproj"));
    let mut n = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{base} ({label})_{n}.prproj"));
        n += 1;
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_path_strips_old_suffix() {
        let p = output_path(Path::new("Z:/khong-co/x (Pr2026).prproj"), None, "Pr2022");
        assert_eq!(p, Path::new("Z:/khong-co").join("x (Pr2022).prproj"));
        let p = output_path(Path::new("Z:/khong-co/x (Pr2022)_3.prproj"), None, "Pr2026");
        assert_eq!(p.file_name().unwrap(), "x (Pr2026).prproj");
    }
}
