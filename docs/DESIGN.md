# DESIGN.md — Hợp đồng thiết kế S.ynk

Tài liệu này ghi **WHY và WHERE** của giao diện: luật thiết kế, quyết định đã chốt, và nơi mã nguồn sở hữu từng luật. Không chép CSS, mã màu hay kích thước cụ thể — chúng nằm trong file nguồn được trỏ tới.

- `mock-ui/` (Svelte) là **mẫu giao diện tham khảo** cho bố cục và luật thiết kế.
- `crates/` (GPUI) là **nguồn sự thật** của app thật; sửa hành vi/giao diện tại đây trước.
- Ý định sản phẩm, kiến trúc, lộ trình: xem `README.md`. Script phát hành: `scripts/release/`.

## 1. Người dùng và nguyên tắc

Người dùng chính: designer mang SSD Samsung T7 Shield giữa công ty và nhà, đang mở Premiere/Photoshop/Illustrator, thường tháo ổ trong lúc vội. Giao diện phải trả lời được, trong vài giây: **ổ nào, app/file nào đang giữ, tháo được chưa, nếu chưa thì phải làm gì.**

Các nguyên tắc dưới đây là ràng buộc thiết kế, không phải sở thích:

1. **Nói đúng thứ Windows giấu.** Windows chỉ trả một lý do veto và tên thiết bị; S.ynk phải chỉ ra app + file/thư mục cụ thể. Danh sách app giữ ổ cập nhật liên tục, không đợi tới lúc bấm tháo.
2. **Không tháo cưỡng bức, không kill khi chưa được phép.** Khi còn app có cửa sổ giữ ổ: dừng, nêu tên, để người dùng lưu rồi trượt lại. "Buộc tắt" chỉ xuất hiện như lựa chọn có chủ đích, không phải mặc định.
3. **Trượt là hành động đồng ý.** Cử chỉ trượt thay cho nút bấm để tránh tháo nhầm. Trượt cũng là đồng ý cho S.ynk tự dọn: tiến trình nền dòng lệnh tự tắt, app có cửa sổ được đóng lịch sự, host (Claude/VS Code) phải hỏi "Thoát hẳn". Xem `mock-ui/src/lib/eject.svelte.ts`.
4. **Trạng thái đọc được bằng chữ, không chỉ bằng màu.** Mỗi pill trạng thái luôn có nhãn chữ; màu chỉ củng cố nghĩa. Luật ánh xạ trạng thái nằm ở `pillOf()` trong `eject.svelte.ts`.
5. **Dày thông tin nhưng có thứ bậc.** Số liệu đi qua mono và màn chấm; nhãn đi qua chữ thường, cỡ nhỏ. Không dùng chữ hoa toàn bộ làm trang trí.
6. **Tiếng Việt là ngôn ngữ giao diện.** Giữ nguyên thuật ngữ kỹ thuật khi dịch sẽ sai nghĩa (SMART, flush, file, app, USB, CPU/GPU/RAM/SSD).

Không làm: dashboard để ngắm, animation trang trí, accent màu ngoài hệ, thông báo chung chung kiểu "thiết bị đang được sử dụng".

## 2. Chủ đề và màu

Bốn chủ đề đã được người dùng chốt giữ lại (07/12), mặc định **B**:

| ID | Tên | Hướng |
|---|---|---|
| A | Lime Bento | Nền than, thẻ bo lớn, thẻ ổ tô nền chanh, chữ tối |
| B | Lime + Violet | Chanh + tím, ô đang chọn tô đặc, thanh chỉ số gạch chéo |
| C | Prism Mono | Đen tuyền, màu chỉ nằm trên đồ thị |
| D | Sáng – tối | Nền than, ô chỉ số là thẻ kem chữ đen |

- Cơ chế: `mock-ui/src/lib/theme.ts` (palette + màu canvas), `mock-ui/src/themes.css` (luật skin riêng từng chủ đề), nút chọn ở `mock-ui/src/lib/ThemeMenu.svelte`. Chủ đề lưu `localStorage` khoá `synk-theme`, có thể ép bằng `?theme=a|b|c|d`, và phát event để cửa sổ chính + khay đổi cùng lúc.
- **Bất biến:** cấu trúc, thang chữ, khoảng cách, bo góc, chiều cao control **không đổi theo chủ đề**. Chủ đề chỉ được đổi palette và luật skin. Luật chung nằm ở `mock-ui/src/ui-standard.css` và được nạp **cuối cùng**.
- **Nghĩa màu trạng thái cố định:** `ok` = an toàn/hoàn tất, `warn` = đang ghi/đang chờ, `bad` = bị chặn, `idle` = chưa có dữ liệu. Hex thay đổi theo chủ đề; nghĩa thì không.
- **Màu theo mục dữ liệu:** CPU, GPU, RAM, SSD, mạng có màu riêng (`C`/`CAT`/`CAT2` trong `mock-ui/src/lib/lcd.ts`). `CAT2` là sê-ri phụ nhạt hơn cho chỉ số dẫn xuất. Không tái dùng màu mục cho trang trí.
- **Bề mặt trung tính:** `bg → s1 → s2 → s3`, viền `line/line2`, chữ `t1/t2/t3`. Component phải dùng biến, không viết hex trực tiếp, trừ khi luật skin của chủ đề yêu cầu.
- `t3` chỉ dùng cho thông tin không thiết yếu; không dùng cho nhãn chính hay trạng thái.

