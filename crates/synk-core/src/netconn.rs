//! Cổng/kết nối mạng của Windows: liệt kê TCP/UDP IPv4 + IPv6 kèm tiến trình sở hữu
//! (`GetExtendedTcpTable` / `GetExtendedUdpTable`), tìm theo số cổng hoặc tên tiến trình,
//! ngắt kết nối TCP (`SetTcpEntry`) hoặc kết thúc tiến trình.
//!
//! Bảng thô được đọc thành `Vec<u8>`; phần phân tích tách hàm thuần để test không cần mạng.

use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr};

use serde::Serialize;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};

use crate::util::u32_at;

pub const AF_INET: u32 = 2;
pub const AF_INET6: u32 = 23;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Conn {
    /// "TCP" | "UDP"
    pub proto: &'static str,
    /// 4 | 6
    pub family: u8,
    pub local_addr: String,
    pub local_port: u16,
    pub remote_addr: String,
    pub remote_port: u16,
    pub state: &'static str,
    pub pid: u32,
    pub process: String,
    /// TCP đang nghe (LISTEN) hoặc UDP đang mở cổng
    pub listening: bool,
    /// có thể ngắt bằng SetTcpEntry (TCP IPv4 có kết nối)
    pub can_close: bool,
}

pub fn port_of(raw: u32) -> u16 {
    (((raw & 0xff) << 8) | ((raw >> 8) & 0xff)) as u16
}

pub fn state_text(s: u32) -> &'static str {
    match s {
        1 => "CLOSED",
        2 => "LISTEN",
        3 => "SYN_SENT",
        4 => "SYN_RCVD",
        5 => "ESTABLISHED",
        6 => "FIN_WAIT1",
        7 => "FIN_WAIT2",
        8 => "CLOSE_WAIT",
        9 => "CLOSING",
        10 => "LAST_ACK",
        11 => "TIME_WAIT",
        12 => "DELETE_TCB",
        _ => "?",
    }
}

fn ip4(raw: u32) -> String {
    Ipv4Addr::from(u32::from_be(raw)).to_string()
}

fn ip6(b: &[u8]) -> String {
    let mut a = [0u8; 16];
    a.copy_from_slice(&b[..16]);
    Ipv6Addr::from(a).to_string()
}

/// Các dòng của bảng TCP IPv4 (bỏ 4 byte đếm).
pub fn parse_tcp4(buf: &[u8]) -> Vec<Conn> {
    let mut out = Vec::new();
    if buf.len() < 4 {
        return out;
    }
    let n = u32_at(buf, 0) as usize;
    for i in 0..n {
        let o = 4 + i * 24;
        if o + 24 > buf.len() {
            break;
        }
        let st = u32_at(buf, o);
        let la = u32_at(buf, o + 4);
        let lp = port_of(u32_at(buf, o + 8));
        let ra = u32_at(buf, o + 12);
        let rp = port_of(u32_at(buf, o + 16));
        let pid = u32_at(buf, o + 20);
        let listen = st == 2;
        let state = state_text(st);
        out.push(Conn {
            proto: "TCP",
            family: 4,
            local_addr: ip4(la),
            local_port: lp,
            remote_addr: if ra == 0 { String::new() } else { ip4(ra) },
            remote_port: rp,
            state,
            pid,
            process: String::new(),
            listening: listen,
            can_close: !listen && ra != 0 && st != 1,
        });
    }
    out
}

/// Các dòng của bảng TCP IPv6 (mỗi dòng 56 byte).
pub fn parse_tcp6(buf: &[u8]) -> Vec<Conn> {
    let mut out = Vec::new();
    if buf.len() < 4 {
        return out;
    }
    let n = u32_at(buf, 0) as usize;
    for i in 0..n {
        let o = 4 + i * 56;
        if o + 56 > buf.len() {
            break;
        }
        let la = &buf[o..o + 16];
        let lp = port_of(u32_at(buf, o + 20));
        let ra = &buf[o + 24..o + 40];
        let rp = port_of(u32_at(buf, o + 44));
        let st = u32_at(buf, o + 48);
        let pid = u32_at(buf, o + 52);
        let listen = st == 2;
        let any_remote = ra.iter().any(|&b| b != 0);
        let state = state_text(st);
        out.push(Conn {
            proto: "TCP",
            family: 6,
            local_addr: ip6(la),
            local_port: lp,
            remote_addr: if any_remote { ip6(ra) } else { String::new() },
            remote_port: rp,
            state,
            pid,
            process: String::new(),
            listening: listen,
            can_close: false,
        });
    }
    out
}

