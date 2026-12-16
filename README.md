# S.ynk — tháo ổ SSD an toàn và bộ tiện ích cho Windows 11

S.ynk bắt đầu từ một việc: rút SSD Samsung T7 Shield mà Windows hay báo “thiết bị đang được sử dụng”.
Nó cho biết app nào đang giữ file nào trên ổ, đóng đúng chỗ, flush đệm ghi rồi tháo an toàn — không tháo
cưỡng bức khi app còn ghi.

Từ 1.0.x app đã mở rộng thành bộ tiện ích: chụp/quay màn hình, OCR + Google Lens, dọn dẹp, điều khiển
chuột/DAC/micro, hiện phím, chuyển project Premiere, quản lý font, sao lưu nhanh và âm thanh.

## Cấu trúc repo

- `crates/` — **app thật**, Rust + GPUI, workspace root (`Cargo.toml`), ra `S.ynk.exe` (Windows 11 x64).
  Đây là nguồn sự thật cho hành vi, giao diện và bản phát hành.
- `mock-ui/` — **bản mẫu giao diện Svelte**, chạy bằng trình duyệt để duyệt bố cục, dữ liệu giả lập.
  Không đóng gói. Đã trôi lệch so với `crates/`; chỉ dùng tham khảo, không phải bản cần ship.
- `assets/brand/` — logo, icon, wordmark.
- `docs/` — `DESIGN.md` và tài liệu thiết kế.
- `scripts/release/` — script đóng gói bộ cài (Inno Setup), zip mã nguồn.
- `tools/` — `synk-dev` CLI thử thiết bị, extension WebHID TP35.

## Cập nhật tự động
Bản cài lấy từ GitHub Releases của `Hong-Duc-Dev-Labs/synk` (có thể ghi đè `update_repo` trong `ui.json`). App kiểm tra khi mở và định kỳ 3 phút; bản mới tải asset `S.ynk-Setup-v<ver>.exe` + `checksums.txt`, xác thực SHA-256 rồi chạy bộ cài lặng lẽ. Bản cài cục bộ trong thư mục `update_dir` vẫn được ưu tiên nếu có.

## Đã chạy thật (1.0.29)

**Tháo ổ & Trang chủ**
- Thẻ ổ USB: tên, chữ cái, dung lượng, tốc độ đọc/ghi, đệm ghi chưa xuống ổ, màn chấm sáng.
- Nhiều ổ USB: theo dõi tốc độ/độ bận từng ổ, chọn ổ đích bằng cách bấm trong “Ổ & sức khoẻ”, nhớ theo **serial**.
- Mỗi ổ đặt được **tên và màu riêng theo serial** (`drives.json`): hiện ở thẻ trang chủ, danh sách ổ và thẻ “Ổ & sức khoẻ”.
- Sức khoẻ ổ: đọc **NVMe SMART** (nhiệt độ, % tuổi thọ, giờ chạy, tổng byte đã ghi/đọc), lịch sử ghi/đọc **theo ngày** (hôm nay · tổng · 180 ngày gần nhất), chính sách tháo Windows (Quick removal / Better performance).
- Danh sách app và tiến trình nền đang giữ ổ; đóng lịch sự (app tự hỏi lưu) hoặc đóng tất cả sau xác nhận.
- Trượt để tháo: flush → kiểm tra → khoá/gỡ volume → ngắt USB; bị chặn thì nêu app/lý do.
- App chạy từ ổ (Claude, VS Code, terminal…) → hỏi thoát hẳn trước khi tháo.
- Phím toàn máy mặc định: `Win+Shift+E` mở thẳng Trang chủ (màn tháo ổ); `PrtSc` / `Win+Shift+S` chụp,
  `Win+Shift+R` quay, `Win+Shift+C` hút màu. **Đổi được tổ hợp** trong tab Chụp (lưu `hk_*` trong `chup.txt`; PrtSc vẫn là phím chụp nhanh cố định).
