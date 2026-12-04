package shop;

import com.thoughtworks.gauge.Gauge;
import com.thoughtworks.gauge.Step;

/** A shop small enough to read: the steps do real work and one scenario really fails. */
public class Steps {
    private String user = "guest";
    private boolean backOffice;
    private int cart;
    private int paid;
    private int fee;

    @Step("Sign in as <name>")
    public void signIn(String name) {
        user = name;
        say("signed in as %s", name);
    }

    @Step("Sign out")
    public void signOut() {
        say("%s signed out", user);
        user = "guest";
    }

    @Step("Open the back office")
    public void openBackOffice() {
        backOffice = true;
        say("back office opened by %s", user);
    }

    @Step("The greeting reads <text>")
    public void greeting(String text) {
        check("Hello, " + user, text, "greeting");
    }

    @Step("Put goods worth <amount> in the cart")
    public void fill(String amount) {
        cart = Integer.parseInt(amount);
        say("cart = %d", cart);
    }

    @Step("Apply the <tier> discount")
    public void discount(String tier) {
        int percent = tier.equals("gold") ? 10 : tier.equals("silver") ? 5 : 0;
        cart -= cart * percent / 100;
        say("%s discount of %d%%: cart = %d", tier, percent, cart);
    }

    @Step("The amount to pay is not more than <total>")
    public void atMost(String total) {
        if (cart > Integer.parseInt(total)) {
            throw new AssertionError("amount to pay " + cart + " is more than " + total);
        }
    }

    @Step("Ship to <city>")
    public void ship(String city) {
        fee = city.equals("Hanoi") ? 30 : 50;
        say("fee for %s = %d", city, fee);
    }

    @Step("The shipping fee is <fee>")
    public void fee(String expected) {
        check(String.valueOf(fee), expected, "shipping fee");
    }

    @Step("Pay the cart")
    public void pay() {
        paid = cart;
        cart = 0;
        say("paid %d", paid);
    }

    @Step("Refund <amount>")
    public void refund(String amount) {
        int back = Integer.parseInt(amount);
        if (back > paid) {
            throw new AssertionError("cannot refund " + back + ": only " + paid + " was paid");
        }
        paid -= back;
        say("refunded %d", back);
    }

    @Step("The balance is <amount>")
    public void balance(String amount) {
        check(String.valueOf(paid), amount, "balance");
    }

    /** In the reports (Gauge.writeMessage) and in the console, as a test would log. */
    private static void say(String format, Object... values) {
        String text = String.format(format, values);
        Gauge.writeMessage(text);
        System.out.println(text);
    }

    private static void check(String actual, String expected, String what) {
        if (!actual.equals(expected)) {
            throw new AssertionError(what + ": expected " + expected + " but was " + actual);
        }
    }
}
