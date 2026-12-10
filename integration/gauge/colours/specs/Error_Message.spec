# Hiển thị error message khi nhập thông tin tìm kiếm
====================

tags: mobile, S2, A2, flight, search, error, checklist

teardown về home sau mỗi scenario nên phần mở app để ở đầu spec
chạy bằng sđt khác thì đổi sđt/otp bên dưới + otp.token trong config/mobile-driver-android.yml
* đăng nhập vào màn hình home với "0906932076", "000000" và gọi API whitelist risk rule change device
* tìm và mở ứng dụng Vé máy bay
* hiển thị mini app version hiện tại

## Báo lỗi "Vui lòng chọn điểm đến" khi không chọn điểm đến
* bấm vào văn bản "Tìm kiếm" và kiểm tra toast "Vui lòng chọn điểm đến" hiển thị

## Báo lỗi "Vui lòng chọn điểm đi" khi không chọn điểm đi
* chờ "2" giây
* bấm vào icon switch location điểm đi, điểm đến vé máy bay
* bấm vào văn bản "Tìm kiếm" và kiểm tra toast "Vui lòng chọn điểm đi" hiển thị

## Báo lỗi "Nơi đi và nơi đến không được trùng nhau" khi chọn điểm đi, điểm đến trùng nhau
* chọn nơi đi "SGN"
* chọn nơi đến "SGN"
* bấm vào văn bản "Tìm kiếm" và kiểm tra toast "Nơi đi và nơi đến không được trùng nhau" hiển thị
_____
* trở về màn hình home
