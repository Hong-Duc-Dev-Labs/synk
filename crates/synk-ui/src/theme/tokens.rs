// SINH TỰ ĐỘNG bởi app-rs/tools/chuan-ui/sinh-token.mjs từ app/src (theme.ts, lcd.ts, app.css, ui-standard.css).
// ĐỪNG SỬA TAY — sửa nguồn Svelte rồi chạy lại: node app-rs/tools/chuan-ui/sinh-token.mjs
#![allow(clippy::all)]
use gpui_kit::Rgba;

/// Thang cỡ chung mọi chủ đề (ui-standard.css :root — luật SCCTLM_Vector)
pub mod scale {
    pub const FS_XS: f32 = 10.0;
    pub const FS_SM: f32 = 11.0;
    pub const FS_MD: f32 = 13.0;
    pub const FS_LG: f32 = 15.0;
    pub const H_SM: f32 = 20.0;
    pub const H_MD: f32 = 26.0;
    pub const H_LG: f32 = 32.0;
    pub const R_CHK: f32 = 4.0;
    pub const R_ICO: f32 = 6.0;
    pub const R_BOX: f32 = 8.0;
    pub const R_CARD: f32 = 18.0;
    pub const R_PILL: f32 = 999.0;
    pub const PAD_CARD: f32 = 10.0;
    pub const GAP_ROW: f32 = 8.0;
    pub const GAP_PRI: f32 = 10.0;
    pub const GAP_CARD: f32 = 10.0;
}

/// Font (app.css --ui / --mono; tệp TTF trong assets/fonts)
pub const FONT_UI: &str = "Be Vietnam Pro";
pub const FONT_MONO: &str = "JetBrains Mono";

/// Biến màu CSS của 1 chủ đề (--bg, --s1… — app.css :root + theme.ts css)
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Rgba,
    pub s1: Rgba,
    pub s2: Rgba,
    pub s3: Rgba,
    pub line: Rgba,
    pub line2: Rgba,
    pub t1: Rgba,
    pub t2: Rgba,
    pub t3: Rgba,
    pub ok: Rgba,
    pub warn: Rgba,
    pub bad: Rgba,
    pub acc: Rgba,
    pub temp: Rgba,
    pub dot_off: Rgba,
    pub lcd_bg: Rgba,
    pub card_l: Option<Rgba>,
    pub card_l2: Option<Rgba>,
    pub ink: Option<Rgba>,
    pub ink2: Option<Rgba>,
    pub ink3: Option<Rgba>,
}

/// Màu màn chấm (lcd.ts C)
#[derive(Clone, Copy, Debug)]
pub struct LcdC {
    pub ok: Rgba,
    pub warn: Rgba,
    pub bad: Rgba,
    pub off: Rgba,
    pub dim: Rgba,
    pub temp: Rgba,
    pub acc: Rgba,
    pub e: Rgba,
}

/// Màu riêng từng mục (lcd.ts CAT / CAT2)
#[derive(Clone, Copy, Debug)]
pub struct Cat {
    pub cpu: Rgba,
    pub gpu: Rgba,
    pub ram: Rgba,
    pub ssd: Rgba,
    pub net: Rgba,
}

/// Màu vẽ canvas (lcd.ts T) — nền màn chấm, lưới, trục, khung gợi ý…
#[derive(Clone, Copy, Debug)]
pub struct LcdT {
    pub lcd_bg: Rgba,
    pub small_bg: Rgba,
    pub sep: Rgba,
    pub idle: Rgba,
    pub axis: Rgba,
    pub grid: Rgba,
    pub cursor: Rgba,
    pub tip_bg: Rgba,
    pub tip_line: Rgba,
    pub tip_text: Rgba,
    pub tip_dim: Rgba,
    pub tip_bars: bool,
    pub fill: bool,
    /// màu chữ số màn chấm; None = theo màu mục
    pub digit: Option<Rgba>,
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub id: char,
    pub name: &'static str,
    pub hint: &'static str,
    /// 4 ô màu xem trước trong menu chủ đề (theme.ts sw)
    pub sw: [Rgba; 4],
    pub css: Palette,
    pub c: LcdC,
    pub cat: Cat,
    pub cat2: Cat,
    pub t: LcdT,
}

