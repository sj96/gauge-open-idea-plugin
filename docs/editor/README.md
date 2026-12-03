# Editor features and tool windows — review with evidence

Every picture here is drawn from **the plugin's real answers** (the same Rust code that is built into
`dist/plugin.wasm`, called through `examples/bridge.rs`). The drawing itself is a **stand-in, not
OpenIDEA**: colours are the host's Light / Islands Dark scheme values copied from its theme source,
and popups are laid out by `tools/visual/editor.html`. Nothing here was captured inside a real IDE.

Regenerate: `cargo build --example bridge && node tools/visual/features.js`.

## Why the code had no colour (fixed in 0.3.3)

The plugin did return tokens, but with kinds (`type`, `variable`, `operator`, `punctuation`,
`parameter`) that the default OpenIDEA schemes draw in **the same colour as plain text**. Only
strings and comments looked different. The kinds are now ones the schemes colour:

| Part of the file | Kind | Light | Dark |
|---|---|---|---|
| `# Specification` heading, `tags:`, `table:`, step bullet `*` | keyword | #0033b3 | #cf8e6d |
| `## Scenario` / concept heading | function | #00627a | #56a8f5 |
| `<parameter>`, dynamic table cell | property | #871094 | #c77dbb |
| `"static value"`, file name in `<file:…>` / `table:` | string | #067d17 | #6aab73 |
| Table header cell | attribute | #9e880d | #b3ae60 |
| Comment text | comment | #8c8c8c | #7a7e85 |

## Features reviewed

| # | Feature | Evidence | Result |
|---|---|---|---|
| 1 | Syntax colours (light / dark) | `1-spec-light.png`, `2-spec-dark.png`, `8-discount-dark.png`, `7-concept-file.png` | Fixed (see above) |
| 2 | Structure (outline) | right column of `1-spec-light.png` | OK: spec, scenarios, tags |
| 3 | Gutter run buttons, line markers, folds | `1-spec-light.png` | OK: ▶ on spec and scenarios, ⓘ implementation, ↗ concept |
| 4 | Problems | `1-spec-light.png` | OK: unresolved `<voucher>` (error), step without implementation (warning) |
| 5 | Completion of steps and concepts | `3-completion.png` | OK |
| 6 | Completion inside `<` (columns, `file:`, `table:`) | `4-completion-param.png` | OK |
| 7 | Hover on a concept step | `5-hover-concept.png` | OK: concept steps and location |
| 8 | Hover on `<table:…>` / `<file:…>` | `6-hover-table-file.png` | Fixed: showed an absolute path, now project-relative |
| 9 | Gauge tool window (tree) | `9-tool-windows.png` | OK: 6 specifications, 15 scenarios, tags |
| 10 | Test results | `9-tool-windows.png` | OK on a **sample** of `gauge run --machine-readable` output, not a real run |
| 11 | Quick fixes | `9-tool-windows.png` | OK: create step implementation / concept |
| 12 | Run Anything | `9-tool-windows.png` | OK |
| 13 | Format | `9-tool-windows.png` | Same layout as `gauge format` (blank line around tags and before a step's table, table aligned, existing blank lines kept). A file with errors is left untouched, as Gauge does |

## Still open

- **Run | Debug code lenses repeat the gutter ▶** on the same lines. Kept for now; can be removed if it is noise in the IDE.
- Hover text is Markdown; the stand-in prints it raw. How OpenIDEA renders it is not verified.
- Nothing here replaces a check inside an installed OpenIDEA.
