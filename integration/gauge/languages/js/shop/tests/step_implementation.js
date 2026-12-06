/* globals step */
"use strict";

// Gauge does not take the steps of a package that is only required.
require("only-required");

step("Buy <n> apples", async function (n) {
  console.log("bought " + n + " apples");
});
