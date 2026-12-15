//! Các bước sửa XML để Pr 2022 mở được file Pr 2026. Port 1-1 từ script Python đã kiểm chứng
//! (`Downloads\Fix PR\scripts\`: down, clampall, fullconv, stripD, fillsettings, fixproj, fillchain).
//! Mỗi bước trả về (XML mới, số chỗ đã sửa).

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::info::PROJECT_CLASS_ID;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|e| panic!("regex sai `{pattern}`: {e}"))
}

// ---------------------------------------------------------------- bảng phiên bản Pr 2022

/// Version cao nhất từng thấy trong các file Pr 2022 (22.2.0x128) trên máy người dùng.
/// Khoá: `C:<ClassID>` cho thẻ có ClassID, `T:<tên thẻ>` cho thẻ con không có ClassID.
static PR2022_VERSIONS: LazyLock<HashMap<String, u32>> = LazyLock::new(|| {
    let raw: serde_json::Value =
        serde_json::from_str(include_str!("../data/pr2022_versions.json")).expect("bảng phiên bản JSON");
    raw.as_object()
        .expect("bảng phiên bản là object")
        .iter()
        .map(|(k, v)| (k.clone(), v[1].as_u64().expect("Version là số") as u32))
        .collect()
});

static VERSION_ATTR: LazyLock<Regex> =
    LazyLock::new(|| re(r#"<([A-Za-z_][A-Za-z0-9_.]*)((?:\s+[A-Za-z]+="[^"]*")*?)\s+Version="(\d+)""#));
static CLASS_ID_ATTR: LazyLock<Regex> = LazyLock::new(|| re(r#"ClassID="([0-9a-f-]+)""#));

/// Version tối đa Pr 2022 hiểu cho một thẻ (None = thẻ Pr 2022 chưa từng ghi).
fn pr2022_max_version(tag: &str, attrs: &str) -> Option<u32> {
    let key = match CLASS_ID_ATTR.captures(attrs) {
        Some(c) => format!("C:{}", &c[1]),
        None => format!("T:{tag}"),
    };
    PR2022_VERSIONS.get(&key).copied()
}

// ---------------------------------------------------------------- 1. Project Version

static PROJECT_VERSION: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(r#"(<Project ObjectID="1" ClassID="{PROJECT_CLASS_ID}" Version=")(\d+)(")"#))
});

/// Bước 1: đổi `Version` của thẻ Project (thứ Premiere kiểm tra khi mở).
pub fn set_project_version(xml: &str, version: u32) -> (String, usize) {
    let mut n = 0;
    let out = PROJECT_VERSION.replacen(xml, 1, |c: &Captures| {
        n += 1;
        format!("{}{version}{}", &c[1], &c[3])
    });
    (out.into_owned(), n)
}

// ---------------------------------------------------------------- 2. hạ Version mọi thẻ

/// Bước 2: hạ `Version` của mọi thẻ (cả class lẫn thẻ con) về mức cao nhất Pr 2022 từng ghi.
pub fn clamp_versions(xml: &str) -> (String, usize) {
    let mut n = 0;
    let out = VERSION_ATTR.replace_all(xml, |c: &Captures| {
        let whole = c.get(0).expect("nhóm 0");
        let ver = c.get(3).expect("nhóm 3");
        let v: u32 = ver.as_str().parse().unwrap_or(0);
        match pr2022_max_version(&c[1], &c[2]) {
            Some(max) if v > max => {
                n += 1;
                // giữ nguyên mọi thứ trước số Version, chỉ thay số
                format!("{}{max}\"", &whole.as_str()[..ver.start() - whole.start()])
            }
            _ => whole.as_str().to_string(),
        }
    });
    (out.into_owned(), n)
}

/// Số thẻ còn Version cao hơn bảng Pr 2022 (dùng cho tự kiểm tra).
pub fn count_over_pr2022(xml: &str) -> usize {
    VERSION_ATTR
        .captures_iter(xml)
        .filter(|c| {
            let v: u32 = c[3].parse().unwrap_or(0);
            matches!(pr2022_max_version(&c[1], &c[2]), Some(max) if v > max)
        })
        .count()
}

// ---------------------------------------------------------------- 3. bỏ thẻ mới

/// Thẻ chỉ Pr 2025/2026 mới ghi; Pr 2022 không hiểu.
pub const NEW_TAGS: [&str; 7] = [
    "CCFileModTime",
    "IsFrameRectOverridden",
    "IsPAROverridden",
    "OverriddenFrameRect",
    "MZ.TrackName",
    "SecondaryIndex",
    "RangeLocked",
];

static NEW_TAG_RES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    NEW_TAGS
        .iter()
        .map(|t| re(&format!(r"\s*<{0}>[^<]*</{0}>", regex::escape(t))))
        .collect()
});

/// Hiệu ứng cấp sequence (mới ở Pr 26): `<ComponentOwner>` ngay trước `</VideoTrackGroup>`.
static SEQUENCE_COMPONENT_OWNER: LazyLock<Regex> = LazyLock::new(|| {
    re(r#"\s*<ComponentOwner Version="1">\s*<Components ObjectRef="\d+"/>\s*</ComponentOwner>(\s*</VideoTrackGroup>)"#)
});

/// Bước 3: bỏ các thẻ Pr 2022 không có + hiệu ứng cấp sequence.
pub fn strip_new_tags(xml: &str) -> (String, usize) {
    let mut out = xml.to_string();
    let mut n = 0;
    for r in NEW_TAG_RES.iter() {
        n += r.find_iter(&out).count();
        out = r.replace_all(&out, "").into_owned();
    }
    n += SEQUENCE_COMPONENT_OWNER.find_iter(&out).count();
    out = SEQUENCE_COMPONENT_OWNER.replace_all(&out, "${1}").into_owned();
    (out, n)
}

// ---------------------------------------------------------------- 4. điền Video/AudioSettings rỗng

static EMPTY_VIDEO_SETTINGS: LazyLock<Regex> = LazyLock::new(|| {
    re(r#"(<VideoSettings ObjectID="\d+" ClassID="58474264-30c4-43a2-bba5-dc0812df8a3a" Version="\d+">)\s*(</VideoSettings>)"#)
});
static EMPTY_AUDIO_SETTINGS: LazyLock<Regex> = LazyLock::new(|| {
    re(r#"(<AudioSettings ObjectID="\d+" ClassID="6baf5521-b132-4634-840e-13cec5bc86a4" Version="\d+">)\s*(</AudioSettings>)"#)
});
const DEFAULT_VIDEO_SETTINGS: &str = "\n\t\t<FrameRate>8475667200</FrameRate>\n\t\t<FrameSize>0,0,720,480</FrameSize>\n\t\t<PixelAspectRatio>10,11</PixelAspectRatio>\n\t\t<MaximumBitDepth>false</MaximumBitDepth>\n\t";
const DEFAULT_AUDIO_SETTINGS: &str = "\n\t\t<FrameRate>5292000</FrameRate>\n\t\t<ChannelType>1</ChannelType>\n\t";

/// Bước 4: Pr 26 để rỗng VideoSettings/AudioSettings mặc định; điền lại đúng giá trị mọi file Pr 2022 ghi.
pub fn fill_empty_settings(xml: &str) -> (String, usize) {
    let mut n = 0;
    let out = EMPTY_VIDEO_SETTINGS.replace_all(xml, |c: &Captures| {
        n += 1;
        format!("{}{DEFAULT_VIDEO_SETTINGS}{}", &c[1], &c[2])
    });
    let out = EMPTY_AUDIO_SETTINGS.replace_all(&out, |c: &Captures| {
        n += 1;
        format!("{}{DEFAULT_AUDIO_SETTINGS}{}", &c[1], &c[2])
    });
    (out.into_owned(), n)
}

// ---------------------------------------------------------------- 5. phần Project

static PROJECT_VIEW_STATE_LIST: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?s)\n\t\t\t\t<ProjectViewState\.List ObjectID=.*?</ProjectViewState\.List>"));
const NEW_PROJECT_PROPS: [&str; 2] = ["ColorAwareEffectsEnabled", "PPro.UHB.ShowWorkspaceLabel"];
static NEW_PROJECT_PROP_RES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    NEW_PROJECT_PROPS
        .iter()
        .map(|t| re(&format!(r"\n\t*<{0}>[^<]*</{0}>", regex::escape(t))))
        .collect()
});

/// Bước 5: bỏ trạng thái Project panel (danh sách cột bản 18, Pr 2022 = 15; Premiere tự tạo lại)
/// và 2 thuộc tính Project mới.
pub fn clean_project_props(xml: &str) -> (String, usize) {
    let mut n = PROJECT_VIEW_STATE_LIST.find_iter(xml).take(1).count();
    let mut out = PROJECT_VIEW_STATE_LIST.replacen(xml, 1, "").into_owned();
    for r in NEW_PROJECT_PROP_RES.iter() {
        n += r.find_iter(&out).count();
        out = r.replace_all(&out, "").into_owned();
    }
    (out, n)
}

// ---------------------------------------------------------------- 6. AudioComponentChain

static AUDIO_CHAIN: LazyLock<Regex> = LazyLock::new(|| {
    re(r#"(?s)(\t<AudioComponentChain ObjectID="[^"]+" ClassID="[^"]+" Version="\d+">)(.*?)(\n\t</AudioComponentChain>)"#)
});
static COMPONENT_CHAIN_BLOCK: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?s)\n\t\t<ComponentChain Version="3">.*?\n\t\t</ComponentChain>"#));
static SCALAR_FIELD: LazyLock<Regex> = LazyLock::new(|| re(r"\n\t\t<(\w+)>([^<]*)</(\w+)>"));

const CHAIN_FIELD_ORDER: [&str; 7] = [
    "DefaultVol",
    "DefaultVolumeComponentID",
    "DefaultChannelVolumeComponentID",
    "ChannelType",
    "FrameRate",
    "AutomationMode",
    "AudioChannelLayout",
];
const LAYOUT_MONO: &str = r#"[{"channellabel":0}]"#;
const LAYOUT_STEREO: &str = r#"[{"channellabel":100},{"channellabel":101}]"#;
/// 48 kHz tính bằng tick Premiere (254016000000 / 48000).
pub const DEFAULT_AUDIO_FRAME_RATE: &str = "5292000";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ChainStats {
    pub chains: usize,
    pub channel_type: usize,
    pub frame_rate: usize,
    pub automation_mode: usize,
    pub layout: usize,
    /// Chain có thẻ con lạ (không phải trường đơn) - để nguyên, không dám sửa.
    pub skipped: usize,
}

impl ChainStats {
    pub fn total(&self) -> usize {
        self.channel_type + self.frame_rate + self.automation_mode + self.layout
    }
}

/// Đọc các trường đơn `<Ten>giá trị</Ten>` ở cấp 2 tab. Trả None nếu còn nội dung khác.
fn scalar_fields(rest: &str) -> Option<Vec<(String, String)>> {
    let mut fields: Vec<(String, String)> = Vec::new();
    let mut leftover = rest.to_string();
    for c in SCALAR_FIELD.captures_iter(rest) {
        if c[1] != c[3] {
            return None;
        }
        leftover = leftover.replacen(&c[0], "", 1);
        match fields.iter_mut().find(|(k, _)| k == &c[1]) {
            Some(slot) => slot.1 = c[2].to_string(),
            None => fields.push((c[1].to_string(), c[2].to_string())),
        }
    }
    leftover.trim().is_empty().then_some(fields)
}

/// Bước 6 - nguyên nhân chính: Pr 26 bỏ không ghi trường mang giá trị mặc định trong
/// `AudioComponentChain`; Pr 2022 bắt buộc có → "project could not be loaded".
/// Điền: ChannelType 0 (mono), AutomationMode 1, layout theo ChannelType, FrameRate `default_frame_rate`.
pub fn fill_audio_chain_defaults(xml: &str, default_frame_rate: &str) -> (String, ChainStats) {
    let mut st = ChainStats::default();
    let out = AUDIO_CHAIN.replace_all(xml, |c: &Captures| {
        st.chains += 1;
        let (head, body, tail) = (&c[1], &c[2], &c[3]);
        let Some(cc) = COMPONENT_CHAIN_BLOCK.find(body) else {
            st.skipped += 1;
            return c[0].to_string();
        };
        let rest = format!("{}{}", &body[..cc.start()], &body[cc.end()..]);
        let Some(mut f) = scalar_fields(&rest) else {
            st.skipped += 1;
            return c[0].to_string();
        };
        let has = |f: &Vec<(String, String)>, k: &str| f.iter().any(|(n, _)| n == k);
        if !has(&f, "ChannelType") {
            f.push(("ChannelType".into(), "0".into()));
            st.channel_type += 1;
        }
        if !has(&f, "FrameRate") {
            f.push(("FrameRate".into(), default_frame_rate.into()));
            st.frame_rate += 1;
        }
        if !has(&f, "AutomationMode") {
            f.push(("AutomationMode".into(), "1".into()));
            st.automation_mode += 1;
        }
        if !has(&f, "AudioChannelLayout") {
            let ct = f.iter().find(|(k, _)| k == "ChannelType").map(|(_, v)| v.as_str());
            let layout = if ct == Some("1") { LAYOUT_STEREO } else { LAYOUT_MONO };
            f.push(("AudioChannelLayout".into(), layout.into()));
            st.layout += 1;
        }
        let mut ordered: Vec<&(String, String)> = CHAIN_FIELD_ORDER
            .iter()
            .filter_map(|k| f.iter().find(|(n, _)| n == k))
            .collect();
        ordered.extend(f.iter().filter(|(n, _)| !CHAIN_FIELD_ORDER.contains(&n.as_str())));
        let mut s = String::with_capacity(c[0].len() + 200);
        s.push_str(head);
        s.push_str(cc.as_str());
        for (k, v) in ordered {
            s.push_str(&format!("\n\t\t<{k}>{v}</{k}>"));
        }
        s.push_str(tail);
        s
    });
    (out.into_owned(), st)
}

/// Số AudioComponentChain còn thiếu trường bắt buộc (dùng cho tự kiểm tra).
pub fn count_incomplete_chains(xml: &str) -> usize {
    AUDIO_CHAIN
        .captures_iter(xml)
        .filter(|c| {
            let body = &c[2];
            ["ChannelType", "FrameRate", "AutomationMode", "AudioChannelLayout"]
                .iter()
                .any(|k| !body.contains(&format!("\n\t\t<{k}>")))
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_version_only_first_project_tag() {
        let xml = format!(r#"<Project ObjectID="1" ClassID="{PROJECT_CLASS_ID}" Version="45">"#);
        let (out, n) = set_project_version(&xml, 40);
        assert_eq!(n, 1);
        assert!(out.contains(r#"Version="40""#));
    }

    #[test]
    fn clamp_keeps_attrs_and_lowers_version() {
        // Project v45 → 40 theo bảng; thẻ chưa biết giữ nguyên
        let xml = format!(
            r#"<Project ObjectID="1" ClassID="{PROJECT_CLASS_ID}" Version="45"><Lạ Version="99">"#
        );
        let (out, n) = clamp_versions(&xml);
        assert_eq!(n, 1);
        assert!(out.starts_with(&format!(r#"<Project ObjectID="1" ClassID="{PROJECT_CLASS_ID}" Version="40""#)));
        assert!(out.contains(r#"<Lạ Version="99">"#));
        assert_eq!(count_over_pr2022(&out), 0);
    }

    #[test]
    fn strips_new_tags_and_sequence_effects() {
        let xml = "<A>\n\t\t<RangeLocked>true</RangeLocked>\n\t\t<X>1</X>\n\t\t<ComponentOwner Version=\"1\">\n\t\t\t<Components ObjectRef=\"7\"/>\n\t\t</ComponentOwner>\n\t</VideoTrackGroup>";
        let (out, n) = strip_new_tags(xml);
        assert_eq!(n, 2);
        assert_eq!(out, "<A>\n\t\t<X>1</X>\n\t</VideoTrackGroup>");
    }

    #[test]
    fn fills_empty_settings() {
        let xml = r#"<VideoSettings ObjectID="12" ClassID="58474264-30c4-43a2-bba5-dc0812df8a3a" Version="9">
	</VideoSettings>"#;
        let (out, n) = fill_empty_settings(xml);
        assert_eq!(n, 1);
        assert!(out.contains("<FrameSize>0,0,720,480</FrameSize>"));
    }

    #[test]
    fn fills_audio_chain_defaults_like_pr2022() {
        let xml = "\t<AudioComponentChain ObjectID=\"61\" ClassID=\"3cb131d1-d3c0-47ae-a19a-bdf75ea11674\" Version=\"3\">\n\t\t<DefaultVol>true</DefaultVol>\n\t\t<DefaultVolumeComponentID>1</DefaultVolumeComponentID>\n\t\t<ComponentChain Version=\"3\">\n\t\t</ComponentChain>\n\t\t<FrameRate>5760000</FrameRate>\n\t</AudioComponentChain>";
        let (out, st) = fill_audio_chain_defaults(xml, DEFAULT_AUDIO_FRAME_RATE);
        assert_eq!((st.chains, st.channel_type, st.frame_rate, st.automation_mode, st.layout), (1, 1, 0, 1, 1));
        let want = "\t<AudioComponentChain ObjectID=\"61\" ClassID=\"3cb131d1-d3c0-47ae-a19a-bdf75ea11674\" Version=\"3\">\n\t\t<ComponentChain Version=\"3\">\n\t\t</ComponentChain>\n\t\t<DefaultVol>true</DefaultVol>\n\t\t<DefaultVolumeComponentID>1</DefaultVolumeComponentID>\n\t\t<ChannelType>0</ChannelType>\n\t\t<FrameRate>5760000</FrameRate>\n\t\t<AutomationMode>1</AutomationMode>\n\t\t<AudioChannelLayout>[{\"channellabel\":0}]</AudioChannelLayout>\n\t</AudioComponentChain>";
        assert_eq!(out, want);
        assert_eq!(count_incomplete_chains(&out), 0);
    }

    #[test]
    fn stereo_chain_gets_stereo_layout_and_default_rate() {
        let xml = "\t<AudioComponentChain ObjectID=\"9\" ClassID=\"x\" Version=\"3\">\n\t\t<ComponentChain Version=\"3\">\n\t\t</ComponentChain>\n\t\t<ChannelType>1</ChannelType>\n\t</AudioComponentChain>";
        let (out, st) = fill_audio_chain_defaults(xml, DEFAULT_AUDIO_FRAME_RATE);
        assert_eq!(st.frame_rate, 1);
        assert!(out.contains("<FrameRate>5292000</FrameRate>"));
        assert!(out.contains(LAYOUT_STEREO));
    }
}