## 3. Chữ và số

- Font nhúng: **Be Vietnam Pro** cho giao diện, **JetBrains Mono** cho số/mã/đường dẫn. Khai báo tại `mock-ui/src/fonts/fonts.css`; bản Rust nạp cùng file TTF trong `crates/synk-ui/assets/fonts/`.
- Thang chữ 4 cỡ: 10 · 11 · 13 · 15. Hai độ đậm: 400 và 600. Không thêm cỡ/độ đậm rời.
- **Ngoại lệ đã chốt:** số liệu lớn (ô chỉ số, KPI, số chấm LCD) giữ cỡ riêng vì chúng là dữ liệu, không phải chữ.
- Không viết hoa toàn bộ nhãn. Viết hoa chỉ dành cho từ viết tắt (CPU, GPU, RAM, SSD, USB).
- Mọi số, đơn vị, phần trăm, đường dẫn, mã phiên bản dùng mono và căn số; số liệu cùng hàng phải thẳng cột.

## 4. Hình học và nhịp

Luật gốc ở `:root` của `mock-ui/src/ui-standard.css`; bản Rust phản chiếu ở `crates/synk-ui/src/theme/tokens.rs`.

- **Bo góc đồng tâm** là đặc trưng của S.ynk: cửa sổ 28 → (khe 10) → card 18 → (padding 10) → hộp con 8 → icon 6 / ô tick 4; nút chữ, ô nhập, chip, pill dùng viên tròn. Khi đặt hộp sát góc hộp cha, bo = bo cha − khoảng cách tới mép.
- **Nhịp:** hàng trong card cách 8; nút chính và card cách 10. Không dùng lề lẻ tùy ý.
- **Chiều cao control:** 20 nhỏ · 26 thường · 32 nút chính. Thanh trượt tháo ổ là ngoại lệ, giữ lớn.
- **Segmented đồng tâm:** ngoài 30 → hở 4 → trong 22. Tab trên thanh tiêu đề dùng 36 → 4 → 28.
- **Khung so sánh chuẩn:** 1100×744 cho cửa sổ chính; khay 296×330 (co giãn trong giới hạn). Ảnh chuẩn và bản Rust đối chiếu ở khung này.
- **Co giãn:** dùng container query, không dùng breakpoint màn hình. Quy tắc hiện có (ẩn bớt nhãn/phụ đề khi hẹp) nằm trong `ui-standard.css` và `app.css`; giữ nguyên khi thêm màn mới.
- Cửa sổ chính trong suốt, tự bo góc và viền mảnh; phóng to toàn màn thì bỏ bo/viền. Không để lộ góc đen ngoài đường bo.

## 5. Thành phần

| Thành phần | Ràng buộc thiết kế | Nơi sở hữu |
|---|---|---|
| Thẻ ổ (hero) | Tên ổ + chữ cái + dung lượng + pill trạng thái; tốc độ đọc/ghi và dữ liệu đệm chưa ghi; thanh trượt tháo nằm trong thẻ | `mock-ui/src/lib/Main.svelte`, `app.css` |
| Danh sách app giữ ổ | Mỗi dòng: icon nhận diện, tên app, lý do, file/thư mục; hành động Lưu & đóng / Đóng cửa sổ, "Buộc tắt" chỉ khi người dùng chọn; tiến trình nền tách nhóm và ghi rõ "tự tắt khi trượt" | `eject.svelte.ts`, `Main.svelte` |
| Trượt để tháo | Trạng thái: sẵn sàng → đang dọn/đang tháo → bị chặn → đã ngắt ("Có thể rút cáp") → đang kết nối lại. Bị chặn phải nêu tên app còn giữ | `eject.svelte.ts`, `Slider.svelte` |
| Màn chấm sáng | Chấm tắt mờ, chấm bật có glow; font chấm 5×7; nhịp mặc định 0,5 s (chỉnh được); dùng cho tốc độ, đồ thị, thanh đo, lịch sử. Không dùng cho chữ thân | `mock-ui/src/lib/lcd.ts`, `crates/synk-ui/src/.../lcd/` |
| Tab điều hướng | Trang chủ · Chụp · Dọn dẹp · Thiết bị; icon nét mảnh cùng khung, tab đang chọn đổi nền theo chủ đề | `Main.svelte`, `ui-standard.css` |
| Khay hệ thống | Bản thu nhỏ của cùng ngôn ngữ: logo + 5 nút nhanh, tên ổ to, ô chỉ số, thanh trượt; ẩn wordmark khi khay hẹp | `Tray.svelte`, `ui-standard.css` |
| Hộp thoại | Tiêu đề rõ hành động, danh sách đối tượng bị ảnh hưởng, nút chính + huỷ; hành động nguy hiểm dùng `danger` | `Dialog.svelte`, `dlg.svelte.ts` |
| Logo | Dùng component `Logo`/`Wordmark`, không nhúng SVG rời; chấm sáng theo màu nhấn, chấm tắt tự hợp nền sáng/tối | `mock-ui/src/lib/Logo.svelte`, `assets/brand/` |

