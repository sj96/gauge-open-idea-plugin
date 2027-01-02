# The plugin in OpenIDEA's window

**376/376 checks passed** — plugin 0.9.4, OpenIDEA 0.1.57 (debug build from source), 2027-01-02.

Every picture below is the window of the OpenIDEA desktop application itself, with the packaged plugin installed in it. Nothing is drawn or mocked up.

Gauge is real too: the `gauge` CLI (with its Java runner, html-report and json-report, installed by `integration/gauge/setup.sh`) runs the specifications of `integration/gauge/project`, and what the IDE shows of a run is checked against Gauge's own json-report and html-report.

Not real: the screen is a virtual one (1600×1000), and clicks and keys are sent through WebDriver (xdotool in the operating system's save dialog). The operating system's folder dialog of *Install Plugin from Disk…* is skipped: the IDE's action is given the folder. The picture of the html-report is the report opened in Chromium, not the IDE's window.

Written by `node integration/desktop/run.js`.

## D1 Install the plugin from disk

A user gets the package folder and installs it: the IDE must say what the plugin may do, install it, and show it running.

**Open the project, run **Install Plugin from Disk…** on the package folder (the folder dialog of the operating system is skipped: the action is given the folder).**

- ✅ The IDE asks before installing: “Install Gauge <version>?”
- ✅ It lists running `gauge` as a permission
- ✅ It lists reading the project, the editor, events (also the actions of the IDE, for Reformat Code) and storage

![Install the plugin from disk](01-install-consent.png)

**Allow the optional permissions (creating files; running `mvn` for Maven projects) and press **Install**.**

- ✅ The consent lists running `mvn` as optional, and every optional permission is ticked
- ✅ The IDE reports “Installed Gauge <version>”
- ✅ No error is reported
- ✅ The plugin's tool windows appear: Gauge, Gauge Mind Map

![Install the plugin from disk](02-installed.png)

**Open **Settings › Plugins › Installed**.**

- ✅ Gauge is listed with its version and the state Running
- ✅ Its id is sj96.gauge

![Install the plugin from disk](03-settings-plugins.png)

## D2 Run right after installing

The IDE reads a plugin's run configurations when it opens a project. Until then a run cannot start: the user must be told what to do, not shown an internal error.

**Open the **Gauge** tool window and press ▶ **Run all** without reopening the project.**

- ✅ The plugin explains: reopen the project, then run again
- ✅ The IDE's internal error is not what the user reads

![Run right after installing](04-run-before-reopen.png)

## D3 A specification in the editor

Opening a .spec file: colours tell headings, tags, parameters and tables apart; each scenario can be run from the gutter; each step shows whether it has an implementation.

**Open `specs/orders/checkout.spec` from the Project tree.**

- ✅ The file opens in the code editor (code is the default mode)
- ✅ The text has at least 4 different colours (headings, tags and keywords, parameters, values)
- ✅ The gutter has ▶ for the specification and for its 2 scenarios
- ✅ The steps this project implements have no marker in the gutter (there was one on every line, which said nothing); a marker is kept for a concept and for a step of a library
- ✅ Run and Debug are offered above headings, Run first
- ✅ `.spec` files carry the plugin's file icon (the Gauge mark) in the Project tree

![A specification in the editor](05-editor.png)

**Rest the pointer on the step `* Apply the <tier> discount`.**

- ✅ A tooltip names the implementation and its file
- ✅ It reads as a sentence, the step and then where it is implemented, and the file is a link to the code

![A specification in the editor](06-hover.png)

**Hold **Ctrl** and click the file name in `table: customers.csv` (line 4 of the specification).**

- ✅ The data file opens in the editor, ready to edit
- ✅ It is the file of the project (its header row is name, tier, total)

![A specification in the editor](07-ctrl-click-data-file.png)

## D4 Preview mode

The same file as its reader sees it: values of the data table filled in, a row to choose. Beside the code, or in a tab of its own with a switch back to the code.

**Press **Gauge: Preview Specification** at the top right of the editor.**

- ✅ The button of the preview shows its icon
- ✅ The preview opens beside the code, on the same file
- ✅ It shows the 2 scenarios of the file
- ✅ Parameters are replaced by the values of row 1 of customers.csv (An, gold, 1200)

![Preview mode](08-preview-beside-code.png)

**Press **›** (next row) in the row bar.**

- ✅ The preview moves to row 2
- ✅ The steps now read with the values of row 2 (Binh, silver, 480)

![Preview mode](09-preview-next-row.png)

**Press **▸ All rows** in the row bar.**

- ✅ Before: only the chosen row is shown (its values), not the table
- ✅ After: the table takes the place of the chosen row's values — never both
- ✅ The chosen row (2, Binh) is the marked row of the table

![Preview mode](10-preview-all-rows.png)

**Right-click the editor tab and choose **Open With › Gauge Preview**.**

- ✅ The preview fills a tab of its own, with a Code / Preview switch
- ✅ It shows the 2 scenarios

![Preview mode](11-preview-own-tab.png)

**Press **Code** in the preview's top bar.**

- ✅ The code editor is shown again, on the same file

![Preview mode](12-back-to-code.png)

## D5 The Gauge tool window

Every specification of the project, to browse and to run from. Two specifications of this project are both headed “Login” (specs/account and specs/admin): the tree must tell them apart.

**Open the **Gauge** tool window.**

- ✅ Specifications are grouped by folder: specs › account, admin, orders
- ✅ Each specification shows its heading; the file name is not said again where it is the heading's own words (*Checkout checkout.spec* was every row said twice)
- ✅ The buttons of the toolbar each say what they do, and no two have the same picture
- ✅ The two “Login” specifications are two rows, one under account and one under admin
- ✅ Specification rows carry the Gauge file icon
- ✅ The tool window's button in the side bar shows the Gauge mark
- ✅ It counts them: 4 specifications, 7 scenarios

![The Gauge tool window](13-gauge-tree.png)

## D6 Run with real Gauge

▶ runs the specifications with the real `gauge` CLI. The console shows the log as Gauge prints it for people (not JSON), the IDE's test tree is built from that log, and it must agree with what Gauge's own json-report and html-report say of the same run.

**Press ▶ **Run All** in the Gauge tool window: `gauge run` executes the 4 specifications with the Java runner. Then **Show Passed** in the IDE's test tree.**

- ✅ The IDE's Run tool window opens a tab “Gauge: Specifications”
- ✅ Gauge's json-report of this run exists: 11 scenario runs, 10 passed, 1 failed
- ✅ The test tree shows the same totals as the json-report
- ✅ Both “Login” specifications are in the tree, each named with its file
- ✅ Every specification of the json-report is a suite of the tree

![Run with real Gauge](14-run-all-real-gauge.png)

**Look at the **Gauge** tool window after the run (before, it showed nothing of a run: which scenario failed was only in the Run tool window).**

- ✅ The specification with the failed scenario says so: *Refund 1 failed*
- ✅ A specification that passed has another picture than the one that failed
- ✅ The line under the tree sums the last run up in the tree's own count, scenarios: 1 failed, 6 passed of the 7

![Run with real Gauge](15-gauge-tree-after-run.png)

**Select the failing test “Refund more than was paid” in the test tree.**

- ✅ Its output is the log Gauge printed, readable: the failed step and the error message
- ✅ No JSON events in the console
- ✅ The json-report names the same scenario as the failed one

![Run with real Gauge](16-failed-test-log.png)

**Read the console of that test line by line, then press **Soft-Wrap** on the Run tool window's toolbar (the IDE's own switch; **Scroll to End** is beside it).**

- ✅ Each line Gauge printed is one line of the console: no empty line between them
- ✅ No line starts with indentation or holds a tab
- ✅ The steps are there as text: “* Refund "700"”
- ✅ Soft-Wrap switches the console from one long line to wrapped lines
- ✅ The toolbar has the IDE's Scroll to End switch

