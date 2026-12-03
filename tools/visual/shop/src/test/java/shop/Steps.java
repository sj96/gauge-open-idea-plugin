package shop;

import com.thoughtworks.gauge.Step;
import com.thoughtworks.gauge.Table;

public class Steps {
    @Step("Đăng nhập với email <email>") public void login(String email) {}
    @Step("Mở trang <page>") public void open(String page) {}
    @Step("Kiểm tra giỏ thuộc về <customer>") public void cartOf(String customer) {}
    @Step("Kiểm tra hạng <tier> của khách <name>") public void tier(String tier, String name) {}
    @Step("Xác nhận tổng tiền <total>") public void total(String total) {}
    @Step("Chọn địa chỉ giao hàng ở <place>") public void address(String place) {}
    @Step("Hoá đơn hiển thị các dòng <table>") public void invoice(Table table) {}
    @Step("Nạp bảng phí <fees>") public void fees(Table fees) {}
    @Step("Phí giao tới <city> được cộng vào đơn của <name>") public void fee(String city, String name) {}
    @Step("In ghi chú <note> lên hoá đơn") public void note(String note) {}
    @Step("Gửi email tới <email> với tiêu đề <title>") public void mail(String email, String title) {}
    @Step("Đăng xuất <name>") public void logout(String name) {}
    @Step("Nhập mã <code>") public void code(String code) {}
    @Step("Đơn tối thiểu <min> được giảm <percent> phần trăm") public void discount(String min, String percent) {}
    @Step("Thông báo lỗi <message> hiển thị") public void error(String message) {}
}
