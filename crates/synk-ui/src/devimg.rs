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

/// ổ có kèm chữ cái: "t7s:G" → "t7s"
fn kind(id: &str) -> &str {
    id.split_once(':').filter(|(k, _)| k.starts_with("t7")).map_or(id, |(k, _)| k)
}

/// Ảnh cắt sát viền cho thẻ nhỏ (trang chủ, khay, danh sách tab Thiết bị): đặt cùng chiều cao là các thiết bị to
/// đều nhau. `wide` = bản xoay ngang.
pub fn dev_card(id: &str, wide: bool) -> Option<Arc<Image>> {
    macro_rules! pics {
        ($(($id:literal, $wide:literal, $f:literal)),* $(,)?) => {
            match (kind(id), wide) {
                $(($id, $wide) => {
                    static C: OnceLock<Arc<Image>> = OnceLock::new();
                    Some(C.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!(concat!("../assets/devices/", $f, ".png")).to_vec()))).clone())
                })*
                _ => None,
            }
        };
    }
    pics!(
        ("mx", false, "mx-master-3-card"),
        ("mx", true, "mx-master-3-ngang"),
        ("viper", false, "viper-v3-pro-card"),
        ("viper", true, "viper-v3-pro-ngang"),
        ("seiren", false, "seiren-v3-chroma-card"),
        ("tp35", false, "tp35-pro-card"),
        ("tp35", true, "tp35-pro-ngang"),
        ("t7s", false, "t7-shield"),
        ("t7s", true, "t7-shield-ngang"),
        ("t7", false, "t7"),
        ("t7", true, "t7-ngang"),
    )
}

/// Tỉ lệ rộng / cao của ảnh dọc, và ảnh có bắt buộc đứng không (micro nằm ngang trông sai).
pub fn shape(id: &str) -> (f32, bool) {
    match kind(id) {
        "mx" => (507. / 733., false),
        "viper" => (203. / 384., false),
        "seiren" => (185. / 400., true),
        "tp35" => (474. / 865., false),
        "t7s" => (293. / 440., false),
        "t7" => (292. / 440., false),
        _ => (1., true),
    }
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
