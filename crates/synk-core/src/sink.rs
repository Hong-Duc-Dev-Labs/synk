//! Chỗ nối lõi ↔ giao diện. Lõi không biết giao diện là Tauri hay GPUI: nó chỉ gọi [`emit`] với một [`Event`] có kiểu rõ ràng
//! và hỏi [`owner`] khi cần cửa sổ cha cho hộp thoại Windows. Giao diện cài một [`Sink`] lúc khởi động bằng [`set`].
//! - Bản Tauri (0.9.x): Sink = `app.emit(tên, dữ liệu)` — tên sự kiện giữ như cũ (`Event::name`).
//! - Bản GPUI: Sink = đẩy thẳng struct vào kênh, không chuỗi hoá JSON.

use std::sync::{Arc, OnceLock};

use crate::{backup, bluetooth, eject, fonts, media, metrics};

/// Mọi sự kiện lõi gửi lên giao diện.
#[derive(Clone)]
pub enum Event {
    /// số liệu mỗi 0,5 s
    Metrics(metrics::Metrics),
    /// trạng thái tháo ổ (quét app giữ ổ, đóng app, các bước tháo)
    Eject(eject::State),
    /// font đi theo ổ
    Fonts(fonts::State),
    /// quét font đã cài trong máy xong / bắt đầu (đọc lại bằng fontmay::state)
    FontMay,
    /// tiến độ sao lưu nhanh
    Backup(backup::Prog),
    /// tiến độ gom media Premiere
    MediaProg(media::Prog),
    /// thư mục lưu ảnh / video đổi → giao diện đọc lại lịch sử chụp
    CapHistory,
    /// pin thiết bị Bluetooth đang kết nối (đã ghi lịch sử)
    Bluetooth(Vec<bluetooth::BtDevice>),
    /// có thiết bị / ổ lưu trữ vừa cắm hoặc rút → giao diện đọc lại danh sách
    DeviceChange,
}

impl Event {
    /// tên sự kiện như bản 0.9.0 (giao diện Svelte nghe theo tên này)
    pub fn name(&self) -> &'static str {
        match self {
            Event::Metrics(_) => "metrics",
            Event::Eject(_) => "eject",
            Event::Fonts(_) => "fonts",
            Event::FontMay => "font-may",
            Event::Backup(_) => "backup",
            Event::MediaProg(_) => "media-prog",
            Event::CapHistory => "cap-history",
            Event::Bluetooth(_) => "bluetooth",
            Event::DeviceChange => "device-change",
        }
    }
}

/// Giao diện cài cái này để nhận sự kiện.
pub trait Sink: Send + Sync + 'static {
    fn send(&self, event: Event);
    /// HWND cửa sổ chính (làm cha cho hộp chọn thư mục…); 0 = không có
    fn owner(&self) -> isize {
        0
    }
}

static SINK: OnceLock<Arc<dyn Sink>> = OnceLock::new();

/// Cài Sink (gọi 1 lần lúc khởi động, trước khi chạy luồng số liệu). Lần sau bị bỏ qua.
pub fn set(sink: Arc<dyn Sink>) {
    let _ = SINK.set(sink);
}

/// Gửi sự kiện; chưa cài Sink (vd. trong test) thì bỏ qua.
pub fn emit(event: Event) {
    if let Some(s) = SINK.get() {
        s.send(event);
    }
}

/// HWND cửa sổ chính, 0 nếu chưa có.
pub fn owner() -> isize {
    SINK.get().map(|s| s.owner()).unwrap_or(0)
}
