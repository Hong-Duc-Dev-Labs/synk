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
static T7S: OnceLock<Arc<Image>> = OnceLock::new();
static T7: OnceLock<Arc<Image>> = OnceLock::new();

/// 1.0.16 — ảnh cắt sát viền (chừa 3 %) cho thẻ nhỏ (trang chủ, khay, danh sách tab Thiết bị):
/// đặt cùng chiều cao là các thiết bị to đều nhau (ảnh gốc chừa nền trong mỗi ảnh một khác)
pub fn dev_card(id: &str) -> Option<Arc<Image>> {
    // ổ có kèm chữ cái: "t7s:G"
    let id = id.split_once(':').filter(|(k, _)| k.starts_with("t7")).map_or(id, |(k, _)| k);
    let (cell, bytes): (&OnceLock<Arc<Image>>, &'static [u8]) = match id {
        "mx" => (&MX_C, include_bytes!("../assets/devices/mx-master-3-card.png")),
        "viper" => (&VIPER_C, include_bytes!("../assets/devices/viper-v3-pro-card.png")),
        "seiren" => (&SEIREN_C, include_bytes!("../assets/devices/seiren-v3-chroma-card.png")),
        "tp35" => (&TP35_C, include_bytes!("../assets/devices/tp35-pro-card.png")),
        "t7s" => (&T7S, include_bytes!("../assets/devices/t7-shield.png")),
        "t7" => (&T7, include_bytes!("../assets/devices/t7.png")),
        _ => return None,
    };
    Some(cell.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))).clone())
}

/// Ảnh trang Hệ sinh thái / Ủng hộ (assets/eco), gọi theo tên file không đuôi.
pub fn eco_img(name: &str) -> Option<Arc<Image>> {
    macro_rules! pics {
        ($($n:literal . $e:literal $f:ident),* $(,)?) => {
            [$(($n, ImageFormat::$f, include_bytes!(concat!("../assets/eco/", $n, ".", $e)).as_slice())),*]
        };
    }
    static ALL: OnceLock<Vec<(&'static str, Arc<Image>)>> = OnceLock::new();
    ALL.get_or_init(|| {
        pics!(
            "eco-synk"."png" Png, "eco-mhk"."png" Png, "eco-scctlm"."png" Png, "scctlm-font"."png" Png, "magic-down"."png" Png, "sonder"."png" Png,
            "team-mhk"."jpg" Jpeg, "team-duc"."jpg" Jpeg, "ung-ho-tpbank"."png" Png, "ung-ho-techcombank"."png" Png,
        )
        .into_iter()
        .map(|(n, f, b)| (n, Arc::new(Image::from_bytes(f, b.to_vec()))))
        .collect()
    })
    .iter()
    .find(|x| x.0 == name)
    .map(|x| x.1.clone())
}
