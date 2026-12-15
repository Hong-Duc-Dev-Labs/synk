//! Từ chữ cái ổ -> số đĩa vật lý -> nút thiết bị PnP (để đọc chính sách tháo và gửi lệnh eject).
#![allow(dead_code)]

use std::ffi::c_void;
use std::mem::size_of;
use windows::core::{Result, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::System::Ioctl::{GUID_DEVINTERFACE_DISK, IOCTL_STORAGE_GET_DEVICE_NUMBER};

use crate::util::*;

/// STORAGE_DEVICE_NUMBER.DeviceNumber của volume.
pub fn disk_number(letter: char) -> Result<u32> {
    let h = open_volume(letter, 0)?;
    let mut out = [0u8; 12];
    ioctl(&h, IOCTL_STORAGE_GET_DEVICE_NUMBER, &[], &mut out)?;
    Ok(u32_at(&out, 4))
}

/// Tìm DevInst của đĩa có số `num` qua giao diện GUID_DEVINTERFACE_DISK.
pub fn disk_devinst(num: u32) -> Option<u32> {
    unsafe {
        let set = SetupDiGetClassDevsW(
            Some(&GUID_DEVINTERFACE_DISK),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
        .ok()?;
        let mut found = None;
        let mut i = 0;
        loop {
            let mut did = SP_DEVICE_INTERFACE_DATA {
                cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(set, None, &GUID_DEVINTERFACE_DISK, i, &mut did).is_err() {
                break;
            }
            i += 1;
            let mut buf = vec![0u64; 512];
            let det = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*det).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            let mut dinfo = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiGetDeviceInterfaceDetailW(set, &did, Some(det), (buf.len() * 8) as u32, None, Some(&mut dinfo))
                .is_err()
            {
                continue;
            }
            let path_ptr = std::ptr::addr_of!((*det).DevicePath) as *const u16;
            let path = PCWSTR(path_ptr).to_string().unwrap_or_default();
            if let Ok(h) = open_path(&path, 0) {
                let mut out = [0u8; 12];
                if ioctl(&h, IOCTL_STORAGE_GET_DEVICE_NUMBER, &[], &mut out).is_ok() && u32_at(&out, 4) == num {
                    found = Some(dinfo.DevInst);
                    break;
                }
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
        found
    }
}

pub fn device_id(devinst: u32) -> String {
    let mut buf = [0u16; 512];
    unsafe {
        let _ = CM_Get_Device_IDW(devinst, &mut buf, 0);
    }
    from_wide(&buf)
}

pub fn parent(devinst: u32) -> Option<u32> {
    let mut p = 0u32;
    let r = unsafe { CM_Get_Parent(&mut p, devinst, 0) };
    (r == CR_SUCCESS).then_some(p)
}

/// CM_DRP_REMOVAL_POLICY: 1 = không tháo được, 2 = Better performance (tháo có thứ tự), 3 = Quick removal.
pub fn removal_policy(devinst: u32) -> Option<u32> {
    let mut v = 0u32;
    let mut len = 4u32;
    let r = unsafe {
        CM_Get_DevNode_Registry_PropertyW(
            devinst,
            CM_DRP_REMOVAL_POLICY,
            None,
            Some(&mut v as *mut u32 as *mut c_void),
            &mut len,
            0,
        )
    };
    (r == CR_SUCCESS).then_some(v)
}

/// Chính sách tháo (removal policy) của ổ theo chữ cái ổ; None nếu không tra được.
pub fn disk_policy(letter: char) -> Option<u32> {
    let num = disk_number(letter).ok()?;
    let dev = disk_devinst(num)?;
    removal_policy(dev)
}

pub fn policy_text(p: u32) -> &'static str {
    match p {
        1 => "không tháo được (ổ cố định)",
        2 => "Better performance — có cache ghi của Windows, BẮT BUỘC tháo an toàn",
        3 => "Quick removal — không cache ghi của Windows",
        _ => "không rõ",
    }
}

/// Tìm lại nút thiết bị theo ID (kể cả nút "ma" sau khi đã tháo).
pub fn locate(id: &str) -> Option<u32> {
    let w = wide(id);
    let mut d = 0u32;
    let r = unsafe { CM_Locate_DevNodeW(&mut d, PCWSTR(w.as_ptr()), CM_LOCATE_DEVNODE_PHANTOM) };
    (r == CR_SUCCESS).then_some(d)
}

/// Bật lại thiết bị đã tháo (xoá trạng thái "giữ để tháo"), không được thì quét lại cổng cha.
/// Trả về mô tả cách đã dùng, hoặc mã lỗi CONFIGRET.
pub fn restart(id: &str) -> std::result::Result<&'static str, u32> {
    let Some(d) = locate(id) else { return Err(0x0D) }; // CR_NO_SUCH_DEVNODE
    let r = unsafe { CM_Setup_DevNode(d, CM_SETUP_DEVNODE_READY) };
    if r == CR_SUCCESS {
        return Ok("bật lại thiết bị");
    }
    let first = r.0;
    if let Some(p) = parent(d) {
        let r2 = unsafe { CM_Reenumerate_DevNode(p, CM_REENUMERATE_FLAGS(0)) };
        if r2 == CR_SUCCESS {
            return Ok("quét lại cổng USB");
        }
    }
    Err(first)
}
