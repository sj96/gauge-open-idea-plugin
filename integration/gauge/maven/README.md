# A Maven project whose steps are partly in a dependency

- `library/` — `test.gauge.openidea:shared-steps`: a jar with three steps (`Open the shop as <user>`,
  `Close the shop` / `Shut the shop`, `Never used anywhere <thing>`). The tests install it into
  the local Maven repository (`mvn install`), as a team's shared step library would be.
- `shop/` — a Gauge project (Java runner, Maven) that depends on it and implements one step of
  its own (`Buy <n> apples`). `specs/wishlist.spec` uses a step nobody implements.

From the sources of `shop/` alone, the steps of the library look unimplemented; Gauge's runner
finds them on the class path.
