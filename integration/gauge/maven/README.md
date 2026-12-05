# A Maven project whose steps are partly in a dependency

- `library/` — `test.gauge.openidea:shared-steps`: a jar with three steps (`Open the shop as <user>`,
  `Close the shop` / `Shut the shop`, `Never used anywhere <thing>`). The tests install it into
  the local Maven repository (`mvn install`), as a team's shared step library would be.
- `shop/` — a Gauge project (Java runner, Maven) that depends on it and implements one step of
  its own (`Buy <n> apples`). `specs/wishlist.spec` uses a step nobody implements.

From the sources of `shop/` alone, the steps of the library look unimplemented; Gauge's runner
finds them on the class path.

The library attaches its sources (`maven-source-plugin`), so the plugin can open the
implementation of a step. `tests/fixtures/shared-steps-1.0.0.jar` and `…-sources.jar` at the root
of the repository are this library as Maven built it, for the unit tests of the jar reader
(`src/jar.rs`); rebuild them with `mvn install` here and copy them from
`~/.m2/repository/test/gauge/openidea/shared-steps/1.0.0/`.
