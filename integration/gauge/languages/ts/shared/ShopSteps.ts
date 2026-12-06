import { Step } from "gauge-ts";

export default class ShopSteps {
  @Step("Open the shop as <user>")
  public async open(user: string) {
    console.log("shop opened by " + user);
  }

  @Step(["Close the shop", "Shut the shop"])
  public async close() {
    console.log("shop closed");
  }
}