![Run with real Gauge](17-console-lines-and-wrap.png)

**Open Gauge's own html-report of that run (`reports/html-report/index.html`) in a browser. (This picture is the report in Chromium, not the IDE's window.)**

- ✅ The html-report was generated by the run
- ✅ The html-report lists the specifications the tree shows: Checkout, Refund, Login
- ✅ Its totals are the tree's: 11 scenarios, 10 passed, 1 failed

![Run with real Gauge](18-html-report.png)

**Open `refund.spec` and press ▶ in the gutter at the scenario “Full refund”.**

- ✅ Gauge ran exactly that scenario (json-report: 1 scenario, passed)
- ✅ The test tree shows it passed, and nothing else

![Run with real Gauge](19-run-scenario.png)

**Press **Gauge: Preview Specification**: the preview opens beside `refund.spec`, after the two runs above.**

- ✅ “Full refund” says **✓ Passed**
- ✅ “Refund more than was paid” says **✕ Failed** (from Run All; the run of the other scenario did not wipe it)
- ✅ Under its name: what Gauge said, the error and the step that failed
- ✅ The head of the preview sums it up: *Last run: 1 failed, 1 passed*
- ✅ The pane is narrow (300 px): the file, View and the run button are on one line, and the two choices of how steps read are behind the ⚙ button

![Run with real Gauge](20-preview-last-run.png)

**In the preview, press **▶ Run** of “Refund more than was paid”.**

- ✅ While Gauge runs it, the scenario says **Running…**
- ✅ Gauge ran that scenario, and it failed (json-report)
- ✅ When the run ends the preview says **✕ Failed** again, with the error; nothing says Running
- ✅ “Full refund” keeps its **✓ Passed**

![Run with real Gauge](21-preview-run-from-preview.png)

**Click in the code on `* Refund "700"` (the second scenario), then on `* Refund "500"` (the first).**

- ✅ The preview marks the scenario the caret is in: “Refund more than was paid”
- ✅ Then “Full refund”

![Run with real Gauge](22-preview-follows-caret.png)

## D7 Run or debug what is selected in the Project view

Several files, or a folder: select them in the Project view as for any other IDE action, right-click, Run or Debug. One run of the IDE (its Run tool window, test tree, Rerun and Stop) for all of them.

**In the Project view click `checkout.spec`, Ctrl+click the folder `account`, then right-click the selection.**

- ✅ Both are selected
- ✅ The menu offers **Run Gauge Specifications** and **Debug Gauge Specifications**, directly (not in a submenu)

![Run or debug what is selected in the Project view](23-project-view-menu.png)

**Choose **Run Gauge Specifications**.**

- ✅ Gauge ran exactly the selection — the file and the folder's specification (json-report)
- ✅ One run in the IDE's Run tool window, with both specifications in its test tree
- ✅ The tree's totals are the json-report's

![Run or debug what is selected in the Project view](24-run-selection.png)

**Right-click `refund.spec` alone › **Run Gauge Specifications**.**

- ✅ The run has a tab of its own, named after the file: “Gauge: refund.spec”
- ✅ It is no longer the shared name “Gauge: Specifications” (the IDE gave the finished, unpinned tab to the new run)
- ✅ Gauge ran that file only (json-report)

![Run or debug what is selected in the Project view](25-run-tab-named-after-file.png)

**Right-click the folder `account` › **Run Gauge Specifications**.**

- ✅ The tab is named after the folder: “Gauge: specs/account”
- ✅ Gauge ran that folder only (json-report)

![Run or debug what is selected in the Project view](26-run-tab-named-after-folder.png)

## D8 Run options in Edit Configurations

The options of `gauge run` are the arguments of the IDE's run configuration: they are changed where the IDE keeps run configurations (Run › Edit Configurations…), in a form the plugin adds there — not in a window of the plugin's own.

**Run **Edit Configurations…** and select “Gauge: Specifications”; in the Gauge form type `smoke` in **Tags**.**

- ✅ The IDE's Run/Debug Configurations dialog lists Gauge's configurations
- ✅ The plugin's form is inside it, showing the command the configuration executes
- ✅ The form is short: environments, tags, parallel — the rest folded under “More options”
- ✅ After typing (the command line wraps to one more line) “More options” is still in view, not cut off
- ✅ The environments and tags of the project are offered
- ✅ Typing the tag puts `--tags smoke` on the command line

![Run options in Edit Configurations](27-edit-configurations-form.png)

**Press **OK**, then ▶ **Run All** in the Gauge tool window again.**

- ✅ The IDE saved the configuration with the new arguments (.openidea/run.toml)
- ✅ Gauge ran only the scenarios tagged smoke (json-report: 5 runs, all passed)
- ✅ The test tree shows the same: 5 passed, none failing

![Run options in Edit Configurations](28-run-with-edited-configuration.png)

**Right-click `checkout.spec` › **Run Gauge Specifications**.**

- ✅ The file's own configuration runs with the options just saved (`--tags smoke`): only “Member discount”, once for each row
- ✅ Its tab is “Gauge: checkout.spec”

![Run options in Edit Configurations](29-run-file-with-edited-options.png)

## D9 The mind map, and its export as an image

The whole project at a glance: specifications, their scenarios and tags. For a document or a chat the map is saved as an image: the whole map, not what happens to be in view.

**Turn **Settings › Plugins › Gauge › Enable mind map** on (it is off as installed) and open the **Gauge Mind Map** tool window.**

- ✅ The map draws the 4 specifications
- ✅ It reads one way, left to right: project, then specifications, then scenarios
- ✅ It counts the scenarios shown (7 of 7)
- ✅ The tool window's button in the side bar shows its icon

![The mind map, and its export as an image](30-mind-map.png)

**Press **Theme ▾** on the map's toolbar and choose **Night**.**

- ✅ Five themes are offered
- ✅ The map changes colours (the IDE itself stays as it was)

![The mind map, and its export as an image](31-mind-map-theme.png)

**Close the tool window and open it again.**

- ✅ The theme chosen is still on (the plugin keeps it in its storage)

![The mind map, and its export as an image](32-mind-map-theme-kept.png)

**Press **Export ▾** on the map's toolbar.**

- ✅ Two kinds of image are offered: PNG and SVG

![The mind map, and its export as an image](33-mind-map-export-menu.png)

**Choose **PNG image**; in the save dialog of the operating system keep the proposed name and confirm (xdotool types the folder).**

- ✅ The IDE's save dialog wrote the file
- ✅ It is a PNG image
- ✅ It holds the whole map at twice the screen's density
- ✅ The map says where the image was saved

![The mind map, and its export as an image](34-mind-map-exported.png)

**The exported file itself (`shop-mindmap.png`), as saved by the IDE.**


![The mind map, and its export as an image](35-mind-map-image.png)

## D10 Completion while writing a step

Typing a step offers the steps the project already has, so wording stays consistent.

**Put the caret after a step of `refund.spec`, start a new line with `* P` and press Ctrl+Space.**

- ✅ The steps and concepts of the project that start with P are offered: “Put goods worth…”, “Pay the cart”, “Pay an order of…”

![Completion while writing a step](36-completion.png)

## D11 Steps implemented in a Maven dependency

