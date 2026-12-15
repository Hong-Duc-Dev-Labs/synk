//! synk-dev — thử phần thiết bị ngoại vi của synk-core trên máy thật (mặc định chỉ đọc; 3 lệnh razer-set-* ghi vào chuột Razer).
//!
//!   synk-dev list            thiết bị S.ynk nhận ra + giao diện HID + loa/mic Windows
//!   synk-dev hid [VID]       mọi giao diện HID (lọc theo hãng, vd 3302)
//!   synk-dev audio           mọi loa / mic Windows
//!   synk-dev razer [PID]     đọc firmware / pin / DPI / polling chuột Razer (mặc định Viper V3 Pro 00C1)
//!   synk-dev json            như list, xuất JSON
//!   synk-dev tp35            đọc firmware + bộ lọc + tiền khuếch đại của DAC TP35 Pro (chỉ lệnh đọc)
//!   synk-dev razer-set-dpi X [Y] [PID]        đặt DPI đang dùng (100–35000), đọc lại xác nhận
//!   synk-dev razer-set-polling HZ [PID]       đặt polling 125/500/1000/2000/4000/8000 Hz
//!   synk-dev razer-set-stages ACTIVE D1 [D2…]  ghi mức DPI (tối đa 5; Dn = X hoặc XxY), mức chọn đếm từ 1; PID 00C1

use synk_core::periph::{self, audio, hid, razer};

fn hex(s: &str) -> Option<u16> {
    u16::from_str_radix(s.trim_start_matches("0x"), 16).ok()
}

fn print_iface(i: &hid::HidIface) {
    println!(
        "    mi {:<3} col {:<3} {:<26} in {:>3}  out {:>3}  feat {:>3}  {}",
        i.mi.map(|v| v.to_string()).unwrap_or("-".into()),
        i.col.map(|v| v.to_string()).unwrap_or("-".into()),
        i.usage_text(),
        i.input_len,
        i.output_len,
        i.feature_len,
        i.product
    );
}

fn print_endpoint(e: &audio::Endpoint) {
    println!(
        "    {} {:<45} {:>3.0}%{}",
        if e.capture { "mic " } else { "loa " },
        e.name,
        e.volume * 100.0,
        if e.muted { "  (tắt tiếng)" } else { "" }
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str).unwrap_or("list") {
        "list" => {
            for d in periph::scan() {
                println!("{}  {}  [{:?}]  {}", d.id(), d.name, d.kind, d.manufacturer);
                for i in &d.ifaces {
                    print_iface(i);
                }
                for e in &d.audio {
                    print_endpoint(e);
                }
                println!();
            }
        }
        "json" => println!("{}", serde_json::to_string_pretty(&periph::scan()).unwrap_or_default()),
        "hid" => {
            let vid = args.get(1).and_then(|s| hex(s));
            for i in hid::list(vid) {
                println!("{:04X}:{:04X} rev {:04X}", i.vid, i.pid, i.rev);
                print_iface(&i);
            }
        }
        "audio" => {
            for e in audio::list() {
                print_endpoint(&e);
            }
        }
        "razer" => {
            let pid = args.get(1).and_then(|s| hex(s)).unwrap_or(0x00C1);
            match razer::read_info(pid) {
                Ok(info) => println!("{}", serde_json::to_string_pretty(&info).unwrap_or_default()),
                Err(e) => {
                    eprintln!("LỖI: {e}");
                    std::process::exit(1);
                }
            }
        }
        // Gói thô — CHỈ lệnh đọc: theo quy ước Razer, mã lệnh đọc = mã ghi | 0x80, nên từ chối mã < 0x80.
        "razer-raw" => {
            let n: Vec<u16> = args[1..].iter().filter_map(|s| hex(s)).collect();
            let [pid, class, id, size, rest @ ..] = n.as_slice() else {
                eprintln!("dùng: razer-raw PID CLASS ID SIZE [ARG…] (hex)");
                std::process::exit(2);
            };
            if *id < 0x80 {
                eprintln!("từ chối: mã {id:02X} < 0x80 là lệnh GHI");
                std::process::exit(2);
            }
            let m = razer::Mouse::open(*pid).unwrap_or_else(|e| {
                eprintln!("LỖI: {e}");
                std::process::exit(1)
            });
            let a: Vec<u8> = rest.iter().map(|&v| v as u8).collect();
            match m.query(*class as u8, *id as u8, *size as u8, &a) {
                Ok(r) => println!("{:?}  args {:02X?}", r.status, r.args),
                Err(e) => eprintln!("LỖI: {e}"),
            }
        }
        "tp35" => match synk_core::periph::tp35::read_info() {
            Ok(i) => println!("{}", serde_json::to_string_pretty(&i).unwrap_or_default()),
            Err(e) => {
                eprintln!("LỖI: {e}");
                std::process::exit(1);
            }
        },
        "razer-set-dpi" | "razer-set-polling" | "razer-set-stages" => set_razer(&args),
        other => {
            eprintln!("lệnh lạ: {other}. Dùng: list | hid [VID] | audio | razer [PID] | json | razer-set-dpi | razer-set-polling | razer-set-stages");
            std::process::exit(2);
        }
    }
}

