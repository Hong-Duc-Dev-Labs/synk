//! Theo dõi cắm/rút thiết bị (USB, HID, âm thanh, Bluetooth, ổ lưu trữ).
//!
//! Tương đương `WM_DEVICECHANGE` nhưng không cần cửa sổ ẩn: đăng ký nhận thông báo của
//! Configuration Manager (`CM_Register_Notification`) cho mọi giao diện và mọi device instance.
//! Mỗi khi thiết bị/ổ thay đổi, gửi `Event::DeviceChange` để giao diện đọc lại ngay thay vì
//! chờ vòng làm mới 20 giây. Kèm vòng đối chiếu 2 giây cho chữ cái ổ và danh sách Bluetooth
//! (trường hợp Windows không gửi thông báo, vd Bluetooth Classic đã ghép nhưng vừa kết nối lại).

use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows::Win32::Devices::DeviceAndDriverInstallation::*;

unsafe extern "system" fn on_notify(
    _h: HCMNOTIFICATION,
    _ctx: *const core::ffi::c_void,
    action: CM_NOTIFY_ACTION,
    _data: *const CM_NOTIFY_EVENT_DATA,
    _size: u32,
) -> u32 {
    if matches!(
        action,
        CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL
            | CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL
            | CM_NOTIFY_ACTION_DEVICEREMOVECOMPLETE
            | CM_NOTIFY_ACTION_DEVICEINSTANCEENUMERATED
            | CM_NOTIFY_ACTION_DEVICEINSTANCESTARTED
            | CM_NOTIFY_ACTION_DEVICEINSTANCEREMOVED
    ) {
        crate::sink::emit(crate::sink::Event::DeviceChange);
    }
    0
}

fn bt_sig() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = crate::bluetooth::list().into_iter().map(|d| (d.addr, d.name)).collect();
    v.sort();
    v
}

/// Bắt đầu theo dõi thiết bị (chỉ chạy một lần; các lần sau bỏ qua).
pub fn spawn() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new().name("synk-devwatch".into()).spawn(move || unsafe {
        // Mọi loại giao diện thiết bị (USB, HID, audio endpoint, volume/ổ đĩa…).
        let mut iface = CM_NOTIFY_FILTER::default();
        iface.cbSize = size_of::<CM_NOTIFY_FILTER>() as u32;
        iface.Flags = CM_NOTIFY_FILTER_FLAG_ALL_INTERFACE_CLASSES;
        iface.FilterType = CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE;
        let mut h_iface = HCMNOTIFICATION::default();
        let _ = CM_Register_Notification(&iface, None, Some(on_notify), &mut h_iface);

        // Mọi device instance (Bluetooth, thiết bị PnP không có giao diện chuẩn…).
        let mut inst = CM_NOTIFY_FILTER::default();
        inst.cbSize = size_of::<CM_NOTIFY_FILTER>() as u32;
        inst.Flags = CM_NOTIFY_FILTER_FLAG_ALL_DEVICE_INSTANCES;
        inst.FilterType = CM_NOTIFY_FILTER_TYPE_DEVICEINSTANCE;
        let mut h_inst = HCMNOTIFICATION::default();
        let _ = CM_Register_Notification(&inst, None, Some(on_notify), &mut h_inst);

        // Dự phòng: chữ cái ổ (GetLogicalDrives) và danh sách Bluetooth đổi → vẫn cập nhật trong 2 s.
        let mut drives = crate::drives::mask();
        let mut bt = bt_sig();
        // Cắm TP35 → tự chuyển âm thanh sang nó (nhịp đầu chỉ ghi nhận hiện trạng).
        let mut tp35 = crate::periph::audio::Tp35Watch::default();
        crate::periph::audio::follow_tp35(&mut tp35);
        loop {
            std::thread::sleep(Duration::from_secs(2));
            crate::periph::audio::follow_tp35(&mut tp35);
            let dm = crate::drives::mask();
            let bs = bt_sig();
            if dm != drives || bs != bt {
                drives = dm;
                bt = bs;
                crate::sink::emit(crate::sink::Event::DeviceChange);
            }
        }
    });
}
