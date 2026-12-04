// The plugin in OpenIDEA's own window: installs the package the way a user does, uses each
// feature, checks what the window shows and takes its picture.
//
//   node integration/desktop/run.js
//
// What is real: the OpenIDEA desktop application (built from its source, tag v0.1.57), its
// window, its editor, its plugin host, the packaged plugin (plugin.toml + dist/plugin.wasm
// + web/). What is not: `gauge` is a stand-in script (./gauge), the screen is a virtual one
// (Xvfb), and the clicks and keys come from WebDriver (tauri-driver + WebKitWebDriver).
//
// Needs, once: the application built (`cargo build -p openidea` in the OpenIDEA checkout
// with CARGO_TARGET_DIR=integration/target), its frontend's dependencies (`pnpm install`),
// `cargo install tauri-driver`, and the packages webkit2gtk-driver and xvfb.
const fs = require("fs");
const path = require("path");
const { spawn, spawnSync } = require("child_process");
const { Session, sleep, KEY } = require("./webdriver.js");

const REPO = path.join(__dirname, "..", "..");
const OPENIDEA = process.env.OPENIDEA_SRC ?? "/home/user/l0ng-ai/openidea-v0.1.57";
const APP = path.join(REPO, "integration", "target", "debug", "openidea");
// Outside the repository: inside it the IDE would show this repository's git state on the project.
const WORK = path.join(require("os").tmpdir(), "gauge-desktop");
const OUT = path.join(REPO, "docs", "desktop-ide");
const PROJECT = path.join(WORK, "shop");
const PACKAGE = path.join(WORK, "gauge-plugin");
const DRIVER = "http://127.0.0.1:4455";
const DISPLAY = ":78";
const PLUGIN = "sj96.gauge";

const children = [];
const start = (command, args, options = {}) => {
  const child = spawn(command, args, { stdio: "ignore", detached: true, ...options });
  children.push(child);
  return child;
};
const stopAll = () => {
  for (const child of children.reverse()) {
    try {
      process.kill(-child.pid, "SIGTERM");
    } catch {
      /* already gone */
    }
  }
};
const reachable = async (url) => {
  try {
    await fetch(url);
    return true;
  } catch {
    return false;
  }
};
const until = async (what, test, ms = 60000) => {
  const started = Date.now();
  while (!(await test())) {
    if (Date.now() - started > ms) throw new Error(`${what}: not after ${ms / 1000} s`);
    await sleep(250);
  }
};

// ---------------------------------------------------------------- the record

const scenes = [];
let scene = null;
let pictures = 0;
const heading = (id, title, why) => {
  scene = { id, title, why, steps: [] };
  scenes.push(scene);
  console.log(`\n${id} ${title}`);
};
/** One step a user takes: what they did, what must be true after it, and its picture. */
const step = async (s, did, checks, picture) => {
  const entry = { did, checks: [], picture: null };
  for (const [name, ok, got] of checks) {
    entry.checks.push({ name, ok: !!ok, got: ok ? "" : String(got ?? "").slice(0, 300) });
    console.log(`  ${ok ? "✓" : "✗"} ${name}${ok ? "" : ` — got: ${String(got ?? "").slice(0, 300)}`}`);
  }
  if (picture) {
    pictures += 1;
    entry.picture = `${String(pictures).padStart(2, "0")}-${picture}.png`;
    await s.shot(path.join(OUT, entry.picture));
  }
  scene.steps.push(entry);
};

// ---------------------------------------------------------------- the window

/** Runs one of the IDE's own actions, as its menus and Search Everywhere do. */
const action = (s, id, arg) => s.run('import("/src/platform/actions.ts").then((m) => m.executeAction(arguments[0], arguments[1] ?? undefined));', id, arg ?? null);
const text = (s, css) => s.run("return [...document.querySelectorAll(arguments[0])].map((e) => e.innerText || e.textContent || '').join('\\n');", css);
const count = (s, css) => s.run("return document.querySelectorAll(arguments[0]).length;", css);
const body = (s) => s.run("return document.body.innerText;");
const stripe = (view) => `[data-stripe-button="plugin.${PLUGIN}.${view}"]`;
const pane = (view) => `[data-toolwindow="plugin.${PLUGIN}.${view}"]`;

