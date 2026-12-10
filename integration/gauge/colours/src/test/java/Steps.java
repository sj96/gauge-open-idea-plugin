import com.thoughtworks.gauge.Step;
import com.thoughtworks.gauge.Table;

public class Steps {
    @Step("đăng nhập vào màn hình home với <sdt>, <otp> và gọi API whitelist risk rule change device")
    public void login(String phone, String otp) {}

    @Step("hiển thị mini app version hiện tại")
    public void version() {}

    @Step("bấm vào văn bản <text> và kiểm tra toast <toast> hiển thị")
    public void tapAndToast(String text, String toast) {}

    @Step("chờ <n> giây")
    public void waitFor(String seconds) {}

    @Step("bấm vào icon switch location điểm đi, điểm đến vé máy bay")
    public void swap() {}

    @Step("chọn nơi đi <code>")
    public void from(String code) {}

    @Step("chọn nơi đến <code>")
    public void to(String code) {}

    @Step("trở về màn hình home")
    public void home() {}

    @Step("bấm vào phần tử có <by> bằng <locator>")
    public void tap(String by, String locator) {}

    @Step("chờ và nhập <text> vào ô search textbox")
    public void type(String text) {}

    @Step("bấm vào <text> ở màn hình tìm kiếm")
    public void tapResult(String text) {}

    @Step("bấm vào văn bản <text>")
    public void tapText(String text) {}

    @Step("cuộn <dir> và kiểm tra phần tử có <by> bằng <locator> <state> hiển thị trong <n>")
    public void scroll(String dir, String by, String locator, String state, String n) {}

    @Step("lưu trữ nhiều giá trị vào <scope> bằng <table>")
    public void store(String scope, Table table) {}

    @Step("tìm kiếm vé máy bay với nơi đi <a>, nơi đến <b>, ngày đi <c>, ngày về <d>")
    public void search(String a, String b, String c, String d) {}

    @Step("kiểm tra văn bản <text> đang được hiển thị")
    public void see(String text) {}

    @Step("đổi ngày <date> sang format Thứ, dd/MM/yyyy lưu trữ vào biến <name>")
    public void format(String date, String name) {}

    @Step("nối chuỗi văn bản <a> <b> <c> và lưu vào biến <name>")
    public void join(String a, String b, String c, String name) {}
}