pub fn parse_udp4(buf: &[u8]) -> Vec<Conn> {
    let mut out = Vec::new();
    if buf.len() < 4 {
        return out;
    }
    let n = u32_at(buf, 0) as usize;
    for i in 0..n {
        let o = 4 + i * 12;
        if o + 12 > buf.len() {
            break;
        }
        let la = u32_at(buf, o);
        let lp = port_of(u32_at(buf, o + 4));
        let pid = u32_at(buf, o + 8);
        out.push(Conn {
            proto: "UDP",
            family: 4,
            local_addr: ip4(la),
            local_port: lp,
            remote_addr: String::new(),
            remote_port: 0,
            state: "OPEN",
            pid,
            process: String::new(),
            listening: true,
            can_close: false,
        });
    }
    out
}

pub fn parse_udp6(buf: &[u8]) -> Vec<Conn> {
    let mut out = Vec::new();
    if buf.len() < 4 {
        return out;
    }
    let n = u32_at(buf, 0) as usize;
    for i in 0..n {
        let o = 4 + i * 28;
        if o + 28 > buf.len() {
            break;
        }
        let la = &buf[o..o + 16];
        let lp = port_of(u32_at(buf, o + 20));
        let pid = u32_at(buf, o + 24);
        out.push(Conn {
            proto: "UDP",
            family: 6,
            local_addr: ip6(la),
            local_port: lp,
            remote_addr: String::new(),
            remote_port: 0,
            state: "OPEN",
            pid,
            process: String::new(),
            listening: true,
            can_close: false,
        });
    }
    out
}

fn table_tcp(family: u32, class: TCP_TABLE_CLASS) -> Result<Vec<u8>, String> {
    let mut size = 0u32;
    unsafe {
        let r = GetExtendedTcpTable(None, &mut size, false, family, class, 0);
        if r != 122 && r != 0 {
            return Err(format!("GetExtendedTcpTable lỗi {r}"));
        }
        if size == 0 {
            return Ok(Vec::new());
        }
        let mut buf = vec![0u8; size as usize];
        let r = GetExtendedTcpTable(Some(buf.as_mut_ptr() as *mut std::ffi::c_void), &mut size, false, family, class, 0);
        if r != 0 {
            return Err(format!("GetExtendedTcpTable lỗi {r}"));
        }
        buf.truncate(size as usize);
        Ok(buf)
    }
}

fn table_udp(family: u32) -> Result<Vec<u8>, String> {
    let mut size = 0u32;
    unsafe {
        let r = GetExtendedUdpTable(None, &mut size, false, family, UDP_TABLE_OWNER_PID, 0);
        if r != 122 && r != 0 {
            return Err(format!("GetExtendedUdpTable lỗi {r}"));
        }
        if size == 0 {
            return Ok(Vec::new());
        }
        let mut buf = vec![0u8; size as usize];
        let r = GetExtendedUdpTable(Some(buf.as_mut_ptr() as *mut std::ffi::c_void), &mut size, false, family, UDP_TABLE_OWNER_PID, 0);
        if r != 0 {
            return Err(format!("GetExtendedUdpTable lỗi {r}"));
        }
        buf.truncate(size as usize);
        Ok(buf)
    }
}

