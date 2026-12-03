# Thanh toán đơn hàng
tags: checkout, regression

table: customers.csv

* Đăng nhập với email <email>
* Mở giỏ hàng của <name>

## Áp dụng ưu đãi theo hạng thành viên
tags: smoke, payment

* Kiểm tra hạng <tier> của khách <name>
* Thanh toán giỏ hàng trị giá <cart_total> cho <name> ở <city>
* Hoá đơn hiển thị các dòng

   |Mục       |Giá trị     |
   |----------|------------|
   |Khách hàng|<name>      |
   |Thành phố |<city>      |
   |Hạng      |<tier>      |
   |Kênh      |website     |
   |Ghi chú   |<file:invoice_note.txt>|

## Tính phí giao hàng
tags: shipping

* Nạp bảng phí <table:shipping_fees.csv>
* Phí giao tới <city> được cộng vào đơn của <name>
* In ghi chú <file:invoice_note.txt> lên hoá đơn

## Gửi email xác nhận
tags: smoke, email

* Gửi email tới <email> với tiêu đề "Xác nhận đơn hàng"
* Nội dung email chứa <voucher>
___
* Đăng xuất <name>