- Nhắc về nhà **17:30** (bật trong Cài đặt): nếu đang cắm ổ USB thì mở Trang chủ và hỏi tháo an toàn trước khi về.
- Ô tiện ích: font theo ổ, kiểm tra media Premiere ngoài ổ, quản lý font đã cài, âm thanh, sao lưu nhanh
  trước khi rút, dọn dẹp.

**Chụp & quay**
- Chụp vùng/màn hình, vẽ chú thích, lịch sử ảnh/video, quay video có thanh điều khiển nổi.
- Copy chữ và Dịch trong lớp phủ bằng Google Lens (Windows OCR/Google Dịch dự phòng).
  **Ảnh vùng chọn được gửi lên Google Lens khi Dịch / Copy chữ / tìm ảnh** — menu và thông báo trong app nói rõ.
- Hút màu HEX, phím tắt toàn máy riêng.

**Dọn dẹp**
- Bản đồ ổ C, quét rác theo loại, xoá file tạm/cache, Boost (không ép RAM), app khởi động cùng máy
  (bật/tắt, tìm theo tên hoặc nhà phát hành).

**Thiết bị**
- TP35 Pro: đọc firmware/bộ lọc; ghi thật EQ 10 băng (96 kHz Q30), 15 mẫu, A/B, tiền khuếch đại,
  lưu flash; bộ lọc DAC (cmd 0x11), gain mic (0x02, ±15 dB), ENC (0x1B), cân bằng L/R (0x16); âm lượng Windows.
  Các lệnh lọc/mic/ENC/cân bằng theo tài liệu giao thức Walkplay — cần xác nhận thêm trên phần cứng TP35 Pro.
- TP35 bản thường (2FC6:F092): hiện trong tab Thiết bị + Trang chủ, điều khiển âm lượng Windows của loa TP35.
  Model không có kênh Walkplay HID nên không chỉnh EQ/bộ lọc/mic; trang có ghi rõ lý do và gợi ý dùng TP35 Pro.
- Razer Viper V3 Pro: đọc/ghi DPI, **sửa/thêm/bớt mức DPI và bật/tắt nhiều mức** (ghi thật bằng `set_dpi_stages`, đọc lại xác nhận), tần số gửi, pin, firmware.
- Logitech MX Master 3: chỉ đọc pin, firmware, Easy-Switch, SmartShift (không ghi vào chuột).
- Razer Seiren V3 Chroma: ghi thật gain mic, âm lượng tai nghe, tắt tiếng, **đèn Chroma** (hiệu ứng/màu/độ sáng).
- **Bluetooth**: tab Thiết bị liệt kê thiết bị Bluetooth đang kết nối kèm **% pin**, cảnh báo pin yếu (≤20 %), và **lịch sử pin 7 ngày** (cập nhật 20 s/lần, lưu `bt-battery.json`, mẫu mới mỗi 10 phút hoặc khi pin đổi). Thẻ thiết bị ở Trang chủ và khay cũng hiện pin. Đọc thẳng thuộc tính PnP của Windows (không cần admin/PowerShell); thiết bị Classic không gửi Battery Service 0x180F sẽ hiện “không rõ pin” thay vì số giả.
- Các mục còn lại trong tab Thiết bị là **bản mẫu** (chỉ đổi trong RAM) và được ghi rõ ngay đầu trang.

**Khác**
- Nhiệt CPU lấy từ cảm biến sysinfo khi máy có; nhiệt SSD lấy từ NVMe SMART. RAM/chipset không có API chuẩn Windows nên vẫn hiện “—”.
- Hiện phím/chuột khi quay hướng dẫn (không ghi log phím).
- Chuyển project Premiere Pr 2022 ⇄ Pr 2026 (`crates/prproj-core`).
- Quản lý font: xem font đã cài, **cài thêm font vào tài khoản** (chép `%LOCALAPPDATA%\Microsoft\Windows\Fonts` + HKCU Fonts + báo Windows), **gỡ font tài khoản**; ô tìm và đổi tên ổ có bộ gõ Telex tiếng Việt tối giản.
- Cài đặt: tự chạy cùng Windows, thư mục lưu, font theo ổ, nhắc về nhà 17:30, sao lưu, cập nhật, log.
- Cập nhật: bộ cài đặt trong thư mục `update_dir` (chup.txt) chỉ được chạy khi SHA256 khớp
  `checksums.txt`; GitHub Releases chỉ để mở trang tải.

