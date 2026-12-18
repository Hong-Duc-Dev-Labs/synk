//! Danh sách nhân CPU và luồng của từng nhân, phân biệt nhân P / nhân E (EfficiencyClass).

use serde::Serialize;
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, RelationCache, RelationProcessorCore, SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};

use crate::util::{u16_at, u32_at, u64_at};

#[derive(Serialize, Clone, Debug)]
pub struct Core {
    /// EfficiencyClass: số lớn hơn = nhân hiệu năng (P). Máy không lai thì mọi nhân bằng nhau.
    pub eff: u8,
    /// chỉ số luồng (logical processor) thuộc nhân này
    pub threads: Vec<usize>,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Caches {
    pub l1_kb: u64,
    pub l2_kb: u64,
    pub l3_kb: u64,
}

/// Cộng dung lượng cache từ buffer `RelationCache` (mỗi mục: header 8 byte + CACHE_RELATIONSHIP).
pub fn parse_caches(buf: &[u8]) -> Caches {
    let mut c = Caches::default();
    let mut off = 0usize;
    while off + 20 <= buf.len() {
        let size = u32_at(buf, off + 4) as usize;
        if size < 20 || off + size > buf.len() {
            break;
        }
        let level = buf[off + 8];
        let bytes = u32_at(buf, off + 12) as u64;
        match level {
            1 => c.l1_kb += bytes / 1024,
            2 => c.l2_kb += bytes / 1024,
            3 => c.l3_kb += bytes / 1024,
            _ => {}
        }
        off += size;
    }
    c
}

/// Dung lượng cache L1 / L2 / L3 (KB, tổng các mục Windows báo).
pub fn caches() -> Caches {
    unsafe {
        let mut len = 0u32;
        let _ = GetLogicalProcessorInformationEx(RelationCache, None, &mut len);
        if len == 0 {
            return Caches::default();
        }
        let mut buf = vec![0u8; len as usize];
        if GetLogicalProcessorInformationEx(RelationCache, Some(buf.as_mut_ptr() as *mut SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX), &mut len).is_err() {
            return Caches::default();
        }
        buf.truncate(len as usize);
        parse_caches(&buf)
    }
}

pub fn cores() -> Vec<Core> {
    unsafe {
        let mut len = 0u32;
        let _ = GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut len);
        if len == 0 {
            return vec![];
        }
        let mut buf = vec![0u8; len as usize];
        if GetLogicalProcessorInformationEx(
            RelationProcessorCore,
            Some(buf.as_mut_ptr() as *mut SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX),
            &mut len,
        )
        .is_err()
        {
            return vec![];
        }
        // bố cục: Relationship u32 · Size u32 · PROCESSOR_RELATIONSHIP { Flags u8, EfficiencyClass u8,
        // Reserved[20], GroupCount u16, (đệm) GroupMask[GROUP_AFFINITY{Mask u64, Group u16, Reserved[3]}] @ +32 }
        let mut out = vec![];
        let mut off = 0usize;
        let len = len as usize;
        while off + 34 <= len {
            let size = u32_at(&buf, off + 4) as usize;
            if size == 0 {
                break;
            }
            let eff = buf[off + 9];
            let groups = u16_at(&buf, off + 30) as usize;
            let mut threads = vec![];
            for g in 0..groups {
                let base = off + 32 + g * 16;
                if base + 10 > len {
                    break;
                }
                let mask = u64_at(&buf, base);
                let grp = u16_at(&buf, base + 8) as usize;
                for b in 0..64 {
                    if mask >> b & 1 == 1 {
                        threads.push(grp * 64 + b);
                    }
                }
            }
            out.push(Core { eff, threads });
            off += size;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(level: u8, bytes: u32) -> Vec<u8> {
        let mut b = vec![0u8; 48];
        b[0..4].copy_from_slice(&2u32.to_le_bytes()); // RelationCache
        b[4..8].copy_from_slice(&48u32.to_le_bytes());
        b[8] = level;
        b[12..16].copy_from_slice(&bytes.to_le_bytes());
        b
    }

    #[test]
    fn cache_parse() {
        let mut buf = vec![];
        buf.extend(entry(1, 48 * 1024));
        buf.extend(entry(1, 32 * 1024));
        buf.extend(entry(2, 1280 * 1024));
        buf.extend(entry(3, 24 * 1024 * 1024));
        let c = parse_caches(&buf);
        assert_eq!(c.l1_kb, 80);
        assert_eq!(c.l2_kb, 1280);
        assert_eq!(c.l3_kb, 24 * 1024);
        assert_eq!(parse_caches(&[]), Caches::default());
    }
}