A team keeps shared steps in a library (a jar the project depends on). The sources of the project do not show them. The plugin reads them from the jars when it starts (and asks Gauge's runner), so those steps are not marked as missing, read as the library wrote them, open their source, are offered while typing, and run.

**Open the Maven project `maven-shop` (its `pom.xml` depends on `shared-steps`, a jar with steps), then `specs/wishlist.spec`. Wait for the plugin: it runs `mvn`, reads the steps in the jars and asks Gauge's runner by itself.**

- ✅ Maven copied the project's dependencies for the runner, the step library among them
- ✅ `* Open the shop as "Binh"` (implemented in the library) has the marker “Implemented in a library”, with its method and jar
- ✅ Only `* Pay with a card`, which nobody implements, is underlined as a problem

![Steps implemented in a Maven dependency](37-maven-library-steps.png)

**Rest the pointer on `* Open the shop as "Binh"`.**

- ✅ The tooltip says it is a step of a library, with the parameter as the library names it (`<user>`), not the value used here
- ✅ It names the method and the jar: `SharedSteps.open` — `shared-steps-1.0.0.jar`
- ✅ It names the source file Maven unpacked

![Steps implemented in a Maven dependency](38-maven-library-hover.png)

**Start a new step with `* shop` and press Ctrl+Space.**

- ✅ The steps of the library are offered, marked “Library”: “Open the shop as <user>” (the library's own parameter name), “Shut the shop”
- ✅ Among them “Close the shop”, which no specification uses yet

![Steps implemented in a Maven dependency](39-maven-library-completion.png)

**Hold **Ctrl** and click the step `* Open the shop as "Binh"`.**

- ✅ The source of the library opens: `SharedSteps.java`, which is not a file of this project's sources
- ✅ The caret is on the implementation: `@Step("Open the shop as <user>")`

![Steps implemented in a Maven dependency](40-maven-library-source.png)

**Open the project again, right-click `specs/shop.spec` in the Project view and choose **Run Gauge Specifications**.**

- ✅ The scenario passes: its steps from the library ran
- ✅ The test tree shows the scenario “Buying” of “Shop”
- ✅ Gauge wrote its report for this run

![Steps implemented in a Maven dependency](41-maven-run.png)

## D12 Steps from outside the step files, in every runner's language

Teams share steps in other ways than a jar: a package in `node_modules`, a folder beside the project that `STEP_IMPL_DIR` names, a file linked into Ruby's step folder, a Go package of another module. The plugin takes the files Gauge's runner itself reads (and, for Go, the packages the step files import), so those steps are not marked as missing, read as their author wrote them and open their source. A step in a file that is merely required or imported is *not* a step for Gauge, and stays marked as missing — as `gauge validate` says.

****JavaScript** — open the workspace `js-shop` (`STEP_IMPL_DIR = tests, node_modules/shared-steps, ../shared`), then `shop/specs/wishlist.spec`, and rest the pointer on `* Open the shop as "Binh"`.**

- ✅ The step has the marker “Implemented in a library”, with where it comes from
- ✅ Only `* Pay with a card` is underlined as a problem (its only implementation is in a file that is merely loaded, or it has none)
- ✅ The tooltip reads the step as its author wrote it (`<user>`) and names its source file

![Steps from outside the step files, in every runner's language](42-js-library-steps.png)

****JavaScript** — hold **Ctrl** and click the step.**

- ✅ Its source opens: `index.js`
- ✅ The caret is on the implementation: `step("Open the shop as <user>"`
- ✅ The plugin says where the source is and its tab opens within 10 s of the click
- ✅ The IDE has the caret in it within 30 s more

![Steps from outside the step files, in every runner's language](43-js-library-source.png)

****TypeScript** — open the workspace `ts-shop` (`STEP_IMPL_DIR = tests, ../shared`), then `shop/specs/wishlist.spec`, and rest the pointer on `* Open the shop as "Binh"`.**

- ✅ The step has the marker “Implemented in a library”, with where it comes from
- ✅ Only `* Pay with a card` is underlined as a problem (its only implementation is in a file that is merely loaded, or it has none)
- ✅ The tooltip reads the step as its author wrote it (`<user>`) and names its source file

![Steps from outside the step files, in every runner's language](44-ts-library-steps.png)

****TypeScript** — hold **Ctrl** and click the step.**

- ✅ Its source opens: `ShopSteps.ts`
- ✅ The caret is on the implementation: `@Step("Open the shop as <user>")`
- ✅ The plugin says where the source is and its tab opens within 10 s of the click
- ✅ The IDE has the caret in it within 30 s more

![Steps from outside the step files, in every runner's language](45-ts-library-source.png)

****Python** — open the workspace `python-shop` (`STEP_IMPL_DIR = step_impl, ../shared`), then `shop/specs/wishlist.spec`, and rest the pointer on `* Open the shop as "Binh"`.**

- ✅ The step has the marker “Implemented in a library”, with where it comes from
- ✅ Only `* Pay with a card` is underlined as a problem (its only implementation is in a file that is merely loaded, or it has none)
- ✅ The tooltip reads the step as its author wrote it (`<user>`) and names its source file

![Steps from outside the step files, in every runner's language](46-python-library-steps.png)

****Python** — hold **Ctrl** and click the step.**

- ✅ Its source opens: `shop_steps.py`
- ✅ The caret is on the implementation: `@step("Open the shop as <user>")`
- ✅ The plugin says where the source is and its tab opens within 10 s of the click
- ✅ The IDE has the caret in it within 30 s more

![Steps from outside the step files, in every runner's language](47-python-library-source.png)

****Ruby** — open the workspace `ruby-shop` (`step_implementations/shop_steps.rb` is a link to `../../shared/shop_steps.rb`), then `shop/specs/wishlist.spec`, and rest the pointer on `* Open the shop as "Binh"`.**

- ✅ The step has the marker “Implemented in a library”, with where it comes from
- ✅ Only `* Pay with a card` is underlined as a problem (its only implementation is in a file that is merely loaded, or it has none)
- ✅ The tooltip reads the step as its author wrote it (`<user>`) and names its source file

![Steps from outside the step files, in every runner's language](48-ruby-library-steps.png)

****Ruby** — hold **Ctrl** and click the step.**

- ✅ Its source opens: `shop_steps.rb`
- ✅ The caret is on the implementation: `step 'Open the shop as <user>'`
- ✅ The plugin says where the source is and its tab opens within 10 s of the click
- ✅ The IDE has the caret in it within 30 s more

![Steps from outside the step files, in every runner's language](49-ruby-library-source.png)

****Go** — open the workspace `go-shop` (`stepImpl/steps.go` imports `example.com/shared/steplib`, which `go.mod` replaces by `../shared`), then `shop/specs/wishlist.spec`, and rest the pointer on `* Open the shop as "Binh"`.**

- ✅ The step has the marker “Implemented in a library”, with where it comes from
- ✅ Only `* Pay with a card` is underlined as a problem (its only implementation is in a file that is merely loaded, or it has none)
- ✅ The tooltip reads the step as its author wrote it (`<user>`) and names its source file

![Steps from outside the step files, in every runner's language](50-go-library-steps.png)

****Go** — hold **Ctrl** and click the step.**

- ✅ Its source opens: `steps.go`
- ✅ The caret is on the implementation: `gauge.Step("Open the shop as <user>"`
- ✅ The plugin says where the source is and its tab opens within 10 s of the click
- ✅ The IDE has the caret in it within 30 s more

![Steps from outside the step files, in every runner's language](51-go-library-source.png)

## D13 Vietnamese names typed with separate accent marks

Files written on macOS keep accents as separate marks (Unicode NFD: `ê` + `́` for `ế`). The editor's font puts them on the letter; the fonts of the rest of the window drew them beside it. What the plugin names for the IDE (the breadcrumb and structure of the editor, the Gauge tree) is given composed; the file is not changed.

**Open the workspace `vi-shop`, whose `specs/pho-bien.spec` is written with separate accent marks; put the caret in the scenario *Chọn điểm đến*; show the Gauge tool window.**

- ✅ The file keeps its separate marks: the editor shows the text as it is on disk
- ✅ The Gauge tree names the specification with composed letters
- ✅ The breadcrumb of the editor names the specification and the scenario with composed letters

![Vietnamese names typed with separate accent marks](52-vietnamese-names.png)

## D14 Colours of specifications and concepts

From a project of a user: files with Vietnamese steps that take several parameters, a concept file, and more than a thousand specifications. Three things were wrong there. A file opened while the plugin read the project had no colours at all (the IDE waits 50 ms for them, then shows plain text until the file is edited). With Ctrl held, only the piece of text between two parameters became a link, or one word of a parameter. In a concept file a heading nothing uses was grey among blue ones, with the lenses `1 usage` and `No usages` side by side, and `=====` under a `# heading` was grey as a comment.

**open `Error_Message.spec`: steps with quoted parameters, a `# heading` with `=====` under it**

- ✅ the `=====` under the heading has the colour of the heading
- ✅ every step bullet has one colour, every quoted parameter another

![Colours of specifications and concepts](53-colours-spec.png)

**hold Ctrl with the pointer on the text of a step that has two parameters**

- ✅ the whole step is the link, its parameters included

![Colours of specifications and concepts](54-colours-ctrl-text.png)

**the same with the pointer on a parameter**

- ✅ the whole step is the link, not a word of the parameter

![Colours of specifications and concepts](55-colours-ctrl-param.png)

**Ctrl+click on that parameter**

- ✅ the implementation of the step opens, at its line

![Colours of specifications and concepts](56-colours-ctrl-click.png)

**open `homepage.cpt`: six concepts, two of them used by nothing**

- ✅ every concept heading has the same colour, the unused ones too
- ✅ one lens per concept, `Find usages`: who uses a concept is not read when the project is opened

![Colours of specifications and concepts](57-colours-concept.png)

**press the lens **Find usages** of the concept `tìm và mở ứng dụng Vé máy bay`, which two specifications use**

- ✅ both specifications are listed with the line that uses it, found by the IDE's search

![Colours of specifications and concepts](58-colours-concept-usages.png)

**hold Ctrl on a step with five parameters**

- ✅ the whole step is the link

![Colours of specifications and concepts](59-colours-concept-ctrl.png)

**hold Ctrl on `<tên ứng dụng>`, a parameter of the concept**

- ✅ the parameter alone is the link: it leads to the heading that declares it

![Colours of specifications and concepts](60-colours-concept-param.png)

**a project of 1,286 specifications: open one as soon as the window is there**

- ✅ the file has its colours

![Colours of specifications and concepts](61-colours-big-first.png)

**leave the IDE alone for 6 minutes, then open another specification**

- ✅ the file has its colours

![Colours of specifications and concepts](62-colours-big-idle.png)

## D15 A data table of a scenario

Gauge lets a scenario have a data table of its own, right under its heading (its documentation calls this experimental and names the property `allow_scenario_datatable`): that scenario runs once for each row, the other scenarios of the file once. The editor, the preview and the test tree of a run have to treat it as they treat the table of a specification. Gauge is real here (1.6.44, which runs such a table with or without the property).

**open `greeting.spec`: the scenario *Greets by name* has a table of three rows under its heading**

- ✅ the name of the specification has another colour than the names of its scenarios, and each heading is one colour with its mark
- ✅ the head of the table has a colour of its own, not that of its rows
- ✅ `<name>` in a step is a parameter, in another colour than the text of the step
- ✅ nothing is underlined as a problem: `<name>` and `<words>` are columns of the table

![A data table of a scenario](63-scenario-table-editor.png)

**Ctrl+click on `<name>`**

- ✅ the caret goes to the column `name` of the scenario's table

![A data table of a scenario](64-scenario-table-column.png)

**press **Gauge: Preview Specification**, then **›** on the row bar of the scenario**

- ✅ the scenario has a row bar of its own and its steps read with row 1: amy
- ✅ › moves it to row 2: zed
- ✅ the scenario without a table has no row bar and reads as written

![A data table of a scenario](65-scenario-table-preview.png)

**▶ in the gutter of the specification: Gauge runs it**

- ✅ Gauge's json-report: *Greets by name* ran for rows 1, 2, 3 of its table, row 2 failed; *Greets one* ran once
- ✅ the test tree has one test for each of those runs, named with its row
- ✅ its totals are Gauge's: 3 passed, 1 failed

![A data table of a scenario](66-scenario-table-run.png)

**choose the failed test**

- ✅ it is the row of zed, with the message of the runner

![A data table of a scenario](67-scenario-table-failed-row.png)

## D16 A new line under an indented table

A user adds a row to a data table: caret at the end of the last row, Enter. Gauge's formatter indents a table by three spaces, so the new line starts under the row, which suits one more row. When the user wants something else there (a step, an empty line) they have to get back to the start of the line. Backspace does not do that: the keys of the editor are the IDE's (a plugin is not asked about them), and for a language it has no mode of its own for the IDE takes the indent of the line above as the right one and makes Backspace at the right indent join the two lines. A plugin can only turn that rule off by giving up its colours, so this scene shows what works instead: Shift+Tab, or the IDE's setting **Editor › General › Smart Keys › Unindent on Backspace: To nearest indent position**.

**open `typing.spec`, put the caret at the end of the last row of the table and press **Enter****

- ✅ There is one more line, right under the row
- ✅ It starts under the row (three spaces), ready for one more row

![A new line under an indented table](68-typing-enter.png)

**press **Shift+Tab**, type a step (`* Sign out`) and press **Enter****

- ✅ Shift+Tab takes the indent back: the caret is at the start of the new, empty line
- ✅ The row above is untouched
- ✅ The step starts at the start of the line
- ✅ The line after the step starts at column 0

![A new line under an indented table](69-typing-shift-tab.png)

**the same new line, and **Backspace** instead, with the IDE's settings as installed**

- ✅ A limit of the IDE, kept here to be noticed when it changes: Backspace joins the new line with the row, the caret is at the end of the row

![A new line under an indented table](70-typing-backspace-default.png)

**set **Settings › Editor › General › Smart Keys › Unindent on Backspace** to **To nearest indent position** (written to the settings file here), the same new line, **Backspace****

- ✅ Backspace takes the indent back: the caret is at the start of the new, empty line
- ✅ The row above is untouched

![A new line under an indented table](71-typing-backspace-nearest.png)

## D17 The preview follows the typing

A user writes a specification with the preview open beside it, to read the scenario as it will run. What they type has to be in the preview while they still look at it. The part that is the plugin's — from the IDE's word of the change to the new text on the page — has to be a moment (under 100 ms); the rest is the IDE's batching, which the plugin cannot shorten. The IDE hands a plugin what was typed in batches: 500 ms after the first key, or 120 ms when the batch has a caret event, then up to 250 ms more. The plugin listens to the caret while the preview is open, and the page asks for the new text as soon as it hears of a change (it waited 300 ms more).

**open `login.spec` with the preview beside it and type a word at the end of the last step; three times, each in a window of its own. Measured, ms after the last key: 328, 375, 202; of which the IDE took 307, 360, 185 to hand the change over and the plugin 12, 9, 11 to show it**

- ✅ every word reaches the preview
- ✅ once the IDE hands the change over, the preview shows it within 100 ms: the new text comes with the word of the change (the page asked back for it before, one round more)
- ✅ in all, at most 1 s after the last key, the IDE's batching included (up to about 370 ms on an idle machine, more on a busy one; it was 520 to 950 ms before 0.9.2)

![The preview follows the typing](72-preview-follows-typing.png)

## D18 Dashes where a tear down was meant

A tear down starts with a line of underscores (`___`). A user who writes Markdown every day types `---` instead. Gauge reads that line as a comment, says nothing, and runs the steps after it as steps of the last scenario, once, not after every scenario. The user has to be told on that line, and one action has to put it right.

**open `dashes.spec`, whose last scenario ends with `---` and one more step**

- ✅ the line of dashes is underlined as a warning
- ✅ no other line is

![Dashes where a tear down was meant](73-dashes-warning.png)

**put the caret on the line and press **Alt+Enter****

- ✅ the IDE offers *Make this line the tear down (___)*

![Dashes where a tear down was meant](74-dashes-quick-fix.png)

**choose it, then open the preview**

- ✅ the line is `___`, as long as the dashes were
- ✅ nothing is underlined any more
- ✅ the preview shows *Sign out* in the tear down, not in the scenario

![Dashes where a tear down was meant](75-dashes-fixed.png)

## D19 The popup of a cell in the table of a step

A user rests the pointer on `<col>` in the table of a step to read what is wrong with it, then moves into the popup to press *More actions…*. The popup has to be at that cell: when it is drawn at the text of the step, lines above, it goes away while the pointer travels to it.

**open `demo.spec`: a step with a table whose row is `|<column1>|<col>|`; rest the pointer on `<col>`, which no column of the data table is named**

- ✅ a popup says what is wrong with `<col>`
- ✅ the popup is at the line of that cell (at most 12 px from it), not at the text of the step three lines above

![The popup of a cell in the table of a step](76-table-hover-popup.png)

**move the pointer from the cell into the popup and press **More actions…****

- ✅ the popup is still there when the pointer is in it
- ✅ *More actions…* opens the list of actions

![The popup of a cell in the table of a step](77-table-hover-actions.png)

## D20 A table of one to five rows from a few keys

A user who needs a table of three rows types the first one, then copies a row twice and clears it. `table1` to `table5` give the table with that many rows at once, each cell a stop for Tab.

**in an empty line of `rows.spec`, type `table`**

- ✅ the list offers `table1` to `table5` beside `table`

![A table of one to five rows from a few keys](78-table-snippets-list.png)

**type `3`, press **Enter**; then type `name`, **Tab**, `age`, **Tab**, `amy`**

- ✅ a table of a heading, its rule and three rows is in the file
- ✅ what was typed went into the two headings and the first cell

![A table of one to five rows from a few keys](79-table-snippets-three-rows.png)

## D21 Reformat Code

A user types a table without lining it up and steps with uneven spaces, then presses the IDE's own Reformat Code (Ctrl+Alt+L), as in any other file. The file has to come out as `gauge format` writes it.

**open `format.spec` (a table that is not lined up, steps with uneven spaces), click in the text and press **Ctrl+Alt+L**, with the IDE's settings as they are after installing (no formatter chosen in Settings)**

- ✅ the file was not formatted before
- ✅ Reformat Code formats it as `gauge format` writes it: the table lined up and indented, one space after each `*`
- ✅ within 3 s of the key (took 843 ms)
- ✅ the formatted text keeps its colours (scenario heading and parameters)

![Reformat Code](80-reformat-not-chosen.png)

**open the concept file `format.cpt` (no space after `#`, uneven spaces after `*`) and press **Ctrl+Alt+L****

- ✅ the concept is formatted the same way

![Reformat Code](81-reformat-concept.png)

**open `format2.spec` (the same unformatted text) and press **Ctrl+Alt+Shift+F**, the plugin's own *Gauge: Format Specification***

- ✅ the file is what `gauge format` writes

![Reformat Code](82-format-own-shortcut.png)

**choose **Gauge** for `gauge` in *Settings › Editor › Code Style › Formatter › Plugin Formatters* (written to the settings file here), open the unformatted file again and press **Ctrl+Alt+L****

- ✅ Reformat Code formats the file the same way

![Reformat Code](83-reformat-chosen.png)

## D25 Settings: Gauge's home and the mind map

Two things a user sets once. Where Gauge keeps its plugins (GAUGE_HOME): a machine where it is not the default folder, or one with several, and an IDE started from the desktop does not have the variable of the shell. And the mind map, which not everybody uses: it is off until it is turned on. Here the IDE is started without GAUGE_HOME, as from a desktop: the default home of this machine has no plugins.

**With nothing set, run **Gauge: Show Version**.**

- ✅ Gauge finds no plugins: its default home has none

![Settings: Gauge's home and the mind map](84-settings-no-home.png)

**Still with nothing set, open the **Gauge Mind Map** tool window.**

- ✅ The mind map is off as installed: the page says so and where to turn it on, with a button **Open Settings…**; nothing is drawn
- ✅ The Gauge tool window has no Mind Map button

![Settings: Gauge's home and the mind map](85-settings-mind-map-off.png)

**Press **Open Settings…** on that page and tick **Enable mind map**.**

- ✅ The IDE's Settings window opens at Plugins › Gauge › General
- ✅ Each box says what it does in the user's words: *Read steps from libraries* (it was *Ask the runner for the steps of libraries*), with a line under it
- ✅ The page has a button to the colours of the editor, **Syntax Colours…**: they were only in the editor's right-click menu
- ✅ The page is short, what is set most first: Gauge home, Enable mind map

![Settings: Gauge's home and the mind map](86-settings-mind-map-box.png)

**Press **OK**.**

- ✅ The box was not ticked as installed, and is ticked now
- ✅ Without a restart the map draws the 4 specifications
- ✅ The Gauge tool window has its Mind Map button

![Settings: Gauge's home and the mind map](87-settings-mind-map-on.png)

**Right-click in `login.spec` › **Gauge** › **Syntax Colours…**.**

- ✅ The dialog has two columns: the elements on the left; on the right the colour of the chosen one, and the preview under it
- ✅ The scheme on top is Auto, which follows the IDE's theme (Light now); Light and Dark can be fixed instead
- ✅ The 10 elements of a file are listed; none has a colour of its own
- ✅ The first one is chosen: the box **Use the IDE's colour** is ticked and says which colour of the IDE that is (Keyword); its colour cannot be changed until the box is unticked. (The box read *Inherit values from: Keyword*.)

![Settings: Gauge's home and the mind map](88-colours-dialog.png)

**Click `"1200"` in the preview; then choose **Specification heading**, untick **Inherit** and give the foreground `#D00000`.**

- ✅ A click in the preview chooses that element (Text parameter)
- ✅ Unticking Inherit opens the colour, starting from the IDE's own
- ✅ The preview shows the new colour at once; the other elements keep theirs
- ✅ The list marks the element that has a colour of its own

![Settings: Gauge's home and the mind map](89-colours-dialog-chosen.png)

**Read the line at the bottom of the dialog.**

- ✅ It says the colour is saved as soon as it is chosen, and when a file that is open shows it: at the next change in that file, or when it is opened again
- ✅ The dialog has a **Done** button to leave by (there was none: only the ✕ of the title bar)

![Settings: Gauge's home and the mind map](90-colours-foot.png)

**Press **Done**.**

- ✅ The dialog closes

![Settings: Gauge's home and the mind map](91-colours-done.png)

**Close the dialog and go on writing in `login.spec` (a space is typed).**

- ✅ Before, the heading of the specification had the colour of the IDE's scheme
- ✅ Now it has the colour given in the dialog; the scenario heading and the parameter are as before

![Settings: Gauge's home and the mind map](92-colours-editor.png)

**Run **Gauge: Syntax Colours…** from Find Action; choose the scheme **Dark**, then **Auto** again; press **Reset all to the IDE's colours**.**

- ✅ The colour was kept: Specification heading is #d00000 when the dialog opens again
- ✅ A colour is for one scheme: with Dark the heading still inherits the IDE's, the preview is the dark editor, and the dialog says the editor always uses Dark
- ✅ Back on Auto the colours of the IDE's theme (Light) are shown again
- ✅ After the reset every element inherits again and the preview has the IDE's colours

![Settings: Gauge's home and the mind map](93-colours-dialog-reset.png)

**Close the dialog and write on in `login.spec`.**

- ✅ The heading has the IDE's colour again

![Settings: Gauge's home and the mind map](94-colours-editor-reset.png)

**In the dialog give **Specification heading** `#00C000` for the scheme **Dark**, leave the scheme on **Auto**; then start the IDE with its dark theme and open `login.spec`. No page of the plugin is opened.**

- ✅ In the light IDE the heading kept the IDE's light colour (the colour was for Dark only)
- ✅ In the dark IDE the heading has the colour given for Dark, by itself
- ✅ The other parts have the colours of the IDE's dark scheme, not the light ones
- ✅ What tells the plugin the theme is a page that shows nothing and lets every click through; the dialog of the colours is not open

![Settings: Gauge's home and the mind map](95-colours-dark-ide.png)

**Set **Settings › Plugins › Gauge › Gauge home (GAUGE_HOME)** to the folder that has the plugins, run **Gauge: Show Version**, then ▶ **Run All**.**

- ✅ Gauge lists the plugins of that home, the Java runner among them
- ✅ The run finds the Java runner too: Gauge's json-report has 10 passed, 1 failed, and the test tree says the same

![Settings: Gauge's home and the mind map](96-settings-home.png)

**The same project in an IDE started with `GAUGE_HOME` in its environment, the setting naming another folder (one without plugins): **Gauge: Show Version**, then ▶ **Run All**.**

- ✅ The IDE's own GAUGE_HOME is used: Gauge lists its plugins
- ✅ The run starts and passes as before (a second GAUGE_HOME would have stopped it): 10 passed, 1 failed

![Settings: Gauge's home and the mind map](97-settings-home-of-the-ide.png)

## D26 Edit Table: a table as a grid

A user has a table in a specification and wants to change a cell and add a row. Typed as text, every `|` has to be lined up again by hand. They click **Edit Table** above the table; a dialog shows the table as a grid, and Apply writes it back lined up.

**open `greetings.spec`, whose data table has 2 columns and 2 rows, and rest the pointer on the table**

- ✅ above the table there is the line **Edit Table**, seen without doing anything (as *Debug  Run* above a scenario)
- ✅ nothing is reported about the table: no underline, no popup, and the file keeps its mark of no problems

![Edit Table: a table as a grid](98-table-edit-lens.png)

**click **Edit Table****

- ✅ one click: the dialog is there within 3 s (took 213 ms)
- ✅ the dialog *Edit Table* opens with the table as a grid: the names of the columns, then the rows
- ✅ it says which table it is and how large; each column and each row has its own handle (a menu), and there is a + for one more column and one more row

![Edit Table: a table as a grid](99-table-edit-dialog.png)

**read every word of the dialog**

- ✅ no stray word: the dialog had the text `null` above the grid

**in the grid: change `Hi` to `Good morning, bo`; press **Tab** in the last cell and type a third row (`chi`, `Xin chào`); open the handle **⋮** of the column `words`, choose **Insert column right** and name the new column `lang`; type `vi` in its last row; delete row 1 from its handle, then press **Undo****

- ✅ Tab from the last cell goes on in a new row
- ✅ while the new column has no name, the dialog says so and Apply is off
- ✅ the grid holds what was typed, and Apply is on
- ✅ the handle of a column is the menu of that column: insert left or right, move, delete
- ✅ a row deleted from its handle is gone, and Undo brings it back

![Edit Table: a table as a grid](100-table-edit-grid.png)

**press **Apply****

- ✅ the dialog closes
- ✅ the table in the file is the grid, lined up as `gauge format` writes it; the rest of the file is as it was

![Edit Table: a table as a grid](101-table-edit-applied.png)

**put the caret in the table and press **Alt+Enter****

- ✅ the list of the caret offers *Edit Table…*

![Edit Table: a table as a grid](102-table-edit-alt-enter.png)

**press **Ctrl+Shift+A** (Find Action) and type `Edit Table`**

- ✅ Find Action lists *Gauge: Edit Table…*

![Edit Table: a table as a grid](103-table-edit-find-action.png)

**right-click in the table and open **Gauge****

- ✅ the menu of the editor has *Edit Table…* under **Gauge**

![Edit Table: a table as a grid](104-table-edit-menu.png)

**choose **Edit Table…**; type in a cell, then press **Cancel****

- ✅ the dialog opens on the table as it is now (3 columns, 3 rows)
- ✅ what was typed is not thrown away without a question: the dialog stays and asks

![Edit Table: a table as a grid](105-table-edit-cancel.png)

**press **Discard****

- ✅ the dialog closes and the file is not changed

![Edit Table: a table as a grid](106-table-edit-discard.png)

**click **Edit Table** again, type `anna` over `amy`, then press the **✕** of the dialog's title bar**

- ✅ the dialog is there again with what was typed, not closed with the change lost
- ✅ it asks whether to discard the changes, with *Keep editing* and *Discard*

![Edit Table: a table as a grid](107-table-edit-cross.png)

**press **Keep editing**, then **Apply****

- ✅ the change is written to the file and the dialog stays closed

![Edit Table: a table as a grid](108-table-edit-cross-applied.png)

## D27 Special parameters: the file a step takes

A step takes its data from a file: `<table:users.csv>` or `<file:mail.txt>`. The user reads the specification and wants to know what the step gets; changes a value of the CSV file; meets a file that is not there, and one that Gauge refuses. Each is done from the step, without looking for the file in the project.

**open `greetings.spec`, whose steps take `users.csv`, `mail.txt`, `members.csv` (not there) and `uneven.csv` (a row with a value too few); its last step has a table of its own**

- ✅ after each step that takes a file, what the file holds: the size of the table, the lines of the text, *file not found*, *Gauge cannot read it*
- ✅ in the gutter of each of those lines a button that says what it does, and one on the first line of the table of the last step
- ✅ above the first step only the words that belong there: *Edit users.csv* of that step, and the table of the last step named by its step. (Five words stood in one line, in the order of the alphabet: Create members.csv, Edit uneven.csv, Edit users.csv, Open mail.txt, which was whose was a guess.)
- ✅ above a heading **Run** stands before **Debug** (it was Debug, then Run)
- ✅ *file not found* is in the colour of an error, not grey like the sizes
- ✅ no marker in the gutter of the steps this project implements: one on every line said nothing
- ✅ the two steps Gauge would refuse are marked as errors, the two others are not

![Special parameters: the file a step takes](109-data-lines.png)

**rest the pointer on `<table:members.csv>`**

- ✅ the popup has Gauge's sentence and the file as the project names it (`data/members.csv`), not its path on this machine, which filled two lines
- ✅ the sentence is there once (it was in the popup twice, one above the other)

![Special parameters: the file a step takes](110-data-missing.png)

**rest the pointer on `<table:uneven.csv>`**

- ✅ the popup says which row of the file does not fit

![Special parameters: the file a step takes](111-data-uneven.png)

**click **Edit users.csv** above the steps; change `Hi` to `Good morning, bo`, press **Tab** and type a third row**

- ✅ one click opens the file as a grid: the dialog names the file and says it is a CSV file
- ✅ the grid holds what was typed

![Special parameters: the file a step takes](112-data-grid.png)

**press **Apply****

- ✅ the file is written as Gauge reads it: a value with a comma is quoted
- ✅ the text after the step says the new size

![Special parameters: the file a step takes](113-data-applied.png)

**put the caret in `<table:members.csv>`, which is marked as an error, and press **Alt+Enter****

- ✅ the first thing offered is *Create members.csv…*

![Special parameters: the file a step takes](114-data-alt-enter.png)

**click the button **Create members.csv** in the gutter of that step; name the column `name`, press **+ Add row** and type `dung`**

- ✅ the dialog opens on an empty table and says the file is made on Apply; its main button reads *Create file*
- ✅ the button is off until the column has a name, and on after

![Special parameters: the file a step takes](115-data-create.png)

**press **Create file****

- ✅ the file is there with what was typed
- ✅ the step is not an error any more, without a key pressed in the specification; its button in the gutter reads *Edit Table: members.csv* and its line the size

![Special parameters: the file a step takes](116-data-created.png)

**click the table button in the gutter of the fourth step (tooltip **Edit Table: uneven.csv**), the other way in; type `Hi` in the empty cell of row 2**

- ✅ the dialog says why Gauge does not read the file, and shows the missing value as an empty cell

![Special parameters: the file a step takes](117-data-refused.png)

**press **Apply**, then click **Open mail.txt** above the steps**

- ✅ the file fits now, no step of the specification is an error, and the line does not warn any more
- ✅ the text file opens in an editor

![Special parameters: the file a step takes](118-data-mended.png)

## D31 Data files: nothing happens without a word

A user clicks the table button of a step whose CSV file has 3,000 rows: nothing happened, not a word. Another has `users.csv` open in a tab, changes it in Edit Table and presses Apply: the change sat in that tab, unsaved, and Gauge kept reading the old file. Both now say and do what the user expects.

**click the table button in the gutter of the step that takes `big.csv` (3,000 rows)**

- ✅ the IDE says why the grid does not open: the file has more rows than a grid holds (2000)
- ✅ the notice has a button that opens the file as text: *Open big.csv*
- ✅ no empty dialog was opened

![Data files: nothing happens without a word](119-data-big-said.png)

**press **Open big.csv** in the notice**

- ✅ the file opens in an editor tab

![Data files: nothing happens without a word](120-data-big-opened.png)

**open `data/users.csv` in a tab, go back to the specification, click the table button of its step, change `Hi` to `Good morning` and press **Apply****

- ✅ the file on disk has the change: Gauge reads it at the next run
- ✅ the tab of `users.csv` shows the file as it now is
- ✅ and has nothing unsaved (the change sat there as an unsaved edit, with no word about it)

![Data files: nothing happens without a word](121-data-apply-open-tab.png)

## D32 A step nobody implements yet: choose where to create it, and land in the code

A user writes a new step in a specification; it is underlined, nobody implements it. They press Alt+Enter and choose *Create step implementation*. As in the Gauge plugin of IntelliJ, a list asks where: a new file, or one of the files that have steps. The method is written there and the code opens at it, its body selected, ready to be typed over. (Before: the step was written into a file without showing it, a new file could not be made, and the user had to find the code themselves.)

**open `receipts.spec`, whose last three steps nobody implements; put the caret on `* Send the receipt to "an@shop.vn"`, press **Alt+Enter** and choose **Create step implementation for …****

- ✅ the three new steps are underlined
- ✅ the list of the caret offers *Create step implementation for 'Send the receipt to "an@shop.vn"'*
- ✅ a list asks where the step is created, as the Gauge plugin of IntelliJ does: **Create new file** first, then the file of the project that has steps, by name with its path
- ✅ the list is headed *Choose implementation file* and says which step it is about

![A step nobody implements yet: choose where to create it, and land in the code](122-create-step-where.png)

**choose **Steps.java** (↓, Enter)**

- ✅ the code opens: `Steps.java` is the tab in front (before, nothing opened)
- ✅ the caret is in the new method: its body is selected, so typing replaces *Not implemented*
- ✅ the file on disk has the new method, in the class, after the methods that were there; nothing else changed

![A step nobody implements yet: choose where to create it, and land in the code](123-create-step-code.png)

**go back to `receipts.spec`; nothing is typed**

- ✅ the step is not underlined any more; the two others still are

![A step nobody implements yet: choose where to create it, and land in the code](124-create-step-known.png)

**on `* Print the receipt`: **Alt+Enter**, **Create step implementation for …**, then **Enter** on **Create new file** (the first line)**

- ✅ no question is asked: the file is made at once beside the file that has the steps, `src/test/java/shop/StepImplementation.java`
- ✅ the file is made with what Gauge needs to find steps in it: the package of the folder, the import, a class; and the step in it
- ✅ it opens, the body of the method selected

![A step nobody implements yet: choose where to create it, and land in the code](125-create-step-new-file-code.png)

**back in the specification, ask the same for `* Archive the receipt`**

- ✅ `* Print the receipt` is not underlined any more
- ✅ the file used last is the first file of the list (steps of one feature are written one after another): Create new file, StepImplementation.java, Steps.java

![A step nobody implements yet: choose where to create it, and land in the code](126-create-step-last-used.png)

**press **Escape** on the list**

- ✅ nothing is written and no file opens: the list was only a question

![A step nobody implements yet: choose where to create it, and land in the code](127-create-step-cancel.png)

## D33 Wide and long data in the preview

A real data file has a dozen columns and values as long as a sentence: an address, a message. The user reads a scenario with such a row in it, beside the editor. They need the steps to stay short, a way to read one whole row, and a table where one long column does not push the others out of sight.

**open `wide.spec` (its table is `orders_wide.csv`: 8 rows × 12 columns, addresses and messages a sentence long) and press **Preview** in the editor's toolbar**

- ✅ the chosen row is one line under the bar, cut where the pane ends
- ✅ a long value in a step is cut with …
- ✅ the whole value is in its tooltip
- ✅ the words of a step are not squeezed by its label into a letter a line

![Wide and long data in the preview](128-wide-preview.png)

**click the value that was cut**

- ✅ the value is shown whole, in the step

![Wide and long data in the preview](129-wide-value-whole.png)

**click the row under the bar**

- ✅ the row opens as a list: its 12 columns, a line each, the names in one column
- ✅ a long value is whole, on as many lines as it takes, inside the pane
- ✅ the specification is still in sight below the list

![Wide and long data in the preview](130-wide-row-as-list.png)

**click the row again (one line), then **▸ All****

- ✅ no column is wider than 300 px: a long value is cut with …
- ✅ the whole value is in the cell's tooltip

![Wide and long data in the preview](131-wide-table.png)

## D34 The colours a program prints

Step code and its loggers print in colour: a green INFO, a yellow WARN, a red background for an error. They do it with ANSI colour codes. The user reads the log of a run in the Run tool window and expects those colours there — in the whole log and in the output of one test — and never the codes themselves (`[32m`).

**a step of the project prints `INFO` in green, `login` in bold blue, a word in a colour of the 256 and one in a colour of its own (`38;2;255;0;128`), `ERR` on red, and a yellow warning to stderr; press **▶ Run** in the Gauge tool window and read the log**

- ✅ `INFO` is green and `login` bold blue
- ✅ a colour of the 256 (208, an orange) is that colour
- ✅ a colour given by its own numbers is exactly that colour
- ✅ `ERR` stands on red
- ✅ the warning printed to stderr is yellow
- ✅ no colour code is shown as text
- ✅ what has no colour code has no colour: the lines Gauge prints (a scenario heading, a step) look as the plain line of the program does — the plugin adds no colour of its own

![The colours a program prints](132-ansi-whole-log.png)

**select the test “Full refund” in the test tree: the console shows the output of that scenario alone (as text: the IDE gives a plugin the lines without their colour codes; **Show all output** has the colours)**

- ✅ it is the output of one test (**Show all output** is offered)
- ✅ the line the step printed is there, as text
- ✅ no colour code is shown as text

![The colours a program prints](133-ansi-one-test.png)

## D28 A large Maven project: the steps of its dependencies

A project of 10,400 specifications whose `pom.xml` depends on a jar with steps. Gauge's own daemon is not started for a project this large (it loads every specification), and with it the plugin left out Maven: every step of a dependency read as not implemented, whatever was reloaded or restarted.

**Open the Maven project `maven-large` (10,400 specifications; its `pom.xml` depends on `shared-steps`), then `specs/wishlist.spec`, and wait.**

- ✅ Maven copied the project's dependencies, the step library among them
- ✅ `* Open the shop as "Binh"` (implemented in the library) has the marker “Implemented in a library”, with its method and jar
- ✅ Only `* Pay with a card`, which nobody implements, is underlined as a problem
- ✅ Gauge's daemon was not started for the large project

![A large Maven project: the steps of its dependencies](134-maven-large-library-steps.png)

## D29 A Maven build of several modules: the steps of another module

The Gauge project is the module `tests`; its `pom.xml` depends on the module `steps` of the same build, where the steps are written. That module is in no Maven repository, so Maven cannot copy it as a jar for the plugin (`mvn` fails for `tests` alone), and its steps read as not implemented. Its sources are right there in the IDE's project: the plugin reads them.

**Open the build `maven-modules`, then `tests/specs/wishlist.spec`, and wait.**

- ✅ `* Greet the module as "Binh"` (written in the module `steps`) has the marker “Implemented in a library”, naming the module
- ✅ Only `* Pay with a card`, which nobody implements, is underlined as a problem
- ✅ The plugin says that Maven could not prepare the jars, with Maven's own error and what to check

![A Maven build of several modules: the steps of another module](135-maven-modules-steps.png)

**Rest the pointer on `* Greet the module as "Binh"`, then Ctrl+click it.**

- ✅ The tooltip names the step as written (`<who>`) and its source file in the module
- ✅ Ctrl+click opens `ModuleSteps.java`

![A Maven build of several modules: the steps of another module](136-maven-modules-source.png)

## D30 A dependency added to the build: its steps are there without a restart

The Gauge project is the module `tests`; the dependencies of the build are in the parent `pom.xml`, outside it. A library with steps is added there with the scope `provided`, the build is reloaded from the IDE, the library is taken out again. The plugin did not ask the IDE to tell it of build files at all (only of step files and specifications), and looked at the Gauge project's own `pom.xml` alone: a dependency added on disk, or anywhere else in the build, brought no step until the IDE was restarted.

**Open the build `maven-deps`, then `tests/specs/wishlist.spec` and, once the project is read, `later.spec`. No pom names the step library yet.**

- ✅ The step of the library is underlined: nobody implements it yet

![A dependency added to the build: its steps are there without a restart](137-deps-before.png)

**Open the parent `pom.xml`: what the build depends on before the change.**

- ✅ The editor shows the parent `pom.xml` without the dependency `shared-steps`
- ✅ Maven's list of the dependencies, written for the plugin, does not name it

![A dependency added to the build: its steps are there without a restart](138-deps-pom-before.png)

**Add the library to the **parent** `pom.xml` with `<scope>provided</scope>` and save. Do nothing else.**

- ✅ Maven copied the library for the plugin, although its scope is `provided`
- ✅ `* Open the shop as "Chi"` is no longer underlined, and nothing was typed or clicked

![A dependency added to the build: its steps are there without a restart](139-deps-added.png)

**Open the parent `pom.xml`: the dependency that was added.**

- ✅ The editor shows the dependency `shared-steps` with `<scope>provided</scope>` in the parent `pom.xml`
- ✅ Maven's list of the dependencies, written for the plugin, names it

![A dependency added to the build: its steps are there without a restart](140-deps-pom-added.png)

**Run **Reload All Maven Projects** (Find Action).**

- ✅ The plugin has Maven copy the dependencies again and reads them again

![A dependency added to the build: its steps are there without a restart](141-deps-reload.png)

**Take the library out of the parent `pom.xml` again and save.**

- ✅ The step is underlined again

![A dependency added to the build: its steps are there without a restart](142-deps-removed.png)

**Open the parent `pom.xml`: the dependency is gone.**

- ✅ The editor shows the parent `pom.xml` without the dependency `shared-steps`
- ✅ Maven's list of the dependencies, written for the plugin, does not name it

![A dependency added to the build: its steps are there without a restart](143-deps-pom-removed.png)

## D23 The preview in a zoomed IDE

A user works with the IDE zoomed to 110 % (View › Appearance › Zoom IDE) and opens the preview. The page has to fill its tool window, as at 100 %.

**open a specification and its preview at 100 %**

- ✅ the page is as large as its frame

![The preview in a zoomed IDE](144-zoom-100.png)

**set the IDE zoom to 110 % (written to the settings file here), start the IDE and open the preview again**

- ✅ the page still fills its frame

![The preview in a zoomed IDE](145-zoom-110.png)

**with the preview open, zoom the IDE out twice (Alt+Shift+-)**

- ✅ the page fills the frame, which is larger now

![The preview in a zoomed IDE](146-zoom-changed.png)

## D22 A project of 20,000 specifications

A team's real project can hold twenty thousand specifications. The IDE gives a plugin at most 10,000 files for one pattern and stops a plugin that computes too much in one call (`exceeded its CPU budget`), then disables it after three times. Opening such a project must end with every specification known, and the plugin still running.

**open a project of 20502 specifications in 50 folders (names `TC_00000.spec` to `TC_20499.spec`) and open the **Gauge** tool window; wait for the plugin to read the project (5 s here)**

- ✅ the IDE did not stop the plugin: no notification says crashed, exceeded its budget or disabled
- ✅ the tool window counts all 20502 specifications, which is more than the 10,000 files the IDE gives for one pattern

![A project of 20,000 specifications](147-huge-project.png)

**in the Gauge tool window, open the folder `module-07` (double click)**

- ✅ before, the tree shows the folders and no specification: a project this large is sent folder by folder
- ✅ the folder then shows its specifications (the tree draws the rows in view), within 5 s

![A project of 20,000 specifications](148-huge-project-folder.png)

**open the first specification of the folder (double click)**

- ✅ its 4 scenarios are shown under it, and the plugin is still running

![A project of 20,000 specifications](149-huge-project-spec.png)

**open one of the specifications**

- ✅ it has its colours, and the plugin is still running
- ✅ its step that nobody wrote is underlined without a key being pressed, and the steps the project implements are not

![A project of 20,000 specifications](150-huge-project-file.png)

**look at the processes of the machine**

- ✅ no daemon of Gauge runs for this project: its steps are read from the source files

**open the **Gauge Mind Map** tool window**

- ✅ the map is drawn within a minute, by folder, and the plugin is still running

![A project of 20,000 specifications](151-huge-project-map.png)

**close the IDE, start it again on the same project and open the Gauge tool window (2 s here until the count is whole)**

- ✅ all 20502 specifications are there within a minute, from the cache of the session before, and the plugin runs

![A project of 20,000 specifications](152-huge-project-again.png)

## D24 A project of 2,500 specifications

Between small and very large: the runner of such a project is asked for its steps, and Gauge's daemon takes a while to answer for thousands of specifications. A file opened meanwhile has its step problems held back for that answer. The IDE has no timer for a plugin, so the answer that came while the user only read was not taken until their next key: the step nobody wrote stayed without its underline. The plugin now asks for the call it needs.

**open a project of 2502 specifications in 50 folders (names `TC_00000.spec` to `TC_02499.spec`) and open the **Gauge** tool window; wait for the plugin to read the project (5 s here)**

- ✅ the IDE did not stop the plugin: no notification says crashed, exceeded its budget or disabled
- ✅ the tool window counts all 2502 specifications

![A project of 2,500 specifications](153-mid-project.png)

**in the Gauge tool window, open the folder `module-07` (double click)**

- ✅ before, the tree shows the folders and no specification: a project this large is sent folder by folder
- ✅ the folder then shows its specifications (the tree draws the rows in view), within 5 s

![A project of 2,500 specifications](154-mid-project-folder.png)

**open the first specification of the folder (double click)**

- ✅ its 4 scenarios are shown under it, and the plugin is still running

![A project of 2,500 specifications](155-mid-project-spec.png)

**open one of the specifications**

- ✅ it has its colours, and the plugin is still running
- ✅ its step that nobody wrote is underlined without a key being pressed, and the steps the project implements are not

![A project of 2,500 specifications](156-mid-project-file.png)

**open the **Gauge Mind Map** tool window**

- ✅ the map is drawn within a minute, by folder, and the plugin is still running

![A project of 2,500 specifications](157-mid-project-map.png)

**close the IDE, start it again on the same project and open the Gauge tool window (2 s here until the count is whole)**

- ✅ all 2502 specifications are there within a minute, from the cache of the session before, and the plugin runs

![A project of 2,500 specifications](158-mid-project-again.png)
