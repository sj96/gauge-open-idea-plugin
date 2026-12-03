# Kiểm thử trực quan

```sh
cargo build --example bridge
node tools/visual/run.js      # cần Playwright + Chromium
```

`run.js` đi qua các kịch bản người dùng của Preview và Mind Map (bấm, gõ phím, sửa file),
kiểm tra thứ hiện trên màn hình sau mỗi thao tác và chụp ảnh vào `docs/evidence/`.

- Trang: `web/preview`, `web/mindmap` — đúng file được đóng gói.
- Code plugin: `examples/bridge.rs` nạp dự án mẫu `tools/visual/shop` vào mock host của SDK và
  chuyển từng message của trang cho `Gauge::handle`.
- Thay thế cho IDE: `lib.js` cấp `window.openidea` cho trang. Việc mở file và khởi chạy
  `gauge` chỉ được ghi lại (plugin yêu cầu gì), không được thực hiện.
