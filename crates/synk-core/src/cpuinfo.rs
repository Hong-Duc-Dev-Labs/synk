//! Danh sách nhân CPU và luồng của từng nhân, phân biệt nhân P / nhân E (EfficiencyClass).

use serde::Serialize;
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, RelationProcessorCore, SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};

use crate::util::{u16_at, u32_at, u64_at};

#[derive(Serialize, Clone, Debug)]
pub struct Core {
    /// EfficiencyClass: số lớn hơn = nhân hiệu năng (P). Máy không lai thì mọi nhân bằng nhau.
    pub eff: u8,
    /// chỉ số luồng (logical processor) thuộc nhân này
    pub threads: Vec<usize>,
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
