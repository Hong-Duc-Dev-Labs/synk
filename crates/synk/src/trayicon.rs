//! Icon khay động: hiện % CPU hoặc RAM thời gian thực (tùy chọn trong Cài đặt) + tooltip CPU/RAM/mạng.
//! Vẽ icon 32×32 RGBA bằng font chữ số 3×5 (rõ khi Windows thu nhỏ 16 px). Cập nhật tối đa 1 lần/giây.

use std::time::{Duration, Instant};

use gpui_kit::{App, Global};
use tray_icon::Icon;

use crate::khay::CfgG;
use crate::model::model;

#[derive(Default)]
pub struct MonState {
    last: Option<Instant>,
    mode: String,
    val: i32,
    tip: String,
}
impl Global for MonState {}

const W: usize = 32;

/// Font chữ số 3×5 (mỗi hàng 3 bit).
const DIGITS: [[&str; 5]; 10] = [
    ["111", "101", "101", "101", "111"],
    ["010", "110", "010", "010", "111"],
    ["111", "001", "111", "100", "111"],
    ["111", "001", "111", "001", "111"],
    ["101", "101", "111", "001", "001"],
    ["111", "100", "111", "001", "111"],
    ["111", "100", "111", "101", "111"],
    ["111", "001", "010", "010", "010"],
    ["111", "101", "111", "101", "111"],
    ["111", "101", "111", "001", "111"],
];

fn put(px: &mut [u8], x: i32, y: i32, c: [u8; 4]) {
    if x < 0 || y < 0 || x >= W as i32 || y >= W as i32 {
        return;
    }
    let i = (y as usize * W + x as usize) * 4;
    px[i..i + 4].copy_from_slice(&c);
}

/// Vẽ icon 32×32 hiện số `val` (0…100): nền tối bo góc, số màu theo mức (xanh/vàng/đỏ).
pub fn render_icon(val: u8, _ram: bool) -> Vec<u8> {
    let val = val.min(100);
    let mut px = vec![0u8; W * W * 4];
    // nền bo góc bán kính 7
    let r = 7.0f32;
    for y in 0..W {
        for x in 0..W {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let dx = (r - fx).max(0.).max(fx - (W as f32 - r));
            let dy = (r - fy).max(0.).max(fy - (W as f32 - r));
            if dx * dx + dy * dy <= r * r {
                put(&mut px, x as i32, y as i32, [0x16, 0x19, 0x1f, 0xff]);
            }
        }
    }
    let fg = if val > 85 {
        [0xff, 0x5d, 0x73, 0xff]
    } else if val > 60 {
        [0xf5, 0xb5, 0x44, 0xff]
    } else {
        [0x5c, 0xfb, 0x78, 0xff]
    };
    let s = if val >= 100 { "100".to_string() } else { val.to_string() };
    let n = s.chars().count() as i32;
    let scale = if n >= 3 { 3 } else { 4 };
    let gap = if n >= 3 { 2 } else { 4 };
    let tw = n * 3 * scale + (n - 1) * gap;
    let th = 5 * scale;
    let x0 = (W as i32 - tw) / 2;
    let y0 = (W as i32 - th) / 2;
    for (ci, ch) in s.chars().enumerate() {
        let d = DIGITS[ch.to_digit(10).unwrap_or(0) as usize];
        let cx = x0 + ci as i32 * (3 * scale + gap);
        for (ry, row) in d.iter().enumerate() {
            for (rx, b) in row.bytes().enumerate() {
                if b == b'1' {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            put(&mut px, cx + rx as i32 * scale + sx, y0 + ry as i32 * scale + sy, fg);
                        }
                    }
                }
            }
        }
    }
    px
}

fn icon_for(val: i32, ram: bool) -> Option<Icon> {
    Icon::from_rgba(render_icon(val.clamp(0, 100) as u8, ram), W as u32, W as u32).ok()
}

