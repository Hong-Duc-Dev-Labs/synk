//! Hai nền web có thêm (theme.ts g, h), dựng từ Studio · Tối; tokens.rs do máy sinh nên không sửa tay ở đó.

use super::{Cat, LcdC, LcdT, Palette, Theme};
use gpui_kit::{rgb, Rgba};

pub fn extra(base: &Theme) -> [Theme; 2] {
    [
        Theme {
            id: 'g',
            name: "Studio · Xám",
            hint: "Xám trung tính, giống Mạc Họa Kỳ Studio",
            sw: [rgb(0x3d3d3d), rgb(0x32c879), rgb(0xd984f7), rgb(0x64d5f0)],
            css: Palette { bg: rgb(0x2b2b2b), s1: rgb(0x333333), s2: rgb(0x3d3d3d), s3: rgb(0x4a4a4a), line: rgb(0x474747), line2: rgb(0x585858), t1: rgb(0xf5f5f5), t2: rgb(0xc7c7c7), t3: rgb(0xa9a9a9), ok: rgb(0x3fd68a), acc: rgb(0xe09af8), dot_off: rgb(0x474747), lcd_bg: rgb(0x313131), ..base.css },
            c: LcdC { ok: rgb(0x3fd68a), off: rgb(0x424242), acc: rgb(0xe09af8), ..base.c },
            cat: Cat { cpu: rgb(0x3fd68a), gpu: rgb(0xe09af8), ram: rgb(0x72dcf5), ssd: rgb(0xf29f8c), net: rgb(0xbff195) },
            cat2: Cat { cpu: rgb(0xb5efcd), gpu: rgb(0xf0ccfc), ram: rgb(0xc3eefa), ssd: rgb(0xf8d3ca), net: rgb(0xe2f9d0) },
            t: LcdT { lcd_bg: rgb(0x313131), small_bg: rgb(0x333333), sep: rgb(0x474747), idle: rgb(0x5c5c5c), axis: rgb(0x9a9a9a), grid: Rgba { a: 0.09, ..rgb(0xffffff) }, cursor: Rgba { a: 0.22, ..rgb(0xffffff) }, tip_bg: rgb(0x4a4a4a), tip_line: Rgba { a: 0.1, ..rgb(0xffffff) }, tip_text: rgb(0xeceef4), tip_dim: rgb(0x9095a8), digit: None, ..base.t },
        },
        Theme {
            id: 'h',
            name: "Studio · Sáng",
            hint: "Nền sáng, giống Mạc Họa Kỳ Studio",
            sw: [rgb(0xffffff), rgb(0x1f9d5f), rgb(0x9333ea), rgb(0x0e7fb8)],
            css: Palette { bg: rgb(0xe9e9ec), s1: rgb(0xf6f6f7), s2: rgb(0xffffff), s3: rgb(0xededf0), line: rgb(0xe1e1e5), line2: rgb(0xcfcfd6), t1: rgb(0x18181b), t2: rgb(0x4b4b53), t3: rgb(0x6b6b74), ok: rgb(0x178a52), acc: rgb(0x8b2fd6), dot_off: rgb(0xe6e6ea), lcd_bg: rgb(0xffffff), ..base.css },
            c: LcdC { ok: rgb(0x178a52), off: rgb(0xe6e6ea), acc: rgb(0x8b2fd6), ..base.c },
            cat: Cat { cpu: rgb(0x178a52), gpu: rgb(0x8b2fd6), ram: rgb(0x0b77ad), ssd: rgb(0xc4503a), net: rgb(0x4f8a16) },
            cat2: Cat { cpu: rgb(0x86d3ad), gpu: rgb(0xcfa4ee), ram: rgb(0x8ec9e4), ssd: rgb(0xecb0a5), net: rgb(0xb4d48f) },
            t: LcdT { lcd_bg: rgb(0xffffff), small_bg: rgb(0xf6f6f7), sep: rgb(0xe1e1e5), idle: rgb(0xc4c4cc), axis: rgb(0x7b7b84), grid: Rgba { a: 0.09, ..rgb(0x000000) }, cursor: Rgba { a: 0.22, ..rgb(0x000000) }, tip_bg: rgb(0xffffff), tip_line: Rgba { a: 0.1, ..rgb(0x000000) }, tip_text: rgb(0x18181b), tip_dim: rgb(0x6b6b74), digit: Some(rgb(0x18181b)), ..base.t },
        },
    ]
}
