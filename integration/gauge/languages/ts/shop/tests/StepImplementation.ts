import { Step } from "gauge-ts";

export default class StepImplementation {
  @Step("Buy <n> apples")
  public async buy(n: string) {
    console.log("bought " + n + " apples");
  }
}
