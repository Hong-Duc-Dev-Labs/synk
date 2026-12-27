//! Tab Dung lượng: quét ổ / thư mục, tính ô bản đồ, tìm và chia nhóm. CHỈ ĐỌC: không có hàm nào ở đây ghi hay xoá file (đưa vào Thùng rác: xem thungrac.rs).
//! Cách chia ô bản đồ, bảng màu và bố cục theo Gridisk (MIT, © 2026 Dring); xem THIRD-PARTY-NOTICES.md.

use std::collections::HashMap;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Quá số này thì file còn lại chỉ cộng dồn cỡ vào thư mục chứa nó, không thêm mục mới (chặn RAM phình).
const MAX_NODES: usize = 4_000_000;
const NAME_MAX: usize = 3_500_000_000;

/// liên kết (junction, symlink): không đi vào, tính 0 byte
pub const LINK: u16 = 1;
pub const DIR: u16 = 2;
/// chỉ có trên mây (OneDrive…): không chiếm chỗ trên ổ, tính 0 byte
pub const CLOUD: u16 = 4;
/// Windows không cho đọc
pub const DENIED: u16 = 8;

#[derive(Default)]
pub struct Ctl {
    cancel: AtomicBool,
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub skipped: AtomicU64,
}
impl Ctl {
    pub fn stop(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
    pub fn stopped(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

#[derive(Default)]
struct Busy {
    /// lượt đang quét: chữ ổ, số sê-ri của thiết bị
    scan: Option<(char, String, Arc<Ctl>)>,
    /// các ổ đang được tháo: cấm bắt đầu quét
    held: Vec<(char, String)>,
    /// các ổ đang có mục được kiểm tra hoặc đưa vào Thùng rác
    moving: Vec<(char, String, Arc<Ctl>)>,
}
static BUSY: Mutex<Busy> = Mutex::new(Busy { scan: None, held: Vec::new(), moving: Vec::new() });

fn busy() -> std::sync::MutexGuard<'static, Busy> {
    BUSY.lock().unwrap_or_else(|e| e.into_inner())
}
/// Hai chữ ổ có thể là hai phân vùng của cùng một thiết bị.
fn same(a: (char, &str), b: (char, &str)) -> bool {
    a.0.eq_ignore_ascii_case(&b.0) || (!a.1.is_empty() && a.1 == b.1)
}
fn serial(l: char) -> String {
    crate::drives::info(l).map(|d| d.serial).unwrap_or_default()
}

/// Đang tháo ổ: còn giữ giá trị này thì không ai quét được ổ đó.
#[must_use]
pub struct Hold(char);
impl Drop for Hold {
    fn drop(&mut self) {
        let mut b = busy();
        if let Some(i) = b.held.iter().position(|h| h.0 == self.0) {
            b.held.remove(i);
        }
    }
}

/// Dừng lượt quét đang đọc ổ này và chặn lượt mới (gọi trước khi tháo ổ, để không giữ thư mục nào mở).
pub fn hold_drive(l: char) -> Hold {
    let s = serial(l);
    let mut b = busy();
    if let Some((c, cs, ctl)) = &b.scan {
        if same((*c, cs), (l, &s)) {
            ctl.stop();
        }
    }
    b.held.push((l, s.clone()));
    // đang đo hay đưa file vào Thùng rác: bảo dừng đo, rồi chờ xong (thường dưới một giây), tối đa 5 giây
    for m in b.moving.iter().filter(|m| same((m.0, &m.1), (l, &s))) {
        m.2.stop();
    }
    for _ in 0..100 {
        if !b.moving.iter().any(|m| same((m.0, &m.1), (l, &s))) {
            break;
        }
        drop(b);
        std::thread::sleep(Duration::from_millis(50));
        b = busy();
    }
    Hold(l)
}

/// Đang kiểm tra hoặc đưa mục trên ổ này vào Thùng rác.
pub struct Moving(Arc<Ctl>);
impl Drop for Moving {
    fn drop(&mut self) {
        let mut b = busy();
        if let Some(i) = b.moving.iter().position(|h| Arc::ptr_eq(&h.2, &self.0)) {
            b.moving.remove(i);
        }
    }
}
/// Tháo ổ sẽ dừng `ctl` và chờ giá trị này được buông. None = ổ đang được tháo.
pub fn use_drive(l: char, ctl: Arc<Ctl>) -> Option<Moving> {
    let s = serial(l);
    let mut b = busy();
    if b.held.iter().any(|h| same((h.0, &h.1), (l, &s))) {
        return None;
    }
    b.moving.push((l, s, ctl.clone()));
    Some(Moving(ctl))
}

#[derive(Clone, Copy)]
struct Node {
    bytes: u64,
    name: u32,
    len: u16,
    flags: u16,
    up: u32,
    /// con nằm liền nhau: first .. first + n
    first: u32,
    n: u32,
    files: u32,
    dirs: u32,
    /// giây từ 1970; thư mục lấy theo file mới nhất bên trong
    mtime: u32,
}

#[derive(Clone)]
pub struct Tree {
    nodes: Vec<Node>,
    names: Vec<u8>,
    /// `order[first..first + n]` = con của một thư mục, lớn trước
    order: Vec<u32>,
    root: String,
    /// vượt MAX_NODES
    pub capped: bool,
}

pub const ROOT: u32 = 0;

impl Tree {
    fn new(root: String) -> Self {
        let mut t = Self { nodes: Vec::new(), names: Vec::new(), order: Vec::new(), root, capped: false };
        t.nodes.push(Node { bytes: 0, name: 0, len: 0, flags: DIR, up: ROOT, first: 0, n: 0, files: 0, dirs: 0, mtime: 0 });
        t
    }
    fn at(&self, n: u32) -> &Node {
        &self.nodes[n as usize]
    }
    pub fn name(&self, n: u32) -> &str {
        if n == ROOT {
            return &self.root;
        }
        let x = self.at(n);
        std::str::from_utf8(&self.names[x.name as usize..x.name as usize + x.len as usize]).unwrap_or("?")
    }
    pub fn bytes(&self, n: u32) -> u64 {
        self.at(n).bytes
    }
    pub fn files(&self, n: u32) -> u32 {
        self.at(n).files
    }
    pub fn dirs(&self, n: u32) -> u32 {
        self.at(n).dirs
    }
    pub fn mtime(&self, n: u32) -> u32 {
        self.at(n).mtime
    }
    pub fn is_dir(&self, n: u32) -> bool {
        self.at(n).flags & DIR != 0
    }
    pub fn flags(&self, n: u32) -> u16 {
        self.at(n).flags
    }
    pub fn up(&self, n: u32) -> Option<u32> {
        (n != ROOT).then(|| self.at(n).up)
    }
    pub fn kids(&self, n: u32) -> &[u32] {
        let x = self.at(n);
        self.order.get(x.first as usize..(x.first + x.n) as usize).unwrap_or(&[])
    }
    /// từ gốc tới `n`
    pub fn chain(&self, n: u32) -> Vec<u32> {
        let mut v = vec![n];
        let mut c = n;
        while let Some(u) = self.up(c) {
            v.push(u);
            c = u;
        }
        v.reverse();
        v
    }
    pub fn path(&self, n: u32) -> String {
        let mut s = self.root.clone();
        for c in self.chain(n).into_iter().skip(1) {
            if !s.ends_with('\\') {
                s.push('\\');
            }
            s.push_str(self.name(c));
        }
        s
    }
    /// con trực tiếp của `top` có chứa `n` (để lấy màu nhánh)
    pub fn under(&self, n: u32, top: u32) -> u32 {
        let mut c = n;
        while let Some(u) = self.up(c) {
            if u == top {
                break;
            }
            c = u;
        }
        c
    }

    fn add(&mut self, up: u32, list: &[Found0]) -> u32 {
        let first = self.nodes.len() as u32;
        for f in list {
            if self.nodes.len() >= MAX_NODES || self.names.len() + f.name.len() > NAME_MAX {
                self.capped = true;
                let u = &mut self.nodes[up as usize];
                u.bytes += f.bytes;
                u.files += u32::from(f.flags & DIR == 0);
                continue;
            }
            let name = self.names.len() as u32;
            let b = f.name.as_bytes();
            let len = b.len().min(u16::MAX as usize);
            self.names.extend_from_slice(&b[..len]);
            self.nodes.push(Node { bytes: f.bytes, name, len: len as u16, flags: f.flags, up, first: 0, n: 0, files: u32::from(f.flags & DIR == 0), dirs: 0, mtime: f.mtime });
        }
        let n = self.nodes.len() as u32 - first;
        let u = &mut self.nodes[up as usize];
        u.first = first;
        u.n = n;
        first
    }

    /// Cha luôn đứng trước con nên một lượt đi ngược là cộng xong, không cần đệ quy.
    fn settle(&mut self) {
        // ngày của thư mục = file mới nhất bên trong, không phải lúc thư mục bị chạm vào
        for x in &mut self.nodes {
            if x.n > 0 {
                x.mtime = 0;
            }
        }
        for i in (1..self.nodes.len()).rev() {
            let x = self.nodes[i];
            let u = &mut self.nodes[x.up as usize];
            u.bytes += x.bytes;
            u.files += x.files;
            u.dirs += x.dirs + u32::from(x.flags & DIR != 0);
            u.mtime = u.mtime.max(x.mtime);
        }
        self.order = (0..self.nodes.len() as u32).collect();
        for i in 0..self.nodes.len() {
            if self.nodes[i].n > 1 {
                self.sort(i as u32);
            }
        }
    }

    /// Mọi mục nằm trong `top` (không kể nó), đi không đệ quy.
    fn each(&self, top: u32, mut f: impl FnMut(u32)) {
        let mut st = vec![top];
        while let Some(d) = st.pop() {
            // đi theo `order`: mục đã bỏ khỏi cây không còn trong đó
            for &k in self.kids(d) {
                f(k);
                if self.at(k).n > 0 {
                    st.push(k);
                }
            }
        }
    }

    /// Có mục nào mang cờ này không.
    pub(crate) fn any(&self, flag: u16) -> bool {
        self.nodes.iter().any(|n| n.flags & flag != 0)
    }
    /// `k` là `top` hoặc nằm trong nó.
    pub fn inside(&self, k: u32, top: u32) -> bool {
        let mut c = Some(k);
        while let Some(u) = c {
            if u == top {
                return true;
            }
            c = self.up(u);
        }
        false
    }

    /// Bỏ một mục khỏi cây và trừ nó ra khỏi mọi thư mục chứa nó (sau khi mục đã vào Thùng rác).
    pub fn remove(&mut self, n: u32) {
        let Some(up) = self.up(n) else { return };
        let x = self.nodes[up as usize];
        let range = x.first as usize..(x.first + x.n) as usize;
        let Some(i) = self.order[range.clone()].iter().position(|k| *k == n) else { return };
        self.order[range][i..].rotate_left(1);
        self.nodes[up as usize].n -= 1;
        let gone = self.nodes[n as usize];
        let dirs = gone.dirs + u32::from(gone.flags & DIR != 0);
        let mut c = Some(up);
        while let Some(u) = c {
            let y = &mut self.nodes[u as usize];
            y.bytes = y.bytes.saturating_sub(gone.bytes);
            y.files = y.files.saturating_sub(gone.files);
            y.dirs = y.dirs.saturating_sub(dirs);
            c = self.up(u);
            // thư mục nhỏ đi thì thứ hạng của nó trong thư mục cha có thể đổi
            if let Some(p) = c {
                self.sort(p);
            }
        }
    }
    fn sort(&mut self, d: u32) {
        let x = self.nodes[d as usize];
        let nodes = &self.nodes;
        self.order[x.first as usize..(x.first + x.n) as usize].sort_unstable_by_key(|&k| (std::cmp::Reverse(nodes[k as usize].bytes), k));
    }

    pub fn largest(&self, top: u32, limit: usize) -> Vec<u32> {
        let mut v = Vec::new();
        self.each(top, |k| {
            if !self.is_dir(k) && self.bytes(k) > 0 {
                v.push(k);
            }
        });
        self.top(v, limit)
    }

    fn top(&self, mut v: Vec<u32>, limit: usize) -> Vec<u32> {
        let key = |k: &u32| (std::cmp::Reverse(self.bytes(*k)), *k);
        if v.len() > limit {
            v.select_nth_unstable_by_key(limit, key);
            v.truncate(limit);
        }
        v.sort_unstable_by_key(key);
        v
    }

    pub fn find(&self, top: u32, q: &Query, now: u32, limit: usize) -> Found {
        let pats: Vec<Vec<char>> = [&q.text, &q.raw].iter().map(|t| t.trim().to_lowercase().chars().collect()).filter(|p: &Vec<char>| !p.is_empty()).collect();
        let texted = !pats.is_empty();
        let ok = |k: u32| {
            let dir = self.is_dir(k);
            (!dir || (texted && q.cat.is_none()))
                && (!texted || {
                    let name: Vec<char> = self.name(k).to_lowercase().chars().collect();
                    pats.iter().any(|p| matches(p, &name))
                })
                && q.cat.is_none_or(|c| category(self.name(k)) == c)
                && self.bytes(k) >= q.min
                && (q.age == 0 || age_days(self.mtime(k), now) >= q.age)
        };
        // 1 = khớp; 2 = nằm trong thư mục đã khớp (chỉ tính một lần)
        let mut mark = vec![0u8; self.nodes.len()];
        let mut list = Vec::new();
        let mut bytes = 0;
        self.each(top, |k| {
            let inside = mark[self.at(k).up as usize] != 0;
            let hit = ok(k);
            mark[k as usize] = if hit { 1 } else if inside { 2 } else { 0 };
            if hit {
                list.push(k);
                if !inside {
                    bytes += self.bytes(k);
                }
            }
        });
        // nhánh có mục khớp: để bản đồ làm mờ phần còn lại
        for &k in &list {
            let mut c = k;
            while let Some(u) = self.up(c) {
                if u == top || mark[u as usize] != 0 {
                    break;
                }
                mark[u as usize] = 3;
                c = u;
            }
        }
        Found { count: list.len(), bytes, list: self.top(list, limit), mark }
    }

    pub fn breakdown(&self, top: u32, by: Group, now: u32) -> Vec<Share> {
        let mut all: Vec<Share> = if by == Group::Folder {
            self.kids(top).iter().map(|&k| Share { name: self.name(k).into(), bytes: self.bytes(k), files: self.files(k), node: Some(k), query: None }).collect()
        } else {
            let mut m: HashMap<String, Share> = HashMap::new();
            self.each(top, |k| {
                if self.is_dir(k) {
                    return;
                }
                let name = self.name(k);
                let (key, q) = match by {
                    Group::Ext => match ext(name) {
                        e if e.is_empty() => ("không đuôi".to_string(), None),
                        e => (format!(".{e}"), Some(Query { text: format!("*.{e}"), ..Query::default() })),
                    },
                    Group::Cat => {
                        let c = category(name);
                        (CATS[c].to_string(), Some(Query { cat: Some(c), ..Query::default() }))
                    }
                    _ => {
                        let d = age_days(self.mtime(k), now);
                        let (l, days) = AGES.iter().find(|a| d >= a.1).copied().unwrap_or(AGES[3]);
                        (l.to_string(), (days > 0).then(|| Query { age: days, ..Query::default() }))
                    }
                };
                let s = m.entry(key.clone()).or_insert_with(|| Share { name: key, bytes: 0, files: 0, node: None, query: q });
                s.bytes += self.bytes(k);
                s.files += 1;
            });
            m.into_values().collect()
        };
        all.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
        if all.len() > 8 {
            let rest = all.split_off(7);
            all.push(Share { name: "Còn lại".into(), bytes: rest.iter().map(|s| s.bytes).sum(), files: rest.iter().map(|s| s.files).sum(), node: None, query: None });
        }
        all
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Folder,
    Ext,
    Cat,
    Age,
}
const AGES: [(&str, u32); 4] = [("Trên 1 năm", 365), ("6–12 tháng", 180), ("1–6 tháng", 30), ("Dưới 30 ngày", 0)];

#[derive(Clone, Debug)]
pub struct Share {
    pub name: String,
    pub bytes: u64,
    pub files: u32,
    pub node: Option<u32>,
    pub query: Option<Query>,
}

/// `text` = chữ đã qua Telex, `raw` = đúng phím đã gõ: khớp một trong hai (gõ `*.dds` không bị thành `*.đs`).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Query {
    pub text: String,
    pub raw: String,
    pub cat: Option<usize>,
    pub min: u64,
    /// cũ hơn chừng này ngày
    pub age: u32,
}
impl Query {
    pub fn active(&self) -> bool {
        !self.text.trim().is_empty() || self.cat.is_some() || self.min > 0 || self.age > 0
    }
}

pub struct Found {
    pub list: Vec<u32>,
    pub count: usize,
    pub bytes: u64,
    /// theo số mục: 0 = không liên quan; khác 0 = khớp, nằm trong hoặc chứa mục khớp
    pub mark: Vec<u8>,
}

pub const CATS: [&str; 7] = ["Video", "Ảnh", "Âm thanh", "Nén / đĩa", "Cài đặt", "Dự án", "Khác"];

pub fn ext(name: &str) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 => name[i + 1..].to_lowercase(),
        _ => String::new(),
    }
}
pub fn category(name: &str) -> usize {
    match ext(name).as_str() {
        "mp4" | "mov" | "mkv" | "avi" | "mxf" | "webm" | "m4v" | "wmv" | "mts" | "braw" => 0,
        "png" | "jpg" | "jpeg" | "psd" | "psb" | "raw" | "arw" | "cr2" | "cr3" | "nef" | "dng" | "tif" | "tiff" | "webp" | "heic" | "gif" | "bmp" | "exr" => 1,
        "wav" | "mp3" | "flac" | "aac" | "m4a" | "ogg" | "aif" | "aiff" => 2,
        "zip" | "iso" | "rar" | "7z" | "dmg" | "gz" | "tar" | "vhd" | "vhdx" | "img" => 3,
        "exe" | "msi" | "msix" | "appx" => 4,
        "prproj" | "aep" | "fig" | "ai" | "blend" | "drp" | "c4d" | "indd" => 5,
        _ => 6,
    }
}
pub fn age_days(mtime: u32, now: u32) -> u32 {
    now.saturating_sub(mtime) / 86_400
}