Icon điều hướng và nút dùng nét mảnh 1,6–1,8; không trộn icon đặc với icon nét trong cùng một cụm. Nút, link, tile phải giữ `focus-visible` khi thêm mới.

## 6. Chuyển động

Chuyển động chỉ để báo trạng thái, không để trang trí: nhấp nháy khi đang ghi/đang tháo, chuyển nền 120–200 ms khi hover/chọn, glow cho chấm hoặc trạng thái đang hoạt động. Không bounce, không parallax, không animation làm chậm thao tác tháo ổ. Khi thêm chuyển động mới, tôn trọng `prefers-reduced-motion`.

## 7. Hai bản triển khai

- **`crates/` là app thật và là nguồn sự thật** (Rust + GPUI). Mọi thay đổi hành vi/giao diện phải làm ở đây trước và kiểm tra bằng build/test của workspace.
- `mock-ui/` là bản mẫu Svelte để tham khảo thiết kế (`cd mock-ui`, `npm install`, `npx vite --port 1024`, thêm `?thietke=1` khi cần kéo ô). Không đóng gói; không chép ngược từ `crates/` trừ khi muốn cập nhật mock.
- Port đúng nghĩa là **khớp số đo, bố cục, chữ, trạng thái**, không phải chép mã Svelte. Ảnh tham chiếu lấy từ `?shot=1` của bản web; bản Rust so ở 1100×744.
- `tokens.rs` là bản phản chiếu token của `mock-ui/src`; khi sửa palette/thang đo, cập nhật cả hai và đối chiếu bằng mắt trên 4 chủ đề.
- Kiểm tra logic bento bằng `node --test tests/bento.test.ts` (từ `mock-ui/`). Chưa có kiểm tra ảnh tự động — thay đổi UI Rust cần chụp/kiểm tra tay.
- Bản web và Rust đã trôi lệch; ghi rõ trong commit/plan trạng thái nào đã có ở Rust thay vì mặc định hai bên giống nhau.

## 8. Checklist khi thêm hoặc sửa màn hình

1. Dùng token và thang đo có sẵn; không thêm hex, cỡ chữ, bo góc hay khoảng cách rời.
2. Kiểm tra đủ 4 chủ đề A–D, cả nền tối và skin sáng của D.
3. Trạng thái có nhãn chữ; không truyền nghĩa chỉ bằng màu.
4. Giữ đồng tâm bo góc và nhịp 8/10.
5. Kiểm tra ở 1100×744, khay 296×330, và lúc thu hẹp.
6. Thêm `focus-visible` cho control mới; không làm mất thao tác bàn phím hiện có.
7. Cập nhật `crates/` (nguồn sự thật); chỉ cập nhật `mock-ui/` khi cần giữ mock tham chiếu; đối chiếu ảnh trước khi phát hành.
8. Chỉ ghi vào tài liệu này khi luật thiết kế hoặc quyết định thay đổi — không ghi nhật ký sửa UI.

## 9. Nguồn sở hữu

- `mock-ui/src/ui-standard.css` — thang chữ, chiều cao control, bo góc, nhịp, luật đồng tâm (chuẩn cuối).
- `mock-ui/src/app.css` — component nền, bố cục cửa sổ, trạng thái, hiệu ứng.
- `mock-ui/src/themes.css` + `mock-ui/src/lib/theme.ts` — palette 4 chủ đề và luật skin.
- `mock-ui/src/lib/lcd.ts` — màn chấm, font chấm, đồ thị, màu dữ liệu.
- `mock-ui/src/lib/eject.svelte.ts` — trạng thái tháo ổ, auto-clean, nhãn trạng thái.
- `mock-ui/src/lib/Main.svelte`, `Tray.svelte` — khung cửa sổ chính và khay.
- `crates/synk-ui/src/theme/` — bản phản chiếu token/skin cho GPUI.
- `assets/brand/` — logo, wordmark, icon; `mock-ui/src/lib/Logo.svelte` là cách dùng trong app.
- `README.md` — ý định sản phẩm, kiến trúc, lộ trình.
