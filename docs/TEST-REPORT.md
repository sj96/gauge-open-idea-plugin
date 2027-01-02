# Test report

**✅ All passed** — 853/853 checks in 5 suites.

Plugin 0.9.4 · commit `9a1e1e6` + 196 uncommitted file(s) · 2027-01-02 15:09 UTC

| Suite | Passed | Failed | Time | What it is |
|---|---|---|---|---|
| ✅ [Unit tests](#unit-tests) | 191 | 0 | 20s | The plugin's logic against the SDK's mock host (`cargo test`). |
| ✅ [Integration tests](#integration-tests) | 40 | 0 | 612s | The packaged plugin installed in OpenIDEA's real backend (`integration/`). `tests/gauge.rs` runs real Gauge and judges the test tree against Gauge's json-report and html-report; `tests/maven.rs` runs real Maven and real Gauge on a project whose steps are partly in a dependency, and judges the plugin against `gauge validate`; `tests/languages.rs` does the same with the real JavaScript, TypeScript, Python, Ruby and Go runners on projects that get steps from a package, a shared folder, a linked file or another module; in the other files `gauge` is a stand-in script. |
| ✅ [Desktop: the plugin in OpenIDEA's window](#desktop-the-plugin-in-openideas-window) | 376 | 0 | 1776s | The real OpenIDEA application with the package installed in it, used step by step, a picture at each step (`integration/desktop/run.js`). Gauge is real: runs are checked against its json-report and html-report. |
| ✅ [Pages: preview and mind map](#pages-preview-and-mind-map) | 233 | 0 | 26s | The real pages in a browser, answered by the plugin's code (`tools/visual/run.js`). |
| ✅ [Pages: run configuration form](#pages-run-configuration-form) | 13 | 0 | 10s | The form of a Gauge run configuration (Edit Configurations), step by step in a browser (`tools/visual/options.js`). |

## Since the last report

Compared with commit `5f1a59f` (plugin 0.9.4). Source changed: 10 files changed, 203 insertions(+), 209 deletions(-).

**➕ New tests (13)**

- Desktop: the plugin in OpenIDEA's window — The plugin says where the source is and its tab opens within 10 s of the click
- Desktop: the plugin in OpenIDEA's window — The IDE has the caret in it within 30 s more
- Desktop: the plugin in OpenIDEA's window — within 3 s of the key (took 843 ms)
- Desktop: the plugin in OpenIDEA's window — one click: the dialog is there within 3 s (took 213 ms)
- Desktop: the plugin in OpenIDEA's window — `INFO` is green and `login` bold blue
- Desktop: the plugin in OpenIDEA's window — a colour of the 256 (208, an orange) is that colour
- Desktop: the plugin in OpenIDEA's window — a colour given by its own numbers is exactly that colour
- Desktop: the plugin in OpenIDEA's window — `ERR` stands on red
- Desktop: the plugin in OpenIDEA's window — the warning printed to stderr is yellow
- Desktop: the plugin in OpenIDEA's window — no colour code is shown as text
- Desktop: the plugin in OpenIDEA's window — what has no colour code has no colour: the lines Gauge prints (a scenario heading, a step) look as the plain line of the program does
- Desktop: the plugin in OpenIDEA's window — it is the output of one test (**Show all output** is offered)
- Desktop: the plugin in OpenIDEA's window — the line the step printed is there, as text

**➖ Tests removed (10)**

- Unit tests — Colours the log gauge prints and nothing else
- Desktop: the plugin in OpenIDEA's window — The specification heading has a colour of its own, in bold (the log was one colour from top to bottom)
- Desktop: the plugin in OpenIDEA's window — A scenario heading has another, in bold
- Desktop: the plugin in OpenIDEA's window — The step that failed and its error message are red
- Desktop: the plugin in OpenIDEA's window — The totals are red: a specification failed
- Desktop: the plugin in OpenIDEA's window — Steps, and what the runner prints, keep the colour of the console
- Desktop: the plugin in OpenIDEA's window — What failed is red here too (it was the colour of every other line); a step is not
- Desktop: the plugin in OpenIDEA's window — The source is shown within 10 s of the click
- Desktop: the plugin in OpenIDEA's window — within 3 s of the key (took 770 ms)
- Desktop: the plugin in OpenIDEA's window — one click: the dialog is there within 3 s (took 220 ms)

## Unit tests

The plugin's logic against the SDK's mock host (`cargo test`).

| Module | Passed | Failed |
|---|---|---|
| console | 6 | 0 |
| editor › actions | 5 | 0 |
| editor › completion | 4 | 0 |
| editor › diagnostics | 6 | 0 |
| editor › features | 5 | 0 |
| editor › index | 3 | 0 |
| editor › syntax | 6 | 0 |
| editor › table | 6 | 0 |
| gauge › format | 12 | 0 |
| gauge › impls | 9 | 0 |
| gauge › parse | 18 | 0 |
| gauge › props | 4 | 0 |
| gauge › step | 9 | 0 |
| gauge › text | 2 | 0 |
| jar | 3 | 0 |
| libs | 7 | 0 |
| paths | 2 | 0 |
| plugin | 46 | 0 |
| preview | 5 | 0 |
| project | 18 | 0 |
| run | 2 | 0 |
| runner | 7 | 0 |
| shown | 2 | 0 |

## Integration tests

The packaged plugin installed in OpenIDEA's real backend (`integration/`). `tests/gauge.rs` runs real Gauge and judges the test tree against Gauge's json-report and html-report; `tests/maven.rs` runs real Maven and real Gauge on a project whose steps are partly in a dependency, and judges the plugin against `gauge validate`; `tests/languages.rs` does the same with the real JavaScript, TypeScript, Python, Ruby and Go runners on projects that get steps from a package, a shared folder, a linked file or another module; in the other files `gauge` is a stand-in script.

**1 Package**

- ✅ The ide installs the package and lists it without warnings
- ✅ The installed package holds every file the manifest points to
- ✅ Every contribution of the manifest is registered

**2 Editor**

- ✅ Completion offers steps concepts and columns
- ✅ Hover definition markers and links
- ✅ Code is coloured with kinds the default schemes colour
- ✅ Format lays a specification out like gauge format
- ✅ Files open in the plugins languages
- ✅ Run buttons lenses and quick fixes
- ✅ Structure and folds
- ✅ Problems are reported like gauge validate
- ✅ Completion reaches the editor through the ides own request

**3 Tool windows and pages**

- ✅ The gauge tree lists specifications and scenarios
- ✅ The preview page gets the specification with its data
- ✅ Commands reveal the tool windows
- ✅ The mind map page gets every specification
- ✅ The preview tool window is idle without a specification

**4 Running**

- ✅ Run anything suggests and runs gauge lines
- ✅ A project that is not trusted runs nothing
- ✅ The gutter button runs the scenario under it
- ✅ The form of a run configuration turns arguments into fields and back
- ✅ The ide lists the run configurations of the project
- ✅ The selection of the project view runs as one run of the ide

**5 Over time**

- ✅ The preview tool window follows the focused editor
- ✅ A saved specification updates the tree and the pages
- ✅ Ai agents read the project over mcp
- ✅ The plugin stays within the ides limits

**gauge**

- ✅ A row chosen in the preview is the only row gauge runs
- ✅ A scenario with its own data table is one test for each row
- ✅ The test tree of a real run agrees with gauges reports
- ✅ One scenario run from the gutter is the only one gauge runs

**languages**

- ✅ Python steps of a shared folder
- ✅ Javascript steps of a package and of a shared folder
- ✅ Go steps of a package of another module
- ✅ Ruby steps of a file linked into the step folder
- ✅ Typescript steps of a shared folder

**maven**

- ✅ A gradle project gets the same from gradle
- ✅ Steps of a maven dependency are known from gauges runner
- ✅ The runner is asked in the background when a specification is opened
- ✅ The libraries are asked for when the ide starts and there with the first questions of the editor

## Desktop: the plugin in OpenIDEA's window

The real OpenIDEA application with the package installed in it, used step by step, a picture at each step (`integration/desktop/run.js`). Gauge is real: runs are checked against its json-report and html-report.

**D1 Install the plugin from disk**

- ✅ The IDE asks before installing: “Install Gauge <version>?”
- ✅ It lists running `gauge` as a permission
- ✅ It lists reading the project, the editor, events (also the actions of the IDE, for Reformat Code) and storage
- ✅ The consent lists running `mvn` as optional, and every optional permission is ticked
- ✅ The IDE reports “Installed Gauge <version>”
- ✅ No error is reported
- ✅ The plugin's tool windows appear: Gauge, Gauge Mind Map
- ✅ Gauge is listed with its version and the state Running
- ✅ Its id is sj96.gauge

Open the project, run **Install Plugin from Disk…** on the package folder (the folder dialog of the operating system is skipped: the action is given the folder).

![D1 Install the plugin from disk](desktop-ide/01-install-consent.png)

Allow the optional permissions (creating files; running `mvn` for Maven projects) and press **Install**.

![D1 Install the plugin from disk](desktop-ide/02-installed.png)

Open **Settings › Plugins › Installed**.

![D1 Install the plugin from disk](desktop-ide/03-settings-plugins.png)

**D2 Run right after installing**

- ✅ The plugin explains: reopen the project, then run again
- ✅ The IDE's internal error is not what the user reads

Open the **Gauge** tool window and press ▶ **Run all** without reopening the project.

![D2 Run right after installing](desktop-ide/04-run-before-reopen.png)

**D3 A specification in the editor**

- ✅ The file opens in the code editor (code is the default mode)
- ✅ The text has at least 4 different colours (headings, tags and keywords, parameters, values)
- ✅ The gutter has ▶ for the specification and for its 2 scenarios
- ✅ The steps this project implements have no marker in the gutter (there was one on every line, which said nothing); a marker is kept for a concept and for a step of a library
- ✅ Run and Debug are offered above headings, Run first
- ✅ `.spec` files carry the plugin's file icon (the Gauge mark) in the Project tree
- ✅ A tooltip names the implementation and its file
- ✅ It reads as a sentence, the step and then where it is implemented, and the file is a link to the code
- ✅ The data file opens in the editor, ready to edit
- ✅ It is the file of the project (its header row is name, tier, total)

Open `specs/orders/checkout.spec` from the Project tree.

![D3 A specification in the editor](desktop-ide/05-editor.png)

Rest the pointer on the step `* Apply the <tier> discount`.

![D3 A specification in the editor](desktop-ide/06-hover.png)

Hold **Ctrl** and click the file name in `table: customers.csv` (line 4 of the specification).

![D3 A specification in the editor](desktop-ide/07-ctrl-click-data-file.png)

**D4 Preview mode**

- ✅ The button of the preview shows its icon
- ✅ The preview opens beside the code, on the same file
- ✅ It shows the 2 scenarios of the file
- ✅ Parameters are replaced by the values of row 1 of customers.csv (An, gold, 1200)
- ✅ The preview moves to row 2
- ✅ The steps now read with the values of row 2 (Binh, silver, 480)
- ✅ Before: only the chosen row is shown (its values), not the table
- ✅ After: the table takes the place of the chosen row's values
- ✅ The chosen row (2, Binh) is the marked row of the table
- ✅ The preview fills a tab of its own, with a Code / Preview switch
- ✅ It shows the 2 scenarios
- ✅ The code editor is shown again, on the same file

Press **Gauge: Preview Specification** at the top right of the editor.

![D4 Preview mode](desktop-ide/08-preview-beside-code.png)

Press **›** (next row) in the row bar.

![D4 Preview mode](desktop-ide/09-preview-next-row.png)

Press **▸ All rows** in the row bar.

![D4 Preview mode](desktop-ide/10-preview-all-rows.png)

Right-click the editor tab and choose **Open With › Gauge Preview**.

![D4 Preview mode](desktop-ide/11-preview-own-tab.png)

Press **Code** in the preview's top bar.

![D4 Preview mode](desktop-ide/12-back-to-code.png)

**D5 The Gauge tool window**

- ✅ Specifications are grouped by folder: specs › account, admin, orders
- ✅ Each specification shows its heading; the file name is not said again where it is the heading's own words (*Checkout checkout.spec* was every row said twice)
- ✅ The buttons of the toolbar each say what they do, and no two have the same picture
- ✅ The two “Login” specifications are two rows, one under account and one under admin
- ✅ Specification rows carry the Gauge file icon
- ✅ The tool window's button in the side bar shows the Gauge mark
- ✅ It counts them: 4 specifications, 7 scenarios

Open the **Gauge** tool window.

![D5 The Gauge tool window](desktop-ide/13-gauge-tree.png)

**D6 Run with real Gauge**

- ✅ The IDE's Run tool window opens a tab “Gauge: Specifications”
- ✅ Gauge's json-report of this run exists: 11 scenario runs, 10 passed, 1 failed
- ✅ The test tree shows the same totals as the json-report
- ✅ Both “Login” specifications are in the tree, each named with its file
- ✅ Every specification of the json-report is a suite of the tree
- ✅ The specification with the failed scenario says so: *Refund 1 failed*
- ✅ A specification that passed has another picture than the one that failed
- ✅ The line under the tree sums the last run up in the tree's own count, scenarios: 1 failed, 6 passed of the 7
- ✅ Its output is the log Gauge printed, readable: the failed step and the error message
- ✅ No JSON events in the console
- ✅ The json-report names the same scenario as the failed one
- ✅ Each line Gauge printed is one line of the console: no empty line between them
- ✅ No line starts with indentation or holds a tab
- ✅ The steps are there as text: “* Refund "700"”
- ✅ Soft-Wrap switches the console from one long line to wrapped lines
- ✅ The toolbar has the IDE's Scroll to End switch
- ✅ The html-report was generated by the run
- ✅ The html-report lists the specifications the tree shows: Checkout, Refund, Login
- ✅ Its totals are the tree's: 11 scenarios, 10 passed, 1 failed
- ✅ Gauge ran exactly that scenario (json-report: 1 scenario, passed)
- ✅ The test tree shows it passed, and nothing else
- ✅ “Full refund” says **✓ Passed**
- ✅ “Refund more than was paid” says **✕ Failed** (from Run All; the run of the other scenario did not wipe it)
- ✅ Under its name: what Gauge said, the error and the step that failed
- ✅ The head of the preview sums it up: *Last run: 1 failed, 1 passed*
- ✅ The pane is narrow (300 px): the file, View and the run button are on one line, and the two choices of how steps read are behind the ⚙ button
- ✅ While Gauge runs it, the scenario says **Running…**
- ✅ Gauge ran that scenario, and it failed (json-report)
- ✅ When the run ends the preview says **✕ Failed** again, with the error; nothing says Running
- ✅ “Full refund” keeps its **✓ Passed**
- ✅ The preview marks the scenario the caret is in: “Refund more than was paid”
- ✅ Then “Full refund”

Press ▶ **Run All** in the Gauge tool window: `gauge run` executes the 4 specifications with the Java runner. Then **Show Passed** in the IDE's test tree.

![D6 Run with real Gauge](desktop-ide/14-run-all-real-gauge.png)

Look at the **Gauge** tool window after the run (before, it showed nothing of a run: which scenario failed was only in the Run tool window).

![D6 Run with real Gauge](desktop-ide/15-gauge-tree-after-run.png)

Select the failing test “Refund more than was paid” in the test tree.

![D6 Run with real Gauge](desktop-ide/16-failed-test-log.png)

Read the console of that test line by line, then press **Soft-Wrap** on the Run tool window's toolbar (the IDE's own switch; **Scroll to End** is beside it).

![D6 Run with real Gauge](desktop-ide/17-console-lines-and-wrap.png)

Open Gauge's own html-report of that run (`reports/html-report/index.html`) in a browser. (This picture is the report in Chromium, not the IDE's window.)

![D6 Run with real Gauge](desktop-ide/18-html-report.png)

Open `refund.spec` and press ▶ in the gutter at the scenario “Full refund”.

![D6 Run with real Gauge](desktop-ide/19-run-scenario.png)

Press **Gauge: Preview Specification**: the preview opens beside `refund.spec`, after the two runs above.

![D6 Run with real Gauge](desktop-ide/20-preview-last-run.png)

In the preview, press **▶ Run** of “Refund more than was paid”.

![D6 Run with real Gauge](desktop-ide/21-preview-run-from-preview.png)

Click in the code on `* Refund "700"` (the second scenario), then on `* Refund "500"` (the first).

![D6 Run with real Gauge](desktop-ide/22-preview-follows-caret.png)

**D7 Run or debug what is selected in the Project view**

- ✅ Both are selected
- ✅ The menu offers **Run Gauge Specifications** and **Debug Gauge Specifications**, directly (not in a submenu)
- ✅ Gauge ran exactly the selection
- ✅ One run in the IDE's Run tool window, with both specifications in its test tree
- ✅ The tree's totals are the json-report's
- ✅ The run has a tab of its own, named after the file: “Gauge: refund.spec”
- ✅ It is no longer the shared name “Gauge: Specifications” (the IDE gave the finished, unpinned tab to the new run)
- ✅ Gauge ran that file only (json-report)
- ✅ The tab is named after the folder: “Gauge: specs/account”
- ✅ Gauge ran that folder only (json-report)

In the Project view click `checkout.spec`, Ctrl+click the folder `account`, then right-click the selection.

![D7 Run or debug what is selected in the Project view](desktop-ide/23-project-view-menu.png)

Choose **Run Gauge Specifications**.

![D7 Run or debug what is selected in the Project view](desktop-ide/24-run-selection.png)

Right-click `refund.spec` alone › **Run Gauge Specifications**.

![D7 Run or debug what is selected in the Project view](desktop-ide/25-run-tab-named-after-file.png)

Right-click the folder `account` › **Run Gauge Specifications**.

![D7 Run or debug what is selected in the Project view](desktop-ide/26-run-tab-named-after-folder.png)

**D8 Run options in Edit Configurations**

- ✅ The IDE's Run/Debug Configurations dialog lists Gauge's configurations
- ✅ The plugin's form is inside it, showing the command the configuration executes
- ✅ The form is short: environments, tags, parallel
- ✅ After typing (the command line wraps to one more line) “More options” is still in view, not cut off
- ✅ The environments and tags of the project are offered
- ✅ Typing the tag puts `--tags smoke` on the command line
- ✅ The IDE saved the configuration with the new arguments (.openidea/run.toml)
- ✅ Gauge ran only the scenarios tagged smoke (json-report: 5 runs, all passed)
- ✅ The test tree shows the same: 5 passed, none failing
- ✅ The file's own configuration runs with the options just saved (`--tags smoke`): only “Member discount”, once for each row
- ✅ Its tab is “Gauge: checkout.spec”

Run **Edit Configurations…** and select “Gauge: Specifications”; in the Gauge form type `smoke` in **Tags**.

![D8 Run options in Edit Configurations](desktop-ide/27-edit-configurations-form.png)

Press **OK**, then ▶ **Run All** in the Gauge tool window again.

![D8 Run options in Edit Configurations](desktop-ide/28-run-with-edited-configuration.png)

Right-click `checkout.spec` › **Run Gauge Specifications**.

![D8 Run options in Edit Configurations](desktop-ide/29-run-file-with-edited-options.png)

**D9 The mind map, and its export as an image**

- ✅ The map draws the 4 specifications
- ✅ It reads one way, left to right: project, then specifications, then scenarios
- ✅ It counts the scenarios shown (7 of 7)
- ✅ The tool window's button in the side bar shows its icon
- ✅ Five themes are offered
- ✅ The map changes colours (the IDE itself stays as it was)
- ✅ The theme chosen is still on (the plugin keeps it in its storage)
- ✅ Two kinds of image are offered: PNG and SVG
- ✅ The IDE's save dialog wrote the file
- ✅ It is a PNG image
- ✅ It holds the whole map at twice the screen's density
- ✅ The map says where the image was saved

Turn **Settings › Plugins › Gauge › Enable mind map** on (it is off as installed) and open the **Gauge Mind Map** tool window.

![D9 The mind map, and its export as an image](desktop-ide/30-mind-map.png)

Press **Theme ▾** on the map's toolbar and choose **Night**.

![D9 The mind map, and its export as an image](desktop-ide/31-mind-map-theme.png)

Close the tool window and open it again.

![D9 The mind map, and its export as an image](desktop-ide/32-mind-map-theme-kept.png)

Press **Export ▾** on the map's toolbar.

![D9 The mind map, and its export as an image](desktop-ide/33-mind-map-export-menu.png)

Choose **PNG image**; in the save dialog of the operating system keep the proposed name and confirm (xdotool types the folder).

![D9 The mind map, and its export as an image](desktop-ide/34-mind-map-exported.png)

The exported file itself (`shop-mindmap.png`), as saved by the IDE.

![D9 The mind map, and its export as an image](desktop-ide/35-mind-map-image.png)

**D10 Completion while writing a step**

- ✅ The steps and concepts of the project that start with P are offered: “Put goods worth…”, “Pay the cart”, “Pay an order of…”

Put the caret after a step of `refund.spec`, start a new line with `* P` and press Ctrl+Space.

![D10 Completion while writing a step](desktop-ide/36-completion.png)

**D11 Steps implemented in a Maven dependency**

- ✅ Maven copied the project's dependencies for the runner, the step library among them
- ✅ `* Open the shop as "Binh"` (implemented in the library) has the marker “Implemented in a library”, with its method and jar
- ✅ Only `* Pay with a card`, which nobody implements, is underlined as a problem
- ✅ The tooltip says it is a step of a library, with the parameter as the library names it (`<user>`), not the value used here
- ✅ It names the method and the jar: `SharedSteps.open`
- ✅ It names the source file Maven unpacked
- ✅ The steps of the library are offered, marked “Library”: “Open the shop as <user>” (the library's own parameter name), “Shut the shop”
- ✅ Among them “Close the shop”, which no specification uses yet
- ✅ The source of the library opens: `SharedSteps.java`, which is not a file of this project's sources
- ✅ The caret is on the implementation: `@Step("Open the shop as <user>")`
- ✅ The scenario passes: its steps from the library ran
- ✅ The test tree shows the scenario “Buying” of “Shop”
- ✅ Gauge wrote its report for this run

Open the Maven project `maven-shop` (its `pom.xml` depends on `shared-steps`, a jar with steps), then `specs/wishlist.spec`. Wait for the plugin: it runs `mvn`, reads the steps in the jars and asks Gauge's runner by itself.

![D11 Steps implemented in a Maven dependency](desktop-ide/37-maven-library-steps.png)

Rest the pointer on `* Open the shop as "Binh"`.

![D11 Steps implemented in a Maven dependency](desktop-ide/38-maven-library-hover.png)

Start a new step with `* shop` and press Ctrl+Space.

![D11 Steps implemented in a Maven dependency](desktop-ide/39-maven-library-completion.png)

Hold **Ctrl** and click the step `* Open the shop as "Binh"`.

![D11 Steps implemented in a Maven dependency](desktop-ide/40-maven-library-source.png)

Open the project again, right-click `specs/shop.spec` in the Project view and choose **Run Gauge Specifications**.

![D11 Steps implemented in a Maven dependency](desktop-ide/41-maven-run.png)

**D12 Steps from outside the step files, in every runner's language**

- ✅ The step has the marker “Implemented in a library”, with where it comes from
- ✅ Only `* Pay with a card` is underlined as a problem (its only implementation is in a file that is merely loaded, or it has none)
- ✅ The tooltip reads the step as its author wrote it (`<user>`) and names its source file
- ✅ Its source opens: `index.js`
- ✅ The caret is on the implementation: `step("Open the shop as <user>"`
- ✅ The plugin says where the source is and its tab opens within 10 s of the click
- ✅ The IDE has the caret in it within 30 s more
- ✅ The step has the marker “Implemented in a library”, with where it comes from
- ✅ Only `* Pay with a card` is underlined as a problem (its only implementation is in a file that is merely loaded, or it has none)
- ✅ The tooltip reads the step as its author wrote it (`<user>`) and names its source file
- ✅ Its source opens: `ShopSteps.ts`
- ✅ The caret is on the implementation: `@Step("Open the shop as <user>")`
- ✅ The plugin says where the source is and its tab opens within 10 s of the click
- ✅ The IDE has the caret in it within 30 s more
- ✅ The step has the marker “Implemented in a library”, with where it comes from
- ✅ Only `* Pay with a card` is underlined as a problem (its only implementation is in a file that is merely loaded, or it has none)
- ✅ The tooltip reads the step as its author wrote it (`<user>`) and names its source file
- ✅ Its source opens: `shop_steps.py`
- ✅ The caret is on the implementation: `@step("Open the shop as <user>")`
- ✅ The plugin says where the source is and its tab opens within 10 s of the click
- ✅ The IDE has the caret in it within 30 s more
- ✅ The step has the marker “Implemented in a library”, with where it comes from
- ✅ Only `* Pay with a card` is underlined as a problem (its only implementation is in a file that is merely loaded, or it has none)
- ✅ The tooltip reads the step as its author wrote it (`<user>`) and names its source file
- ✅ Its source opens: `shop_steps.rb`
- ✅ The caret is on the implementation: `step 'Open the shop as <user>'`
- ✅ The plugin says where the source is and its tab opens within 10 s of the click
- ✅ The IDE has the caret in it within 30 s more
- ✅ The step has the marker “Implemented in a library”, with where it comes from
- ✅ Only `* Pay with a card` is underlined as a problem (its only implementation is in a file that is merely loaded, or it has none)
- ✅ The tooltip reads the step as its author wrote it (`<user>`) and names its source file
- ✅ Its source opens: `steps.go`
- ✅ The caret is on the implementation: `gauge.Step("Open the shop as <user>"`
- ✅ The plugin says where the source is and its tab opens within 10 s of the click
- ✅ The IDE has the caret in it within 30 s more

**JavaScript** — open the workspace `js-shop` (`STEP_IMPL_DIR = tests, node_modules/shared-steps, ../shared`), then `shop/specs/wishlist.spec`, and rest the pointer on `* Open the shop as "Binh"`.

![D12 Steps from outside the step files, in every runner's language](desktop-ide/42-js-library-steps.png)

**JavaScript** — hold **Ctrl** and click the step.

![D12 Steps from outside the step files, in every runner's language](desktop-ide/43-js-library-source.png)

**TypeScript** — open the workspace `ts-shop` (`STEP_IMPL_DIR = tests, ../shared`), then `shop/specs/wishlist.spec`, and rest the pointer on `* Open the shop as "Binh"`.

![D12 Steps from outside the step files, in every runner's language](desktop-ide/44-ts-library-steps.png)

**TypeScript** — hold **Ctrl** and click the step.

![D12 Steps from outside the step files, in every runner's language](desktop-ide/45-ts-library-source.png)

**Python** — open the workspace `python-shop` (`STEP_IMPL_DIR = step_impl, ../shared`), then `shop/specs/wishlist.spec`, and rest the pointer on `* Open the shop as "Binh"`.

![D12 Steps from outside the step files, in every runner's language](desktop-ide/46-python-library-steps.png)

**Python** — hold **Ctrl** and click the step.

![D12 Steps from outside the step files, in every runner's language](desktop-ide/47-python-library-source.png)

**Ruby** — open the workspace `ruby-shop` (`step_implementations/shop_steps.rb` is a link to `../../shared/shop_steps.rb`), then `shop/specs/wishlist.spec`, and rest the pointer on `* Open the shop as "Binh"`.

![D12 Steps from outside the step files, in every runner's language](desktop-ide/48-ruby-library-steps.png)

**Ruby** — hold **Ctrl** and click the step.

![D12 Steps from outside the step files, in every runner's language](desktop-ide/49-ruby-library-source.png)

**Go** — open the workspace `go-shop` (`stepImpl/steps.go` imports `example.com/shared/steplib`, which `go.mod` replaces by `../shared`), then `shop/specs/wishlist.spec`, and rest the pointer on `* Open the shop as "Binh"`.

![D12 Steps from outside the step files, in every runner's language](desktop-ide/50-go-library-steps.png)

**Go** — hold **Ctrl** and click the step.

![D12 Steps from outside the step files, in every runner's language](desktop-ide/51-go-library-source.png)

**D13 Vietnamese names typed with separate accent marks**

- ✅ The file keeps its separate marks: the editor shows the text as it is on disk
- ✅ The Gauge tree names the specification with composed letters
- ✅ The breadcrumb of the editor names the specification and the scenario with composed letters

Open the workspace `vi-shop`, whose `specs/pho-bien.spec` is written with separate accent marks; put the caret in the scenario *Chọn điểm đến*; show the Gauge tool window.

![D13 Vietnamese names typed with separate accent marks](desktop-ide/52-vietnamese-names.png)

**D14 Colours of specifications and concepts**

- ✅ the `=====` under the heading has the colour of the heading
- ✅ every step bullet has one colour, every quoted parameter another
- ✅ the whole step is the link, its parameters included
- ✅ the whole step is the link, not a word of the parameter
- ✅ the implementation of the step opens, at its line
- ✅ every concept heading has the same colour, the unused ones too
- ✅ one lens per concept, `Find usages`: who uses a concept is not read when the project is opened
- ✅ both specifications are listed with the line that uses it, found by the IDE's search
- ✅ the whole step is the link
- ✅ the parameter alone is the link: it leads to the heading that declares it
- ✅ the file has its colours
- ✅ the file has its colours

open `Error_Message.spec`: steps with quoted parameters, a `# heading` with `=====` under it

![D14 Colours of specifications and concepts](desktop-ide/53-colours-spec.png)

hold Ctrl with the pointer on the text of a step that has two parameters

![D14 Colours of specifications and concepts](desktop-ide/54-colours-ctrl-text.png)

the same with the pointer on a parameter

![D14 Colours of specifications and concepts](desktop-ide/55-colours-ctrl-param.png)

Ctrl+click on that parameter

![D14 Colours of specifications and concepts](desktop-ide/56-colours-ctrl-click.png)

open `homepage.cpt`: six concepts, two of them used by nothing

![D14 Colours of specifications and concepts](desktop-ide/57-colours-concept.png)

press the lens **Find usages** of the concept `tìm và mở ứng dụng Vé máy bay`, which two specifications use

![D14 Colours of specifications and concepts](desktop-ide/58-colours-concept-usages.png)

hold Ctrl on a step with five parameters

![D14 Colours of specifications and concepts](desktop-ide/59-colours-concept-ctrl.png)

hold Ctrl on `<tên ứng dụng>`, a parameter of the concept

![D14 Colours of specifications and concepts](desktop-ide/60-colours-concept-param.png)

a project of 1,286 specifications: open one as soon as the window is there

![D14 Colours of specifications and concepts](desktop-ide/61-colours-big-first.png)

leave the IDE alone for 6 minutes, then open another specification

![D14 Colours of specifications and concepts](desktop-ide/62-colours-big-idle.png)

**D15 A data table of a scenario**

- ✅ the name of the specification has another colour than the names of its scenarios, and each heading is one colour with its mark
- ✅ the head of the table has a colour of its own, not that of its rows
- ✅ `<name>` in a step is a parameter, in another colour than the text of the step
- ✅ nothing is underlined as a problem: `<name>` and `<words>` are columns of the table
- ✅ the caret goes to the column `name` of the scenario's table
- ✅ the scenario has a row bar of its own and its steps read with row 1: amy
- ✅ › moves it to row 2: zed
- ✅ the scenario without a table has no row bar and reads as written
- ✅ Gauge's json-report: *Greets by name* ran for rows 1, 2, 3 of its table, row 2 failed; *Greets one* ran once
- ✅ the test tree has one test for each of those runs, named with its row
- ✅ its totals are Gauge's: 3 passed, 1 failed
- ✅ it is the row of zed, with the message of the runner

open `greeting.spec`: the scenario *Greets by name* has a table of three rows under its heading

![D15 A data table of a scenario](desktop-ide/63-scenario-table-editor.png)

Ctrl+click on `<name>`

![D15 A data table of a scenario](desktop-ide/64-scenario-table-column.png)

press **Gauge: Preview Specification**, then **›** on the row bar of the scenario

![D15 A data table of a scenario](desktop-ide/65-scenario-table-preview.png)

▶ in the gutter of the specification: Gauge runs it

![D15 A data table of a scenario](desktop-ide/66-scenario-table-run.png)

choose the failed test

![D15 A data table of a scenario](desktop-ide/67-scenario-table-failed-row.png)

**D16 A new line under an indented table**

- ✅ There is one more line, right under the row
- ✅ It starts under the row (three spaces), ready for one more row
- ✅ Shift+Tab takes the indent back: the caret is at the start of the new, empty line
- ✅ The row above is untouched
- ✅ The step starts at the start of the line
- ✅ The line after the step starts at column 0
- ✅ A limit of the IDE, kept here to be noticed when it changes: Backspace joins the new line with the row, the caret is at the end of the row
- ✅ Backspace takes the indent back: the caret is at the start of the new, empty line
- ✅ The row above is untouched

open `typing.spec`, put the caret at the end of the last row of the table and press **Enter**

![D16 A new line under an indented table](desktop-ide/68-typing-enter.png)

press **Shift+Tab**, type a step (`* Sign out`) and press **Enter**

![D16 A new line under an indented table](desktop-ide/69-typing-shift-tab.png)

the same new line, and **Backspace** instead, with the IDE's settings as installed

![D16 A new line under an indented table](desktop-ide/70-typing-backspace-default.png)

set **Settings › Editor › General › Smart Keys › Unindent on Backspace** to **To nearest indent position** (written to the settings file here), the same new line, **Backspace**

![D16 A new line under an indented table](desktop-ide/71-typing-backspace-nearest.png)

**D17 The preview follows the typing**

- ✅ every word reaches the preview
- ✅ once the IDE hands the change over, the preview shows it within 100 ms: the new text comes with the word of the change (the page asked back for it before, one round more)
- ✅ in all, at most 1 s after the last key, the IDE's batching included (up to about 370 ms on an idle machine, more on a busy one; it was 520 to 950 ms before 0.9.2)

open `login.spec` with the preview beside it and type a word at the end of the last step; three times, each in a window of its own. Measured, ms after the last key: 328, 375, 202; of which the IDE took 307, 360, 185 to hand the change over and the plugin 12, 9, 11 to show it

![D17 The preview follows the typing](desktop-ide/72-preview-follows-typing.png)

**D18 Dashes where a tear down was meant**

- ✅ the line of dashes is underlined as a warning
- ✅ no other line is
- ✅ the IDE offers *Make this line the tear down (___)*
- ✅ the line is `___`, as long as the dashes were
- ✅ nothing is underlined any more
- ✅ the preview shows *Sign out* in the tear down, not in the scenario

open `dashes.spec`, whose last scenario ends with `---` and one more step

![D18 Dashes where a tear down was meant](desktop-ide/73-dashes-warning.png)

put the caret on the line and press **Alt+Enter**

![D18 Dashes where a tear down was meant](desktop-ide/74-dashes-quick-fix.png)

choose it, then open the preview

![D18 Dashes where a tear down was meant](desktop-ide/75-dashes-fixed.png)

**D19 The popup of a cell in the table of a step**

- ✅ a popup says what is wrong with `<col>`
- ✅ the popup is at the line of that cell (at most 12 px from it), not at the text of the step three lines above
- ✅ the popup is still there when the pointer is in it
- ✅ *More actions…* opens the list of actions

open `demo.spec`: a step with a table whose row is `|<column1>|<col>|`; rest the pointer on `<col>`, which no column of the data table is named

![D19 The popup of a cell in the table of a step](desktop-ide/76-table-hover-popup.png)

move the pointer from the cell into the popup and press **More actions…**

![D19 The popup of a cell in the table of a step](desktop-ide/77-table-hover-actions.png)

**D20 A table of one to five rows from a few keys**

- ✅ the list offers `table1` to `table5` beside `table`
- ✅ a table of a heading, its rule and three rows is in the file
- ✅ what was typed went into the two headings and the first cell

in an empty line of `rows.spec`, type `table`

![D20 A table of one to five rows from a few keys](desktop-ide/78-table-snippets-list.png)

type `3`, press **Enter**; then type `name`, **Tab**, `age`, **Tab**, `amy`

![D20 A table of one to five rows from a few keys](desktop-ide/79-table-snippets-three-rows.png)

**D21 Reformat Code**

- ✅ the file was not formatted before
- ✅ Reformat Code formats it as `gauge format` writes it: the table lined up and indented, one space after each `*`
- ✅ within 3 s of the key (took 843 ms)
- ✅ the formatted text keeps its colours (scenario heading and parameters)
- ✅ the concept is formatted the same way
- ✅ the file is what `gauge format` writes
- ✅ Reformat Code formats the file the same way

open `format.spec` (a table that is not lined up, steps with uneven spaces), click in the text and press **Ctrl+Alt+L**, with the IDE's settings as they are after installing (no formatter chosen in Settings)

![D21 Reformat Code](desktop-ide/80-reformat-not-chosen.png)

open the concept file `format.cpt` (no space after `#`, uneven spaces after `*`) and press **Ctrl+Alt+L**

![D21 Reformat Code](desktop-ide/81-reformat-concept.png)

open `format2.spec` (the same unformatted text) and press **Ctrl+Alt+Shift+F**, the plugin's own *Gauge: Format Specification*

![D21 Reformat Code](desktop-ide/82-format-own-shortcut.png)

choose **Gauge** for `gauge` in *Settings › Editor › Code Style › Formatter › Plugin Formatters* (written to the settings file here), open the unformatted file again and press **Ctrl+Alt+L**

![D21 Reformat Code](desktop-ide/83-reformat-chosen.png)

**D25 Settings: Gauge's home and the mind map**

- ✅ Gauge finds no plugins: its default home has none
- ✅ The mind map is off as installed: the page says so and where to turn it on, with a button **Open Settings…**; nothing is drawn
- ✅ The Gauge tool window has no Mind Map button
- ✅ The IDE's Settings window opens at Plugins › Gauge › General
- ✅ Each box says what it does in the user's words: *Read steps from libraries* (it was *Ask the runner for the steps of libraries*), with a line under it
- ✅ The page has a button to the colours of the editor, **Syntax Colours…**: they were only in the editor's right-click menu
- ✅ The page is short, what is set most first: Gauge home, Enable mind map
- ✅ The box was not ticked as installed, and is ticked now
- ✅ Without a restart the map draws the 4 specifications
- ✅ The Gauge tool window has its Mind Map button
- ✅ The dialog has two columns: the elements on the left; on the right the colour of the chosen one, and the preview under it
- ✅ The scheme on top is Auto, which follows the IDE's theme (Light now); Light and Dark can be fixed instead
- ✅ The 10 elements of a file are listed; none has a colour of its own
- ✅ The first one is chosen: the box **Use the IDE's colour** is ticked and says which colour of the IDE that is (Keyword); its colour cannot be changed until the box is unticked. (The box read *Inherit values from: Keyword*.)
- ✅ A click in the preview chooses that element (Text parameter)
- ✅ Unticking Inherit opens the colour, starting from the IDE's own
- ✅ The preview shows the new colour at once; the other elements keep theirs
- ✅ The list marks the element that has a colour of its own
- ✅ It says the colour is saved as soon as it is chosen, and when a file that is open shows it: at the next change in that file, or when it is opened again
- ✅ The dialog has a **Done** button to leave by (there was none: only the ✕ of the title bar)
- ✅ The dialog closes
- ✅ Before, the heading of the specification had the colour of the IDE's scheme
- ✅ Now it has the colour given in the dialog; the scenario heading and the parameter are as before
- ✅ The colour was kept: Specification heading is #d00000 when the dialog opens again
- ✅ A colour is for one scheme: with Dark the heading still inherits the IDE's, the preview is the dark editor, and the dialog says the editor always uses Dark
- ✅ Back on Auto the colours of the IDE's theme (Light) are shown again
- ✅ After the reset every element inherits again and the preview has the IDE's colours
- ✅ The heading has the IDE's colour again
- ✅ In the light IDE the heading kept the IDE's light colour (the colour was for Dark only)
- ✅ In the dark IDE the heading has the colour given for Dark, by itself
- ✅ The other parts have the colours of the IDE's dark scheme, not the light ones
- ✅ What tells the plugin the theme is a page that shows nothing and lets every click through; the dialog of the colours is not open
- ✅ Gauge lists the plugins of that home, the Java runner among them
- ✅ The run finds the Java runner too: Gauge's json-report has 10 passed, 1 failed, and the test tree says the same
- ✅ The IDE's own GAUGE_HOME is used: Gauge lists its plugins
- ✅ The run starts and passes as before (a second GAUGE_HOME would have stopped it): 10 passed, 1 failed

With nothing set, run **Gauge: Show Version**.

![D25 Settings: Gauge's home and the mind map](desktop-ide/84-settings-no-home.png)

Still with nothing set, open the **Gauge Mind Map** tool window.

![D25 Settings: Gauge's home and the mind map](desktop-ide/85-settings-mind-map-off.png)

Press **Open Settings…** on that page and tick **Enable mind map**.

![D25 Settings: Gauge's home and the mind map](desktop-ide/86-settings-mind-map-box.png)

Press **OK**.

![D25 Settings: Gauge's home and the mind map](desktop-ide/87-settings-mind-map-on.png)

Right-click in `login.spec` › **Gauge** › **Syntax Colours…**.

![D25 Settings: Gauge's home and the mind map](desktop-ide/88-colours-dialog.png)

Click `"1200"` in the preview; then choose **Specification heading**, untick **Inherit** and give the foreground `#D00000`.

![D25 Settings: Gauge's home and the mind map](desktop-ide/89-colours-dialog-chosen.png)

Read the line at the bottom of the dialog.

![D25 Settings: Gauge's home and the mind map](desktop-ide/90-colours-foot.png)

Press **Done**.

![D25 Settings: Gauge's home and the mind map](desktop-ide/91-colours-done.png)

Close the dialog and go on writing in `login.spec` (a space is typed).

![D25 Settings: Gauge's home and the mind map](desktop-ide/92-colours-editor.png)

Run **Gauge: Syntax Colours…** from Find Action; choose the scheme **Dark**, then **Auto** again; press **Reset all to the IDE's colours**.

![D25 Settings: Gauge's home and the mind map](desktop-ide/93-colours-dialog-reset.png)

Close the dialog and write on in `login.spec`.

![D25 Settings: Gauge's home and the mind map](desktop-ide/94-colours-editor-reset.png)

In the dialog give **Specification heading** `#00C000` for the scheme **Dark**, leave the scheme on **Auto**; then start the IDE with its dark theme and open `login.spec`. No page of the plugin is opened.

![D25 Settings: Gauge's home and the mind map](desktop-ide/95-colours-dark-ide.png)

Set **Settings › Plugins › Gauge › Gauge home (GAUGE_HOME)** to the folder that has the plugins, run **Gauge: Show Version**, then ▶ **Run All**.

![D25 Settings: Gauge's home and the mind map](desktop-ide/96-settings-home.png)

The same project in an IDE started with `GAUGE_HOME` in its environment, the setting naming another folder (one without plugins): **Gauge: Show Version**, then ▶ **Run All**.

![D25 Settings: Gauge's home and the mind map](desktop-ide/97-settings-home-of-the-ide.png)

**D26 Edit Table: a table as a grid**

- ✅ above the table there is the line **Edit Table**, seen without doing anything (as *Debug  Run* above a scenario)
- ✅ nothing is reported about the table: no underline, no popup, and the file keeps its mark of no problems
- ✅ one click: the dialog is there within 3 s (took 213 ms)
- ✅ the dialog *Edit Table* opens with the table as a grid: the names of the columns, then the rows
- ✅ it says which table it is and how large; each column and each row has its own handle (a menu), and there is a + for one more column and one more row
- ✅ no stray word: the dialog had the text `null` above the grid
- ✅ Tab from the last cell goes on in a new row
- ✅ while the new column has no name, the dialog says so and Apply is off
- ✅ the grid holds what was typed, and Apply is on
- ✅ the handle of a column is the menu of that column: insert left or right, move, delete
- ✅ a row deleted from its handle is gone, and Undo brings it back
- ✅ the dialog closes
- ✅ the table in the file is the grid, lined up as `gauge format` writes it; the rest of the file is as it was
- ✅ the list of the caret offers *Edit Table…*
- ✅ Find Action lists *Gauge: Edit Table…*
- ✅ the menu of the editor has *Edit Table…* under **Gauge**
- ✅ the dialog opens on the table as it is now (3 columns, 3 rows)
- ✅ what was typed is not thrown away without a question: the dialog stays and asks
- ✅ the dialog closes and the file is not changed
- ✅ the dialog is there again with what was typed, not closed with the change lost
- ✅ it asks whether to discard the changes, with *Keep editing* and *Discard*
- ✅ the change is written to the file and the dialog stays closed

open `greetings.spec`, whose data table has 2 columns and 2 rows, and rest the pointer on the table

![D26 Edit Table: a table as a grid](desktop-ide/98-table-edit-lens.png)

click **Edit Table**

![D26 Edit Table: a table as a grid](desktop-ide/99-table-edit-dialog.png)

in the grid: change `Hi` to `Good morning, bo`; press **Tab** in the last cell and type a third row (`chi`, `Xin chào`); open the handle **⋮** of the column `words`, choose **Insert column right** and name the new column `lang`; type `vi` in its last row; delete row 1 from its handle, then press **Undo**

![D26 Edit Table: a table as a grid](desktop-ide/100-table-edit-grid.png)

press **Apply**

![D26 Edit Table: a table as a grid](desktop-ide/101-table-edit-applied.png)

put the caret in the table and press **Alt+Enter**

![D26 Edit Table: a table as a grid](desktop-ide/102-table-edit-alt-enter.png)

press **Ctrl+Shift+A** (Find Action) and type `Edit Table`

![D26 Edit Table: a table as a grid](desktop-ide/103-table-edit-find-action.png)

right-click in the table and open **Gauge**

![D26 Edit Table: a table as a grid](desktop-ide/104-table-edit-menu.png)

choose **Edit Table…**; type in a cell, then press **Cancel**

![D26 Edit Table: a table as a grid](desktop-ide/105-table-edit-cancel.png)

press **Discard**

![D26 Edit Table: a table as a grid](desktop-ide/106-table-edit-discard.png)

click **Edit Table** again, type `anna` over `amy`, then press the **✕** of the dialog's title bar

![D26 Edit Table: a table as a grid](desktop-ide/107-table-edit-cross.png)

press **Keep editing**, then **Apply**

![D26 Edit Table: a table as a grid](desktop-ide/108-table-edit-cross-applied.png)

**D27 Special parameters: the file a step takes**

- ✅ after each step that takes a file, what the file holds: the size of the table, the lines of the text, *file not found*, *Gauge cannot read it*
- ✅ in the gutter of each of those lines a button that says what it does, and one on the first line of the table of the last step
- ✅ above the first step only the words that belong there: *Edit users.csv* of that step, and the table of the last step named by its step. (Five words stood in one line, in the order of the alphabet: Create members.csv, Edit uneven.csv, Edit users.csv, Open mail.txt, which was whose was a guess.)
- ✅ above a heading **Run** stands before **Debug** (it was Debug, then Run)
- ✅ *file not found* is in the colour of an error, not grey like the sizes
- ✅ no marker in the gutter of the steps this project implements: one on every line said nothing
- ✅ the two steps Gauge would refuse are marked as errors, the two others are not
- ✅ the popup has Gauge's sentence and the file as the project names it (`data/members.csv`), not its path on this machine, which filled two lines
- ✅ the sentence is there once (it was in the popup twice, one above the other)
- ✅ the popup says which row of the file does not fit
- ✅ one click opens the file as a grid: the dialog names the file and says it is a CSV file
- ✅ the grid holds what was typed
- ✅ the file is written as Gauge reads it: a value with a comma is quoted
- ✅ the text after the step says the new size
- ✅ the first thing offered is *Create members.csv…*
- ✅ the dialog opens on an empty table and says the file is made on Apply; its main button reads *Create file*
- ✅ the button is off until the column has a name, and on after
- ✅ the file is there with what was typed
- ✅ the step is not an error any more, without a key pressed in the specification; its button in the gutter reads *Edit Table: members.csv* and its line the size
- ✅ the dialog says why Gauge does not read the file, and shows the missing value as an empty cell
- ✅ the file fits now, no step of the specification is an error, and the line does not warn any more
- ✅ the text file opens in an editor

open `greetings.spec`, whose steps take `users.csv`, `mail.txt`, `members.csv` (not there) and `uneven.csv` (a row with a value too few); its last step has a table of its own

![D27 Special parameters: the file a step takes](desktop-ide/109-data-lines.png)

rest the pointer on `<table:members.csv>`

![D27 Special parameters: the file a step takes](desktop-ide/110-data-missing.png)

rest the pointer on `<table:uneven.csv>`

![D27 Special parameters: the file a step takes](desktop-ide/111-data-uneven.png)

click **Edit users.csv** above the steps; change `Hi` to `Good morning, bo`, press **Tab** and type a third row

![D27 Special parameters: the file a step takes](desktop-ide/112-data-grid.png)

press **Apply**

![D27 Special parameters: the file a step takes](desktop-ide/113-data-applied.png)

put the caret in `<table:members.csv>`, which is marked as an error, and press **Alt+Enter**

![D27 Special parameters: the file a step takes](desktop-ide/114-data-alt-enter.png)

click the button **Create members.csv** in the gutter of that step; name the column `name`, press **+ Add row** and type `dung`

![D27 Special parameters: the file a step takes](desktop-ide/115-data-create.png)

press **Create file**

![D27 Special parameters: the file a step takes](desktop-ide/116-data-created.png)

click the table button in the gutter of the fourth step (tooltip **Edit Table: uneven.csv**), the other way in; type `Hi` in the empty cell of row 2

![D27 Special parameters: the file a step takes](desktop-ide/117-data-refused.png)

press **Apply**, then click **Open mail.txt** above the steps

![D27 Special parameters: the file a step takes](desktop-ide/118-data-mended.png)

**D31 Data files: nothing happens without a word**

- ✅ the IDE says why the grid does not open: the file has more rows than a grid holds (2000)
- ✅ the notice has a button that opens the file as text: *Open big.csv*
- ✅ no empty dialog was opened
- ✅ the file opens in an editor tab
- ✅ the file on disk has the change: Gauge reads it at the next run
- ✅ the tab of `users.csv` shows the file as it now is
- ✅ and has nothing unsaved (the change sat there as an unsaved edit, with no word about it)

click the table button in the gutter of the step that takes `big.csv` (3,000 rows)

![D31 Data files: nothing happens without a word](desktop-ide/119-data-big-said.png)

press **Open big.csv** in the notice

![D31 Data files: nothing happens without a word](desktop-ide/120-data-big-opened.png)

open `data/users.csv` in a tab, go back to the specification, click the table button of its step, change `Hi` to `Good morning` and press **Apply**

![D31 Data files: nothing happens without a word](desktop-ide/121-data-apply-open-tab.png)

**D32 A step nobody implements yet: choose where to create it, and land in the code**

- ✅ the three new steps are underlined
- ✅ the list of the caret offers *Create step implementation for 'Send the receipt to "an@shop.vn"'*
- ✅ a list asks where the step is created, as the Gauge plugin of IntelliJ does: **Create new file** first, then the file of the project that has steps, by name with its path
- ✅ the list is headed *Choose implementation file* and says which step it is about
- ✅ the code opens: `Steps.java` is the tab in front (before, nothing opened)
- ✅ the caret is in the new method: its body is selected, so typing replaces *Not implemented*
- ✅ the file on disk has the new method, in the class, after the methods that were there; nothing else changed
- ✅ the step is not underlined any more; the two others still are
- ✅ no question is asked: the file is made at once beside the file that has the steps, `src/test/java/shop/StepImplementation.java`
- ✅ the file is made with what Gauge needs to find steps in it: the package of the folder, the import, a class; and the step in it
- ✅ it opens, the body of the method selected
- ✅ `* Print the receipt` is not underlined any more
- ✅ the file used last is the first file of the list (steps of one feature are written one after another): Create new file, StepImplementation.java, Steps.java
- ✅ nothing is written and no file opens: the list was only a question

open `receipts.spec`, whose last three steps nobody implements; put the caret on `* Send the receipt to "an@shop.vn"`, press **Alt+Enter** and choose **Create step implementation for …**

![D32 A step nobody implements yet: choose where to create it, and land in the code](desktop-ide/122-create-step-where.png)

choose **Steps.java** (↓, Enter)

![D32 A step nobody implements yet: choose where to create it, and land in the code](desktop-ide/123-create-step-code.png)

go back to `receipts.spec`; nothing is typed

![D32 A step nobody implements yet: choose where to create it, and land in the code](desktop-ide/124-create-step-known.png)

on `* Print the receipt`: **Alt+Enter**, **Create step implementation for …**, then **Enter** on **Create new file** (the first line)

![D32 A step nobody implements yet: choose where to create it, and land in the code](desktop-ide/125-create-step-new-file-code.png)

back in the specification, ask the same for `* Archive the receipt`

![D32 A step nobody implements yet: choose where to create it, and land in the code](desktop-ide/126-create-step-last-used.png)

press **Escape** on the list

![D32 A step nobody implements yet: choose where to create it, and land in the code](desktop-ide/127-create-step-cancel.png)

**D33 Wide and long data in the preview**

- ✅ the chosen row is one line under the bar, cut where the pane ends
- ✅ a long value in a step is cut with …
- ✅ the whole value is in its tooltip
- ✅ the words of a step are not squeezed by its label into a letter a line
- ✅ the value is shown whole, in the step
- ✅ the row opens as a list: its 12 columns, a line each, the names in one column
- ✅ a long value is whole, on as many lines as it takes, inside the pane
- ✅ the specification is still in sight below the list
- ✅ no column is wider than 300 px: a long value is cut with …
- ✅ the whole value is in the cell's tooltip

open `wide.spec` (its table is `orders_wide.csv`: 8 rows × 12 columns, addresses and messages a sentence long) and press **Preview** in the editor's toolbar

![D33 Wide and long data in the preview](desktop-ide/128-wide-preview.png)

click the value that was cut

![D33 Wide and long data in the preview](desktop-ide/129-wide-value-whole.png)

click the row under the bar

![D33 Wide and long data in the preview](desktop-ide/130-wide-row-as-list.png)

click the row again (one line), then **▸ All**

![D33 Wide and long data in the preview](desktop-ide/131-wide-table.png)

**D34 The colours a program prints**

- ✅ `INFO` is green and `login` bold blue
- ✅ a colour of the 256 (208, an orange) is that colour
- ✅ a colour given by its own numbers is exactly that colour
- ✅ `ERR` stands on red
- ✅ the warning printed to stderr is yellow
- ✅ no colour code is shown as text
- ✅ what has no colour code has no colour: the lines Gauge prints (a scenario heading, a step) look as the plain line of the program does
- ✅ it is the output of one test (**Show all output** is offered)
- ✅ the line the step printed is there, as text
- ✅ no colour code is shown as text

a step of the project prints `INFO` in green, `login` in bold blue, a word in a colour of the 256 and one in a colour of its own (`38;2;255;0;128`), `ERR` on red, and a yellow warning to stderr; press **▶ Run** in the Gauge tool window and read the log

![D34 The colours a program prints](desktop-ide/132-ansi-whole-log.png)

select the test “Full refund” in the test tree: the console shows the output of that scenario alone (as text: the IDE gives a plugin the lines without their colour codes; **Show all output** has the colours)

![D34 The colours a program prints](desktop-ide/133-ansi-one-test.png)

**D28 A large Maven project: the steps of its dependencies**

- ✅ Maven copied the project's dependencies, the step library among them
- ✅ `* Open the shop as "Binh"` (implemented in the library) has the marker “Implemented in a library”, with its method and jar
- ✅ Only `* Pay with a card`, which nobody implements, is underlined as a problem
- ✅ Gauge's daemon was not started for the large project

Open the Maven project `maven-large` (10,400 specifications; its `pom.xml` depends on `shared-steps`), then `specs/wishlist.spec`, and wait.

![D28 A large Maven project: the steps of its dependencies](desktop-ide/134-maven-large-library-steps.png)

**D29 A Maven build of several modules: the steps of another module**

- ✅ `* Greet the module as "Binh"` (written in the module `steps`) has the marker “Implemented in a library”, naming the module
- ✅ Only `* Pay with a card`, which nobody implements, is underlined as a problem
- ✅ The plugin says that Maven could not prepare the jars, with Maven's own error and what to check
- ✅ The tooltip names the step as written (`<who>`) and its source file in the module
- ✅ Ctrl+click opens `ModuleSteps.java`

Open the build `maven-modules`, then `tests/specs/wishlist.spec`, and wait.

![D29 A Maven build of several modules: the steps of another module](desktop-ide/135-maven-modules-steps.png)

Rest the pointer on `* Greet the module as "Binh"`, then Ctrl+click it.

![D29 A Maven build of several modules: the steps of another module](desktop-ide/136-maven-modules-source.png)

**D30 A dependency added to the build: its steps are there without a restart**

- ✅ The step of the library is underlined: nobody implements it yet
- ✅ The editor shows the parent `pom.xml` without the dependency `shared-steps`
- ✅ Maven's list of the dependencies, written for the plugin, does not name it
- ✅ Maven copied the library for the plugin, although its scope is `provided`
- ✅ `* Open the shop as "Chi"` is no longer underlined, and nothing was typed or clicked
- ✅ The editor shows the dependency `shared-steps` with `<scope>provided</scope>` in the parent `pom.xml`
- ✅ Maven's list of the dependencies, written for the plugin, names it
- ✅ The plugin has Maven copy the dependencies again and reads them again
- ✅ The step is underlined again
- ✅ The editor shows the parent `pom.xml` without the dependency `shared-steps`
- ✅ Maven's list of the dependencies, written for the plugin, does not name it

Open the build `maven-deps`, then `tests/specs/wishlist.spec` and, once the project is read, `later.spec`. No pom names the step library yet.

![D30 A dependency added to the build: its steps are there without a restart](desktop-ide/137-deps-before.png)

Open the parent `pom.xml`: what the build depends on before the change.

![D30 A dependency added to the build: its steps are there without a restart](desktop-ide/138-deps-pom-before.png)

Add the library to the **parent** `pom.xml` with `<scope>provided</scope>` and save. Do nothing else.

![D30 A dependency added to the build: its steps are there without a restart](desktop-ide/139-deps-added.png)

Open the parent `pom.xml`: the dependency that was added.

![D30 A dependency added to the build: its steps are there without a restart](desktop-ide/140-deps-pom-added.png)

Run **Reload All Maven Projects** (Find Action).

![D30 A dependency added to the build: its steps are there without a restart](desktop-ide/141-deps-reload.png)

Take the library out of the parent `pom.xml` again and save.

![D30 A dependency added to the build: its steps are there without a restart](desktop-ide/142-deps-removed.png)

Open the parent `pom.xml`: the dependency is gone.

![D30 A dependency added to the build: its steps are there without a restart](desktop-ide/143-deps-pom-removed.png)

**D23 The preview in a zoomed IDE**

- ✅ the page is as large as its frame
- ✅ the page still fills its frame
- ✅ the page fills the frame, which is larger now

open a specification and its preview at 100 %

![D23 The preview in a zoomed IDE](desktop-ide/144-zoom-100.png)

set the IDE zoom to 110 % (written to the settings file here), start the IDE and open the preview again

![D23 The preview in a zoomed IDE](desktop-ide/145-zoom-110.png)

with the preview open, zoom the IDE out twice (Alt+Shift+-)

![D23 The preview in a zoomed IDE](desktop-ide/146-zoom-changed.png)

**D22 A project of 20,000 specifications**

- ✅ the IDE did not stop the plugin: no notification says crashed, exceeded its budget or disabled
- ✅ the tool window counts all 20502 specifications, which is more than the 10,000 files the IDE gives for one pattern
- ✅ before, the tree shows the folders and no specification: a project this large is sent folder by folder
- ✅ the folder then shows its specifications (the tree draws the rows in view), within 5 s
- ✅ its 4 scenarios are shown under it, and the plugin is still running
- ✅ it has its colours, and the plugin is still running
- ✅ its step that nobody wrote is underlined without a key being pressed, and the steps the project implements are not
- ✅ no daemon of Gauge runs for this project: its steps are read from the source files
- ✅ the map is drawn within a minute, by folder, and the plugin is still running
- ✅ all 20502 specifications are there within a minute, from the cache of the session before, and the plugin runs

open a project of 20502 specifications in 50 folders (names `TC_00000.spec` to `TC_20499.spec`) and open the **Gauge** tool window; wait for the plugin to read the project (5 s here)

![D22 A project of 20,000 specifications](desktop-ide/147-huge-project.png)

in the Gauge tool window, open the folder `module-07` (double click)

![D22 A project of 20,000 specifications](desktop-ide/148-huge-project-folder.png)

open the first specification of the folder (double click)

![D22 A project of 20,000 specifications](desktop-ide/149-huge-project-spec.png)

open one of the specifications

![D22 A project of 20,000 specifications](desktop-ide/150-huge-project-file.png)

open the **Gauge Mind Map** tool window

![D22 A project of 20,000 specifications](desktop-ide/151-huge-project-map.png)

close the IDE, start it again on the same project and open the Gauge tool window (2 s here until the count is whole)

![D22 A project of 20,000 specifications](desktop-ide/152-huge-project-again.png)

**D24 A project of 2,500 specifications**

- ✅ the IDE did not stop the plugin: no notification says crashed, exceeded its budget or disabled
- ✅ the tool window counts all 2502 specifications
- ✅ before, the tree shows the folders and no specification: a project this large is sent folder by folder
- ✅ the folder then shows its specifications (the tree draws the rows in view), within 5 s
- ✅ its 4 scenarios are shown under it, and the plugin is still running
- ✅ it has its colours, and the plugin is still running
- ✅ its step that nobody wrote is underlined without a key being pressed, and the steps the project implements are not
- ✅ the map is drawn within a minute, by folder, and the plugin is still running
- ✅ all 2502 specifications are there within a minute, from the cache of the session before, and the plugin runs

open a project of 2502 specifications in 50 folders (names `TC_00000.spec` to `TC_02499.spec`) and open the **Gauge** tool window; wait for the plugin to read the project (5 s here)

![D24 A project of 2,500 specifications](desktop-ide/153-mid-project.png)

in the Gauge tool window, open the folder `module-07` (double click)

![D24 A project of 2,500 specifications](desktop-ide/154-mid-project-folder.png)

open the first specification of the folder (double click)

![D24 A project of 2,500 specifications](desktop-ide/155-mid-project-spec.png)

open one of the specifications

![D24 A project of 2,500 specifications](desktop-ide/156-mid-project-file.png)

open the **Gauge Mind Map** tool window

![D24 A project of 2,500 specifications](desktop-ide/157-mid-project-map.png)

close the IDE, start it again on the same project and open the Gauge tool window (2 s here until the count is whole)

![D24 A project of 2,500 specifications](desktop-ide/158-mid-project-again.png)

## Pages: preview and mind map

The real pages in a browser, answered by the plugin's code (`tools/visual/run.js`).

**C1 Mở spec: mặc định là code**

- ✅ Custom editor `preview` có `priority = "option"`: OpenIDEA không dùng nó khi mở file, file mở bằng text editor (code)
- ✅ Không còn khai báo nào `priority = "default"` giành file `.spec`
- ✅ Nút **Gauge: Preview Specification** nằm trên thanh tab của editor khi file là spec
- ✅ Có phím tắt Ctrl+Alt+P cho lệnh preview

**C2 Từ code sang preview: preview nằm bên cạnh code**

- ✅ Preview hiện đúng spec đang được focus
- ✅ Step đã điền dữ liệu dòng 1
- ✅ Không có công tắc Code/Preview thừa (code đang nằm ngay bên cạnh)
- ✅ Thanh công cụ không bị tràn ở bề rộng 440px
- ✅ Không có lỗi script

**C3 Preview đi theo file đang sửa**

- ✅ Preview chuyển sang `login.spec`
- ✅ Preview giữ nguyên `login.spec`, không báo lỗi
- ✅ Plugin mở lại `login.spec` trong editor code
- ✅ Preview hiện giá trị mới
- ✅ Preview của cửa sổ này giữ nguyên `login.spec`
- ✅ Preview hướng dẫn mở một file `.spec`, không báo lỗi

**C4 Preview riêng một tab và quay lại code**

- ✅ Thanh trên cùng có công tắc `Code | Preview`, Preview đang bật
- ✅ Không có lỗi script
- ✅ Plugin mở `checkout.spec` trong text editor (`open_editor_as_text`)

**P1 Mở spec data-driven và đọc step với dữ liệu thật**

- ✅ Thanh dòng hiện 'Row 1 / 12' và tóm tắt dòng
- ✅ Context step đã điền email của dòng 1
- ✅ Step trong scenario đã điền hạng và tên của dòng 1
- ✅ Thanh dòng chỉ một dòng; nguồn và kích thước bảng (12 dòng × 5 cột) nằm trong chú thích của dòng đang chọn
- ✅ Chỉ hiện dòng đang chọn (bản ghi); bảng đầy đủ không hiện cùng lúc
- ✅ Không có lỗi script

**P2 Chuyển qua lại giữa các dòng dữ liệu**

- ✅ Đang ở dòng 3
- ✅ Step dùng dữ liệu dòng 3 (Chi Lê, member, Huế)
- ✅ Bản ghi trên thanh dòng là dòng 3 (Chi Lê)
- ✅ Thanh dòng vẫn nằm trong khung nhìn sau khi cuộn
- ✅ Chuyển sang dòng 4 (Dũng Phạm) mà không phải cuộn lên
- ✅ Vị trí cuộn được giữ nguyên (scenario cuối vẫn trong khung)
- ✅ Mở bảng thì bản ghi biến mất: chỉ còn bảng, dòng 4 đang chọn được tô
- ✅ Bấm dòng 7 → Khánh Bùi
- ✅ Gõ 12 → Quỳnh Mai (dòng cuối), nút ▶ bị khoá
- ✅ Dòng 12 tự cuộn vào khung của bảng
- ✅ Khung bảng hiện đúng 5 dòng, các dòng còn lại cuộn trong bảng
- ✅ Kéo sang phải: cột rộng thêm 90px, ô dữ liệu rộng theo
- ✅ Kéo sang trái: cột hẹp hơn cả nội dung (50px), chữ bị cắt bằng …
- ✅ Chọn dòng khác (trang vẽ lại) thì cột vẫn giữ độ rộng
- ✅ Bấm đúp vào mép: cột về độ rộng theo nội dung

**P3 Tìm một dòng theo giá trị**

- ✅ Còn 4 dòng hạng gold
- ✅ Chọn đúng dòng 4 của file (Dũng Phạm), không phải dòng 2
- ✅ Giá trị trống được ghi rõ là 'empty', không biến mất

**P4 Đối chiếu giá trị với tham số gốc**

- ✅ Cột nguồn được tô sáng (trong bảng và trên thanh dòng)
- ✅ Tooltip ghi tên tham số
- ✅ Step hiện lại tên tham số

**P5 Xem concept chạy những step nào với dữ liệu này**

- ✅ Step con nhận đối số của step gọi: tổng tiền rỗng, Cần Thơ, Giang Võ
- ✅ Step con chưa có implementation được đánh dấu

**P6 Xem dữ liệu của `<table:…>` và `<file:…>`, bảng trong step**

- ✅ Bảng phí hiện 4 dòng × 3 cột, có dữ liệu
- ✅ Nội dung file text hiện ngay dưới step
- ✅ Bảng phí được gập, nội dung file text vẫn hiện
- ✅ Ô `<name>`, `<city>`, `<tier>` trong bảng cũng được điền theo dòng đang chọn
- ✅ Ô `<file:invoice_note.txt>` trong bảng hiện nội dung file ngay dưới bảng

**P7 Phát hiện chỗ sai trước khi chạy**

- ✅ Có nhãn 'no column <voucher>'
- ✅ Tham số vẫn hiện nguyên tên, không bị điền bừa
- ✅ Step chưa có implementation được đánh dấu

**P8 Chạy đúng thứ đang xem, nhảy tới mã nguồn**

- ✅ Cạnh dòng dữ liệu chỉ có một nút chạy: dòng đang chọn (không còn nút All)
- ✅ Ba nút chạy nói bằng chữ nó chạy gì (trước đây là ba tam giác ▶ giống nhau)
- ✅ Ba nút chọn cách hiện tham số có nhãn đứng trước và tên nói rõ (trước đây: Both / Values / Parameters, không nhãn)
- ✅ Mở concept là một ô đánh dấu, không phải nút tam giác cạnh nút chạy
- ✅ Danh sách lựa chọn sau nút ⚙ đóng lại bằng Escape
- ✅ ▶ ở thanh trên cùng chạy cả spec với mọi dòng (không có --table-rows)
- ✅ Plugin gọi `gauge run --table-rows 5` cho spec
- ✅ Lần chạy cả spec dùng configuration riêng của file: tab Run tên “Gauge: checkout.spec”
- ✅ Plugin chạy đúng scenario (dòng 24 của file) với dòng dữ liệu 5
- ✅ Mở spec tại dòng của scenario
- ✅ Mở file concept tại định nghĩa
- ✅ Mở file CSV
- ✅ Giữ Ctrl và bấm `<file:invoice_note.txt>` → mở đúng file đó để sửa

**P9 Preview theo kịp khi đang sửa spec**

- ✅ Preview hiện step mới, đã điền giá trị
- ✅ Vẫn ở dòng 5
- ✅ Step mới chưa có implementation nên được đánh dấu
- ✅ Tear down là một khối riêng có khung, nằm ngoài khối của scenario cuối
- ✅ Các step chạy trước mỗi scenario cũng là một khối riêng

**P10 Bảng dữ liệu riêng của scenario**

- ✅ Lúc mở chỉ thấy dòng đang chọn; mở bảng thì bản ghi nhường chỗ cho bảng
- ✅ Step của scenario dùng dòng 3: VIP50, 5000000, 50
- ✅ Scenario không có bảng giữ nguyên giá trị tĩnh
- ✅ Không có thanh dòng của spec (spec không có bảng)
- ✅ Không có lỗi script

**P11 Đọc dòng dữ liệu trong khung hẹp (440px)**

- ✅ Bản ghi của dòng hiện đủ 5 cột kèm giá trị
- ✅ Ô trống `cart_total` được ghi rõ là 'empty'
- ✅ Giá trị trong step mang tên tham số (`tier`)
- ✅ Giá trị trong step cùng màu với cột của nó trong bản ghi
- ✅ Thanh trên và thanh dòng không bị cắt
- ✅ Nút đổi dòng là ‹ ›, không dùng ▶ (dễ nhầm với nút chạy)
- ✅ Bảng thay cho bản ghi (không hiện cả hai)
- ✅ Bảng báo còn cột bị khuất bên phải
- ✅ Sau khi bấm, cột cuối `cart_total` nằm trong khung
- ✅ Cột số dòng vẫn đứng yên bên trái

**P12 Lọc rồi đi qua các dòng khớp**

- ✅ Cạnh mũi tên ghi 'filter: 4'
- ✅ Báo dòng 5 không khớp bộ lọc, kèm đường tới dòng khớp đầu tiên
- ✅ Ô lọc vẫn giữ con trỏ để gõ tiếp
- ✅ › từ dòng 5 tới dòng 7 (dòng gold kế tiếp), không phải dòng 6
- ✅ ‹ từ dòng 7 về dòng 4 (dòng gold trước đó)
- ✅ Step dùng dữ liệu dòng 4
- ✅ Không có lỗi script

**P30 Preview trong khung hẹp cạnh code**

- ✅ Tên file, nút View và nút chạy nằm trên một dòng
- ✅ Thanh trên cùng chỉ cao một dòng (trước: ba dòng)
- ✅ Hai lựa chọn cách hiện step không chiếm chỗ: nằm sau nút ⚙
- ✅ Chữ của step dùng gần hết bề rộng dòng (trước: mất một phần cho '→ impl :12' vô hình)
- ✅ Không có lỗi script
- ✅ Hiện 'Parameters show' với ba nút và ô 'Expand concepts'
- ✅ Ba nút nằm trọn trong khung, không bị cắt (trước: nút 'Name' bị cắt)
- ✅ Danh sách mở đè lên trang, không đẩy nội dung xuống
- ✅ Lựa chọn được giữ, danh sách đóng lại
- ✅ Đường tới dòng code của step hiện ra phía trên cuối dòng

**P31 Kết quả lần chạy hiện ngay trong preview**

- ✅ Không scenario nào ghi kết quả
- ✅ Scenario đầu ghi '✓ Passed'
- ✅ Scenario thứ hai ghi 'Running…'
- ✅ Đầu trang ghi 'Running…'
- ✅ Scenario thứ hai ghi '✕ Failed', khung viền đỏ
- ✅ Ngay dưới tên scenario là điều Gauge báo: step hỏng và thông báo lỗi
- ✅ Chỉ ba dòng đầu được hiện, kèm nút xem hết
- ✅ Đầu trang tóm tắt: 'Last run: 1 failed, 1 passed'
- ✅ Scenario đầu vẫn ghi '✓ Passed'
- ✅ Không có lỗi script
- ✅ Cả stack trace hiện ra

**P32 Preview đi theo con trỏ trong code**

- ✅ Trước đó scenario thứ hai nằm ngoài khung nhìn
- ✅ Scenario thứ hai được đánh dấu là scenario đang sửa
- ✅ Preview tự cuộn tới scenario đó
- ✅ Preview không giật về: chỗ người dùng cuộn tới được giữ
- ✅ Scenario đầu được đánh dấu, scenario thứ hai thôi
- ✅ Không có lỗi script

**P33 Bảng 12 cột, giá trị dài, trong khung hẹp**

- ✅ Phần đầu trang vẫn hai dòng mỏng: dòng dữ liệu nằm trên một dòng, cắt ở mép
- ✅ Chữ của step không bị nhãn ép thành mỗi dòng một chữ cái (trước: step có nhãn 'not implemented' cao hàng trăm px)
- ✅ Giá trị dài trong step được cắt bằng …
- ✅ Cả giá trị nằm trong chú thích của nó
- ✅ Không có lỗi script
- ✅ Giá trị hiện trọn vẹn
- ✅ Dòng mở thành danh sách: 12 cột, mỗi cột một dòng, tên thẳng một cột
- ✅ Giá trị dài xuống dòng, hiện trọn vẹn, không tràn khung
- ✅ Danh sách có chiều cao giới hạn và cuộn được: không che hết spec
- ✅ Danh sách vẫn mở và hiện dòng 2
- ✅ Dòng dữ liệu thu về một dòng
- ✅ Thấy trọn ít nhất 5 cột đầu (trước: cột địa chỉ và cột thông báo chiếm gần hết bề rộng)
- ✅ Không cột nào rộng quá 300 px; giá trị dài bị cắt bằng …
- ✅ Cả giá trị nằm trong chú thích của ô
- ✅ Không có lỗi script

**M1 Nhìn tổng quan dự án**

- ✅ 6 specification và 15 scenario của dự án mẫu
- ✅ Đúng 2 cấp node: 6 node spec, 15 node scenario
- ✅ Một chiều trái → phải: mọi spec nằm bên phải dự án, mọi scenario nằm bên phải spec của nó
- ✅ Chữ ở cỡ đọc được (tỉ lệ ≥ 0.85), không bị thu nhỏ tới mức khó đọc
- ✅ Có ghi chú nói bản đồ lớn hơn cửa sổ và cách xem hết
- ✅ Nút trên thanh công cụ đều có chữ: không còn nút chỉ có ký hiệu `#` hay `⟳`
- ✅ Không có lỗi script
- ✅ Toàn bộ mindmap nằm trong khung
- ✅ Mở ra là thấy cả bản đồ, không phải bấm Fit: không có ghi chú “lớn hơn cửa sổ”
- ✅ Bản đồ tự thu nhỏ cho vừa, chữ vẫn đọc được (70% ≤ tỉ lệ < 85%)

**M2 Tìm scenario theo tên**

- ✅ Còn 1 spec 'Hoàn tiền' với 3 scenario
- ✅ Phần khớp được tô đậm trong tên node
- ✅ Enter chọn kết quả đầu, Enter lần nữa sang kết quả kế
- ✅ Thanh chi tiết ghi file:dòng và tag của node đang chọn
- ✅ Mở refund.spec đúng dòng của scenario (dòng 8)

**M3 Lọc theo tag**

- ✅ Còn 6 scenario: 3 của spec Đăng nhập (tag ở cấp spec) + 3 scenario gắn smoke
- ✅ Scenario thừa hưởng tag từ spec có mặt
- ✅ Bất kỳ: smoke hoặc payment → 9 scenario
- ✅ Tất cả: smoke và payment → 1 scenario (Áp dụng ưu đãi…)
- ✅ Plugin gọi `gauge run --tags "smoke & payment"`

**M4 Chạy và thu gọn ngay trên mindmap**

- ✅ Chạy cả spec
- ✅ Chạy đúng scenario theo dòng
- ✅ Thu một spec: số node scenario giảm
- ✅ Thu hết: không còn node scenario, nút tròn ghi số scenario

**M6 Xuất mindmap ra ảnh**

- ✅ Có hai lựa chọn: PNG image, SVG image
- ✅ File đề xuất tên theo dự án: `project-mindmap.png`
- ✅ Là ảnh PNG thật
- ✅ Ảnh chứa toàn bộ bản đồ (lớn hơn khung nhìn 330px), nét gấp đôi màn hình
- ✅ Trang báo đã lưu ở đâu
- ✅ File SVG độc lập: không còn class/CSS của trang, có nền
- ✅ Đủ mọi node đang hiển thị, có tên spec
- ✅ Không kèm nút điều khiển (▶ chạy, nút thu gọn)
- ✅ Không có lỗi script

**M7 Đổi theme của mindmap**

- ✅ Có 5 theme, theme đang dùng (IDE theme) được đánh dấu ✓
- ✅ Mỗi spec một màu nhánh riêng (6 spec → 6 màu đường nối)
- ✅ Nền vẫn là nền của IDE
- ✅ Nền bản đồ đổi sang màu giấy; thanh công cụ vẫn theo IDE
- ✅ Nền trắng
- ✅ Nền bản đồ tối (IDE đang ở giao diện sáng)
- ✅ Ảnh xuất ra có nền của theme Night
- ✅ Không có lỗi script
- ✅ Theme Night được giữ lại (plugin lưu, trang không có bộ nhớ riêng)

**M5 Dự án lớn (120 spec, 480 scenario)**

- ✅ Đếm đủ 120 spec / 480 scenario
- ✅ Scenario được thu gọn sẵn để bản đồ không quá dày
- ✅ Còn vài spec khớp, scenario của chúng tự mở ra
- ✅ Chữ đọc được (tỉ lệ ≥ 0.85)
- ✅ Không có lỗi script

**M8 Dự án rất lớn (1284 spec, 7200 scenario, tên gõ kiểu macOS)**

- ✅ Đếm đủ 1284 spec / 7200 scenario
- ✅ Dưới dự án là một cấp thư mục, tên theo đường dẫn `cha/con` (bỏ `specs/` chung), mỗi thư mục ghi số spec (24)
- ✅ 43 thư mục → 43 đường nối từ dự án, không còn dải 1284 đường
- ✅ Chữ đọc được (tỉ lệ ≥ 0.85)
- ✅ Tên thư mục và dự án không có dấu rời
- ✅ Không có lỗi script
- ✅ `thanh-toan/pho-bien` mở ra 24 spec, scenario còn gập (nút ghi số scenario)
- ✅ Tên spec là chữ tiếng Việt dựng sẵn: 'Kiểm tra danh sách Phổ biến…', không có dấu rời
- ✅ Thư mục vừa bấm đứng yên tại chỗ, vẫn trong khung nhìn
- ✅ Thanh chi tiết ghi đường dẫn thư mục và số spec
- ✅ Plugin chạy đúng thư mục đó
- ✅ Chia thành 3 phần theo thứ tự: 1–100, 101–200, 201–276
- ✅ Trang chỉ vẽ phần quanh khung nhìn: dưới 400 node trên tổng 8484
- ✅ Vẽ lại trong dưới 2 giây
- ✅ Không có lỗi script
- ✅ Phần mới vào khung nhìn được vẽ ngay: có scenario trên màn hình
- ✅ Số node đang vẽ vẫn nhỏ
- ✅ Thu nhỏ hết mức (5%): hàng nghìn node là những ô nhỏ, không vẽ chữ (quá nhỏ để đọc)
- ✅ Bản đồ mở hết cao hơn khung nhìn kể cả ở 5%: trang nói rõ còn phần nằm ngoài
- ✅ Vẽ trong dưới 3 giây
- ✅ Tìm không dấu ra tên gõ kiểu macOS: còn 1 spec
- ✅ Ít kết quả: bỏ tầng thư mục, spec nối thẳng vào dự án
- ✅ Enter chọn spec đó, đưa vào giữa khung nhìn
- ✅ Chữ đúng dấu ở node và thanh chi tiết
- ✅ Vài trăm kết quả: vẫn theo thư mục `cha/con`, thư mục tự mở tới spec khớp
- ✅ Enter chọn một kết quả và đưa vào giữa khung nhìn; Enter nữa sang kết quả kế
- ✅ Không có lỗi script
- ✅ Thanh tag gọn một hàng: 12 tag dùng nhiều nhất để bấm nhanh
- ✅ Bấm vào ô là danh sách tag mở ra (200 dòng đầu, ghi còn bao nhiêu)
- ✅ Gõ là danh sách thu lại: TC-4321 đứng đầu
- ✅ Enter chọn tag: tag hiện trên thanh với dấu ×, ô gõ trống để chọn tiếp
- ✅ Bản đồ còn đúng 1 spec / 1 scenario có tag đó, mở sẵn
- ✅ Lọc xong trong dưới 1 giây
- ✅ Không có lỗi script
- ✅ Ảnh xuất ra có đủ node đang hiện (không chỉ phần đang vẽ), chữ đúng dấu

**M9 Dự án có hơn 100 tag**

- ✅ Thanh tag một hàng: ô `Choose among 110 tags…` và 12 tag dùng nhiều nhất
- ✅ Chưa chọn tag nào thì không có công tắc Any/All
- ✅ Danh sách đủ 110 tag mở ra ngay dưới ô, mỗi dòng ghi số scenario; bản đồ vẫn thấy phía sau
- ✅ Gõ không dấu vẫn ra: `nhóm-7` đứng đầu, rồi `nhóm-70`…`nhóm-79`
- ✅ ↓ rồi Enter chọn dòng thứ hai; danh sách vẫn mở, tay không rời bàn phím
- ✅ Hai tag đã chọn nằm trên thanh với dấu ×; có hai tag thì công tắc Any/All mới hiện
- ✅ Bản đồ lọc theo một trong hai tag; kết quả mở sẵn tới spec
- ✅ All: chỉ còn scenario có cả hai tag (ít hơn Any)
- ✅ × bỏ tag đó khỏi bộ lọc, các tag khác đứng yên
- ✅ Bấm tag ở thanh chi tiết của node thêm tag đó vào bộ lọc
- ✅ Không có lỗi script

**P13 Preview của spec có tên gõ kiểu macOS (dấu rời)**

- ✅ File trên đĩa dùng dấu rời (NFD)
- ✅ Preview hiện 'Kiểm tra danh sách Phổ biến Thanh toán 1' bằng chữ dựng sẵn, không còn dấu rời
- ✅ Không có lỗi script

## Pages: run configuration form

The form of a Gauge run configuration (Edit Configurations), step by step in a browser (`tools/visual/options.js`).

**options**

- ✅ Opens on the configuration's arguments
- ✅ Short: three options and “More options”, in under 240 px
- ✅ Typing keeps the focus and updates the command
- ✅ The IDE's configuration gets the arguments
- ✅ Environments in click order, parallel, retries
- ✅ …and the configuration has them
- ✅ Mistakes are explained and left out of the command
- ✅ The IDE is told what is wrong
- ✅ Fixed: nothing blocks the dialog
- ✅ Random order shows the seed field; other arguments are kept as typed
- ✅ Another configuration: its arguments become the fields
- ✅ Rerun failed has nothing to choose, and says why
- ✅ No script errors

---

Written by `node tools/test-report.js`. Pictures of OpenIDEA's window: `docs/desktop-ide/`. Pictures of the pages in a browser: `docs/evidence/`, `docs/run-options/`, `docs/desktop/`, `docs/editor/`.