/// pid → tên file exe (Toolhelp, rất nhẹ).
fn process_names() -> HashMap<u32, String> {
    let mut out = HashMap::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                out.insert(e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..len]));
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// Lấy toàn bộ kết nối TCP/UDP (IPv4 + IPv6), kèm tên tiến trình.
pub fn list() -> Result<Vec<Conn>, String> {
    let mut all = Vec::new();
    let mut errs = Vec::new();
    let tcp: [(u32, TCP_TABLE_CLASS, fn(&[u8]) -> Vec<Conn>); 2] = [
        (AF_INET, TCP_TABLE_OWNER_PID_ALL, parse_tcp4 as fn(&[u8]) -> Vec<Conn>),
        (AF_INET6, TCP_TABLE_OWNER_PID_ALL, parse_tcp6),
    ];
    for (fam, class, parse) in tcp {
        match table_tcp(fam, class) {
            Ok(b) => all.extend(parse(&b)),
            Err(e) => errs.push(e),
        }
    }
    let udp: [(u32, fn(&[u8]) -> Vec<Conn>); 2] = [(AF_INET, parse_udp4 as fn(&[u8]) -> Vec<Conn>), (AF_INET6, parse_udp6)];
    for (fam, parse) in udp {
        match table_udp(fam) {
            Ok(b) => all.extend(parse(&b)),
            Err(e) => errs.push(e),
        }
    }
    if all.is_empty() && !errs.is_empty() {
        return Err(errs.join("; "));
    }
    let names = process_names();
    for c in &mut all {
        if let Some(n) = names.get(&c.pid) {
            c.process = n.clone();
        } else if c.pid == 0 {
            c.process = "System".into();
        } else if c.pid == 4 {
            c.process = "System".into();
        }
    }
    // đang nghe / có kết nối hoạt động lên đầu, cùng cổng gom lại
    all.sort_by(|a, b| {
        b.listening
            .cmp(&a.listening)
            .then(a.proto.cmp(b.proto))
            .then(a.local_port.cmp(&b.local_port))
            .then(a.pid.cmp(&b.pid))
            .then(a.remote_addr.cmp(&b.remote_addr))
            .then(a.remote_port.cmp(&b.remote_port))
    });
    Ok(all)
}

/// Lọc theo số cổng (local/remote) hoặc tên tiến trình (hoặc pid). Rỗng = giữ tất cả.
pub fn search(conns: &[Conn], q: &str) -> Vec<Conn> {
    let q = q.trim().to_ascii_lowercase();
    if q.is_empty() {
        return conns.to_vec();
    }
    let port = q.parse::<u16>().ok();
    let pid = q.parse::<u32>().ok();
    conns
        .iter()
        .filter(|c| {
            if let Some(p) = port {
                if c.local_port == p || c.remote_port == p {
                    return true;
                }
            }
            if let Some(p) = pid {
                if c.pid == p {
                    return true;
                }
            }
            c.process.to_ascii_lowercase().contains(&q)
        })
        .cloned()
        .collect()
}

fn port_raw(p: u16) -> u32 {
    (((p & 0xff) << 8) | (p >> 8)) as u32
}

/// Ngắt một kết nối TCP IPv4 (`SetTcpEntry` DELETE_TCB). IPv6 không có API → báo rõ.
pub fn close_tcp(c: &Conn) -> Result<(), String> {
    if c.proto != "TCP" {
        return Err("chỉ ngắt được kết nối TCP".into());
    }
    if c.family != 4 {
        return Err("Windows không có API đóng kết nối IPv6 — hãy kết thúc tiến trình hoặc chờ hết hạn".into());
    }
    if c.listening {
        return Err("đây là cổng đang nghe — hãy kết thúc tiến trình nếu muốn đóng".into());
    }
    let la: Ipv4Addr = c.local_addr.parse().map_err(|_| "địa chỉ local không hợp lệ".to_string())?;
    let ra: Ipv4Addr = c.remote_addr.parse().map_err(|_| "chưa có địa chỉ remote".to_string())?;
    // MIB_TCPROW dùng byte mạng trong bộ nhớ (giống giá trị bảng trả về)
    let lraw = u32::from_ne_bytes(la.octets());
    let rraw = u32::from_ne_bytes(ra.octets());
    use windows::Win32::NetworkManagement::IpHelper::{SetTcpEntry, MIB_TCPROW_LH, MIB_TCPROW_LH_0};
    use windows::Win32::NetworkManagement::IpHelper::MIB_TCP_STATE_DELETE_TCB;
    let row = MIB_TCPROW_LH {
        Anonymous: MIB_TCPROW_LH_0 { State: MIB_TCP_STATE_DELETE_TCB },
        dwLocalAddr: lraw,
        dwLocalPort: port_raw(c.local_port),
        dwRemoteAddr: rraw,
        dwRemotePort: port_raw(c.remote_port),
    };
    let r = unsafe { SetTcpEntry(&row) };
    match r {
        0 => Ok(()),
        5 => Err("Windows từ chối (thiếu quyền admin)".into()),
        x => Err(format!("Windows không ngắt được kết nối (mã {x})")),
    }
}

