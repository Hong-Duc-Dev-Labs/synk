//! S.ynk lõi — mọi thứ không phải giao diện (docs\ke-hoach-rust-gpui.md, GĐ 1).
//! Dùng chung cho bản Tauri 0.9.x (vỏ mỏng trong `app\src-tauri`) và bản GPUI (`app-rs\crates\synk`).
//! Lõi gửi sự kiện qua [`sink`]; lệnh là hàm thường (đồng bộ) — vỏ giao diện tự đưa việc nặng ra luồng nền.

pub mod sink;
pub mod settings;
pub mod util;

pub mod blockers;
pub mod closeapp;
pub mod cpuinfo;
pub mod devices;
pub mod devwatch;
pub mod drive_stats;
pub mod drives;

pub mod backup;
pub mod bluetooth;
pub mod capture;
pub mod dich;
pub mod caidat;
pub mod cleanup;
pub mod dungluong;
pub mod thungrac;
pub mod eject;
pub mod fontmay;
pub mod fonts;
pub mod hardware;
pub mod history;
pub mod lens;
pub mod inputviz;
pub mod media;
pub mod metrics;
pub mod netconn;
pub mod periph;
pub mod procrules;
pub mod procs;
pub mod rec;
pub mod textsel;
pub mod startup;
pub mod spotlight;
pub mod telex;
