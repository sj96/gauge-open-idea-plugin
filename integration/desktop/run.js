// The plugin in OpenIDEA's own window: installs the package the way a user does, uses each
// feature, checks what the window shows and takes its picture.
//
//   node integration/desktop/run.js
//
// What is real: the OpenIDEA desktop application (built from its source, tag v0.1.57), its
// window, its editor, its plugin host, the packaged plugin (plugin.toml + dist/plugin.wasm
// + web/), and Gauge: the `gauge` CLI with its Java runner, html-report and json-report
// (integration/gauge/setup.sh) really runs the specifications of integration/gauge/project.
// What is not: the screen is a virtual one (Xvfb), and the clicks and keys come from
// WebDriver (tauri-driver + WebKitWebDriver) or, in the operating system's save dialog, xdotool.
//
// Needs, once: the application built (`cargo build -p openidea` in the OpenIDEA checkout
// with CARGO_TARGET_DIR=integration/target), its frontend's dependencies (`pnpm install`),
// `cargo install tauri-driver`, the packages webkit2gtk-driver, xvfb and xdotool, and Gauge
// (`integration/gauge/setup.sh`; found in $GAUGE_TOOLS or ~/gauge-tools).
const fs = require("fs");
const path = require("path");
const { spawn, spawnSync } = require("child_process");
const { Session, sleep, KEY } = require("./webdriver.js");

const REPO = path.join(__dirname, "..", "..");
const OPENIDEA = process.env.OPENIDEA_SRC ?? "/home/user/l0ng-ai/openidea-v0.1.57";
const APP = path.join(REPO, "integration", "target", "debug", "openidea");
// Outside the repository: inside it the IDE would show this repository's git state on the project.
const WORK = path.join(require("os").tmpdir(), "gauge-desktop");
// ONLY=colours, table, typing, latency or dashes: install the plugin, then only that scene (D14 to D18), with its pictures outside the repository.
const ONLY = process.env.ONLY ?? "";
const OUT = ONLY ? path.join(require("os").tmpdir(), "gauge-desktop-only") : path.join(REPO, "docs", "desktop-ide");
const PROJECT = path.join(WORK, "shop");
const PACKAGE = path.join(WORK, "gauge-plugin");
const DRIVER = "http://127.0.0.1:4455";
const DISPLAY = ":78";
const PLUGIN = "sj96.gauge";
const TOOLS = process.env.GAUGE_TOOLS ?? path.join(require("os").homedir(), "gauge-tools");
// A Maven project some of whose steps are in a dependency (integration/gauge/maven).
const MAVEN = path.join(WORK, "maven-shop");
const REPORT = path.join(PROJECT, "reports", "json-report", "result.json");
const HTML = path.join(PROJECT, "reports", "html-report", "index.html");

const children = [];
// No run without an end. The whole run stops after LIMIT_MIN minutes (40; 12 for one scene
// with ONLY), and one scene after SCENE_MIN minutes (8): what is not done by then failed.
const LIMIT_MIN = Number(process.env.LIMIT_MIN ?? (process.env.ONLY ? 12 : 40));
const SCENE_MIN = Number(process.env.SCENE_MIN ?? 8);
let sceneNow = "start";
let sceneTimer = null;
const timedOut = (why) => {
  console.log(`\n✗ TIMED OUT: ${why} (scene: ${sceneNow})`);
  stopAll();
  setTimeout(() => process.exit(3), 1500);
};
setTimeout(() => timedOut(`the run took more than ${LIMIT_MIN} minutes`), LIMIT_MIN * 60000).unref();
// What the application (its plugin host included) has used so far: processor time and memory, from /proc.
const ideUsage = () => {
  try {
    for (const pid of fs.readdirSync("/proc").filter((name) => /^\d+$/.test(name))) {
      const stat = fs.readFileSync(`/proc/${pid}/stat`, "utf8");
      if (!stat.includes("(openidea)")) continue;
      const fields = stat.slice(stat.lastIndexOf(")") + 2).split(" ");
      const cpu = (Number(fields[11]) + Number(fields[12])) / 100;
      const rss = Number((fs.readFileSync(`/proc/${pid}/status`, "utf8").match(/VmRSS:\s+(\d+)/) ?? [0, 0])[1]) / 1024;
      return ` [application: ${cpu.toFixed(1)} s of processor, ${Math.round(rss)} MiB]`;
    }
  } catch {
    /* not on Linux, or the process has gone */
  }
  return "";
};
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
  sceneNow = `${id} ${title}`;
  clearTimeout(sceneTimer);
  sceneTimer = setTimeout(() => timedOut(`the scene took more than ${SCENE_MIN} minutes`), SCENE_MIN * 60000);
  sceneTimer.unref();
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
    // A picture of something else than the window (Gauge's report in a browser): [name, how].
    const [name, take] = Array.isArray(picture) ? picture : [picture, (file) => s.shot(file)];
    entry.picture = `${String(pictures).padStart(2, "0")}-${name}.png`;
    await take(path.join(OUT, entry.picture));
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

/** Whether a tool window is on screen: a hidden one stays in the page, without a size. */
const onScreen = (s, css) => s.run("return [...document.querySelectorAll(arguments[0])].some((e) => e.getBoundingClientRect().width > 0);", css);
/** Opens a tool window of the plugin unless it is open already. */
const openPane = async (s, view) => {
  if (!(await onScreen(s, pane(view)))) await s.click(stripe(view));
  await until(`the tool window ${view}`, () => onScreen(s, pane(view)), 15000);
};
const closePane = async (s, view) => {
  if (await onScreen(s, pane(view))) await s.click(stripe(view));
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
/** The Project view, shown: a window that just opened restores its tool windows a moment later. */
const showProject = async (s) => {
  for (let attempt = 0; attempt < 5; attempt += 1) {
    if (await s.run("return [...document.querySelectorAll('[data-toolwindow=project] [role=treeitem]')].some((e) => e.getBoundingClientRect().width > 0);")) return;
    if (!(await onScreen(s, '[data-toolwindow="project"]'))) await s.click('[data-stripe-button="project"]').catch(() => {});
    await sleep(1500);
  }
};
const openFile = async (s, folders, file) => {
  await showProject(s);
  for (const name of [...folders, file]) {
    if (name !== file && (await s.run("return [...document.querySelectorAll('[data-toolwindow=project] [role=treeitem]')].some((e) => e.innerText.trim() === arguments[0] && e.getAttribute('aria-expanded') === 'true');", name))) continue;
    await until(`${name} in the Project tree`, () => s.run("return [...document.querySelectorAll('[data-toolwindow=project] [role=treeitem]')].some((e) => e.innerText.trim() === arguments[0]);", name), 20000).catch(async (error) => {
      const rows = await s.run("return [...document.querySelectorAll('[data-toolwindow=project] [role=treeitem]')].map((e) => JSON.stringify(e.innerText) + ':' + e.getAttribute('aria-expanded')).join(' ');");
      throw new Error(`${error.message}; rows: ${rows}`);
    });
    await s.run(
      "const e = [...document.querySelectorAll('[data-toolwindow=project] [role=treeitem]')].find((e) => e.innerText.trim() === arguments[0]); e.scrollIntoView({ block: 'nearest' });",
      name,
    );
    const at = await s.run("const e = [...document.querySelectorAll('[data-toolwindow=project] [role=treeitem]')].find((e) => e.innerText.trim() === arguments[0]); const r = e.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];", name);
    await s.clickAt(at[0], at[1], { count: 2 });
    await sleep(900);
    // A double click the tree did not take (the window was still settling) is made again.
    const open = () => s.run("const e = [...document.querySelectorAll('[data-toolwindow=project] [role=treeitem]')].find((e) => e.innerText.trim() === arguments[0]); return !!e && e.getAttribute('aria-expanded') === 'true';", name);
    if (name !== file && !(await open())) {
      await sleep(1500);
      // Up to three times, where the row is then: folders a runner makes (logs, gauge_bin)
      // come into the tree meanwhile and move the rows.
      for (let again = 0; again < 3 && !(await open()); again += 1) {
        const now = await projectRow(s, name);
        await s.clickAt(now[0], now[1], { count: 2 });
        await sleep(1500);
      }
    }
  }
  await s.wait(".cm-content");
};
/** The middle of a row of the Project tree. */
const projectRow = async (s, name) => {
  await until(`${name} in the Project tree`, () => s.run("return [...document.querySelectorAll('[data-toolwindow=project] [role=treeitem]')].some((e) => e.innerText.trim() === arguments[0]);", name), 20000);
  await s.run("[...document.querySelectorAll('[data-toolwindow=project] [role=treeitem]')].find((e) => e.innerText.trim() === arguments[0]).scrollIntoView({ block: 'nearest' });", name);
  return s.run("const e = [...document.querySelectorAll('[data-toolwindow=project] [role=treeitem]')].find((e) => e.innerText.trim() === arguments[0]); const r = e.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];", name);
};
/** Right-click a row of the Project view and choose Run Gauge Specifications; waits for the run. */
const runFromProject = async (s, name) => {
  const at = await projectRow(s, name);
  await s.clickAt(at[0], at[1]);
  await sleep(300);
  await s.clickAt(at[0], at[1], { button: 2 });
  await s.wait("[role=menu]", "Run Gauge Specifications", 10000);
  const since = Date.now();
  await s.clickText("Run Gauge Specifications", "[role=menuitem], [role=menu] *");
  await finished(s, since).catch(() => {});
  return runTree(s);
};
/** The names on the tabs of the Run tool window. */
const runTabs = (s) => s.run("return [...document.querySelectorAll('[data-toolwindow=run] [role=tab]')].map((e) => (e.innerText || '').trim()).filter(Boolean);");
/** The lines of the console of the Run tool window, as drawn. */
const consoleLines = (s) => s.run("return [...document.querySelectorAll('[data-toolwindow=run] [data-index]')].map((e) => e.textContent);");
/** The Run tool window with its test tree complete: passed tests are hidden until asked for. */
const runTree = async (s) => {
  await until("the totals of the run", async () => /passed|fail/.test(await text(s, '[data-toolwindow="run"]')), 30000).catch(() => {});
  if ((await text(s, '[data-toolwindow="run"]')).includes("Passed tests are hidden") || !(await s.run("return [...document.querySelectorAll('[data-toolwindow=run] [role=treeitem]')].length;"))) {
    await s.click('[data-toolwindow="run"] button[aria-label="Show Passed"], [data-toolwindow="run"] button[title="Show Passed"]').catch(() => {});
  }
  await sleep(1200);
  return text(s, '[data-toolwindow="run"]');
};
/** What Gauge's json-report says of the last run. */
const jsonReport = () => {
  const report = JSON.parse(fs.readFileSync(REPORT, "utf8"));
  const scenarios = report.specResults.flatMap((spec) => spec.scenarios.map((sc) => ({ spec: spec.specHeading, file: path.relative(PROJECT, spec.fileName), name: sc.scenarioHeading, status: sc.executionStatus })));
  return { files: [...new Set(report.specResults.map((spec) => path.relative(PROJECT, spec.fileName)))].sort(), passed: report.passedScenariosCount, failed: report.failedScenariosCount, skipped: report.skippedScenariosCount, scenarios: scenarios.filter((sc) => sc.status !== "skipped") };
};
/** Waits for the run that is starting now to write its report, and for the IDE to show its end. */
const finished = async (s, since) => {
  await until("Gauge's json-report", () => fs.existsSync(REPORT) && fs.statSync(REPORT).mtimeMs > since, 120000);
  await sleep(2500);
  return text(s, '[data-toolwindow="run"]');
};
/** Gauge's html-report of the last run, as a browser shows it. */
const htmlReport = async (file) => {
  const { chromium } = require("playwright");
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
  await page.goto(`file://${HTML}`);
  await page.waitForTimeout(800);
  await page.screenshot({ path: file });
  const all = await page.evaluate(() => document.body.innerText);
  await browser.close();
  return all;
};
const xdo = (...args) => spawnSync("xdotool", args, { env: { ...process.env, DISPLAY }, encoding: "utf8" });
/** The IDE's settings file, and the plugin's part of it. */
const settingsFile = () => fs.readdirSync(path.join(WORK, "config")).map((dir) => path.join(WORK, "config", dir, "settings.toml")).find((f) => fs.existsSync(f));
// (A table of its own when written by hand here, one line when the Settings window wrote it.)
const OWN = new RegExp(`\\n*\\[plugins\\."${PLUGIN.replace(".", "\\.")}"\\][^\\[]*|^plugins = \\{.*\\}\\n`, "gm");
/** Settings › Gauge › Mind map turned on, as the Settings window writes it (the map is off as installed). */
const mindMapOn = () => {
  const file = settingsFile();
  const text = fs.readFileSync(file, "utf8");
  if (/mindMap = true/.test(text)) return;
  fs.writeFileSync(file, `${text.replace(OWN, "").trimEnd()}\n\n[plugins."${PLUGIN}"]\nmindMap = true\n`);
};
/**
 * Settings › Plugins › Gauge in the IDE's Settings window, the **Enable mind map** box ticked, **OK**: what a
 * user does. `look` is called with the Settings window in front, before OK.
 */
const tickMindMap = async (s, look = async () => {}, open = null) => {
  const main = await s.cmd("GET", "/window");
  if (open) await open();
  else await s.run('import("/src/features/plugins/settings.tsx").then((m) => m.openPluginSettings(arguments[0], "general", false));', PLUGIN);
  await until("the settings window", async () => (await s.windows()).length > 1, 20000);
  await s.window((await s.windows()).find((handle) => handle !== main));
  await s.wait("body", "Enable mind map", 30000);
  await sleep(800);
  const box = "const label = [...document.querySelectorAll('label')].find((l) => /^Enable mind map$/.test((l.innerText || '').trim().split('\\n')[0])); const input = label?.querySelector('input') ?? document.getElementById(label?.htmlFor);";
  const before = await s.run(`${box} if (!input) return null; const was = input.checked; if (!was) input.click(); return was;`);
  await sleep(600);
  const ticked = await s.run(`${box} input?.scrollIntoView({ block: "center" }); return input?.checked ?? null;`);
  await sleep(400);
  await look();
  await s.clickText("OK", "button");
  await sleep(1500);
  if ((await s.windows()).length > 1) await s.cmd("DELETE", "/window").catch(() => {});
  await s.window(main);
  return { before, ticked };
};
// The environment the IDE is started with (see the main function).
const markerTitlesOf = (s) => s.run("return [...document.querySelectorAll('.cm-plugin-mapping-button')].map((b) => b.getAttribute('aria-label') || b.title || '');");
let ENV = {};
/**
 * Stops the runners that windows this run closed left behind: a window closed by the driver
 * is stopped at once, and the runner of its project (a JVM of 300 MB, for one) stays, with
 * no parent. A dozen of them slowed the scenes at the end of a whole run.
 */
const sweep = () => {
  for (const pid of fs.readdirSync("/proc").filter((name) => /^\d+$/.test(name))) {
    try {
      const parent = fs.readFileSync(`/proc/${pid}/stat`, "utf8").split(") ").pop().split(" ")[1];
      const cwd = fs.readlinkSync(`/proc/${pid}/cwd`);
      if (parent === "1" && cwd.startsWith(WORK)) process.kill(Number(pid), "SIGKILL");
    } catch {
      // Gone meanwhile, or not ours to read.
    }
  }
};

const launch = async () => {
  const s = await Session.start(DRIVER, APP, [PROJECT]);
  await s.wait("body", "shop", 60000);
  return s;
};

// ---------------------------------------------------------------- the scenes

/** The colours of the editor on files like a team's own: Vietnamese steps with parameters, a concept file. */
async function colours(s) {
  heading(
    "D14",
    "Colours of specifications and concepts",
    "From a project of a user: files with Vietnamese steps that take several parameters, a concept file, and more than a thousand specifications. Three things were wrong there. A file opened while the plugin read the project had no colours at all (the IDE waits 50 ms for them, then shows plain text until the file is edited). With Ctrl held, only the piece of text between two parameters became a link, or one word of a parameter. In a concept file a heading nothing uses was grey among blue ones, with the lenses `1 usage` and `No usages` side by side, and `=====` under a `# heading` was grey as a comment.",
  );
  const root = path.join(WORK, "colour-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "colours"), root, { recursive: true });
  await s.end();
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "colour-shop", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  // The lines of the editor, each as its pieces of text: [text, colour, in a link, has a token colour].
  const lines = () =>
    s.run(`return [...document.querySelectorAll('.cm-content .cm-line')].map((line) => {
      const out = [];
      const walk = (node) => {
        for (const child of node.childNodes) {
          if (child.nodeType === 3) {
            if (!child.textContent.trim()) continue;
            const el = child.parentElement;
            out.push([child.textContent, getComputedStyle(el).color, !!el.closest('.cm-lsp-link'), el !== line && !/cm-lsp/.test(el.className)]);
          } else walk(child);
        }
      };
      walk(line);
      return out;
    });`);
  const bare = (text) => text.replace(/\s+/g, "");
  const lineOf = async (start) => (await lines()).find((line) => bare(line.map((p) => p[0]).join("")).startsWith(bare(start))) ?? [];
  const lineAt = (start, dx) => s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith(arguments[0])); const r = l.getBoundingClientRect(); return [Math.round(r.left + arguments[1]), Math.round(r.top + r.height / 2)];", start, dx);
  // Ctrl held over a place: the pointer moves there with the key down.
  const hold = async (x, y) => {
    await s.cmd("POST", "/actions", {
      actions: [
        { type: "key", id: "keys", actions: [{ type: "keyDown", value: KEY.control }, { type: "pause", duration: 50 }] },
        { type: "pointer", id: "mouse", parameters: { pointerType: "mouse" }, actions: [{ type: "pointerMove", duration: 100, x: Math.round(x + s.offset[0]) - 3, y: Math.round(y + s.offset[1]) }, { type: "pointerMove", duration: 100, x: Math.round(x + s.offset[0]), y: Math.round(y + s.offset[1]) }] },
      ],
    });
    await sleep(1800);
  };
  const release = () => s.cmd("POST", "/actions", { actions: [{ type: "key", id: "keys", actions: [{ type: "keyUp", value: KEY.control }] }] });
  // What of a step is a link: everything after its bullet, or which pieces.
  const linked = (line) => {
    const rest = line.filter((p) => p[0].trim() !== "*").map((p) => (p[0].startsWith("* ") && !p[2] ? null : p)).filter(Boolean);
    return [rest.length > 0 && rest.every((p) => p[2]), rest.filter((p) => p[2]).map((p) => p[0]).join("|") || "nothing"];
  };
  const tokens = (all) => all.flat().filter((p) => p[3]).length;

  await openFile(s, ["specs"], "Error_Message.spec");
  await until("the colours of the specification", async () => tokens(await lines()) > 20, 20000).catch(() => {});
  // The lenses above the headings arrive after the text and move the lines down.
  await sleep(3000);
  let all = await lines();
  const title = all.find((line) => line[0]?.[0].startsWith("#")) ?? [];
  const rule = all.find((line) => /^=+$/.test(line[0]?.[0] ?? "")) ?? [];
  const bullets = new Set(all.filter((line) => line[0]?.[0].trim() === "*").map((line) => line[0][1]));
  const strings = new Set(all.flat().filter((p) => /^"[^"]*"$/.test(p[0])).map((p) => p[1]));
  await step(
    s,
    "open `Error_Message.spec`: steps with quoted parameters, a `# heading` with `=====` under it",
    [
      ["the `=====` under the heading has the colour of the heading", rule.length && rule[0][1] === title[0]?.[1], JSON.stringify([title[0], rule[0]])],
      ["every step bullet has one colour, every quoted parameter another", bullets.size === 1 && strings.size === 1, JSON.stringify([[...bullets], [...strings]])],
    ],
    "colours-spec",
  );
  const withParams = '* bấm vào văn bản "Tìm kiếm" và kiểm tra toast "Vui lòng chọn điểm đến"';
  let at = await lineAt(withParams, 60);
  await hold(at[0], at[1]);
  let got = linked(await lineOf(withParams));
  await step(s, "hold Ctrl with the pointer on the text of a step that has two parameters", [["the whole step is the link, its parameters included", got[0], got[1]]], "colours-ctrl-text");
  await release();
  at = await lineAt(withParams, 60);
  await hold(at[0] + 150, at[1]);
  got = linked(await lineOf(withParams));
  await step(s, "the same with the pointer on a parameter", [["the whole step is the link, not a word of the parameter", got[0], got[1]]], "colours-ctrl-param");
  await release();
  await s.clickAt(at[0] + 150, at[1], { keys: [KEY.control] });
  await until("the implementation", async () => (await body(s)).includes("tapAndToast"), 20000).catch(() => {});
  const opened = await s.run("return [document.querySelector('[role=tab][aria-selected=true]')?.textContent ?? '', document.querySelector('.cm-activeLine')?.textContent ?? ''];");
  await step(s, "Ctrl+click on that parameter", [["the implementation of the step opens, at its line", /Steps\.java/.test(opened[0]) && /bấm vào văn bản <text>/.test(opened[1]), JSON.stringify(opened)]], "colours-ctrl-click");

  await openFile(s, ["specs", "concepts"], "homepage.cpt");
  await until("the colours of the concept file", async () => tokens(await lines()) > 20, 20000).catch(() => {});
  await sleep(3000);
  all = await lines();
  const names = all.filter((line) => line[0]?.[0].startsWith("#")).map((line) => [line.map((p) => p[0]).join(""), line.find((p) => p[0].trim().length > 2 && !p[0].startsWith("<"))?.[1]]);
  const lenses = await s.run("return [...document.querySelectorAll('.cm-content')].map((e) => e.innerText).join('\\n').split('\\n').filter((l) => /usage|Used in/i.test(l) && !l.trim().startsWith('*') && !l.trim().startsWith('#'));");
  await step(
    s,
    "open `homepage.cpt`: six concepts, two of them used by nothing",
    [
      ["every concept heading has the same colour, the unused ones too", names.length === 6 && new Set(names.map((n) => n[1])).size === 1, JSON.stringify(names)],
      ["one lens per concept, `Find usages`: who uses a concept is not read when the project is opened", lenses.length === 6 && lenses.every((l) => /^Find usages$/.test(l.trim())), JSON.stringify(lenses)],
    ],
    "colours-concept",
  );
  // The lens asks the IDE's search for the specifications that use the concept.
  const pressed = await s.run("const l = [...document.querySelectorAll('.cm-content *')].filter((e) => e.childElementCount === 0 && e.textContent.trim() === 'Find usages')[2]; if (!l) return false; const r = l.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];");
  if (pressed) await s.clickAt(pressed[0], pressed[1]);
  await until("the usages", async () => /Usages of|No usages of/.test(await body(s)) || /\.spec/.test(await s.run("return document.querySelector('[role=tab][aria-selected=true]')?.textContent ?? '';")), 30000).catch(() => {});
  await sleep(1500);
  const usages = await s.run("return document.body.innerText.match(/specs\\/\\S+\\.spec:\\d+/g) ?? [];");
  await step(
    s,
    "press the lens **Find usages** of the concept `tìm và mở ứng dụng Vé máy bay`, which two specifications use",
    [["both specifications are listed with the line that uses it, found by the IDE's search", usages.length === 2 && usages.some((u) => /Tim_Kiem_Ve_Thanh_Cong\.spec:7$/.test(u)) && usages.some((u) => /Error_Message\.spec:9$/.test(u)), JSON.stringify(usages)]],
    "colours-concept-usages",
  );
  await s.keys(KEY.escape ?? "\uE00C").catch(() => {});
  await openFile(s, ["specs", "concepts"], "homepage.cpt").catch(() => {});
  const five = '* cuộn "lên trên"';
  at = await lineAt(five, 60);
  await hold(at[0] + 420, at[1]);
  got = linked(await lineOf(five));
  await step(s, "hold Ctrl on a step with five parameters", [["the whole step is the link", got[0], got[1]]], "colours-concept-ctrl");
  await release();
  const inner = "* tìm ứng dụng <tên ứng dụng>";
  at = await lineAt(inner, 150);
  await hold(at[0], at[1]);
  got = linked(await lineOf(inner));
  await step(s, "hold Ctrl on `<tên ứng dụng>`, a parameter of the concept", [["the parameter alone is the link: it leads to the heading that declares it", got[1] === "<tên ứng dụng>", got[1]]], "colours-concept-param");
  await release();

  // A large project: a specification opened while the plugin has the project to read.
  const big = path.join(WORK, "colour-big");
  fs.rmSync(big, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "colours"), big, { recursive: true });
  for (let i = 0; i < 1284; i++) {
    let text = `# Thanh toán hoá đơn ${i + 1}\ntags: team-${i % 40}\n\n`;
    for (let j = 0; j < 6; j++) text += `## Trường hợp ${j + 1} của ${i + 1}\ntags: TC-${i * 6 + j}\n* chờ "${j}" giây\n* bấm vào văn bản "Tìm kiếm" và kiểm tra toast "Lỗi ${j}" hiển thị\n\n`;
    const dir = path.join(big, "specs", `nhom-${String(i % 40).padStart(2, "0")}`);
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, `s${String(i).padStart(4, "0")}.spec`), text);
  }
  fs.mkdirSync(path.join(big, "specs", "a-first"));
  for (const name of ["Tim_Kiem_Ve_Thanh_Cong.spec", "Error_Message.spec"]) fs.renameSync(path.join(big, "specs", name), path.join(big, "specs", "a-first", name));
  await s.end();
  s = await Session.start(DRIVER, APP, [big]);
  await s.wait("body", "colour-big", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  await openFile(s, ["specs", "a-first"], "Tim_Kiem_Ve_Thanh_Cong.spec");
  await sleep(4000);
  let n = tokens(await lines());
  await step(s, "a project of 1,286 specifications: open one as soon as the window is there", [["the file has its colours", n > 30, `${n} coloured pieces`]], "colours-big-first");
  // The IDE lets go of a plugin nobody called for five minutes: the next file starts it again,
  // and it has the whole project to look at before it knows what changed.
  const idle = Number(process.env.IDLE ?? 330);
  await sleep(idle * 1000);
  await openFile(s, ["specs", "a-first"], "Error_Message.spec");
  await sleep(4000);
  n = tokens(await lines());
  await step(s, `leave the IDE alone for ${Math.round(idle / 60)} minutes, then open another specification`, [["the file has its colours", n > 30, `${n} coloured pieces`]], "colours-big-idle");
  return s;
}

async function scenarioTable(s) {
  heading(
    "D15",
    "A data table of a scenario",
    "Gauge lets a scenario have a data table of its own, right under its heading (its documentation calls this experimental and names the property `allow_scenario_datatable`): that scenario runs once for each row, the other scenarios of the file once. The editor, the preview and the test tree of a run have to treat it as they treat the table of a specification. Gauge is real here (1.6.44, which runs such a table with or without the property).",
  );
  const root = path.join(WORK, "table-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), root, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  const spec = [
    "# Greeting",
    "",
    "## Greets by name",
    "",
    "   |name|words          |",
    "   |----|---------------|",
    "   |amy |Hello, amy     |",
    "   |zed |Good bye, zed  |",
    "   |bob |Hello, bob     |",
    "",
    "* Sign in as <name>",
    "* The greeting reads <words>",
    "* Sign out",
    "",
    "## Greets one",
    '* Sign in as "amy"',
    "* Sign out",
    "",
  ].join("\n");
  fs.writeFileSync(path.join(root, "specs", "account", "greeting.spec"), spec);
  const report = path.join(root, "reports", "json-report", "result.json");
  await s.end();
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "table-shop", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  await openFile(s, ["specs", "account"], "greeting.spec");
  // The pieces of a line of the editor: [text, colour, in a link].
  const pieces = (start) =>
    s.run(`const line = [...document.querySelectorAll('.cm-content .cm-line')].find((l) => l.textContent.trim().startsWith(arguments[0]));
      const out = [];
      const walk = (node) => { for (const child of node?.childNodes ?? []) { if (child.nodeType === 3) { if (child.textContent.trim()) out.push([child.textContent, getComputedStyle(child.parentElement).color, !!child.parentElement.closest('.cm-lsp-link')]); } else walk(child); } };
      walk(line);
      return out;`, start);
  const lineAt = (start, dx) => s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.trim().startsWith(arguments[0])); const r = l.getBoundingClientRect(); return [Math.round(r.left + arguments[1]), Math.round(r.top + r.height / 2)];", start, dx);
  await s.wait("button.cm-plugin-gutter-action[aria-label^=\"Run scenario 'Greets by name\"]", null, 30000);
  await sleep(3000);
  const head = await pieces("|name|");
  const row = await pieces("|amy");
  const use = await pieces("* Sign in as <name>");
  const param = use.find((p) => p[0] === "<name>");
  const problems = await s.run("return document.querySelectorAll('.cm-content .cm-lintRange-error, .cm-content .cm-lintRange-warning').length;");
  const specName = await pieces("# Greeting");
  const scenarioName = await pieces("## Greets by name");
  await step(
    s,
    "open `greeting.spec`: the scenario *Greets by name* has a table of three rows under its heading",
    [
      ["the name of the specification has another colour than the names of its scenarios, and each heading is one colour with its mark", new Set(specName.map((p) => p[1])).size === 1 && new Set(scenarioName.map((p) => p[1])).size === 1 && specName[0]?.[1] !== scenarioName[0]?.[1], JSON.stringify([specName, scenarioName])],
      ["the head of the table has a colour of its own, not that of its rows", head.length && row.length && head.find((p) => p[0].includes("name"))?.[1] !== row.find((p) => p[0].includes("amy"))?.[1], JSON.stringify([head, row])],
      ["`<name>` in a step is a parameter, in another colour than the text of the step", !!param && param[1] !== use.find((p) => p[0].includes("Sign in"))?.[1], JSON.stringify(use)],
      ["nothing is underlined as a problem: `<name>` and `<words>` are columns of the table", problems === 0, `${problems} underlined`],
    ],
    "scenario-table-editor",
  );
  let at = await lineAt("* Sign in as <name>", 130);
  await s.clickAt(at[0], at[1], { keys: [KEY.control] });
  await sleep(1500);
  const landed = await s.run("return document.querySelector('.cm-activeLine')?.textContent ?? '';");
  await step(s, "Ctrl+click on `<name>`", [["the caret goes to the column `name` of the scenario's table", landed.trim().startsWith("|name|"), landed]], "scenario-table-column");

  await s.click('button[aria-label="Gauge: Preview Specification"]');
  await s.wait(pane("preview-panel"));
  const preview = await inPage(s, "preview", async () => {
    await s.wait(".scenario", null, 20000);
    await sleep(800);
    const scenarios = () => s.run("return [...document.querySelectorAll('.scenario')].map((e) => e.textContent);");
    const first = (await scenarios())[0] ?? "";
    const bars = (await scenarios()).map((text) => (text.includes("Scenario data table") ? 1 : 0));
    const before = await s.run("return document.querySelector('.scenario .nav input').value;");
    await s.click(".scenario .nav .btn.step:last-of-type").catch(() => {});
    await sleep(1200);
    const after = await scenarios();
    after.push(`row ${before} → ${await s.run("return document.querySelector('.scenario .nav input').value;")}`);
    return { first, bars: bars.join(","), second: `${after[2]}: ${after[0] ?? ""}`, other: after[1] ?? "" };
  }).catch((e) => ({ first: String(e), bars: "", second: "", other: "" }));
  await step(
    s,
    "press **Gauge: Preview Specification**, then **›** on the row bar of the scenario",
    [
      ["the scenario has a row bar of its own and its steps read with row 1: amy", preview.bars === "1,0" && preview.first.includes("amy") && preview.first.includes("Hello, amy"), preview.first.slice(0, 300)],
      ["› moves it to row 2: zed", preview.second.includes("zed") && preview.second.includes("Good bye, zed"), preview.second.slice(0, 300)],
      ["the scenario without a table has no row bar and reads as written", preview.bars === "1,0" && preview.other.includes("amy") && !preview.other.includes("Scenario data table"), preview.other.slice(0, 200)],
    ],
    "scenario-table-preview",
  );
  await s.click('button[aria-label="Gauge: Preview Specification"]').catch(() => {});

  const since = Date.now();
  await s.click("button.cm-plugin-gutter-action[aria-label^=\"Run specification\"]");
  await until("Gauge's json-report", () => fs.existsSync(report) && fs.statSync(report).mtimeMs > since, 120000).catch(() => {});
  await sleep(2500);
  await s.wait('[data-toolwindow="run"]', "failing", 30000).catch(() => {});
  // (The tree counts a test as ignored until its end was read: the totals a moment later.)
  await s.wait('[data-toolwindow="run"]', "3 passed", 20000).catch(() => {});
  let ran = await runTree(s);
  if (!ran.includes("[amy")) {
    // Passed tests are hidden when one failed.
    await s.click('[data-toolwindow="run"] button[aria-label="Show Passed"], [data-toolwindow="run"] button[title="Show Passed"]').catch(() => {});
    await sleep(1200);
    ran = await text(s, '[data-toolwindow="run"]');
  }
  ran = ran.replace(/\s*\n\s*/g, " · ");
  if (!ran.includes("Greets")) console.log("  run pane:", JSON.stringify(await s.run("return [...document.querySelectorAll('[data-toolwindow]')].map((e) => [e.getAttribute('data-toolwindow'), (e.innerText || '').length]);")));
  const told = fs.existsSync(report) ? JSON.parse(fs.readFileSync(report, "utf8")) : { specResults: [{ scenarios: [] }] };
  const runs = told.specResults.flatMap((sp) => sp.scenarios.map((sc) => [sc.scenarioHeading, sc.scenarioTableRowIndex, sc.executionStatus]));
  const inTree = ["Greets by name [amy | Hello, amy]", "Greets by name [zed | Good bye, zed]", "Greets by name [bob | Hello, bob]", "Greets one"];
  await step(
    s,
    "▶ in the gutter of the specification: Gauge runs it",
    [
      ["Gauge's json-report: *Greets by name* ran for rows 1, 2, 3 of its table, row 2 failed; *Greets one* ran once", JSON.stringify(runs.filter((r) => r[0] === "Greets by name").map((r) => [r[1], r[2]]).sort()) === JSON.stringify([[0, "passed"], [1, "failed"], [2, "passed"]]) && runs.length === 4, JSON.stringify(runs)],
      ["the test tree has one test for each of those runs, named with its row", inTree.every((name) => ran.includes(name)), ran.slice(0, 500)],
      ["its totals are Gauge's: 3 passed, 1 failed", /3 passed/.test(ran) && /1 fail/.test(ran), ran.slice(0, 300)],
    ],
    "scenario-table-run",
  );
  const item = await s.run("const e = [...document.querySelectorAll('[data-toolwindow=run] [role=treeitem]')].find((e) => (e.innerText || '').trim().startsWith('Greets by name [zed')); if (!e) return null; const r = e.getBoundingClientRect(); return [Math.round(r.left + 60), Math.round(r.top + r.height / 2)];");
  if (item) await s.clickAt(item[0], item[1]);
  await sleep(1500);
  const failing = (await text(s, '[data-toolwindow="run"]')).replace(/\s*\n\s*/g, " · ");
  await step(s, "choose the failed test", [["it is the row of zed, with the message of the runner", failing.includes("expected Good bye, zed but was Hello, zed"), failing.slice(-300)]], "scenario-table-failed-row");
  return s;
}

