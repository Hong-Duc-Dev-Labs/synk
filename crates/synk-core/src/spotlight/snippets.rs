//! Đoạn ghi nhanh (snippet) + lệnh tùy chỉnh do người dùng viết trong Cài đặt.
//!
//! Cú pháp mỗi dòng (dòng trống / bắt đầu bằng `#` bị bỏ qua, dòng sai bị bỏ qua nhẹ nhàng):
//! - Snippet: `từkhoá = văn bản` — hỗ trợ `\n`, `\t`, `\\` và `{date}`, `{time}`, `{clip}`, `{arg}`/`%s`.
//! - Lệnh: `từkhoá = [cmd:|ps:]lệnh` — mặc định `cmd:` (`cmd.exe /C`), `ps:` dùng
//!   `powershell.exe -NoProfile -Command`. `{arg}`/`%s` và `{clip}` được thay bằng giá trị đã trích dẫn an toàn.
//!
//! Trùng từ khoá: dòng đầu thắng. Từ khoá: ≤ 32 ký tự, chữ/số/`_-.`, không khoảng trắng (giống quicklink).

use std::process::{Command, Stdio};

pub const CLIP_SNIPPET_MAX_CHARS: usize = 10_000;
pub const CLIP_COMMAND_MAX_CHARS: usize = 4_000;
pub const MAX_KEYWORD_CHARS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    Cmd,
    PowerShell,
}

impl Shell {
    pub fn id(self) -> &'static str {
        match self {
            Self::Cmd => "cmd",
            Self::PowerShell => "ps",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cmd => "cmd.exe",
            Self::PowerShell => "PowerShell",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snippet {
    pub keyword: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomCommand {
    pub keyword: String,
    pub shell: Shell,
    pub command: String,
}

fn valid_keyword(k: &str) -> bool {
    !k.is_empty() && k.chars().count() <= MAX_KEYWORD_CHARS && k.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn clean_lines(raw: &str) -> impl Iterator<Item = &str> {
    raw.trim_start_matches('\u{feff}').lines().map(|l| l.trim())
}

/// Parse các dòng snippet `từkhoá = văn bản`.
pub fn parse_snippets(raw: &str) -> Vec<Snippet> {
    let mut out: Vec<Snippet> = Vec::new();
    for line in clean_lines(raw) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let keyword = k.trim().to_lowercase();
        let text = v.trim();
        if !valid_keyword(&keyword) || text.is_empty() {
            continue;
        }
        if out.iter().any(|s| s.keyword == keyword) {
            continue;
        }
        out.push(Snippet { keyword, text: text.to_string() });
    }
    out
}

/// Parse các dòng lệnh `từkhoá = [cmd:|ps:]lệnh`.
pub fn parse_commands(raw: &str) -> Vec<CustomCommand> {
    let mut out: Vec<CustomCommand> = Vec::new();
    for line in clean_lines(raw) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let keyword = k.trim().to_lowercase();
        if !valid_keyword(&keyword) {
            continue;
        }
        let val = v.trim();
        let (shell, cmd) = if let Some(rest) = val.strip_prefix("ps:").or_else(|| val.strip_prefix("PS:")) {
            (Shell::PowerShell, rest.trim())
        } else if let Some(rest) = val.strip_prefix("cmd:").or_else(|| val.strip_prefix("CMD:")) {
            (Shell::Cmd, rest.trim())
        } else {
            (Shell::Cmd, val)
        };
        if cmd.is_empty() {
            continue;
        }
        if out.iter().any(|c| c.keyword == keyword) {
            continue;
        }
        out.push(CustomCommand { keyword, shell, command: cmd.to_string() });
    }
    out
}

/// Nhận diện từ khoá ở đầu truy vấn (đúng cả từ, sau là khoảng trắng hoặc hết chuỗi).
/// `None` = không khớp; `Some(None)` = chỉ có từ khoá; `Some(Some(arg))` = phần thô sau 1 ký tự phân cách.
pub fn keyword_arg(raw: &str, keyword: &str) -> Option<Option<String>> {
    let q = raw.trim_start();
    let mut chars = q.char_indices();
    let mut end = 0usize;
    for kc in keyword.chars() {
        let (i, qc) = chars.next()?;
        if qc.to_lowercase().ne(kc.to_lowercase()) {
            return None;
        }
        end = i + qc.len_utf8();
    }
    let rest = &q[end..];
    let mut it = rest.chars();
    match it.next() {
        None => Some(None),
        Some(c) if c.is_whitespace() => {
            let tail = it.as_str();
            if tail.chars().all(|c| c.is_whitespace()) {
                Some(None)
            } else {
                Some(Some(tail.to_string()))
            }
        }
        Some(_) => None,
    }
}

fn trim_chars(s: &str, max: usize) -> String {
    s.chars().filter(|c| *c != '\0').take(max).collect()
}

/// Mở rộng snippet tại thời điểm/ngày giờ cho trước (thuần, dùng cho test) — giá trị chèn vào
/// không bao giờ bị quét placeholder lần hai.
pub fn expand_snippet_at(tpl: &str, arg: &str, clip: &str, date: &str, time: &str) -> String {
    let clip = trim_chars(clip, CLIP_SNIPPET_MAX_CHARS);
    let mut out = String::with_capacity(tpl.len() + arg.len());
    let mut it = tpl.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\\' => match it.peek().copied() {
                Some('n') => {
                    it.next();
                    out.push('\n');
                }
                Some('t') => {
                    it.next();
                    out.push('\t');
                }
                Some('\\') => {
                    it.next();
                    out.push('\\');
                }
                _ => out.push('\\'),
            },
            '%' if it.peek() == Some(&'s') => {
                it.next();
                out.push_str(arg);
            }
            '{' => {
                // gom tới '}' gần nhất trong tối đa 16 ký tự
                let mut buf = String::new();
                let mut tmp = it.clone();
                let mut closed = false;
                for _ in 0..16 {
                    match tmp.next() {
                        Some('}') => {
                            closed = true;
                            break;
                        }
                        Some(ch) => buf.push(ch),
                        None => break,
                    }
                }
                if closed {
                    let replacement = match buf.as_str() {
                        "date" => Some(date.to_string()),
                        "time" => Some(time.to_string()),
                        "clip" => Some(clip.clone()),
                        "arg" => Some(arg.to_string()),
                        _ => None,
                    };
                    if let Some(r) = replacement {
                        for _ in 0..=buf.chars().count() {
                            it.next();
                        }
                        out.push_str(&r);
                        continue;
                    }
                }
                out.push('{');
            }
            _ => out.push(c),
        }
    }
    out
}

