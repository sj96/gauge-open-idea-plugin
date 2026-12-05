package com.acme.steps;

import com.thoughtworks.gauge.Step;

public class SharedSteps {
    @Step("Open the shop as <user>")
    public void open(String user) { System.out.println("shop opened by " + user); }

    @Step({"Close the shop", "Shut the shop"})
    public void close() { System.out.println("shop closed"); }

    @Step("Never used anywhere <thing>")
    public void unused(String thing) { }
}
