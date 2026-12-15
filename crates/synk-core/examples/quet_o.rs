//! Chẩn đoán: in danh sách app đang giữ ổ (giống màn Trang chủ). Chạy: cargo run -p synk-core --example quet_o -- E
fn main() {
    let l = std::env::args().nth(1).and_then(|s| s.chars().next()).unwrap_or('E');
    match synk_core::blockers::scan(l) {
        Ok(r) => {
            println!("ổ {l}: {} app giữ ổ, {} tiến trình không mở được (quyền), {} ms", r.holders.len(), r.denied, r.elapsed.as_millis());
            for h in r.holders {
                println!("- [{}] {} ({}) pid {} {:?}\n    {}\n    {}", h.kind, h.name, h.exe, h.pid, h.pids, h.why, h.paths.iter().take(3).cloned().collect::<Vec<_>>().join(" | "));
            }
        }
        Err(e) => println!("lỗi: {e}"),
    }
}