fn num<T: std::str::FromStr>(s: Option<&String>, what: &str) -> T {
    s.and_then(|s| s.parse().ok()).unwrap_or_else(|| {
        eprintln!("thiếu / sai {what}");
        std::process::exit(2)
    })
}

/// Lệnh ghi chuột Razer: in giá trị trước → ghi → (lõi đã đọc lại xác nhận) → in giá trị sau.
fn set_razer(args: &[String]) {
    let cmd = args[0].as_str();
    let pid = match cmd {
        "razer-set-dpi" => args.get(3).and_then(|s| hex(s)),
        "razer-set-polling" => args.get(2).and_then(|s| hex(s)),
        _ => None,
    }
    .unwrap_or(0x00C1);
    let m = razer::Mouse::open(pid).unwrap_or_else(|e| {
        eprintln!("LỖI: {e}");
        std::process::exit(1)
    });
    let r = match cmd {
        "razer-set-dpi" => {
            let x: u16 = num(args.get(1), "DPI");
            let y: u16 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(x);
            println!("trước: DPI {:?}", m.dpi());
            m.set_dpi(x, y).map(|_| println!("sau:   DPI {:?}", m.dpi()))
        }
        "razer-set-polling" => {
            let hz: u32 = num(args.get(1), "Hz");
            println!("trước: {:?} Hz", m.polling_hz());
            m.set_polling_hz(hz).map(|_| println!("sau:   {:?} Hz", m.polling_hz()))
        }
        _ => {
            let active: u8 = num(args.get(1), "mức đang chọn");
            let before = m.dpi_stages_raw();
            println!("trước: {before:?}");
            let ids: Vec<u8> = before.as_ref().map(|b| b.1.iter().map(|s| s.0).collect()).unwrap_or_default();
            let stages: Vec<(u8, u16, u16)> = args[2..]
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let (x, y) = match s.split_once(['x', 'X']) {
                        Some((a, b)) => (num(Some(&a.to_string()), "DPI"), num(Some(&b.to_string()), "DPI")),
                        None => {
                            let v = num(Some(s), "DPI");
                            (v, v)
                        }
                    };
                    // giữ id chuột đã báo; mức thêm mới nối tiếp id cuối
                    let id = ids.get(i).copied().unwrap_or_else(|| ids.last().map_or(i as u8 + 1, |l| l + (i + 1 - ids.len()) as u8));
                    (id, x, y)
                })
                .collect();
            m.set_dpi_stages(active, &stages).map(|_| println!("sau:   {:?}", m.dpi_stages_raw()))
        }
    };
    if let Err(e) = r {
        eprintln!("LỖI: {e}");
        std::process::exit(1);
    }
}
