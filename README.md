
<img width="1545" height="1052" alt="Screenshot 2026-12-16 224607" src="https://github.com/user-attachments/assets/89937feb-b209-45a6-ad34-b0609d44b620" />
<img width="1547" height="1055" alt="Screenshot 2026-12-16 224556" src="https://github.com/user-attachments/assets/30d972ac-a624-48f8-b6b1-a110da9d9f28" />


# FiiO Support v0.1.0

Bản đầu tiên của ứng dụng điều khiển DAC FiiO / SNOWSKY hoàn toàn offline, không phụ thuộc máy chủ FiiO hay kết nối internet.

*First release of the fully offline FiiO / SNOWSKY DAC control app — no FiiO server or internet connection needed.*

> Ứng dụng không chính thức, không liên quan tới FiiO. Sử dụng tự chịu rủi ro.
> *Unofficial app, not affiliated with FiiO. Use at your own risk.*

## Thiết bị hỗ trợ / Supported devices

- **SNOWSKY Melody** (USB HID) — đã kiểm chứng trên máy thật / verified on real hardware
- **SNOWSKY DISC** (mạng LAN nội bộ, FiiO Link) — đọc PEQ đã kiểm chứng; ghi theo giao thức FiiO Link / PEQ read verified; writes follow the FiiO Link protocol

## Tính năng / Features

- Tự nhận diện thiết bị đang cắm khi mở app / Auto-detects the connected device on launch
- PEQ 10 band: biểu đồ đáp tuyến, kéo trực tiếp dấu chấm trên biểu đồ, thanh kéo dọc, sửa Gain / Tần số / Q, cột Global gain
- Đọc profile thật của từng preset USER trong máy (Melody: USER1–3, DISC: USER1–10); chỉnh sửa lưu luôn vào preset đang chọn, nút Reset quay về giá trị trước khi chỉnh
- Tab Cấu hình DAC: volume, gain High/Low, DAC filter, channel balance, DRE, coaxial/SPDIF, work mode; riêng Melody có thêm LED, in-line microphone, HID button mode, UAC version (chỉ hiển thị)
- Giao diện tiếng Việt / English, 5 màu chủ đạo, nhớ lựa chọn sau khi tắt app

## Tải về / Download

Tải `FiiO-Support-v0.1.0-windows.zip`, giải nén và chạy `FiiO-Support.exe`. Không cần cài đặt.

*Download `FiiO-Support-v0.1.0-windows.zip`, unzip and run `FiiO-Support.exe`. No installation needed.*

Lưu ý: exe chưa ký số nên Windows SmartScreen có thể cảnh báo lần đầu — bấm **More info → Run anyway**.

*Note: the exe is unsigned, so Windows SmartScreen may warn on first run — click **More info → Run anyway**.*

SHA256 của file zip / SHA256 of the zip:

```
6c3d9b0f6d6c80cd9fbc2191c3ae61650d35ec9e71ff314b7276113098bcb17b  FiiO-Support-v0.1.0-windows.zip
```