/// Mở rộng snippet với ngày giờ địa phương hiện tại.
pub fn expand_snippet(tpl: &str, arg: &str, clip: &str) -> String {
    let (date, time) = local_date_time();
    expand_snippet_at(tpl, arg, clip, &date, &time)
}

/// Ngày `dd/mm/yyyy` + giờ `HH:MM` địa phương.
pub fn local_date_time() -> (String, String) {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    (format!("{:02}/{:02}/{:04}", t.wDay, t.wMonth, t.wYear), format!("{:02}:{:02}", t.wHour, t.wMinute))
}

/// Trích dẫn giá trị cho PowerShell: bọc nháy đơn, nhân đôi `'` bên trong; bỏ NUL.
/// PowerShell coi các dấu nháy đơn kiểu chữ (U+2018…U+201B) cũng là `'` → quy về `'` ASCII
/// trước khi nhân đôi để không thoát khỏi chuỗi literal.
pub fn ps_quote(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .filter(|c| *c != '\0')
        .map(|c| match c {
            '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' => '\'',
            c => c,
        })
        .collect();
    format!("'{}'", cleaned.replace('\'', "''"))
}

/// Trích dẫn giá trị cho `cmd.exe /C`: bọc nháy kép; trung hoà ký tự phá vỡ trích dẫn / vẫn bị
/// cmd mở rộng trong nháy (`"`, `%`, `!`) và ký tự điều khiển → khoảng trắng.
pub fn cmd_quote(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| match c {
            '"' | '%' | '!' => ' ',
            c if c.is_control() || c == '\r' || c == '\n' || c == '\t' => ' ',
            c => c,
        })
        .collect();
    format!("\"{cleaned}\"")
}

