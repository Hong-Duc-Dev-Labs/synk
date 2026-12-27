<div align="center">

<a href="https://github.com/Hong-Duc-Dev-Labs/synk/releases/latest"><img src="docs/anh/bia.png" width="100%" alt="S.ynk 1.3: Trang chủ và cửa sổ khay trên Windows 11"></a>

<br><br>

[![Bản mới nhất](https://img.shields.io/github/v/release/Hong-Duc-Dev-Labs/synk?style=for-the-badge&label=b%E1%BA%A3n%20m%E1%BB%9Bi&color=d7f36b&labelColor=17171a)](https://github.com/Hong-Duc-Dev-Labs/synk/releases/latest)
[![Lượt tải](https://img.shields.io/github/downloads/Hong-Duc-Dev-Labs/synk/total?style=for-the-badge&label=l%C6%B0%E1%BB%A3t%20t%E1%BA%A3i&color=d984f7&labelColor=17171a)](https://github.com/Hong-Duc-Dev-Labs/synk/releases)
![Windows 11](https://img.shields.io/badge/Windows%2011-x64-64d5f0?style=for-the-badge&labelColor=17171a)
![Rust](https://img.shields.io/badge/Rust-GPUI-eb947f?style=for-the-badge&logo=rust&logoColor=white&labelColor=17171a)

### [⬇&nbsp; Tải S.ynk cho Windows 11](https://github.com/Hong-Duc-Dev-Labs/synk/releases/latest)

[Có gì mới](CHANGELOG.md) &nbsp;·&nbsp; [Cài đặt](#cài-đặt) &nbsp;·&nbsp; [Phím tắt](#phím-tắt) &nbsp;·&nbsp; [Báo lỗi](https://github.com/Hong-Duc-Dev-Labs/synk/issues)

</div>

<br>

> **“Thiết bị đang được sử dụng.”**
>
> Windows không nói **app nào** đang giữ ổ. S.ynk thì có: chỉ ra app và file, đóng đúng chỗ, đẩy hết dữ liệu xuống ổ rồi mới ngắt.
> App còn đang ghi thì S.ynk không tháo cưỡng bức.

<br>

## Mới trong 1.4

**Dọn ổ ngay trong tab Dung lượng.** Chuột phải vào file hoặc thư mục để chuyển vào Thùng rác. S.ynk hỏi trước, không bao giờ xoá hẳn, và từ chối thư mục hệ thống. Lỡ tay thì mở Thùng rác lấy lại.

### Từ bản 1.3

| | |
|---|---|
| **Trang chủ** | Dựng lại thành các ô: màn chấm lớn, thiết bị có ảnh thật, thanh ổ đĩa, chỉnh âm lượng từng app |
| **Dung lượng** | Tab mới: xem ổ và thư mục nào đang chiếm chỗ |
| **Cài đặt** | Mở thành hộp nổi ngay trên tab đang xem |
| **Khay** | Thiết bị xếp thành thẻ có ảnh, pin và nút nhanh |
| **Thanh tab** | Mỗi tab một màu, gọn lại khi cửa sổ hẹp |

<br>

## Tháo ổ bằng một cú trượt

<table>
<tr>
<td width="34%" valign="top"><img src="docs/anh/khay.png" alt="Cửa sổ khay: thông số máy, thẻ thiết bị và nút trượt tháo ổ"></td>
<td width="66%" valign="top">

**Nằm gọn dưới khay, bấm là hiện.**

Trượt một lần, S.ynk làm lần lượt:

1. Đóng tiến trình nền đang giữ ổ
2. Ghi nốt bộ nhớ đệm xuống ổ
3. Khoá và gỡ volume
4. Ngắt USB, rồi báo rút cáp

Có app còn mở file thì S.ynk hỏi trước. Tháo không được thì nói rõ lý do.

- Nhiệt độ, tuổi thọ, giờ chạy, lượng ghi và đọc của SSD
- Trang riêng cho Samsung T7 và T7 Shield
- Sao lưu nhanh các thư mục đã chọn trước khi rút
- Nhiều kiểu nút trượt: khoá kéo, lăn xu, ăn chấm, rắn săn mồi, chạy tới cờ…

</td>
</tr>
</table>

<br>

## Thấy ngay cái gì đang ăn hết ổ

<img src="docs/anh/dung-luong.png" width="100%" alt="Bản đồ dung lượng: mỗi ô là một thư mục, ô càng to càng chiếm nhiều chỗ">

Mỗi ô là một thư mục, càng to càng chiếm nhiều chỗ. Bấm đúp để đi vào, `Ctrl` + lăn chuột để xem sâu hơn.

<table>
<tr>
<td width="42%" valign="top">

- **Bản đồ, Danh sách, File lớn, Báo cáo** của cùng một lượt quét
- Tìm theo tên, dùng được `*.mp4`
- Lọc theo loại, cỡ và ngày sửa
- Mở vị trí, chép đường dẫn hoặc chuyển vào Thùng rác bằng chuột phải
- **Không bao giờ xoá hẳn.** Luôn hỏi trước, chỉ đưa vào Thùng rác, từ chối thư mục hệ thống

</td>
<td width="58%" valign="top"><img src="docs/anh/bao-cao.png" alt="Báo cáo dung lượng chia theo thư mục, đuôi file, loại hoặc thời gian"></td>
</tr>
</table>

<sub>Ảnh chụp app thật với một ổ dữ liệu mẫu.</sub>

<br>

## Chuột, mic, DAC ở cùng một chỗ

<img src="docs/anh/thiet-bi.png" width="100%" alt="Tab Thiết bị: mức DPI, pin, tần số gửi của Razer Viper V3 Pro">

| Thiết bị | Làm được |
|---|---|
| **Razer Viper V3 Pro** | Pin, 5 mức DPI, tần số gửi |
| **Razer Seiren V3 Chroma** | Bật tắt mic, gain, đèn |
| **TP35 Pro** | EQ 10 băng, bộ lọc DAC, cắm vào là tự nhận âm thanh |
| **Logitech MX Master 3** | Pin, Easy-Switch |
| **Bluetooth** | Pin của thiết bị có Battery Service |

<br>

## Và cả bộ đồ nghề

<table>
<tr>
<td width="50%" valign="top">

### 📸 Chụp và quay
Chụp vùng hoặc toàn màn, quay video có tiếng máy và micro. Mũi tên, đánh số, làm mờ, chữ. Bôi đen chữ ngay trên ảnh, dịch bằng Google Lens, hút màu.

</td>
<td width="50%" valign="top">

### 🔍 Spotlight &nbsp;`Alt` `Space`
Mở app, tìm file, tính toán, đổi đơn vị và múi giờ trong một ô. Có lịch sử clipboard, snippet và lệnh tự viết.

</td>
</tr>
<tr>
<td width="50%" valign="top">

### 🧹 Dọn dẹp
Quét rác theo loại, bạn chọn rồi mới xoá. Bật tắt app khởi động cùng máy.

</td>
<td width="50%" valign="top">

### 📈 Hệ thống
CPU, GPU, RAM, mạng. Lịch sử tài nguyên, kết nối, tiến trình, driver và dịch vụ.

</td>
</tr>
<tr>
<td width="50%" valign="top">

### 🎬 Premiere
Chuyển project qua lại giữa Premiere 2022 và 2026. Kiểm tra media nằm ngoài ổ.

</td>
<td width="50%" valign="top">

### 🔤 Font
Xem, cài, gỡ font (gỡ thì vào Thùng rác). Nạp font tạm theo ổ, rút ổ là gỡ.

</td>
</tr>
</table>

<details>
<summary><b>Hiện phím và chuột khi quay hướng dẫn</b></summary>
<br>
<img src="docs/anh/hien-phim.png" width="100%" alt="Tab Hiện phím: xem trước, vị trí, thời gian hiện và hiệu ứng">
</details>

<br>

## Tối, sáng, hay màu của bạn

<img src="docs/anh/mau.png" width="100%" alt="Trang chủ ở bộ màu Mạc Họa Kỳ và bộ màu Sáng">

Chọn chế độ màu, màu nhấn, kiểu nút trượt và cách xếp các ô ở Trang chủ.

<details>
<summary><b>Xem hộp Cài đặt</b></summary>
<br>
<img src="docs/anh/cai-dat.png" width="100%" alt="Hộp Cài đặt: chế độ màu, màu nhấn và các kiểu nút trượt">
</details>

<br>

## Cài đặt

1. Tải **`S.ynk-Setup-v<phiên bản>.exe`** ở [trang Releases](https://github.com/Hong-Duc-Dev-Labs/synk/releases/latest).
2. Chạy bộ cài. Đang dùng bản cũ thì cài đè, thiết lập được giữ lại.
3. Tìm S.ynk ở khay hệ thống.

Không muốn cài thì tải `S.ynk-windows-amd64.zip`, giải nén rồi mở `S.ynk.exe`.

> [!NOTE]
> Bộ cài chưa có chữ ký số nên SmartScreen có thể cảnh báo. Hãy đối chiếu mã SHA-256 với `checksums.txt` trong cùng bản phát hành.

## Phím tắt

| Phím | Việc |
|---|---|
| `Win` `Shift` `E` | Mở màn tháo ổ |
| `PrtSc` hoặc `Win` `Shift` `S` | Chụp màn hình |
| `Win` `Shift` `R` | Quay màn hình |
| `Win` `Shift` `C` | Hút màu |
| `Alt` `Space` | Spotlight |

Đổi được trong tab **Chụp**. `PrtSc` luôn là phím chụp nhanh.

## Quyền riêng tư

- Dữ liệu nằm trên máy bạn, ở `%LOCALAPPDATA%\S.ynk\`.
- **Dịch, chép chữ và tìm bằng ảnh sẽ gửi vùng ảnh đã chọn lên Google Lens.** Không muốn thì đừng dùng ba nút đó.
- Hiện phím không lưu lại phím bạn gõ. Lịch sử clipboard mặc định tắt.
- Tab Dung lượng chỉ đọc tên, cỡ và ngày của file, không mở file. Xoá là đưa vào Thùng rác, luôn hỏi trước, không bao giờ xoá hẳn.

<details>
<summary><b>Giới hạn hiện tại</b></summary>

- Một số mục trong tab Thiết bị là **bản mẫu**, chưa ghi vào phần cứng, và có ghi rõ trên trang.
- Logitech MX Master 3 chỉ đọc, trừ Easy-Switch.
- Các lệnh lọc, mic và cân bằng của TP35 Pro làm theo tài liệu giao thức, cần xác nhận thêm trên phần cứng.
- Nhiệt độ GPU chỉ đọc được trên card NVIDIA. RAM và chipset hiện “—” vì Windows không có API chuẩn.
- Dung lượng tính theo kích thước logic. File thưa và liên kết cứng được tính đủ ở mỗi nơi, nên tổng có thể khác số của Windows.
- Chính sách tháo của Windows chỉ hiển thị, chưa đổi được từ app.

</details>

<br>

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

Phát hành: `scripts/release/phat-hanh.ps1` (cần Inno Setup và Python). Thiết kế: [docs/DESIGN.md](docs/DESIGN.md). Phần dùng của bên thứ ba: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

---

<div align="center">

Làm bởi **[Đức](https://github.com/hongducdev)** và **[Mạc Họa Kỳ](https://github.com/mhk-type)**

Thấy có ích thì cho kho một ⭐ nhé.

</div>
