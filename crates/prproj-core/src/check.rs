//! Tự kiểm tra file sau khi chuyển - chạy trước khi ghi ra đĩa.

use std::collections::HashSet;
use std::sync::LazyLock;

use quick_xml::events::Event;
use quick_xml::Reader;
use regex::Regex;

use crate::lang::Problem;
use crate::steps;

static OBJECT_DEF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"Object(?:ID|UID)="([^"]+)""#).expect("regex định nghĩa"));
static OBJECT_REF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"Object(?:Ref|URef)="([^"]+)""#).expect("regex tham chiếu"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckReport {
    /// None = XML đọc trọn vẹn; Some(lỗi) = hỏng cấu trúc.
    pub xml_error: Option<String>,
    /// Tham chiếu tới đối tượng không có trong file (chỉ cảnh báo: file gốc đôi khi cũng có).
    pub dangling_refs: usize,
    /// Thẻ còn Version cao hơn Pr 2022 hiểu (chỉ tính khi đích là Pr 2022).
    pub over_pr2022: usize,
    /// AudioComponentChain còn thiếu trường bắt buộc (chỉ tính khi đích là Pr 2022).
    pub incomplete_chains: usize,
}

impl CheckReport {
    /// Lỗi chặn ghi file (cảnh báo không tính).
    pub fn blocking_problems(&self) -> Vec<Problem> {
        let mut v = Vec::new();
        if let Some(e) = &self.xml_error {
            v.push(Problem::BrokenXml(e.clone()));
        }
        if self.over_pr2022 > 0 {
            v.push(Problem::TagsNewerThanPr2022(self.over_pr2022));
        }
        if self.incomplete_chains > 0 {
            v.push(Problem::IncompleteAudioChains(self.incomplete_chains));
        }
        v
    }

    pub fn passed(&self) -> bool {
        self.blocking_problems().is_empty()
    }
}

fn xml_error(xml: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event() {
            Ok(Event::Eof) => return None,
            Ok(_) => {}
            Err(e) => return Some(format!("{e} (byte {})", reader.error_position())),
        }
    }
}

fn dangling_refs(xml: &str) -> usize {
    let defs: HashSet<&str> = OBJECT_DEF
        .captures_iter(xml)
        .map(|c| c.get(1).expect("nhóm 1").as_str())
        .collect();
    OBJECT_REF
        .captures_iter(xml)
        .filter(|c| !defs.contains(c.get(1).expect("nhóm 1").as_str()))
        .count()
}

pub fn check(xml: &str, target_pr2022: bool) -> CheckReport {
    CheckReport {
        xml_error: xml_error(xml),
        dangling_refs: dangling_refs(xml),
        over_pr2022: if target_pr2022 { steps::count_over_pr2022(xml) } else { 0 },
        incomplete_chains: if target_pr2022 { steps::count_incomplete_chains(xml) } else { 0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_broken_xml_and_dangling_refs() {
        let r = check(r#"<a><b ObjectRef="9"/></a>"#, false);
        assert!(r.xml_error.is_none());
        assert_eq!(r.dangling_refs, 1);
        let r = check("<a><b></a>", false);
        assert!(r.xml_error.is_some());
        assert!(!r.passed());
    }
}
