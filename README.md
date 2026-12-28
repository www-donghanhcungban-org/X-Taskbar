# X-Taskbar

Thanh tác vụ cho Windows 11 viết bằng Rust. Kéo từng cụm để sắp xếp ứng dụng, chuông thông báo và các chỉ số hệ thống. Giữ **Shift** khi kéo biểu tượng để di chuyển cả cụm.

<p align="center">
  <img src="docs/cpu.png" width="40%" alt="Bảng CPU có biểu đồ, xung nhịp và các tiến trình dùng CPU nhiều nhất">
  <img src="docs/vistas.png" width="49.5%" alt="Chọn ảnh nền từ bộ Vistas 4K">
</p>

*Giao diện tiếng Việt với dữ liệu CPU minh hoạ.*

## Dùng thử

Cần Rust stable 1.90 trở lên và công cụ biên dịch Windows. Chạy trong PowerShell tại thư mục dự án.

```powershell
cargo build --release --locked -p x-taskbar-shell
.\target\release\x-taskbar.exe --try
```

Chế độ thử giữ thanh tác vụ Windows và phím tắt hệ thống. Hãy thoát các ứng dụng thay thanh tác vụ khác trước khi chạy chế độ đầy đủ.

| Lệnh | Tác dụng |
| --- | --- |
| `x-taskbar.exe` | Mở thanh tác vụ hoặc cài đặt của phiên đang chạy |
| `x-taskbar.exe --install` | Cài vào `%LOCALAPPDATA%\Programs\X-Taskbar` và chạy |
| `x-taskbar.exe --quit` | Thoát |
| `x-taskbar.exe --restore` | Hiện lại thanh tác vụ Windows |
| `x-taskbar.exe --uninstall` | Gỡ bản đã cài |

Cấu hình nằm trong `%LOCALAPPDATA%\X-Taskbar`. Có thể đặt `X_TASKBAR_HOME` để dùng thư mục riêng.

## Tính năng

- Mở bảng CPU để xem biểu đồ, xung nhịp trung bình theo Windows và ứng dụng dùng nhiều CPU. Khi máy không cung cấp xung nhịp, bảng sẽ ẩn giá trị GHz.
- Nhấp phải vào ứng dụng trong bảng CPU hoặc RAM để kết thúc nhóm tiến trình. Dữ liệu chưa lưu có thể mất.
- Bấm chuông để xem thông báo. Mở bảng chính để điều khiển nhạc, hẹn giờ và xem lịch.
- Cấu hình thanh tác vụ theo màn hình, tự ẩn, điều chỉnh hiệu ứng và bật các cụm theo nhu cầu.

### Bộ hình nền Vistas 4K

Chạy các lệnh sau tại thư mục dự án để thêm 152 ảnh vào bảng hình nền. Bộ ảnh là tuỳ chọn và hoạt động ngoại tuyến.

```powershell
python pack_vistas.py
Expand-Archive .\X-Taskbar-Vistas.zip -DestinationPath "$env:LOCALAPPDATA\X-Taskbar"
```

Nếu dùng `X_TASKBAR_HOME`, giải nén vào thư mục đó. Mở lại bảng hình nền để xem ảnh. Thư mục `Vistas\previews` chứa ảnh nhỏ dùng cho lưới chọn. Khi đặt nền, ứng dụng dùng ảnh 3840 × 2400.

## Phát triển và nguồn

Xem [kiến trúc](docs/DESIGN.md) và [quy trình đóng góp](docs/git-merge.md). Trên Windows, chạy `cargo test --workspace --locked` và `cargo clippy --workspace --all-targets --locked -- -D warnings`.

X-Taskbar phát triển từ [Smooth 0.6.0](https://github.com/fursonek/smooth/tree/f8599a83c7216d11eca02cb884f4af203839281f) cùng các thay đổi về thao tác kéo, thông báo và quản lý tiến trình. Chương trình dùng [GPL-3.0-only](LICENSE). Các crate motion, shapes và compose giữ giấy phép MIT hoặc Apache-2.0. Phần kế thừa từ dự án tiện ích Windows giữ [thông báo MIT](LICENSE-MIT). [Ảnh Vistas và tác giả](vistas/CREDITS.md) có giấy phép riêng. Dữ liệu thời tiết của [Open-Meteo](https://open-meteo.com) theo CC BY 4.0.