## Chưa ship / còn thiếu

- **Bản mẫu trong tab Thiết bị** (chưa có giao thức firmware đã xác minh): TP35 đèn/gain thấp-cao/Class-H/AB/Loudness/nghe lại mic;
  MX gán nút, trỏ & cuộn, Flow, ghi SmartShift; Seiren báo đỉnh/lọc tần/gain nâng cao/núm & nút;
  Viper ngủ khi rảnh, tiết kiệm pin.
- Nhiệt RAM/chipset chưa đọc được (không có API chuẩn Windows); GPU chỉ đọc được trên card NVIDIA.
- Chính sách tháo chỉ **hiển thị** (Quick removal/Better performance), chưa đổi từ app (đổi cần quyền admin).
- Lịch sử ghi/đọc là **ước lượng** cộng dồn từ bộ đếm PDH 0,5 s/lần khi ổ đang cắm; lệch nhỏ khi ngủ máy/rút đột ngột.
- Dọn dẹp: thiếu sọc chéo đang chọn, số đếm lên mượt, cột ảnh hưởng khởi động (lõi chưa đọc).
- Bluetooth: chỉ thiết bị có Battery Service (BLE 0x180F) mới báo được % pin; nhiều tai nghe Classic (A2DP) không có số pin trong Windows.
- TP35: preamp và lưu flash chưa được xác nhận trên phần cứng thật (acceptance trong plan còn mở).
- Chưa có chữ ký số cho bộ cài.

## Build & kiểm tra

Yêu cầu: Windows 11 x64, Rust **nightly** (hiện `gpui-pre 0.3.16` dùng tính năng `drop_guard` chưa ổn định trên stable; `rust-toolchain.toml` tự chọn nightly), Node 22.6+ nếu chạy test web.

```powershell
cargo +nightly build --release -p synk
cargo +nightly test -p synk-core
cargo +nightly check --workspace
```

`Cargo.lock` cố định phiên bản; lần build đầu cần mạng hoặc cache cargo (không còn vendor riêng).
Chạy thử giao diện web (dữ liệu giả lập):

```powershell
cd mock-ui
npm install
npx vite --port 1024   # http://localhost:1024, thêm ?thietke=1 để kéo ô
node --test tests/bento.test.ts
```

Phát hành: `scripts/release/phat-hanh.ps1` (cần Inno Setup 6/7 và Python; tạo bộ cài, zip, checksums, mã nguồn trong `release/`).

## Kiến trúc

```
crates/
  synk-core/      lõi Windows: drives, drive_stats, blockers, eject, metrics, cleanup, startup, backup,
                  bluetooth, fonts, capture/rec, inputviz, lens, telex, periph (tp35, razer, logitech, audio)
  synk-ui/        token giao diện, widget GPUI, màn chấm sáng, home/tray
  synk/           app GPUI: cửa sổ chính, khay, các tab, cập nhật
  prproj-core/    đọc/ghi/chuyển project Premiere
  gd0/            công cụ đo UI cũ
tools/
  synk-dev/       CLI thử thiết bị
  tp35/           extension WebHID ghi EQ TP35
mock-ui/src/      bản mẫu giao diện Svelte (tham khảo)
assets/brand/     logo, wordmark, icon
scripts/release/  phát hành, Inno Setup, zip source
docs/             DESIGN.md
```

Dữ liệu người dùng: `%LOCALAPPDATA%\S.ynk\` (`chup.txt` khoá=giá trị, `ui.json`, log).
Không tháo cưỡng bức khi app còn ghi; mọi thao tác đóng app có dữ liệu chưa lưu đều phải xác nhận.