/// Kết thúc tiến trình sở hữu kết nối.
pub fn kill_process(pid: u32) -> Result<(), String> {
    if pid == 0 || pid == 4 {
        return Err("tiến trình hệ thống, không tắt được".into());
    }
    crate::closeapp::kill(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row4(state: u32, la: [u8; 4], lp: u16, ra: [u8; 4], rp: u16, pid: u32) -> [u8; 24] {
        let mut b = [0u8; 24];
        b[0..4].copy_from_slice(&state.to_le_bytes());
        b[4..8].copy_from_slice(&u32::from_ne_bytes(la).to_le_bytes());
        b[8..12].copy_from_slice(&port_raw(lp).to_le_bytes());
        b[12..16].copy_from_slice(&u32::from_ne_bytes(ra).to_le_bytes());
        b[16..20].copy_from_slice(&port_raw(rp).to_le_bytes());
        b[20..24].copy_from_slice(&pid.to_le_bytes());
        b
    }

    #[test]
    fn port_mang_dung_thu_tu() {
        assert_eq!(port_of(port_raw(8080)), 8080);
        assert_eq!(port_raw(443) & 0xffff, 0xbb01);
    }

    #[test]
    fn parse_tcp4_va_tim_kiem() {
        let mut buf = vec![];
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&row4(5, [127, 0, 0, 1], 51000, [142, 250, 80, 46], 443, 1234));
        buf.extend_from_slice(&row4(2, [0, 0, 0, 0], 8080, [0, 0, 0, 0], 0, 4321));
        let mut v = parse_tcp4(&buf);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].local_addr, "127.0.0.1");
        assert_eq!(v[0].local_port, 51000);
        assert_eq!(v[0].remote_addr, "142.250.80.46");
        assert_eq!(v[0].remote_port, 443);
        assert_eq!(v[0].state, "ESTABLISHED");
        assert_eq!(v[0].pid, 1234);
        assert!(!v[0].listening);
        assert!(v[0].can_close);
        assert!(v[1].listening);
        assert!(!v[1].can_close);
        v[0].process = "chrome.exe".into();
        v[1].process = "node.exe".into();
        assert_eq!(search(&v, "443").len(), 1);
        assert_eq!(search(&v, "CHROME").len(), 1);
        let by_port = search(&v, "8080");
        assert_eq!(by_port[0].process, "node.exe");
        assert_eq!(search(&v, "1234")[0].pid, 1234);
        assert_eq!(search(&v, "  ").len(), 2);
        assert!(search(&v, "zzz").is_empty());
    }

    #[test]
    fn parse_udp4_va_bang_rong() {
        assert!(parse_tcp4(&[]).is_empty());
        assert!(parse_udp4(&[0, 0, 0, 0]).is_empty());
        let mut buf = vec![];
        buf.extend_from_slice(&1u32.to_le_bytes());
        buf.extend_from_slice(&u32::from_ne_bytes([0, 0, 0, 0]).to_le_bytes());
        buf.extend_from_slice(&port_raw(5353).to_le_bytes());
        buf.extend_from_slice(&777u32.to_le_bytes());
        let v = parse_udp4(&buf);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].proto, "UDP");
        assert_eq!(v[0].local_port, 5353);
        assert_eq!(v[0].local_addr, "0.0.0.0");
        assert_eq!(v[0].pid, 777);
        assert!(v[0].listening);
        assert!(!v[0].can_close);
    }

    #[test]
    fn parse_tcp6_bang() {
        let mut row = vec![0u8; 56];
        row[0] = 0x20;
        row[1] = 0x01;
        row[15] = 0x01; // 2001::1
        row[20..24].copy_from_slice(&port_raw(443).to_le_bytes());
        let rem = [0u8; 16];
        row[24..40].copy_from_slice(&rem);
        row[44..48].copy_from_slice(&port_raw(5000).to_le_bytes());
        row[48..52].copy_from_slice(&5u32.to_le_bytes());
        row[52..56].copy_from_slice(&99u32.to_le_bytes());
        let mut buf = 1u32.to_le_bytes().to_vec();
        buf.extend_from_slice(&row);
        let v = parse_tcp6(&buf);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].family, 6);
        assert_eq!(v[0].local_addr, "2001::1");
        assert_eq!(v[0].local_port, 443);
        assert_eq!(v[0].remote_addr, "");
        assert_eq!(v[0].remote_port, 5000);
        assert_eq!(v[0].pid, 99);
        assert!(!v[0].can_close);
        let mut c = v[0].clone();
        c.remote_addr = "2001::2".into();
        c.listening = false;
        assert!(close_tcp(&c).unwrap_err().contains("IPv6"));
    }
}
