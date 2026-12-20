//! Xếp cửa sổ (snap) trên vùng làm việc của màn hình đang chứa cửa sổ đích:
//! nửa trái/phải/trên/dưới, 4 góc, 1/3 trái/giữa/phải, và giữa lớn 80 %.
//! Hình học thuần (test với hình chữ nhật tổng hợp) + gọi Win32 `SetWindowPos` không kích hoạt cửa sổ.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self { left, top, right, bottom }
    }

    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapZone {
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftThird,
    CenterThird,
    RightThird,
    Center,
}

impl SnapZone {
    pub const ALL: [SnapZone; 12] = [
        Self::LeftHalf,
        Self::RightHalf,
        Self::TopHalf,
        Self::BottomHalf,
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
        Self::LeftThird,
        Self::CenterThird,
        Self::RightThird,
        Self::Center,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::LeftHalf => "snap-left",
            Self::RightHalf => "snap-right",
            Self::TopHalf => "snap-top",
            Self::BottomHalf => "snap-bottom",
            Self::TopLeft => "snap-tl",
            Self::TopRight => "snap-tr",
            Self::BottomLeft => "snap-bl",
            Self::BottomRight => "snap-br",
            Self::LeftThird => "snap-third-left",
            Self::CenterThird => "snap-third-center",
            Self::RightThird => "snap-third-right",
            Self::Center => "snap-center",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|z| z.id() == id)
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::LeftHalf => "Xếp cửa sổ: nửa trái",
            Self::RightHalf => "Xếp cửa sổ: nửa phải",
            Self::TopHalf => "Xếp cửa sổ: nửa trên",
            Self::BottomHalf => "Xếp cửa sổ: nửa dưới",
            Self::TopLeft => "Xếp cửa sổ: góc trên-trái",
            Self::TopRight => "Xếp cửa sổ: góc trên-phải",
            Self::BottomLeft => "Xếp cửa sổ: góc dưới-trái",
            Self::BottomRight => "Xếp cửa sổ: góc dưới-phải",
            Self::LeftThird => "Xếp cửa sổ: 1/3 trái",
            Self::CenterThird => "Xếp cửa sổ: 1/3 giữa",
            Self::RightThird => "Xếp cửa sổ: 1/3 phải",
            Self::Center => "Xếp cửa sổ: giữa (80%)",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::Center => "Đưa cửa sổ đang dùng về giữa màn hình, cỡ 80%",
            _ => "Chia cửa sổ đang dùng trước khi mở Spotlight",
        }
    }

    pub fn keywords(self) -> &'static [&'static str] {
        match self {
            Self::LeftHalf => &["trai", "left", "nua trai", "snap", "chia doi", "1/2", "xep cua so", "cua so"],
            Self::RightHalf => &["phai", "right", "nua phai", "snap", "chia doi", "1/2", "xep cua so", "cua so"],
            Self::TopHalf => &["tren", "top", "nua tren", "snap", "xep cua so", "cua so"],
            Self::BottomHalf => &["duoi", "bottom", "nua duoi", "snap", "xep cua so", "cua so"],
            Self::TopLeft => &["goc", "goc tren trai", "top left", "trai tren", "snap", "1/4", "xep cua so", "cua so"],
            Self::TopRight => &["goc", "goc tren phai", "top right", "phai tren", "snap", "1/4", "xep cua so", "cua so"],
            Self::BottomLeft => &["goc", "goc duoi trai", "bottom left", "trai duoi", "snap", "1/4", "xep cua so", "cua so"],
            Self::BottomRight => &["goc", "goc duoi phai", "bottom right", "phai duoi", "snap", "1/4", "xep cua so", "cua so"],
            Self::LeftThird => &["1/3", "trai", "left third", "phan ba trai", "snap", "xep cua so", "cua so"],
            Self::CenterThird => &["1/3", "giua", "center third", "phan ba giua", "snap", "xep cua so", "cua so"],
            Self::RightThird => &["1/3", "phai", "right third", "phan ba phai", "snap", "xep cua so", "cua so"],
            Self::Center => &["giua", "center", "centre", "chinh giua", "snap", "xep cua so", "cua so"],
        }
    }
}

