# The plugin in OpenIDEA's window

**39/39 checks passed** — plugin 0.4.2, OpenIDEA 0.1.57 (debug build from source), 2026-12-04.

Every picture below is the window of the OpenIDEA desktop application itself, with the packaged plugin installed in it. Nothing is drawn or mocked up.

Not real: `gauge` is a stand-in script that prints the events of a recorded run (`integration/desktop/gauge`), the screen is a virtual one (1600×1000), and clicks and keys are sent through WebDriver. The operating system's folder dialog of *Install Plugin from Disk…* is skipped: the IDE's action is given the folder.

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
- ✅ The plugin's tool windows appear: Gauge, Gauge Mind Map, Gauge Run Options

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
- ✅ The text has at least 5 different colours
- ✅ The gutter has ▶ for the specification and for the scenarios in view
- ✅ Steps carry an implementation marker in the gutter
- ✅ Run and Debug are offered above headings

![A specification in the editor](05-editor.png)

**Rest the pointer on the step `* Kiểm tra hạng <tier> của khách <name>`.**

- ✅ A tooltip names the implementation and its file

![A specification in the editor](06-hover.png)

## D4 Preview mode

The same file as its reader sees it: values of the data table filled in, a row to choose. Beside the code, or in a tab of its own with a switch back to the code.

**Press **Gauge: Preview Specification** at the top right of the editor.**

- ✅ The preview opens beside the code, on the same file
- ✅ It shows the 3 scenarios of the file
- ✅ Parameters are replaced by the values of a data row

![Preview mode](07-preview-beside-code.png)

**Press **›** (next row) in the row bar.**

- ✅ The preview moves to row 2
- ✅ The steps now read with the values of row 2

![Preview mode](08-preview-next-row.png)

**Right-click the editor tab and choose **Open With › Gauge Preview**.**

- ✅ The preview fills a tab of its own, with a Code / Preview switch
- ✅ It shows the 3 scenarios

![Preview mode](09-preview-own-tab.png)

**Press **Code** in the preview's top bar.**

- ✅ The code editor is shown again, on the same file

![Preview mode](10-back-to-code.png)

## D5 The Gauge tool window

Every specification of the project with its scenarios, to browse and to run from.

**Open the **Gauge** tool window.**

- ✅ It lists the 6 specifications of the project by their headings
- ✅ It counts them: 6 specifications, 15 scenarios

![The Gauge tool window](11-gauge-tree.png)

## D6 Run a scenario

▶ in the gutter runs that scenario with the active run options; the results come back into the IDE's test tree.

**Press ▶ in the gutter at the scenario “Áp dụng ưu đãi theo hạng thành viên”. (The stand-in `gauge` answers every run with the same recorded events: three scenarios of this specification, one failing.)**

- ✅ The IDE starts `gauge run … specs/orders/checkout.spec:9`
- ✅ The run asks for machine-readable output
- ✅ The IDE's Run tool window opens a tab “Gauge: Specifications”
- ✅ Its test tree reads the results the run reported: 2 passed, 1 failing
- ✅ The failing scenario “Gửi email xác nhận” is listed under its specification

![Run a scenario](12-run-scenario.png)

## D7 Run options

The arguments of `gauge run` are chosen once, in a page, and apply to every run.

**Open **Gauge Run Options** and tick **Run in parallel**.**

- ✅ The page shows the profile in use and the command line
- ✅ The command line gains `--parallel`
- ✅ The tool window's button in the side bar shows its icon
- ✅ The environments of the project are offered (ci, default, staging)

![Run options](13-run-options.png)

**Run the same scenario again from the gutter.**

- ✅ `gauge run` now carries `--parallel`

![Run options](14-run-with-options.png)

## D8 The mind map

The whole project at a glance: specifications, their scenarios and tags.

**Open the **Gauge Mind Map** tool window.**

- ✅ The map draws the 6 specifications
- ✅ It counts the scenarios shown (15 of 15)

![The mind map](15-mind-map.png)

## D9 Completion while writing a step

Typing a step offers the steps the project already has, so wording stays consistent.

**Put the caret after a step, start a new line with `* Ki` and press Ctrl+Space.**

- ✅ The existing step “Kiểm tra hạng <tier> của khách <name>” is offered

![Completion while writing a step](16-completion.png)