fn tooltip_text(cpu: f32, ram: f32, down: f32, up: f32) -> String {
    format!("S.ynk · CPU {:.0}% · RAM {:.0}% · ↓ {:.1} Mb/s ↑ {:.1} Mb/s", cpu.max(0.), ram.max(0.), down.max(0.), up.max(0.))
}

/// Áp dụng cấu hình + số liệu hiện tại lên icon khay (gọi sau mỗi nhịp hoặc khi đổi Cài đặt).
pub fn apply(cx: &mut App) {
    let Some(cfg) = cx.try_global::<CfgG>().map(|g| &g.0) else { return };
    let (mode, tip) = (cfg.tray_monitor(), cfg.tray_tip());
    let (cpu, ram, down, up) = {
        let m = model(cx);
        (m.st.cpu, m.st.ram, m.st.net_d, m.net_u)
    };
    let val = if mode == "ram" { ram.round() as i32 } else { cpu.round() as i32 };
    let tip_s = if tip { tooltip_text(cpu, ram, down, up) } else { "S.ynk".to_string() };
    let (icon_changed, mode_changed, tip_changed, was_empty) = {
        let st = cx.default_global::<MonState>();
        (st.mode != mode || st.val != val, st.mode != mode, st.tip != tip_s, st.mode.is_empty())
    };
    if !icon_changed && !mode_changed && !tip_changed {
        return;
    }
    let Some(hold) = cx.try_global::<crate::TrayHold>() else { return };
    if mode == "off" {
        if mode_changed || was_empty {
            let _ = hold.0.set_icon(crate::sys::tray_icon());
        }
    } else if icon_changed || mode_changed {
        if let Some(ic) = icon_for(val, mode == "ram") {
            let _ = hold.0.set_icon(Some(ic));
        }
    }
    if tip_changed {
        let _ = hold.0.set_tooltip(Some(tip_s.clone()));
    }
    let st = cx.default_global::<MonState>();
    st.mode = mode;
    st.val = val;
    st.tip = tip_s;
}

/// Gọi sau mỗi nhịp metrics (đã throttle 1 s/lần).
pub fn on_metrics(cx: &mut App) {
    let st = cx.default_global::<MonState>();
    if st.last.is_some_and(|t| t.elapsed() < Duration::from_millis(950)) {
        return;
    }
    st.last = Some(Instant::now());
    apply(cx);
}

/// Cấu hình UI → lưu rồi áp dụng ngay.
pub fn set_mode(cx: &mut App, mode: &str) {
    cx.global_mut::<CfgG>().0.set_tray_monitor(mode);
    cx.default_global::<MonState>().last = None;
    apply(cx);
}

pub fn set_tip(cx: &mut App, on: bool) {
    cx.global_mut::<CfgG>().0.set_tray_tip(on);
    cx.default_global::<MonState>().last = None;
    apply(cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_32x32_co_so_mau() {
        let a = render_icon(42, false);
        assert_eq!(a.len(), W * W * 4);
        // có điểm nền đục và điểm số màu xanh
        assert!(a.chunks_exact(4).any(|p| p == [0x16, 0x19, 0x1f, 0xff]));
        assert!(a.chunks_exact(4).any(|p| p == [0x5c, 0xfb, 0x78, 0xff]));
        let b = render_icon(100, false);
        assert!(b.chunks_exact(4).any(|p| p == [0xff, 0x5d, 0x73, 0xff]));
        let c = render_icon(75, true);
        assert!(c.chunks_exact(4).any(|p| p == [0xf5, 0xb5, 0x44, 0xff]));
    }

    #[test]
    fn tooltip_du_thong_tin() {
        let t = tooltip_text(23.4, 61.2, 1.25, 0.3);
        assert!(t.contains("CPU 23%"));
        assert!(t.contains("RAM 61%"));
        assert!(t.contains("1.2 Mb/s"));
    }
}
