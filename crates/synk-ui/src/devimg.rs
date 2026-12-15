//! 09/12 — ảnh thiết bị (app/src/assets/devices, nền trong) nhúng vào exe, dùng cho thẻ Thiết bị ở Trang chủ, khay, tab Thiết bị.
use gpui_kit::{Image, ImageFormat};
use std::sync::{Arc, OnceLock};

static MX: OnceLock<Arc<Image>> = OnceLock::new();
static VIPER: OnceLock<Arc<Image>> = OnceLock::new();
static SEIREN: OnceLock<Arc<Image>> = OnceLock::new();
static TP35: OnceLock<Arc<Image>> = OnceLock::new();

/// id: "mx" · "viper" · "seiren" · "tp35"
pub fn dev_img(id: &str) -> Option<Arc<Image>> {
    let (cell, bytes): (&OnceLock<Arc<Image>>, &'static [u8]) = match id {
        "mx" => (&MX, include_bytes!("../assets/devices/mx-master-3.png")),
        "viper" => (&VIPER, include_bytes!("../assets/devices/viper-v3-pro.png")),
        "seiren" => (&SEIREN, include_bytes!("../assets/devices/seiren-v3-chroma.png")),
        "tp35" => (&TP35, include_bytes!("../assets/devices/tp35-pro.png")),
        _ => return None,
    };
    Some(cell.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))).clone())
}

static MX_C: OnceLock<Arc<Image>> = OnceLock::new();
static VIPER_C: OnceLock<Arc<Image>> = OnceLock::new();
static SEIREN_C: OnceLock<Arc<Image>> = OnceLock::new();
static TP35_C: OnceLock<Arc<Image>> = OnceLock::new();

/// 1.0.16 — ảnh cắt sát viền (chừa 3 %) cho thẻ nhỏ (trang chủ, khay, danh sách tab Thiết bị):
/// đặt cùng chiều cao là các thiết bị to đều nhau (ảnh gốc chừa nền trong mỗi ảnh một khác)
pub fn dev_card(id: &str) -> Option<Arc<Image>> {
    let (cell, bytes): (&OnceLock<Arc<Image>>, &'static [u8]) = match id {
        "mx" => (&MX_C, include_bytes!("../assets/devices/mx-master-3-card.png")),
        "viper" => (&VIPER_C, include_bytes!("../assets/devices/viper-v3-pro-card.png")),
        "seiren" => (&SEIREN_C, include_bytes!("../assets/devices/seiren-v3-chroma-card.png")),
        "tp35" => (&TP35_C, include_bytes!("../assets/devices/tp35-pro-card.png")),
        _ => return None,
    };
    Some(cell.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))).clone())
}
