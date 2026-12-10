# Tính năng nhập thông tin tìm kiếm chuyến bay

tags: mobile, S1, A1, flight, search, checklist

chạy bằng sđt khác thì đổi sđt/otp bên dưới + otp.token trong config/mobile-driver-android.yml
* đăng nhập vào màn hình home với "0906932076", "000000" và gọi API whitelist risk rule change device
* tìm và mở ứng dụng Vé máy bay
* hiển thị mini app version hiện tại

## Chọn ngày đi, điểm đi, điểm đến, số lượng hành khách cho vé 1 chiều thành công
* lưu trữ nhiều giá trị vào "scenario" bằng

   |giá trị                      |khóa lưu trữ    |
   |-----------------------------|----------------|
   |SGN                          |noiDi           |
   |VDH                          |noiDen          |
   |:NOW_[+10+0-0]_[dd/MM/yyyy]  |ngayDi          |
   |không                        |ngayVe          |
   |3                            |slNguoiLon      |

* tìm kiếm vé máy bay với nơi đi ":SC_noiDi", nơi đến ":SC_noiDen", ngày đi ":SC_ngayDi", ngày về ":SC_ngayVe"
* kiểm tra văn bản "SGN" đang được hiển thị
* đổi ngày ":SC_ngayDi" sang format Thứ, dd/MM/yyyy lưu trữ vào biến "ngay_di"
* nối chuỗi văn bản ":SC_ngay_di" " • " "6 Hành khách" và lưu vào biến "ngayDi_hanhKhach"
* kiểm tra văn bản ":SC_ngayDi_hanhKhach" đang được hiển thị
