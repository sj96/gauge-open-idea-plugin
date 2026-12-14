# Development

The plugin is a WebAssembly component written in Rust. It runs in the IDE's sandbox and needs no Gauge language server.

## Build

```sh
rustup target add wasm32-wasip2
cargo build --release --target wasm32-wasip2
cp target/wasm32-wasip2/release/openidea_plugin_gauge.wasm dist/plugin.wasm

openidea-plugin check .
openidea-plugin pack .
openidea-plugin link .        # install the working copy into the IDE
```

## Layout

| Path | Contents |
| --- | --- |
| `src/gauge` | Lexer and parser for specifications and concepts, step values, formatter, step scanners for eight languages, properties |
| `src/project.rs` | Gauge project discovery and the step index |
| `src/editor` | Highlighting, completion, diagnostics, navigation, quick fixes |
| `src/runner.rs`, `src/jar.rs`, `src/libs.rs` | Asking Gauge's runner, reading steps from jars and from library sources |
| `src/run.rs`, `src/console.rs` | Run configurations; the test tree read from Gauge's log |
| `src/plugin.rs` | Commands, views, MCP tools |
| `web/` | The preview, the mind map and the run configuration form (plain HTML, CSS and JavaScript) |

## Tests

```sh
cargo test                      # unit tests against the SDK's mock host
node tools/test-report.js       # everything; writes docs/TEST-REPORT.md
node tools/test-report.js --quick   # without the integration suites
```

| Suite | What it does |
| --- | --- |
| Unit | Plugin logic with a mock host |
| Integration (`integration/`) | Installs the packaged plugin into OpenIDEA's real backend and drives it as the IDE does. Real Gauge, Maven, Gradle and the JavaScript, TypeScript, Python, Ruby and Go runners are compared with `gauge validate` and real runs |
| Desktop (`integration/desktop/run.js`) | Drives the OpenIDEA desktop application on a virtual screen and takes a picture of every step: [`docs/desktop-ide`](desktop-ide/README.md) |
| Pages (`tools/visual/`) | The plugin's web pages in a browser, with screenshots |

`.github/workflows/test.yml` runs `node tools/test-report.js --quick` and `openidea-plugin check .` on every push to the default branch and on pull requests. A full run also updates the totals in both READMEs.

Set-up for the integration suites is described in [`integration/README.md`](../integration/README.md).

## Releasing

Pushing a tag `v<version>` runs `.github/workflows/release.yml`:

1. Set the version in `plugin.toml` and `Cargo.toml`, and add a `<version> — …` entry to `change-notes`.
2. Run `node tools/test-report.js`. The workflow runs unit tests only.
3. Merge to the default branch, wait for its Tests run, then on GitHub: **Actions › Tag a release › Run workflow**. It tags the default branch with `v` + the version of `plugin.toml` and starts the Release workflow. (By hand: `git tag v<version> && git push origin v<version>`.)

The workflow checks that the tag matches both versions, builds and packs the plugin, and creates a GitHub release with the `.oiplugin` package and its SHA-256. A tag with a suffix (`v1.0.0-rc1`) becomes a pre-release.

### Signing and the marketplace

OpenIDEA's marketplace lists plugins through [l0ng-ai/openidea-plugins](https://github.com/l0ng-ai/openidea-plugins). Each version is a pull request with the URL and SHA-256 of a signed package. One-time set-up:

1. Create the publisher key and keep it private: `openidea-plugin keygen sj96.key`.
2. Store its contents in the repository secret `PLUGIN_SIGNING_KEY`.
3. Store a token of the publisher's GitHub account (classic, scope `public_repo`) in the secret `REGISTRY_TOKEN`.

With both secrets, every release tag signs the package and opens the registry pull request. The pull request follows the registry's conventions: it is titled `Add publisher sj96 with sj96.gauge <version>` the first time, `Add sj96.gauge <version>` for a new plugin and `Update sj96.gauge to <version>` for a new version; its text fills in the registry's pull request template (for a new plugin, what it does and why it asks for each capability; for an update, the release notes); and the registry's own `scripts/registry.py validate` runs before it is opened. Without `REGISTRY_TOKEN`, the release notes contain the `[[versions]]` entry to submit by hand (`node tools/registry-entry.js`). Without `PLUGIN_SIGNING_KEY`, the package is unsigned and cannot be listed.
