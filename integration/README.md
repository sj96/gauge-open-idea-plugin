# Integration tests — the plugin inside OpenIDEA's real backend

Unit tests (`cargo test` at the root) link the plugin's Rust code against the SDK's mock host.
These tests do not: they take **the package as it ships** (`plugin.toml`, `dist/plugin.wasm`,
the web pages, icons, languages) and install it into **OpenIDEA's own backend**
(`ide_host::Host` and `ide_host::plugins::PluginHost`, tag `v0.1.57`) — the code the desktop
app and `openidea-server` run. The plugin executes as a WASM component in the IDE's sandbox,
with the IDE's manifest validation, capabilities, project trust, time limits, storage and
event queue.

```
cargo build --release --target wasm32-wasip2 && cp target/wasm32-wasip2/release/openidea_plugin_gauge.wasm dist/plugin.wasm
cd integration && cargo test --no-fail-fast
```

The first build compiles the IDE's backend (about 20 minutes, 10 GB in `integration/target`);
later runs take about two minutes. Last results: [`docs/integration/results.txt`](../docs/integration/results.txt).

## What is real and what is not

| | |
|---|---|
| Real | manifest validation and install from a directory; the component's link against the host API; the WASM sandbox and its limits; languages joined to the IDE's registry; documents opened, edited and saved by the IDE; the IDE's completion request; project trust (Restricted Mode); run configurations as the IDE lists them; the run request the window receives (program, arguments, environment, working directory); test-result parsing calls; view rendering and page messages; plugin storage on disk; reload, disable, enable; MCP tools |
| Real Gauge | `tests/gauge.rs` runs the specifications of `gauge/project` with the real `gauge` CLI, its Java runner, html-report and json-report (`gauge/setup.sh` installs them) |
| Stand-in | in the other test files `gauge` is `fixtures/gauge`, a script: they check what the IDE is asked to run, not a run |
| Not covered | the desktop window itself (pixels, menus, keymaps as drawn, the web view hosting the pages): see `desktop/` below. The pages are exercised separately in a browser (`tools/visual`) |

## Layers

| Layer | File | Question it answers |
|---|---|---|
| 1 Package | `tests/package.rs` | Does the IDE accept the package, without warnings, with every contribution registered and every referenced file shipped? |
| 2 Editor | `tests/editor.rs`, `tests/editor_requests.rs` | Does a `.spec` open as Gauge, get coloured with kinds the schemes colour, and get structure, folds, completion, hover, navigation, markers, links, problems, run buttons, quick fixes and formatting — also through the IDE's own completion request? |
| 3 Tool windows and pages | `tests/views.rs` | Is the tree what the project holds? Is the tree what the project holds, folder by folder? Do the preview and mind map pages get their data, and do their clicks reach the IDE (open in editor, open location)? |
| 4 Running | `tests/run.rs` | What exactly is the IDE asked to start from the gutter, the caret, a file, the project, the preview's row button? Does the form of a run configuration (Edit Configurations) turn arguments into fields and back? Is Restricted Mode respected? |
| 5 Real Gauge | `tests/gauge.rs` | Run by the real `gauge`: is the console a log of messages (no JSON)? Does the test tree built from it agree with Gauge's **json-report** (totals, every scenario, the failed one, its message and line) and **html-report**? Are two specifications with the same heading told apart? Does one scenario / one data row run alone? |
| 6 Over time | `tests/lifecycle.rs` | Do a save and a focus change reach the tree and the pages? Do AI agents get the project over MCP? Does the plugin stay within the IDE's limits (no error, crash or slow call) and come back after disable/enable? |

The harness is `tests/common/mod.rs`: `Ide::start()` builds the backend in a temporary
directory with a copy of the sample project (`tools/visual/shop`), records every event the
plugin host sends to the window, and answers run requests as the window does.

## Rules for new tests

- Assert on what the IDE receives (events, run requests, rendered views), never on the plugin's internals.
- Drive the plugin the way the IDE does: open documents with `Ide::open`, save with `Ide::append_and_save`, deliver workbench events with `Ide::deliver`.
- One behaviour a user would name per test; the test name is that sentence.
- A feature is not done until it has a test here and, if it has a page, a capture in `tools/visual`.

## Found by these tests (not by the 97 unit tests)

- **The tree, the preview and the mind map did not follow saved files.** The plugin handled
  "files changed" but never subscribed to it, so the IDE never sent it. Fixed in 0.4.1.
- A page that asks for its data needs the document open in the IDE; the mock host did not require it.
- Languages declared by the plugin only apply once joined to the IDE's registry (harness wiring, as the app does).
- Run Anything suggests specifications only after the project was read by another feature (by design: nothing is read while typing).
- Rerunning one scenario from the test tree passes the absolute path Gauge reported.
- **With real Gauge:** a run started before the project had been read had no file for a heading of the log — two specifications headed "Login" became one suite, and "rerun" had no target. The project is now read before a run starts (0.5.0).
- Gauge's json-report lists the rows `--table-rows` left out as skipped scenarios, while its totals do not count them.

## In the window: `desktop/`

`node integration/desktop/run.js` goes one step further than the tests above: it starts the
OpenIDEA desktop application itself (a debug build of the checkout, on a virtual screen),
installs the package through the IDE's own *Install Plugin from Disk…* flow, and uses the
plugin through the window with WebDriver (`tauri-driver` + `WebKitWebDriver`): real clicks
and keys, checks on what the window shows, and a picture after every step. The pictures and
their checks are written to `docs/desktop-ide/README.md` and shown in `docs/TEST-REPORT.md`.

Gauge is the real one here too (`gauge/setup.sh`): the scenes run the specifications of
`gauge/project`, compare the IDE's test tree with `reports/json-report/result.json`, and take
a picture of `reports/html-report/index.html`. Stand-ins: the virtual screen, and the folder
dialog of the operating system (the IDE's action is given the folder). The save dialog of the
mind map's export is the operating system's own, driven with `xdotool`.

Set-up, once: `apt-get install libwebkit2gtk-4.1-dev webkit2gtk-driver xvfb dbus-x11 xdotool`,
`integration/gauge/setup.sh` (Go, a JDK, Maven, Gradle, Node with npm, Python 3 with venv and Ruby with bundler needed; Gauge and its Java, JavaScript, TypeScript, Python, Ruby and Go runners are built from source into `~/gauge-tools`),
`cargo install tauri-driver --locked`, `pnpm install` in the OpenIDEA checkout, and
`CARGO_TARGET_DIR=<this repo>/integration/target cargo build -p openidea` there
(`OPENIDEA_SRC` names the checkout).

What it found that the tests above could not: a run started right after installing into an
open project failed with the IDE's internal words (the tests refresh run configurations
themselves); two tool window buttons had no icon (the IDE redraws the `<svg>` element and
keeps only what is on its children).