/// Tính hình chữ nhật đích theo phần trăm vùng làm việc (không khoảng hở, chia đều phần dư).
/// Vùng làm việc rỗng / âm → `None`.
pub fn snap_rect(work: Rect, zone: SnapZone) -> Option<Rect> {
    let (l, t, r, b) = (work.left, work.top, work.right, work.bottom);
    let (w, h) = (work.width(), work.height());
    if w <= 0 || h <= 0 {
        return None;
    }
    let mx = l + w / 2;
    let my = t + h / 2;
    let x1 = l + w / 3;
    let x2 = l + (w * 2) / 3;
    let margin_x = w / 10;
    let margin_y = h / 10;
    Some(match zone {
        SnapZone::LeftHalf => Rect::new(l, t, mx, b),
        SnapZone::RightHalf => Rect::new(mx, t, r, b),
        SnapZone::TopHalf => Rect::new(l, t, r, my),
        SnapZone::BottomHalf => Rect::new(l, my, r, b),
        SnapZone::TopLeft => Rect::new(l, t, mx, my),
        SnapZone::TopRight => Rect::new(mx, t, r, my),
        SnapZone::BottomLeft => Rect::new(l, my, mx, b),
        SnapZone::BottomRight => Rect::new(mx, my, r, b),
        SnapZone::LeftThird => Rect::new(l, t, x1, b),
        SnapZone::CenterThird => Rect::new(x1, t, x2, b),
        SnapZone::RightThird => Rect::new(x2, t, r, b),
        SnapZone::Center => Rect::new(l + margin_x, t + margin_y, r - margin_x, b - margin_y),
    })
}

