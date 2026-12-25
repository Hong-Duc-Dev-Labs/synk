<div align="center">

<img src="assets/brand/S.ynk-icon-512.png" width="112" alt="S.ynk">

# S.ynk

### Trượt một cái. Rút ổ. Không mất dữ liệu.

Tháo SSD an toàn và cả một bộ đồ nghề cho người làm sáng tạo trên Windows 11.<br>
Viết bằng Rust + GPUI · nhẹ, nhanh, nằm gọn dưới khay.

[![Bản mới nhất](https://img.shields.io/github/v/release/Hong-Duc-Dev-Labs/synk?style=for-the-badge&label=b%E1%BA%A3n%20m%E1%BB%9Bi&color=c9f26b&labelColor=17171a)](https://github.com/Hong-Duc-Dev-Labs/synk/releases/latest)
[![Lượt tải](https://img.shields.io/github/downloads/Hong-Duc-Dev-Labs/synk/total?style=for-the-badge&label=l%C6%B0%E1%BB%A3t%20t%E1%BA%A3i&color=b99bff&labelColor=17171a)](https://github.com/Hong-Duc-Dev-Labs/synk/releases)
![Windows 11](https://img.shields.io/badge/Windows%2011-x64-64d5f0?style=for-the-badge&logo=windows11&logoColor=white&labelColor=17171a)
![Rust](https://img.shields.io/badge/Rust-GPUI-ff9f43?style=for-the-badge&logo=rust&logoColor=white&labelColor=17171a)

**[⬇️ Tải bộ cài](https://github.com/Hong-Duc-Dev-Labs/synk/releases/latest)** &nbsp;·&nbsp;
[Có gì mới](CHANGELOG.md) &nbsp;·&nbsp;
[Báo lỗi](https://github.com/Hong-Duc-Dev-Labs/synk/issues)

</div>

<div align="center">

<img src="docs/anh/giao-dien.png" width="860" alt="Cài đặt giao diện: 6 bộ màu và các kiểu nút trượt tháo ổ">

</div>

---

## Vì sao có S.ynk

> *“Thiết bị đang được sử dụng.”*

Ai rút SSD ngoài cũng từng gặp câu này, và Windows không nói **app nào** đang giữ.
S.ynk bắt đầu từ đúng chuyện đó: chỉ ra app và file đang giữ ổ, đóng đúng chỗ, đẩy hết dữ liệu xuống ổ rồi mới ngắt.
**Không bao giờ tháo cưỡng bức khi app còn đang ghi.**

<table>
<tr>
<td width="40%" valign="top"><img src="docs/anh/thao-o.png" alt="Thẻ ổ T7 Shield với đồ thị và nút trượt tháo"></td>
<td width="60%" valign="top"><img src="docs/anh/hien-phim.png" alt="Tab Hiện phím với bản xem trước và tuỳ chọn vị trí"></td>
</tr>
<tr>
<td align="center"><sub>Trượt để dọn và tháo</sub></td>
<td align="center"><sub>Hiện phím khi quay hướng dẫn</sub></td>
</tr>
</table>

## Có gì bên trong

<table>
<tr>
<td width="50%" valign="top">

### 💾 Tháo ổ & sức khoẻ
- Trượt một lần: dọn tiến trình nền → flush → khoá ổ → ngắt USB
- Thấy rõ app nào giữ file nào, đóng ngay từ khay
- App còn mở file thì hỏi trước, tháo hỏng thì nói lý do
- Nhiệt độ, tuổi thọ, giờ chạy, lịch sử ghi / đọc (NVMe SMART)
- Đặt tên và màu riêng cho từng ổ
- Trang riêng cho T7 và T7 Shield, sao lưu nhanh trước khi rút

</td>
<td width="50%" valign="top">

### 📸 Chụp & quay
- Chụp vùng hoặc toàn màn, quay video
- Mũi tên thẳng / cong / gấp khúc, làm mờ, đánh số, chữ
- Bôi đen chữ ngay trên ảnh, dịch bằng Google Lens
- Hút màu HEX
- Lịch sử ảnh và video
- Hiện phím / chuột khi quay hướng dẫn

</td>
</tr>
<tr>
<td width="50%" valign="top">

### 🔍 Spotlight — `Alt` + `Space`
- Mở app, tìm file, gõ lệnh trong một ô
- Máy tính, đổi đơn vị, ngày giờ, múi giờ
- Lịch sử clipboard, snippet, lệnh tự viết
- Xếp cửa sổ, khoá / ngủ / tắt máy (hỏi lại)
- Widget CPU, RAM, ổ đĩa

</td>
<td width="50%" valign="top">

### 🧹 Dọn dẹp & hệ thống
- Bản đồ ổ C, quét rác theo loại
- Bật / tắt app khởi động cùng máy
- Theo dõi CPU, GPU, RAM, mạng
- Xem driver, dịch vụ, kết nối
- Quản lý font: xem, cài, gỡ (vào Thùng rác)

</td>
</tr>
<tr>
<td width="50%" valign="top">

### 🖱️ Thiết bị
- Pin chuột và tai nghe Bluetooth, lịch sử 7 ngày
- DPI, tần số gửi cho Razer Viper V3 Pro
- EQ 10 băng và bộ lọc DAC cho TP35 Pro
- Gain, đèn Chroma cho Seiren V3
- Đổi nhanh loa / micro mặc định

</td>
<td width="50%" valign="top">

### 🎨 Làm của riêng bạn
- 6 bộ màu giao diện
- Nút trượt tháo nhiều kiểu
- Bố cục Trang chủ tự chọn
- Phím tắt đổi được
- Chuyển project Premiere 2022 ⇄ 2026
- Tự cập nhật, có kiểm SHA-256

</td>
</tr>
</table>

## Cài đặt

1. Tải **`S.ynk-Setup-v<phiên bản>.exe`** ở [trang Releases](https://github.com/Hong-Duc-Dev-Labs/synk/releases/latest).
2. Chạy bộ cài. Cài đặt cũ được giữ nguyên.
3. S.ynk nằm dưới khay hệ thống.

Không muốn cài? Tải `S.ynk-windows-amd64.zip`, giải nén rồi mở `S.ynk.exe`.

> [!NOTE]
> Bộ cài chưa có chữ ký số nên Windows SmartScreen có thể cảnh báo. Đối chiếu mã SHA-256 với `checksums.txt` trong cùng bản phát hành trước khi chạy.

## Phím tắt

| Phím | Việc |
|---|---|
| `Win` + `Shift` + `E` | Mở màn tháo ổ |
| `PrtSc` hoặc `Win` + `Shift` + `S` | Chụp màn hình |
| `Win` + `Shift` + `R` | Quay màn hình |
| `Win` + `Shift` + `C` | Hút màu |
| `Alt` + `Space` | Spotlight |

Đổi được trong tab **Chụp**. `PrtSc` luôn là phím chụp nhanh.

## Quyền riêng tư & an toàn

- Dữ liệu nằm trên máy bạn, ở `%LOCALAPPDATA%\S.ynk\`.
- **Dịch, chép chữ và tìm bằng ảnh sẽ gửi ảnh vùng chọn lên Google Lens.** Không muốn thì đừng dùng ba nút đó.
- Hiện phím không ghi lại phím bạn gõ. Lịch sử clipboard mặc định tắt.
- Việc xoá hoặc đóng app còn dữ liệu chưa lưu đều phải xác nhận.

<details>
<summary><b>Giới hạn hiện tại</b></summary>

- Một số mục trong tab Thiết bị là **bản mẫu**, chưa ghi vào phần cứng, và có ghi rõ trên trang.
- Logitech MX Master 3 chỉ đọc, không ghi.
- Các lệnh lọc / mic / cân bằng của TP35 Pro làm theo tài liệu giao thức, cần xác nhận thêm trên phần cứng.
- Nhiệt độ GPU chỉ đọc được trên card NVIDIA. RAM và chipset hiện “—” vì Windows không có API chuẩn.
- Pin Bluetooth chỉ có ở thiết bị hỗ trợ Battery Service.
- Chính sách tháo của Windows chỉ hiển thị, chưa đổi được từ app.

</details>

## Dành cho người làm mã

Cần Windows 11 x64 và Rust **nightly** (`rust-toolchain.toml` tự chọn).

```powershell
cargo build --release -p synk
cargo test -p synk-core
```

Bản web mô phỏng giao diện, dùng dữ liệu giả (Node 22.6+):

```powershell
cd mock-ui
npm install
npx vite --port 1024
```

```
crates/
  synk-core/     lõi Windows: ổ, tháo, đo đạc, dọn dẹp, sao lưu, thiết bị
  synk-ui/       bộ màu, widget GPUI, Trang chủ, khay
  synk/          app: cửa sổ, các tab, cập nhật
  prproj-core/   đọc và chuyển project Premiere
mock-ui/         bản mẫu giao diện Svelte, để duyệt trước khi làm thật
tools/           công cụ thử thiết bị
scripts/release/ đóng gói bộ cài
```

`crates/` là nguồn sự thật. `mock-ui/` chỉ để thử giao diện và có thể lệch so với app.

Phát hành: `scripts/release/phat-hanh.ps1` (cần Inno Setup và Python). Thiết kế: [docs/DESIGN.md](docs/DESIGN.md).

---

<div align="center">

Làm bởi **[Đức](https://github.com/hongducdev)** và **[Mạc Họa Kỳ](https://github.com/mhk-type)**

Thấy có ích thì cho kho một ⭐ nhé.

</div>