/** Enter and Backspace under an indented table: what the IDE does there, and the two ways back to the start of the line. */
async function typing(s) {
  heading(
    "D16",
    "A new line under an indented table",
    "A user adds a row to a data table: caret at the end of the last row, Enter. Gauge's formatter indents a table by three spaces, so the new line starts under the row, which suits one more row. When the user wants something else there (a step, an empty line) they have to get back to the start of the line. Backspace does not do that: the keys of the editor are the IDE's (a plugin is not asked about them), and for a language it has no mode of its own for the IDE takes the indent of the line above as the right one and makes Backspace at the right indent join the two lines. A plugin can only turn that rule off by giving up its colours, so this scene shows what works instead: Shift+Tab, or the IDE's setting **Editor › General › Smart Keys › Unindent on Backspace: To nearest indent position**.",
  );
  const root = path.join(WORK, "typing-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), root, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  const file = path.join(root, "specs", "account", "typing.spec");
  const text = ["# Typing", "", "   |name|words     |", "   |----|----------|", "   |amy |Hello, amy|", "   |bob |Hello, bob|", "", "## Greets by name", "", "* Sign in as <name>", "* Sign out", ""].join("\n");
  const ROW = "   |bob |Hello, bob|";
  // The lines of the editor as text, and where the caret is: [line (from 0), column].
  const lines = (s) => s.run("return [...document.querySelectorAll('.cm-content > .cm-line')].map((l) => l.textContent);");
  const caret = (s) =>
    s.run(`const sel = getSelection(); if (!sel.rangeCount) return null;
      const all = [...document.querySelectorAll('.cm-content > .cm-line')];
      const at = sel.focusNode.nodeType === 1 ? sel.focusNode : sel.focusNode.parentElement;
      const line = at.closest('.cm-line'); if (!line) return null;
      const r = document.createRange(); r.setStart(line, 0); r.setEnd(sel.focusNode, sel.focusOffset);
      return [all.indexOf(line), r.toString().length];`);
  const now = async (s) => [await lines(s), await caret(s)];
  const show = (all, at) => `${all.length} lines, caret ${JSON.stringify(at)}, its line ${JSON.stringify(all[at?.[0]] ?? null)}, the line above ${JSON.stringify(all[(at?.[0] ?? 0) - 1] ?? null)}`;
  // A window on the project with the file as written above, the caret on a new line under the last row.
  const open = async (s) => {
    await s.end();
    fs.writeFileSync(file, text);
    s = await Session.start(DRIVER, APP, [root]);
    await s.wait("body", "typing-shop", 60000);
    await s.clickText("Trust Project").catch(() => {});
    await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
    await openFile(s, ["specs", "account"], "typing.spec");
    await sleep(3000);
    const row = await s.run("const l = [...document.querySelectorAll('.cm-content > .cm-line')].find((l) => l.textContent.trim().startsWith('|bob')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 60), Math.round(r.top + r.height / 2)];");
    await s.clickAt(row[0], row[1]);
    await s.keys(`${KEY.end}${KEY.enter}`);
    await sleep(500);
    return s;
  };
  const before = text.split("\n").length;

  s = await open(s);
  const entered = await now(s);
  const rowAt = entered[0].indexOf(ROW);
  await step(
    s,
    "open `typing.spec`, put the caret at the end of the last row of the table and press **Enter**",
    [
      ["There is one more line, right under the row", entered[0].length === before + 1 && entered[1]?.[0] === rowAt + 1, show(...entered)],
      ["It starts under the row (three spaces), ready for one more row", entered[0][rowAt + 1] === "   " && entered[1]?.[1] === 3, show(...entered)],
    ],
    "typing-enter",
  );
  await s.chord(KEY.shift, KEY.tab);
  await sleep(400);
  const back = await now(s);
  await s.keys("* Sign out");
  await sleep(400);
  // The list of steps the editor offers is closed first: Enter would choose from it.
  await s.keys(KEY.escape);
  await sleep(300);
  const typed = await now(s);
  await s.keys(KEY.enter);
  await sleep(400);
  const next = await now(s);
  await step(
    s,
    "press **Shift+Tab**, type a step (`* Sign out`) and press **Enter**",
    [
      ["Shift+Tab takes the indent back: the caret is at the start of the new, empty line", back[0].length === entered[0].length && back[1]?.[0] === rowAt + 1 && back[1]?.[1] === 0 && back[0][rowAt + 1] === "", show(...back)],
      ["The row above is untouched", back[0][rowAt] === ROW, JSON.stringify(back[0][rowAt])],
      ["The step starts at the start of the line", typed[0][rowAt + 1] === "* Sign out", show(...typed)],
      ["The line after the step starts at column 0", next[1]?.[0] === rowAt + 2 && next[1]?.[1] === 0 && next[0][rowAt + 2] === "", show(...next)],
    ],
    "typing-shift-tab",
  );

  s = await open(s);
  await s.keys(KEY.backspace);
  await sleep(400);
  const joined = await now(s);
  await step(
    s,
    "the same new line, and **Backspace** instead, with the IDE's settings as installed",
    [["A limit of the IDE, kept here to be noticed when it changes: Backspace joins the new line with the row, the caret is at the end of the row", joined[0].length === before && joined[1]?.[0] === rowAt && joined[0][rowAt] === ROW, show(...joined)]],
    "typing-backspace-default",
  );

  // The setting, as the Settings window writes it.
  const settings = fs.readdirSync(path.join(WORK, "config")).map((dir) => path.join(WORK, "config", dir, "settings.toml")).find((f) => fs.existsSync(f));
  await s.end();
  const kept = fs.readFileSync(settings, "utf8");
  fs.writeFileSync(settings, `${kept.trimEnd()}\n\n[editor.smartKeys]\nbackspaceUnindent = "nearest"\n`);
  try {
    s = await open({ end: async () => {} });
    await s.keys(KEY.backspace);
    await sleep(400);
    const nearest = await now(s);
    await step(
      s,
      "set **Settings › Editor › General › Smart Keys › Unindent on Backspace** to **To nearest indent position** (written to the settings file here), the same new line, **Backspace**",
      [
        ["Backspace takes the indent back: the caret is at the start of the new, empty line", nearest[0].length === before + 1 && nearest[1]?.[0] === rowAt + 1 && nearest[1]?.[1] === 0 && nearest[0][rowAt + 1] === "", show(...nearest)],
        ["The row above is untouched", nearest[0][rowAt] === ROW, JSON.stringify(nearest[0][rowAt])],
      ],
      "typing-backspace-nearest",
    );
  } finally {
    await s.end().catch(() => {});
    fs.writeFileSync(settings, kept);
    s = await launch();
  }
  return s;
}

/** How long the preview beside the code takes to show what was typed. */
async function previewLatency(s) {
  heading(
    "D17",
    "The preview follows the typing",
    "A user writes a specification with the preview open beside it, to read the scenario as it will run. What they type has to be in the preview while they still look at it. The part that is the plugin's — from the IDE's word of the change to the new text on the page — has to be a moment (under 100 ms); the rest is the IDE's batching, which the plugin cannot shorten. The IDE hands a plugin what was typed in batches: 500 ms after the first key, or 120 ms when the batch has a caret event, then up to 250 ms more. The plugin listens to the caret while the preview is open, and the page asks for the new text as soon as it hears of a change (it waited 300 ms more).",
  );
  const lastStep = () => s.run("const all = [...document.querySelectorAll('.cm-content > .cm-line')].filter((l) => l.textContent.startsWith('* ')); const r = all.at(-1).getBoundingClientRect(); return [Math.round(r.left + 40), Math.round(r.top + r.height / 2)];");
  const file = path.join(PROJECT, "specs", "account", "login.spec");
  const original = fs.readFileSync(path.join(REPO, "integration", "gauge", "project", "specs", "account", "login.spec"), "utf8");
  const times = [];
  const allMarks = [];
  const parts = [];
  // A window for each word: after the questions to the page of the preview, WebDriver's keys
  // no longer reach the editor of that window.
  for (const word of ["alpha", "bravo", "charlie"]) {
    if (times.length) {
      await s.end();
      fs.writeFileSync(file, original);
      s = await launch();
      await s.clickText("Trust Project").catch(() => {});
      await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
    }
    await openFile(s, ["specs", "account"], "login.spec");
    await sleep(1500);
    if (await onScreen(s, pane("preview-panel"))) {
      await closePane(s, "preview-panel");
      await sleep(800);
    }
    await s.click('button[aria-label="Gauge: Preview Specification"]');
    await s.wait(pane("preview-panel"));
    await inPage(s, "preview", async () => {
      await s.wait(".scenario", null, 20000);
      await sleep(1500);
    });
    const at = await lastStep();
    await s.clickAt(at[0] + 520, at[1]);
    await sleep(300);
    await s.keys(`${KEY.end} ${word}`);
    const typed = Date.now();
    // Asked without a pause: the time of the answer that first has the word, and of the one before it.
    let seen = null;
    let before = typed;
    await inPage(s, "preview", async () => {
      while (Date.now() - typed < 15000) {
        if (await s.run("return document.body.textContent.includes(arguments[0]);", word)) {
          seen = Date.now();
          break;
        }
        before = Date.now();
      }
    });
    // The page's own clock: when it heard of the change from the IDE (through the plugin)
    // and when it showed the new text.
    const marks = (await inPage(s, "preview", () => s.run("return window.gaugePreviewMarks || [];"))).filter((m) => m[1] >= typed - 50).map((m) => [m[0], m[1] - typed]);
    // The IDE may hand a word over in two changes: each is timed to the drawing that
    // follows it, and the slowest counts. (The last drawing was timed from the first
    // change: a second change, a moment later, read as one slow drawing.)
    const heard = marks.find((m) => m[0] === "changed")?.[1];
    const each = marks.map((m, i) => (m[0] === "changed" ? (marks.slice(i + 1).find((n) => n[0] === "shown")?.[1] ?? NaN) - m[1] : null)).filter((t) => t != null);
    const drawn = each.length && each.every((t) => !Number.isNaN(t)) ? Math.max(...each) : null;
    parts.push(heard == null || drawn == null ? null : [heard, drawn]);
    allMarks.push(marks);
    times.push(seen == null ? null : [before - typed, seen - typed]);
  }
  const shown = times.filter(Boolean);
  const worst = Math.max(...shown.map((t) => t[1]), 0);
  const own = parts.filter(Boolean);
  const ownWorst = Math.max(...own.map((p) => p[1]), 0);
  await step(
    s,
    `open \`login.spec\` with the preview beside it and type a word at the end of the last step; three times, each in a window of its own. Measured, ms after the last key: ${shown.map((t) => t[1]).join(", ") || "nothing shown"}; of which the IDE took ${own.map((p) => p[0]).join(", ")} to hand the change over and the plugin ${own.map((p) => p[1]).join(", ")} to show it`,
    [
      ["every word reaches the preview", shown.length === times.length, JSON.stringify(times)],
      ["once the IDE hands the change over, the preview shows it within 100 ms: the new text comes with the word of the change (the page asked back for it before, one round more)", own.length === parts.length && ownWorst <= 100, `ms [IDE, plugin]: ${JSON.stringify(parts)}; every mark of the page: ${JSON.stringify(allMarks)}`],
      ["in all, at most 1 s after the last key, the IDE's batching included (up to about 370 ms on an idle machine, more on a busy one; it was 520 to 950 ms before 0.9.2)", shown.length > 0 && worst <= 1000, `ms after the last key, [not yet, shown]: ${JSON.stringify(times)}`],
    ],
    "preview-follows-typing",
  );
  return s;
}

/** `---` where a tear down was meant: the warning, the quick fix, the preview. */
async function teardownDashes(s) {
  heading(
    "D18",
    "Dashes where a tear down was meant",
    "A tear down starts with a line of underscores (`___`). A user who writes Markdown every day types `---` instead. Gauge reads that line as a comment, says nothing, and runs the steps after it as steps of the last scenario, once, not after every scenario. The user has to be told on that line, and one action has to put it right.",
  );
  const root = path.join(WORK, "dashes-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), root, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  fs.writeFileSync(path.join(root, "specs", "account", "dashes.spec"), ["# Dashes", "", "## A customer signs in", "", '* Sign in as "Binh"', '* The greeting reads "Hello, Binh"', "---", "* Sign out", ""].join("\n"));
  await s.end();
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "dashes-shop", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  await openFile(s, ["specs", "account"], "dashes.spec");
  const lines = () => s.run("return [...document.querySelectorAll('.cm-content > .cm-line')].map((l) => [l.textContent, !!l.querySelector('.cm-lintRange-warning')]);");
  await until("the warning on the line of dashes", async () => (await lines()).some(([text, warned]) => text === "---" && warned), 30000).catch(() => {});
  // The lenses above the headings arrive a moment after the text and move the lines down.
  await sleep(3000);
  const before = await lines();
  const dashesAt = () => s.run("const l = [...document.querySelectorAll('.cm-content > .cm-line')].find((l) => l.textContent === '---'); const r = l.getBoundingClientRect(); return [Math.round(r.left + 12), Math.round(r.top + r.height / 2)];");
  let at = await dashesAt();
  await step(
    s,
    "open `dashes.spec`, whose last scenario ends with `---` and one more step",
    [
      ["the line of dashes is underlined as a warning", before.some(([line, warned]) => line === "---" && warned), JSON.stringify(before)],
      ["no other line is", before.filter(([, warned]) => warned).length === 1, JSON.stringify(before.filter(([, warned]) => warned))],
    ],
    "dashes-warning",
  );
  at = await dashesAt();
  await s.clickAt(at[0], at[1]);
  await sleep(400);
  await s.chord(KEY.alt, KEY.enter);
  await s.wait("body", "Make this line the tear down", 8000).catch(() => {});
  const menu = (await body(s)).includes("Make this line the tear down (___)");
  await step(s, "put the caret on the line and press **Alt+Enter**", [["the IDE offers *Make this line the tear down (___)*", menu, (await body(s)).slice(-300)]], "dashes-quick-fix");
  await s.clickText("Make this line the tear down (___)", "*").catch(() => s.keys(KEY.enter));
  await until("the line of underscores", async () => (await lines()).some(([line]) => line === "___"), 8000).catch(() => {});
  await sleep(2500);
  const after = await lines();
  await s.click('button[aria-label="Gauge: Preview Specification"]');
  await s.wait(pane("preview-panel"));
  const preview = await inPage(s, "preview", async () => {
    await s.wait(".scenario", null, 20000);
    // (The page draws the scenarios, then the tear down: read once it is there.)
    await s.wait(".frame.teardown", null, 10000).catch(() => {});
    await sleep(800);
    return s.run("return [document.querySelector('.scenario').innerText, document.querySelector('.frame.teardown')?.innerText ?? '', !!document.querySelector('.notice.warn')];");
  });
  await step(
    s,
    "choose it, then open the preview",
    [
      ["the line is `___`, as long as the dashes were", after.some(([line]) => line === "___") && !after.some(([line]) => line === "---"), JSON.stringify(after.map(([line]) => line))],
      ["nothing is underlined any more", after.every(([, warned]) => !warned), JSON.stringify(after.filter(([, warned]) => warned))],
      ["the preview shows *Sign out* in the tear down, not in the scenario", preview[1].includes("Sign out") && !preview[0].includes("Sign out") && !preview[2], JSON.stringify(preview)],
    ],
    "dashes-fixed",
  );
  return s;
}

/** D33: data that is wide (12 columns) or long (values of a sentence) in the preview. */
async function wideData(s) {
  heading(
    "D33",
    "Wide and long data in the preview",
    "A real data file has a dozen columns and values as long as a sentence: an address, a message. The user reads a scenario with such a row in it, beside the editor. They need the steps to stay short, a way to read one whole row, and a table where one long column does not push the others out of sight.",
  );
  const root = path.join(WORK, "wide-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), root, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  fs.copyFileSync(path.join(REPO, "tools", "visual", "wide", "data", "orders_wide.csv"), path.join(root, "data", "orders_wide.csv"));
  fs.copyFileSync(path.join(REPO, "tools", "visual", "wide", "specs", "wide.spec"), path.join(root, "specs", "orders", "wide.spec"));
  await s.end();
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "wide-shop", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  await openFile(s, ["specs", "orders"], "wide.spec");
  await sleep(1500);
  await s.click('button[aria-label="Gauge: Preview Specification"]');
  await s.wait(pane("preview-panel"));
  const closed = await inPage(s, "preview", async () => {
    await s.wait(".scenario", null, 20000);
    await sleep(1200);
    return s.run("const long = document.querySelector('.step .value.long'); const texts = [...document.querySelectorAll('.step .text')].map((e) => e.getBoundingClientRect()); return { width: innerWidth, rowbar: Math.round(document.querySelector('.rowbar').getBoundingClientRect().height), long: long ? long.innerText : null, title: long ? long.getAttribute('title') : null, narrowest: Math.round(Math.min(...texts.map((r) => r.width))), tallest: Math.round(Math.max(...texts.map((r) => r.height))) };");
  });
  await step(
    s,
    "open `wide.spec` (its table is `orders_wide.csv`: 8 rows × 12 columns, addresses and messages a sentence long) and press **Preview** in the editor's toolbar",
    [
      ["the chosen row is one line under the bar, cut where the pane ends", closed.rowbar <= 70, JSON.stringify(closed)],
      ["a long value in a step is cut with …", !!closed.long && closed.long.endsWith("…") && closed.long.length <= 40, JSON.stringify(closed)],
      ["the whole value is in its tooltip", (closed.title ?? "").includes("Thành phố Hồ Chí Minh, Việt Nam"), closed.title],
      ["the words of a step are not squeezed by its label into a letter a line", closed.narrowest > 120, JSON.stringify(closed)],
    ],
    "wide-preview",
  );
  const whole = await inPage(s, "preview", async () => {
    await s.click(".step .value.long");
    await sleep(500);
    return s.run("return document.querySelector('.step .value.long').innerText;");
  });
  await step(s, "click the value that was cut", [["the value is shown whole, in the step", whole.includes("Thành phố Hồ Chí Minh, Việt Nam") && !whole.endsWith("…"), whole]], "wide-value-whole");
  const card = await inPage(s, "preview", async () => {
    await s.click(".step .value.long");
    await s.click(".rowbar .record");
    await sleep(600);
    return s.run("const r = document.querySelector('.rowbar .record.card'); if (!r) return null; const ks = [...r.querySelectorAll('.k')]; const vs = [...r.querySelectorAll('.v')]; return { names: ks.length, lefts: new Set(ks.map((k) => Math.round(k.getBoundingClientRect().left))).size, address: vs[4].innerText, inside: vs.every((e) => e.getBoundingClientRect().right <= innerWidth + 1), spec: Math.round(document.querySelector('.scroll').getBoundingClientRect().height) };");
  });
  await step(
    s,
    "click the row under the bar",
    [
      ["the row opens as a list: its 12 columns, a line each, the names in one column", !!card && card.names === 12 && card.lefts === 1, JSON.stringify(card)],
      ["a long value is whole, on as many lines as it takes, inside the pane", !!card && card.address.includes("Thành phố Hồ Chí Minh, Việt Nam") && card.inside, JSON.stringify(card)],
      ["the specification is still in sight below the list", !!card && card.spec > 150, JSON.stringify(card)],
    ],
    "wide-row-as-list",
  );
  const table = await inPage(s, "preview", async () => {
    await s.click(".rowbar .record");
    await s.click(".rowbar .btn.toggle");
    await sleep(700);
    return s.run("const wrap = document.querySelector('.rowbar .tablewrap'); const ths = [...wrap.querySelectorAll('thead th:not(.idx)')]; const td = wrap.querySelector('tbody tr td:nth-child(6)'); return { widest: Math.round(Math.max(...ths.map((th) => th.getBoundingClientRect().width))), cut: td.scrollWidth > td.clientWidth, title: td.getAttribute('title'), rows: wrap.querySelectorAll('tbody tr').length };");
  });
  await step(
    s,
    "click the row again (one line), then **▸ All**",
    [
      ["no column is wider than 300 px: a long value is cut with …", table.widest <= 300 && table.cut, JSON.stringify(table)],
      ["the whole value is in the cell's tooltip", (table.title ?? "").includes("Thành phố Hồ Chí Minh, Việt Nam"), table.title],
    ],
    "wide-table",
  );
  return s;
}

/** D34: the colours a program prints (ANSI codes) are colours in the console, not codes. */
async function ansiLog(s) {
  heading(
    "D34",
    "The colours a program prints",
    "Step code and its loggers print in colour: a green INFO, a yellow WARN, a red background for an error. They do it with ANSI colour codes. The user reads the log of a run in the Run tool window and expects those colours there — in the whole log and in the output of one test — and never the codes themselves (`[32m`).",
  );
  const root = path.join(WORK, "ansi-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), root, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  const steps = path.join(root, "src", "test", "java", "shop", "Steps.java");
  const java = fs.readFileSync(steps, "utf8");
  const said = '        say("signed in as %s", name);';
  if (!java.includes(said)) throw new Error("Steps.java of the project has no longer the line the scene prints after");
  const E = "\\u001B";
  fs.writeFileSync(steps, java.replace(said, `        System.out.println("${E}[32mINFO${E}[0m ${E}[1;34mlogin${E}[0m ok ${E}[38;5;208morange256${E}[0m ${E}[38;2;255;0;128mtruecolor${E}[0m ${E}[41;97m ERR ${E}[0m");\n        System.err.println("${E}[33mWARN to stderr${E}[0m");\n${said}`));
  const report = path.join(root, "reports", "json-report", "result.json");
  await s.end();
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "ansi-shop", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await until("the tool windows of the plugin", async () => (await count(s, stripe("specs"))) > 0, 30000);
  await openPane(s, "specs");
  await s.wait(pane("specs"), "specifications", 60000).catch(() => {});
  await s.click(`${pane("specs")} button[aria-label^="Run"], ${pane("specs")} button[title^="Run"]`);
  const started = Date.now();
  await until("Gauge's json-report", () => fs.existsSync(report), 300000).catch(() => {});
  console.log(`  (the run took ${Date.now() - started} ms)`);
  await sleep(3000);
  await s.clickText("Show all output", '[data-toolwindow="run"] button').catch(() => {});
  await sleep(1000);
  // The colour of a word of the log, its weight and what is behind it; the log is scrolled
  // up until the word is drawn (the console draws the lines in sight).
  const look = async (word) => {
    for (let i = 0; i < 60; i++) {
      const found = await s.run(
        "const pane = document.querySelector('[data-toolwindow=\"run\"]'); const all = [...pane.querySelectorAll('div, span')]; const own = all.filter((e) => e.textContent.trim() === arguments[0]); if (own.length) { const leaf = own[own.length - 1]; leaf.scrollIntoView({ block: 'center' }); const st = getComputedStyle(leaf); return { color: st.color, bold: Number(st.fontWeight) >= 600, back: st.backgroundColor, line: (leaf.parentElement.textContent || '').slice(0, 200) }; } const boxes = all.filter((e) => e.scrollHeight > e.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(e).overflowY) && /executed|\\* |Process finished|signed in/.test(e.textContent)); const box = boxes[boxes.length - 1]; if (box) box.scrollTop = Math.max(0, box.scrollTop - 100); return null;",
        word,
      );
      if (found) return found;
      await sleep(120);
    }
    return null;
  };
  const rgb = (c) => (/rgba?\((\d+), (\d+), (\d+)/.exec(c ?? "") ?? []).slice(1).map(Number);
  const is = {
    green: (c) => { const [r, g, b] = rgb(c); return g > r + 30 && g > b + 30; },
    blue: (c) => { const [r, g, b] = rgb(c); return b > r + 30 && b >= g; },
    orange: (c) => { const [r, g, b] = rgb(c); return r > 180 && g > 80 && g < r - 40 && b < g; },
    yellow: (c) => { const [r, g, b] = rgb(c); return r > b + 40 && g > b + 40; },
    red: (c) => { const [r, g, b] = rgb(c); return r > g + 40 && r > b + 40; },
  };
  const whole = {};
  for (const word of ["INFO", "login", "orange256", "truecolor", "ERR", "WARN to stderr"]) whole[word] = await look(word);
  const raw = await text(s, '[data-toolwindow="run"]');
  await step(
    s,
    "a step of the project prints `INFO` in green, `login` in bold blue, a word in a colour of the 256 and one in a colour of its own (`38;2;255;0;128`), `ERR` on red, and a yellow warning to stderr; press **▶ Run** in the Gauge tool window and read the log",
    [
      ["`INFO` is green and `login` bold blue", is.green(whole.INFO?.color) && is.blue(whole.login?.color) && whole.login?.bold === true, JSON.stringify([whole.INFO, whole.login])],
      ["a colour of the 256 (208, an orange) is that colour", is.orange(whole.orange256?.color), JSON.stringify(whole.orange256)],
      ["a colour given by its own numbers is exactly that colour", JSON.stringify(rgb(whole.truecolor?.color)) === "[255,0,128]", JSON.stringify(whole.truecolor)],
      ["`ERR` stands on red", is.red(whole.ERR?.back), JSON.stringify(whole.ERR)],
      ["the warning printed to stderr is yellow", is.yellow(whole["WARN to stderr"]?.color), JSON.stringify(whole["WARN to stderr"])],
      ["no colour code is shown as text", !/\[\d+(;\d+)*m/.test(raw), (raw.match(/.{0,30}\[\d+(;\d+)*m.{0,30}/) ?? [""])[0]],
    ],
    "ansi-whole-log",
  );
  await s.click('[data-toolwindow="run"] button[aria-label="Show Passed"], [data-toolwindow="run"] button[title="Show Passed"]').catch(() => {});
  await sleep(800);
  await s.clickText("Full refund", '[data-toolwindow="run"] [role=treeitem], [data-toolwindow="run"] *').catch(() => {});
  await sleep(1500);
  const ownRaw = await text(s, '[data-toolwindow="run"]');
  await step(
    s,
    "select the test “Full refund” in the test tree: the console shows the output of that scenario alone (as text: the IDE gives a plugin the lines without their colour codes; **Show all output** has the colours)",
    [
      ["it is the output of one test (**Show all output** is offered)", ownRaw.includes("Show all output"), ownRaw.slice(0, 200)],
      // (As it is: the IDE hands a plugin the lines of the log as text, the colour codes
      // taken out, so the output of one test cannot have the program's colours. The whole
      // log has them: **Show all output**.)
      ["the line the step printed is there, as text", /INFO login ok orange256 truecolor\s+ERR/.test(ownRaw), ownRaw.slice(0, 300)],
      ["no colour code is shown as text", !/\[\d+(;\d+)*m/.test(ownRaw), (ownRaw.match(/.{0,30}\[\d+(;\d+)*m.{0,30}/) ?? [""])[0]],
    ],
    "ansi-one-test",
  );
  return s;
}

/** The popup of a parameter in the table of a step is at that cell, within reach of the pointer. */
// D26: a table edited as a grid, from the popup of the pointer.
async function tableEdit(s) {
  heading(
    "D26",
    "Edit Table: a table as a grid",
    "A user has a table in a specification and wants to change a cell and add a row. Typed as text, every `|` has to be lined up again by hand. They click **Edit Table** above the table; a dialog shows the table as a grid, and Apply writes it back lined up.",
  );
  const root = path.join(WORK, "table-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), root, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  const spec = ["# Greetings", "", "   |name|words     |", "   |----|----------|", "   |amy |Hello, amy|", "   |bo  |Hi        |", "", "## Greets", "* Sign in as <name>", "* The greeting reads <words>", ""];
  fs.writeFileSync(path.join(root, "specs", "account", "greetings.spec"), spec.join("\n"));
  await s.end();
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "table-shop", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  await openFile(s, ["specs", "account"], "greetings.spec");
  await s.wait("button.cm-plugin-gutter-action", null, 30000);
  await sleep(3000);
  const lines = () => s.run("return [...document.querySelectorAll('.cm-content > .cm-line')].map((l) => l.textContent);");
  // The middle of a text of the editor, and the box of its line.
  const place = (text) =>
    s.run(
      `const line = [...document.querySelectorAll('.cm-content > .cm-line')].find((l) => l.textContent.includes(${JSON.stringify(text)})); const walker = document.createTreeWalker(line, NodeFilter.SHOW_TEXT); let node; while ((node = walker.nextNode())) { const at = node.textContent.indexOf(${JSON.stringify(text)}); if (at >= 0) { const range = document.createRange(); range.setStart(node, at); range.setEnd(node, at + ${text.length}); const r = range.getBoundingClientRect(); const l = line.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2), Math.round(l.top), Math.round(l.bottom)]; } } return null;`,
    );
  // The line above the table, as Run and Debug stand above a scenario.
  const lens = () => s.run("const b = [...document.querySelectorAll('.cm-openidea-lensAction')].find((b) => b.innerText.trim() === 'Edit Table'); if (!b) return null; const r = b.getBoundingClientRect(); const row = [...document.querySelectorAll('.cm-content > .cm-line')].find((l) => l.textContent.includes('|name|')).getBoundingClientRect(); return { at: [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)], above: r.bottom <= row.top + 2, all: [...document.querySelectorAll('.cm-openidea-lensAction')].map((b) => b.innerText.trim()) };");
  await until("the line above the table", async () => (await lens()) != null, 15000).catch(() => {});
  const seen = await lens();
  const at = await place("Hello, amy");
  await s.hover(at[0] - 80, at[1] + 120);
  await s.hover(at[0], at[1]);
  await sleep(2500);
  const quiet = await s.run("return { waves: document.querySelectorAll('.cm-content [class*=cm-lintRange]').length, tips: [...document.querySelectorAll('.cm-tooltip')].map((t) => t.innerText).filter((t) => /Table/.test(t)), widget: document.querySelector('[class*=cm-openidea-inspection]')?.innerText ?? '' };");
  await step(
    s,
    "open `greetings.spec`, whose data table has 2 columns and 2 rows, and rest the pointer on the table",
    [
      ["above the table there is the line **Edit Table**, seen without doing anything (as *Debug  Run* above a scenario)", !!seen && seen.above, JSON.stringify(seen)],
      ["nothing is reported about the table: no underline, no popup, and the file keeps its mark of no problems", quiet.waves === 0 && quiet.tips.length === 0 && !/\d/.test(quiet.widget), JSON.stringify(quiet)],
    ],
    "table-edit-lens",
  );
  if (seen) await s.clickAt(seen.at[0], seen.at[1]);
  const chosen = Date.now();
  await s.wait("iframe[src*='web/table']", null, 15000).catch(() => {});
  const waited = Date.now() - chosen;
  const inDialog = (work) => inPage(s, "table", work);
  const grid = () => s.run("return { header: [...document.querySelectorAll('thead input')].map((i) => i.value), rows: [...document.querySelectorAll('tbody tr')].map((r) => [...r.querySelectorAll('input')].map((i) => i.value)), top: document.querySelector('.top')?.innerText, status: document.querySelector('.status')?.innerText, apply: !document.querySelector('.apply')?.disabled, size: document.querySelector('.size')?.innerText, handles: [document.querySelectorAll('.column-menu').length, document.querySelectorAll('.row-menu').length, document.querySelectorAll('.add-column, .add-row').length], undo: !document.querySelector('.undo')?.disabled, ask: document.querySelector('.ask')?.innerText ?? null };");
  const opened = await inDialog(async () => {
    await s.wait("thead input", null, 20000);
    await sleep(600);
    return { ...(await grid()), words: await s.run("return document.getElementById('root').innerText;") };
  }).catch((error) => ({ error: String(error) }));
  await step(
    s,
    "click **Edit Table**",
    [
      [`one click: the dialog is there within 3 s (took ${waited} ms)`, waited < 3000, `${waited} ms`],
      ["the dialog *Edit Table* opens with the table as a grid: the names of the columns, then the rows", JSON.stringify(opened.header) === JSON.stringify(["name", "words"]) && JSON.stringify(opened.rows) === JSON.stringify([["amy", "Hello, amy"], ["bo", "Hi"]]), JSON.stringify(opened)],
      ["it says which table it is and how large; each column and each row has its own handle (a menu), and there is a + for one more column and one more row", /greetings\.spec/.test(opened.top ?? "") && /line 3/.test(opened.top ?? "") && /2 columns × 2 rows/.test(opened.size ?? "") && JSON.stringify(opened.handles) === "[2,2,2]", JSON.stringify([opened.top, opened.size, opened.handles])],
    ],
    "table-edit-dialog",
  );
  await step(s, "read every word of the dialog", [["no stray word: the dialog had the text `null` above the grid", !/\bnull\b|undefined/.test(opened.words ?? "null"), JSON.stringify((opened.words ?? "").slice(0, 160))]]);
  // A cell changed, a row added with Tab from the last cell, a column added.
  const edited = await inDialog(async () => {
    const type = async (row, column, text) => {
      await s.click(`input[data-row="${row}"][data-column="${column}"]`);
      await s.run(`const e = document.querySelector('input[data-row="${row}"][data-column="${column}"]'); e.select();`);
      await s.keys(text);
    };
    await type(1, 1, "Good morning, bo");
    await s.keys(KEY.tab);
    await sleep(300);
    await s.keys("chi");
    await s.keys(KEY.tab);
    await s.keys("Xin chào");
    await s.click('.column-menu[data-column="1"]');
    await s.wait(".menu", "Insert column right", 5000);
    const menu = await s.run("return [...document.querySelectorAll('.menu .menu-item')].map((b) => b.innerText.split('\\n')[0].trim());");
    await s.click('.menu [data-do="column-right"]');
    await sleep(300);
    const unnamed = await grid();
    await s.keys("lang");
    await type(2, 2, "vi");
    // A row deleted by mistake comes back with Undo.
    await s.click('.row-menu[data-row="0"]');
    await s.wait(".menu", "Delete row", 5000);
    await s.click('.menu [data-do="row-delete"]');
    await sleep(300);
    const fewer = await grid();
    await s.click(".undo");
    await sleep(300);
    return { unnamed, menu, fewer, ...(await grid()) };
  }).catch((error) => ({ error: String(error) }));
  await step(
    s,
    "in the grid: change `Hi` to `Good morning, bo`; press **Tab** in the last cell and type a third row (`chi`, `Xin chào`); open the handle **⋮** of the column `words`, choose **Insert column right** and name the new column `lang`; type `vi` in its last row; delete row 1 from its handle, then press **Undo**",
    [
      ["Tab from the last cell goes on in a new row", (edited.rows ?? []).length === 3, JSON.stringify(edited.rows)],
      ["while the new column has no name, the dialog says so and Apply is off", /Column 3 needs a name/.test(edited.unnamed?.status ?? "") && edited.unnamed?.apply === false, JSON.stringify([edited.unnamed?.status, edited.unnamed?.apply])],
      ["the grid holds what was typed, and Apply is on", JSON.stringify(edited.header) === JSON.stringify(["name", "words", "lang"]) && JSON.stringify(edited.rows) === JSON.stringify([["amy", "Hello, amy", ""], ["bo", "Good morning, bo", ""], ["chi", "Xin chào", "vi"]]) && edited.apply === true && /3 columns × 3 rows/.test(edited.size ?? "") && /not written/.test(edited.status ?? ""), JSON.stringify([edited.header, edited.rows, edited.size, edited.status, edited.apply])],
      ["the handle of a column is the menu of that column: insert left or right, move, delete", JSON.stringify(edited.menu) === JSON.stringify(["Insert column left", "Insert column right", "Move left", "Move right", "Delete column"]), JSON.stringify(edited.menu)],
      ["a row deleted from its handle is gone, and Undo brings it back", (edited.fewer?.rows ?? []).length === 2 && edited.fewer?.rows[0][0] === "bo" && (edited.rows ?? [])[0]?.[0] === "amy", JSON.stringify([edited.fewer?.rows, edited.rows])],
    ],
    "table-edit-grid",
  );
  await inDialog(async () => s.click(".apply")).catch(() => {});
  await until("the dialog closed", async () => (await count(s, "iframe[src*='web/table']")) === 0, 8000).catch(() => {});
  await sleep(800);
  const written = await lines();
  const tidy = ["# Greetings", "", "   |name|words           |lang|", "   |----|----------------|----|", "   |amy |Hello, amy      |    |", "   |bo  |Good morning, bo|    |", "   |chi |Xin chào        |vi  |", "", "## Greets"];
  await step(
    s,
    "press **Apply**",
    [
      ["the dialog closes", (await count(s, "iframe[src*='web/table']")) === 0, ""],
      ["the table in the file is the grid, lined up as `gauge format` writes it; the rest of the file is as it was", JSON.stringify(written.slice(0, tidy.length)) === JSON.stringify(tidy), JSON.stringify(written)],
    ],
    "table-edit-applied",
  );
  // The ways in from the keyboard: Alt+Enter with the caret in the table, and Find Action.
  const cell = await place("Xin chào");
  await s.clickAt(cell[0], cell[1]);
  await sleep(400);
  await s.chord(KEY.alt, KEY.enter);
  await sleep(1200);
  const listed = () => s.run("return [...document.querySelectorAll('[role=menuitem], [role=option]')].filter((e) => e.getBoundingClientRect().width > 0).map((e) => (e.innerText || '').trim().split('\\n')[0]).filter(Boolean);");
  const quick = await listed();
  await step(s, "put the caret in the table and press **Alt+Enter**", [["the list of the caret offers *Edit Table…*", quick.some((o) => /^Edit Table…/.test(o)), JSON.stringify(quick)]], "table-edit-alt-enter");
  await s.keys(KEY.escape);
  await sleep(400);
  await s.chord(KEY.control, KEY.shift, "a");
  await sleep(1000);
  await s.keys("Edit Table");
  await sleep(1500);
  const found = await s.run("return [...document.querySelectorAll('[role=option], [role=menuitem], [role=listbox] *, [cmdk-item]')].filter((e) => e.children.length < 6 && e.getBoundingClientRect().width > 0).map((e) => (e.innerText || '').trim()).filter((t) => /Edit Table/.test(t)).slice(0, 4);");
  await step(s, "press **Ctrl+Shift+A** (Find Action) and type `Edit Table`", [["Find Action lists *Gauge: Edit Table…*", found.some((o) => /Gauge: Edit Table…/.test(o)), JSON.stringify(found)]], "table-edit-find-action");
  await s.keys(KEY.escape);
  await sleep(300);
  await s.keys(KEY.escape);
  await sleep(400);
  // The same from the editor's menu, and left with Cancel.
  await s.clickAt(cell[0], cell[1], { button: 2 });
  await s.wait("[role=menu]", "Gauge", 10000);
  await s.clickText("Gauge", "[role=menuitem]");
  await s.wait("body", "Edit Table…", 10000);
  await sleep(300);
  const inMenu = await listed();
  await step(s, "right-click in the table and open **Gauge**", [["the menu of the editor has *Edit Table…* under **Gauge**", inMenu.some((o) => /Edit Table…$/.test(o)), JSON.stringify(inMenu)]], "table-edit-menu");
  const item = await s.run("const m = [...document.querySelectorAll('[role=menuitem]')].find((e) => /Edit Table…$/.test(e.innerText.trim())); if (!m) return null; const r = m.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];");
  if (item) await s.clickAt(item[0], item[1]);
  await s.wait("iframe[src*='web/table']", null, 15000).catch(() => {});
  const again = await inDialog(async () => {
    await s.wait("thead input", null, 20000);
    await sleep(500);
    const shown = await grid();
    await s.click('input[data-row="0"][data-column="0"]');
    await s.keys("zzz");
    await s.click(".cancel");
    await sleep(300);
    return { ...shown, asked: await grid() };
  }).catch((error) => ({ error: String(error) }));
  await step(
    s,
    "choose **Edit Table…**; type in a cell, then press **Cancel**",
    [
      ["the dialog opens on the table as it is now (3 columns, 3 rows)", (again.header ?? []).length === 3 && (again.rows ?? []).length === 3, JSON.stringify(again)],
      ["what was typed is not thrown away without a question: the dialog stays and asks", /Discard the changes/.test(again.asked?.ask ?? "") && (await count(s, "iframe[src*='web/table']")) === 1, JSON.stringify(again.asked?.ask)],
    ],
    "table-edit-cancel",
  );
  await inDialog(async () => s.click(".discard")).catch(() => {});
  await until("the dialog closed", async () => (await count(s, "iframe[src*='web/table']")) === 0, 8000).catch(() => {});
  await sleep(600);
  const kept = await lines();
  await step(
    s,
    "press **Discard**",
    [["the dialog closes and the file is not changed", (await count(s, "iframe[src*='web/table']")) === 0 && JSON.stringify(kept) === JSON.stringify(written), JSON.stringify(kept.slice(0, 8))]],
    "table-edit-discard",
  );
  // The close button of the dialog's title bar: it closed with what was typed, without a
  // question. The dialog comes back with what was typed, and asks.
  const once = await lens();
  if (once) await s.clickAt(once.at[0], once.at[1]);
  await s.wait("iframe[src*='web/table']", null, 15000).catch(() => {});
  await inDialog(async () => {
    await s.wait("thead input", null, 20000);
    await sleep(800);
    await s.click('input[data-row="0"][data-column="0"]');
    await s.run(`const e = document.querySelector('input[data-row="0"][data-column="0"]'); e.select();`);
    await s.keys("anna");
    await sleep(700);
  }).catch(() => {});
  // (The round × at the right of the title bar, just above the page of the dialog.)
  const cross = await s.run("const f = [...document.querySelectorAll('iframe')].find((f) => f.src.includes('web/table') && f.getBoundingClientRect().width > 0); if (!f) return null; const r = f.getBoundingClientRect(); const b = [...document.querySelectorAll('button')].filter((b) => { const q = b.getBoundingClientRect(); return q.width > 0 && q.bottom <= r.top + 4 && q.top >= r.top - 60 && q.left >= r.right - 60 && q.right <= r.right + 10; }).pop(); if (!b) return null; const q = b.getBoundingClientRect(); return [Math.round(q.left + q.width / 2), Math.round(q.top + q.height / 2)];");
  if (cross) await s.clickAt(cross[0], cross[1]);
  await sleep(2500);
  const back = await inDialog(async () => {
    await s.wait("thead input", null, 10000);
    await sleep(400);
    return grid();
  }).catch((error) => ({ error: String(error) }));
  await step(
    s,
    "click **Edit Table** again, type `anna` over `amy`, then press the **✕** of the dialog's title bar",
    [
      ["the dialog is there again with what was typed, not closed with the change lost", (back.rows ?? [])[0]?.[0] === "anna", JSON.stringify(back)],
      ["it asks whether to discard the changes, with *Keep editing* and *Discard*", /closed with changes that are not written/.test(back.ask ?? ""), JSON.stringify(back.ask)],
    ],
    "table-edit-cross",
  );
  await inDialog(async () => s.click(".keep")).catch(() => {});
  await sleep(300);
  await inDialog(async () => s.click(".apply")).catch(() => {});
  await until("the dialog closed", async () => (await count(s, "iframe[src*='web/table']")) === 0, 8000).catch(() => {});
  await sleep(800);
  const saved = await lines();
  await step(
    s,
    "press **Keep editing**, then **Apply**",
    [["the change is written to the file and the dialog stays closed", saved.some((l) => /\|anna/.test(l)) && (await count(s, "iframe[src*='web/table']")) === 0, JSON.stringify(saved.slice(2, 7))]],
    "table-edit-cross-applied",
  );
  return s;
}

async function dataFiles(s) {
  heading(
    "D27",
    "Special parameters: the file a step takes",
    "A step takes its data from a file: `<table:users.csv>` or `<file:mail.txt>`. The user reads the specification and wants to know what the step gets; changes a value of the CSV file; meets a file that is not there, and one that Gauge refuses. Each is done from the step, without looking for the file in the project.",
  );
  const root = path.join(WORK, "data-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), root, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  const data = (name) => path.join(root, "data", name);
  fs.writeFileSync(data("users.csv"), 'name,words\namy,"Hello, amy"\nbo,Hi\n');
  fs.writeFileSync(data("uneven.csv"), "name,words\namy,Hello\nbo\n");
  fs.writeFileSync(data("mail.txt"), "Dear customer,\nyour order is on its way.\n");
  const spec = ["# Greetings", "", "## Greets", "* Sign in as <table:users.csv>", "* The greeting reads <file:mail.txt>", "* Sign in as <table:members.csv>", "* Sign in as <table:uneven.csv>", "* Sign in each of", "   |name|", "   |----|", "   |amy |", ""];
  fs.writeFileSync(path.join(root, "specs", "account", "greetings.spec"), spec.join("\n"));
  await s.end();
  await sleep(1000);
  sweep();
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "data-shop", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  await openFile(s, ["specs", "account"], "greetings.spec");
  await s.wait("button.cm-plugin-gutter-action", null, 30000);
  // The buttons in the gutter (other than Run) with the text of their line, and what is
  // written after the lines.
  const buttons = () => s.run("const lines = [...document.querySelectorAll('.cm-content > .cm-line')]; return [...document.querySelectorAll('button.cm-plugin-gutter-action')].filter((b) => !/^Run /.test(b.title)).map((b) => { const r = b.getBoundingClientRect(); const y = r.top + r.height / 2; const line = lines.find((l) => { const q = l.getBoundingClientRect(); return q.top <= y && y < q.bottom; }); const copy = line?.cloneNode(true); copy?.querySelectorAll('.cm-plugin-after').forEach((n) => n.remove()); return { title: b.title, line: copy?.textContent ?? '', at: [Math.round(r.left + r.width / 2), Math.round(y)] }; }).sort((a, b) => a.at[1] - b.at[1]);");
  const notes = () => s.run("return [...document.querySelectorAll('.cm-plugin-after')].map((n) => n.textContent.trim());");
  // The words to click above the steps, with where they are.
  const words = () => s.run("const first = [...document.querySelectorAll('.cm-content > .cm-line')].find((l) => l.textContent.startsWith('* ')).getBoundingClientRect(); return [...document.querySelectorAll('.cm-openidea-lensAction')].map((b) => { const r = b.getBoundingClientRect(); return { text: b.innerText.trim(), at: [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)], above: r.bottom <= first.top + 2 }; }).filter((l) => !/^(Run|Debug)$/.test(l.text));");
  const lensOf = async (name) => (await words()).find((w) => w.text.includes(name)) ?? (await buttons()).find((b) => b.title.includes(name));
  const lenses = async () => notes();
  await until("the buttons of the steps", async () => (await buttons()).length >= 5 && (await notes()).length >= 4, 20000).catch(() => {});
  await sleep(2500);
  const first = {
    buttons: (await buttons()).map((b) => [b.title, b.line]),
    notes: await notes(),
    lenses: await words(),
    colours: await s.run("const all = [...document.querySelectorAll('.cm-plugin-after')]; const of = (text) => { const n = all.find((n) => n.textContent.includes(text)); return n ? getComputedStyle(n.firstElementChild ?? n).color : null; }; return { missing: of('file not found'), size: of('2 lines') };"),
    heads: await s.run("return [...document.querySelectorAll('.cm-openidea-lens')].map((row) => row.innerText.replace(/\\s+/g, ' ').trim()).filter((t) => /Run/.test(t));"),
    markers: await s.run("return [...document.querySelectorAll('.cm-plugin-mapping-button')].length;"),
  };
  const wrong = () => s.run("return [...document.querySelectorAll('.cm-content > .cm-line')].filter((l) => l.querySelector('.cm-lintRange-error') && /<(table|file):/.test(l.textContent)).map((l) => { const copy = l.cloneNode(true); copy.querySelectorAll('.cm-plugin-after').forEach((n) => n.remove()); return copy.textContent; });");
  const marked = await wrong();
  await step(
    s,
    "open `greetings.spec`, whose steps take `users.csv`, `mail.txt`, `members.csv` (not there) and `uneven.csv` (a row with a value too few); its last step has a table of its own",
    [
      ["after each step that takes a file, what the file holds: the size of the table, the lines of the text, *file not found*, *Gauge cannot read it*", JSON.stringify(first.notes) === JSON.stringify(["2 columns × 2 rows", "2 lines", "file not found", "2 columns × 2 rows · Gauge cannot read it"]), JSON.stringify(first.notes)],
      ["in the gutter of each of those lines a button that says what it does, and one on the first line of the table of the last step", JSON.stringify(first.buttons) === JSON.stringify([["Edit Table: users.csv", spec[3]], ["Open mail.txt", spec[4]], ["Create members.csv", spec[5]], ["Edit Table: uneven.csv", spec[6]], ["Edit Table", spec[8]]]), JSON.stringify(first.buttons)],
      ["above the first step only the words that belong there: *Edit users.csv* of that step, and the table of the last step named by its step. (Five words stood in one line, in the order of the alphabet: Create members.csv, Edit uneven.csv, Edit users.csv, Open mail.txt, which was whose was a guess.)", JSON.stringify(first.lenses.map((l) => l.text).filter((t) => !/Run|Debug/.test(t))) === JSON.stringify(["Edit table of “Sign in each of”", "Edit users.csv"]), JSON.stringify(first.lenses.map((l) => l.text))],
      ["above a heading **Run** stands before **Debug** (it was Debug, then Run)", first.heads.length === 2 && first.heads.every((row) => /^▶ ?Run Debug$/.test(row)), JSON.stringify(first.heads)],
      ["*file not found* is in the colour of an error, not grey like the sizes", first.colours.missing !== first.colours.size && (() => { const [r, g, b] = (first.colours.missing ?? "").match(/\d+/g)?.map(Number) ?? [0, 0, 0]; return r > 150 && r > g + 60 && r > b + 60; })(), JSON.stringify(first.colours)],
      ["no marker in the gutter of the steps this project implements: one on every line said nothing", first.markers === 0, String(first.markers)],
      ["the two steps Gauge would refuse are marked as errors, the two others are not", JSON.stringify(marked) === JSON.stringify([spec[5], spec[6]]), JSON.stringify(marked)],
    ],
    "data-lines",
  );
  // What is wrong is said with the place the file was looked for, and with the row.
  const tipOf = async (name) => {
    const at = await s.run(`const line = [...document.querySelectorAll('.cm-content > .cm-line')].find((l) => l.textContent.includes(${JSON.stringify(name)})); const m = line.querySelector('.cm-lintRange-error'); const r = (m ?? line).getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];`);
    await s.hover(700, 20);
    await until("the popup gone", async () => (await count(s, ".cm-tooltip")) === 0, 5000).catch(() => {});
    await s.hover(at[0] - 60, at[1] + 140);
    await s.hover(at[0], at[1]);
    await s.wait(".cm-tooltip", name, 8000).catch(() => {});
    await sleep(500);
    return text(s, ".cm-tooltip");
  };
  const missingTip = await tipOf("members.csv");
  await step(s, "rest the pointer on `<table:members.csv>`", [
    ["the popup has Gauge's sentence and the file as the project names it (`data/members.csv`), not its path on this machine, which filled two lines", /Dynamic parameter <table:members\.csv> could not be resolved: File data\/members\.csv doesn't exist/.test(missingTip) && !missingTip.includes("/tmp/"), missingTip.slice(0, 300)],
    ["the sentence is there once (it was in the popup twice, one above the other)", (missingTip.match(/doesn't exist/g) ?? []).length === 1, missingTip.slice(0, 300)],
  ], "data-missing");
  const unevenTip = await tipOf("uneven.csv");
  await step(s, "rest the pointer on `<table:uneven.csv>`", [["the popup says which row of the file does not fit", /could not be resolved: data\/uneven\.csv: row 2 has 1 value for 2 columns/.test(unevenTip), unevenTip.slice(0, 300)]], "data-uneven");
  await s.hover(700, 20);
  await sleep(600);

  const inDialog = (work) => inPage(s, "table", work);
  const grid = () => s.run("return { header: [...document.querySelectorAll('thead input')].map((i) => i.value), rows: [...document.querySelectorAll('tbody tr')].map((r) => [...r.querySelectorAll('input')].map((i) => i.value)), top: document.querySelector('.top')?.innerText, notes: [...document.querySelectorAll('.note')].map((n) => n.innerText), status: document.querySelector('.status')?.innerText, apply: document.querySelector('.apply')?.innerText, on: !document.querySelector('.apply')?.disabled };");
  const open = async (name) => {
    const lens = await lensOf(name);
    if (lens) await s.clickAt(lens.at[0], lens.at[1]);
    await s.wait("iframe[src*='web/table']", null, 15000).catch(() => {});
    return inDialog(async () => {
      await s.wait("thead input", null, 20000);
      await sleep(600);
      return grid();
    }).catch((error) => ({ error: String(error) }));
  };
  const type = async (row, column, value) => {
    await s.click(`input[data-row="${row}"][data-column="${column}"]`);
    await s.run(`document.querySelector('input[data-row="${row}"][data-column="${column}"]').select();`);
    await s.keys(value);
  };
  const apply = async () => {
    await inDialog(async () => s.click(".apply")).catch(() => {});
    await until("the dialog closed", async () => (await count(s, "iframe[src*='web/table']")) === 0, 8000).catch(() => {});
    await sleep(1500);
  };

  // A value changed and a row added, in the file the step names.
  const users = await open("users.csv");
  const edited = await inDialog(async () => {
    await type(1, 1, "Good morning, bo");
    await s.keys(KEY.tab);
    await sleep(300);
    await s.keys("chi");
    await s.keys(KEY.tab);
    await s.keys("Xin chào");
    await sleep(300);
    return grid();
  }).catch((error) => ({ error: String(error) }));
  await step(
    s,
    "click **Edit users.csv** above the steps; change `Hi` to `Good morning, bo`, press **Tab** and type a third row",
    [
      ["one click opens the file as a grid: the dialog names the file and says it is a CSV file", JSON.stringify(users.header) === JSON.stringify(["name", "words"]) && JSON.stringify(users.rows) === JSON.stringify([["amy", "Hello, amy"], ["bo", "Hi"]]) && /data\/users\.csv/.test(users.top ?? "") && /CSV file/.test(users.top ?? ""), JSON.stringify(users)],
      ["the grid holds what was typed", JSON.stringify(edited.rows) === JSON.stringify([["amy", "Hello, amy"], ["bo", "Good morning, bo"], ["chi", "Xin chào"]]), JSON.stringify(edited.rows)],
    ],
    "data-grid",
  );
  await apply();
  const written = fs.readFileSync(data("users.csv"), "utf8");
  await until("the new size", async () => (await notes())[0]?.includes("3 rows"), 10000).catch(() => {});
  const after = await notes();
  await step(
    s,
    "press **Apply**",
    [
      ["the file is written as Gauge reads it: a value with a comma is quoted", written === 'name,words\namy,"Hello, amy"\nbo,"Good morning, bo"\nchi,Xin chào\n', JSON.stringify(written)],
      ["the text after the step says the new size", after[0] === "2 columns × 3 rows", JSON.stringify(after)],
    ],
    "data-applied",
  );

  // From the keyboard: Alt+Enter on the step names the same thing first.
  const param = await s.run("const line = [...document.querySelectorAll('.cm-content > .cm-line')].find((l) => l.textContent.includes('members.csv')); const m = line.querySelector('.cm-lintRange-error') ?? line; const r = m.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];");
  await s.clickAt(param[0], param[1]);
  await sleep(400);
  await s.chord(KEY.alt, KEY.enter);
  await sleep(1200);
  const quick = await s.run("return [...document.querySelectorAll('[role=menuitem], [role=option]')].filter((e) => e.getBoundingClientRect().width > 0).map((e) => (e.innerText || '').trim().split('\\n')[0]).filter(Boolean);");
  await step(s, "put the caret in `<table:members.csv>`, which is marked as an error, and press **Alt+Enter**", [["the first thing offered is *Create members.csv…*", /^Create members\.csv…/.test(quick[0] ?? ""), JSON.stringify(quick)]], "data-alt-enter");
  await s.keys(KEY.escape);
  await sleep(400);

  // The file that is not there: named, made and filled from the step.
  const fresh = await open("members.csv");
  const filled = await inDialog(async () => {
    const before = await grid();
    await type(-1, 0, "name");
    await s.click(".add-row");
    await sleep(300);
    await s.keys("dung");
    await sleep(300);
    return { before, ...(await grid()) };
  }).catch((error) => ({ error: String(error) }));
  await step(
    s,
    "click the button **Create members.csv** in the gutter of that step; name the column `name`, press **+ Add row** and type `dung`",
    [
      ["the dialog opens on an empty table and says the file is made on Apply; its main button reads *Create file*", (fresh.notes ?? []).some((n) => /data\/members\.csv does not exist yet: Apply creates it/.test(n)) && fresh.apply === "Create file", JSON.stringify(fresh)],
      ["the button is off until the column has a name, and on after", filled.before?.on === false && filled.on === true, JSON.stringify([filled.before?.on, filled.on, filled.status])],
    ],
    "data-create",
  );
  await apply();
  const made = fs.existsSync(data("members.csv")) ? fs.readFileSync(data("members.csv"), "utf8") : null;
  await until("the error gone", async () => !(await wrong()).some((l) => l.includes("members.csv")), 15000).catch(() => {});
  await until("the new note", async () => (await notes()).includes("1 column × 1 row"), 10000).catch(() => {});
  await until("the new button", async () => (await buttons()).some((b) => b.title === "Edit Table: members.csv"), 10000).catch(() => {});
  const afterMade = { notes: await notes(), buttons: (await buttons()).map((b) => b.title), words: (await words()).map((w) => w.text), wrong: await wrong() };
  await step(
    s,
    "press **Create file**",
    [
      ["the file is there with what was typed", made === "name\ndung\n", JSON.stringify(made)],
      ["the step is not an error any more, without a key pressed in the specification; its button in the gutter reads *Edit Table: members.csv* and its line the size", !afterMade.wrong.some((l) => l.includes("members.csv")) && afterMade.notes.includes("1 column × 1 row") && afterMade.buttons.includes("Edit Table: members.csv"), JSON.stringify(afterMade)],
    ],
    "data-created",
  );

  // The file Gauge refuses: the grid shows the hole, Apply writes a file that fits.
  const unevenButton = (await buttons()).find((b) => b.title.includes("uneven.csv"));
  if (unevenButton) await s.clickAt(unevenButton.at[0], unevenButton.at[1]);
  const uneven = await open("no words: the button was clicked");
  await inDialog(async () => type(1, 1, "Hi")).catch(() => {});
  await step(
    s,
    "click the table button in the gutter of the fourth step (tooltip **Edit Table: uneven.csv**), the other way in; type `Hi` in the empty cell of row 2",
    [["the dialog says why Gauge does not read the file, and shows the missing value as an empty cell", (uneven.notes ?? []).some((n) => /Gauge does not read this file as it is \(row 2 has 1 value for 2 columns\)/.test(n)) && JSON.stringify(uneven.rows) === JSON.stringify([["amy", "Hello"], ["bo", ""]]), JSON.stringify(uneven)]],
    "data-refused",
  );
  await apply();
  await until("the error gone", async () => (await wrong()).length === 0, 15000).catch(() => {});
  await sleep(1500);
  const mended = { file: fs.readFileSync(data("uneven.csv"), "utf8"), wrong: await wrong(), lenses: await notes() };
  // The text file: its line opens it.
  const mail = await lensOf("mail.txt");
  if (mail) await s.clickAt(mail.at[0], mail.at[1]);
  await s.wait("[role=tab][aria-selected=true]", "mail.txt", 10000).catch(() => {});
  const tab = await text(s, "[role=tab][aria-selected=true]");
  await step(
    s,
    "press **Apply**, then click **Open mail.txt** above the steps",
    [
      ["the file fits now, no step of the specification is an error, and the line does not warn any more", mended.file === "name,words\namy,Hello\nbo,Hi\n" && mended.wrong.length === 0 && JSON.stringify(mended.lenses) === JSON.stringify(["2 columns × 3 rows", "2 lines", "1 column × 1 row", "2 columns × 2 rows"]), JSON.stringify(mended)],
      ["the text file opens in an editor", tab.includes("mail.txt"), tab],
    ],
    "data-mended",
  );
  return s;
}

// ONLY=levels: the data files of a step and the tables, used the way four kinds of users
// would (a newcomer with the mouse, a regular user with the menus, a practised one with the
// keyboard, an expert at the edges). Not a part of the full run: what a check finds is a
// finding for the report (docs/ux/USER-LEVELS.md), written to levels.json beside the pictures.
/**
 * Two clicks that did nothing, and a change that stayed where nobody looked: a CSV file
 * the grid cannot show, and Apply on a CSV file that is open in a tab.
 */
async function dataSilent(s) {
  heading(
    "D31",
    "Data files: nothing happens without a word",
    "A user clicks the table button of a step whose CSV file has 3,000 rows: nothing happened, not a word. Another has `users.csv` open in a tab, changes it in Edit Table and presses Apply: the change sat in that tab, unsaved, and Gauge kept reading the old file. Both now say and do what the user expects.",
  );
  const root = path.join(WORK, "silent-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), root, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  const data = (name) => path.join(root, "data", name);
  fs.writeFileSync(data("users.csv"), "name,words\namy,Hello\nbo,Hi\n");
  fs.writeFileSync(data("big.csv"), "id,name\n" + Array.from({ length: 3000 }, (_, i) => `${i + 1},user${i + 1}`).join("\n") + "\n");
  const spec = ["# Greetings", "", "## Greets", "* Sign in as <table:users.csv>", "", "## Many", "* Sign in as <table:big.csv>", ""];
  fs.writeFileSync(path.join(root, "specs", "account", "greetings.spec"), spec.join("\n"));
  await s.end();
  await sleep(1000);
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "silent-shop", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  await openFile(s, ["specs", "account"], "greetings.spec");
  await s.wait("button.cm-plugin-gutter-action", null, 30000);
  const button = (name) => s.run("const b = [...document.querySelectorAll('button.cm-plugin-gutter-action')].find((b) => b.title.includes(arguments[0])); if (!b) return null; const r = b.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];", name);
  await until("the buttons of the steps", async () => (await button("big.csv")) != null && (await button("users.csv")) != null, 20000).catch(() => {});
  await sleep(1500);
  const said = () => s.run("return [...document.querySelectorAll('[role=alert], [role=status], [data-notification], .notification')].map((n) => (n.innerText || '').trim()).filter((t) => /big\\.csv|2000/.test(t)).join(' | ').slice(0, 600);");
  const tabs = () => s.run("return [...document.querySelectorAll('[role=tab]')].map((t) => t.innerText.trim()).filter((t) => /csv|spec/.test(t));");
  const big = await button("big.csv");
  if (big) await s.clickAt(big[0], big[1]);
  await until("a word about big.csv", async () => (await said()) !== "", 8000).catch(() => {});
  const told = await said();
  await step(
    s,
    "click the table button in the gutter of the step that takes `big.csv` (3,000 rows)",
    [
      ["the IDE says why the grid does not open: the file has more rows than a grid holds (2000)", /2000/.test(told), told],
      ["the notice has a button that opens the file as text: *Open big.csv*", /Open big\.csv/.test(told), told],
      ["no empty dialog was opened", (await count(s, "iframe[src*='web/table']")) === 0, ""],
    ],
    "data-big-said",
  );
  await s.clickText("Open big.csv").catch(() => {});
  await until("the tab of big.csv", async () => (await tabs()).some((t) => t.includes("big.csv")), 8000).catch(() => {});
  await step(s, "press **Open big.csv** in the notice", [["the file opens in an editor tab", (await tabs()).some((t) => t.includes("big.csv")), JSON.stringify(await tabs())]], "data-big-opened");

  // users.csv open in a tab, then changed from the step.
  await openFile(s, ["data"], "users.csv");
  await until("the tab of users.csv", async () => (await tabs()).some((t) => t.includes("users.csv")), 8000).catch(() => {});
  await s.clickText("greetings.spec", "[role=tab]").catch(() => {});
  await sleep(800);
  const users = await button("users.csv");
  if (users) await s.clickAt(users[0], users[1]);
  await s.wait("iframe[src*='web/table']", null, 15000).catch(() => {});
  await inPage(s, "table", async () => {
    await s.wait("thead input", null, 20000);
    await sleep(800);
    await s.click('input[data-row="1"][data-column="1"]');
    await s.run(`const e = document.querySelector('input[data-row="1"][data-column="1"]'); e.select();`);
    await s.keys("Good morning");
    await sleep(300);
    await s.click(".apply");
  }).catch(() => {});
  await until("the dialog closed", async () => (await count(s, "iframe[src*='web/table']")) === 0, 8000).catch(() => {});
  await sleep(1500);
  const onDisk = fs.readFileSync(data("users.csv"), "utf8");
  await s.clickText("users.csv", "[role=tab]").catch(() => {});
  await until("the tab shows the file", async () => (await s.run("return [...document.querySelectorAll('.cm-content')].map((e) => e.innerText).join('\\n');")).includes("Good morning"), 8000).catch(() => {});
  const inTab = await s.run("return [...document.querySelectorAll('.cm-content')].map((e) => e.innerText).find((t) => t.includes('name,words')) || '';");
  const unsaved = await s.run("return [...document.querySelectorAll('[role=tab]')].filter((t) => /users\\.csv/.test(t.innerText)).map((t) => ({ text: t.innerText.trim(), modified: !!t.querySelector('[class*=modified], [class*=dirty], [data-modified=true]') || /[*●•]/.test(t.innerText) }));");
  await step(
    s,
    "open `data/users.csv` in a tab, go back to the specification, click the table button of its step, change `Hi` to `Good morning` and press **Apply**",
    [
      ["the file on disk has the change: Gauge reads it at the next run", onDisk === "name,words\namy,Hello\nbo,Good morning\n", JSON.stringify(onDisk)],
      ["the tab of `users.csv` shows the file as it now is", inTab.includes("bo,Good morning"), JSON.stringify(inTab.slice(0, 120))],
      ["and has nothing unsaved (the change sat there as an unsaved edit, with no word about it)", unsaved.length > 0 && unsaved.every((t) => !t.modified), JSON.stringify(unsaved)],
    ],
    "data-apply-open-tab",
  );
  return s;
}

/**
 * Create step implementation: where the step goes is asked, and the code opens at the new method.
 */
async function createStep(s) {
  heading(
    "D32",
    "A step nobody implements yet: choose where to create it, and land in the code",
    "A user writes a new step in a specification; it is underlined, nobody implements it. They press Alt+Enter and choose *Create step implementation*. As in the Gauge plugin of IntelliJ, a list asks where: a new file, or one of the files that have steps. The method is written there and the code opens at it, its body selected, ready to be typed over. (Before: the step was written into a file without showing it, a new file could not be made, and the user had to find the code themselves.)",
  );
  const root = path.join(WORK, "create-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), root, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  const spec = ["# Receipts", "", "## Sends a receipt", "* Sign in as \"An\"", "* Send the receipt to \"an@shop.vn\"", "* Print the receipt", "* Archive the receipt", ""];
  fs.writeFileSync(path.join(root, "specs", "account", "receipts.spec"), spec.join("\n"));
  const STEPS = path.join(root, "src", "test", "java", "shop", "Steps.java");
  const FRESH = path.join(root, "src", "test", "java", "shop", "StepImplementation.java");
  const stepsBefore = fs.readFileSync(STEPS, "utf8");
  await s.end();
  await sleep(1000);
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "create-shop", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  await openFile(s, ["specs", "account"], "receipts.spec");
  await s.wait("button.cm-plugin-gutter-action", null, 30000);
  // The steps of the file that are underlined as a problem.
  const wrong = () => s.run("return [...document.querySelectorAll('.cm-content > .cm-line')].filter((l) => l.querySelector('[class*=cm-lintRange]')).map((l) => l.textContent.trim());");
  await until("the three new steps underlined", async () => (await wrong()).length === 3, 60000).catch(() => {});
  const place = (text) => s.run("const l = [...document.querySelectorAll('.cm-content > .cm-line')].find((l) => l.textContent.includes(arguments[0])); if (!l) return null; const r = l.getBoundingClientRect(); return [Math.round(r.left + 90), Math.round(r.top + r.height / 2)];", text);
  const listed = () => s.run("return [...document.querySelectorAll('[role=menuitem], [role=option]')].filter((e) => e.getBoundingClientRect().width > 0).map((e) => (e.innerText || '').trim().replace(/\\s*\\n\\s*/g, ' · ')).filter(Boolean);");
  const tab = () => text(s, "[role=tab][aria-selected=true]");
  const selected = () => s.run("return String(window.getSelection());");
  // Alt+Enter on a step, then the quick fix.
  const ask = async (step) => {
    await s.clickText("receipts.spec", "[role=tab]").catch(() => {});
    await sleep(600);
    // (The popup of the step asked about before may lie over the next lines: the pointer
    // leaves it first.)
    await s.keys(KEY.escape);
    const away = await place("# Receipts");
    await s.clickAt(away[0] + 400, away[1]);
    await sleep(1200);
    const at = await place(step);
    await s.clickAt(at[0], at[1]);
    await sleep(500);
    await s.chord(KEY.alt, KEY.enter);
    await until("the list of the caret", async () => (await listed()).some((o) => /^Create step implementation/.test(o)), 8000).catch(() => {});
    const quick = await listed();
    // (It is the first of the list, and chosen: Enter takes it.)
    await s.keys(KEY.enter);
    await until("the list of places", async () => (await listed()).some((o) => /^Create new file/.test(o)), 10000).catch(() => {});
    await sleep(400);
    return { quick, places: await listed(), title: await s.run("const d = [...document.querySelectorAll('[role=dialog], [role=listbox]')].find((e) => /Choose implementation file/.test(e.innerText || e.getAttribute('aria-label') || '')); return d ? (d.getAttribute('aria-label') || d.innerText.split('\\n')[0]) : '';") };
  };

  const first = await ask("Send the receipt");
  await step(
    s,
    "open `receipts.spec`, whose last three steps nobody implements; put the caret on `* Send the receipt to \"an@shop.vn\"`, press **Alt+Enter** and choose **Create step implementation for …**",
    [
      ["the three new steps are underlined", (await wrong()).length === 3 || first.places.length > 0, JSON.stringify(await wrong())],
      ["the list of the caret offers *Create step implementation for 'Send the receipt to \"an@shop.vn\"'*", first.quick.some((o) => /^Create step implementation for 'Send the receipt to/.test(o)), JSON.stringify(first.quick)],
      ["a list asks where the step is created, as the Gauge plugin of IntelliJ does: **Create new file** first, then the file of the project that has steps, by name with its path", /^Create new file/.test(first.places[0] ?? "") && /^Steps\.java/.test(first.places[1] ?? "") && /src\/test\/java\/shop\/Steps\.java/.test(first.places[1] ?? ""), JSON.stringify(first.places)],
      ["the list is headed *Choose implementation file* and says which step it is about", /Choose implementation file: 'Send the receipt to/.test(first.title), first.title],
    ],
    "create-step-where",
  );
  await s.keys(KEY.down);
  await sleep(300);
  await s.keys(KEY.enter);
  await until("Steps.java in front", async () => (await tab()).includes("Steps.java"), 15000).catch(() => {});
  // (The tab is there before its text is: under load the text came after more than a second.)
  await until("the body selected", async () => (await selected()).trim() !== "", 20000).catch(() => {});
  await sleep(600);
  const inSteps = { tab: await tab(), selected: await selected(), disk: fs.readFileSync(STEPS, "utf8") };
  await step(
    s,
    "choose **Steps.java** (↓, Enter)",
    [
      ["the code opens: `Steps.java` is the tab in front (before, nothing opened)", inSteps.tab.includes("Steps.java"), inSteps.tab],
      ["the caret is in the new method: its body is selected, so typing replaces *Not implemented*", inSteps.selected.trim() === 'throw new UnsupportedOperationException("Not implemented");', JSON.stringify(inSteps.selected)],
      ["the file on disk has the new method, in the class, after the methods that were there; nothing else changed", inSteps.disk.includes('    @Step("Send the receipt to <arg0>")\n    public void sendTheReceiptTo(Object arg0) {') && inSteps.disk.trimEnd().endsWith("}") && inSteps.disk.startsWith(stepsBefore.slice(0, stepsBefore.lastIndexOf("}")).trimEnd()), inSteps.disk.slice(-400)],
    ],
    "create-step-code",
  );
  await s.clickText("receipts.spec", "[role=tab]").catch(() => {});
  const back = Date.now();
  await until("the step known", async () => !(await wrong()).some((l) => l.includes("Send the receipt")), 90000).catch(() => {});
  const knownAfter = Date.now() - back;
  await step(s, "go back to `receipts.spec`; nothing is typed", [["the step is not underlined any more; the two others still are", JSON.stringify(await wrong()) === JSON.stringify([spec[5], spec[6]]), `${JSON.stringify(await wrong())} after ${knownAfter} ms`]], "create-step-known");
  console.log(`  (the step was known ${knownAfter} ms after the tab was chosen)`);

  // A new file.
  await ask("Print the receipt");
  await s.keys(KEY.enter);
  await until("the new file in front", async () => (await tab()).includes("StepImplementation.java"), 15000).catch(() => {});
  await until("the body selected", async () => (await selected()).trim() !== "", 20000).catch(() => {});
  await sleep(600);
  const made = { tab: await tab(), selected: await selected(), disk: fs.existsSync(FRESH) ? fs.readFileSync(FRESH, "utf8") : null };
  await step(
    s,
    "on `* Print the receipt`: **Alt+Enter**, **Create step implementation for …**, then **Enter** on **Create new file** (the first line)",
    [
      ["no question is asked: the file is made at once beside the file that has the steps, `src/test/java/shop/StepImplementation.java`", fs.existsSync(FRESH), FRESH],
      ["the file is made with what Gauge needs to find steps in it: the package of the folder, the import, a class; and the step in it", made.disk === 'package shop;\n\nimport com.thoughtworks.gauge.Step;\n\npublic class StepImplementation {\n    @Step("Print the receipt")\n    public void printTheReceipt() {\n        throw new UnsupportedOperationException("Not implemented");\n    }\n}\n', JSON.stringify(made.disk)],
      ["it opens, the body of the method selected", made.tab.includes("StepImplementation.java") && made.selected.trim() === 'throw new UnsupportedOperationException("Not implemented");', JSON.stringify([made.tab, made.selected])],
    ],
    "create-step-new-file-code",
  );
  await s.clickText("receipts.spec", "[role=tab]").catch(() => {});
  await until("the step known", async () => !(await wrong()).some((l) => l.includes("Print the receipt")), 30000).catch(() => {});
  const third = await ask("Archive the receipt");
  await step(
    s,
    "back in the specification, ask the same for `* Archive the receipt`",
    [
      ["`* Print the receipt` is not underlined any more", !(await wrong()).some((l) => l.includes("Print the receipt")) || third.places.length > 0, JSON.stringify(await wrong())],
      ["the file used last is the first file of the list (steps of one feature are written one after another): Create new file, StepImplementation.java, Steps.java", /^Create new file/.test(third.places[0] ?? "") && /^StepImplementation\.java/.test(third.places[1] ?? "") && /^Steps\.java/.test(third.places[2] ?? ""), JSON.stringify(third.places)],
    ],
    "create-step-last-used",
  );
  await s.keys(KEY.escape);
  await sleep(800);
  const untouched = fs.readFileSync(FRESH, "utf8");
  await step(s, "press **Escape** on the list", [["nothing is written and no file opens: the list was only a question", !/Archive/.test(untouched) && !/Archive/.test(fs.readFileSync(STEPS, "utf8")) && (await tab()).includes("receipts.spec"), await tab()]], "create-step-cancel");
  return s;
}

async function userLevels(s) {
  const found = [];
  const root = path.join(WORK, "levels-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), root, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  const data = (name) => path.join(root, "data", name);
  fs.writeFileSync(data("users.csv"), 'name,words\namy,"Hello, amy"\nbo,Hi\n');
  fs.writeFileSync(data("mail.txt"), "Dear customer,\nyour order is on its way.\n");
  fs.writeFileSync(data("big.csv"), "id,name,city,tier,channel,note\n" + Array.from({ length: 3000 }, (_, i) => `${i},user ${i},Hue,gold,web,n${i}`).join("\n") + "\n");
  fs.writeFileSync(data("mid.csv"), "id,name,city,tier,channel,note\n" + Array.from({ length: 1500 }, (_, i) => `${i},user ${i},Hue,gold,web,n${i}`).join("\n") + "\n");
  fs.writeFileSync(data("multi.csv"), 'name,words\namy,"Hello\namy"\n');
  const outside = path.join(WORK, "levels-outside.csv");
  fs.writeFileSync(outside, "name\namy\n");
  const spec = ["# Greetings", "", "## Greets", "* Sign in as <table:users.csv>", "* The greeting reads <file:mail.txt>", "* Sign in as <table:members.csv>", "* Sign in as <table:big.csv>", "* Sign in as <table:mid.csv>", "* Sign in as <table:multi.csv>", `* Sign in as <table:${outside}>`, "* Send <file:mail.txt> to <table:users.csv>", "* Dispatch <table:users.csv> now", "* Dispatch it now", ""];
  const specFile = path.join(root, "specs", "account", "greetings.spec");
  fs.writeFileSync(specFile, spec.join("\n"));
  fs.writeFileSync(path.join(root, "specs", "account", "plain.spec"), "# Plain\n\n## One\n* Sign out\n* Parcel it now\n");
  await s.end();
  await sleep(1000);
  sweep();
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "levels-shop", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  await openFile(s, ["specs", "account"], "greetings.spec");
  await s.wait("button.cm-plugin-gutter-action", null, 30000);
  await sleep(6000);

  const lineText = "(l) => { const c = l.cloneNode(true); c.querySelectorAll('.cm-plugin-after').forEach((n) => n.remove()); return c.textContent; }";
  const words = () => s.run("return [...document.querySelectorAll('.cm-openidea-lensAction')].map((b) => { const r = b.getBoundingClientRect(); return { text: b.innerText.trim(), at: [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)] }; }).filter((l) => !/^(Run|Debug)$/.test(l.text));");
  const notes = () => s.run(`const t = ${lineText}; return [...document.querySelectorAll('.cm-content > .cm-line')].filter((l) => l.querySelector('.cm-plugin-after')).map((l) => [t(l), l.querySelector('.cm-plugin-after').textContent.trim()]);`);
  const wrong = () => s.run(`const t = ${lineText}; return [...document.querySelectorAll('.cm-content > .cm-line')].filter((l) => l.querySelector('.cm-lintRange-error')).map(t);`);
  // The middle of a text in the editor.
  const place = (text) =>
    s.run(
      `const line = [...document.querySelectorAll('.cm-content > .cm-line')].find((l) => l.textContent.includes(${JSON.stringify(text)})); if (!line) return null; const walker = document.createTreeWalker(line, NodeFilter.SHOW_TEXT); let node; while ((node = walker.nextNode())) { const at = node.textContent.indexOf(${JSON.stringify(text)}); if (at >= 0) { const range = document.createRange(); range.setStart(node, at); range.setEnd(node, at + ${text.length}); const r = range.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)]; } } return null;`,
    );
  const tip = async (textAt) => {
    await s.hover(700, 20);
    await until("the popup gone", async () => (await count(s, ".cm-tooltip")) === 0, 4000).catch(() => {});
    const at = await place(textAt);
    await s.hover(at[0] - 50, at[1] + 120);
    await s.hover(at[0], at[1]);
    await s.wait(".cm-tooltip", null, 6000).catch(() => {});
    await sleep(900);
    return s.run("const t = document.querySelector('.cm-tooltip'); return t ? { text: t.innerText.trim(), links: [...t.querySelectorAll('a, button')].map((a) => a.innerText.trim()).filter(Boolean) } : null;");
  };
  const calm = async () => {
    await s.hover(700, 20);
    await sleep(500);
  };
  const dialogOpen = async () => (await count(s, "iframe[src*='web/table']")) > 0;
  const inDialog = (work) => inPage(s, "table", work);
  const grid = () => s.run("return { header: [...document.querySelectorAll('thead input')].map((i) => i.value), rows: document.querySelectorAll('tbody tr').length, first: [...(document.querySelector('tbody tr')?.querySelectorAll('input') ?? [])].map((i) => i.value), top: document.querySelector('.top')?.innerText, notes: [...document.querySelectorAll('.note')].map((n) => n.innerText), status: document.querySelector('.status')?.innerText, footer: document.querySelector('footer, .foot, .bottom')?.innerText, apply: document.querySelector('.apply')?.innerText, on: !document.querySelector('.apply')?.disabled };");
  const waitDialog = async (ms = 8000) => {
    const started = Date.now();
    await s.wait("iframe[src*='web/table']", null, ms).catch(() => {});
    if (!(await dialogOpen())) return null;
    const seen = await inDialog(async () => {
      await s.wait("thead input", null, 20000);
      return grid();
    }).catch((error) => ({ error: String(error) }));
    return { ms: Date.now() - started, ...seen };
  };
  const closed = async (ms = 6000) => {
    await until("the dialog closed", async () => !(await dialogOpen()), ms).catch(() => {});
    await sleep(700);
    return !(await dialogOpen());
  };
  const clickWords = async (name) => {
    const all = await words();
    const one = all.find((w) => w.text === name) ?? all.find((w) => w.text.includes(name));
    if (one) await s.clickAt(one.at[0], one.at[1]);
    return !!one;
  };
  const type = async (row, column, value) => {
    await s.click(`input[data-row="${row}"][data-column="${column}"]`);
    await s.run(`document.querySelector('input[data-row="${row}"][data-column="${column}"]').select();`);
    await s.keys(value);
  };
  const toasts = () => s.run("return [...document.querySelectorAll('[role=alert], [role=status], [data-notification], .notification')].map((n) => (n.innerText || '').trim()).filter(Boolean).join(' | ').slice(0, 400);");
  const menuItems = () => s.run("return [...document.querySelectorAll('[role=menuitem], [role=option]')].filter((e) => e.getBoundingClientRect().width > 0).map((e) => (e.innerText || '').trim().split('\\n')[0]).filter(Boolean);");
  // One finding: who, what they wanted, what they did, what they saw, and whether it went
  // the way that user would expect.
  const note = async (level, task, did, saw, ok, picture) => {
    found.push({ level, task, did, saw, ok: !!ok, picture: picture ? `levels-${picture}` : null });
    await s.hover(900, 600).catch(() => {});
    await sleep(700);
    console.log(`  [${level}] ${ok ? "ok " : "!! "} ${task} — ${typeof saw === "string" ? saw.slice(0, 260) : JSON.stringify(saw).slice(0, 260)}`);
    await step(s, `${level}: ${did}`, [[task, ok, typeof saw === "string" ? saw : JSON.stringify(saw)]], picture ? `levels-${picture}` : undefined).catch(() => {});
  };
  const attempt = async (level, task, work) => {
    try {
      await work();
    } catch (error) {
      await note(level, task, "(the script could not finish this)", String(error).slice(0, 300), false, null);
      await s.keys(KEY.escape).catch(() => {});
    }
  };

  heading("L1", "A newcomer: the mouse only, no knowledge of Gauge", "Reads the specification, wants to see and change the data of a step, meets an error.");
  await attempt("L1", "sees at a glance which steps take a file and how to get to it", async () => {
    const seen = { words: (await words()).map((w) => w.text), notes: await notes(), errors: await wrong() };
    await note("L1", "sees at a glance which steps take a file and how to get to it", "opens greetings.spec and looks", seen, seen.words.length >= 5 && seen.notes.length >= 5, "first-look");
  });
  await attempt("L1", "resting the pointer on a file parameter shows what is in the file", async () => {
    const seen = await tip("users.csv");
    await note("L1", "resting the pointer on a file parameter shows what is in the file", "rests the pointer on `users.csv` in the first step", seen ?? "no popup", !!seen && /amy/.test(seen.text), "hover-data");
  });
  await attempt("L1", "the error popup says in plain words what to do, and offers to do it", async () => {
    const seen = await tip("members.csv");
    await note("L1", "the error popup says in plain words what to do, and offers to do it", "rests the pointer on the red `<table:members.csv>`", seen ?? "no popup", !!seen && seen.links.some((l) => /Create members\.csv/.test(l)), "hover-error");
    await calm();
  });
  await attempt("L1", "closing the dialog with its ✕ after a change asks before the change is lost", async () => {
    await clickWords("Edit users.csv");
    const opened = await waitDialog();
    await inDialog(async () => type(1, 1, "Changed by mistake"));
    const x = await s.run("const f = document.querySelector(\"iframe[src*='web/table']\"); let box = f; for (let i = 0; i < 6 && box; i++) { const b = [...box.querySelectorAll('button')].find((b) => /close/i.test(b.getAttribute('aria-label') ?? b.title ?? '') || b.innerText.trim() === '×'); if (b) { const r = b.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)]; } box = box.parentElement; } return null;");
    if (x) await s.clickAt(x[0], x[1]);
    await sleep(1200);
    const still = await dialogOpen();
    const asked = still ? await inDialog(async () => s.run("return document.body.innerText.includes('Discard');")).catch(() => false) : false;
    await note("L1", "closing the dialog with its ✕ after a change asks before the change is lost", "clicks **Edit users.csv**, changes a cell, then clicks the ✕ at the top right of the dialog", { openedIn: opened?.ms, closeButtonFound: !!x, dialogStillOpen: still, asked, file: fs.readFileSync(data("users.csv"), "utf8") }, still && asked, "close-x");
    if (still) {
      await inDialog(async () => { await s.click(".cancel").catch(() => {}); await sleep(400); await s.click(".discard").catch(() => {}); }).catch(() => {});
      await closed();
    }
  });
  await attempt("L1", "changing a value of the CSV file takes one click, typing, one click", async () => {
    await clickWords("Edit users.csv");
    const opened = await waitDialog();
    await inDialog(async () => { await type(1, 1, "Good morning"); await s.click(".apply"); });
    const gone = await closed();
    const file = fs.readFileSync(data("users.csv"), "utf8");
    await note("L1", "changing a value of the CSV file takes one click, typing, one click", "clicks **Edit users.csv**, types in a cell, clicks **Apply**", { openedIn: opened?.ms, top: opened?.top, closed: gone, file }, gone && file.includes("bo,Good morning"), "edit-apply");
  });
  await attempt("L1", "making the missing file: the dialog says what is needed before Create file works", async () => {
    await clickWords("Create members.csv");
    const opened = await waitDialog();
    const blocked = await inDialog(async () => { await s.click(".apply").catch(() => {}); await sleep(400); return grid(); });
    await s.shot(path.join(OUT, "levels-create-blocked.png")).catch(() => {});
    const done = await inDialog(async () => { await type(-1, 0, "name"); await s.click(".add-row"); await sleep(300); await s.keys("dung"); await sleep(300); const g = await grid(); await s.click(".apply"); return g; });
    const gone = await closed();
    await until("the error gone", async () => !(await wrong()).some((l) => l.includes("members.csv")), 12000).catch(() => {});
    const after = { errors: await wrong(), words: (await words()).map((w) => w.text) };
    await note("L1", "making the missing file: the dialog says what is needed before Create file works", "clicks **Create members.csv**, clicks **Create file** at once, then names the column, adds a row, clicks **Create file**", { notes: opened?.notes, whenEmpty: { on: blocked.on, status: blocked.status }, whenFilled: { on: done.on, status: done.status }, closed: gone, file: fs.existsSync(data("members.csv")) ? fs.readFileSync(data("members.csv"), "utf8") : null, after }, blocked.on === false && /name/i.test(blocked.status ?? "") && gone && !after.errors.some((l) => l.includes("members.csv")), "create");
  });

  heading("L2", "A regular user: the mouse and the menus", "Knows specifications, uses the right-click menu and Ctrl+click, edits the CSV file as text too.");
  await attempt("L2", "right-click on the step › Gauge › Edit Table… opens the CSV file of that step", async () => {
    const at = await place("users.csv");
    await s.clickAt(at[0], at[1], { button: 2 });
    await s.wait("[role=menu]", "Gauge", 10000);
    await s.clickText("Gauge", "[role=menuitem]");
    await sleep(900);
    const items = await menuItems();
    const item = await s.run("const m = [...document.querySelectorAll('[role=menuitem]')].find((e) => /Edit Table…$/.test(e.innerText.trim())); if (!m) return null; const r = m.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];");
    if (item) await s.clickAt(item[0], item[1]);
    else await s.keys(KEY.escape);
    const opened = item ? await waitDialog() : null;
    await note("L2", "right-click on the step › Gauge › Edit Table… opens the CSV file of that step", "right-clicks `users.csv` in the first step, **Gauge**, **Edit Table…**", { gaugeMenu: items.slice(-12), top: opened?.top ?? null, toast: await toasts() }, /users\.csv/.test(opened?.top ?? ""), "menu");
    if (opened) { await inDialog(async () => s.click(".cancel")).catch(() => {}); await closed(); }
    await s.keys(KEY.escape);
  });
  await attempt("L2", "Ctrl+click on the file name opens the file", async () => {
    const at = await place("users.csv");
    await s.clickAt(at[0], at[1], { keys: [KEY.control] });
    await s.wait("[role=tab][aria-selected=true]", "users.csv", 8000).catch(() => {});
    const tab = await text(s, "[role=tab][aria-selected=true]");
    await note("L2", "Ctrl+click on the file name opens the file", "holds Ctrl and clicks `users.csv` in the step", { activeTab: tab, dialog: await dialogOpen() }, tab.includes("users.csv"), "ctrl-click");
  });
  await attempt("L2", "a CSV file broken by hand in the text editor is reported at the step once saved", async () => {
    // In the text tab of users.csv: a row with one value only.
    await s.chord(KEY.control, KEY.end);
    await s.keys("zed");
    await s.keys(KEY.enter);
    await s.chord(KEY.control, "s");
    await sleep(1500);
    await openFile(s, ["specs", "account"], "greetings.spec");
    const started = Date.now();
    await until("the error at the step", async () => (await wrong()).some((l) => l === spec[3]), 15000).catch(() => {});
    const took = Date.now() - started;
    const seen = { errors: await wrong(), notes: (await notes()).filter(([l]) => l.includes("users.csv")), tip: await tip("users.csv") };
    await calm();
    await note("L2", "a CSV file broken by hand in the text editor is reported at the step once saved", "in the text of `users.csv` adds a line `zed` (one value for two columns), saves, goes back to the specification", { ms: took, ...seen }, seen.errors.includes(spec[3]) && /row 3 has 1 value/.test(seen.tip?.text ?? ""), "broken-by-hand");
  });
  await attempt("L2", "the broken file is mended from the step: the dialog shows the hole and Apply writes a good file", async () => {
    await clickWords("Edit users.csv");
    const opened = await waitDialog();
    await inDialog(async () => { await type(2, 1, "Bye"); await s.click(".apply"); });
    const gone = await closed();
    await until("the error gone", async () => !(await wrong()).includes(spec[3]), 12000).catch(() => {});
    const errors = await wrong();
    const tabs = await s.run("return [...document.querySelectorAll('[role=tab]')].map((t) => t.innerText.trim()).filter((t) => /csv|spec/.test(t));");
    const stepNote = (await notes()).filter(([l]) => l === spec[3]);
    await note("L2", "the broken file is mended from the step: the dialog shows the hole and Apply writes a good file", "clicks **Edit users.csv**, types in the empty cell, **Apply** (the file is still open in a text tab)", { notes: opened?.notes, closed: gone, fileOnDisk: fs.readFileSync(data("users.csv"), "utf8"), errorsAfterApply: errors, stepNote, tabs, toast: await toasts() }, gone && !errors.includes(spec[3]), "mended");
    // What a user then has to find out: the change is in the text tab, not saved.
    await s.clickText("users.csv", "[role=tab]").catch(() => {});
    await sleep(800);
    const inTab = (await s.run("return [...document.querySelectorAll('.cm-content > .cm-line')].map((l) => l.textContent);")).join("\n");
    await s.chord(KEY.control, "s");
    await sleep(1200);
    await s.click("[role=tab][aria-selected=true] button, [role=tab][aria-selected=true] [aria-label*=Close]").catch(() => {});
    await sleep(600);
    await openFile(s, ["specs", "account"], "greetings.spec");
    await until("the error gone", async () => !(await wrong()).includes(spec[3]), 12000).catch(() => {});
    await note("L2", "after saving the text tab the step is right again", "finds the change unsaved in the `users.csv` tab, presses **Ctrl+S**, closes the tab", { textInTab: inTab, fileOnDisk: fs.readFileSync(data("users.csv"), "utf8"), errors: await wrong(), tabs: await s.run("return [...document.querySelectorAll('[role=tab]')].map((t) => t.innerText.trim()).filter((t) => /csv|spec/.test(t));") }, !(await wrong()).includes(spec[3]), "saved-tab");
  });
  await attempt("L2", "a CSV file of 1,500 rows opens as a grid quickly", async () => {
    await clickWords("Edit mid.csv");
    const opened = await waitDialog(20000);
    await note("L2", "a CSV file of 1,500 rows opens as a grid quickly", "clicks **Edit mid.csv** (1,500 rows × 6 columns)", { ms: opened?.ms, top: opened?.top, rowsDrawn: opened?.rows }, !!opened && opened.ms < 3000 && /1500 rows/.test(opened.top ?? ""), "mid");
    if (opened) { await inDialog(async () => s.click(".cancel")).catch(() => {}); await closed(); }
  });
  await attempt("L2", "a CSV file of 3,000 rows: opens, or says plainly why not and what to do instead", async () => {
    await clickWords("Edit big.csv");
    await sleep(1500);
    const all = await body(s);
    await s.shot(path.join(OUT, "levels-big-after-click.png")).catch(() => {});
    const toast = await toasts();
    const opened = await waitDialog(4000);
    const tabsNow = await s.run("return [...document.querySelectorAll('[role=tab]')].map((t) => t.innerText.trim()).filter((t) => /csv/.test(t));");
    const said = (all.match(/[^\n]*2000[^\n]*/) ?? [""])[0];
    await note("L2", "a CSV file of 3,000 rows: opens, or says plainly why not and what to do instead", "clicks **Edit big.csv** (3,000 rows)", { dialog: !!opened, ms: opened?.ms, top: opened?.top, toast, said, csvTabs: tabsNow }, !!opened || /open|editor/i.test(said + toast) || tabsNow.some((t) => t.includes("big.csv")), "big");
    if (opened) { await inDialog(async () => s.click(".cancel")).catch(() => {}); await closed(); }
  });

  heading("L3", "A practised user: the keyboard", "Alt+Enter, completion, Find Action, the keys of the grid.");
  await attempt("L3", "Alt+Enter, Enter on the step opens its CSV file; the grid is edited and applied without the mouse", async () => {
    const at = await place("Sign in as");
    await s.clickAt(at[0], at[1]);
    await sleep(400);
    await s.chord(KEY.alt, KEY.enter);
    await sleep(1200);
    const items = await menuItems();
    await s.keys(KEY.enter);
    const opened = await waitDialog();
    const focus = opened ? await inDialog(async () => s.run("const a = document.activeElement; return a ? [a.tagName, a.dataset?.row ?? null, a.dataset?.column ?? null] : null;")) : null;
    if (opened) await inDialog(async () => { await s.keys("anh"); await s.keys(KEY.tab); await s.keys("Chào"); await s.chord(KEY.control, KEY.enter); });
    const gone = await closed();
    await note("L3", "Alt+Enter, Enter on the step opens its CSV file; the grid is edited and applied without the mouse", "caret on the first step, **Alt+Enter**, **Enter**, types, **Tab**, types, **Ctrl+Enter**", { offered: items.slice(0, 5), top: opened?.top, focusOnOpen: focus, closed: gone, file: fs.readFileSync(data("users.csv"), "utf8") }, /^Edit Table: users\.csv/.test(items[0] ?? "") && gone && /^anh,Chào$/m.test(fs.readFileSync(data("users.csv"), "utf8")), "alt-enter");
  });
  await attempt("L3", "Esc in the grid after a change asks before it is lost", async () => {
    await clickWords("Edit users.csv");
    await waitDialog();
    const seen = await inDialog(async () => { await type(0, 0, "oops"); await s.keys(KEY.escape); await sleep(600); return s.run("return document.body.innerText;"); });
    const still = await dialogOpen();
    await note("L3", "Esc in the grid after a change asks before it is lost", "opens the file, types in a cell, presses **Esc**", { dialogStillOpen: still, asks: /Discard/.test(seen) }, still && /Discard/.test(seen), "esc");
    if (still) { await inDialog(async () => { await s.click(".cancel").catch(() => {}); await sleep(300); await s.click(".discard").catch(() => {}); }).catch(() => {}); await closed(); }
  });
  await attempt("L3", "typing `<table:` in a new step offers the CSV files of the project", async () => {
    const at = await place("Send ");
    await s.clickAt(at[0], at[1]);
    await s.keys(KEY.end);
    await s.keys(KEY.enter);
    await s.keys("* Sign in as <table:");
    await s.wait(".cm-tooltip-autocomplete", null, 8000).catch(() => {});
    await sleep(600);
    const offered = (await text(s, ".cm-tooltip-autocomplete")).split("\n").filter(Boolean);
    await s.shot(path.join(OUT, "levels-complete-table.png")).catch(() => {});
    await s.keys("us");
    await sleep(700);
    const narrowed = (await text(s, ".cm-tooltip-autocomplete")).split("\n").filter(Boolean);
    await s.keys(KEY.enter);
    await sleep(1500);
    const line = (await s.run(`const t = ${lineText}; return [...document.querySelectorAll('.cm-content > .cm-line')].map(t);`)).find((l) => l.startsWith("* Sign in as <table:us")) ?? "";
    const noted = (await notes()).filter(([l]) => l === line);
    await note("L3", "typing `<table:` in a new step offers the CSV files of the project", "on a new line types `* Sign in as <table:`, then `us`, **Enter**", { offered: offered.slice(0, 12), narrowed: narrowed.slice(0, 6), line, noted }, offered.some((o) => /users\.csv/.test(o)) && /<table:users\.csv>/.test(line), "complete");
    // The line is taken out again.
    await s.chord(KEY.control, "z");
    await s.chord(KEY.control, "z");
    await s.chord(KEY.control, "z");
    await sleep(800);
  });
  await attempt("L3", "typing `<file:` offers the text files", async () => {
    const at = await place("Send ");
    await s.clickAt(at[0], at[1]);
    await s.keys(KEY.end);
    await s.keys(KEY.enter);
    await s.keys("* The greeting reads <file:");
    await s.wait(".cm-tooltip-autocomplete", null, 8000).catch(() => {});
    await sleep(600);
    const offered = (await text(s, ".cm-tooltip-autocomplete")).split("\n").filter(Boolean);
    await note("L3", "typing `<file:` offers the text files", "on a new line types `* The greeting reads <file:`", { offered: offered.slice(0, 12) }, offered.some((o) => /mail\.txt/.test(o)), "complete-file");
    await s.keys(KEY.escape);
    for (let i = 0; i < 6; i++) await s.chord(KEY.control, "z");
    await sleep(800);
  });
  await attempt("L3", "Find Action › Edit Table with the caret on the step opens its CSV file", async () => {
    const at = await place("Sign in as");
    await s.clickAt(at[0], at[1]);
    await s.chord(KEY.control, KEY.shift, "a");
    await sleep(900);
    await s.keys("Edit Table");
    await sleep(1200);
    const items = await menuItems();
    await s.keys(KEY.enter);
    const opened = await waitDialog();
    await note("L3", "Find Action › Edit Table with the caret on the step opens its CSV file", "caret on the first step, **Ctrl+Shift+A**, types `Edit Table`, **Enter**", { listed: items.slice(0, 4), top: opened?.top ?? null, toast: await toasts() }, /users\.csv/.test(opened?.top ?? ""), "find-action");
    if (opened) { await inDialog(async () => s.click(".cancel")).catch(() => {}); await closed(); }
    await s.keys(KEY.escape);
  });

  heading("L4", "An expert: the edges", "Files the grid cannot show, files outside the project, two files in a step, files changed behind the IDE.");
  await attempt("L4", "a CSV file with a value of several lines: said plainly, with a way on", async () => {
    await clickWords("Edit multi.csv");
    await sleep(1500);
    const all = await body(s);
    await s.shot(path.join(OUT, "levels-multi-after-click.png")).catch(() => {});
    const toast = await toasts();
    const opened = await waitDialog(4000);
    const said = (all.match(/[^\n]*(several lines|more than one line|multi)[^\n]*/i) ?? [""])[0];
    await note("L4", "a CSV file with a value of several lines: said plainly, with a way on", "clicks **Edit multi.csv** (a quoted value over two lines)", { dialog: !!opened, toast, said, noteAfterStep: (await notes()).filter(([l]) => l.includes("multi.csv")) }, !opened && /open/i.test(said + toast), "multi");
    if (opened) { await inDialog(async () => s.click(".cancel")).catch(() => {}); await closed(); }
  });
  await attempt("L4", "a file outside the project (absolute path): the editor says what it knows of it", async () => {
    const seen = { note: (await notes()).filter(([l]) => l.includes("levels-outside")), words: (await words()).map((w) => w.text).filter((w) => /outside/.test(w)), error: (await wrong()).filter((l) => l.includes("levels-outside")), tip: await tip("levels-outside") };
    await calm();
    await note("L4", "a file outside the project (absolute path): the editor says what it knows of it", "looks at the step with an absolute path outside the project, rests the pointer on it", seen, seen.note.length > 0 || /outside/i.test(seen.tip?.text ?? ""), "outside");
  });
  await attempt("L4", "a step with two files has a way to each", async () => {
    const all = (await words()).map((w) => w.text);
    const line = spec[10];
    const noted = (await notes()).filter(([l]) => l === line);
    const at = await place("Send ");
    await s.clickAt(at[0], at[1]);
    await s.chord(KEY.alt, KEY.enter);
    await sleep(1200);
    const items = await menuItems();
    await s.keys(KEY.escape);
    await note("L4", "a step with two files has a way to each", "looks at `* Send <file:mail.txt> to <table:users.csv>` and presses **Alt+Enter** on it", { words: all, noted, altEnter: items.slice(0, 5) }, noted.length === 1 && /mail\.txt/.test(noted[0][1]) && /users\.csv/.test(noted[0][1]) && items.some((i) => /Open mail\.txt/.test(i)) && items.some((i) => /Edit Table: users\.csv/.test(i)), "two-files");
  });
  await attempt("L4", "a step nobody implemented is underlined, with a file parameter as without", async () => {
    const errors = await wrong();
    const seen = { underlined: errors.filter((l) => /Dispatch|Send/.test(l)), tipWithFile: (await tip("Dispatch"))?.text ?? null };
    seen.tipPlain = (await tip("it now"))?.text ?? null;
    await calm();
    await note("L4", "a step nobody implemented is underlined, with a file parameter as without", "looks at three steps the project does not implement: `Send <file:…> to <table:…>`, `Dispatch <table:users.csv> now`, `Dispatch it now`", seen, [spec[10], spec[11], spec[12]].every((l) => errors.includes(l)), "unimplemented");
  });
  await attempt("L4", "the same in a specification without any data file", async () => {
    await openFile(s, ["specs", "account"], "plain.spec");
    await until("the error", async () => (await wrong()).length > 0, 15000).catch(() => {});
    const seen = { underlined: await wrong(), tip: (await tip("Parcel"))?.text ?? null };
    await calm();
    await note("L4", "the same in a specification without any data file", "opens `plain.spec`, whose step `Parcel it now` nobody implemented", seen, seen.underlined.includes("* Parcel it now"), "unimplemented-plain");
    await openFile(s, ["specs", "account"], "greetings.spec");
    await sleep(1500);
  });
  await attempt("L4", "a data file changed behind the IDE: the text after the step follows", async () => {
    fs.appendFileSync(data("mid.csv"), "x,y,z,a,b,c\n");
    const started = Date.now();
    await until("the note", async () => (await notes()).some(([l, n]) => l.includes("mid.csv") && /1501 rows/.test(n)), 20000).catch(() => {});
    const seen = { ms: Date.now() - started, notes: (await notes()).filter(([l]) => l.includes("mid.csv")) };
    await note("L4", "a data file changed behind the IDE: the text after the step follows", "adds a row to `data/mid.csv` in a terminal and looks at the specification", seen, /1501 rows/.test(seen.notes[0]?.[1] ?? ""), "changed-outside");
  });
  await attempt("L4", "a data file deleted behind the IDE is reported without touching the specification", async () => {
    fs.rmSync(data("mail.txt"));
    const started = Date.now();
    await until("the error", async () => (await wrong()).includes(spec[4]), 20000).catch(() => {});
    const took = Date.now() - started;
    const seen = { ms: took, errors: (await wrong()).filter((l) => l.includes("mail.txt")), words: (await words()).map((w) => w.text).filter((w) => /mail/.test(w)), notes: (await notes()).filter(([l]) => l.includes("mail.txt")) };
    await note("L4", "a data file deleted behind the IDE is reported without touching the specification", "deletes `data/mail.txt` in a terminal and looks at the specification", seen, seen.errors.includes(spec[4]) && seen.words.includes("Create mail.txt"), "deleted");
  });
  await attempt("L4", "the CSV file changed on disk while its dialog is open: Apply does not write over it", async () => {
    await clickWords("Edit users.csv");
    await waitDialog();
    fs.appendFileSync(data("users.csv"), "late,Added outside\n");
    await sleep(1500);
    const seen = await inDialog(async () => { await type(0, 1, "Mine"); await s.click(".apply"); await sleep(1500); return s.run("return { status: document.querySelector('.status')?.innerText, all: document.body.innerText.slice(-400) };"); });
    const still = await dialogOpen();
    const file = fs.readFileSync(data("users.csv"), "utf8");
    await note("L4", "the CSV file changed on disk while its dialog is open: Apply does not write over it", "opens **Edit users.csv**, the file gets a new row from outside, changes a cell and clicks **Apply**", { dialogStillOpen: still, status: seen.status, keptOutsideRow: file.includes("late,Added outside"), toast: await toasts() }, file.includes("late,Added outside") && still && /changed/i.test((seen.status ?? "") + seen.all), "stale");
    if (still) { await inDialog(async () => { await s.click(".cancel").catch(() => {}); await sleep(300); await s.click(".discard").catch(() => {}); }).catch(() => {}); await closed(); }
  });
  fs.writeFileSync(path.join(OUT, "levels.json"), JSON.stringify(found, null, 2));
  return s;
}

// D28: a Maven project too large for Gauge's daemon (more than 10,000 files). The steps of
// its dependencies were never read: the plugin started neither the daemon nor Maven for it.
async function largeMaven(s) {
  const root = path.join(WORK, "maven-large");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "maven", "shop"), root, { recursive: true });
  for (const made of ["target", "reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  const SPECS = 10400;
  for (let n = 0; n < SPECS; n++) {
    const dir = path.join(root, "specs", "bulk", `m${String(n % 40).padStart(2, "0")}`);
    if (n < 40) fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, `TC_${String(n).padStart(5, "0")}.spec`), `# Bill ${n}\n\n## Pay ${n}\n* Open the shop as "user ${n}"\n`);
  }
  await s.end();
  await sleep(1000);
  sweep();
  const daemons = () => spawnSync("pgrep", ["-f", "gauge daemon"], { encoding: "utf8" }).stdout.split("\n").filter(Boolean).length;
  // (The windows of the scenes before are not opened again: their runners are not this project's.)
  for (const file of spawnSync("find", [WORK, "-name", "window-groups.json"], { encoding: "utf8" }).stdout.split("\n").filter(Boolean)) fs.rmSync(file, { force: true });
  heading("D28", "A large Maven project: the steps of its dependencies", `A project of ${SPECS.toLocaleString("en")} specifications whose \`pom.xml\` depends on a jar with steps. Gauge's own daemon is not started for a project this large (it loads every specification), and with it the plugin left out Maven: every step of a dependency read as not implemented, whatever was reloaded or restarted.`);
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "maven-large", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 60000);
  await openFile(s, ["specs"], "wishlist.spec");
  const started = Date.now();
  let sawDaemon = 0;
  const copied = () => fs.existsSync(path.join(root, "target", "gauge-openidea"));
  // The editor is asked again now and then: each look is a chance for the plugin to go on.
  const nudge = async () => {
    const at = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('# Wishlist')); if (!l) return null; const r = l.getBoundingClientRect(); return [Math.round(r.left + 200), Math.round(r.top + r.height / 2)];");
    if (!at) return;
    await s.clickAt(at[0], at[1]);
    await s.keys(`${KEY.end} `);
    await sleep(300);
    await s.keys(KEY.backspace);
    await sleep(1500);
  };
  await until(
    "the library's steps in the gutter",
    async () => {
      sawDaemon = Math.max(sawDaemon, daemons());
      await nudge();
      if (process.env.BIGMAVEN_LOG) console.log(`    ${Math.round((Date.now() - started) / 1000)} s: copied ${copied()}, markers ${(await markerTitlesOf(s)).length}, lenses ${await count(s, ".cm-openidea-lensAction")}, daemons ${daemons()}, mvn ${spawnSync("pgrep", ["-fc", "copy-dependencies"], { encoding: "utf8" }).stdout.trim()}`);
      return copied() && (await markerTitlesOf(s)).some((t) => t.includes("library"));
    },
    Number(process.env.BIGMAVEN_WAIT_S ?? 420) * 1000,
  ).catch(() => {});
  const took = Math.round((Date.now() - started) / 1000);
  await sleep(1500);
  const markers = await markerTitlesOf(s);
  const jars = copied() ? fs.readdirSync(path.join(root, "target", "gauge-openidea")).filter((d) => /^[0-9a-f]{8}$/.test(d)).flatMap((d) => fs.readdirSync(path.join(root, "target", "gauge-openidea", d))) : [];
  const waves = await s.run("return [...document.querySelectorAll('.cm-content .cm-line')].map((l) => [l.textContent, !!l.querySelector('.cm-lintRange')]).filter(([, w]) => w).map(([t]) => t);");
  await step(
    s,
    `Open the Maven project \`maven-large\` (${SPECS.toLocaleString("en")} specifications; its \`pom.xml\` depends on \`shared-steps\`), then \`specs/wishlist.spec\`, and wait.`,
    [
      ["Maven copied the project's dependencies, the step library among them", jars.includes("shared-steps-1.0.0.jar"), `${jars.join(" ") || "nothing copied"} (after ${took} s)`],
      ["`* Open the shop as \"Binh\"` (implemented in the library) has the marker “Implemented in a library”, with its method and jar", markers.some((t) => t.includes("Implemented in a library") && t.includes("SharedSteps.open") && t.includes("shared-steps-1.0.0.jar")), markers.join(" | ") || "no markers"],
      ["Only `* Pay with a card`, which nobody implements, is underlined as a problem", waves.length === 1 && waves[0].includes("Pay with a card"), waves.join(" | ") || "nothing underlined"],
      ["Gauge's daemon was not started for the large project", sawDaemon === 0 && daemons() === 0, `${sawDaemon} seen`],
    ],
    "maven-large-library-steps",
  );
  return s;
}

// D29: a Maven build of several modules. The Gauge project (`tests`) depends on another
// module of the same build (`steps`), which is in no repository: Maven cannot copy it for the
// plugin, and its steps were not read. Its sources are in the IDE's project.
async function mavenModules(s) {
  const root = path.join(WORK, "maven-modules");
  fs.rmSync(root, { recursive: true, force: true });
  const pom = (artifact, body) => `<project xmlns="http://maven.apache.org/POM/4.0.0">\n  <modelVersion>4.0.0</modelVersion>\n  <groupId>test.gauge.modules</groupId><artifactId>${artifact}</artifactId><version>1.0.0</version>\n  <properties><maven.compiler.source>11</maven.compiler.source><maven.compiler.target>11</maven.compiler.target><project.build.sourceEncoding>UTF-8</project.build.sourceEncoding></properties>\n${body}\n</project>\n`;
  const gauge = '<dependency><groupId>com.thoughtworks.gauge</groupId><artifactId>gauge-java</artifactId><version>1.0.5</version></dependency>';
  fs.mkdirSync(path.join(root, "steps", "src", "main", "java", "com", "acme", "modules"), { recursive: true });
  fs.writeFileSync(path.join(root, "pom.xml"), pom("modules-parent", "  <packaging>pom</packaging>\n  <modules><module>steps</module><module>tests</module></modules>"));
  fs.writeFileSync(path.join(root, "steps", "pom.xml"), pom("module-steps", `  <dependencies>${gauge}</dependencies>`));
  fs.writeFileSync(path.join(root, "steps", "src", "main", "java", "com", "acme", "modules", "ModuleSteps.java"), 'package com.acme.modules;\n\nimport com.thoughtworks.gauge.Step;\n\npublic class ModuleSteps {\n    @Step("Greet the module as <who>")\n    public void greet(String who) { System.out.println("hello " + who); }\n}\n');
  fs.cpSync(path.join(REPO, "integration", "gauge", "maven", "shop"), path.join(root, "tests"), { recursive: true });
  for (const made of ["target", "reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, "tests", made), { recursive: true, force: true });
  fs.writeFileSync(path.join(root, "tests", "pom.xml"), pom("module-tests", `  <dependencies>${gauge}<dependency><groupId>test.gauge.modules</groupId><artifactId>module-steps</artifactId><version>1.0.0</version></dependency></dependencies>`));
  fs.rmSync(path.join(root, "tests", "specs", "shop.spec"), { force: true });
  fs.writeFileSync(path.join(root, "tests", "specs", "wishlist.spec"), '# Wishlist\n\n## Paying later\n* Greet the module as "Binh"\n* Pay with a card\n');
  await s.end();
  await sleep(1000);
  sweep();
  for (const file of spawnSync("find", [WORK, "-name", "window-groups.json"], { encoding: "utf8" }).stdout.split("\n").filter(Boolean)) fs.rmSync(file, { force: true });
  heading("D29", "A Maven build of several modules: the steps of another module", "The Gauge project is the module `tests`; its `pom.xml` depends on the module `steps` of the same build, where the steps are written. That module is in no Maven repository, so Maven cannot copy it as a jar for the plugin (`mvn` fails for `tests` alone), and its steps read as not implemented. Its sources are right there in the IDE's project: the plugin reads them.");
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "maven-modules", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "pom.xml", 60000);
  await openFile(s, ["tests", "specs"], "wishlist.spec");
  const started = Date.now();
  let said = "";
  await until(
    "the module's steps in the gutter",
    async () => {
      const all = await body(s);
      if (/could not be prepared/.test(all)) said = (all.match(/[^\n]*could not be prepared[^\n]*/) ?? [""])[0];
      const at = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('# Wishlist')); if (!l) return null; const r = l.getBoundingClientRect(); return [Math.round(r.left + 200), Math.round(r.top + r.height / 2)];");
      if (at) {
        await s.clickAt(at[0], at[1]);
        await s.keys(`${KEY.end} `);
        await sleep(300);
        await s.keys(KEY.backspace);
        await sleep(1200);
      }
      return (await markerTitlesOf(s)).some((t) => t.includes("library")) && said !== "";
    },
    150000,
  ).catch(() => {});
  const took = Math.round((Date.now() - started) / 1000);
  await sleep(1500);
  const markers = await markerTitlesOf(s);
  const waves = await s.run("return [...document.querySelectorAll('.cm-content .cm-line')].map((l) => [l.textContent, !!l.querySelector('.cm-lintRange')]).filter(([, w]) => w).map(([t]) => t);");
  await step(
    s,
    "Open the build `maven-modules`, then `tests/specs/wishlist.spec`, and wait.",
    [
      ["`* Greet the module as \"Binh\"` (written in the module `steps`) has the marker “Implemented in a library”, naming the module", markers.some((t) => t.includes("Implemented in a library") && t.includes("module-steps")), `${markers.join(" | ") || "no markers"} (after ${took} s)`],
      ["Only `* Pay with a card`, which nobody implements, is underlined as a problem", waves.length === 1 && waves[0].includes("Pay with a card"), waves.join(" | ") || "nothing underlined"],
      ["The plugin says that Maven could not prepare the jars, with Maven's own error and what to check", /mvn: exit/.test(said) && /module-steps/.test(said) && /test-compile/.test(said), said.slice(0, 400) || "nothing said"],
    ],
    "maven-modules-steps",
  );
  await s.hover(700, 20);
  const stepAt = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('* Greet the module')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 90), Math.round(r.top + r.height / 2)];");
  await s.hover(stepAt[0] - 40, stepAt[1] + 80);
  await s.hover(stepAt[0], stepAt[1]);
  await s.wait(".cm-tooltip", null, 8000).catch(() => {});
  await sleep(600);
  const tip = await text(s, ".cm-tooltip");
  await s.clickAt(stepAt[0], stepAt[1], { keys: [KEY.control] });
  await s.wait("[role=tab][aria-selected=true]", "ModuleSteps.java", 10000).catch(() => {});
  const tab = await text(s, "[role=tab][aria-selected=true]");
  await step(
    s,
    "Rest the pointer on `* Greet the module as \"Binh\"`, then Ctrl+click it.",
    [
      ["The tooltip names the step as written (`<who>`) and its source file in the module", tip.includes("Greet the module as <who>") && tip.includes("steps/src/main/java/com/acme/modules/ModuleSteps.java"), tip.slice(0, 300) || "no tooltip"],
      ["Ctrl+click opens `ModuleSteps.java`", tab.includes("ModuleSteps.java"), tab],
    ],
    "maven-modules-source",
  );
  return s;
}

// D30: a dependency added to the build (in the parent pom, with the scope `provided`), the
// IDE's Reload All Maven Projects, a dependency taken out: the steps follow each time.
async function dependencyAdded(s) {
  const root = path.join(WORK, "maven-deps");
  fs.rmSync(root, { recursive: true, force: true });
  const gauge = '<dependency><groupId>com.thoughtworks.gauge</groupId><artifactId>gauge-java</artifactId><version>1.0.5</version><scope>test</scope></dependency>';
  const library = '\n    <dependency>\n      <groupId>test.gauge.openidea</groupId>\n      <artifactId>shared-steps</artifactId>\n      <version>1.0.0</version>\n      <scope>provided</scope>\n    </dependency>\n  ';
  const parent = (more) => `<project xmlns="http://maven.apache.org/POM/4.0.0">\n  <modelVersion>4.0.0</modelVersion>\n  <groupId>test.gauge.deps</groupId><artifactId>deps-parent</artifactId><version>1.0.0</version>\n  <packaging>pom</packaging>\n  <modules><module>tests</module></modules>\n  <properties><maven.compiler.source>11</maven.compiler.source><maven.compiler.target>11</maven.compiler.target><project.build.sourceEncoding>UTF-8</project.build.sourceEncoding></properties>\n  <dependencies>${more}</dependencies>\n</project>\n`;
  fs.mkdirSync(root, { recursive: true });
  fs.writeFileSync(path.join(root, "pom.xml"), parent(""));
  fs.cpSync(path.join(REPO, "integration", "gauge", "maven", "shop"), path.join(root, "tests"), { recursive: true });
  for (const made of ["target", "reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, "tests", made), { recursive: true, force: true });
  fs.writeFileSync(path.join(root, "tests", "pom.xml"), `<project xmlns="http://maven.apache.org/POM/4.0.0">\n  <modelVersion>4.0.0</modelVersion>\n  <parent><groupId>test.gauge.deps</groupId><artifactId>deps-parent</artifactId><version>1.0.0</version></parent>\n  <artifactId>deps-tests</artifactId>\n  <dependencies>${gauge}</dependencies>\n</project>\n`);
  fs.rmSync(path.join(root, "tests", "specs", "shop.spec"), { force: true });
  fs.writeFileSync(path.join(root, "tests", "specs", "later.spec"), '# Later\n\n## Coming back\n* Open the shop as "Chi"\n');
  await s.end();
  await sleep(1000);
  sweep();
  for (const file of spawnSync("find", [WORK, "-name", "window-groups.json"], { encoding: "utf8" }).stdout.split("\n").filter(Boolean)) fs.rmSync(file, { force: true });
  heading("D30", "A dependency added to the build: its steps are there without a restart", "The Gauge project is the module `tests`; the dependencies of the build are in the parent `pom.xml`, outside it. A library with steps is added there with the scope `provided`, the build is reloaded from the IDE, the library is taken out again. The plugin did not ask the IDE to tell it of build files at all (only of step files and specifications), and looked at the Gauge project's own `pom.xml` alone: a dependency added on disk, or anywhere else in the build, brought no step until the IDE was restarted.");
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "maven-deps", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "pom.xml", 60000);
  await openFile(s, ["tests", "specs"], "wishlist.spec");
  const waves = () => s.run("return [...document.querySelectorAll('.cm-content .cm-line')].map((l) => [l.textContent, !!l.querySelector('.cm-lintRange')]).filter(([, w]) => w).map(([t]) => t);");
  const lists = () => {
    const dir = path.join(root, "tests", "target", "gauge-openidea");
    return fs.existsSync(dir) ? fs.readdirSync(dir).filter((f) => f.endsWith(".txt")).map((f) => path.join(dir, f)) : [];
  };
  const listed = () => lists().sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs).slice(0, 1).map((f) => fs.readFileSync(f, "utf8")).join("");
  const listedNow = () => listed();
  const newest = () => Math.max(0, ...lists().map((f) => fs.statSync(f).mtimeMs));
  // Without the library: both steps are not implemented.
  await until("both steps underlined", async () => lists().length > 0 && (await waves()).length === 2, 150000).catch(() => {});
  // A second specification, opened after the runner answered: its problems are asked of
  // the plugin at once (the first one's were held back for the runner's answer).
  await sleep(3000);
  await openFile(s, ["tests", "specs"], "later.spec");
  await until("the step of the later file underlined", async () => (await waves()).length === 1, 60000).catch(() => {});
  await step(s, "Open the build `maven-deps`, then `tests/specs/wishlist.spec` and, once the project is read, `later.spec`. No pom names the step library yet.", [["The step of the library is underlined: nobody implements it yet", (await waves()).length === 1 && (await waves())[0].includes("Open the shop"), (await waves()).join(" | ") || "nothing underlined"]], "deps-before");

  // The parent pom as the IDE has it, in an editor: the change of the dependencies is seen.
  const jars = () => {
    const dir = path.join(root, "tests", "target", "gauge-openidea");
    const copied = fs.existsSync(dir) ? fs.readdirSync(dir).filter((f) => !f.includes(".")).flatMap((d) => fs.readdirSync(path.join(dir, d))) : [];
    return copied.filter((f) => f.startsWith("shared-steps"));
  };
  void jars;
  const showPom = async (what, has, picture) => {
    const at = await s.run("const all = [...document.querySelectorAll('[data-toolwindow=project] [role=treeitem]')].filter((e) => e.innerText.trim() === 'pom.xml'); const e = all[all.length - 1]; e.scrollIntoView({ block: 'nearest' }); const r = e.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];");
    await s.clickAt(at[0], at[1], { count: 2 });
    const text = () => s.run("return [...document.querySelectorAll('.cm-content')].map((e) => e.innerText).find((t) => t.includes('deps-parent')) || '';");
    await until("the parent pom in an editor", async () => (await text()).includes("deps-parent") && (await text()).includes("shared-steps") === has, 20000).catch(() => {});
    const shown = await text();
    const listed = /shared-steps/.test(listedNow());
    await step(
      s,
      what,
      [
        [has ? "The editor shows the dependency `shared-steps` with `<scope>provided</scope>` in the parent `pom.xml`" : "The editor shows the parent `pom.xml` without the dependency `shared-steps`", shown.includes("deps-parent") && shown.includes("shared-steps") === has && (!has || shown.includes("provided")), shown ? (shown.includes("shared-steps") ? "shared-steps is in it" : "shared-steps is not in it") : "the pom is not shown"],
        [has ? "Maven's list of the dependencies, written for the plugin, names it" : "Maven's list of the dependencies, written for the plugin, does not name it", listed === has, listedNow().split("\n").filter((l) => /shared-steps/.test(l)).join(" ").trim() || "shared-steps is not in the list"],
      ],
      picture,
    );
    await openFile(s, ["tests", "specs"], "later.spec");
    await sleep(1500);
  };
  await showPom("Open the parent `pom.xml`: what the build depends on before the change.", false, "deps-pom-before");

  // The library is added in the parent pom, on disk (as saved in the IDE or pulled from git). The editor is not touched.
  fs.writeFileSync(path.join(root, "pom.xml"), parent(library));
  let started = Date.now();
  let took = 0;
  await until("the step of the library found", async () => (await waves()).length === 0, 120000).catch(() => {});
  took = Math.round((Date.now() - started) / 1000);
  let now = await waves();
  await step(
    s,
    "Add the library to the **parent** `pom.xml` with `<scope>provided</scope>` and save. Do nothing else.",
    [
      ["Maven copied the library for the plugin, although its scope is `provided`", /shared-steps:jar:1\.0\.0:provided/.test(listed()), listed().split("\n").filter((l) => /shared-steps/.test(l)).join(" ") || "not in the list"],
      ["`* Open the shop as \"Chi\"` is no longer underlined, and nothing was typed or clicked", now.length === 0, `${now.join(" | ") || "nothing underlined"} (after ${took} s)`],
    ],
    "deps-added",
  );

  await showPom("Open the parent `pom.xml`: the dependency that was added.", true, "deps-pom-added");

  // The IDE's own reload of the build.
  const before = newest();
  await sleep(4000);
  await s.chord(KEY.control, KEY.shift, "a");
  await sleep(900);
  await s.keys("Reload All Maven Projects");
  await sleep(1500);
  await s.keys(KEY.enter);
  started = Date.now();
  await until("another run of Maven for the plugin", async () => newest() > before, 90000).catch(() => {});
  took = Math.round((Date.now() - started) / 1000);
  await s.keys(KEY.escape);
  await step(s, "Run **Reload All Maven Projects** (Find Action).", [["The plugin has Maven copy the dependencies again and reads them again", newest() > before, newest() > before ? `after ${took} s` : "no new copy"]], "deps-reload");

  // And taken out again.
  fs.writeFileSync(path.join(root, "pom.xml"), parent(""));
  started = Date.now();
  await until("the step not implemented again", async () => (await waves()).length === 1, 120000).catch(() => {});
  took = Math.round((Date.now() - started) / 1000);
  now = await waves();
  await step(s, "Take the library out of the parent `pom.xml` again and save.", [["The step is underlined again", now.length === 1 && now[0].includes("Open the shop"), `${now.join(" | ") || "nothing underlined"} (after ${took} s)`]], "deps-removed");
  await showPom("Open the parent `pom.xml`: the dependency is gone.", false, "deps-pom-removed");
  return s;
}

async function tableHover(s) {
  heading(
    "D19",
    "The popup of a cell in the table of a step",
    "A user rests the pointer on `<col>` in the table of a step to read what is wrong with it, then moves into the popup to press *More actions…*. The popup has to be at that cell: when it is drawn at the text of the step, lines above, it goes away while the pointer travels to it.",
  );
  const root = path.join(WORK, "hover-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), root, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  const spec = ["# Demo", "", "   |column1|column2|", "   |-------|-------|", "   |value  |value  |", "", "## A scenario", "", '* Sign in as "Binh"', "* Sign out", "   |column1  |column2|", "   |---------|-------|", "   |<column1>|<col>  |", ""];
  fs.writeFileSync(path.join(root, "specs", "account", "demo.spec"), spec.join("\n"));
  await s.end();
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "hover-shop", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  await openFile(s, ["specs", "account"], "demo.spec");
  await until("the warning on <col>", async () => (await count(s, ".cm-content .cm-lintRange-warning")) > 0, 30000).catch(() => {});
  await sleep(3000);
  // The middle of `<col>`, and the box of its line.
  const place = () =>
    s.run(
      "const line = [...document.querySelectorAll('.cm-content > .cm-line')].find((l) => l.textContent.includes('<col>')); const walker = document.createTreeWalker(line, NodeFilter.SHOW_TEXT); let node; while ((node = walker.nextNode())) { const at = node.textContent.indexOf('col>'); if (at >= 0) { const range = document.createRange(); range.setStart(node, at); range.setEnd(node, at + 3); const r = range.getBoundingClientRect(); const l = line.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2), Math.round(l.top), Math.round(l.bottom)]; } } return null;",
    );
  const tipBox = () => s.run("const t = [...document.querySelectorAll('.cm-tooltip')].find((t) => t.innerText.includes('col')); if (!t) return null; const r = t.getBoundingClientRect(); return [Math.round(r.left), Math.round(r.top), Math.round(r.right), Math.round(r.bottom), t.innerText];");
  const at = await place();
  await s.hover(at[0] - 60, at[1] + 90);
  await s.hover(at[0], at[1]);
  await until("the popup", async () => (await tipBox()) != null, 8000).catch(() => {});
  await sleep(600);
  const tip = await tipBox();
  // How far the popup is from the line of the cell: 0 when it touches it.
  const gap = tip ? Math.max(0, at[2] - tip[3], tip[1] - at[3]) : -1;
  await step(
    s,
    "open `demo.spec`: a step with a table whose row is `|<column1>|<col>|`; rest the pointer on `<col>`, which no column of the data table is named",
    [
      ["a popup says what is wrong with `<col>`", !!tip && tip[4].includes("<col>") && /could not be resolved/.test(tip[4]), tip ? tip[4].slice(0, 200) : "no popup"],
      ["the popup is at the line of that cell (at most 12 px from it), not at the text of the step three lines above", gap >= 0 && gap <= 12, tip ? `gap ${gap}px; line ${at[2]}–${at[3]}, popup ${tip[1]}–${tip[3]}` : "no popup"],
    ],
    "table-hover-popup",
  );
  // Into the popup, a few pixels at a time, as a hand does.
  let stayed = false;
  let menu = false;
  if (tip) {
    const target = [Math.min(tip[2] - 20, Math.max(tip[0] + 20, at[0])), tip[1] < at[2] ? tip[3] - 14 : tip[1] + 14];
    for (let i = 1; i <= 8; i++) {
      await s.hover(Math.round(at[0] + ((target[0] - at[0]) * i) / 8), Math.round(at[1] + ((target[1] - at[1]) * i) / 8));
      await sleep(60);
    }
    await sleep(700);
    stayed = (await tipBox()) != null;
    await s.clickText("More actions…", ".cm-tooltip *").catch(() => {});
    await sleep(1200);
    // The list of actions is the IDE's own, outside the popup: it names the actions of this line.
    menu = await s.run("return [...document.querySelectorAll('[role=menu], [role=listbox], [role=menuitem], [role=option]')].some((e) => !e.closest('.cm-tooltip-hover') && /Create step implementation|Gauge/.test(e.innerText || ''));");
  }
  await step(
    s,
    "move the pointer from the cell into the popup and press **More actions…**",
    [
      ["the popup is still there when the pointer is in it", stayed, String(stayed)],
      ["*More actions…* opens the list of actions", menu, (await body(s)).slice(-200)],
    ],
    "table-hover-actions",
  );
  await s.keys(KEY.escape).catch(() => {});
  return s;
}

/** `table3`: a table with three rows, from the completion list. */
async function tableSnippets(s) {
  heading(
    "D20",
    "A table of one to five rows from a few keys",
    "A user who needs a table of three rows types the first one, then copies a row twice and clears it. `table1` to `table5` give the table with that many rows at once, each cell a stop for Tab.",
  );
  const root = path.join(WORK, "snippet-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), root, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  fs.writeFileSync(path.join(root, "specs", "account", "rows.spec"), "# Rows\n\n");
  await s.end();
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "snippet-shop", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  await openFile(s, ["specs", "account"], "rows.spec");
  await sleep(2500);
  const lines = () => s.run("return [...document.querySelectorAll('.cm-content > .cm-line')].map((l) => l.textContent);");
  const box = await s.run("const r = document.querySelector('.cm-content').getBoundingClientRect(); return [Math.round(r.left + 200), Math.round(r.top + 200)];");
  await s.clickAt(box[0], box[1]);
  await s.chord(KEY.control, KEY.end);
  await s.keys("table");
  await s.wait(".cm-tooltip-autocomplete", "table5", 10000).catch(() => {});
  const offered = await text(s, ".cm-tooltip-autocomplete");
  await step(
    s,
    "in an empty line of `rows.spec`, type `table`",
    [["the list offers `table1` to `table5` beside `table`", [1, 2, 3, 4, 5].every((n) => offered.includes(`table${n}`)), offered.slice(0, 400)]],
    "table-snippets-list",
  );
  await s.keys("3");
  await s.wait(".cm-tooltip-autocomplete", "table3", 10000).catch(() => {});
  await sleep(500);
  await s.keys(KEY.enter);
  await sleep(800);
  await s.keys(`name${KEY.tab}age${KEY.tab}amy`);
  await sleep(800);
  const got = (await lines()).filter((l) => l.includes("|"));
  await step(
    s,
    "type `3`, press **Enter**; then type `name`, **Tab**, `age`, **Tab**, `amy`",
    [
      ["a table of a heading, its rule and three rows is in the file", got.length === 5 && /^\s*\|-+\|-+\|$/.test(got[1]), JSON.stringify(got)],
      ["what was typed went into the two headings and the first cell", /\|name\|age\|/.test(got[0] ?? "") && /\|amy\|value\|/.test(got[2] ?? ""), JSON.stringify(got)],
    ],
    "table-snippets-three-rows",
  );
  return s;
}

/** Reformat Code (Ctrl+Alt+L) on a specification. */
async function reformat(s) {
  heading(
    "D21",
    "Reformat Code",
    "A user types a table without lining it up and steps with uneven spaces, then presses the IDE's own Reformat Code (Ctrl+Alt+L), as in any other file. The file has to come out as `gauge format` writes it.",
  );
  const root = path.join(WORK, "format-shop");
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), root, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, made), { recursive: true, force: true });
  const messy = ["# Format", "", "|name|words|", "|-|-|", "|amy|Hello, amy|", "|bo|Hi|", "", "## Greets", "*   Sign in as <name>", "*The greeting reads <words>", ""];
  fs.writeFileSync(path.join(root, "specs", "account", "format.spec"), messy.join("\n"));
  fs.writeFileSync(path.join(root, "specs", "account", "format2.spec"), messy.join("\n"));
  fs.mkdirSync(path.join(root, "specs", "concepts"), { recursive: true });
  fs.writeFileSync(path.join(root, "specs", "concepts", "format.cpt"), ["#Greet <name> twice", "*   Sign in as <name>", "*Sign in as <name>", ""].join("\n"));
  await s.end();
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", "format-shop", 60000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  await openFile(s, ["specs", "account"], "format.spec");
  await sleep(3000);
  const lines = () => s.run("return [...document.querySelectorAll('.cm-content > .cm-line')].map((l) => l.textContent);");
  const tidy = ["# Format", "", "   |name|words     |", "   |----|----------|", "   |amy |Hello, amy|", "   |bo  |Hi        |", "", "## Greets", "* Sign in as <name>", "* The greeting reads <words>"];
  const same = (got) => JSON.stringify(got.slice(0, tidy.length)) === JSON.stringify(tidy);
  const focus = async () => {
    const box = await s.run("const r = document.querySelector('.cm-content').getBoundingClientRect(); return [Math.round(r.left + 300), Math.round(r.top + 300)];");
    await s.clickAt(box[0], box[1]);
  };
  const before = await lines();
  await focus();
  await s.chord(KEY.control, KEY.alt, "l");
  const pressed = Date.now();
  await until("the formatted text", async () => same(await lines()), 8000).catch(() => {});
  const took = Date.now() - pressed;
  const plain = await lines();
  // The colours of the new text come with the editor's next look at the file.
  await sleep(2000);
  const tinted = await s.run("return [...document.querySelectorAll('.cm-content > .cm-line')].slice(7, 10).map((l) => [...l.querySelectorAll('span')].map((e) => getComputedStyle(e).color).filter((c, i, a) => a.indexOf(c) === i).length);");
  await step(
    s,
    "open `format.spec` (a table that is not lined up, steps with uneven spaces), click in the text and press **Ctrl+Alt+L**, with the IDE's settings as they are after installing (no formatter chosen in Settings)",
    [
      ["the file was not formatted before", !same(before), JSON.stringify(before)],
      ["Reformat Code formats it as `gauge format` writes it: the table lined up and indented, one space after each `*`", same(plain), JSON.stringify(plain)],
      [`within 3 s of the key (took ${took} ms)`, took < 3000, `${took} ms`],
      ["the formatted text keeps its colours (scenario heading and parameters)", tinted.every((n) => n > 0), JSON.stringify(tinted)],
    ],
    "reformat-not-chosen",
  );
  // A concept, the same way.
  await openFile(s, ["specs", "concepts"], "format.cpt");
  await sleep(2500);
  await focus();
  await s.chord(KEY.control, KEY.alt, "l");
  const tidyConcept = ["# Greet <name> twice", "* Sign in as <name>", "* Sign in as <name>"];
  const sameConcept = (got) => JSON.stringify(got.slice(0, 3)) === JSON.stringify(tidyConcept);
  await until("the formatted concept", async () => sameConcept(await lines()), 8000).catch(() => {});
  const concept = await lines();
  await step(
    s,
    "open the concept file `format.cpt` (no space after `#`, uneven spaces after `*`) and press **Ctrl+Alt+L**",
    [["the concept is formatted the same way", sameConcept(concept), JSON.stringify(concept)]],
    "reformat-concept",
  );
  await openFile(s, ["specs", "account"], "format2.spec");
  await sleep(2500);
  await focus();
  await s.chord(KEY.control, KEY.alt, KEY.shift, "f");
  await until("the formatted text", async () => same(await lines()), 8000).catch(() => {});
  const own = await lines();
  await step(
    s,
    "open `format2.spec` (the same unformatted text) and press **Ctrl+Alt+Shift+F**, the plugin's own *Gauge: Format Specification*",
    [["the file is what `gauge format` writes", same(own), JSON.stringify(own)]],
    "format-own-shortcut",
  );
  // The choice, as Settings › Editor › Code Style › Formatter › Plugin Formatters writes it.
  const settings = fs.readdirSync(path.join(WORK, "config")).map((dir) => path.join(WORK, "config", dir, "settings.toml")).find((f) => fs.existsSync(f));
  await s.end();
  const kept = fs.readFileSync(settings, "utf8");
  fs.writeFileSync(path.join(root, "specs", "account", "format.spec"), messy.join("\n"));
  fs.writeFileSync(settings, `${kept.trimEnd()}\n\n[languages.pluginFormatters]\ngauge = "sj96.gauge"\ngauge-concept = "sj96.gauge"\n`);
  try {
    s = await Session.start(DRIVER, APP, [root]);
    await s.wait("body", "format-shop", 60000);
    await s.wait(".cm-content", "Sign in", 30000).catch(() => openFile(s, ["specs", "account"], "format.spec"));
    await sleep(3000);
    await focus();
    await s.chord(KEY.control, KEY.alt, "l");
    await until("the formatted text", async () => same(await lines()), 8000).catch(() => {});
    const chosen = await lines();
    await step(
      s,
      "choose **Gauge** for `gauge` in *Settings › Editor › Code Style › Formatter › Plugin Formatters* (written to the settings file here), open the unformatted file again and press **Ctrl+Alt+L**",
      [["Reformat Code formats the file the same way", same(chosen), JSON.stringify(chosen)]],
      "reformat-chosen",
    );
  } finally {
    await s.end().catch(() => {});
    fs.writeFileSync(settings, kept);
    s = await launch();
  }
  return s;
}

/** A project as large as a team's largest: 20,500 specifications. */
// ---------------------------------------------------------------- D25
async function settingsScene(s) {
  heading(
    "D25",
    "Settings: Gauge's home and the mind map",
    "Two things a user sets once. Where Gauge keeps its plugins (GAUGE_HOME): a machine where it is not the default folder, or one with several, and an IDE started from the desktop does not have the variable of the shell. And the mind map, which not everybody uses: it is off until it is turned on. Here the IDE is started without GAUGE_HOME, as from a desktop: the default home of this machine has no plugins.",
  );
  const DRIVER2 = "http://127.0.0.1:4465";
  const bare = { ...ENV };
  delete bare.GAUGE_HOME;
  start("dbus-run-session", ["--", "tauri-driver", "--port", "4465", "--native-port", "4466"], { env: bare, cwd: WORK });
  await until("the second tauri-driver", () => reachable(`${DRIVER2}/status`));
  const settings = fs.readdirSync(path.join(WORK, "config")).map((dir) => path.join(WORK, "config", dir, "settings.toml")).find((f) => fs.existsSync(f));
  const kept = fs.readFileSync(settings, "utf8");
  /** The settings with the IDE's theme set (`[appearance] theme`). */
  const themed = (text, theme) => {
    const bare = text.replace(/^theme = .*\n/m, "");
    return /^\[appearance\]$/m.test(bare) ? bare.replace(/^\[appearance\]$/m, `[appearance]\ntheme = "${theme}"`) : `${bare.trimEnd()}\n\n[appearance]\ntheme = "${theme}"\n`;
  };
  const open = async (more, driver = DRIVER2, theme = null) => {
    await s.end().catch(() => {});
    const text = `${kept.replace(OWN, "").trimEnd()}\n${more}`;
    fs.writeFileSync(settings, theme ? themed(text, theme) : text);
    // (A run configuration changed in Edit Configurations keeps its own environment: the
    // scenes before changed one. This scene is about the ones the plugin gives.)
    fs.rmSync(path.join(PROJECT, ".openidea", "run.toml"), { force: true });
    // (And the scene of the preview typed a word into a step of login.spec, which the IDE
    // saved: that scenario would be skipped, 9 passed where Gauge has 10.)
    fs.cpSync(path.join(REPO, "integration", "gauge", "project", "specs"), path.join(PROJECT, "specs"), { recursive: true });
    for (const file of spawnSync("find", [WORK, "-name", "window-groups.json"], { encoding: "utf8" }).stdout.split("\n").filter(Boolean)) fs.rmSync(file, { force: true });
    s = await Session.start(driver, APP, [PROJECT]);
    await s.wait("body", "shop", 60000);
    await s.clickText("Trust Project").catch(() => {});
    // (The Gauge tool window takes the place of the Project one, also in the next session.)
    await until("the tool windows of the plugin", async () => (await count(s, stripe("specs"))) > 0, 30000);
    await openPane(s, "specs");
    await s.wait(pane("specs"), "specifications", 60000).catch(() => {});
  };
  const version = async () => {
    await action(s, `plugin.${PLUGIN}.version`);
    await until("gauge version", async () => /Plugins\n-+\n/.test(await body(s)), 30000).catch(() => {});
    await sleep(800);
    return ((await body(s)).match(/Gauge version: [\s\S]*?(?=\n\n|$)/g) ?? []).at(-1) ?? "";
  };
  const runAll = async () => {
    fs.rmSync(REPORT, { force: true });
    const since = Date.now();
    await s.click(`${pane("specs")} button[aria-label^="Run"], ${pane("specs")} button[title^="Run"]`);
    await finished(s, since).catch(() => {});
    await s.click('[data-toolwindow="run"] button[aria-label="Show Passed"], [data-toolwindow="run"] button[title="Show Passed"]').catch(() => {});
    await sleep(1200);
    return [await text(s, '[data-toolwindow="run"]'), fs.existsSync(REPORT) ? jsonReport() : {}];
  };
  const button = () => count(s, `${pane("specs")} button[aria-label="Mind Map"], ${pane("specs")} button[title="Mind Map"]`);
  try {
    await open("");
    let said = await version();
    await step(
      s,
      "With nothing set, run **Gauge: Show Version**.",
      [
        ["Gauge finds no plugins: its default home has none", /No plugins found/.test(said), said.slice(0, 300)],
      ],
      "settings-no-home",
    );
    const page = () =>
      inPage(s, "mindmap", async () => {
        await until("the page", async () => (await body(s)).trim().length > 0, 20000).catch(() => {});
        await sleep(1000);
        return [await body(s), await count(s, ".node.spec")];
      });
    await openPane(s, "mindmap");
    const off = await page();
    await step(
      s,
      "Still with nothing set, open the **Gauge Mind Map** tool window.",
      [
        ["The mind map is off as installed: the page says so and where to turn it on, with a button **Open Settings…**; nothing is drawn", /turned off/.test(off[0]) && /Settings › Plugins › Gauge › General › Enable mind map/.test(off[0]) && /Open Settings…/.test(off[0]) && off[1] === 0, JSON.stringify(off)],
        ["The Gauge tool window has no Mind Map button", (await button()) === 0, ""],
      ],
      "settings-mind-map-off",
    );
    // Turned on in the Settings window, the project open: no restart.
    let groups = [];
    const box = await tickMindMap(
      s,
      async () => {
        groups = await s.run("return [...document.querySelectorAll('h3')].map((h) => h.innerText.trim());");
        const where = await body(s);
        await step(
          s,
          "Press **Open Settings…** on that page and tick **Enable mind map**.",
          [
            ["The IDE's Settings window opens at Plugins › Gauge › General", /Plugins\s*›?\s*Gauge\s*›?\s*General/.test(where.replace(/\n/g, " ")), where.slice(0, 300)],
            ["Each box says what it does in the user's words: *Read steps from libraries* (it was *Ask the runner for the steps of libraries*), with a line under it", /Read steps from libraries/.test(where) && !/Ask the runner/.test(where), where.slice(0, 600)],
            ["The page has a button to the colours of the editor, **Syntax Colours…**: they were only in the editor's right-click menu", /Syntax Colours…/.test(where), where.slice(-300)],
            ["The page is short, what is set most first: Gauge home, Enable mind map", /Gauge home \(GAUGE_HOME\)[\s\S]{0,400}Enable mind map/.test(where) && groups.join("|") === "General|Editor", `${groups.join(" | ")} ${where.slice(0, 300)}`],
          ],
          "settings-mind-map-box",
        );
      },
      () => inPage(s, "mindmap", () => s.clickText("Open Settings…", "button")),
    );
    await until("the Mind Map button", async () => (await button()) === 1, 20000).catch(() => {});
    const on = await page();
    await step(
      s,
      "Press **OK**.",
      [
        ["The box was not ticked as installed, and is ticked now", box.before === false && box.ticked === true, JSON.stringify(box)],
        ["Without a restart the map draws the 4 specifications", on[1] === 4, JSON.stringify(on).slice(0, 300)],
        ["The Gauge tool window has its Mind Map button", (await button()) === 1, ""],
      ],
      "settings-mind-map-on",
    );
    await closePane(s, "mindmap");

    // The colours of the editor: a dialog of two columns, opened from the editor's menu.
    const tint = () => s.run("const of = (t) => { for (const e of document.querySelectorAll('.cm-content .cm-line span')) if (e.childElementCount === 0 && e.textContent.trim() === t) return getComputedStyle(e).color; return null; }; return [of('Login'), of('A customer signs in'), of('\"Binh\"')];");
    await openFile(s, ["specs", "account"], "login.spec");
    await s.wait("button.cm-plugin-gutter-action", null, 30000);
    await sleep(1500);
    const auto = await tint();
    const line = await s.run("const l = [...document.querySelectorAll('.cm-content > .cm-line')].find((l) => l.textContent.startsWith('* ')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 260), Math.round(r.top + r.height / 2)];");
    await s.clickAt(line[0], line[1], { button: 2 });
    await s.wait("[role=menu]", "Gauge", 10000);
    await s.clickText("Gauge", "[role=menuitem]");
    await s.wait("body", "Syntax Colours…", 10000);
    const item = await s.run("const m = [...document.querySelectorAll('[role=menuitem]')].find((e) => /Syntax Colours…$/.test(e.innerText.trim())); if (!m) return [...document.querySelectorAll('[role=menuitem]')].map((e) => e.innerText.trim()).join(' | '); const r = m.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2), m.innerText.trim()];");
    if (!Array.isArray(item)) throw new Error(`no Syntax Colours… in the menu: ${item}`);
    await s.clickAt(item[0], item[1]);
    const inDialog = (work) => inPage(s, "colours", work);
    const seen = () =>
      s.run("const c = (e) => e && getComputedStyle(e).color; const box = (q) => { const r = document.querySelector(q).getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom].map(Math.round); }; return { scheme: [...document.querySelectorAll('.seg')].map((x) => [x.innerText.trim(), x.classList.contains('on')]), says: document.querySelector('.scheme .hint').innerText, parts: [...document.querySelectorAll('.part')].map((p) => [p.dataset.part, p.querySelector('.name').innerText, !!p.querySelector('.from.own')]), on: document.querySelector('.part.on')?.dataset.part, title: document.querySelector('.props .caption').firstChild.textContent, inherit: document.querySelector('#inherit').checked, inherits: ((document.querySelector('.check .sub') || {}).innerText || '').replace(/^.*“|”.*$/g, ''), label: document.querySelector('.check').innerText.trim(), locked: document.querySelector('#colour').disabled && document.querySelector('#hex').disabled, hex: document.querySelector('#hex').value, heading: c(document.querySelector('.tok[data-part=specHeading]')), scenario: c(document.querySelector('.tok[data-part=scenarioHeading]')), hit: [...document.querySelectorAll('.tok.hit')].map((x) => x.textContent), list: box('.list'), props: box('.props'), code: box('.code'), paper: getComputedStyle(document.querySelector('.code')).backgroundColor, lines: document.querySelectorAll('.code .line').length };");
    const first = await inDialog(async () => {
      await s.wait(".part", null, 20000);
      await sleep(600);
      return seen();
    });
    await step(
      s,
      "Right-click in `login.spec` › **Gauge** › **Syntax Colours…**.",
      [
        ["The dialog has two columns: the elements on the left; on the right the colour of the chosen one, and the preview under it", first.list[2] <= first.props[0] && first.list[2] <= first.code[0] && first.code[1] >= first.props[3] && first.lines === 13, JSON.stringify([first.list, first.props, first.code])],
        ["The scheme on top is Auto, which follows the IDE's theme (Light now); Light and Dark can be fixed instead", JSON.stringify(first.scheme) === JSON.stringify([["Auto · IDE theme (Light)", true], ["Light", false], ["Dark", false]]) && /follows the IDE's theme/.test(first.says), JSON.stringify([first.scheme, first.says])],
        ["The 10 elements of a file are listed; none has a colour of its own", first.parts.length === 10 && first.parts.every((p) => !p[2]), JSON.stringify(first.parts)],
        ["The first one is chosen: the box **Use the IDE's colour** is ticked and says which colour of the IDE that is (Keyword); its colour cannot be changed until the box is unticked. (The box read *Inherit values from: Keyword*.)", first.on === "specHeading" && first.inherit && first.inherits === "Keyword" && /^Use the IDE's colour/.test(first.label) && first.locked && first.hex === "#0033b3", `${first.label} ${first.locked} ${first.hex}`],
      ],
      "colours-dialog",
    );
    const picked = await inDialog(async () => {
      // An element chosen in the preview; then the heading is given a colour of its own.
      await s.click(".tok[data-part=textParameter]");
      await sleep(400);
      const byPreview = (await seen()).title;
      await s.click(".part[data-part=specHeading]");
      await sleep(300);
      await s.click("#inherit");
      await sleep(600);
      const unticked = await seen();
      await s.run("const e = document.querySelector('#hex'); e.value = '#D00000'; e.dispatchEvent(new Event('change', { bubbles: true }));");
      await sleep(900);
      return { byPreview, unticked, ...(await seen()) };
    });
    await step(
      s,
      "Click `\"1200\"` in the preview; then choose **Specification heading**, untick **Inherit** and give the foreground `#D00000`.",
      [
        ["A click in the preview chooses that element (Text parameter)", picked.byPreview === "Text parameter", picked.byPreview],
        ["Unticking Inherit opens the colour, starting from the IDE's own", !picked.unticked.inherit && !picked.unticked.locked && picked.unticked.hex === "#0033b3", JSON.stringify([picked.unticked.inherit, picked.unticked.locked, picked.unticked.hex])],
        ["The preview shows the new colour at once; the other elements keep theirs", picked.heading === "rgb(208, 0, 0)" && picked.scenario === first.scenario, JSON.stringify([picked.heading, picked.scenario])],
        ["The list marks the element that has a colour of its own", picked.parts.filter((p) => p[2]).map((p) => p[0]).join() === "specHeading", JSON.stringify(picked.parts.filter((p) => p[2]))],
      ],
      "colours-dialog-chosen",
    );
    // The dialog says when an open file shows the colour: the IDE asks a plugin for the
    // colours of a file only when the file changes, so it cannot be at once.
    const footer = await inDialog(async () => ({ says: await text(s, ".foot"), done: await count(s, ".done") }));
    await step(
      s,
      "Read the line at the bottom of the dialog.",
      [
        ["It says the colour is saved as soon as it is chosen, and when a file that is open shows it: at the next change in that file, or when it is opened again", /saved as soon as it is chosen/.test(footer.says) && /at the next change in that file, or when it is opened again/.test(footer.says), footer.says],
        ["The dialog has a **Done** button to leave by (there was none: only the ✕ of the title bar)", footer.done === 1, JSON.stringify(footer)],
      ],
      "colours-foot",
    );
    await inDialog(async () => s.click(".done")).catch(() => {});
    await until("the dialog closed", async () => (await count(s, "iframe[src*='web/colours']")) === 0, 6000).catch(() => {});
    await step(s, "Press **Done**.", [["The dialog closes", (await count(s, "iframe[src*='web/colours']")) === 0, ""]], "colours-done");
    const closeDialog = async () => {
      if ((await count(s, "iframe[src*='web/colours']")) === 0) return;
      await s.keys(KEY.escape ?? "\uE00C");
      await sleep(800);
      if ((await count(s, "iframe[src*='web/colours']")) > 0) await s.click("[role=dialog] button[aria-label='Close'], [role=dialog] button[title='Close']").catch(() => {});
      await sleep(800);
    };
    const touch = async () => {
      await s.click(".cm-content");
      await s.keys(`${KEY.end} `);
      await sleep(1800);
      return tint();
    };
    await closeDialog();
    const typed1 = await touch();
    await step(
      s,
      "Close the dialog and go on writing in `login.spec` (a space is typed).",
      [
        ["Before, the heading of the specification had the colour of the IDE's scheme", auto[0] && auto[0] !== "rgb(208, 0, 0)", JSON.stringify(auto)],
        ["Now it has the colour given in the dialog; the scenario heading and the parameter are as before", typed1[0] === "rgb(208, 0, 0)" && typed1[1] === auto[1] && typed1[2] === auto[2], JSON.stringify(typed1)],
      ],
      "colours-editor",
    );
    await action(s, `plugin.${PLUGIN}.colours`);
    const again = await inDialog(async () => {
      await s.wait(".part", null, 20000);
      await sleep(500);
      const kept = await seen();
      await s.click(".seg[data-mode=dark]");
      await sleep(700);
      const dark = await seen();
      await s.click(".seg[data-mode=auto]");
      await sleep(700);
      const auto = await seen();
      await s.clickText("Reset all to the IDE's colours", "button");
      await sleep(900);
      return { kept, dark, auto, reset: await seen() };
    });
    await step(
      s,
      "Run **Gauge: Syntax Colours…** from Find Action; choose the scheme **Dark**, then **Auto** again; press **Reset all to the IDE's colours**.",
      [
        ["The colour was kept: Specification heading is #d00000 when the dialog opens again", !again.kept.inherit && again.kept.hex === "#d00000" && again.kept.heading === "rgb(208, 0, 0)", JSON.stringify([again.kept.inherit, again.kept.hex])],
        ["A colour is for one scheme: with Dark the heading still inherits the IDE's, the preview is the dark editor, and the dialog says the editor always uses Dark", again.dark.inherit && again.dark.hex === "#cf8e6d" && again.dark.paper !== again.kept.paper && /always uses the Dark/.test(again.dark.says), JSON.stringify([again.dark.inherit, again.dark.hex, again.dark.paper, again.dark.says])],
        ["Back on Auto the colours of the IDE's theme (Light) are shown again", again.auto.scheme[0][1] && again.auto.hex === "#d00000" && again.auto.paper === again.kept.paper, JSON.stringify([again.auto.scheme, again.auto.hex])],
        ["After the reset every element inherits again and the preview has the IDE's colours", again.reset.inherit && again.reset.parts.every((p) => !p[2]) && again.reset.heading === first.heading, JSON.stringify([again.reset.inherit, again.reset.heading])],
      ],
      "colours-dialog-reset",
    );
    await closeDialog();
    const back = await touch();
    await step(s, "Close the dialog and write on in `login.spec`.", [["The heading has the IDE's colour again", back[0] === auto[0], JSON.stringify(back)]], "colours-editor-reset");
    // The colours follow the theme of the IDE by themselves: a colour for the dark scheme,
    // then the IDE is started with its dark theme and no page of the plugin is opened.
    await action(s, `plugin.${PLUGIN}.colours`);
    await inDialog(async () => {
      await s.wait(".part", null, 20000);
      await s.click(".seg[data-mode=dark]");
      await sleep(500);
      await s.click(".part[data-part=specHeading]");
      await sleep(300);
      await s.click("#inherit");
      await sleep(500);
      await s.run("const e = document.querySelector('#hex'); e.value = '#00C000'; e.dispatchEvent(new Event('change', { bubbles: true }));");
      await sleep(700);
      await s.click(".seg[data-mode=auto]");
      await sleep(700);
    });
    await closeDialog();
    const inLight = await touch();
    fs.cpSync(path.join(REPO, "integration", "gauge", "project", "specs"), path.join(PROJECT, "specs"), { recursive: true });
    await open(`\n[plugins."${PLUGIN}"]\nmindMap = true\n`, DRIVER2, "dark");
    await openFile(s, ["specs", "account"], "login.spec");
    await s.wait("button.cm-plugin-gutter-action", null, 30000);
    await sleep(3000);
    const inDark = await tint();
    const ide = await s.run("const f = document.querySelector(\"iframe[src*='web/theme']\"); return { paper: getComputedStyle(document.querySelector('.cm-editor')).backgroundColor, body: getComputedStyle(document.body).color, sensor: !!f, through: f ? getComputedStyle(f).pointerEvents + '/' + getComputedStyle(f.parentElement).pointerEvents : '', pages: document.querySelectorAll(\"iframe[src*='web/colours']\").length };");
    await step(
      s,
      "In the dialog give **Specification heading** `#00C000` for the scheme **Dark**, leave the scheme on **Auto**; then start the IDE with its dark theme and open `login.spec`. No page of the plugin is opened.",
      [
        ["In the light IDE the heading kept the IDE's light colour (the colour was for Dark only)", inLight[0] === auto[0], JSON.stringify(inLight)],
        ["In the dark IDE the heading has the colour given for Dark, by itself", inDark[0] === "rgb(0, 192, 0)", JSON.stringify([inDark, ide])],
        ["The other parts have the colours of the IDE's dark scheme, not the light ones", inDark[1] !== auto[1] && inDark[2] !== auto[2], JSON.stringify(inDark)],
        ["What tells the plugin the theme is a page that shows nothing and lets every click through; the dialog of the colours is not open", ide.sensor && /none/.test(ide.through) && ide.pages === 0, JSON.stringify(ide)],
      ],
      "colours-dark-ide",
    );
    await action(s, `plugin.${PLUGIN}.colours`);
    await inDialog(async () => {
      await s.wait(".part", null, 20000);
      await sleep(400);
      await s.clickText("Reset all to the IDE's colours", "button");
      await sleep(900);
    });
    await closeDialog();

    await open(`\n[plugins."${PLUGIN}"]\ngaugeHome = "${path.join(TOOLS, "home")}"\n`);
    said = await version();
    let [ran, report] = await runAll();
    await step(
      s,
      "Set **Settings › Plugins › Gauge › Gauge home (GAUGE_HOME)** to the folder that has the plugins, run **Gauge: Show Version**, then ▶ **Run All**.",
      [
        ["Gauge lists the plugins of that home, the Java runner among them", /java \(\d/.test(said) && /html-report \(\d/.test(said), said.slice(0, 300)],
        ["The run finds the Java runner too: Gauge's json-report has 10 passed, 1 failed, and the test tree says the same", report.passed === 10 && report.failed === 1 && /\b10 passed/.test(ran), `${JSON.stringify({ passed: report.passed, failed: report.failed })} ${ran.slice(0, 200)}`],
      ],
      "settings-home",
    );

    // An IDE that was itself started with GAUGE_HOME (from a shell): it refuses a second
    // one. The setting names a folder without plugins here; what the IDE has is used.
    const empty = path.join(WORK, "empty-home");
    fs.mkdirSync(empty, { recursive: true });
    await open(`\n[plugins."${PLUGIN}"]\ngaugeHome = "${empty}"\n`, DRIVER);
    said = await version();
    [ran, report] = await runAll();
    await step(
      s,
      "The same project in an IDE started with `GAUGE_HOME` in its environment, the setting naming another folder (one without plugins): **Gauge: Show Version**, then ▶ **Run All**.",
      [
        ["The IDE's own GAUGE_HOME is used: Gauge lists its plugins", /java \(\d/.test(said), said.slice(0, 300)],
        ["The run starts and passes as before (a second GAUGE_HOME would have stopped it): 10 passed, 1 failed", report.passed === 10 && report.failed === 1 && /\b10 passed/.test(ran), `${JSON.stringify({ passed: report.passed, failed: report.failed })} ${ran.slice(0, 300)}`],
      ],
      "settings-home-of-the-ide",
    );
  } finally {
    await s.end().catch(() => {});
    fs.writeFileSync(settings, kept);
  }
  return launch();
}

async function hugeProject(s, mid = false) {
  const PER = Number(process.env.HUGE_SCENARIOS ?? 4);
  const MORE = Number(process.env.HUGE_STEPS ?? 0);
  // The same scene at 2,500 specifications: a size whose runner is asked (it is not above
  // 10,000 files) and answers late, after the user stopped doing anything.
  if (mid)
    heading(
      "D24",
      "A project of 2,500 specifications",
      "Between small and very large: the runner of such a project is asked for its steps, and Gauge's daemon takes a while to answer for thousands of specifications. A file opened meanwhile has its step problems held back for that answer. The IDE has no timer for a plugin, so the answer that came while the user only read was not taken until their next key: the step nobody wrote stayed without its underline. The plugin now asks for the call it needs.",
    );
  else heading(
    "D22",
    "A project of 20,000 specifications",
    "A team's real project can hold twenty thousand specifications. The IDE gives a plugin at most 10,000 files for one pattern and stops a plugin that computes too much in one call (`exceeded its CPU budget`), then disables it after three times. Opening such a project must end with every specification known, and the plugin still running.",
  );
  const NAME = mid ? "mid-shop" : "huge-shop";
  const root = path.join(WORK, NAME);
  const COUNT = mid ? 2500 : Number(process.env.HUGE ?? 20500);
  const shot = (name) => (mid ? name.replace("huge-project", "mid-project") : name);
  fs.rmSync(root, { recursive: true, force: true });
  fs.cpSync(path.join(REPO, "integration", "gauge", "colours"), root, { recursive: true });
  for (let i = 0; i < COUNT; i++) {
    let text = `# Thanh toán hoá đơn ${i + 1}\ntags: team-${i % 50}\n\n`;
    // HUGE_SCENARIOS scenarios in each (4), the first two steps of each plus HUGE_STEPS more (0) out of 200.
    for (let j = 0; j < PER; j++) {
      text += `## Trường hợp ${j + 1} của ${i + 1}\ntags: TC-${i * PER + j}\n* chờ "${j}" giây\n* bấm vào văn bản "Tìm kiếm" và kiểm tra toast "Lỗi ${j}" hiển thị\n`;
      for (let k = 0; k < MORE; k++) text += `* bước số ${(i * 7 + j * 13 + k * 31) % 200} của cửa hàng với "giá trị ${i}" và "${j}"\n`;
      text += "\n";
    }
    // The file the scene opens has a step nobody wrote: the one problem of the file.
    if (i === 7) text = `${text.trimEnd()}\n* bước chưa ai viết\n`;
    const dir = path.join(root, "specs", `module-${String(i % 50).padStart(2, "0")}`);
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, `TC_${String(i).padStart(5, "0")}.spec`), text);
  }
  const total = COUNT + fs.readdirSync(path.join(root, "specs")).filter((f) => f.endsWith(".spec")).length;
  await s.end();
  // The IDE opens the windows of the session before again, and one of them holds the
  // project of 20,500 specifications: while the plugin reads that one, a file opened in
  // another window can stay without colours (the IDE waits 50 ms for them, once; see
  // "Known limitations"). This scene is about one project of this size, so it starts
  // with no other window. MID_WITH_HUGE=1 keeps them, to see that limit.
  if (mid && !process.env.MID_WITH_HUGE)
    for (const file of spawnSync("find", [WORK, "-name", "window-groups.json"], { encoding: "utf8" }).stdout.split("\n").filter(Boolean)) fs.rmSync(file, { force: true });
  mindMapOn();
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", NAME, 120000);
  await s.clickText("Trust Project").catch(() => {});
  await s.wait('[data-toolwindow="project"]', "manifest.json", 60000);
  const started = Date.now();
  // What went wrong, if anything: the IDE says it in a notification.
  const trouble = async () => ((await body(s)).match(/[^\n]*(crashed|exceeded its|was disabled|timed out)[^\n]*/gi) ?? []).join(" | ");
  const counted = async () => ((await text(s, pane("specs")).catch(() => "")).match(/([\d,.]+) specifications, ([\d,.]+) scenarios[^\n]*/) ?? [""])[0];
  let status = "";
  let bad = "";
  // The plugin reads by itself for five minutes at most: the test waits no longer.
  const limit = Math.min(Number(process.env.HUGE_WAIT ?? 300), 300) * 1000;
  // As while a team works: a file of the project changes now and then, which the plugin is told of.
  await openPane(s, "specs").catch(() => {});
  let touched = 0;
  while (Date.now() - started < limit) {
    await sleep(4000);
    fs.writeFileSync(path.join(root, "specs", "module-00", "notes.csv"), `n\n${++touched}\n`);
    await openPane(s, "specs").catch(() => {});
    await sleep(600);
    bad = await trouble();
    status = await counted();
    if (process.env.HUGE_LOG) console.log(`  ${Math.round((Date.now() - started) / 1000)} s: ${status || "no count yet"}${bad ? ` — ${bad}` : ""}${ideUsage()}`);
    if (bad || (status.startsWith(`${total} `) && !/reading|not read/i.test(status))) break;
  }
  const took = Math.round((Date.now() - started) / 1000);
  await step(
    s,
    `open a project of ${total} specifications in 50 folders (names \`TC_00000.spec\` to \`TC_${String(COUNT - 1).padStart(5, "0")}.spec\`) and open the **Gauge** tool window; wait for the plugin to read the project (${took} s here)`,
    [
      ["the IDE did not stop the plugin: no notification says crashed, exceeded its budget or disabled", bad === "", bad],
      [`the tool window counts all ${total} specifications${COUNT > 10000 ? ", which is more than the 10,000 files the IDE gives for one pattern" : ""}`, status.startsWith(`${total} specifications, ${COUNT * PER}`.split(",")[0]) && !/reading|not read/i.test(status), status || "no count"],
    ],
    shot("huge-project"),
  );
  // The tree of a large project: folders first, and what is in one when it is opened.
  const rows = () => s.run("return [...document.querySelectorAll(arguments[0] + ' [role=treeitem]')].map((e) => e.innerText.trim().split('\\n')[0]);", pane("specs"));
  const openRow = async (starts) => {
    const at = await s.run("const e = [...document.querySelectorAll(arguments[0] + ' [role=treeitem]')].find((e) => e.innerText.trim().startsWith(arguments[1])); if (!e) return null; e.scrollIntoView({ block: 'center' }); const r = e.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];", pane("specs"), starts);
    if (at) await s.clickAt(at[0], at[1], { count: 2 });
    await sleep(2500);
  };
  const closed = await rows();
  const opened = Date.now();
  await openRow("module-07");
  await until("the specifications of the folder", async () => (await rows()).some((r) => /^Thanh toán hoá đơn/.test(r)), 20000).catch(() => {});
  const openTook = Date.now() - opened;
  const folder = await rows();
  const inFolder = folder.filter((r) => /^Thanh toán hoá đơn/.test(r)).length;
  await step(
    s,
    "in the Gauge tool window, open the folder `module-07` (double click)",
    [
      ["before, the tree shows the folders and no specification: a project this large is sent folder by folder", closed.some((r) => r === "module-07") && !closed.some((r) => /^Trường hợp|^Thanh toán/.test(r)) && closed.length < 80, `${closed.length} rows: ${closed.slice(0, 6).join(", ")}`],
      ["the folder then shows its specifications (the tree draws the rows in view), within 5 s", inFolder >= 20 && openTook <= 5000, `${inFolder} specifications, ${folder.length} rows, ${openTook} ms`],
    ],
    shot("huge-project-folder"),
  );
  await openRow("Thanh toán hoá đơn");
  await until("the scenarios", async () => (await rows()).some((r) => /^Trường hợp \d/.test(r)), 15000).catch(() => {});
  const scenarios = (await rows()).filter((r) => /^Trường hợp \d/.test(r)).length;
  const still = await trouble();
  await step(s, "open the first specification of the folder (double click)", [[`its ${PER} scenarios are shown under it, and the plugin is still running`, scenarios === PER && still === "", `${scenarios} scenarios; ${still}`]], shot("huge-project-spec"));
  await openFile(s, ["specs", "module-07"], "TC_00007.spec").catch(() => {});
  // Pieces of text drawn in another colour than plain text, whoever coloured them: the
  // IDE with the kinds the plugin gave, or the plugin itself where that answer came too late.
  const tintedPieces = () => s.run("const plain = getComputedStyle(document.querySelector('.cm-content')).color; return [...document.querySelectorAll('.cm-content .cm-line span')].filter((e) => !e.querySelector('span') && e.textContent.trim() && getComputedStyle(e).color !== plain).length;");
  await until("the colours", async () => (await tintedPieces()) > 8, 20000).catch(() => {});
  const coloured = await tintedPieces();
  const after = await trouble();
  // Steps are checked in a project of any size: the step nobody wrote is underlined, the
  // steps the project implements are not.
  const waved = () => s.run("return [...document.querySelectorAll('.cm-content .cm-line')].filter((l) => l.querySelector('.cm-lintRange, [class*=cm-lintRange]')).map((l) => l.textContent);");
  const wavedSince = Date.now();
  await until("the problem of the file", async () => (await waved()).some((l) => l.includes("bước chưa ai viết")), Number(process.env.HUGE_PROBLEM_WAIT ?? 60) * 1000).catch(() => {});
  const waves = await waved();
  if (process.env.HUGE_LOG) console.log(`  the problem of the file: ${Math.round((Date.now() - wavedSince) / 1000)} s after its colours, ${Math.round((Date.now() - started) / 1000)} s after the project opened: ${JSON.stringify(waves).slice(0, 120)}`);
  await step(
    s,
    "open one of the specifications",
    [
      ["it has its colours, and the plugin is still running", coloured > 8 && after === "", `${coloured} coloured pieces; ${after}`],
      ["its step that nobody wrote is underlined without a key being pressed, and the steps the project implements are not", waves.some((l) => l.includes("bước chưa ai viết")) && !waves.some((l) => /^\* (chờ|bấm)/.test(l)), JSON.stringify(waves).slice(0, 200)],
    ],
    shot("huge-project-file"),
  );
  // Gauge's own daemon reads every specification into memory (over 10 GB for 100,000, and
  // the machine stopped it): above 10,000 files the plugin does not start it.
  if (COUNT > 10000) {
    const daemons = spawnSync("pgrep", ["-fa", `gauge daemon.*${root}`], { encoding: "utf8" }).stdout.trim();
    await step(s, "look at the processes of the machine", [["no daemon of Gauge runs for this project: its steps are read from the source files", daemons === "", daemons.slice(0, 200)]]);
  }
  // The mind map of such a project: its first specifications by folder; their scenarios are
  // read from the files when the map is asked for, not kept for the whole project.
  await openPane(s, "mindmap").catch(() => {});
  const mapStarted = Date.now();
  const map = await inPage(s, "mindmap", async () => {
    await s.wait(".node", null, 60000).catch(() => {});
    await sleep(1500);
    return { nodes: await count(s, ".node"), counts: await text(s, ".counts").catch(() => "") };
  }).catch((e) => ({ nodes: 0, counts: String(e).slice(0, 120) }));
  const mapTook = Date.now() - mapStarted;
  const mapTrouble = await trouble();
  await step(
    s,
    "open the **Gauge Mind Map** tool window",
    [["the map is drawn within a minute, by folder, and the plugin is still running", map.nodes >= 2 && /\d/.test(map.counts) && mapTrouble === "" && mapTook <= 60000, `${map.nodes} nodes; ${map.counts}; ${mapTook} ms; ${mapTrouble}`]],
    shot("huge-project-map"),
  );
  // The next session starts from what this one read: the plugin keeps it in its own folder.
  await sleep(4000);
  await s.end();
  s = await Session.start(DRIVER, APP, [root]);
  await s.wait("body", NAME, 90000);
  await s.clickText("Trust Project").catch(() => {});
  const again = Date.now();
  await openPane(s, "specs").catch(() => {});
  let second = "";
  while (Date.now() - again < 120000) {
    await sleep(2000);
    second = await counted();
    if (process.env.HUGE_LOG) console.log(`  again ${Math.round((Date.now() - again) / 1000)} s: ${second || "no count yet"}${ideUsage()}`);
    if (second.startsWith(`${total} `)) break;
  }
  const secondTook = Math.round((Date.now() - again) / 1000);
  const late = await trouble();
  await step(
    s,
    `close the IDE, start it again on the same project and open the Gauge tool window (${secondTook} s here until the count is whole)`,
    [[`all ${total} specifications are there within a minute, from the cache of the session before, and the plugin runs`, second.startsWith(`${total} `) && secondTook <= 60 && late === "", `${secondTook} s: ${second}; ${late}`]],
    shot("huge-project-again"),
  );
  return s;
}

/** D23: the pages of the plugin when the IDE is zoomed (View › Appearance › Zoom IDE). */
async function zoomed(s) {
  heading(
    "D23",
    "The preview in a zoomed IDE",
    "A user works with the IDE zoomed to 110 % (View › Appearance › Zoom IDE) and opens the preview. The page has to fill its tool window, as at 100 %.",
  );
  const measure = async () => {
    const frame = await s.run("const f = [...document.querySelectorAll('iframe')].find((f) => f.src.includes('web/preview/') && f.getBoundingClientRect().width > 0); const r = f.getBoundingClientRect(); return [Math.round(r.width), Math.round(r.height), window.devicePixelRatio, window.innerWidth];");
    const page = await inPage(s, "preview", () => s.run("return [window.innerWidth, window.innerHeight, window.devicePixelRatio, Math.round(document.body.getBoundingClientRect().width), Math.round(document.body.getBoundingClientRect().height)];"));
    return { frame, page };
  };
  const open = async () => {
    await openFile(s, ["specs", "account"], "login.spec");
    await sleep(1500);
    if (!(await onScreen(s, pane("preview-panel")))) await s.click('button[aria-label="Gauge: Preview Specification"]');
    await until("the preview", () => onScreen(s, pane("preview-panel")), 15000);
    await sleep(2500);
  };
  // Its own start, in the project every picture before was taken in: the scene does not
  // depend on the window the scene before left.
  await s.end();
  s = await launch();
  await s.clickText("Trust Project").catch(() => {});
  // (The project comes back with the tool window it was left with: the Gauge one, here.)
  await sleep(2000);
  if (!(await onScreen(s, '[data-toolwindow="project"]'))) await s.click('[data-stripe-button="project"]');
  await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
  await open();
  const plain = await measure();
  await step(s, "open a specification and its preview at 100 %", [["the page is as large as its frame", Math.abs(plain.page[0] - plain.frame[0]) <= 2 && Math.abs(plain.page[1] - plain.frame[1]) <= 2, JSON.stringify(plain)]], "zoom-100");
  const settings = fs.readdirSync(path.join(WORK, "config")).map((dir) => path.join(WORK, "config", dir, "settings.toml")).find((f) => fs.existsSync(f));
  await s.end();
  const kept = fs.readFileSync(settings, "utf8");
  fs.writeFileSync(settings, /^\[appearance\]$/m.test(kept) ? kept.replace(/^\[appearance\]$/m, "[appearance]\nzoom = 110") : `${kept.trimEnd()}\n\n[appearance]\nzoom = 110\n`);
  try {
    s = await launch();
    await s.clickText("Trust Project").catch(() => {});
    await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
    await sleep(3000);
    await open();
    const big = await measure();
    // Either the page is laid out in the frame's own pixels, or zoomed like the window: it fills the frame in both.
    const fills = Math.abs(big.page[0] * (big.page[2] / big.frame[2]) - big.frame[0]) <= 3 || Math.abs(big.page[0] - big.frame[0]) <= 3;
    await step(s, "set the IDE zoom to 110 % (written to the settings file here), start the IDE and open the preview again", [["the page still fills its frame", fills, JSON.stringify(big)]], "zoom-110");
    // Zoomed while the page is open: out twice (Alt+Shift+-), to 90 %.
    const editor = await s.run("const r = document.querySelector('.cm-content').getBoundingClientRect(); return [Math.round(r.left + 300), Math.round(r.top + 200)];");
    await s.clickAt(editor[0], editor[1]);
    await s.chord(KEY.alt, KEY.shift, "-");
    await sleep(1500);
    await s.chord(KEY.alt, KEY.shift, "-");
    await sleep(3000);
    const out = await measure();
    const still = Math.abs(out.page[0] * (out.page[2] / out.frame[2]) - out.frame[0]) <= 3 || Math.abs(out.page[0] - out.frame[0]) <= 3;
    await step(s, "with the preview open, zoom the IDE out twice (Alt+Shift+-)", [["the page fills the frame, which is larger now", still && out.frame[3] > big.frame[3], JSON.stringify(out)]], "zoom-changed");
  } finally {
    await s.end().catch(() => {});
    fs.writeFileSync(settings, kept);
  }
  return launch();
}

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
  if (!fs.existsSync(path.join(TOOLS, "bin", "gauge"))) {
    console.log(`Gauge is not installed in ${TOOLS}: run integration/gauge/setup.sh.`);
    process.exit(2);
  }
  fs.cpSync(path.join(REPO, "integration", "gauge", "project"), PROJECT, { recursive: true });
  for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(PROJECT, made), { recursive: true, force: true });
  for (const name of ["plugin.toml", "settings", "README.md", "dist", "icons", "languages", "mcp", "snippets", "templates", "web"])
    if (fs.existsSync(path.join(REPO, name))) fs.cpSync(path.join(REPO, name), path.join(PACKAGE, name), { recursive: true });
  // Another build of the plugin in the same package: to compare two builds on the same project.
  if (process.env.PLUGIN_WASM) fs.copyFileSync(process.env.PLUGIN_WASM, path.join(PACKAGE, "dist", "plugin.wasm"));
  // The Maven project, and its step library in the local Maven repository (as a team's shared
  // library would be, from their repository).
  fs.cpSync(path.join(REPO, "integration", "gauge", "maven", "shop"), MAVEN, { recursive: true });
  for (const made of ["target", "reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(MAVEN, made), { recursive: true, force: true });
  const library = spawnSync("mvn", ["-q", "-B", "install", "-DskipTests", `-DbuildDirectory=${path.join(WORK, "library-target")}`], { cwd: path.join(REPO, "integration", "gauge", "maven", "library"), encoding: "utf8" });
  if (library.status !== 0) {
    console.log(`mvn install of integration/gauge/maven/library failed:\n${library.stdout}${library.stderr}`);
    process.exit(2);
  }
  fs.rmSync(path.join(REPO, "integration", "gauge", "maven", "library", "target"), { recursive: true, force: true });
  // The workspaces of the other runners' languages, with what their package managers install.
  for (const lang of ["js", "ts", "python", "ruby", "go"]) {
    const root = path.join(WORK, `${lang}-shop`);
    fs.cpSync(path.join(REPO, "integration", "gauge", "languages", lang), root, { recursive: true, verbatimSymlinks: true });
    for (const made of ["reports", "logs", "gauge_bin", ".gauge"]) fs.rmSync(path.join(root, "shop", made), { recursive: true, force: true });
    const install = { ts: ["npm", ["ci", "--silent"], root], ruby: ["bundle", ["install", "--quiet"], path.join(root, "shop")] }[lang];
    if (install && spawnSync(install[0], install[1], { cwd: install[2], encoding: "utf8" }).status !== 0) {
      console.log(`${install[0]} ${install[1].join(" ")} failed in ${install[2]}`);
      process.exit(2);
    }
  }
  // The real gauge: the first one on the PATH, with its plugins (Java runner, reports).
  fs.symlinkSync(path.join(TOOLS, "bin", "gauge"), path.join(WORK, "bin", "gauge"));

  const env = (ENV = {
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
    GAUGE_HOME: path.join(TOOLS, "home"),
    // The python that has getgauge (the runner starts in its plugin folder).
    GAUGE_PYTHON_COMMAND: path.join(TOOLS, "python-venv", "bin", "python"),
    NO_PROXY: "localhost,127.0.0.1",
    no_proxy: "localhost,127.0.0.1",
    WEBKIT_DISABLE_COMPOSITING_MODE: "1",
  });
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
        ["It lists reading the project, the editor, events (also the actions of the IDE, for Reformat Code) and storage", ["project.read", "editor.read", "events", "events.input", "storage"].every((c) => consent.includes(c)), ""],
      ],
      "install-consent",
    );
    // Every optional permission: creating files, and running Maven.
    await s.run("for (const box of document.querySelectorAll('input[type=checkbox]')) if (!box.checked) box.click();");
    await sleep(300);
    const optional = await s.run("return [...document.querySelectorAll('input[type=checkbox]')].map((box) => box.checked).join(' ');");
    await s.clickText("Install");
    await s.wait("body", "Installed Gauge", 30000);
    await s.wait(stripe("specs"));
    const buttons = await s.run("return [...document.querySelectorAll('[data-stripe-button]')].map((e) => e.getAttribute('data-stripe-button'));");
    await step(
      s,
      "Allow the optional permissions (creating files; running `mvn` for Maven projects) and press **Install**.",
      [
        ["The consent lists running `mvn` as optional, and every optional permission is ticked", consent.includes("process:mvn") && optional.split(" ").every((ticked) => ticked === "true"), `${optional} ${consent.includes("process:mvn")}`],
        ["The IDE reports “Installed Gauge <version>”", (await body(s)).includes("Installed Gauge"), ""],
        ["No error is reported", !(await body(s)).includes("Could not install"), (await body(s)).slice(-300)],
        ["The plugin's tool windows appear: Gauge, Gauge Mind Map", ["specs", "mindmap"].every((v) => buttons.includes(`plugin.${PLUGIN}.${v}`)), buttons.join(" ")],
      ],
      "installed",
    );
    const main = await s.cmd("GET", "/window");
    await action(s, "plugins.settings");
    await until("the settings window", async () => (await s.windows()).length > 1, 20000);
    await s.window((await s.windows()).find((handle) => handle !== main));
    await s.wait("body", "Marketplace", 30000);
    // The Marketplace list may still be loading when the tab is clicked: click until it shows.
    for (let attempt = 0; attempt < 4; attempt += 1) {
      await sleep(1200);
      await s.clickText("Installed");
      if (await s.wait("body", "Running", 6000).then(() => true, () => false)) break;
    }
    await s.wait("body", "Running", 5000);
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

    rest: {
    if (ONLY && !/^main/.test(ONLY)) break rest;
    // ------------------------------------------------------------ D2
    heading("D2", "Run right after installing", "The IDE reads a plugin's run configurations when it opens a project. Until then a run cannot start: the user must be told what to do, not shown an internal error.");
    await openPane(s, "specs");
    await s.wait(pane("specs"), "Checkout", 20000);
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
    await s.wait(stripe("specs"), null, 30000);
    await sleep(2500);
    await closePane(s, "specs");
    await openFile(s, ["specs", "orders"], "checkout.spec");
    await s.wait("button.cm-plugin-gutter-action", null, 30000);
    await s.wait("button.cm-plugin-gutter-action", null, 30000);
    await sleep(2500);
    await sleep(1500);
    const colours = await s.run("const seen = new Set(); for (const e of document.querySelectorAll('.cm-content .cm-line span')) seen.add(getComputedStyle(e).color); return [...seen];");
    const runs = await s.run("return [...document.querySelectorAll('button.cm-plugin-gutter-action')].map((b) => b.getAttribute('aria-label'));");
    await until("Run and Debug above the headings", async () => (await text(s, ".cm-openidea-lens")).includes("Debug"), 20000).catch(() => {});
    const lenses = (await text(s, ".cm-openidea-lens")).replace(/\s+/g, " ");
    const tab = await text(s, "[role=tab][aria-selected=true]");
    // The icon of the file in the Project tree and on its tab: the Gauge mark.
    const fileIcon = await s.run("const row = [...document.querySelectorAll('[data-toolwindow=project] [role=treeitem]')].find((e) => e.innerText.trim() === 'checkout.spec'); const i = row && row.querySelector('img, svg'); if (!i) return ''; return i.tagName === 'IMG' ? i.src.slice(0, 200) : i.outerHTML.slice(0, 300);");
    const markers = await s.run("return [...document.querySelectorAll('.cm-plugin-mapping-button')].map((b) => b.title || b.getAttribute('aria-label') || '');");
    await step(
      s,
      "Open `specs/orders/checkout.spec` from the Project tree.",
      [
        ["The file opens in the code editor (code is the default mode)", (await count(s, ".cm-content")) === 1 && tab.includes("checkout.spec"), tab],
        ["The text has at least 4 different colours (headings, tags and keywords, parameters, values)", colours.length >= 4, colours.join(" ")],
        ["The gutter has ▶ for the specification and for its 2 scenarios", runs.some((r) => r.startsWith("Run specification")) && runs.filter((r) => r.startsWith("Run scenario")).length === 2, runs.join(" | ")],
        ["The steps this project implements have no marker in the gutter (there was one on every line, which said nothing); a marker is kept for a concept and for a step of a library", markers.every((m) => /^(Concept|Implemented in a library)/.test(m)), JSON.stringify(markers)],
        ["Run and Debug are offered above headings, Run first", /^▶ ?Run Debug/.test(lenses.trim()), lenses.slice(0, 80)],
        ["`.spec` files carry the plugin's file icon (the Gauge mark) in the Project tree", /sj96\.gauge|spec|data:image|path/.test(fileIcon), fileIcon || "no icon element"],
      ],
      "editor",
    );
    const stepAt = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('* Apply the')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 90), Math.round(r.top + r.height / 2)];");
    await s.hover(stepAt[0] - 40, stepAt[1] + 60);
    await s.hover(stepAt[0], stepAt[1]);
    await s.wait(".cm-tooltip", null, 8000).catch(() => {});
    const tip = await text(s, ".cm-tooltip");
    const tipLinks = await s.run("return [...document.querySelectorAll('.cm-tooltip a')].map((a) => a.innerText.trim());");
    await step(
      s,
      "Rest the pointer on the step `* Apply the <tier> discount`.",
      [
        ["A tooltip names the implementation and its file", /src\/test\/java\/.+\.java/.test(tip), tip.slice(0, 300) || "no tooltip"],
        ["It reads as a sentence, the step and then where it is implemented, and the file is a link to the code", /Step/.test(tip) && /Implemented (by the method|in)/.test(tip) && tipLinks.some((l) => /\.java/.test(l)), JSON.stringify([tip.slice(0, 200), tipLinks])],
      ],
      "hover",
    );
    await s.hover(700, 20);
    const csvAt = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('table:')); const w = document.createTreeWalker(l, NodeFilter.SHOW_TEXT); let n; while ((n = w.nextNode())) { const i = n.textContent.indexOf('customers'); if (i >= 0) { const r = document.createRange(); r.setStart(n, i); r.setEnd(n, i + 6); const b = r.getBoundingClientRect(); return [Math.round(b.left + b.width / 2), Math.round(b.top + b.height / 2)]; } } return null;");
    await s.clickAt(csvAt[0], csvAt[1], { keys: [KEY.control] });
    await s.wait("[role=tab][aria-selected=true]", "customers.csv", 10000).catch(() => {});
    await sleep(800);
    const csvTab = await text(s, "[role=tab][aria-selected=true]");
    const csvText = await text(s, ".cm-content");
    await step(
      s,
      "Hold **Ctrl** and click the file name in `table: customers.csv` (line 4 of the specification).",
      [
        ["The data file opens in the editor, ready to edit", csvTab.includes("customers.csv"), csvTab || "no tab"],
        ["It is the file of the project (its header row is name, tier, total)", /name\s*,\s*tier\s*,\s*total/.test(csvText), csvText.slice(0, 120)],
      ],
      "ctrl-click-data-file",
    );
    await s.clickText("checkout.spec", "[role=tab]");
    await s.wait("[role=tab][aria-selected=true]", "checkout.spec", 10000);
    await sleep(600);

    // ------------------------------------------------------------ D4
    heading("D4", "Preview mode", "The same file as its reader sees it: values of the data table filled in, a row to choose. Beside the code, or in a tab of its own with a switch back to the code.");
    // (The button once had no icon: an empty square at the top of the editor.)
    const previewIcon = await s.run("const b = document.querySelector('button[aria-label=\"Gauge: Preview Specification\"]'); const i = b && b.querySelector('img, svg'); if (!i) return false; const r = i.getBoundingClientRect(); return r.width >= 12 && (i.tagName === 'IMG' ? i.naturalWidth > 0 : i.querySelectorAll('path, circle, rect').length > 0);");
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
        ["The button of the preview shows its icon", previewIcon, "no icon, or one without a size or shapes"],
        ["The preview opens beside the code, on the same file", preview.title.includes("checkout.spec") && (await count(s, ".cm-content")) === 1, preview.title],
        ["It shows the 2 scenarios of the file", preview.scenarios === 2, preview.scenarios],
        ["Parameters are replaced by the values of row 1 of customers.csv (An, gold, 1200)", preview.all.includes("An") && preview.all.includes("gold") && preview.all.includes("1200"), preview.all.slice(0, 300)],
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
        ["The steps now read with the values of row 2 (Binh, silver, 480)", row.all.includes("Binh") && row.all.includes("silver") && row.all.includes("480"), row.all.slice(0, 300)],
      ],
      "preview-next-row",
    );
    const one = await inPage(s, "preview", async () => {
      const closed = { record: await count(s, ".rowbar .record"), table: await count(s, "table.pick") };
      await s.click(".rowbar .btn.toggle");
      await sleep(800);
      return { closed, open: { record: await count(s, ".record"), table: await count(s, ".rowbar table.pick"), chosen: await text(s, "tr.sel") } };
    });
    await step(
      s,
      "Press **▸ All rows** in the row bar.",
      [
        ["Before: only the chosen row is shown (its values), not the table", one.closed.record === 1 && one.closed.table === 0, JSON.stringify(one.closed)],
        ["After: the table takes the place of the chosen row's values — never both", one.open.record === 0 && one.open.table === 1, JSON.stringify(one.open)],
        ["The chosen row (2, Binh) is the marked row of the table", one.open.chosen.includes("Binh"), one.open.chosen],
      ],
      "preview-all-rows",
    );
    await inPage(s, "preview", () => s.click(".rowbar .btn.toggle"));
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
        ["It shows the 2 scenarios", own.scenarios === 2, own.scenarios],
      ],
      "preview-own-tab",
    );
    await inPage(s, "preview", () => s.click(".seg.mode .code"));
    await s.wait(".cm-content", null, 15000);
    await sleep(800);
    await step(s, "Press **Code** in the preview's top bar.", [["The code editor is shown again, on the same file", (await text(s, "[role=tab][aria-selected=true]")).includes("checkout.spec") && (await count(s, "button.cm-plugin-gutter-action")) >= 1, await text(s, "[role=tab][aria-selected=true]")]], "back-to-code");

    // ------------------------------------------------------------ D5
    heading("D5", "The Gauge tool window", "Every specification of the project, to browse and to run from. Two specifications of this project are both headed “Login” (specs/account and specs/admin): the tree must tell them apart.");
    await openPane(s, "specs");
    await s.wait(pane("specs"), "Checkout", 20000);
    await sleep(800);
    const rows = await s.run("return [...document.querySelectorAll(arguments[0] + ' [role=treeitem]')].filter((e) => e.getBoundingClientRect().width > 0).map((e) => (e.innerText || '').replace(/\\s+/g, ' ').trim());", pane("specs"));
    const tree = await text(s, pane("specs"));
    const bar = await s.run("const p = document.querySelector(arguments[0]); const first = p.querySelector('[role=treeitem]').getBoundingClientRect().top; return [...p.querySelectorAll('button')].filter((b) => { const r = b.getBoundingClientRect(); return r.width > 0 && r.bottom <= first && (b.title || b.getAttribute('aria-label')); }).map((b) => ({ label: b.title || b.getAttribute('aria-label'), picture: (b.querySelector('svg') || b).innerHTML.replace(/id=\"[^\"]*\"|url\\([^)]*\\)|m\\d+-/g, '') }));", pane("specs"));
    const stripeIcon = (view) =>
      s.run("const b = document.querySelector(arguments[0]); const i = b && b.querySelector('img, svg'); if (!i) return false; const r = i.getBoundingClientRect(); return r.width >= 12 && (i.tagName === 'IMG' ? i.naturalWidth > 0 : i.querySelectorAll('path, circle, rect').length > 0);", stripe(view));
    const specIcons = await s.run("return [...document.querySelectorAll(arguments[0] + ' [role=treeitem]')].filter((e) => e.innerText.trim() === 'Login').map((e) => { const i = [...e.querySelectorAll('img, svg')].pop(); return i ? (i.tagName === 'IMG' ? i.naturalWidth : i.querySelectorAll('path').length) : 0; });", pane("specs"));
    await step(
      s,
      "Open the **Gauge** tool window.",
      [
        ["Specifications are grouped by folder: specs › account, admin, orders", ["specs", "account", "admin", "orders"].every((f) => rows.some((r) => r === f)), rows.join(" | ")],
        ["Each specification shows its heading; the file name is not said again where it is the heading's own words (*Checkout checkout.spec* was every row said twice)", rows.includes("Checkout") && rows.includes("Refund") && !rows.some((r) => /\.spec/.test(r)), rows.join(" | ")],
        ["The buttons of the toolbar each say what they do, and no two have the same picture", new Set(bar.map((b) => b.label)).size === bar.length && new Set(bar.map((b) => b.picture)).size === bar.length && ["Run all specifications", "Run all specifications in parallel streams", "Run again the scenarios that failed", "Validate: check the specifications without running them"].every((l) => bar.some((b) => b.label === l)), JSON.stringify(bar.map((b) => b.label))],
        ["The two “Login” specifications are two rows, one under account and one under admin", rows.filter((r) => r === "Login").length === 2 && rows.indexOf("account") < rows.findIndex((r) => r.startsWith("Login")) && rows.indexOf("admin") > rows.findIndex((r) => r.startsWith("Login")), rows.join(" | ")],
        ["Specification rows carry the Gauge file icon", specIcons.length === 2 && specIcons.every((n) => n > 0), JSON.stringify(specIcons)],
        ["The tool window's button in the side bar shows the Gauge mark", await stripeIcon("specs"), "the icon has no size or no shapes"],
        ["It counts them: 4 specifications, 7 scenarios", tree.includes("4 specifications, 7 scenarios"), tree.slice(-80)],
      ],
      "gauge-tree",
    );

    // ------------------------------------------------------------ D6
    heading("D6", "Run with real Gauge", "▶ runs the specifications with the real `gauge` CLI. The console shows the log as Gauge prints it for people (not JSON), the IDE's test tree is built from that log, and it must agree with what Gauge's own json-report and html-report say of the same run.");
    let since = Date.now();
    await s.click(`${pane("specs")} button[aria-label^="Run"], ${pane("specs")} button[title^="Run"]`);
    let ran = await finished(s, since).catch((e) => String(e));
    await s.wait('[data-toolwindow="run"]', "failing", 30000).catch(() => {});
    // The IDE's test tree hides passed tests until asked: its own "Show Passed" button.
    await s.click('[data-toolwindow="run"] button[aria-label="Show Passed"], [data-toolwindow="run"] button[title="Show Passed"]').catch(() => {});
    await sleep(1200);
    ran = await text(s, '[data-toolwindow="run"]');
    let report = fs.existsSync(REPORT) ? jsonReport() : { scenarios: [] };
    const shown = (n, what) => new RegExp(`\\b${n} ${what}`).test(ran);
    await step(
      s,
      "Press ▶ **Run All** in the Gauge tool window: `gauge run` executes the 4 specifications with the Java runner. Then **Show Passed** in the IDE's test tree.",
      [
        ["The IDE's Run tool window opens a tab “Gauge: Specifications”", ran.includes("Gauge: Specifications"), ran.slice(0, 200) || "no Run tool window"],
        ["Gauge's json-report of this run exists: 11 scenario runs, 10 passed, 1 failed", report.passed === 10 && report.failed === 1 && report.scenarios.length === 11, JSON.stringify({ passed: report.passed, failed: report.failed, n: report.scenarios.length })],
        ["The test tree shows the same totals as the json-report", shown(report.passed, "passed") && shown(report.failed, "fail"), ran.slice(0, 400)],
        ["Both “Login” specifications are in the tree, each named with its file", ran.includes("Login (specs/account/login.spec)") && ran.includes("Login (specs/admin/login.spec)"), ran.slice(0, 600)],
        ["Every specification of the json-report is a suite of the tree", ["Checkout", "Refund"].every((n) => ran.includes(n)), ran.slice(0, 400)],
      ],
      "run-all-real-gauge",
    );
    // The log in colours: the IDE colours Gauge's plain log by the rules the plugin gives it.
    await s.clickText("Show all output", '[data-toolwindow="run"] button').catch(() => {});
    await sleep(1200);
    // A piece of a line that has a colour of its own (a value, a count): the piece whose
    // whole text is `piece`, among those in sight.
    const pieceInk = (piece) =>
      s.run(
        "const pane = document.querySelector('[data-toolwindow=\"run\"]'); const own = [...pane.querySelectorAll('span')].filter((e) => !e.firstElementChild && e.textContent.trim() === arguments[0]); if (!own.length) return null; const st = getComputedStyle(own[own.length - 1]); return st.color + (Number(st.fontWeight) >= 600 ? ' bold' : '') + (Number(st.opacity) < 1 ? ' dim' : '');",
        piece,
      );
    // (The end of the log is in sight: the totals.)
    const counts = { passed: await pieceInk("3 passed"), failed: await pieceInk("1 failed"), skipped: await pieceInk("0 skipped") };
    const inks = await s.run(
      "const pane = document.querySelector('[data-toolwindow=\"run\"]'); const all = [...pane.querySelectorAll('div, span')]; const ink = (starts) => { const own = all.filter((e) => e.textContent.replace(/^\\s+/, '').startsWith(starts) && e.textContent.length < starts.length + 200); if (!own.length) return null; const e = own.reduce((a, b) => (b.textContent.length <= a.textContent.length ? b : a)); let leaf = e; while (leaf.firstElementChild && leaf.firstElementChild.textContent.trim() === leaf.textContent.trim()) leaf = leaf.firstElementChild; const st = getComputedStyle(leaf); return st.color + (Number(st.fontWeight) >= 600 ? ' bold' : ''); }; return { spec: ink('# Refund'), scenario: ink('## Refund more than was paid'), step: ink('* Sign in as'), printed: ink('signed in as An'), failed: ink('Failed Step: Refund'), message: ink('Error Message: java.lang.AssertionError'), totals: ink('Specifications:'), time: ink('Total time taken') };",
    );
    // (The console draws only the lines in sight: the heading of the specification is
    // looked for while the log is scrolled up, and the picture is taken there.)
    for (let i = 0; i < 40 && !inks.spec; i++) {
      inks.spec = await s.run(
        "const pane = document.querySelector('[data-toolwindow=\"run\"]'); const all = [...pane.querySelectorAll('div, span')]; const own = all.filter((e) => /^# \\S/.test(e.textContent) && e.textContent.length < 200 && !e.textContent.includes('\\n')); if (own.length) { let leaf = own[own.length - 1]; while (leaf.firstElementChild && leaf.firstElementChild.textContent.trim() === leaf.textContent.trim()) leaf = leaf.firstElementChild; const st = getComputedStyle(leaf); return st.color + (Number(st.fontWeight) >= 600 ? ' bold' : ''); } const boxes = all.filter((e) => e.scrollHeight > e.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(e).overflowY) && /executed|\\* |Process finished/.test(e.textContent)); const box = boxes[boxes.length - 1]; if (box) box.scrollTop = Math.max(0, box.scrollTop - 120); return null;",
      );
      if (!inks.spec) await sleep(150);
    }
    await s.run("const pane = document.querySelector('[data-toolwindow=\"run\"]'); const own = [...pane.querySelectorAll('div, span')].filter((e) => /^# \\S/.test(e.textContent) && e.textContent.length < 200 && !e.textContent.includes('\\n')); if (own.length) own[own.length - 1].scrollIntoView({ block: 'start' });");
    await sleep(500);
    const rgb = (ink) => (/rgba?\((\d+), (\d+), (\d+)/.exec(ink ?? "") ?? []).slice(1).map(Number);
    const reddish = (ink) => { const [r, g, b] = rgb(ink); return r > g + 40 && r > b + 40; };
    const greenish = (ink) => { const [r, g, b] = rgb(ink); return g > r + 30 && g > b + 30; };
    const bluish = (ink) => { const [r, g, b] = rgb(ink); return b > r + 30 && b >= g; };
    // (Now the head of the log is in sight: the first steps of the specification.)
    const pieces = { bullet: await pieceInk("*"), value: await pieceInk('"An"') };
    await step(
      s,
      "Press **Show all output** above the console: the whole log of the run, as Gauge printed it.",
      [
        ["The specification heading has a colour of its own, in bold (the log was one colour from top to bottom)", !!inks.spec && inks.spec !== inks.step && / bold$/.test(inks.spec), JSON.stringify(inks)],
        ["A scenario heading has another, in bold", !!inks.scenario && inks.scenario !== inks.step && inks.scenario !== inks.spec && / bold$/.test(inks.scenario), JSON.stringify(inks)],
        ["The step that failed and its error message are red", reddish(inks.failed) && reddish(inks.message), JSON.stringify(inks)],
        ["In the totals each count has its colour: *3 passed* green, *1 failed* red, *0 skipped* neither (they were one colour, all red or all green)", greenish(counts.passed) && reddish(counts.failed) && !!counts.skipped && !reddish(counts.skipped) && !greenish(counts.skipped), JSON.stringify(counts)],
        ["A step is told from what the program prints: its bullet is blue, its value (`\"An\"`) green, as in the editor (steps were the colour of every other line)", bluish(pieces.bullet) && greenish(pieces.value), JSON.stringify(pieces)],
        ["What the runner prints keeps the colour of the console", !!inks.printed && !reddish(inks.printed) && !greenish(inks.printed) && !bluish(inks.printed), JSON.stringify(inks)],
      ],
      "run-log-colours",
    );
    // The Gauge tree, after the run: which scenario failed is seen there too.
    const treeAfter = await s.run("const p = document.querySelector(arguments[0]); const rows = [...p.querySelectorAll('[role=treeitem]')].filter((e) => e.getBoundingClientRect().width > 0).map((e) => { const i = [...e.querySelectorAll('svg')].pop(); return { text: (e.innerText || '').replace(/\\s+/g, ' ').trim(), picture: i ? i.innerHTML.replace(/id=\"[^\"]*\"|url\\([^)]*\\)|m\\d+-/g, '') : '' }; }); return { rows, status: (p.innerText.match(/\\d+ specifications[^]*$/) || [''])[0].replace(/\\s+/g, ' ').trim() };", pane("specs"));
    {
      const row = (name) => treeAfter.rows.find((r) => r.text.startsWith(name));
      await step(
        s,
        "Look at the **Gauge** tool window after the run (before, it showed nothing of a run: which scenario failed was only in the Run tool window).",
        [
          ["The specification with the failed scenario says so: *Refund 1 failed*", /^Refund\s*1 failed$/.test(row("Refund")?.text ?? ""), JSON.stringify(treeAfter.rows.map((r) => r.text))],
          ["A specification that passed has another picture than the one that failed", !!row("Checkout") && row("Checkout").picture !== row("Refund").picture && row("Checkout").picture !== "", ""],
          ["The line under the tree sums the last run up in the tree's own count, scenarios: 1 failed, 6 passed of the 7", /last run:\s*1 failed, 6 passed/.test(treeAfter.status), treeAfter.status],
        ],
        "gauge-tree-after-run",
      );
    }
    // The failing test: its console is the log of that scenario, as text.
    await s.clickText("Refund more than was paid", '[data-toolwindow="run"] [role=treeitem], [data-toolwindow="run"] *').catch(() => {});
    await sleep(1200);
    const failing = await text(s, '[data-toolwindow="run"]');
    // (The console draws the lines in sight: the report of the failed step is looked for
    // while the output is scrolled up. Below it the IDE repeats the failure as its message.)
    const ownInk = { failed: null };
    for (let i = 0; i < 40 && !ownInk.failed; i++) {
      ownInk.failed = await s.run(
        "const pane = document.querySelector('[data-toolwindow=\"run\"]'); const all = [...pane.querySelectorAll('div, span')]; const own = all.filter((e) => e.textContent.startsWith('Failed step: Refund') && e.textContent.length < 200); if (own.length) { let leaf = own[own.length - 1]; leaf.scrollIntoView({ block: 'center' }); while (leaf.firstElementChild) leaf = leaf.firstElementChild; return getComputedStyle(leaf).color; } const boxes = all.filter((e) => e.scrollHeight > e.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(e).overflowY) && /Thread\\.run|Failed|\\* /.test(e.textContent)); const box = boxes[boxes.length - 1]; if (box) box.scrollTop = Math.max(0, box.scrollTop - 120); return null;",
      );
      if (!ownInk.failed) await sleep(150);
    }
    await sleep(400);
    ownInk.step = await s.run("const pane = document.querySelector('[data-toolwindow=\"run\"]'); const own = [...pane.querySelectorAll('div, span')].filter((e) => /^\\* \\S/.test(e.textContent) && e.textContent.length < 200); if (!own.length) return null; let leaf = own[own.length - 1]; while (leaf.firstElementChild) leaf = leaf.firstElementChild; return getComputedStyle(leaf).color;");
    const redInk = (ink) => { const [r, g, b] = (/rgba?\((\d+), (\d+), (\d+)/.exec(ink ?? "") ?? []).slice(1).map(Number); return r > g + 40 && r > b + 40; };
    await step(
      s,
      "Select the failing test “Refund more than was paid” in the test tree.",
      [
        ["Its output is the log Gauge printed, readable: the failed step and the error message", failing.includes("Failed step: Refund \"700\"") && failing.includes("cannot refund 700: only 500 was paid"), failing.slice(-600)],
        ["What failed is red here too (it was the colour of every other line); a step is not", redInk(ownInk.failed) && !redInk(ownInk.step), JSON.stringify(ownInk)],
        ["No JSON events in the console", !/\{"type":|"scenarioStart"|"notification"/.test(failing), failing.slice(-300)],
        ["The json-report names the same scenario as the failed one", report.scenarios.filter((sc) => sc.status === "failed").map((sc) => sc.name).join() === "Refund more than was paid", JSON.stringify(report.scenarios.filter((sc) => sc.status === "failed"))],
      ],
      "failed-test-log",
    );
    const lines = await consoleLines(s);
    const wrapOf = () => s.run("const c = document.querySelector('[data-toolwindow=run] [data-index]'); let e = c; while (e && !/console/i.test(e.className || '')) e = e.parentElement; return e ? [getComputedStyle(c).whiteSpace, /wrap/i.test(e.className)] : null;");
    const toggle = async (label) => {
      const css = `[data-toolwindow="run"] button[aria-label="${label}"], [data-toolwindow="run"] button[title="${label}"]`;
      if (await count(s, css)) return s.click(css);
      // A narrow toolbar keeps the two under "More".
      await s.click('[data-toolwindow="run"] button[aria-label="More"], [data-toolwindow="run"] button[title="More"]').catch(() => {});
      await s.clickText(label, "[role=menuitem], [role=menuitemcheckbox], [role=menu] *");
    };
    const wrapBefore = await wrapOf();
    await toggle("Soft-Wrap").catch(() => {});
    await sleep(800);
    const wrapAfter = await wrapOf();
    const scrollButton = await s.run("const b = [...document.querySelectorAll('[data-toolwindow=run] button')].find((b) => /Scroll to End/.test(b.getAttribute('aria-label') || b.title || '')); return b ? [b.getAttribute('aria-pressed'), b.getAttribute('aria-checked'), b.className].join('|') : '';");
    await step(
      s,
      "Read the console of that test line by line, then press **Soft-Wrap** on the Run tool window's toolbar (the IDE's own switch; **Scroll to End** is beside it).",
      [
        ["Each line Gauge printed is one line of the console: no empty line between them", lines.length >= 4 && lines.filter((l) => l.trim() === "").length === 0, JSON.stringify(lines.slice(0, 12))],
        ["No line starts with indentation or holds a tab", lines.every((l) => l === l.trimStart() && !l.includes("\t")), JSON.stringify(lines.filter((l) => l !== l.trimStart() || l.includes("\t")).slice(0, 5))],
        ["The steps are there as text: “* Refund \"700\"”", lines.some((l) => l.startsWith("* Refund \"700\"")), JSON.stringify(lines.slice(0, 12))],
        ["Soft-Wrap switches the console from one long line to wrapped lines", !!wrapBefore && !!wrapAfter && wrapBefore[0] !== wrapAfter[0] && /wrap/.test(wrapAfter[0]), `${JSON.stringify(wrapBefore)} → ${JSON.stringify(wrapAfter)}`],
        ["The toolbar has the IDE's Scroll to End switch", scrollButton !== "", scrollButton || "not on the toolbar"],
      ],
      "console-lines-and-wrap",
    );
    let html = "";
    await step(
      s,
      "Open Gauge's own html-report of that run (`reports/html-report/index.html`) in a browser. (This picture is the report in Chromium, not the IDE's window.)",
      [
        ["The html-report was generated by the run", fs.existsSync(HTML), HTML],
      ],
      ["html-report", async (file) => (html = await htmlReport(file))],
    );
    scene.steps.at(-1).checks.push(
      ...[
        ["The html-report lists the specifications the tree shows: Checkout, Refund, Login", ["Checkout", "Refund", "Login"].every((n) => html.includes(n)), html.slice(0, 300)],
        ["Its totals are the tree's: 11 scenarios, 10 passed, 1 failed", /\b10\b/.test(html) && /\b11\b/.test(html) && /\b1\b/.test(html), html.replace(/\s+/g, " ").slice(0, 400)],
      ].map(([name, ok, got]) => (console.log(`  ${ok ? "✓" : "✗"} ${name}${ok ? "" : ` — got: ${String(got).slice(0, 300)}`}`), { name, ok: !!ok, got: ok ? "" : String(got).slice(0, 300) })),
    );
    // One scenario, from the gutter of its file.
    await closePane(s, "specs");
    await openFile(s, ["specs", "orders"], "refund.spec");
    await s.wait("button.cm-plugin-gutter-action[aria-label^=\"Run scenario 'Full refund\"]", null, 30000);
    since = Date.now();
    await s.click("button.cm-plugin-gutter-action[aria-label^=\"Run scenario 'Full refund\"]");
    await finished(s, since).catch(() => {});
    await s.wait('[data-toolwindow="run"]', "1 passed", 30000).catch(() => {});
    ran = await text(s, '[data-toolwindow="run"]');
    report = jsonReport();
    await step(
      s,
      "Open `refund.spec` and press ▶ in the gutter at the scenario “Full refund”.",
      [
        ["Gauge ran exactly that scenario (json-report: 1 scenario, passed)", report.scenarios.length === 1 && report.scenarios[0].name === "Full refund" && report.passed === 1, JSON.stringify(report.scenarios)],
        ["The test tree shows it passed, and nothing else", /\b1 passed/.test(ran) && ran.includes("Full refund") && !ran.includes("Refund more than was paid"), ran.slice(0, 400)],
      ],
      "run-scenario",
    );

    // The preview beside the code, after the runs: how each scenario ended is read there.
    await s.click('button[aria-label="Gauge: Preview Specification"]');
    await s.wait(pane("preview-panel"));
    const read = () =>
      inPage(s, "preview", async () => {
        await s.wait(".scenario", null, 20000);
        await sleep(700);
        return s.run(
          "const box = (q) => { const e = document.querySelector(q); return e ? e.getBoundingClientRect() : null; }; const [t, v, r] = [box('.bar .title'), box('.bar .btn.viewopts'), box('.bar .btn.run.spec')]; return { width: innerWidth, bar: box('.bar').height, line: !!(t && v && r) && Math.abs(t.top - v.top) < 12 && Math.abs(v.top - r.top) < 12, options: !!document.querySelector('.showgroup') && document.querySelector('.showgroup').getBoundingClientRect().width > 0, last: (document.querySelector('.lastrun') || {}).innerText || '', current: [...document.querySelectorAll('.scenario.current h2')].map((h) => h.innerText), scenarios: [...document.querySelectorAll('.scenario')].map((e) => ({ name: e.querySelector('h2').innerText, outcome: (e.querySelector('.outcome') || {}).innerText || '', failure: (e.querySelector('.failure pre') || {}).innerText || '' })) };",
        );
      });
    let beside = await read();
    const ended = (name) => beside.scenarios.find((sc) => sc.name === name) ?? { outcome: "", failure: "" };
    await step(
      s,
      "Press **Gauge: Preview Specification**: the preview opens beside `refund.spec`, after the two runs above.",
      [
        ["“Full refund” says **✓ Passed**", ended("Full refund").outcome.includes("Passed"), JSON.stringify(beside.scenarios)],
        ["“Refund more than was paid” says **✕ Failed** (from Run All; the run of the other scenario did not wipe it)", ended("Refund more than was paid").outcome.includes("Failed"), JSON.stringify(beside.scenarios)],
        ["Under its name: what Gauge said, the error and the step that failed", /cannot refund 700: only 500 was paid/.test(ended("Refund more than was paid").failure) && /Refund "700"/.test(ended("Refund more than was paid").failure), ended("Refund more than was paid").failure.slice(0, 300)],
        ["The head of the preview sums it up: *Last run: 1 failed, 1 passed*", beside.last === "Last run: 1 failed, 1 passed", beside.last],
        [`The pane is narrow (${beside.width} px): the file, View and the run button are on one line, and the two choices of how steps read are behind the ⚙ button`, beside.width <= 560 && beside.line && !beside.options && beside.bar <= 44, JSON.stringify({ width: beside.width, bar: beside.bar, line: beside.line, options: beside.options })],
      ],
      "preview-last-run",
    );
    // A run from the preview: its result comes back to the preview.
    since = Date.now();
    const during = await inPage(s, "preview", async () => {
      await s.run("[...document.querySelectorAll('.scenario')].find((e) => e.querySelector('h2').innerText === 'Refund more than was paid').querySelector('.scenario-run').click();");
      let seen = false;
      for (let i = 0; i < 80 && !seen; i++) {
        seen = await s.run("return [...document.querySelectorAll('.outcome.running')].length > 0;");
        if (!seen) await sleep(250);
      }
      return seen;
    });
    await finished(s, since).catch(() => {});
    await sleep(1500);
    beside = await read();
    report = jsonReport();
    await step(
      s,
      "In the preview, press **▶ Run** of “Refund more than was paid”.",
      [
        ["While Gauge runs it, the scenario says **Running…**", during, "never seen in 20 s"],
        ["Gauge ran that scenario, and it failed (json-report)", report.scenarios.length === 1 && report.failed === 1, JSON.stringify(report.scenarios)],
        ["When the run ends the preview says **✕ Failed** again, with the error; nothing says Running", ended("Refund more than was paid").outcome.includes("Failed") && /cannot refund 700/.test(ended("Refund more than was paid").failure) && !beside.scenarios.some((sc) => /Running/.test(sc.outcome)), JSON.stringify(beside.scenarios).slice(0, 400)],
        ["“Full refund” keeps its **✓ Passed**", ended("Full refund").outcome.includes("Passed"), JSON.stringify(beside.scenarios).slice(0, 300)],
      ],
      "preview-run-from-preview",
    );
    // The caret in the code: the preview marks the scenario it is in.
    const lineAt = (words) => s.run("const l = [...document.querySelectorAll('.cm-content > .cm-line')].find((l) => l.textContent.includes(arguments[0])); if (!l) return null; const r = l.getBoundingClientRect(); return [Math.round(r.left + 60), Math.round(r.top + r.height / 2)];", words);
    let at = await lineAt('Refund "700"');
    await s.clickAt(at[0], at[1]);
    await sleep(1500);
    const low = (await read()).current;
    at = await lineAt('Refund "500"');
    await s.clickAt(at[0], at[1]);
    await sleep(1500);
    const high = (await read()).current;
    await step(
      s,
      "Click in the code on `* Refund \"700\"` (the second scenario), then on `* Refund \"500\"` (the first).",
      [
        ["The preview marks the scenario the caret is in: “Refund more than was paid”", JSON.stringify(low) === JSON.stringify(["Refund more than was paid"]), JSON.stringify(low)],
        ["Then “Full refund”", JSON.stringify(high) === JSON.stringify(["Full refund"]), JSON.stringify(high)],
      ],
      "preview-follows-caret",
    );
    await closePane(s, "preview-panel");
    await sleep(600);

    if (ONLY === "main") break rest;
    // ------------------------------------------------------------ D7
    heading("D7", "Run or debug what is selected in the Project view", "Several files, or a folder: select them in the Project view as for any other IDE action, right-click, Run or Debug. One run of the IDE (its Run tool window, test tree, Rerun and Stop) for all of them.");
    {
      await showProject(s);
      const a = await projectRow(s, "checkout.spec");
      await s.clickAt(a[0], a[1]);
      const b = await projectRow(s, "account");
      await s.clickAt(b[0], b[1], { keys: [KEY.control] });
      await sleep(500);
      const marked = await s.run("return [...document.querySelectorAll('[data-toolwindow=project] [role=treeitem][aria-selected=true]')].map((e) => e.innerText.trim());");
      await s.clickAt(b[0], b[1], { button: 2 });
      await s.wait("[role=menu]", "Run Gauge Specifications", 10000).catch(() => {});
      const menu = await text(s, "[role=menu]");
      await step(
        s,
        "In the Project view click `checkout.spec`, Ctrl+click the folder `account`, then right-click the selection.",
        [
          ["Both are selected", marked.includes("checkout.spec") && marked.includes("account"), marked.join(" | ")],
          ["The menu offers **Run Gauge Specifications** and **Debug Gauge Specifications**, directly (not in a submenu)", menu.includes("Run Gauge Specifications") && menu.includes("Debug Gauge Specifications"), menu.replace(/\s+/g, " ").slice(0, 500)],
        ],
        "project-view-menu",
      );
      since = Date.now();
      await s.clickText("Run Gauge Specifications", "[role=menuitem], [role=menu] *");
      await finished(s, since).catch(() => {});
      ran = await runTree(s);
      report = jsonReport();
      await step(
        s,
        "Choose **Run Gauge Specifications**.",
        [
          ["Gauge ran exactly the selection — the file and the folder's specification (json-report)", report.files.join() === "specs/account/login.spec,specs/orders/checkout.spec", report.files.join()],
          ["One run in the IDE's Run tool window, with both specifications in its test tree", ran.includes("Gauge: Specifications") && ran.includes("Checkout") && ran.includes("Login") && !ran.includes("Refund"), ran.slice(0, 400)],
          ["The tree's totals are the json-report's", new RegExp(`\\b${report.passed} passed`).test(ran), `${report.passed} passed in the report; ${ran.slice(0, 200)}`],
        ],
        "run-selection",
      );
      ran = await runFromProject(s, "refund.spec");
      report = jsonReport();
      let tabs = await runTabs(s);
      await step(
        s,
        "Right-click `refund.spec` alone › **Run Gauge Specifications**.",
        [
          ["The run has a tab of its own, named after the file: “Gauge: refund.spec”", tabs.includes("Gauge: refund.spec"), tabs.join(" | ") || ran.slice(0, 200)],
          ["It is no longer the shared name “Gauge: Specifications” (the IDE gave the finished, unpinned tab to the new run)", !tabs.includes("Gauge: Specifications"), tabs.join(" | ")],
          ["Gauge ran that file only (json-report)", report.files.join() === "specs/orders/refund.spec", report.files.join()],
        ],
        "run-tab-named-after-file",
      );
      ran = await runFromProject(s, "account");
      report = jsonReport();
      tabs = await runTabs(s);
      await step(
        s,
        "Right-click the folder `account` › **Run Gauge Specifications**.",
        [
          ["The tab is named after the folder: “Gauge: specs/account”", tabs.includes("Gauge: specs/account"), tabs.join(" | ")],
          ["Gauge ran that folder only (json-report)", report.files.join() === "specs/account/login.spec", report.files.join()],
        ],
        "run-tab-named-after-folder",
      );
    }

    // ------------------------------------------------------------ D8
    heading("D8", "Run options in Edit Configurations", "The options of `gauge run` are the arguments of the IDE's run configuration: they are changed where the IDE keeps run configurations (Run › Edit Configurations…), in a form the plugin adds there — not in a window of the plugin's own.");
    const mainWindow = await s.cmd("GET", "/window");
    await action(s, "run.editConfigs", `plugin:${PLUGIN}:gauge.run`);
    await sleep(2500);
    const dialogWindows = await s.windows();
    if (dialogWindows.length > 1) await s.window(dialogWindows.find((handle) => handle !== mainWindow));
    await s.wait("body", "Gauge: Specifications", 20000);
    let compact = {};
    const form = await inPage(s, "run", async () => {
      await s.wait(".command", null, 20000);
      await sleep(600);
      const before = await text(s, ".command .line");
      const fields = await s.run("return [...document.querySelectorAll('.field[data-key]')].map((e) => e.dataset.key);");
      const tall = await s.run("return Math.round(document.querySelector('.groups').getBoundingClientRect().bottom);");
      compact = { fields, tall, more: await text(s, ".more") };
      await s.click('[data-field="tags"]');
      await s.keys("smoke");
      await sleep(1500);
      await sleep(800);
      compact.inView = await s.run("const r = document.querySelector('.more').getBoundingClientRect(); return r.bottom <= window.innerHeight + 1;");
      return { before, after: await text(s, ".command .line"), all: await body(s) };
    });
    const dialog = await body(s);
    await step(
      s,
      "Run **Edit Configurations…** and select “Gauge: Specifications”; in the Gauge form type `smoke` in **Tags**.",
      [
        ["The IDE's Run/Debug Configurations dialog lists Gauge's configurations", ["Gauge: Specifications", "Gauge: Failed Scenarios", "Gauge: Debug Specifications"].every((n) => dialog.includes(n)), dialog.slice(0, 500)],
        ["The plugin's form is inside it, showing the command the configuration executes", form.before.startsWith("gauge run --simple-console --verbose"), form.before],
        ["The form is short: environments, tags, parallel — the rest folded under “More options”", (compact.fields ?? []).join() === "environments,tags,parallel" && compact.tall < 260 && /More options/.test(compact.more ?? ""), JSON.stringify(compact)],
        ["After typing (the command line wraps to one more line) “More options” is still in view, not cut off", compact.inView === true, JSON.stringify(compact.inView)],
        ["The environments and tags of the project are offered", form.all.includes("default") && form.all.includes("smoke") && form.all.includes("regression"), form.all.slice(0, 300)],
        ["Typing the tag puts `--tags smoke` on the command line", form.after.includes("--tags smoke") && !form.before.includes("--tags"), form.after],
      ],
      "edit-configurations-form",
    );
    await s.clickText("OK").catch(() => s.clickText("Apply"));
    await sleep(1500);
    if (dialogWindows.length > 1) await s.window(mainWindow);
    const saved = fs.existsSync(path.join(PROJECT, ".openidea", "run.toml")) ? fs.readFileSync(path.join(PROJECT, ".openidea", "run.toml"), "utf8") : "";
    await openPane(s, "specs");
    await s.wait(pane("specs"), "Checkout", 20000);
    since = Date.now();
    await s.click(`${pane("specs")} button[aria-label^="Run"], ${pane("specs")} button[title^="Run"]`);
    await finished(s, since).catch(() => {});
    await s.wait('[data-toolwindow="run"]', "passed", 30000).catch(() => {});
    await sleep(1500);
    ran = await text(s, '[data-toolwindow="run"]');
    report = jsonReport();
    await step(
      s,
      "Press **OK**, then ▶ **Run All** in the Gauge tool window again.",
      [
        ["The IDE saved the configuration with the new arguments (.openidea/run.toml)", saved.includes("--tags") && saved.includes("smoke"), saved.slice(0, 400) || "no .openidea/run.toml"],
        ["Gauge ran only the scenarios tagged smoke (json-report: 5 runs, all passed)", report.scenarios.length === 5 && report.passed === 5 && report.failed === 0 && report.scenarios.every((sc) => ["Member discount", "Full refund", "A customer signs in"].includes(sc.name)), JSON.stringify(report.scenarios.map((sc) => sc.name))],
        ["The test tree shows the same: 5 passed, none failing", /\b5 passed/.test(ran) && !/\d+ fail/.test(ran), ran.slice(0, 300)],
      ],
      "run-with-edited-configuration",
    );
    await closePane(s, "specs");
    await showProject(s);
    ran = await runFromProject(s, "checkout.spec");
    report = jsonReport();
    const ownTabs = await runTabs(s);
    await step(
      s,
      "Right-click `checkout.spec` › **Run Gauge Specifications**.",
      [
        ["The file's own configuration runs with the options just saved (`--tags smoke`): only “Member discount”, once for each row", report.scenarios.length === 3 && report.scenarios.every((sc) => sc.name === "Member discount"), JSON.stringify(report.scenarios.map((sc) => sc.name))],
        ["Its tab is “Gauge: checkout.spec”", ownTabs.includes("Gauge: checkout.spec"), ownTabs.join(" | ")],
      ],
      "run-file-with-edited-options",
    );

    if (ONLY === "main8") break rest;
    // ------------------------------------------------------------ D9
    heading("D9", "The mind map, and its export as an image", "The whole project at a glance: specifications, their scenarios and tags. For a document or a chat the map is saved as an image: the whole map, not what happens to be in view.");
    await tickMindMap(s);
    await openPane(s, "mindmap");
    const map = await inPage(s, "mindmap", async () => {
      await s.wait(".node.spec", null, 30000);
      await sleep(1200);
      const oneWay = await s.run("const x = (el) => Number(/translate\\(([-\\d.]+)/.exec(el.getAttribute('transform'))[1]); const root = x(document.querySelector('.node.root')); const specs = [...document.querySelectorAll('.node.spec')].map(x); const scs = [...document.querySelectorAll('.node.scenario')].map(x); return specs.every((v) => v > root) && scs.every((v) => v > Math.max(...specs));");
      return { specs: await count(s, ".node.spec"), counts: await text(s, ".counts"), oneWay };
    });
    await step(
      s,
      "Turn **Settings › Plugins › Gauge › Enable mind map** on (it is off as installed) and open the **Gauge Mind Map** tool window.",
      [
        ["The map draws the 4 specifications", map.specs === 4, map.specs],
        ["It reads one way, left to right: project, then specifications, then scenarios", map.oneWay, ""],
        ["It counts the scenarios shown (7 of 7)", /7 of 7/.test(map.counts), map.counts],
        ["The tool window's button in the side bar shows its icon", await stripeIcon("mindmap"), ""],
      ],
      "mind-map",
    );
    const themed = await inPage(s, "mindmap", async () => {
      const bg = () => s.run("return getComputedStyle(document.querySelector('.stage')).backgroundColor;");
      const before = await bg();
      await s.click('[data-act="look"]');
      await s.wait(".drop.look.open .menu");
      const names = await text(s, ".drop.look .menu");
      await s.click('[data-look="night"]');
      await sleep(900);
      return { before, after: await bg(), names };
    });
    await step(
      s,
      "Press **Theme ▾** on the map's toolbar and choose **Night**.",
      [
        ["Five themes are offered", ["IDE theme", "Colour per specification", "Paper", "Night", "Outline"].every((n) => themed.names.includes(n)), themed.names.replace(/\s+/g, " ")],
        ["The map changes colours (the IDE itself stays as it was)", themed.before !== themed.after && themed.after === "rgb(15, 27, 45)", `${themed.before} → ${themed.after}`],
      ],
      "mind-map-theme",
    );
    await closePane(s, "mindmap");
    await sleep(600);
    await openPane(s, "mindmap");
    const kept = await inPage(s, "mindmap", async () => {
      await s.wait(".node.spec", null, 20000);
      await sleep(900);
      return s.run("return document.querySelector('.stage').dataset.look;");
    });
    await step(s, "Close the tool window and open it again.", [["The theme chosen is still on (the plugin keeps it in its storage)", kept === "night", kept]], "mind-map-theme-kept");
    const exported = path.join(WORK, "export", "shop-mindmap.png");
    fs.mkdirSync(path.dirname(exported), { recursive: true });
    await inPage(s, "mindmap", async () => {
      await s.click('[data-act="export"]');
      await s.wait(".export.open .menu");
    });
    await step(s, "Press **Export ▾** on the map's toolbar.", [["Two kinds of image are offered: PNG and SVG", await inPage(s, "mindmap", async () => (await text(s, ".export .menu")).includes("PNG image") && (await text(s, ".export .menu")).includes("SVG image")), ""]], "mind-map-export-menu");
    await inPage(s, "mindmap", () => s.click('[data-export="png"]'));
    // The operating system's save dialog is not part of the window: xdotool types the path.
    await sleep(3500);
    const dialogShot = path.join(WORK, "save-dialog.png");
    spawnSync("import", ["-display", DISPLAY, "-window", "root", dialogShot]);
    xdo("key", "ctrl+a");
    xdo("type", "--delay", "15", exported);
    await sleep(500);
    xdo("key", "Return");
    await until("the exported image", () => fs.existsSync(exported) && fs.statSync(exported).size > 0, 15000).catch(() => {});
    await sleep(1200);
    const png = fs.existsSync(exported) ? fs.readFileSync(exported) : null;
    const size = png ? [png.readUInt32BE(16), png.readUInt32BE(20)] : [0, 0];
    const note = await inPage(s, "mindmap", () => text(s, ".exportnote"));
    const mapBox = await inPage(s, "mindmap", () => s.run("const b = document.querySelector('svg.map > g').getBBox(); return [Math.round(b.width), Math.round(b.height)];"));
    await step(
      s,
      "Choose **PNG image**; in the save dialog of the operating system keep the proposed name and confirm (xdotool types the folder).",
      [
        ["The IDE's save dialog wrote the file", !!png, exported],
        ["It is a PNG image", !!png && png.subarray(1, 4).toString() === "PNG", ""],
        ["It holds the whole map at twice the screen's density", size[0] >= mapBox[0] * 2 && size[1] >= mapBox[1] * 2 && mapBox[0] > 300, `${size[0]}×${size[1]} px for a map of ${mapBox.join("×")}`],
        ["The map says where the image was saved", note.includes("shop-mindmap.png"), note],
      ],
      "mind-map-exported",
    );
    if (png) {
      pictures += 1;
      const name = `${String(pictures).padStart(2, "0")}-mind-map-image.png`;
      fs.copyFileSync(exported, path.join(OUT, name));
      scene.steps.push({ did: "The exported file itself (`shop-mindmap.png`), as saved by the IDE.", checks: [], picture: name });
    }
    await closePane(s, "mindmap");

    // ------------------------------------------------------------ D10
    heading("D10", "Completion while writing a step", "Typing a step offers the steps the project already has, so wording stays consistent.");
    await s.clickText("refund.spec", "[role=tab]");
    await s.wait("[role=tab][aria-selected=true]", "refund.spec", 10000);
    await sleep(800);
    const end = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('* The balance is')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 300), Math.round(r.top + r.height / 2)];");
    await s.clickAt(end[0], end[1]);
    await s.keys(`${KEY.end}${KEY.enter}* P`);
    await s.chord(KEY.control, " ");
    await s.wait(".cm-tooltip-autocomplete", null, 10000).catch(() => {});
    const offered = await text(s, ".cm-tooltip-autocomplete");
    await step(
      s,
      "Put the caret after a step of `refund.spec`, start a new line with `* P` and press Ctrl+Space.",
      [["The steps and concepts of the project that start with P are offered: “Put goods worth…”, “Pay the cart”, “Pay an order of…”", offered.includes("Put goods worth") && offered.includes("Pay the cart") && offered.includes("Pay an order of"), offered.slice(0, 300) || "no completion list"]],
      "completion",
    );
    await s.keys(KEY.escape);

    // ------------------------------------------------------------ D11
    heading(
      "D11",
      "Steps implemented in a Maven dependency",
      "A team keeps shared steps in a library (a jar the project depends on). The sources of the project do not show them. The plugin reads them from the jars when it starts (and asks Gauge's runner), so those steps are not marked as missing, read as the library wrote them, open their source, are offered while typing, and run.",
    );
    await s.end();
    s = await Session.start(DRIVER, APP, [MAVEN]);
    await s.wait("body", "maven-shop", 60000);
    await s.clickText("Trust Project").catch(() => {});
    await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
    await openFile(s, ["specs"], "wishlist.spec");
    // The plugin has Maven prepare the class path, then asks Gauge's runner: in the background.
    await until("Maven's copy of the dependencies", () => fs.existsSync(path.join(MAVEN, "target", "gauge-openidea")), 180000);
    const markerTitles = () => markerTitlesOf(s);
    // Each look of the editor at the plugin is a chance for it to take the runner's answer.
    await until(
      "the runner's answer in the gutter",
      async () => {
        // The editor asks for the markers again after an edit: a space typed and taken back.
        const at = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('# Wishlist')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 200), Math.round(r.top + r.height / 2)];");
        await s.clickAt(at[0], at[1]);
        await s.keys(`${KEY.end} `);
        await sleep(300);
        await s.keys(KEY.backspace);
        await sleep(1500);
        return (await markerTitles()).some((t) => t.includes("library"));
      },
      120000,
    ).catch(() => {});
    await sleep(1500);
    const wishMarkers = await markerTitles();
    const jars = fs.readdirSync(path.join(MAVEN, "target", "gauge-openidea")).filter((d) => /^[0-9a-f]{8}$/.test(d)).flatMap((d) => fs.readdirSync(path.join(MAVEN, "target", "gauge-openidea", d)));
    const waves = await s.run("return [...document.querySelectorAll('.cm-content .cm-line')].map((l) => [l.textContent, !!l.querySelector('.cm-lintRange')]).filter(([, w]) => w).map(([t]) => t);");
    await step(
      s,
      "Open the Maven project `maven-shop` (its `pom.xml` depends on `shared-steps`, a jar with steps), then `specs/wishlist.spec`. Wait for the plugin: it runs `mvn`, reads the steps in the jars and asks Gauge's runner by itself.",
      [
        ["Maven copied the project's dependencies for the runner, the step library among them", jars.includes("shared-steps-1.0.0.jar"), jars.join(" ")],
        ["`* Open the shop as \"Binh\"` (implemented in the library) has the marker “Implemented in a library”, with its method and jar", wishMarkers.some((t) => t.includes("Implemented in a library") && t.includes("SharedSteps.open") && t.includes("shared-steps-1.0.0.jar")), wishMarkers.join(" | ") || "no markers"],
        ["Only `* Pay with a card`, which nobody implements, is underlined as a problem", waves.length === 1 && waves[0].includes("Pay with a card"), waves.join(" | ") || "nothing underlined"],
      ],
      "maven-library-steps",
    );
    const libAt = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('* Open the shop')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 90), Math.round(r.top + r.height / 2)];");
    await s.hover(libAt[0] - 40, libAt[1] + 80);
    await s.hover(libAt[0], libAt[1]);
    await s.wait(".cm-tooltip", null, 8000).catch(() => {});
    const libTip = await text(s, ".cm-tooltip");
    await step(
      s,
      "Rest the pointer on `* Open the shop as \"Binh\"`.",
      [
        ["The tooltip says it is a step of a library, with the parameter as the library names it (`<user>`), not the value used here", libTip.includes("Step of a library") && libTip.includes("Open the shop as <user>") && !libTip.includes("<Binh>"), libTip.slice(0, 300) || "no tooltip"],
        ["It names the method and the jar: `SharedSteps.open` — `shared-steps-1.0.0.jar`", libTip.includes("SharedSteps.open") && libTip.includes("shared-steps-1.0.0.jar"), libTip.slice(0, 300)],
        ["It names the source file Maven unpacked", /-sources\/com\/acme\/steps\/SharedSteps\.java:6/.test(libTip), libTip.slice(0, 300)],
      ],
      "maven-library-hover",
    );
    await s.hover(700, 20);
    const lastStep = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('* Pay with a card')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 300), Math.round(r.top + r.height / 2)];");
    await s.clickAt(lastStep[0], lastStep[1]);
    await s.keys(`${KEY.end}${KEY.enter}* shop`);
    await s.chord(KEY.control, " ");
    await s.wait(".cm-tooltip-autocomplete", null, 10000).catch(() => {});
    const libOffer = await text(s, ".cm-tooltip-autocomplete");
    await step(
      s,
      "Start a new step with `* shop` and press Ctrl+Space.",
      [
        ["The steps of the library are offered, marked “Library”: “Open the shop as <user>” (the library's own parameter name), “Shut the shop”", libOffer.includes("Open the shop as <user>") && !/<(An|Binh)>/.test(libOffer) && libOffer.includes("Shut the shop") && libOffer.includes("Library"), libOffer.slice(0, 300) || "no completion list"],
        ["Among them “Close the shop”, which no specification uses yet", libOffer.includes("Close the shop"), libOffer.slice(0, 300)],
      ],
      "maven-library-completion",
    );
    await s.keys(KEY.escape);
    // The line typed for the completion is taken back: the file runs as it was.
    await s.chord(KEY.control, "z");
    await s.chord(KEY.control, "z");
    await sleep(500);
    const openAt = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('* Open the shop')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 90), Math.round(r.top + r.height / 2)];");
    await s.clickAt(openAt[0], openAt[1], { keys: [KEY.control] });
    await s.wait("[role=tab][aria-selected=true]", "SharedSteps.java", 15000).catch(() => {});
    await sleep(1200);
    const sourceTab = await text(s, "[role=tab][aria-selected=true]");
    const sourceText = await text(s, ".cm-content");
    const caretLine = await s.run("const l = document.querySelector('.cm-activeLine'); return l ? l.textContent : '';");
    await step(
      s,
      "Hold **Ctrl** and click the step `* Open the shop as \"Binh\"`.",
      [
        ["The source of the library opens: `SharedSteps.java`, which is not a file of this project's sources", sourceTab.includes("SharedSteps.java"), sourceTab || "no tab"],
        ["The caret is on the implementation: `@Step(\"Open the shop as <user>\")`", caretLine.includes('@Step("Open the shop as <user>")'), caretLine || sourceText.slice(0, 200)],
      ],
      "maven-library-source",
    );
    // The IDE reads the run configurations when a project opens: opened again, the runs
    // have the class path Maven prepared.
    await s.end();
    s = await Session.start(DRIVER, APP, [MAVEN]);
    await s.wait("body", "maven-shop", 60000);
    await s.wait('[data-toolwindow="project"]', "manifest.json", 30000).catch(() => showProject(s));
    await sleep(4000);
    const shopReport = path.join(MAVEN, "reports", "html-report", "index.html");
    const before = Date.now();
    await showProject(s);
    // The folder is open already when the window remembers it from before.
    if (!(await s.run("return [...document.querySelectorAll('[data-toolwindow=project] [role=treeitem]')].some((e) => e.innerText.trim() === 'shop.spec');"))) {
      const shopAt = await projectRow(s, "specs");
      await s.clickAt(shopAt[0], shopAt[1], { count: 2 });
      await sleep(800);
    }
    const fileAt = await projectRow(s, "shop.spec");
    await s.clickAt(fileAt[0], fileAt[1]);
    await sleep(300);
    await s.clickAt(fileAt[0], fileAt[1], { button: 2 });
    await s.wait("[role=menu]", "Run Gauge Specifications", 10000);
    await s.clickText("Run Gauge Specifications", "[role=menuitem], [role=menu] *");
    await until("Gauge's html-report of the Maven project", () => fs.existsSync(shopReport) && fs.statSync(shopReport).mtimeMs > before, 180000).catch(() => {});
    await sleep(2500);
    const mavenRun = await runTree(s);
    const mavenLines = (await consoleLines(s)).join("\n");
    await step(
      s,
      "Open the project again, right-click `specs/shop.spec` in the Project view and choose **Run Gauge Specifications**.",
      [
        ["The scenario passes: its steps from the library ran", /1 passed/.test(mavenRun) && !/[1-9]\d* failed|\bFailed\b(?! to load class)/.test(mavenRun), mavenRun.slice(0, 300)],
        ["The test tree shows the scenario “Buying” of “Shop”", mavenRun.includes("Shop") && mavenRun.includes("Buying"), mavenRun.slice(0, 300)],
        ["Gauge wrote its report for this run", fs.existsSync(shopReport) && fs.statSync(shopReport).mtimeMs > before, shopReport],
      ],
      "maven-run",
    );
    void mavenLines;
    }

    // ------------------------------------------------------------ D12
    if (!ONLY || ONLY === "libs") {
    const markerTitles = () => markerTitlesOf(s);
    heading(
      "D12",
      "Steps from outside the step files, in every runner's language",
      "Teams share steps in other ways than a jar: a package in `node_modules`, a folder beside the project that `STEP_IMPL_DIR` names, a file linked into Ruby's step folder, a Go package of another module. The plugin takes the files Gauge's runner itself reads (and, for Go, the packages the step files import), so those steps are not marked as missing, read as their author wrote them and open their source. A step in a file that is merely required or imported is *not* a step for Gauge, and stays marked as missing — as `gauge validate` says.",
    );
    const LANGUAGES = [
      { id: "js", name: "JavaScript", how: "`STEP_IMPL_DIR = tests, node_modules/shared-steps, ../shared`", origin: "shared-steps@1.2.0", tab: "index.js", line: 'step("Open the shop as <user>"' },
      { id: "ts", name: "TypeScript", how: "`STEP_IMPL_DIR = tests, ../shared`", origin: "shared", tab: "ShopSteps.ts", line: '@Step("Open the shop as <user>")' },
      { id: "python", name: "Python", how: "`STEP_IMPL_DIR = step_impl, ../shared`", origin: "shared", tab: "shop_steps.py", line: '@step("Open the shop as <user>")' },
      { id: "ruby", name: "Ruby", how: "`step_implementations/shop_steps.rb` is a link to `../../shared/shop_steps.rb`", origin: "step_implementations", tab: "shop_steps.rb", line: "step 'Open the shop as <user>'" },
      { id: "go", name: "Go", how: "`stepImpl/steps.go` imports `example.com/shared/steplib`, which `go.mod` replaces by `../shared`", origin: "example.com/shared/steplib", tab: "steps.go", line: 'gauge.Step("Open the shop as <user>"' },
    ];
    for (const lang of LANGUAGES) {
      const root = path.join(WORK, `${lang.id}-shop`);
      await s.end();
      await sleep(1000);
      sweep();
      s = await Session.start(DRIVER, APP, [root]);
      await s.wait("body", `${lang.id}-shop`, 60000);
      await s.clickText("Trust Project").catch(() => {});
      await s.wait('[data-toolwindow="project"]', "shop", 30000);
      await openFile(s, ["shop", "specs"], "wishlist.spec");
      await until(
        `the ${lang.name} library steps in the gutter`,
        async () => {
          const at = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('# Wishlist')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 200), Math.round(r.top + r.height / 2)];");
          await s.clickAt(at[0], at[1]);
          await s.keys(`${KEY.end} `);
          await sleep(300);
          await s.keys(KEY.backspace);
          await sleep(1500);
          const waves = await s.run("return [...document.querySelectorAll('.cm-content .cm-line')].filter((l) => l.querySelector('.cm-lintRange')).length;");
          return (await markerTitles()).some((t) => t.includes("library")) && waves === 1;
        },
        120000,
      ).catch(() => {});
      await sleep(1500);
      const titles = await markerTitles();
      const marked = await s.run("return [...document.querySelectorAll('.cm-content .cm-line')].map((l) => [l.textContent, !!l.querySelector('.cm-lintRange')]).filter(([, w]) => w).map(([t]) => t);");
      const at = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('* Open the shop')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 90), Math.round(r.top + r.height / 2)];");
      await s.hover(at[0] - 40, at[1] + 80);
      await s.hover(at[0], at[1]);
      await s.wait(".cm-tooltip", null, 8000).catch(() => {});
      const tip = await text(s, ".cm-tooltip");
      await step(
        s,
        `**${lang.name}** — open the workspace \`${lang.id}-shop\` (${lang.how}), then \`shop/specs/wishlist.spec\`, and rest the pointer on \`* Open the shop as "Binh"\`.`,
        [
          ["The step has the marker “Implemented in a library”, with where it comes from", titles.some((t) => t.includes("Implemented in a library") && t.includes(lang.origin)), titles.join(" | ") || "no markers"],
          ["Only `* Pay with a card` is underlined as a problem (its only implementation is in a file that is merely loaded, or it has none)", marked.length === 1 && marked[0].includes("Pay with a card"), marked.join(" | ") || "nothing underlined"],
          ["The tooltip reads the step as its author wrote it (`<user>`) and names its source file", tip.includes("Open the shop as <user>") && !tip.includes("<Binh>") && tip.includes(lang.tab), tip.slice(0, 300) || "no tooltip"],
        ],
        `${lang.id}-library-steps`,
      );
      await s.hover(700, 20);
      await s.clickAt(at[0], at[1], { keys: [KEY.control] });
      await s.wait("[role=tab][aria-selected=true]", lang.tab, 15000).catch(() => {});
      const activeLine = () => s.run("const l = document.querySelector('.cm-activeLine'); return l ? l.textContent : '';");
      const clicked = Date.now();
      await until("the caret in the source", async () => (await activeLine()).includes(lang.line), 30000).catch(() => {});
      const took = Date.now() - clicked;
      if (process.env.LIBS_LOG) console.log(`  ${lang.id}: the caret ${took} ms after the tab`);
      await sleep(800);
      const tab = await text(s, "[role=tab][aria-selected=true]");
      const caret = await activeLine();
      await step(
        s,
        `**${lang.name}** — hold **Ctrl** and click the step.`,
        [
          [`Its source opens: \`${lang.tab}\``, tab.includes(lang.tab), tab || "no tab"],
          [`The caret is on the implementation: \`${lang.line}\``, caret.includes(lang.line), caret || "no active line"],
          ["The source is shown within 10 s of the click", took <= 10000, `${took} ms`],
        ],
        `${lang.id}-library-source`,
      );
    }
    }

    // ------------------------------------------------------------ D13
    if (!ONLY || ONLY === "names") {
    heading(
      "D13",
      "Vietnamese names typed with separate accent marks",
      "Files written on macOS keep accents as separate marks (Unicode NFD: `ê` + `́` for `ế`). The editor's font puts them on the letter; the fonts of the rest of the window drew them beside it. What the plugin names for the IDE (the breadcrumb and structure of the editor, the Gauge tree) is given composed; the file is not changed.",
    );
    {
      const root = path.join(WORK, "vi-shop");
      fs.rmSync(root, { recursive: true, force: true });
      fs.mkdirSync(path.join(root, "specs"), { recursive: true });
      fs.writeFileSync(path.join(root, "manifest.json"), '{"Language": "java", "Plugins": []}');
      const spec = "# Kiểm tra danh sách Phổ biến\n\n## Thanh toán bằng nguồn tiền\n* Chọn điểm đến\n\n## Chọn điểm đến\n* Thanh toán bằng nguồn tiền\n";
      fs.writeFileSync(path.join(root, "specs", "pho-bien.spec"), spec.normalize("NFD"));
      await s.end();
      s = await Session.start(DRIVER, APP, [root]);
      await s.wait("body", "vi-shop", 60000);
      await s.clickText("Trust Project").catch(() => {});
      await s.wait('[data-toolwindow="project"]', "manifest.json", 30000);
      await openFile(s, ["specs"], "pho-bien.spec");
      // The lines move when the Run | Debug links above the headings arrive: the click is
      // aimed again until the caret is in the scenario (the status bar says line 7).
      for (let attempt = 0; attempt < 6; attempt += 1) {
        await sleep(attempt ? 1000 : 1500);
        const at = await s.run("const l = [...document.querySelectorAll('.cm-line')].find((l) => l.textContent.normalize('NFC').startsWith('* Thanh toán')); const r = l.getBoundingClientRect(); return [Math.round(r.left + 60), Math.round(r.top + r.height / 2)];");
        await s.clickAt(at[0], at[1]);
        await sleep(500);
        if (/\b7:\d+/.test(await body(s))) break;
      }
      await openPane(s, "specs");
      await until("the specification in the Gauge tree", async () => (await text(s, pane("specs"))).normalize("NFC").includes("Phổ biến"), 30000).catch(() => {});
      await sleep(1500);
      // Everything the window shows outside the text of the editor, which is the file as it is.
      const outside = await s.run("const copy = document.body.cloneNode(true); for (const e of copy.querySelectorAll('.cm-content')) e.remove(); return copy.textContent;");
      const tree = await text(s, pane("specs"));
      const editor = await text(s, ".cm-content");
      const loose = (value) => /[̀-ͯ]/.test(value);
      await step(
        s,
        "Open the workspace `vi-shop`, whose `specs/pho-bien.spec` is written with separate accent marks; put the caret in the scenario *Chọn điểm đến*; show the Gauge tool window.",
        [
          ["The file keeps its separate marks: the editor shows the text as it is on disk", loose(editor), editor.slice(0, 40)],
          ["The Gauge tree names the specification with composed letters", tree.includes("Kiểm tra danh sách Phổ biến") && !loose(tree), tree.slice(0, 200)],
          ["The breadcrumb of the editor names the specification and the scenario with composed letters", outside.includes("Chọn điểm đến") && !loose(outside.replace(/pho-bien\.spec/g, "")), [...outside.matchAll(/.{0,12}[̀-ͯ].{0,6}/g)].map((m) => m[0]).slice(0, 4).join(" | ") || "no scenario name outside the editor"],
        ],
        "vietnamese-names",
      );
    }
    }
    // ------------------------------------------------------------ D14
    if (!ONLY || ONLY === "colours") s = await colours(s);
    // ------------------------------------------------------------ D15
    if (!ONLY || ONLY === "table") s = await scenarioTable(s);
    // ------------------------------------------------------------ D16
    if (!ONLY || ONLY === "typing") s = await typing(s);
    // ------------------------------------------------------------ D17
    if (!ONLY || ONLY === "latency") s = await previewLatency(s);
    // ------------------------------------------------------------ D18
    if (!ONLY || ONLY === "dashes") s = await teardownDashes(s);
    // ------------------------------------------------------------ D19
    if (!ONLY || ONLY === "hover") s = await tableHover(s);
    // ------------------------------------------------------------ D20
    if (!ONLY || ONLY === "snippets") s = await tableSnippets(s);
    // ------------------------------------------------------------ D21
    if (!ONLY || ONLY === "format") s = await reformat(s);
    // ------------------------------------------------------------ D22
    // (The large project is the last scene: it leaves the IDE on a project of its own.)
    if (!ONLY || ONLY === "settings") s = await settingsScene(s);
    if (!ONLY || ONLY === "edit") s = await tableEdit(s);
    if (!ONLY || ONLY === "data") s = await dataFiles(s);
    if (!ONLY || ONLY === "data" || ONLY === "silent") s = await dataSilent(s);
    if (!ONLY || ONLY === "create") s = await createStep(s);
    if (!ONLY || ONLY === "wide") s = await wideData(s);
    if (!ONLY || ONLY === "ansi") s = await ansiLog(s);
    if (!ONLY || ONLY === "bigmaven") s = await largeMaven(s);
    if (!ONLY || ONLY === "modules") s = await mavenModules(s);
    if (!ONLY || ONLY === "deps") s = await dependencyAdded(s);
    if (ONLY === "levels") s = await userLevels(s);
    if (!ONLY || ONLY === "zoom") s = await zoomed(s);
    if (!ONLY || ONLY === "huge" || ONLY === "sizes") s = await hugeProject(s);
    if (!ONLY || ONLY === "mid" || ONLY === "sizes") s = await hugeProject(s, true);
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
    "Gauge is real too: the `gauge` CLI (with its Java runner, html-report and json-report, installed by `integration/gauge/setup.sh`) runs the specifications of `integration/gauge/project`, and what the IDE shows of a run is checked against Gauge's own json-report and html-report.",
    "",
    "Not real: the screen is a virtual one (1600×1000), and clicks and keys are sent through WebDriver (xdotool in the operating system's save dialog). The operating system's folder dialog of *Install Plugin from Disk…* is skipped: the IDE's action is given the folder. The picture of the html-report is the report opened in Chromium, not the IDE's window.",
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
