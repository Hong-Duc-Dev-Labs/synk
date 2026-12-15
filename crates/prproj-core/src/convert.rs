//! Chuỗi chuyển đổi hoàn chỉnh: nhận phiên bản → các bước sửa → sửa đường dẫn → tự kiểm tra → ghi file mới.

use std::path::{Path, PathBuf};

use crate::check::{self, CheckReport};
use crate::info::{self, ProjectInfo, PR2022_PROJECT_VERSION, PR2026_PROJECT_VERSION};
use crate::relink::{self, RelinkMode, RelinkReport};
use crate::lang::{Note, Step, Unsupported};
use crate::{io, steps, Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Pr2022,
    Pr2026,
}

impl Target {
    /// Hậu tố tên file đích.
    pub fn label(self) -> &'static str {
        match self {
            Self::Pr2022 => "Pr2022",
            Self::Pr2026 => "Pr2026",
        }
    }

    /// Chiều đổi mặc định theo phiên bản file: cũ hơn 2026 → 2026, còn lại → 2022.
    pub fn default_for(info: &ProjectInfo) -> Self {
        if info.project_version <= PR2022_PROJECT_VERSION {
            Self::Pr2026
        } else {
            Self::Pr2022
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConvertOptions {
    pub target: Target,
    pub relink: RelinkMode,
    /// FrameRate điền vào AudioComponentChain bị thiếu (tick Premiere; 5292000 = 48 kHz).
    pub default_audio_frame_rate: String,
}

impl ConvertOptions {
    pub fn new(target: Target) -> Self {
        Self {
            target,
            relink: RelinkMode::Auto,
            default_audio_frame_rate: steps::DEFAULT_AUDIO_FRAME_RATE.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepLog {
    pub step: Step,
    pub changes: usize,
}

#[derive(Debug, Clone)]
pub struct ConvertReport {
    pub before: ProjectInfo,
    pub target: Target,
    pub steps: Vec<StepLog>,
    pub relink: RelinkReport,
    pub check: CheckReport,
    pub notes: Vec<Note>,
}

fn run(steps: &mut Vec<StepLog>, xml: String, step: Step, f: impl FnOnce(&str) -> (String, usize)) -> String {
    let (out, changes) = f(&xml);
    steps.push(StepLog { step, changes });
    out
}

/// Chuyển XML trong bộ nhớ. `project_dir` = thư mục chứa .prproj gốc (để dò media khi relink Auto).
pub fn convert(xml: &str, project_dir: &Path, opts: &ConvertOptions) -> Result<(String, ConvertReport)> {
    let before = info::inspect(xml)?;
    let v = before.project_version;
    let mut steps_log = Vec::new();
    let mut notes = Vec::new();
    let mut out = xml.to_string();

    match opts.target {
        Target::Pr2022 => {
            if v == PR2022_PROJECT_VERSION {
                return Err(Error::Unsupported(Unsupported::AlreadyPr2022));
            }
            if v < PR2022_PROJECT_VERSION {
                return Err(Error::Unsupported(Unsupported::OlderThanPr2022(v)));
            }
            out = run(&mut steps_log, out, Step::SetProjectVersion(PR2022_PROJECT_VERSION), |x| {
                steps::set_project_version(x, PR2022_PROJECT_VERSION)
            });
            if v < 44 {
                // Pr 2023-2025: chỉ cần đổi số phiên bản (đã kiểm chứng với file Pr 2025).
                if v != info::PR2025_PROJECT_VERSION {
                    notes.push(Note::UntestedTreatedAsPr2025(v));
                }
            } else {
                if v > PR2026_PROJECT_VERSION {
                    notes.push(Note::NewerThanPr2026(v));
                }
                out = run(&mut steps_log, out, Step::ClampVersions, steps::clamp_versions);
                out = run(&mut steps_log, out, Step::StripNewTags, steps::strip_new_tags);
                out = run(&mut steps_log, out, Step::FillEmptySettings, steps::fill_empty_settings);
                out = run(&mut steps_log, out, Step::CleanProjectProps, steps::clean_project_props);
                let rate = opts.default_audio_frame_rate.clone();
                out = run(&mut steps_log, out, Step::FillAudioChainDefaults, move |x| {
                    let (o, st) = steps::fill_audio_chain_defaults(x, &rate);
                    (o, st.total())
                });
            }
        }
        Target::Pr2026 => {
            if v >= PR2026_PROJECT_VERSION {
                return Err(Error::Unsupported(Unsupported::AlreadyPr2026));
            }
            notes.push(Note::Pr2026UpgradesOnOpen);
        }
    }

    let (relinked, relink_report) = relink::relink(&out, &opts.relink, project_dir);
    steps_log.push(StepLog { step: Step::RelinkMedia, changes: relink_report.changed.len() });
    out = relinked;

    let check = check::check(&out, opts.target == Target::Pr2022);
    Ok((
        out,
        ConvertReport { before, target: opts.target, steps: steps_log, relink: relink_report, check, notes },
    ))
}

/// Chuyển một file trên đĩa và ghi ra file mới cạnh file gốc (hoặc trong `out_dir`).
/// Không ghi nếu tự kiểm tra thất bại. Không bao giờ ghi đè.
pub fn convert_file(input: &Path, out_dir: Option<&Path>, opts: &ConvertOptions) -> Result<(PathBuf, ConvertReport)> {
    let xml = io::read_xml(input)?;
    let project_dir = input.parent().unwrap_or(Path::new("."));
    let (out, report) = convert(&xml, project_dir, opts)?;
    let problems = report.check.blocking_problems();
    if !problems.is_empty() {
        return Err(Error::CheckFailed(problems));
    }
    let dest = io::output_path(input, out_dir, opts.target.label());
    io::write_xml_new(&dest, &out)?;
    Ok((dest, report))
}
