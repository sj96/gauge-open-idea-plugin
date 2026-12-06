# Steps from outside the step files, per runner

One workspace per language. Each has a Gauge project in `shop` whose specifications use

- `Open the shop as <user>` and `Shut the shop` (an alias of `Close the shop` where the language
  has aliases): implemented **outside** the project's own step files, the way a team shares steps
  in that language;
- `Buy <n> apples`: implemented in the project;
- `Pay with a card` (`specs/wishlist.spec`): not a step for Gauge. Where a language can load
  another file, the only implementation is in a file that is merely required or imported, which
  Gauge's runners do not read for steps.

| Workspace | The shared steps are in | How the runner gets them |
| --- | --- | --- |
| `js` | `shop/node_modules/shared-steps`, `shared/` | `STEP_IMPL_DIR = tests, node_modules/shared-steps, ../shared` |
| `ts` | `shared/` | `STEP_IMPL_DIR = tests, ../shared`; `npm ci` in the workspace installs gauge-ts for both folders |
| `python` | `shared/` | `STEP_IMPL_DIR = step_impl, ../shared` |
| `ruby` | `shared/shop_steps.rb` | a link to it in `shop/step_implementations` (the folder is not a setting) |
| `go` | `shared/steplib` (another module) | `shop/go.mod` replaces `example.com/shared` by `../shared`; the step file imports the package |

`gauge validate specs` in each `shop` reports exactly one missing step (`Pay with a card`), and
`gauge run specs/shop.spec` passes. `integration/tests/languages.rs` checks that the plugin says
the same, names where each shared step comes from and opens its source.

Needs the runners of `integration/gauge/setup.sh`; Python also `GAUGE_PYTHON_COMMAND` set to a
python that has `getgauge` (the tests set it to `~/gauge-tools/python-venv/bin/python`).

There is no C# workspace: no .NET SDK could be installed where this was written, so the C# part
(sources of projects referenced with `ProjectReference`) has unit tests only.
