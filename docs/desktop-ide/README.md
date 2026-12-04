# The plugin in OpenIDEA's window

**60/60 checks passed** — plugin 0.5.0, OpenIDEA 0.1.57 (debug build from source), 2026-12-04.

Every picture below is the window of the OpenIDEA desktop application itself, with the packaged plugin installed in it. Nothing is drawn or mocked up.

Gauge is real too: the `gauge` CLI (with its Java runner, html-report and json-report, installed by `integration/gauge/setup.sh`) runs the specifications of `integration/gauge/project`, and what the IDE shows of a run is checked against Gauge's own json-report and html-report.

Not real: the screen is a virtual one (1600×1000), and clicks and keys are sent through WebDriver (xdotool in the operating system's save dialog). The operating system's folder dialog of *Install Plugin from Disk…* is skipped: the IDE's action is given the folder. The picture of the html-report is the report opened in Chromium, not the IDE's window.

Written by `node integration/desktop/run.js`.

## D1 Install the plugin from disk

A user gets the package folder and installs it: the IDE must say what the plugin may do, install it, and show it running.

**Open the project, run **Install Plugin from Disk…** on the package folder (the folder dialog of the operating system is skipped: the action is given the folder).**

- ✅ The IDE asks before installing: “Install Gauge <version>?”
- ✅ It lists running `gauge` as a permission
- ✅ It lists reading the project, the editor, events and storage

![Install the plugin from disk](01-install-consent.png)

**Allow the optional permission and press **Install**.**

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
- ✅ Steps carry an implementation marker in the gutter
- ✅ Run and Debug are offered above headings
- ✅ `.spec` files carry the plugin's file icon (the Gauge mark) in the Project tree

![A specification in the editor](05-editor.png)

**Rest the pointer on the step `* Apply the <tier> discount`.**

- ✅ A tooltip names the implementation and its file

![A specification in the editor](06-hover.png)

## D4 Preview mode

The same file as its reader sees it: values of the data table filled in, a row to choose. Beside the code, or in a tab of its own with a switch back to the code.

**Press **Gauge: Preview Specification** at the top right of the editor.**

- ✅ The preview opens beside the code, on the same file
- ✅ It shows the 2 scenarios of the file
- ✅ Parameters are replaced by the values of row 1 of customers.csv (An, gold, 1200)

![Preview mode](07-preview-beside-code.png)

**Press **›** (next row) in the row bar.**

- ✅ The preview moves to row 2
- ✅ The steps now read with the values of row 2 (Binh, silver, 480)

![Preview mode](08-preview-next-row.png)

**Right-click the editor tab and choose **Open With › Gauge Preview**.**

- ✅ The preview fills a tab of its own, with a Code / Preview switch
- ✅ It shows the 2 scenarios

![Preview mode](09-preview-own-tab.png)

**Press **Code** in the preview's top bar.**

- ✅ The code editor is shown again, on the same file

![Preview mode](10-back-to-code.png)

## D5 The Gauge tool window

Every specification of the project, to browse and to run from. Two specifications of this project are both headed “Login” (specs/account and specs/admin): the tree must tell them apart.

**Open the **Gauge** tool window.**

- ✅ Specifications are grouped by folder: specs › account, admin, orders
- ✅ Each specification shows its heading with its file name beside it
- ✅ The two “Login” specifications are two rows, one under account and one under admin
- ✅ Specification rows carry the Gauge file icon
- ✅ The tool window's button in the side bar shows the Gauge mark
- ✅ It counts them: 4 specifications, 7 scenarios

![The Gauge tool window](11-gauge-tree.png)

## D6 Run with real Gauge

▶ runs the specifications with the real `gauge` CLI. The console shows the log as Gauge prints it for people (not JSON), the IDE's test tree is built from that log, and it must agree with what Gauge's own json-report and html-report say of the same run.

**Press ▶ **Run All** in the Gauge tool window: `gauge run` executes the 4 specifications with the Java runner. Then **Show Passed** in the IDE's test tree.**

- ✅ The IDE's Run tool window opens a tab “Gauge: Specifications”
- ✅ Gauge's json-report of this run exists: 11 scenario runs, 10 passed, 1 failed
- ✅ The test tree shows the same totals as the json-report
- ✅ Both “Login” specifications are in the tree, each named with its file
- ✅ Every specification of the json-report is a suite of the tree

![Run with real Gauge](12-run-all-real-gauge.png)

**Select the failing test “Refund more than was paid” in the test tree.**

- ✅ Its output is the log Gauge printed, readable: the failed step and the error message
- ✅ No JSON events in the console
- ✅ The json-report names the same scenario as the failed one

![Run with real Gauge](13-failed-test-log.png)

**Open Gauge's own html-report of that run (`reports/html-report/index.html`) in a browser. (This picture is the report in Chromium, not the IDE's window.)**