pub fn quote_for(shell: Shell, s: &str) -> String {
    match shell {
        Shell::Cmd => cmd_quote(s),
        Shell::PowerShell => ps_quote(s),
    }
}

/// Mở rộng lệnh: thay `{arg}`/`%s` và `{clip}` bằng giá trị đã trích dẫn an toàn cho `shell`.
/// Giá trị chèn vào không bị quét placeholder lần hai.
pub fn expand_command(cmd: &CustomCommand, arg: &str, clip: &str) -> String {
    let clip = trim_chars(clip, CLIP_COMMAND_MAX_CHARS);
    let q_arg = quote_for(cmd.shell, arg);
    let q_clip = quote_for(cmd.shell, &clip);
    let mut out = String::with_capacity(cmd.command.len() + arg.len() + 8);
    let mut it = cmd.command.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '%' if it.peek() == Some(&'s') => {
                it.next();
                out.push_str(&q_arg);
            }
            '{' => {
                let mut buf = String::new();
                let mut tmp = it.clone();
                let mut closed = false;
                for _ in 0..16 {
                    match tmp.next() {
                        Some('}') => {
                            closed = true;
                            break;
                        }
                        Some(ch) => buf.push(ch),
                        None => break,
                    }
                }
                let repl = match buf.as_str() {
                    "arg" => Some(q_arg.as_str()),
                    "clip" => Some(q_clip.as_str()),
                    _ => None,
                };
                if let (true, Some(r)) = (closed, repl) {
                    for _ in 0..=buf.chars().count() {
                        it.next();
                    }
                    out.push_str(r);
                    continue;
                }
                out.push('{');
            }
            _ => out.push(c),
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnPlan {
    pub shell: Shell,
    pub program: String,
    /// đối số dòng lệnh thô truyền qua `CommandExt::raw_arg` (không để CRT quote lại)
    pub raw_args: String,
    /// thư mục làm việc mong muốn: `%USERPROFILE%` (nơi chạy tự giải)
    pub cwd_userprofile: bool,
}

/// Kế hoạch chạy lệnh đã mở rộng (không tự chạy trong unit test).
/// - cmd: `/S /C "<lệnh>"` — `/S` bảo cmd bỏ đúng cặp nháy ngoài, giữ nguyên mọi nháy/ký tự bên trong.
/// - PowerShell: `-NoProfile -Command <lệnh>`.
pub fn plan_for_expanded(shell: Shell, expanded: &str) -> SpawnPlan {
    match shell {
        Shell::Cmd => SpawnPlan { shell, program: "cmd.exe".into(), raw_args: format!("/S /C \"{expanded}\""), cwd_userprofile: true },
        Shell::PowerShell => SpawnPlan {
            shell,
            program: "powershell.exe".into(),
            raw_args: format!("-NoProfile -Command {expanded}"),
            cwd_userprofile: true,
        },
    }
}

pub fn spawn_plan(cmd: &CustomCommand, arg: &str, clip: &str) -> SpawnPlan {
    plan_for_expanded(cmd.shell, &expand_command(cmd, arg, clip))
}

/// Mã hoá lệnh đã mở rộng vào payload của Hit: `cmd:<lệnh>` / `ps:<lệnh>`.
pub fn encode_command_payload(shell: Shell, expanded: &str) -> String {
    format!("{}:{}", shell.id(), expanded)
}

pub fn decode_command_payload(payload: &str) -> Option<(Shell, String)> {
    if let Some(rest) = payload.strip_prefix("cmd:") {
        Some((Shell::Cmd, rest.to_string()))
    } else if let Some(rest) = payload.strip_prefix("ps:") {
        Some((Shell::PowerShell, rest.to_string()))
    } else {
        None
    }
}

/// Chạy lệnh đã mở rộng ở luồng nền (ẩn cửa sổ, không chặn, không chụp/log đầu ra).
/// Trả lỗi nếu không tạo được tiến trình.
pub fn run_expanded(shell: Shell, expanded: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let plan = plan_for_expanded(shell, expanded);
    let cwd = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from);
    let mut c = Command::new(&plan.program);
    c.raw_arg(&plan.raw_args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW);
    if let Some(d) = cwd {
        if d.is_dir() {
            c.current_dir(d);
        }
    }
    c.spawn().map(|_| ()).map_err(|e| format!("Không chạy được lệnh {}: {e}", shell.label()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_parser_lenient_utf8_comments_duplicates() {
        let raw = "\u{feff}# chú thích\n\n  sig = Xin chào, {arg}!\nsig = bản sau bị bỏ\nsai dòng\nbad key = x\nk2 = Dòng 1\\nDòng 2 = vẫn giữ dấu bằng\nk3=\n   = trống khoá\nHOA = Giá trị\n";
        let s = parse_snippets(raw);
        let kws: Vec<&str> = s.iter().map(|x| x.keyword.as_str()).collect();
        assert_eq!(kws, vec!["sig", "k2", "hoa"]);
        assert_eq!(s[0].text, "Xin chào, {arg}!");
        assert_eq!(s[1].text, "Dòng 1\\nDòng 2 = vẫn giữ dấu bằng");
    }

    #[test]
    fn snippet_expansion_placeholders_escapes_and_no_rescan() {
        let tpl = r"Chào {arg}: {clip} lúc {time} ngày {date}\nTab:\tXong \\ %s";
        let got = expand_snippet_at(tpl, "Đức", "{arg} {clip}", "20/12/2026", "09:05");
        assert_eq!(got, "Chào Đức: {arg} {clip} lúc 09:05 ngày 20/12/2026\nTab:\tXong \\ Đức");
        // không placeholder lạ thì giữ nguyên
        assert_eq!(expand_snippet_at("a {unknown} b", "x", "", "", ""), "a {unknown} b");
        // cắt clip an toàn (không panic với UTF-8)
        let huge = "😀".repeat(CLIP_SNIPPET_MAX_CHARS + 50);
        let out = expand_snippet_at("{clip}", "", &huge, "", "");
        assert_eq!(out.chars().count(), CLIP_SNIPPET_MAX_CHARS);
        // placeholders trong văn bản chèn vào không bị mở rộng lại
        assert_eq!(expand_snippet_at("%s", "{date}", "", "20/12/2026", ""), "{date}");
    }

    #[test]
    fn command_parser_shell_prefix_default_and_duplicates() {
        let raw = "# lệnh\nopen = explorer .\nps1 = ps: Get-Date\np2 = PS: echo hi\nc2 = cmd: echo {arg}\nopen = second\nnope = ps:   \n";
        let cs = parse_commands(raw);
        assert_eq!(cs.len(), 4);
        assert_eq!(cs[0], CustomCommand { keyword: "open".into(), shell: Shell::Cmd, command: "explorer .".into() });
        assert_eq!(cs[1], CustomCommand { keyword: "ps1".into(), shell: Shell::PowerShell, command: "Get-Date".into() });
        assert_eq!(cs[2].shell, Shell::PowerShell);
        assert_eq!(cs[3], CustomCommand { keyword: "c2".into(), shell: Shell::Cmd, command: "echo {arg}".into() });
    }

    #[test]
    fn shell_quoting_and_expansion() {
        assert_eq!(ps_quote("a'b"), "'a''b'");
        assert_eq!(ps_quote("xin chào"), "'xin chào'");
        // dấu nháy đơn kiểu chữ bị quy về ASCII rồi nhân đôi, không thoát khỏi literal
        assert_eq!(ps_quote("x\u{2019}; Write-Output PWN; #"), "'x''; Write-Output PWN; #'");
        assert_eq!(ps_quote("a\u{2018}b\u{201A}c\u{201B}d"), "'a''b''c''d'");
        let q = ps_quote("a\u{2018}b'c\0d");
        assert!(!q.contains('\u{2018}') && !q.contains('\u{2019}') && !q.contains('\0'));
        assert_eq!(q, "'a''b''cd'");
        assert_eq!(cmd_quote("abc & echo pwned"), "\"abc & echo pwned\"");
        assert_eq!(cmd_quote("a\"b %PATH% !x!"), "\"a b  PATH   x \"");
        assert_eq!(cmd_quote("dòng\r\nmới"), "\"dòng  mới\"");
        let ps = CustomCommand { keyword: "k".into(), shell: Shell::PowerShell, command: "Write-Output {arg} {clip} %s".into() };
        let ex = expand_command(&ps, "a'b", "x\"y");
        assert_eq!(ex, "Write-Output 'a''b' 'x\"y' 'a''b'");
        let cm = CustomCommand { keyword: "k".into(), shell: Shell::Cmd, command: "echo {arg} > out.txt".into() };
        let ex = expand_command(&cm, "a & calc", "clip");
        assert_eq!(ex, "echo \"a & calc\" > out.txt");
        // placeholder trong giá trị chèn không bị thay lại
        let cm2 = CustomCommand { keyword: "k".into(), shell: Shell::Cmd, command: "echo {arg}".into() };
        assert_eq!(expand_command(&cm2, "{clip}", "SECRET"), "echo \"{clip}\"");
    }

    #[test]
    fn spawn_plan_and_payload_roundtrip() {
        let c = CustomCommand { keyword: "hi".into(), shell: Shell::Cmd, command: "echo %s".into() };
        let plan = spawn_plan(&c, "xin chào", "");
        assert_eq!(plan.program, "cmd.exe");
        assert_eq!(plan.raw_args, "/S /C \"echo \"xin chào\"\"");
        assert!(plan.cwd_userprofile);
        let c = CustomCommand { keyword: "hi".into(), shell: Shell::PowerShell, command: "echo {arg}".into() };
        let plan = spawn_plan(&c, "a'b", "");
        assert_eq!(plan.program, "powershell.exe");
        assert_eq!(plan.raw_args, "-NoProfile -Command echo 'a''b'");
        // dòng lệnh thô giữ nguyên payload kể cả nháy kép, &, ngoặc, %s (không bị CRT quote lại)
        let tricky = "echo \"a b\" & echo (x) %PATH% {arg}";
        let cp = plan_for_expanded(Shell::Cmd, tricky);
        assert_eq!(cp.raw_args, format!("/S /C \"{tricky}\""));
        assert_eq!(&cp.raw_args[7..cp.raw_args.len() - 1], tricky);
        let pp = plan_for_expanded(Shell::PowerShell, "Write-Output 'x'; Get-Item \"C:\\a b\"");
        assert_eq!(pp.raw_args, "-NoProfile -Command Write-Output 'x'; Get-Item \"C:\\a b\"");
        let payload = encode_command_payload(Shell::PowerShell, "echo 'x'");
        assert_eq!(decode_command_payload(&payload), Some((Shell::PowerShell, "echo 'x'".into())));
        assert!(decode_command_payload("wat:x").is_none());
    }

    #[test]
    fn keyword_token_detection_no_false_trigger() {
        assert_eq!(keyword_arg("sig", "sig"), Some(None));
        assert_eq!(keyword_arg("SIG  Lan", "sig"), Some(Some(" Lan".into())));
        assert_eq!(keyword_arg("sig   ", "sig"), Some(None));
        assert!(keyword_arg("signal x", "sig").is_none());
        assert!(keyword_arg("x sig", "sig").is_none());
        assert!(keyword_arg("sig,x", "sig").is_none());
        assert_eq!(keyword_arg("open https://a.com", "open"), Some(Some("https://a.com".into())));
        // từ khoá có dấu: không phân biệt hoa/thường Unicode, vẫn đúng biên từ
        assert_eq!(keyword_arg("CHÀO bạn", "chào"), Some(Some("bạn".into())));
        assert!(keyword_arg("chàox", "chào").is_none());
        assert_eq!(keyword_arg("chào", "chào"), Some(None));
    }
}
