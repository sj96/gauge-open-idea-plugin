# Gauge for OpenIDEA

[Gauge](https://gauge.org) support for [OpenIDEA](https://openidea.sh): write, navigate, run and debug specifications without leaving the IDE.

[Tiếng Việt](README.vi.md)

![A specification in the editor](docs/desktop-ide/05-editor.png)

## Requirements

- OpenIDEA 0.1.57 or later (plugin API 1.20)
- The `gauge` command on your `PATH`

A Gauge project is any folder with a `manifest.json`. Open that folder in the IDE and the plugin is active.

## Features

### Editor

- **Syntax highlighting** for specifications (`.spec`, `.md` in the specs folder) and concepts (`.cpt`).
- **Completion** for steps, concepts, parameters, tags, data files and `env/*.properties` keys.
- **Diagnostics** that match `gauge validate`: syntax errors, unimplemented and duplicate steps, concept cycles, missing data files.
- **Navigation**: go to a step's implementation or concept, find usages, a gutter marker on a step that is a concept or comes from a library, hover that says where the step is implemented (the file is a link that opens the code at its line) or shows the first rows of a data file.
- **Refactoring**: rename a step everywhere it is used and defined, extract a concept from selected steps.
- **Quick fixes**: create a step implementation (Java, Kotlin, C#, JavaScript, TypeScript, Python, Ruby, Go) — a list asks where, *Create new file* or one of the files that have steps (the one used last first), and the code opens at the new method with its body selected — or a concept; turn a line of dashes (`---`) written where a tear down (`___`) was meant into the tear down. Gauge reads such a line as a comment without a word, so the editor warns on it.
- **Formatting** as `gauge format`, of specifications and concepts: the IDE's own *Reformat Code* (**Ctrl+Alt+L**, ⌘⌥L) with nothing to set up, or **Ctrl+Alt+Shift+F** (⌘⌥⇧F), or *Gauge › Format Specification* in the editor's menu. The whole file is formatted, also when text is selected. (For this the plugin asks for the permission to hear the IDE's actions; it listens for Reformat Code only.)
- **Edit Table**: a table is edited as a grid in a dialog instead of lining up `|` by hand. Click **Edit Table** above the table (for the table of a step the words stand above the first step of the scenario and name the step: **Edit table of “…”**), or the table button in the gutter at the first line of the table, or press **Alt+Enter** in the table, or right-click › *Gauge* › *Edit Table…*. Type in the cells (Tab: next cell, Enter: the cell below; from the last cell both go on in a new row), paste cells copied in a spreadsheet. Each row and each column has its own handle (⋮) with a menu to insert, duplicate, move and delete it (or right-click a cell); **+** adds a row under the grid or a column at its right; **Undo** (Ctrl+Z) takes back any number of steps. **Apply** (Ctrl+Enter) writes the table back lined up as `gauge format` does; **Cancel** leaves the file as it is, and asks first when something was changed.
- **Data files of a step** (`<table:users.csv>`, `<file:mail.txt>`): after the step the editor says what the file holds (`2 columns × 3 rows`, `14 lines`, `file not found`), and a button in the gutter of the step's line (**Edit Table: users.csv**, **Open mail.txt**, **Create members.csv**; for the first step of a scenario also as words above it) opens it: a CSV file as a grid in **Edit Table** (written back with the project's `csv_delimiter`, values quoted where Gauge needs it, the `#` comment lines at its top kept), a text file in an editor; a file that is not there is made from the same place or with **Alt+Enter** (*Create users.csv…*). Errors say what Gauge does not: where the file was looked for, or which row of the CSV file does not fit; they go away as soon as the file is right, without touching the specification. Paths are read as Gauge reads them: from `gauge_data_dir`, an absolute path as it is.
- **Nothing happens without a word**: a CSV file too large for the grid (more than 2,000 rows or 50 columns) or with a value over several lines is said in a notice with a button that opens the file as text; the ✕ of the Edit Table dialog does not lose what was typed (the dialog comes back and asks *Keep editing* or *Discard*); Apply always writes a CSV file to disk, and where that file has unsaved changes in a tab it says so instead.
- **Gauge tool window**: every specification by folder, with how it ended in the last run (passed, failed, *N failed*) and the totals under the tree; the toolbar runs all, runs in parallel streams, runs the failed scenarios again, validates.
- Structure view, folding and snippets; `table1` to `table5` write a table with one to five rows.

### Steps from libraries

Shared steps are asked for when the IDE starts, and are there with the first files you open. They are not reported as missing, they show the parameter names their author chose, and Ctrl/Cmd+click opens their source.

| Runner | Where shared steps are read from |
| --- | --- |
| Java, Kotlin | Jars of a Maven or Gradle project |
| JavaScript, TypeScript, Python | Every folder in `STEP_IMPL_DIR`, including `node_modules/<package>` and folders outside the project |
| Ruby | `step_implementations`, including linked files |
| Go | Packages the step files import: the module, `vendor/`, and modules replaced by a folder |
| C# | Sources of projects referenced with `ProjectReference` |

### Run and debug

- Run or debug a scenario, a specification, a folder or a selection from the gutter, the editor, the Project view or the **Gauge** tool window.
- Results appear in the IDE's test tree, with failures, locations and output. Rerun failed scenarios or repeat the last run.
- A data table of a specification, or of a single scenario (a table right under the scenario's heading), is one test for each row, named with the row.
- Run options (`--env`, `--tags`, `--parallel`, table rows, retries and more) are edited in a form in **Run › Edit Configurations…** and saved with the project.
- Commands for running by tag or environment, validating, opening the HTML report and installing missing plugins.

![A run in the test tree](docs/desktop-ide/14-run-all-real-gauge.png)

### Data-driven preview

Preview a specification with the values of a chosen data-table row filled into its steps. Step through rows, expand concepts, view inline tables and files, and run the specification for a single row.

Open it with **Gauge: Preview Specification** (`Ctrl+Alt+P` / `⌘⌥P`), or **Open With › Gauge Preview** for a full tab.

After a run, every scenario says how it ended (**✓ Passed**, **✕ Failed** with what Gauge said, **Running…** from the moment Run is pressed) and the head sums the last run up. Beside the code, the preview marks the scenario the caret is in and brings it into view. The head of the preview is two thin lines: the file, the run button and **⚙** (how steps read: values, parameters or both; concepts opened or not), then the chosen row of the table on one line.

Data that is wide or long stays readable: a value longer than 40 characters is cut in a step (click it to see the whole; it is in the tooltip too); click the chosen row to open it as a list of every column with each value whole; in **▸ All rows** a column is no wider than a short value and is cut with … (drag the edge of a heading for more).

**Colours in the Run console.** The log of a run is coloured so that the eye finds its way: a specification cyan and a scenario yellow, in bold; the bullet of a step blue and its values green, as in the editor, the steps of a concept dimmed; a failed step red, its message bold, its stack trace dimmed; in the totals each count by itself (passed green, failed red, skipped yellow, a count of none dimmed). The output of one test has the same colours. The colours are those of the IDE's colour scheme (*Console Colors*). What the step code prints in colour (ANSI codes: the 16 colours, the 256, RGB, backgrounds) keeps its colours in the log. The output of a single test (a test chosen in the tree) is text without those colours — the IDE hands a plugin the lines with the codes taken out — and shows the failure once, in red; **Show all output** has everything.

![The preview beside the code](docs/desktop-ide/08-preview-beside-code.png)

### Mind map

An overview of the project: specifications and their scenarios, searchable by name and filterable by tag. Run from any node, switch themes, and export the map as PNG or SVG. Large projects (more than 150 specifications) are shown by folder, and only the part in view is drawn.

![The mind map](docs/desktop-ide/26-mind-map.png)

### For AI agents

Read-only MCP tools: `gauge_list_specs`, `gauge_list_steps`, `gauge_validate`.

## Installation

From the marketplace: **Settings › Plugins › Available**, search for *Gauge*.

From source:

```sh
openidea-plugin link .
```

`dist/plugin.wasm` is committed, so no build is needed. See [Development](docs/DEVELOPMENT.md) to build it yourself.

## Permissions

| Permission | Used for |
| --- | --- |
| `project.read`, `editor.read`, `editor.write`, `events`, `storage` | Reading specifications and step files, editor features, the step index |
| `process:gauge` | Running, validating, formatting, asking the runner for its steps |
| `project.write` *(optional)* | Creating new specification and concept files |
| `process:mvn`, `process:gradle` *(optional)* | Preparing the class path of a Java project so that steps in its dependencies are found |

## Settings

**Settings › Plugins › Gauge** has two pages: General (Gauge home, the mind map, reading steps from libraries, lenses, formatting; a button **Syntax Colours…**) and Run Defaults (with parallel runs and retries).

**Syntax colours** are managed as in IntelliJ's colour scheme page, in a dialog of their own: the button **Syntax Colours…** of that settings page, or right-click in a specification or concept › **Gauge › Syntax Colours…** (or Find Action). On top the scheme: **Auto**, the default, follows the IDE's theme (its Light or Dark colours are used and shown); Light or Dark fixes one, whatever the IDE's theme; left, the elements of a file (headings, step bullet, parameters, tags, tables, comments); right, the colour of the chosen element; below, a preview where a click chooses an element. By default every element **inherits the colour of the IDE's editor scheme**; untick **Use the IDE's colour** to give it a foreground of its own (`#rrggbb`) for that scheme. Choices are saved as they are made, Reset goes back to the IDE's colours. With Auto the colours follow the IDE's theme by themselves, also in the files that are open: switch the IDE to dark and the colours given for Dark are used. Limits of the IDE: an open file shows a newly given colour from its next edit; an element with a colour in one scheme only is drawn, in the other, as the IDE's default scheme of that kind draws it; inherited colours are drawn in the preview as in the IDE's default light and dark schemes.

- **Gauge home (GAUGE_HOME)**: the folder where Gauge keeps its plugins and configuration, given to every `gauge` the plugin starts (runs, debug, validate, format, terminals, the runner asked for its steps). Empty: Gauge's default. Not used when the IDE was itself started with `GAUGE_HOME` (it allows no second one): that one counts. A run configuration changed in Run › Edit Configurations… keeps its own environment: add `GAUGE_HOME` there.
- **Enable mind map**: off as installed. (The tool window of the map has a button that opens this page.) Tick it to use the Gauge Mind Map: the map is drawn at once, no restart, and the Gauge tool window gets its Mind Map button. Off, the map is not made; its tool window says where to turn it on. (The IDE keeps the tool window's button in the side bar: a plugin cannot take it away.)

## Tests

[![Tests](https://github.com/sj96/gauge-open-idea-plugin/actions/workflows/test.yml/badge.svg)](https://github.com/sj96/gauge-open-idea-plugin/actions/workflows/test.yml)

Every change merged into the default branch runs the unit tests, a build of the component, the IDE's package check and the page suites on GitHub Actions. The integration and desktop suites need OpenIDEA built from source and real Gauge with its runners, so they are run before each release.

<!-- tests:start -->
Last full run: plugin 0.9.4, 2027-01-02 — **845/845 checks passed**.

| Suite | Checks | Result |
| --- | --- | --- |
| Unit tests | 192 | ✅ passed |
| Integration tests | 40 | ✅ passed |
| Desktop: the plugin in OpenIDEA's window | 367 | ✅ passed |
| Pages: preview and mind map | 233 | ✅ passed |
| Pages: run configuration form | 13 | ✅ passed |
<!-- tests:end -->

Details of every check, with screenshots from the IDE: [test report](docs/TEST-REPORT.md).

## Known limitations

- The steps of specifications are not indexed when a project is opened. Find usages asks the IDE's search (10,000 lines at most); there is no count of usages on a concept and no hint for a concept nothing uses.
- While the plugin reads a very large project (tens of thousands of specifications, for some seconds after it is opened), a file opened at that moment — also in another window — can stay without colours: the IDE waits 50 ms for a plugin's colours, once. Typing a character or reopening the tab brings them.
- The test tree is built from Gauge's console log, which carries no per-scenario durations.
- Only the *Gauge: …* run configurations the plugin provides report to the test tree; configurations added by hand run but show console output only.
- Run configurations are loaded only when `manifest.json` is at the root of the IDE project. A Gauge project in a subfolder gets every editor feature, but must be opened on its own to run from the IDE.
- Library steps: files outside the IDE project cannot be opened; Go modules in the module cache and steps in NuGet packages are not read; Java sources need a sources jar. C# support has not been verified against a real runner.
- The preview is available for `.spec` files and shows the first 500 rows of a table.
- Large projects (tested up to 100,000 specifications): the Gauge tool window shows such a project folder by folder (a folder's specifications are sent when it is opened, at most 5,000 of one folder), the mind map draws the first 3,000 specifications, the project is read by itself for five minutes at most (the rest when a file or folder is opened, or on Refresh), its catalog is cached in the plugin's own folder for the next start, and the runner of a project of more than 10,000 files is not asked for its steps (Gauge's daemon loads every specification); the steps of its Maven or Gradle dependencies are still read from the jars, and when the build tool cannot be run the plugin says so once, with the tool's own error and what to do. A dependency that is another Maven module of the same build is read from its sources in the IDE's project (no build needed), and a dependency of the type `test-jar` is read like a jar. Dependencies of every scope are read (`provided`, `runtime`, `system`, optional, of a profile; Gradle's `compileOnly` too). When a build file changes anywhere in the IDE's project (`pom.xml`, `*.gradle`, `*.gradle.kts`, `gradle.properties`, a version catalog; saved in the IDE or changed on disk), or the IDE reloads the Maven or Gradle build, the dependencies are copied and read again, and the steps of the files you work in are checked again without an edit: a step of a dependency just added loses its underline by itself. Of a specification the plugin keeps its heading, tags, number of scenarios and the steps it uses; its scenarios are read from the file when they are shown, and kept only for the first 3,000 specifications and for open files. The IDE gives a plugin 256 MiB: a million scenarios in 100,000 specifications take about 110 MiB of it; close to the limit, reading stops and the tool window says so. The IDE's own *plugin navigation* index stops at 20,000 files and says so in a notification; the plugin's navigation, usages and diagnostics do not depend on it.
- Backspace on a new, indented line (after Enter at the end of an indented table row) joins it with the row above instead of removing the indent. The keys of the editor are the IDE's: for a language without a mode of its own it takes the indent of the line above as the right one, and a plugin can turn that off only by giving up its colours. Press Shift+Tab, or set **Settings › Editor › General › Smart Keys › Unindent on Backspace** to **To nearest indent position**.

## Documentation

- [Development, testing and releasing](docs/DEVELOPMENT.md)
- [Test report](docs/TEST-REPORT.md) and [screenshots from the IDE](docs/desktop-ide/README.md)
- [Design notes](docs/ux/README.md)

## License

Apache-2.0. The Gauge logo is a trademark of its owners; see [`NOTICE`](NOTICE).