- ✅ The html-report was generated by the run
- ✅ The html-report lists the specifications the tree shows: Checkout, Refund, Login
- ✅ Its totals are the tree's: 11 scenarios, 10 passed, 1 failed

![Run with real Gauge](14-html-report.png)

**Open `refund.spec` and press ▶ in the gutter at the scenario “Full refund”.**

- ✅ Gauge ran exactly that scenario (json-report: 1 scenario, passed)
- ✅ The test tree shows it passed, and nothing else

![Run with real Gauge](15-run-scenario.png)

## D7 Run options in Edit Configurations

The options of `gauge run` are the arguments of the IDE's run configuration: they are changed where the IDE keeps run configurations (Run › Edit Configurations…), in a form the plugin adds there — not in a window of the plugin's own.

**Run **Edit Configurations…** and select “Gauge: Specifications”; in the Gauge form type `smoke` in **Tags**.**

- ✅ The IDE's Run/Debug Configurations dialog lists Gauge's configurations
- ✅ The plugin's form is inside it, showing the command the configuration executes
- ✅ The environments and tags of the project are offered
- ✅ Typing the tag puts `--tags smoke` on the command line

![Run options in Edit Configurations](16-edit-configurations-form.png)

**Press **OK**, then ▶ **Run All** in the Gauge tool window again.**

- ✅ The IDE saved the configuration with the new arguments (.openidea/run.toml)
- ✅ Gauge ran only the scenarios tagged smoke (json-report: 5 runs, all passed)
- ✅ The test tree shows the same: 5 passed, none failing

![Run options in Edit Configurations](17-run-with-edited-configuration.png)

## D8 The mind map, and its export as an image

The whole project at a glance: specifications, their scenarios and tags. For a document or a chat the map is saved as an image: the whole map, not what happens to be in view.

**Open the **Gauge Mind Map** tool window.**

- ✅ The map draws the 4 specifications
- ✅ It counts the scenarios shown (7 of 7)
- ✅ The tool window's button in the side bar shows its icon

![The mind map, and its export as an image](18-mind-map.png)

**Press **Export ▾** on the map's toolbar.**

- ✅ Two kinds of image are offered: PNG and SVG

![The mind map, and its export as an image](19-mind-map-export-menu.png)

**Choose **PNG image**; in the save dialog of the operating system keep the proposed name and confirm (xdotool types the folder).**

- ✅ The IDE's save dialog wrote the file
- ✅ It is a PNG image
- ✅ It holds the whole map at twice the screen's density (wider than the tool window)
- ✅ The map says where the image was saved

![The mind map, and its export as an image](20-mind-map-exported.png)

**The exported file itself (`shop-mindmap.png`), as saved by the IDE.**


![The mind map, and its export as an image](21-mind-map-image.png)

## D9 Completion while writing a step

Typing a step offers the steps the project already has, so wording stays consistent.

**Put the caret after a step of `refund.spec`, start a new line with `* P` and press Ctrl+Space.**

- ✅ The steps and concepts of the project that start with P are offered: “Put goods worth…”, “Pay the cart”, “Pay an order of…”

![Completion while writing a step](22-completion.png)
