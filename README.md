
<img width="1545" height="1052" alt="Screenshot 2026-12-16 224607" src="https://github.com/user-attachments/assets/89937feb-b209-45a6-ad34-b0609d44b620" />
<img width="1547" height="1055" alt="Screenshot 2026-12-16 224556" src="https://github.com/user-attachments/assets/30d972ac-a624-48f8-b6b1-a110da9d9f28" />


# FiiO Support

> Ứng dụng không chính thức, không liên quan tới FiiO. Sử dụng tự chịu rủi ro.
> *Unofficial app, not affiliated with FiiO. Use at your own risk.*

Ứng dụng điều khiển DAC FiiO / SNOWSKY hoàn toàn offline, không phụ thuộc máy chủ FiiO hay kết nối internet.

*Offline control app for FiiO / SNOWSKY DACs, with no dependency on FiiO servers or an internet connection.*

## Thiết bị hỗ trợ / Supported devices

| Thiết bị / Device | Kết nối / Connection | Trạng thái / Status |
| --- | --- | --- |
| SNOWSKY Melody | USB (HID, VID `2972`, PID `0126` UAC 2.0 / `0127` UAC 1.0) | Đã kiểm chứng trên máy thật / Verified on real hardware |
| SNOWSKY DISC | Mạng LAN nội bộ, FiiO Link TCP 12100 / Local LAN, FiiO Link TCP 12100 | Đọc PEQ đã kiểm chứng; ghi theo giao thức FiiO Link / PEQ read verified; writes follow the FiiO Link protocol |

## Tính năng / Features

- Tự nhận diện thiết bị đang cắm khi mở app, chọn sẵn trong ô "DAC muốn đọc".
  *Auto-detects the connected device on launch and preselects it.*
- PEQ 10 band: biểu đồ đáp tuyến, kéo trực tiếp dấu chấm trên biểu đồ (ngang = tần số, dọc = gain), thanh kéo dọc, sửa Gain / Tần số / Q, cột Global gain.
  *10-band PEQ: response chart with draggable points (horizontal = frequency, vertical = gain), vertical sliders, Gain / Frequency / Q fields, Global gain column.*
- Đọc profile thật của từng preset USER lưu trong máy (Melody: USER1–3, DISC: USER1–10). Chỉnh sửa được nghe thử trực tiếp và lưu luôn vào preset USER đang chọn; nút Reset quay về giá trị trước khi chỉnh.
  *Reads the real profile stored in each USER preset (Melody: USER1–3, DISC: USER1–10). Edits preview live and save straight into the selected USER preset; Reset restores the values from before editing.*
- Tab Cấu hình DAC: volume, gain High/Low, DAC filter, channel balance (thanh kéo + nút L/R + Auto về giữa), DRE, coaxial/SPDIF, work mode; riêng Melody có thêm LED, in-line microphone, HID button mode, UAC version (chỉ hiển thị, đổi bằng app điện thoại rồi rút cắm lại).
  *DAC settings tab: volume, High/Low gain, DAC filter, channel balance (slider + L/R buttons + auto center), DRE, coaxial/SPDIF, work mode; Melody adds LED, in-line microphone, HID button mode and UAC version (display only, change it in the phone app and replug).*
- Lưu/mở preset JSON (Melody). *Save/open JSON presets (Melody).*
- Giao diện tiếng Việt / English, 5 màu chủ đạo (hồng, mint, vàng, teal, tím), nhớ lựa chọn sau khi tắt app.
  *Vietnamese / English interface, 5 accent colors (pink, mint, yellow, teal, purple), remembered between launches.*
- Tab Giới thiệu về công dụng của app. *About tab describing what the app does.*

## Lưu ý / Notes

- Chỉnh PEQ là ghi đè preset USER đang chọn ngay lập tức, không có nút lưu riêng.
  *PEQ edits overwrite the selected USER preset immediately; there is no separate save button.*
- Melody lưu global gain theo bước 1 dB. *Melody stores global gain in whole-dB steps.*
- DISC chỉ nhận một kết nối điều khiển tại một thời điểm: đóng app FiiO trên điện thoại nếu app không đọc được DISC, và đảm bảo DISC đang thức, cùng mạng LAN với PC. IP mặc định `192.168.1.100`, sửa được trong tab PEQ.
  *The DISC accepts one control connection at a time: close the FiiO phone app if reads fail, keep the DISC awake and on the same LAN as the PC. Default IP `192.168.1.100`, editable in the PEQ tab.*
- Thiết bị FiiO khác chưa được liệt kê là hỗ trợ cho tới khi kiểm chứng trên máy thật.
  *Other FiiO devices are not listed as supported until verified on real hardware.*

## Build và chạy / Build and run

Cần Rust toolchain kèm Windows MSVC build tools. *Requires a Rust toolchain with the Windows MSVC build tools.*

```powershell
cargo run --release
```

Chạy test giao thức và preset: *Run the protocol and preset tests:*

```powershell
cargo test
```

Bản release là app cửa sổ thuần, không mở kèm cửa sổ console.
*The release build is a pure GUI app with no console window.*
