package shop;

import com.thoughtworks.gauge.Step;

public class Steps {
    @Step("Buy <n> apples")
    public void buy(int n) { System.out.println("bought " + n); }
}