/** Opens a tool window of the plugin unless it is open already. */
const openPane = async (s, view) => {
  if (!(await count(s, pane(view)))) await s.click(stripe(view));
  await s.wait(pane(view));
};
const closePane = async (s, view) => {
  if (await count(s, pane(view))) await s.click(stripe(view));
};
/** Works inside the plugin page whose address has `page`, then returns to the window. */
const inPage = async (s, page, work) => {
  // The one on screen: a closed tool window keeps its page alive, without a size.
  const visible = () =>
    s.run(
      "const all = [...document.querySelectorAll('iframe')]; const i = all.findIndex((f) => f.src.includes(arguments[0]) && f.getBoundingClientRect().width > 0); if (i < 0) return null; const r = all[i].getBoundingClientRect(); return [i, r.left, r.top];",
      `web/${page}/`,
    );
  await until(`the page ${page}`, async () => (await visible()) != null, 20000);
  const [index, left, top] = await visible();
  await s.frame((await s.find("iframe"))[index]);
  // Pointer positions are the window's; the page measures from its own corner.
  s.offset = [left, top];
  try {
    return await work();
  } finally {
    s.offset = [0, 0];
    await s.frame(null);
  }
};
const openFile = async (s, folders, file) => {
  if (!(await count(s, '[data-toolwindow="project"]'))) await s.click('[data-stripe-button="project"]');
  for (const name of [...folders, file]) {
    if (name !== file && (await s.run("return [...document.querySelectorAll('[role=treeitem]')].some((e) => e.innerText.trim() === arguments[0] && e.getAttribute('aria-expanded') === 'true');", name))) continue;
    await s.run(
      "const e = [...document.querySelectorAll('[role=treeitem]')].find((e) => e.innerText.trim() === arguments[0]); e.scrollIntoView({ block: 'nearest' });",
      name,
    );
    const at = await s.run("const e = [...document.querySelectorAll('[role=treeitem]')].find((e) => e.innerText.trim() === arguments[0]); const r = e.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];", name);
    await s.clickAt(at[0], at[1], { count: 2 });
    await sleep(700);
  }
  await s.wait(".cm-content");
};
const launch = async () => {
  const s = await Session.start(DRIVER, APP, [PROJECT]);
  await s.wait("body", "shop", 60000);
  return s;
};

// ---------------------------------------------------------------- the scenes