/// Chủ đề mặc định (theme.ts currentTheme: 'b')
pub const DEFAULT_THEME: usize = 1;

pub const THEMES: [Theme; 4] = [
    Theme {
        id: 'a',
        name: "A · Lime Bento",
        hint: "Than + xanh chanh, thẻ bo lớn, thẻ ổ tô nền chanh",
        sw: [Rgba { r: 0.1137, g: 0.1137, b: 0.1137, a: 1.0 }, Rgba { r: 0.8314, g: 0.9686, b: 0.4157, a: 1.0 }, Rgba { r: 0.498, g: 0.8392, b: 1.0, a: 1.0 }, Rgba { r: 1.0, g: 0.6196, b: 0.4314, a: 1.0 }],
        css: Palette {
            bg: Rgba { r: 0.0431, g: 0.0431, b: 0.0431, a: 1.0 },
            s1: Rgba { r: 0.0784, g: 0.0784, b: 0.0784, a: 1.0 },
            s2: Rgba { r: 0.1137, g: 0.1137, b: 0.1137, a: 1.0 },
            s3: Rgba { r: 0.1529, g: 0.1529, b: 0.1529, a: 1.0 },
            line: Rgba { r: 0.1412, g: 0.1412, b: 0.1412, a: 1.0 },
            line2: Rgba { r: 0.1961, g: 0.1961, b: 0.1961, a: 1.0 },
            t1: Rgba { r: 0.9569, g: 0.9569, b: 0.9373, a: 1.0 },
            t2: Rgba { r: 0.651, g: 0.651, b: 0.6275, a: 1.0 },
            t3: Rgba { r: 0.4235, g: 0.4235, b: 0.4039, a: 1.0 },
            ok: Rgba { r: 0.8314, g: 0.9686, b: 0.4157, a: 1.0 },
            warn: Rgba { r: 0.9608, g: 0.7098, b: 0.2667, a: 1.0 },
            bad: Rgba { r: 1.0, g: 0.4196, b: 0.4196, a: 1.0 },
            acc: Rgba { r: 0.7255, g: 0.6078, b: 1.0, a: 1.0 },
            temp: Rgba { r: 1.0, g: 0.6157, b: 0.3608, a: 1.0 },
            dot_off: Rgba { r: 0.1373, g: 0.1373, b: 0.1373, a: 1.0 },
            lcd_bg: Rgba { r: 0.0627, g: 0.0627, b: 0.0627, a: 1.0 },
            card_l: None,
            card_l2: None,
            ink: None,
            ink2: None,
            ink3: None,
        },
        c: LcdC { ok: Rgba { r: 0.8314, g: 0.9686, b: 0.4157, a: 1.0 }, warn: Rgba { r: 0.9608, g: 0.7098, b: 0.2667, a: 1.0 }, bad: Rgba { r: 1.0, g: 0.4196, b: 0.4196, a: 1.0 }, off: Rgba { r: 0.1255, g: 0.1255, b: 0.1255, a: 1.0 }, dim: Rgba { r: 0.0784, g: 0.0863, b: 0.1137, a: 1.0 }, temp: Rgba { r: 1.0, g: 0.6157, b: 0.3608, a: 1.0 }, acc: Rgba { r: 0.7255, g: 0.6078, b: 1.0, a: 1.0 }, e: Rgba { r: 0.3922, g: 0.8353, b: 0.9412, a: 1.0 } },
        cat: Cat { cpu: Rgba { r: 0.8314, g: 0.9686, b: 0.4157, a: 1.0 }, gpu: Rgba { r: 0.7255, g: 0.6078, b: 1.0, a: 1.0 }, ram: Rgba { r: 1.0, g: 0.6196, b: 0.4314, a: 1.0 }, ssd: Rgba { r: 0.498, g: 0.8392, b: 1.0, a: 1.0 }, net: Rgba { r: 1.0, g: 0.5608, b: 0.7843, a: 1.0 } },
        cat2: Cat { cpu: Rgba { r: 0.9333, g: 0.9843, b: 0.7686, a: 1.0 }, gpu: Rgba { r: 0.8784, g: 0.8235, b: 1.0, a: 1.0 }, ram: Rgba { r: 1.0, g: 0.8235, b: 0.7333, a: 1.0 }, ssd: Rgba { r: 0.7686, g: 0.9255, b: 1.0, a: 1.0 }, net: Rgba { r: 1.0, g: 0.8157, b: 0.9059, a: 1.0 } },
        t: LcdT {
            lcd_bg: Rgba { r: 0.0627, g: 0.0627, b: 0.0627, a: 1.0 },
            small_bg: Rgba { r: 0.0784, g: 0.0784, b: 0.0784, a: 1.0 },
            sep: Rgba { r: 0.149, g: 0.149, b: 0.149, a: 1.0 },
            idle: Rgba { r: 0.2275, g: 0.2275, b: 0.2275, a: 1.0 },
            axis: Rgba { r: 0.4235, g: 0.4235, b: 0.4039, a: 1.0 },
            grid: Rgba { r: 1.0, g: 1.0, b: 1.0, a: 0.07 },
            cursor: Rgba { r: 1.0, g: 1.0, b: 1.0, a: 0.22 },
            tip_bg: Rgba { r: 0.1176, g: 0.1176, b: 0.1176, a: 0.97 },
            tip_line: Rgba { r: 1.0, g: 1.0, b: 1.0, a: 0.1 },
            tip_text: Rgba { r: 0.9255, g: 0.9333, b: 0.9569, a: 1.0 },
            tip_dim: Rgba { r: 0.5647, g: 0.5843, b: 0.6588, a: 1.0 },
            tip_bars: false,
            fill: true,
            digit: None,
        },
    },
    Theme {
        id: 'b',
        name: "B · Lime + Violet",
        hint: "Chanh + tím, ô đang chọn tô đặc, thanh gạch chéo",
        sw: [Rgba { r: 0.1176, g: 0.1176, b: 0.1294, a: 1.0 }, Rgba { r: 0.8431, g: 0.9529, b: 0.4196, a: 1.0 }, Rgba { r: 0.6078, g: 0.4824, b: 1.0, a: 1.0 }, Rgba { r: 0.498, g: 0.8196, b: 0.7804, a: 1.0 }],
        css: Palette {
            bg: Rgba { r: 0.051, g: 0.051, b: 0.0588, a: 1.0 },
            s1: Rgba { r: 0.0824, g: 0.0824, b: 0.0902, a: 1.0 },
            s2: Rgba { r: 0.1176, g: 0.1176, b: 0.1294, a: 1.0 },
            s3: Rgba { r: 0.1608, g: 0.1608, b: 0.1765, a: 1.0 },
            line: Rgba { r: 0.149, g: 0.149, b: 0.1647, a: 1.0 },
            line2: Rgba { r: 0.2039, g: 0.2039, b: 0.2275, a: 1.0 },
            t1: Rgba { r: 0.9529, g: 0.9529, b: 0.9647, a: 1.0 },
            t2: Rgba { r: 0.6392, g: 0.6392, b: 0.6784, a: 1.0 },
            t3: Rgba { r: 0.4157, g: 0.4157, b: 0.4549, a: 1.0 },
            ok: Rgba { r: 0.8431, g: 0.9529, b: 0.4196, a: 1.0 },
            warn: Rgba { r: 0.9608, g: 0.7098, b: 0.2667, a: 1.0 },
            bad: Rgba { r: 1.0, g: 0.4196, b: 0.4196, a: 1.0 },
            acc: Rgba { r: 0.6078, g: 0.4824, b: 1.0, a: 1.0 },
            temp: Rgba { r: 1.0, g: 0.6157, b: 0.3608, a: 1.0 },
            dot_off: Rgba { r: 0.1333, g: 0.1333, b: 0.149, a: 1.0 },
            lcd_bg: Rgba { r: 0.0667, g: 0.0667, b: 0.0745, a: 1.0 },
            card_l: None,
            card_l2: None,
            ink: None,
            ink2: None,
            ink3: None,
        },
        c: LcdC { ok: Rgba { r: 0.8431, g: 0.9529, b: 0.4196, a: 1.0 }, warn: Rgba { r: 0.9608, g: 0.7098, b: 0.2667, a: 1.0 }, bad: Rgba { r: 1.0, g: 0.4196, b: 0.4196, a: 1.0 }, off: Rgba { r: 0.1216, g: 0.1216, b: 0.1373, a: 1.0 }, dim: Rgba { r: 0.0784, g: 0.0863, b: 0.1137, a: 1.0 }, temp: Rgba { r: 1.0, g: 0.6157, b: 0.3608, a: 1.0 }, acc: Rgba { r: 0.6078, g: 0.4824, b: 1.0, a: 1.0 }, e: Rgba { r: 0.3922, g: 0.8353, b: 0.9412, a: 1.0 } },
        cat: Cat { cpu: Rgba { r: 0.8431, g: 0.9529, b: 0.4196, a: 1.0 }, gpu: Rgba { r: 0.9412, g: 0.6392, b: 1.0, a: 1.0 }, ram: Rgba { r: 0.498, g: 0.8196, b: 0.7804, a: 1.0 }, ssd: Rgba { r: 0.6078, g: 0.4824, b: 1.0, a: 1.0 }, net: Rgba { r: 0.5412, g: 0.7059, b: 1.0, a: 1.0 } },
        cat2: Cat { cpu: Rgba { r: 0.9333, g: 0.9765, b: 0.7843, a: 1.0 }, gpu: Rgba { r: 0.9725, g: 0.8314, b: 1.0, a: 1.0 }, ram: Rgba { r: 0.7647, g: 0.9255, b: 0.902, a: 1.0 }, ssd: Rgba { r: 0.8118, g: 0.7529, b: 1.0, a: 1.0 }, net: Rgba { r: 0.7961, g: 0.8627, b: 1.0, a: 1.0 } },
        t: LcdT {
            lcd_bg: Rgba { r: 0.0667, g: 0.0667, b: 0.0745, a: 1.0 },
            small_bg: Rgba { r: 0.0824, g: 0.0824, b: 0.0902, a: 1.0 },
            sep: Rgba { r: 0.1529, g: 0.1529, b: 0.1725, a: 1.0 },
            idle: Rgba { r: 0.2314, g: 0.2314, b: 0.2588, a: 1.0 },
            axis: Rgba { r: 0.4157, g: 0.4157, b: 0.4549, a: 1.0 },
            grid: Rgba { r: 1.0, g: 1.0, b: 1.0, a: 0.07 },
            cursor: Rgba { r: 1.0, g: 1.0, b: 1.0, a: 0.22 },
            tip_bg: Rgba { r: 0.1255, g: 0.1255, b: 0.1412, a: 0.97 },
            tip_line: Rgba { r: 1.0, g: 1.0, b: 1.0, a: 0.1 },
            tip_text: Rgba { r: 0.9255, g: 0.9333, b: 0.9569, a: 1.0 },
            tip_dim: Rgba { r: 0.5647, g: 0.5843, b: 0.6588, a: 1.0 },
            tip_bars: false,
            fill: true,
            digit: None,
        },
    },
    Theme {
        id: 'c',
        name: "C · Prism Mono",
        hint: "Đen tuyền, màu chỉ nằm trên đường đồ thị",
        sw: [Rgba { r: 0.0471, g: 0.0471, b: 0.0471, a: 1.0 }, Rgba { r: 0.949, g: 0.949, b: 0.949, a: 1.0 }, Rgba { r: 0.0549, g: 0.6471, b: 0.9137, a: 1.0 }, Rgba { r: 0.9176, g: 0.702, b: 0.0314, a: 1.0 }],
        css: Palette {
            bg: Rgba { r: 0.0, g: 0.0, b: 0.0, a: 1.0 },
            s1: Rgba { r: 0.0196, g: 0.0196, b: 0.0196, a: 1.0 },
            s2: Rgba { r: 0.0471, g: 0.0471, b: 0.0471, a: 1.0 },
            s3: Rgba { r: 0.0941, g: 0.0941, b: 0.0941, a: 1.0 },
            line: Rgba { r: 0.102, g: 0.102, b: 0.102, a: 1.0 },
            line2: Rgba { r: 0.1647, g: 0.1647, b: 0.1647, a: 1.0 },
            t1: Rgba { r: 0.949, g: 0.949, b: 0.949, a: 1.0 },
            t2: Rgba { r: 0.6039, g: 0.6039, b: 0.6039, a: 1.0 },
            t3: Rgba { r: 0.3608, g: 0.3608, b: 0.3608, a: 1.0 },
            ok: Rgba { r: 0.1333, g: 0.7725, b: 0.3686, a: 1.0 },
            warn: Rgba { r: 0.9608, g: 0.7098, b: 0.2667, a: 1.0 },
            bad: Rgba { r: 1.0, g: 0.4196, b: 0.4196, a: 1.0 },
            acc: Rgba { r: 0.5451, g: 0.3608, b: 0.9647, a: 1.0 },
            temp: Rgba { r: 1.0, g: 0.6157, b: 0.3608, a: 1.0 },
            dot_off: Rgba { r: 0.0824, g: 0.0824, b: 0.0824, a: 1.0 },
            lcd_bg: Rgba { r: 0.0, g: 0.0, b: 0.0, a: 1.0 },
            card_l: None,
            card_l2: None,
            ink: None,
            ink2: None,
            ink3: None,
        },
        c: LcdC { ok: Rgba { r: 0.1333, g: 0.7725, b: 0.3686, a: 1.0 }, warn: Rgba { r: 0.9608, g: 0.7098, b: 0.2667, a: 1.0 }, bad: Rgba { r: 1.0, g: 0.4196, b: 0.4196, a: 1.0 }, off: Rgba { r: 0.0784, g: 0.0784, b: 0.0784, a: 1.0 }, dim: Rgba { r: 0.0784, g: 0.0863, b: 0.1137, a: 1.0 }, temp: Rgba { r: 1.0, g: 0.6157, b: 0.3608, a: 1.0 }, acc: Rgba { r: 0.5451, g: 0.3608, b: 0.9647, a: 1.0 }, e: Rgba { r: 0.3922, g: 0.8353, b: 0.9412, a: 1.0 } },
        cat: Cat { cpu: Rgba { r: 0.1333, g: 0.7725, b: 0.3686, a: 1.0 }, gpu: Rgba { r: 0.5451, g: 0.3608, b: 0.9647, a: 1.0 }, ram: Rgba { r: 0.9176, g: 0.702, b: 0.0314, a: 1.0 }, ssd: Rgba { r: 0.0549, g: 0.6471, b: 0.9137, a: 1.0 }, net: Rgba { r: 0.9255, g: 0.2824, b: 0.6, a: 1.0 } },
        cat2: Cat { cpu: Rgba { r: 0.5255, g: 0.9373, b: 0.6745, a: 1.0 }, gpu: Rgba { r: 0.7686, g: 0.7098, b: 0.9922, a: 1.0 }, ram: Rgba { r: 0.9922, g: 0.902, b: 0.5412, a: 1.0 }, ssd: Rgba { r: 0.4902, g: 0.8275, b: 0.9882, a: 1.0 }, net: Rgba { r: 0.9765, g: 0.6588, b: 0.8314, a: 1.0 } },
        t: LcdT {
            lcd_bg: Rgba { r: 0.0, g: 0.0, b: 0.0, a: 1.0 },
            small_bg: Rgba { r: 0.0196, g: 0.0196, b: 0.0196, a: 1.0 },
            sep: Rgba { r: 0.1098, g: 0.1098, b: 0.1098, a: 1.0 },
            idle: Rgba { r: 0.2, g: 0.2, b: 0.2, a: 1.0 },
            axis: Rgba { r: 0.3608, g: 0.3608, b: 0.3608, a: 1.0 },
            grid: Rgba { r: 1.0, g: 1.0, b: 1.0, a: 0.08 },
            cursor: Rgba { r: 1.0, g: 1.0, b: 1.0, a: 0.35 },
            tip_bg: Rgba { r: 0.149, g: 0.149, b: 0.149, a: 0.98 },
            tip_line: Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 },
            tip_text: Rgba { r: 0.949, g: 0.949, b: 0.949, a: 1.0 },
            tip_dim: Rgba { r: 0.6039, g: 0.6039, b: 0.6039, a: 1.0 },
            tip_bars: true,
            fill: false,
            digit: Some(Rgba { r: 0.9294, g: 0.9294, b: 0.9294, a: 1.0 }),
        },
    },
    Theme {
        id: 'd',
        name: "D · Sáng – tối",
        hint: "Nền than, ô chỉ số thẻ kem chữ đen",
        sw: [Rgba { r: 0.1098, g: 0.1098, b: 0.1098, a: 1.0 }, Rgba { r: 0.949, g: 0.949, b: 0.9255, a: 1.0 }, Rgba { r: 0.7882, g: 0.949, b: 0.4196, a: 1.0 }, Rgba { r: 0.6549, g: 0.3961, b: 0.9412, a: 1.0 }],
        css: Palette {
            bg: Rgba { r: 0.0549, g: 0.0549, b: 0.0549, a: 1.0 },
            s1: Rgba { r: 0.0824, g: 0.0824, b: 0.0824, a: 1.0 },
            s2: Rgba { r: 0.1098, g: 0.1098, b: 0.1098, a: 1.0 },
            s3: Rgba { r: 0.149, g: 0.149, b: 0.149, a: 1.0 },
            line: Rgba { r: 0.1412, g: 0.1412, b: 0.1412, a: 1.0 },
            line2: Rgba { r: 0.2, g: 0.2, b: 0.2, a: 1.0 },
            t1: Rgba { r: 0.9569, g: 0.9569, b: 0.9373, a: 1.0 },
            t2: Rgba { r: 0.651, g: 0.651, b: 0.6275, a: 1.0 },
            t3: Rgba { r: 0.4235, g: 0.4235, b: 0.4039, a: 1.0 },
            ok: Rgba { r: 0.7882, g: 0.949, b: 0.4196, a: 1.0 },
            warn: Rgba { r: 0.9608, g: 0.7098, b: 0.2667, a: 1.0 },
            bad: Rgba { r: 1.0, g: 0.4196, b: 0.4196, a: 1.0 },
            acc: Rgba { r: 0.6549, g: 0.3961, b: 0.9412, a: 1.0 },
            temp: Rgba { r: 1.0, g: 0.6157, b: 0.3608, a: 1.0 },
            dot_off: Rgba { r: 0.1333, g: 0.1333, b: 0.1333, a: 1.0 },
            lcd_bg: Rgba { r: 0.0627, g: 0.0627, b: 0.0627, a: 1.0 },
            card_l: Some(Rgba { r: 0.949, g: 0.949, b: 0.9255, a: 1.0 }),
            card_l2: Some(Rgba { r: 0.8941, g: 0.8941, b: 0.8627, a: 1.0 }),
            ink: Some(Rgba { r: 0.0784, g: 0.0784, b: 0.0784, a: 1.0 }),
            ink2: Some(Rgba { r: 0.3333, g: 0.3333, b: 0.3098, a: 1.0 }),
            ink3: Some(Rgba { r: 0.5412, g: 0.5412, b: 0.5137, a: 1.0 }),
        },
        c: LcdC { ok: Rgba { r: 0.7882, g: 0.949, b: 0.4196, a: 1.0 }, warn: Rgba { r: 0.9608, g: 0.7098, b: 0.2667, a: 1.0 }, bad: Rgba { r: 1.0, g: 0.4196, b: 0.4196, a: 1.0 }, off: Rgba { r: 0.1216, g: 0.1216, b: 0.1216, a: 1.0 }, dim: Rgba { r: 0.0784, g: 0.0863, b: 0.1137, a: 1.0 }, temp: Rgba { r: 1.0, g: 0.6157, b: 0.3608, a: 1.0 }, acc: Rgba { r: 0.6549, g: 0.3961, b: 0.9412, a: 1.0 }, e: Rgba { r: 0.3922, g: 0.8353, b: 0.9412, a: 1.0 } },
        cat: Cat { cpu: Rgba { r: 0.2039, g: 0.7216, b: 0.3529, a: 1.0 }, gpu: Rgba { r: 0.6549, g: 0.3961, b: 0.9412, a: 1.0 }, ram: Rgba { r: 0.3569, g: 0.4235, b: 1.0, a: 1.0 }, ssd: Rgba { r: 0.102, g: 0.6549, b: 0.8784, a: 1.0 }, net: Rgba { r: 0.9412, g: 0.3451, b: 0.5569, a: 1.0 } },
        cat2: Cat { cpu: Rgba { r: 0.6471, g: 0.8902, b: 0.7137, a: 1.0 }, gpu: Rgba { r: 0.8392, g: 0.7098, b: 0.9804, a: 1.0 }, ram: Rgba { r: 0.702, g: 0.7333, b: 1.0, a: 1.0 }, ssd: Rgba { r: 0.5608, g: 0.8471, b: 0.9608, a: 1.0 }, net: Rgba { r: 0.9725, g: 0.6902, b: 0.7882, a: 1.0 } },
        t: LcdT {
            lcd_bg: Rgba { r: 0.0627, g: 0.0627, b: 0.0627, a: 1.0 },
            small_bg: Rgba { r: 0.0824, g: 0.0824, b: 0.0824, a: 1.0 },
            sep: Rgba { r: 0.149, g: 0.149, b: 0.149, a: 1.0 },
            idle: Rgba { r: 0.2275, g: 0.2275, b: 0.2275, a: 1.0 },
            axis: Rgba { r: 0.4235, g: 0.4235, b: 0.4039, a: 1.0 },
            grid: Rgba { r: 1.0, g: 1.0, b: 1.0, a: 0.07 },
            cursor: Rgba { r: 1.0, g: 1.0, b: 1.0, a: 0.22 },
            tip_bg: Rgba { r: 0.1176, g: 0.1176, b: 0.1176, a: 0.97 },
            tip_line: Rgba { r: 1.0, g: 1.0, b: 1.0, a: 0.1 },
            tip_text: Rgba { r: 0.9255, g: 0.9333, b: 0.9569, a: 1.0 },
            tip_dim: Rgba { r: 0.5647, g: 0.5843, b: 0.6588, a: 1.0 },
            tip_bars: false,
            fill: true,
            digit: None,
        },
    },
];
