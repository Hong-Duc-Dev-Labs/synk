//! Thiết bị ngoại vi (kế hoạch 08/12: chuột Razer Viper V3 Pro, mic Razer Seiren V3 Chroma, DAC TP35 Pro, phụ kiện khác).
//!
//! - [`hid`]: liệt kê giao diện HID (chỉ hỏi thông tin, không chiếm thiết bị).
//! - [`audio`]: loa / mic của Windows — điều khiển cơ bản cho mọi thiết bị âm thanh.
//! - [`razer`]: kênh lệnh của chuột Razer (hiện chỉ lệnh đọc).
//! - TP35 Pro: đọc thông tin, chỉnh EQ và tiền khuếch đại qua HID.

pub mod audio;
pub mod mixer;
pub mod hid;
pub mod logitech;
pub mod razer;
pub mod tp35;
pub mod tp35_eq;

use serde::Serialize;

/// Thiết bị S.ynk biết cách điều khiển riêng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Kind {
    /// Razer Viper V3 Pro (dongle HyperSpeed 1532:00C1, cắm dây 1532:00C0).
    RazerViperV3Pro,
    /// Razer Seiren V3 Chroma (1532:056F).
    RazerSeirenV3Chroma,
    /// TP35 Pro, DAC của Walk Play / EPZ (3302:43E6) — có kênh Walkplay HID (EQ, bộ lọc, mic).
    Tp35Pro,
    /// TP35 bản thường (EPZ, 2FC6:F092) — chỉ có HID consumer control + loa; không mở kênh EQ.
    Tp35,
    /// Đầu thu Logitech (Unifying/Bolt…) — chuột MX Master… cắm qua đó.
    LogitechReceiver,
    /// Thiết bị khác: chỉ điều khiển chung (âm lượng nếu là thiết bị âm thanh).
    Generic,
}

impl Kind {
    pub fn from_ids(vid: u16, pid: u16) -> Kind {
        match (vid, pid) {
            (0x1532, 0x00C0 | 0x00C1) => Kind::RazerViperV3Pro,
            (0x1532, 0x056F) => Kind::RazerSeirenV3Chroma,
            (0x3302, 0x43E6) => Kind::Tp35Pro,
            (0x2FC6, 0xF092) => Kind::Tp35,
            (logitech::VID, p) if logitech::RECEIVERS.contains(&p) => Kind::LogitechReceiver,
            _ => Kind::Generic,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::RazerViperV3Pro => "Razer Viper V3 Pro",
            Kind::RazerSeirenV3Chroma => "Razer Seiren V3 Chroma",
            Kind::Tp35Pro => "TP35 Pro",
            Kind::Tp35 => "TP35",
            Kind::LogitechReceiver => "Chuột Logitech",
            Kind::Generic => "",
        }
    }

    /// Chữ có trong tên endpoint âm thanh của thiết bị (để ghép loa/mic với thiết bị USB).
    fn audio_hint(self) -> Option<&'static str> {
        match self {
            Kind::RazerSeirenV3Chroma => Some("Seiren V3 Chroma"),
            Kind::Tp35Pro | Kind::Tp35 => Some("TP35"),
            _ => None,
        }
    }
}

/// Một thiết bị USB (gộp mọi giao diện HID cùng VID/PID) + loa/mic Windows của nó.
#[derive(Debug, Clone, Serialize)]
pub struct Device {
    pub kind: Kind,
    pub vid: u16,
    pub pid: u16,
    pub name: String,
    pub manufacturer: String,
    pub ifaces: Vec<hid::HidIface>,
    pub audio: Vec<audio::Endpoint>,
}

impl Device {
    pub fn id(&self) -> String {
        format!("{:04X}:{:04X}", self.vid, self.pid)
    }
}

/// Thiết bị đang cắm: mọi thiết bị S.ynk biết + mọi thiết bị HID có kênh vendor-defined (thường là phụ kiện có
/// phần mềm hãng). Bỏ qua thiết bị HID thuần (bàn phím/chuột thường không có kênh riêng).
pub fn scan() -> Vec<Device> {
    let ifaces = hid::list(None);
    let endpoints = audio::list();
    let mut devs: Vec<Device> = Vec::new();
    for i in ifaces {
        match devs.iter_mut().find(|d| d.vid == i.vid && d.pid == i.pid) {
            Some(d) => {
                if d.name.is_empty() {
                    d.name = i.product.clone();
                }
                d.ifaces.push(i);
            }
            None => devs.push(Device {
                kind: Kind::from_ids(i.vid, i.pid),
                vid: i.vid,
                pid: i.pid,
                name: i.product.clone(),
                manufacturer: i.manufacturer.clone(),
                ifaces: vec![i],
                audio: Vec::new(),
            }),
        }
    }
    devs.retain(|d| d.kind != Kind::Generic || d.ifaces.iter().any(|i| i.vendor_defined()));
    for d in &mut devs {
        if d.kind != Kind::Generic {
            d.name = d.kind.name().to_string();
        }
        let hint = d.kind.audio_hint().map(str::to_string).or_else(|| (!d.name.is_empty()).then(|| d.name.clone()));
        if let Some(h) = hint {
            let h = h.to_lowercase();
            d.audio = endpoints.iter().filter(|e| e.name.to_lowercase().contains(&h)).cloned().collect();
        }
    }
    devs.sort_by_key(|d| (d.kind == Kind::Generic, d.name.clone()));
    devs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_devices() {
        assert_eq!(Kind::from_ids(0x1532, 0x00C1), Kind::RazerViperV3Pro);
        assert_eq!(Kind::from_ids(0x1532, 0x056F), Kind::RazerSeirenV3Chroma);
        assert_eq!(Kind::from_ids(0x3302, 0x43E6), Kind::Tp35Pro);
        assert_eq!(Kind::from_ids(0x2FC6, 0xF092), Kind::Tp35);
        assert_eq!(Kind::from_ids(0x046D, 0xC52B), Kind::LogitechReceiver);
        assert_eq!(Kind::from_ids(0x046D, 0x0001), Kind::Generic);
    }
}