/// Có `*` hoặc `?` thì cả tên phải khớp mẫu, không thì chỉ cần chứa. Đi vòng, không đệ quy.
fn matches(p: &[char], s: &[char]) -> bool {
    if !p.iter().any(|c| matches!(c, '*' | '?')) {
        return s.windows(p.len()).any(|w| w == p);
    }
    let (mut i, mut j, mut star, mut from) = (0, 0, None, 0);
    while j < s.len() {
        if i < p.len() && p[i] == '*' {
            star = Some(i);
            from = j;
            i += 1;
        } else if i < p.len() && (p[i] == '?' || p[i] == s[j]) {
            i += 1;
            j += 1;
        } else if let Some(k) = star {
            i = k + 1;
            from += 1;
            j = from;
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
}

/* ---- quét ---- */

struct Found0 {
    name: String,
    bytes: u64,
    flags: u16,
    mtime: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ScanErr {
    Stopped,
    /// không mở được chính nơi cần quét
    Root(String),
}

struct Jobs {
    stack: Vec<(PathBuf, u32)>,
    busy: usize,
}

/// `\\?\` để đọc được đường dẫn dài và tên lạ; đường dẫn mạng thì giữ nguyên.
fn verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if s.starts_with(r"\\") {
        return p.to_path_buf();
    }
    PathBuf::from(format!(r"\\?\{s}"))
}

fn read(dir: &Path, ctl: &Ctl) -> std::io::Result<Vec<(Found0, bool, PathBuf)>> {
    const OFFLINE: u32 = 0x1000;
    const RECALL_OPEN: u32 = 0x4_0000;
    const RECALL_DATA: u32 = 0x40_0000;
    let mut v = Vec::new();
    for (i, e) in std::fs::read_dir(dir)?.enumerate() {
        if i % 256 == 0 && ctl.stopped() {
            break;
        }
        // siêu dữ liệu của DirEntry trên Windows có sẵn từ lượt liệt kê: không mở file nào
        // lỗi liệt kê (rút cáp, thư mục hỏng) lặp lại mãi ở mọi lượt sau: dừng thư mục này
        let Ok(e) = e else {
            ctl.skipped.fetch_add(1, Ordering::Relaxed);
            break;
        };
        let Ok(m) = e.metadata() else {
            ctl.skipped.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        let a = m.file_attributes();
        let link = m.file_type().is_symlink();
        let dir = m.is_dir() && !link;
        let cloud = !link && a & (OFFLINE | RECALL_OPEN | RECALL_DATA) != 0;
        let mtime = (m.last_write_time() / 10_000_000).saturating_sub(11_644_473_600).min(u32::MAX as u64) as u32;
        let flags = if link { LINK } else { 0 } | if dir { DIR } else { 0 } | if cloud { CLOUD } else { 0 };
        let bytes = if dir || link || cloud { 0 } else { m.len() };
        // thư mục chưa tải về: mở ra là bắt OneDrive tải, nên bỏ qua
        let walk = dir && a & RECALL_OPEN == 0;
        if dir && !walk {
            ctl.skipped.fetch_add(1, Ordering::Relaxed);
        }
        let path = if walk { e.path() } else { PathBuf::new() };
        v.push((Found0 { name: e.file_name().to_string_lossy().into_owned(), bytes, flags, mtime }, walk, path));
    }
    Ok(v)
}

/// Quét xong mới trả về (gọi ở luồng riêng). Bắt đầu lượt mới thì lượt đang chạy tự dừng.
pub fn scan(root: &Path, ctl: Arc<Ctl>) -> Result<Tree, ScanErr> {
    let shown = root.to_string_lossy().into_owned();
    let letter = shown.chars().next().unwrap_or(' ');
    let sn = serial(letter);
    {
        // cùng một khoá với `hold_drive`: hoặc thấy ổ đang tháo, hoặc bị nó dừng
        let mut b = busy();
        if b.held.iter().any(|h| same((h.0, &h.1), (letter, &sn))) {
            return Err(ScanErr::Root("ổ đang được tháo".into()));
        }
        if ctl.stopped() {
            return Err(ScanErr::Stopped); // đã thôi trước khi tới lượt: đừng dừng lượt mới hơn
        }
        if let Some((_, _, old)) = b.scan.replace((letter, sn, ctl.clone())) {
            old.stop();
        }
    }
    let r = walk(root, shown, &ctl);
    let mut b = busy();
    if b.scan.as_ref().is_some_and(|(_, _, c)| Arc::ptr_eq(c, &ctl)) {
        b.scan = None;
    }
    r
}

/// Đo một thư mục trước khi xoá. Không chiếm chỗ của lượt quét đang hiện; gọi khi đang giữ [`use_drive`].
pub(crate) fn measure(root: &Path, ctl: &Ctl) -> Result<Tree, ScanErr> {
    walk(root, root.to_string_lossy().into_owned(), ctl)
}

fn walk(root: &Path, shown: String, ctl: &Ctl) -> Result<Tree, ScanErr> {
    let start = verbatim(root);
    std::fs::read_dir(&start).map_err(|e| ScanErr::Root(e.to_string()))?;
    let tree = Mutex::new(Tree::new(shown));
    let jobs = Mutex::new(Jobs { stack: vec![(start, ROOT)], busy: 0 });
    let cv = Condvar::new();
    let n = (std::thread::available_parallelism().map_or(4, |n| n.get()) / 2).clamp(2, 8);
    std::thread::scope(|s| {
        for _ in 0..n {
            s.spawn(|| loop {
                let (dir, id) = {
                    let mut g = jobs.lock().unwrap();
                    loop {
                        if ctl.stopped() {
                            return;
                        }
                        if let Some(j) = g.stack.pop() {
                            g.busy += 1;
                            break j;
                        }
                        if g.busy == 0 {
                            return;
                        }
                        g = cv.wait_timeout(g, Duration::from_millis(50)).unwrap().0;
                    }
                };
                let mut next = Vec::new();
                match read(&dir, ctl) {
                    Ok(v) => {
                        ctl.files.fetch_add(v.iter().filter(|x| x.0.flags & DIR == 0).count() as u64, Ordering::Relaxed);
                        ctl.bytes.fetch_add(v.iter().map(|x| x.0.bytes).sum(), Ordering::Relaxed);
                        let (list, walks): (Vec<_>, Vec<_>) = v.into_iter().map(|(f, w, p)| (f, (w, p))).unzip();
                        let mut t = tree.lock().unwrap();
                        let first = t.add(id, &list);
                        let end = t.nodes.len() as u32;
                        for (i, (w, p)) in walks.into_iter().enumerate() {
                            let k = first + i as u32;
                            if w && k < end {
                                next.push((p, k));
                            } else if w {
                                ctl.skipped.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    }
                    Err(_) => {
                        ctl.skipped.fetch_add(1, Ordering::Relaxed);
                        tree.lock().unwrap().nodes[id as usize].flags |= DENIED;
                    }
                }
                let mut g = jobs.lock().unwrap();
                g.stack.append(&mut next);
                g.busy -= 1;
                cv.notify_all();
            });
        }
    });
    if ctl.stopped() {
        return Err(ScanErr::Stopped);
    }
    // rút ổ giữa chừng: báo lỗi thay vì đưa ra cây thiếu
    if !verbatim(root).is_dir() {
        return Err(ScanErr::Root("ổ hoặc thư mục không còn trên máy".into()));
    }
    let mut t = tree.into_inner().unwrap();
    if t.at(ROOT).flags & DENIED != 0 {
        return Err(ScanErr::Root("Windows không cho đọc nơi này".into()));
    }
    t.settle();
    t.nodes.shrink_to_fit();
    t.names.shrink_to_fit();
    Ok(t)
}

/* ---- bản đồ ô (squarified treemap, Bruls và cộng sự) ---- */

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub fn squarify(values: &[u64], b: Rect) -> Vec<Rect> {
    let total: f64 = values.iter().map(|v| *v as f64).sum();
    if total <= 0. || b.w <= 0. || b.h <= 0. {
        return values.iter().map(|_| Rect { x: b.x, y: b.y, w: 0., h: 0. }).collect();
    }
    let (mut x, mut y, mut w, mut h) = (b.x as f64, b.y as f64, b.w as f64, b.h as f64);
    let area: Vec<f64> = values.iter().map(|v| *v as f64 / total * w * h).collect();
    let mut out = Vec::with_capacity(values.len());
    let mut i = 0;
    while i < area.len() {
        let side = w.min(h);
        if side <= 0. {
            out.push(Rect { x: x as f32, y: y as f32, w: 0., h: 0. });
            i += 1;
            continue;
        }
        // hàng hiện tại: tổng, lớn nhất, nhỏ nhất → tỉ lệ xấu nhất
        let worst = |s: f64, hi: f64, lo: f64| (side * side * hi / (s * s)).max(s * s / (side * side * lo.max(1e-9)));
        let (mut s, mut hi, mut lo, mut n) = (area[i], area[i], area[i], 1);
        while i + n < area.len() {
            let a = area[i + n];
            if worst(s + a, hi.max(a), lo.min(a)) > worst(s, hi, lo) {
                break;
            }
            s += a;
            hi = hi.max(a);
            lo = lo.min(a);
            n += 1;
        }
        let thick = s / side;
        let mut at = 0.;
        for a in &area[i..i + n] {
            let len = if thick > 0. { a / thick } else { 0. };
            out.push(if w >= h { Rect { x: x as f32, y: (y + at) as f32, w: thick as f32, h: len as f32 } } else { Rect { x: (x + at) as f32, y: y as f32, w: len as f32, h: thick as f32 } });
            at += len;
        }
        if w >= h {
            x += thick;
            w -= thick;
        } else {
            y += thick;
            h -= thick;
        }
        i += n;
    }
    out
}

/// `tail` = Some(k): ô gộp các mục nhỏ từ thứ k của thư mục `node`.
#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub r: Rect,
    pub node: u32,
    pub bytes: u64,
    pub level: u8,
    /// nhánh cấp 1 → họ màu
    pub group: usize,
    /// sắc độ trong họ màu (0..4), cấp 1 dùng màu gốc
    pub tone: usize,
    pub head: f32,
    pub tail: Option<usize>,
}

pub fn treemap(t: &Tree, root: u32, area: Rect, depth: u8) -> Vec<Tile> {
    let mut out = Vec::new();
    level(t, root, area, 1, 0, depth.clamp(1, 6), &mut out);
    out
}

// đệ quy sâu nhất 6 cấp (depth)
fn level(t: &Tree, up: u32, a: Rect, no: u8, group: usize, depth: u8, out: &mut Vec<Tile>) {
    let all = t.bytes(up);
    if all == 0 || a.w < 2. || a.h < 2. {
        return;
    }
    let unit = (a.w * a.h) as f64 / all as f64;
    let kids = t.kids(up);
    let mut values: Vec<u64> = Vec::new();
    let mut left = all;
    for &k in kids.iter().take(100) {
        let b = t.bytes(k);
        if b == 0 || (b as f64 * unit) < 165. {
            break;
        }
        values.push(b);
        left = left.saturating_sub(b);
    }
    let n = values.len();
    if left > 0 {
        values.push(left);
    }
    let gap = if no == 1 { 3. } else { 1.5 };
    for (rank, r) in squarify(&values, a).into_iter().enumerate() {
        let b = Rect { x: r.x + gap, y: r.y + gap, w: r.w - 2. * gap, h: r.h - 2. * gap };
        if b.w < 1. || b.h < 1. {
            continue;
        }
        let tail = (rank == n).then_some(n);
        let node = if tail.is_none() { kids[rank] } else { up };
        let g = if no == 1 { rank } else { group };
        let i = out.len();
        out.push(Tile { r: b, node, bytes: values[rank], level: no, group: g, tone: (rank + no as usize + 2) % 4, head: 0., tail });
        if no >= depth || tail.is_some() || t.kids(node).is_empty() || b.w < 103. || b.h < 82. {
            continue;
        }
        let (head, inset) = if no == 1 { (37., 4.) } else { (29., 2.) };
        let inner = Rect { x: b.x + inset, y: b.y + head, w: b.w - 2. * inset, h: b.h - head - inset };
        if inner.w * inner.h * (t.bytes(t.kids(node)[0]) as f32 / t.bytes(node).max(1) as f32) < 230. {
            continue;
        }
        out[i].head = head;
        level(t, node, inner, no + 1, g, depth, out);
    }
}

/// Mở Explorer chọn sẵn mục này.
pub fn reveal(path: &str, root: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    if !Path::new(path).exists() {
        return Err("Không còn thấy mục này trên ổ".into());
    }
    let arg = if root { format!("\"{path}\"") } else { format!("/select,\"{path}\"") };
    std::process::Command::new("explorer.exe").raw_arg(arg).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(name: &str, bytes: u64) -> Found0 {
        Found0 { name: name.into(), bytes, flags: 0, mtime: 100 }
    }
    fn d(name: &str) -> Found0 {
        Found0 { name: name.into(), bytes: 0, flags: DIR, mtime: 5 }
    }
    /// gốc: [phim/ [a.mp4 60, b.mov 30], ảnh.png 10]
    fn sample() -> Tree {
        let mut t = Tree::new(r"X:\".into());
        let k = t.add(ROOT, &[f("ảnh.png", 10), d("Phim")]);
        t.nodes[(k + 1) as usize].mtime = 9_999; // thư mục vừa bị chạm: không tính
        t.add(k + 1, &[f("b.mov", 30), f("a.mp4", 60)]);
        t.settle();
        t
    }

    #[test]
    fn cong_don_va_sap_xep() {
        let t = sample();
        assert_eq!((t.bytes(ROOT), t.files(ROOT), t.dirs(ROOT)), (100, 3, 1));
        let k = t.kids(ROOT);
        assert_eq!(k.iter().map(|k| t.name(*k)).collect::<Vec<_>>(), ["Phim", "ảnh.png"]);
        let a = t.kids(k[0])[0];
        assert_eq!(t.path(a), r"X:\Phim\a.mp4");
        assert_eq!(t.under(a, ROOT), k[0]);
        assert_eq!(t.mtime(k[0]), 100, "thư mục lấy ngày của file mới nhất");
        assert_eq!(t.largest(ROOT, 2).iter().map(|k| t.bytes(*k)).collect::<Vec<_>>(), [60, 30]);
    }

    #[test]
    fn bo_muc_khoi_cay() {
        let mut t = sample();
        let phim = t.kids(ROOT)[0];
        let a = t.kids(phim)[0];
        let anh = t.kids(ROOT)[1];
        assert!(t.inside(a, phim) && t.inside(a, ROOT) && t.inside(a, a) && !t.inside(phim, a) && !t.inside(anh, phim));
        t.remove(a);
        assert_eq!((t.bytes(phim), t.files(phim), t.bytes(ROOT), t.files(ROOT), t.dirs(ROOT)), (30, 1, 40, 2, 1));
        assert_eq!(t.largest(ROOT, 9).iter().map(|k| t.name(*k)).collect::<Vec<_>>(), ["b.mov", "ảnh.png"]);
        t.remove(a); // bỏ hai lần không trừ hai lần
        assert_eq!(t.bytes(ROOT), 40);
        let b = t.kids(phim)[0];
        t.remove(b);
        assert_eq!(t.kids(ROOT), [anh, phim], "thư mục rỗng tụt xuống cuối");
        t.remove(phim);
        assert_eq!((t.bytes(ROOT), t.files(ROOT), t.dirs(ROOT), t.kids(ROOT).len()), (10, 1, 0, 1));
        t.remove(ROOT);
        assert_eq!(t.bytes(ROOT), 10);
    }

    /// 300 cây ngẫu nhiên, bỏ dần từng mục; sau mỗi lần so với cộng lại từ đầu.
    #[test]
    fn bo_muc_ngau_nhien() {
        fn sum(t: &Tree, n: u32) -> (u64, u32, u32) {
            let own = t.at(n);
            if own.flags & DIR == 0 {
                return (own.bytes, 1, 0);
            }
            let k = t.kids(n);
            assert!(k.windows(2).all(|w| t.bytes(w[0]) >= t.bytes(w[1])), "sai thứ tự");
            k.iter().fold((0, 0, 0), |a, &c| {
                let x = sum(t, c);
                assert_eq!((t.bytes(c), t.up(c)), (x.0, Some(n)));
                (a.0 + x.0, a.1 + x.1, a.2 + x.2 + u32::from(t.is_dir(c)))
            })
        }
        let mut seed = 7u64;
        let mut rnd = move |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let mut done = 0;
        for _ in 0..300 {
            let mut t = Tree::new(r"X:\".into());
            let mut dirs = vec![ROOT];
            while let Some(u) = dirs.pop() {
                let n = 1 + rnd(5);
                let kinds: Vec<bool> = (0..n).map(|_| t.nodes.len() < 60 && rnd(3) == 0).collect();
                let v: Vec<_> = kinds.iter().enumerate().map(|(i, dir)| if *dir { d(&format!("d{i}")) } else { f(&format!("f{i}.mp4"), 1 + rnd(50) as u64) }).collect();
                let k = t.add(u, &v);
                dirs.extend(kinds.iter().enumerate().filter(|x| *x.1).map(|(i, _)| k + i as u32));
            }
            t.settle();
            while !t.kids(ROOT).is_empty() {
                let mut n = ROOT;
                loop {
                    let k = t.kids(n);
                    n = k[rnd(k.len())];
                    if t.kids(n).is_empty() || rnd(3) == 0 {
                        break;
                    }
                }
                t.remove(n);
                done += 1;
                assert_eq!(sum(&t, ROOT), (t.bytes(ROOT), t.files(ROOT), t.dirs(ROOT)));
                assert!(t.largest(ROOT, 99).iter().all(|k| !t.inside(*k, n)));
                assert_eq!(t.largest(ROOT, 999).len(), t.files(ROOT) as usize);
                assert_eq!(t.find(ROOT, &Query { text: "mp4".into(), ..Query::default() }, 0, 999).count as u32, t.files(ROOT));
                assert!(treemap(&t, ROOT, Rect { x: 0., y: 0., w: 900., h: 600. }, 4).iter().all(|x| !t.inside(x.node, n)));
                assert_eq!(t.breakdown(ROOT, Group::Cat, 0).iter().map(|s| s.bytes).sum::<u64>(), t.bytes(ROOT));
            }
            assert_eq!((t.bytes(ROOT), t.files(ROOT), t.dirs(ROOT)), (0, 0, 0));
        }
        assert!(done > 1000);
    }

    #[test]
    fn cay_sau_khong_tran_ngan_xep() {
        let mut t = Tree::new(r"X:\".into());
        let mut up = ROOT;
        for _ in 0..50_000 {
            up = t.add(up, &[d("x")]);
        }
        t.add(up, &[f("z", 7)]);
        t.settle();
        assert_eq!((t.bytes(ROOT), t.dirs(ROOT)), (7, 50_000));
        assert_eq!(t.largest(ROOT, 5).len(), 1);
    }

    #[test]
    fn tim_kiem() {
        let t = sample();
        let q = |s: &str| Query { text: s.into(), ..Query::default() };
        let names = |x: &Found| x.list.iter().map(|k| t.name(*k).to_string()).collect::<Vec<_>>();
        let r = t.find(ROOT, &q("phim"), 0, 10);
        assert_eq!((names(&r), r.bytes), (vec!["Phim".to_string()], 90));
        assert_eq!(names(&t.find(ROOT, &q("ẢNH"), 0, 10)), ["ảnh.png"]);
        assert_eq!(names(&t.find(ROOT, &q("*.m?v"), 0, 10)), ["b.mov"]);
        assert_eq!(names(&t.find(ROOT, &q("*.mp"), 0, 10)), Vec::<String>::new());
        // Telex làm hỏng mẫu thì vẫn khớp theo phím gốc
        assert_eq!(names(&t.find(ROOT, &Query { text: "đ.mp4".into(), raw: "a.mp4".into(), ..Query::default() }, 0, 10)), ["a.mp4"]);
        let v = t.find(ROOT, &Query { cat: Some(0), min: 40, ..Query::default() }, 0, 10);
        assert_eq!((names(&v), v.count), (vec!["a.mp4".to_string()], 1));
        // thư mục và file bên trong cùng khớp: cỡ chỉ tính một lần
        let m = t.find(ROOT, &q("m"), 0, 10);
        assert_eq!((m.count, m.bytes), (3, 90));
        assert_eq!(t.find(ROOT, &Query { age: 30, ..Query::default() }, 100 + 86_400 * 29, 10).count, 0);
        assert_eq!(t.find(ROOT, &Query { age: 30, ..Query::default() }, 100 + 86_400 * 30, 10).count, 3);
    }

    #[test]
    fn chia_nhom() {
        let t = sample();
        let v = t.breakdown(ROOT, Group::Cat, 100);
        assert_eq!(v.iter().map(|s| (s.name.as_str(), s.bytes)).collect::<Vec<_>>(), [("Video", 90), ("Ảnh", 10)]);
        let mut big = Tree::new(r"X:\".into());
        big.add(ROOT, &(0..20).map(|i| f(&format!("f.{i}"), 10 + i)).collect::<Vec<_>>());
        big.settle();
        let v = big.breakdown(ROOT, Group::Ext, 0);
        assert_eq!((v.len(), v.iter().map(|s| s.bytes).sum::<u64>(), v[7].name.as_str()), (8, big.bytes(ROOT), "Còn lại"));
    }

    #[test]
    fn ban_do_phu_kin_khong_de_len_nhau() {
        let b = Rect { x: 0., y: 0., w: 700., h: 420. };
        let v = [60, 31, 9, 8, 8, 3, 1, 1, 0];
        let r = squarify(&v, b);
        let sum: f32 = r.iter().map(|r| r.w * r.h).sum();
        assert!((sum - 700. * 420.).abs() < 5., "{sum}");
        for (i, a) in r.iter().enumerate() {
            assert!(a.x >= -0.01 && a.y >= -0.01 && a.x + a.w <= 700.1 && a.y + a.h <= 420.1);
            for c in &r[i + 1..] {
                let (w, h) = ((a.x + a.w).min(c.x + c.w) - a.x.max(c.x), (a.y + a.h).min(c.y + c.h) - a.y.max(c.y));
                assert!(w <= 0.01 || h <= 0.01, "{a:?} đè {c:?}");
            }
        }
        let t = sample();
        let m = treemap(&t, ROOT, b, 3);
        assert!(m.iter().any(|x| x.level == 2 && t.name(x.node) == "a.mp4"));
        assert!(treemap(&t, ROOT, b, 1).iter().all(|x| x.level == 1));
        assert!(treemap(&t, ROOT, Rect { w: 0., ..b }, 3).is_empty());
    }

    #[test]
    fn muc_nho_gop_vao_mot_o() {
        let mut t = Tree::new(r"X:\".into());
        let mut v = vec![f("to", 1_000_000)];
        v.extend((0..300).map(|i| f(&format!("n{i}"), 10)));
        t.add(ROOT, &v);
        t.settle();
        let m = treemap(&t, ROOT, Rect { x: 0., y: 0., w: 600., h: 400. }, 3);
        // 3.000 byte còn lại quá mỏng để vẽ → không có ô nào, hoặc đúng một ô gộp
        assert!(m.iter().filter(|x| x.tail.is_some()).count() <= 1);
        assert!(m.len() <= 2);
    }

    static ONE: Mutex<()> = Mutex::new(());

    #[test]
    fn quet_that_khong_theo_junction() {
        let _g = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("synk-quet-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("con").join("cháu")).unwrap();
        std::fs::write(dir.join("a.bin"), vec![0; 1000]).unwrap();
        std::fs::write(dir.join("con").join("b.bin"), vec![0; 200]).unwrap();
        std::fs::write(dir.join("con").join("cháu").join("c.bin"), vec![0; 34]).unwrap();
        // vòng lặp: con\vong trỏ ngược về gốc
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(dir.join("con").join("vong")).arg(&dir).output().is_ok_and(|o| o.status.success());
        let ctl = Arc::new(Ctl::default());
        let t = scan(&dir, ctl.clone()).unwrap();
        assert_eq!((t.bytes(ROOT), t.dirs(ROOT)), (1234, 2));
        assert_eq!(ctl.bytes.load(Ordering::Relaxed), 1234);
        if made {
            assert!((0..t.nodes.len() as u32).any(|n| t.name(n) == "vong" && t.flags(n) & LINK != 0));
            let _ = std::fs::remove_dir(dir.join("con").join("vong"));
        }
        let stop = Arc::new(Ctl::default());
        stop.stop();
        assert_eq!(scan(&dir, stop).err(), Some(ScanErr::Stopped));
        assert!(matches!(scan(&dir.join("không có"), Arc::new(Ctl::default())), Err(ScanErr::Root(_))));
        assert!(busy().scan.is_none(), "quét xong phải bỏ đăng ký");
        // ổ đang tháo: không quét; tháo xong thì quét lại được
        let l = dir.to_string_lossy().chars().next().unwrap();
        let hold = hold_drive(l.to_ascii_lowercase());
        assert_eq!(scan(&dir, Arc::new(Ctl::default())).err(), Some(ScanErr::Root("ổ đang được tháo".into())));
        drop(hold);
        assert!(scan(&dir, Arc::new(Ctl::default())).is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Đo trên ổ thật: `SYNK_QUET=C:\\ cargo test --release -- --ignored do_o_that --nocapture`
    #[test]
    #[ignore]
    fn do_o_that() {
        let _g = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::var("SYNK_QUET").unwrap_or_else(|_| "C:\\".into());
        let ctl = Arc::new(Ctl::default());
        let t0 = std::time::Instant::now();
        let t = scan(Path::new(&root), ctl.clone()).unwrap();
        println!("{} file, {} thu muc, {:.1} GB, bo qua {}, {:?}", t.files(ROOT), t.dirs(ROOT), t.bytes(ROOT) as f64 / (1u64 << 30) as f64, ctl.skipped.load(Ordering::Relaxed), t0.elapsed());
        println!("RAM cay: {} MB", (t.nodes.len() * std::mem::size_of::<Node>() + t.names.len() + t.order.len() * 4) >> 20);
        let t0 = std::time::Instant::now();
        println!("tim: {} muc, {:?}", t.find(ROOT, &Query { text: "a".into(), ..Query::default() }, 0, 1000).count, t0.elapsed());
        let t0 = std::time::Instant::now();
        println!("ban do: {} o, {:?}", treemap(&t, ROOT, Rect { x: 0., y: 0., w: 1500., h: 900. }, 6).len(), t0.elapsed());
        // dừng giữa chừng: mọi luồng phải thoát nhanh
        let ctl = Arc::new(Ctl::default());
        let (c2, r2) = (ctl.clone(), root.clone());
        let h = std::thread::spawn(move || scan(Path::new(&r2), c2).err());
        std::thread::sleep(Duration::from_millis(300));
        let t0 = std::time::Instant::now();
        let _hold = hold_drive(root.chars().next().unwrap());
        assert_eq!(h.join().unwrap(), Some(ScanErr::Stopped));
        println!("dung sau {:?}", t0.elapsed());
        assert!(t0.elapsed() < Duration::from_millis(600));
    }

    /// Mô-đun này chỉ xem: không được gọi hàm nào xoá, ghi hay đổi tên.
    #[test]
    fn chi_doc() {
        let src = include_str!("dungluong.rs");
        let code = src.split("#[cfg(test)]").next().unwrap();
        for bad in ["remove_", "rename", "fs::write", "File::create", "OpenOptions", "SHFileOperation", "DeleteFile"] {
            assert!(!code.contains(bad), "{bad}");
        }
    }
}