async function main() {
  if (!fs.existsSync(APP)) {
    console.log(`OpenIDEA is not built: ${APP} is missing. See the top of this file.`);
    process.exit(2);
  }
  // A clean machine every time: no settings, no plugin, an untouched copy of the project.
  fs.rmSync(WORK, { recursive: true, force: true });
  fs.rmSync(OUT, { recursive: true, force: true });
  for (const dir of ["config", "data", "local", "bin", "xdg/data", "xdg/cache", "xdg/config"]) fs.mkdirSync(path.join(WORK, dir), { recursive: true });
  fs.mkdirSync(OUT, { recursive: true });
  fs.cpSync(path.join(REPO, "tools", "visual", "shop"), PROJECT, { recursive: true });
  for (const name of ["plugin.toml", "settings.schema.json", "README.md", "dist", "icons", "languages", "mcp", "snippets", "templates", "web"])
    if (fs.existsSync(path.join(REPO, name))) fs.cpSync(path.join(REPO, name), path.join(PACKAGE, name), { recursive: true });
  fs.symlinkSync(path.join(__dirname, "gauge"), path.join(WORK, "bin", "gauge"));
  const calls = path.join(WORK, "gauge-calls.log");

  const env = {
    ...process.env,
    DISPLAY,
    OPENIDEA_CONFIG_DIR: path.join(WORK, "config"),
    OPENIDEA_DATA_DIR: path.join(WORK, "data"),
    OPENIDEA_LOCAL_DATA_DIR: path.join(WORK, "local"),
    // The window's own memory (open tabs, tool windows) is the webview's storage.
    XDG_DATA_HOME: path.join(WORK, "xdg", "data"),
    XDG_CACHE_HOME: path.join(WORK, "xdg", "cache"),
    XDG_CONFIG_HOME: path.join(WORK, "xdg", "config"),
    PATH: `${path.join(WORK, "bin")}:${process.env.PATH}`,
    GAUGE_STUB_LOG: calls,
    NO_PROXY: "localhost,127.0.0.1",
    no_proxy: "localhost,127.0.0.1",
    WEBKIT_DISABLE_COMPOSITING_MODE: "1",
  };
  start("Xvfb", [DISPLAY, "-screen", "0", "1600x1000x24"]);
  // A debug build of the application loads its frontend from the dev server.
  if (!(await reachable("http://localhost:1420/"))) start(path.join(OPENIDEA, "node_modules", ".bin", "vite"), ["--port", "1420", "--strictPort"], { cwd: OPENIDEA });
  await until("the frontend server", () => reachable("http://localhost:1420/"));
  start("dbus-run-session", ["--", "tauri-driver", "--port", "4455", "--native-port", "4456"], { env, cwd: WORK });
  await until("tauri-driver", () => reachable(`${DRIVER}/status`));

  let s = await launch();
  try {
    // ------------------------------------------------------------ D1
    heading("D1", "Install the plugin from disk", "A user gets the package folder and installs it: the IDE must say what the plugin may do, install it, and show it running.");
    await s.clickText("Trust Project");
    await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
    await action(s, "plugins.installFromDisk", PACKAGE);
    await s.wait("body", "Install Gauge");
    const consent = await body(s);
    await step(
      s,
      "Open the project, run **Install Plugin from Disk…** on the package folder (the folder dialog of the operating system is skipped: the action is given the folder).",
      [
        ["The IDE asks before installing: “Install Gauge <version>?”", /Install Gauge \d+\.\d+\.\d+\?/.test(consent), consent.slice(-400)],
        ["It lists running `gauge` as a permission", consent.includes("process:gauge"), ""],
        ["It lists reading the project, the editor, events and storage", ["project.read", "editor.read", "events", "storage"].every((c) => consent.includes(c)), ""],
      ],
      "install-consent",
    );
    await s.click("[role=dialog] input[type=checkbox], [role=dialog] [role=checkbox], input[type=checkbox]");
    await s.clickText("Install");
    await s.wait("body", "Installed Gauge", 30000);
    await s.wait(stripe("specs"));
    const buttons = await s.run("return [...document.querySelectorAll('[data-stripe-button]')].map((e) => e.getAttribute('data-stripe-button'));");
    await step(
      s,
      "Allow the optional permission and press **Install**.",
      [
        ["The IDE reports “Installed Gauge <version>”", (await body(s)).includes("Installed Gauge"), ""],
        ["No error is reported", !(await body(s)).includes("Could not install"), (await body(s)).slice(-300)],
        ["The plugin's tool windows appear: Gauge, Gauge Mind Map, Gauge Run Options", ["specs", "mindmap", "run-options"].every((v) => buttons.includes(`plugin.${PLUGIN}.${v}`)), buttons.join(" ")],
      ],
      "installed",
    );
    const main = await s.cmd("GET", "/window");
    await action(s, "plugins.settings");
    await until("the settings window", async () => (await s.windows()).length > 1, 20000);
    await s.window((await s.windows()).find((handle) => handle !== main));
    await s.wait("body", "Marketplace", 30000);
    await s.clickText("Installed");
    await s.wait("body", "Running", 20000);
    const settings = await body(s);
    await step(
      s,
      "Open **Settings › Plugins › Installed**.",
      [
        ["Gauge is listed with its version and the state Running", /Gauge\s+\d+\.\d+\.\d+\s+sj96\s+Running/.test(settings), settings.slice(0, 400)],
        ["Its id is sj96.gauge", settings.includes("sj96.gauge"), ""],
      ],
      "settings-plugins",
    );
    await s.cmd("DELETE", "/window");
    await s.window(main);

    // ------------------------------------------------------------ D2
    heading("D2", "Run right after installing", "The IDE reads a plugin's run configurations when it opens a project. Until then a run cannot start: the user must be told what to do, not shown an internal error.");
    await openPane(s, "specs");
    await s.wait(pane("specs"), "Thanh toán đơn hàng", 20000);
    await s.click(`${pane("specs")} button[aria-label^="Run"], ${pane("specs")} button[title^="Run"]`);
    await s.wait("body", "run configurations", 15000).catch(() => {});
    const early = await body(s);
    await step(
      s,
      "Open the **Gauge** tool window and press ▶ **Run all** without reopening the project.",
      [
        ["The plugin explains: reopen the project, then run again", early.includes("Reopen the project"), early.slice(-500)],
        ["The IDE's internal error is not what the user reads", !early.includes("no owned run configuration"), ""],
      ],
      "run-before-reopen",
    );

    await s.end();
    s = await launch();

    // ------------------------------------------------------------ D3
    heading("D3", "A specification in the editor", "Opening a .spec file: colours tell headings, tags, parameters and tables apart; each scenario can be run from the gutter; each step shows whether it has an implementation.");
    await closePane(s, "specs");
    await openFile(s, ["specs", "orders"], "checkout.spec");
    await s.wait("button.cm-plugin-gutter-action", null, 30000);
    await s.wait("button.cm-plugin-mapping-button", null, 30000);
    await sleep(1500);
    const colours = await s.run("const seen = new Set(); for (const e of document.querySelectorAll('.cm-content .cm-line span')) seen.add(getComputedStyle(e).color); return [...seen];");
    const runs = await s.run("return [...document.querySelectorAll('button.cm-plugin-gutter-action')].map((b) => b.getAttribute('aria-label'));");
    const lenses = await text(s, ".cm-openidea-lensAction");
    const tab = await text(s, "[role=tab][aria-selected=true]");
    await step(
      s,
      "Open `specs/orders/checkout.spec` from the Project tree.",
      [
        ["The file opens in the code editor (code is the default mode)", (await count(s, ".cm-content")) === 1 && tab.includes("checkout.spec"), tab],
        ["The text has at least 5 different colours", colours.length >= 5, colours.join(" ")],
        ["The gutter has ▶ for the specification and for the scenarios in view", runs.some((r) => r.startsWith("Run specification")) && runs.filter((r) => r.startsWith("Run scenario")).length >= 3, runs.join(" | ")],
        ["Steps carry an implementation marker in the gutter", (await count(s, "button.cm-plugin-mapping-button")) >= 5, await count(s, "button.cm-plugin-mapping-button")],
        ["Run and Debug are offered above headings", lenses.includes("Run") && lenses.includes("Debug"), lenses.slice(0, 80)],
      ],
      "editor",
    );
    const stepAt = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('* Kiểm tra hạng')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 120), Math.round(r.top + r.height / 2)];");
    await s.hover(stepAt[0] - 40, stepAt[1] + 60);
    await s.hover(stepAt[0], stepAt[1]);
    await s.wait(".cm-tooltip", null, 8000).catch(() => {});
    const tip = await text(s, ".cm-tooltip");
    await step(
      s,
      "Rest the pointer on the step `* Kiểm tra hạng <tier> của khách <name>`.",
      [["A tooltip names the implementation and its file", /src\/test\/java\/.+\.java/.test(tip), tip.slice(0, 300) || "no tooltip"]],
      "hover",
    );
    await s.hover(700, 20);

    // ------------------------------------------------------------ D4
    heading("D4", "Preview mode", "The same file as its reader sees it: values of the data table filled in, a row to choose. Beside the code, or in a tab of its own with a switch back to the code.");
    await s.click('button[aria-label="Gauge: Preview Specification"]');
    await s.wait(pane("preview-panel"));
    const preview = await inPage(s, "preview", async () => {
      await s.wait(".scenario", null, 20000);
      await sleep(800);
      return { scenarios: await count(s, ".scenario"), title: await text(s, ".bar .title"), all: await body(s) };
    });
    await step(
      s,
      "Press **Gauge: Preview Specification** at the top right of the editor.",
      [
        ["The preview opens beside the code, on the same file", preview.title.includes("checkout.spec") && (await count(s, ".cm-content")) === 1, preview.title],
        ["It shows the 3 scenarios of the file", preview.scenarios === 3, preview.scenarios],
        ["Parameters are replaced by the values of a data row", preview.all.includes("an@example.com") && preview.all.includes("An Nguyen"), preview.all.slice(0, 300)],
      ],
      "preview-beside-code",
    );
    const row = await inPage(s, "preview", async () => {
      const before = await s.run("return document.querySelector('.rowbar input').value;");
      await s.click(".rowbar .nav .btn.step:last-of-type");
      await sleep(900);
      return { before, after: await s.run("return document.querySelector('.rowbar input').value;"), all: await body(s) };
    }).catch((e) => ({ before: "", after: String(e), all: "" }));
    await step(
      s,
      "Press **›** (next row) in the row bar.",
      [
        ["The preview moves to row 2", row.before === "1" && row.after === "2", `${row.before} → ${row.after}`],
        ["The steps now read with the values of row 2", row.all.includes("binh@example.com"), row.all.slice(0, 300)],
      ],
      "preview-next-row",
    );
    await closePane(s, "preview-panel");
    await s.click("[role=tab][aria-selected=true]", "checkout.spec", { button: 2 });
    await s.clickText("Open With", "[role=menuitem], [role=menu] *");
    await s.clickText("Gauge Preview", "[role=menuitem], [role=menu] *");
    const own = await inPage(s, "preview", async () => {
      await s.wait(".seg.mode", null, 20000);
      await sleep(800);
      return { scenarios: await count(s, ".scenario"), mode: await text(s, ".seg.mode") };
    });
    await step(
      s,
      "Right-click the editor tab and choose **Open With › Gauge Preview**.",
      [
        ["The preview fills a tab of its own, with a Code / Preview switch", own.mode.includes("Code") && own.mode.includes("Preview"), own.mode],
        ["It shows the 3 scenarios", own.scenarios === 3, own.scenarios],
      ],
      "preview-own-tab",
    );
    await inPage(s, "preview", () => s.click(".seg.mode .code"));
    await s.wait(".cm-content", null, 15000);
    await sleep(800);
    await step(s, "Press **Code** in the preview's top bar.", [["The code editor is shown again, on the same file", (await text(s, "[role=tab][aria-selected=true]")).includes("checkout.spec") && (await count(s, "button.cm-plugin-gutter-action")) >= 1, await text(s, "[role=tab][aria-selected=true]")]], "back-to-code");

    // ------------------------------------------------------------ D5
    heading("D5", "The Gauge tool window", "Every specification of the project with its scenarios, to browse and to run from.");
    await openPane(s, "specs");
    await s.wait(pane("specs"), "Thanh toán đơn hàng", 20000);
    const tree = await text(s, pane("specs"));
    await step(
      s,
      "Open the **Gauge** tool window.",
      [
        ["It lists the 6 specifications of the project by their headings", ["Đăng nhập", "Hồ sơ cá nhân", "Đăng ký tài khoản", "Thanh toán đơn hàng", "Mã giảm giá", "Hoàn tiền"].every((n) => tree.includes(n)), tree.slice(0, 300)],
        ["It counts them: 6 specifications, 15 scenarios", tree.includes("6 specifications, 15 scenarios"), tree.slice(-80)],
      ],
      "gauge-tree",
    );

    // ------------------------------------------------------------ D6
    heading("D6", "Run a scenario", "▶ in the gutter runs that scenario with the active run options; the results come back into the IDE's test tree.");
    await s.click("button.cm-plugin-gutter-action[aria-label^=\"Run scenario 'Áp dụng\"]");
    await until("the call of gauge", () => fs.existsSync(calls) && /^run /m.test(fs.readFileSync(calls, "utf8")), 30000).catch(() => {});
    await sleep(4000);
    const called = fs.existsSync(calls) ? fs.readFileSync(calls, "utf8").split("\n").filter((l) => l.startsWith("run ")) : [];
    await s.wait('[data-toolwindow="run"]', "passed", 20000).catch(() => {});
    const after = await text(s, '[data-toolwindow="run"]');
    await step(
      s,
      "Press ▶ in the gutter at the scenario “Áp dụng ưu đãi theo hạng thành viên”. (The stand-in `gauge` answers every run with the same recorded events: three scenarios of this specification, one failing.)",
      [
        ["The IDE starts `gauge run … specs/orders/checkout.spec:9`", called.some((c) => c.includes("specs/orders/checkout.spec:9")), called.join(" | ") || "gauge was not called"],
        ["The run asks for machine-readable output", called.some((c) => c.includes("--machine-readable")), called.join(" | ")],
        ["The IDE's Run tool window opens a tab “Gauge: Specifications”", after.includes("Gauge: Specifications"), after.slice(0, 200) || "no Run tool window"],
        ["Its test tree reads the results the run reported: 2 passed, 1 failing", /1 failing/.test(after) && /2 passed/.test(after), after.slice(0, 400)],
        ["The failing scenario “Gửi email xác nhận” is listed under its specification", after.includes("Thanh toán đơn hàng") && after.includes("Gửi email xác nhận"), after.slice(0, 400)],
      ],
      "run-scenario",
    );

    // ------------------------------------------------------------ D7
    heading("D7", "Run options", "The arguments of `gauge run` are chosen once, in a page, and apply to every run.");
    await closePane(s, "specs");
    await openPane(s, "run-options");
    const icon = await s.run(
      "const b = document.querySelector(arguments[0]); const i = b && b.querySelector('img, svg'); if (!i) return false; const r = i.getBoundingClientRect(); return r.width >= 12 && (i.tagName === 'IMG' ? i.naturalWidth > 0 : i.querySelectorAll('path, circle, rect').length > 0);",
      stripe("run-options"),
    );
    const options = await inPage(s, "run", async () => {
      await s.wait(".cmd, .command", null, 20000);
      const before = await text(s, ".cmd, .command");
      await s.click("label", "Run in parallel");
      await sleep(900);
      return { before, after: await text(s, ".cmd, .command"), all: await body(s) };
    });
    options.icon = icon;
    await step(
      s,
      "Open **Gauge Run Options** and tick **Run in parallel**.",
      [
        ["The page shows the profile in use and the command line", options.all.includes("Default") && options.before.includes("gauge run"), options.before],
        ["The command line gains `--parallel`", options.after.includes("--parallel") && !options.before.includes("--parallel"), options.after],
        ["The tool window's button in the side bar shows its icon", options.icon, "the icon has no size or no shapes"],
        ["The environments of the project are offered (ci, default, staging)", ["ci", "default", "staging"].every((e) => options.all.includes(e)), ""],
      ],
      "run-options",
    );
    await closePane(s, "run-options");
    await sleep(600);
    fs.writeFileSync(calls, "");
    await s.click("button.cm-plugin-gutter-action[aria-label^=\"Run scenario 'Áp dụng\"]");
    await until("the call of gauge", () => /^run /m.test(fs.readFileSync(calls, "utf8")), 30000).catch(() => {});
    await sleep(2500);
    const parallel = fs.readFileSync(calls, "utf8").trim();
    await step(s, "Run the same scenario again from the gutter.", [["`gauge run` now carries `--parallel`", parallel.includes("--parallel") && parallel.includes("checkout.spec:9"), parallel || "gauge was not called"]], "run-with-options");

    // ------------------------------------------------------------ D8
    heading("D8", "The mind map", "The whole project at a glance: specifications, their scenarios and tags.");
    await openPane(s, "mindmap");
    const map = await inPage(s, "mindmap", async () => {
      await s.wait(".node.spec", null, 20000);
      await sleep(1200);
      return { specs: await count(s, ".node.spec"), counts: await text(s, ".counts") };
    });
    await step(
      s,
      "Open the **Gauge Mind Map** tool window.",
      [
        ["The map draws the 6 specifications", map.specs === 6, map.specs],
        ["It counts the scenarios shown (15 of 15)", /15 of 15|15/.test(map.counts), map.counts],
      ],
      "mind-map",
    );
    await closePane(s, "mindmap");

    // ------------------------------------------------------------ D9
    heading("D9", "Completion while writing a step", "Typing a step offers the steps the project already has, so wording stays consistent.");
    const end = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('* Hoá đơn hiển thị')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 300), Math.round(r.top + r.height / 2)];");
    await s.clickAt(end[0], end[1]);
    await s.keys(`${KEY.end}${KEY.enter}* Ki`);
    await s.chord(KEY.control, " ");
    await s.wait(".cm-tooltip-autocomplete", null, 10000).catch(() => {});
    const offered = await text(s, ".cm-tooltip-autocomplete");
    await step(
      s,
      "Put the caret after a step, start a new line with `* Ki` and press Ctrl+Space.",
      [["The existing step “Kiểm tra hạng <tier> của khách <name>” is offered", offered.includes("Kiểm tra hạng"), offered.slice(0, 300) || "no completion list"]],
      "completion",
    );
    await s.keys(KEY.escape);
  } catch (error) {
    console.log(`  ✗ ${scene?.id ?? "start"}: the scene stopped — got: ${String(error.message ?? error).slice(0, 300)}`);
    scene?.steps.push({ did: "The scene stopped before its end.", checks: [{ name: "The scene runs to its end", ok: false, got: String(error.message ?? error) }], picture: null });
    await s.frame(null).catch(() => {});
    pictures += 1;
    const name = `${String(pictures).padStart(2, "0")}-stopped.png`;
    await s.shot(path.join(OUT, name)).then(() => (scenes[scenes.length - 1].steps.at(-1).picture = name)).catch(() => {});
  } finally {
    await s.end();
    stopAll();
  }

  // -------------------------------------------------------------- the page of pictures
  const all = scenes.flatMap((sc) => sc.steps.flatMap((st) => st.checks));
  const passed = all.filter((c) => c.ok).length;
  const version = (fs.readFileSync(path.join(REPO, "plugin.toml"), "utf8").match(/^version = "(.*)"/m) ?? [])[1];
  const md = [];
  md.push("# The plugin in OpenIDEA's window", "");
  md.push(`**${passed}/${all.length} checks passed** — plugin ${version}, OpenIDEA 0.1.57 (debug build from source), ${new Date().toISOString().slice(0, 10)}.`, "");
  md.push(
    "Every picture below is the window of the OpenIDEA desktop application itself, with the packaged plugin installed in it. Nothing is drawn or mocked up.",
    "",
    "Not real: `gauge` is a stand-in script that prints the events of a recorded run (`integration/desktop/gauge`), the screen is a virtual one (1600×1000), and clicks and keys are sent through WebDriver. The operating system's folder dialog of *Install Plugin from Disk…* is skipped: the IDE's action is given the folder.",
    "",
    "Written by `node integration/desktop/run.js`.",
    "",
  );
  for (const sc of scenes) {
    md.push(`## ${sc.id} ${sc.title}`, "", sc.why, "");
    for (const st of sc.steps) {
      md.push(`**${st.did}**`, "");
      for (const c of st.checks) md.push(`- ${c.ok ? "✅" : "❌"} ${c.name}${c.ok ? "" : ` — got: \`${c.got.replace(/`/g, "'").replace(/\s+/g, " ")}\``}`);
      md.push("");
      if (st.picture) md.push(`![${sc.title}](${st.picture})`, "");
    }
  }
  fs.writeFileSync(path.join(OUT, "README.md"), md.join("\n"));
  // For the test report: which pictures belong to which scene.
  fs.writeFileSync(path.join(OUT, "scenes.json"), `${JSON.stringify(scenes.map((sc) => ({ title: `${sc.id} ${sc.title}`, pictures: sc.steps.filter((st) => st.picture).map((st) => ({ file: st.picture, did: st.did })) })), null, 1)}\n`);
  console.log(`\n${passed}/${all.length} checks passed → docs/desktop-ide/README.md`);
  process.exit(passed === all.length ? 0 : 1);
}

process.on("SIGINT", () => {
  stopAll();
  process.exit(130);
});
main().catch((error) => {
  console.error(error);
  stopAll();
  process.exit(1);
});