/// Xếp cửa sổ Win32 (HWND dạng isize) vào vùng làm việc của màn hình chứa nó.
/// Khôi phục trước nếu đang thu nhỏ / phóng to; `SetWindowPos` không kích hoạt (`SWP_NOZORDER | SWP_NOACTIVATE`).
pub fn snap_window(hwnd_raw: isize, zone: SnapZone) -> Result<(), String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindow, IsZoomed, SetWindowPos, ShowWindow, SWP_NOACTIVATE, SWP_NOZORDER, SW_RESTORE};
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    if hwnd_raw == 0 || unsafe { !IsWindow(Some(hwnd)).as_bool() } {
        return Err("Không có cửa sổ đích để xếp".into());
    }
    unsafe {
        let hm = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(hm, &mut mi).as_bool() {
            return Err("Không đọc được vùng làm việc của màn hình".into());
        }
        let work = Rect::new(mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom);
        let r = snap_rect(work, zone).ok_or_else(|| "Vùng làm việc màn hình không hợp lệ".to_string())?;
        if IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        SetWindowPos(hwnd, None, r.left, r.top, r.width(), r.height(), SWP_NOZORDER | SWP_NOACTIVATE)
            .map_err(|e| format!("Không xếp được cửa sổ: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1040 };

    #[test]
    fn halves_and_quarters_geometry() {
        assert_eq!(snap_rect(WORK, SnapZone::LeftHalf), Some(Rect::new(0, 0, 960, 1040)));
        assert_eq!(snap_rect(WORK, SnapZone::RightHalf), Some(Rect::new(960, 0, 1920, 1040)));
        assert_eq!(snap_rect(WORK, SnapZone::TopHalf), Some(Rect::new(0, 0, 1920, 520)));
        assert_eq!(snap_rect(WORK, SnapZone::BottomHalf), Some(Rect::new(0, 520, 1920, 1040)));
        assert_eq!(snap_rect(WORK, SnapZone::TopLeft), Some(Rect::new(0, 0, 960, 520)));
        assert_eq!(snap_rect(WORK, SnapZone::TopRight), Some(Rect::new(960, 0, 1920, 520)));
        assert_eq!(snap_rect(WORK, SnapZone::BottomLeft), Some(Rect::new(0, 520, 960, 1040)));
        assert_eq!(snap_rect(WORK, SnapZone::BottomRight), Some(Rect::new(960, 520, 1920, 1040)));
    }

    #[test]
    fn thirds_and_center_with_offsets_and_odd_sizes() {
        let w = Rect::new(-1920, 40, 0, 1120); // màn bên trái, chừa taskbar
        assert_eq!(snap_rect(w, SnapZone::LeftThird), Some(Rect::new(-1920, 40, -1280, 1120)));
        assert_eq!(snap_rect(w, SnapZone::CenterThird), Some(Rect::new(-1280, 40, -640, 1120)));
        assert_eq!(snap_rect(w, SnapZone::RightThird), Some(Rect::new(-640, 40, 0, 1120)));
        let c = snap_rect(w, SnapZone::Center).unwrap();
        assert_eq!(c, Rect::new(-1728, 148, -192, 1012));
        assert_eq!(c.width(), 1536);
        assert_eq!(c.height(), 864);
        // kích thước lẻ: các phần ghép kín vùng làm việc, không chồng / hụt
        let odd = Rect::new(10, 20, 1011, 721); // 1001 × 701
        let l = snap_rect(odd, SnapZone::LeftHalf).unwrap();
        let r = snap_rect(odd, SnapZone::RightHalf).unwrap();
        assert_eq!((l.left, l.right), (10, 10 + 500));
        assert_eq!((r.left, r.right), (510, 1011));
        let l3 = snap_rect(odd, SnapZone::LeftThird).unwrap();
        let c3 = snap_rect(odd, SnapZone::CenterThird).unwrap();
        let r3 = snap_rect(odd, SnapZone::RightThird).unwrap();
        assert_eq!((l3.left, l3.right), (10, 343));
        assert_eq!((c3.left, c3.right), (343, 677));
        assert_eq!((r3.left, r3.right), (677, 1011), "phần dư dồn vào 1/3 phải");
        for z in SnapZone::ALL {
            let x = snap_rect(odd, z).unwrap();
            assert!(x.width() > 0 && x.height() > 0);
            assert!(x.left >= odd.left && x.right <= odd.right && x.top >= odd.top && x.bottom <= odd.bottom, "{z:?}");
        }
    }

    #[test]
    fn invalid_small_rects_do_not_panic() {
        for bad in [Rect::new(0, 0, 0, 0), Rect::new(10, 10, 5, 20), Rect::new(0, 0, 100, 0)] {
            for z in SnapZone::ALL {
                assert!(snap_rect(bad, z).is_none());
            }
        }
        let tiny = Rect::new(0, 0, 2, 2);
        for z in SnapZone::ALL {
            if let Some(r) = snap_rect(tiny, z) {
                assert!(r.width() >= 0 && r.height() >= 0);
            }
        }
    }

    #[test]
    fn zone_ids_titles_keywords_unique_and_snap_target_classification() {
        let mut ids = std::collections::HashSet::new();
        for z in SnapZone::ALL {
            assert!(ids.insert(z.id()));
            assert_eq!(SnapZone::from_id(z.id()), Some(z));
            assert!(z.title().to_lowercase().contains("xếp cửa sổ"));
            assert!(!z.keywords().is_empty());
            assert!(z.subtitle().len() > 5);
        }
        assert_eq!(SnapZone::from_id("khong-co"), None);
        // nhận diện từ khoá Việt/Anh
        assert!(SnapZone::RightHalf.keywords().contains(&"phai"));
        assert!(SnapZone::LeftHalf.keywords().contains(&"trai"));
        assert!(SnapZone::Center.keywords().contains(&"giua"));
        assert!(SnapZone::TopLeft.keywords().contains(&"goc"));
        assert!(SnapZone::LeftThird.keywords().contains(&"1/3"));
    }
}
