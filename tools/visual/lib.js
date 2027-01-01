// Runs the plugin's pages in Chromium against the plugin's real code (examples/bridge.rs),
// in place of the IDE. See tools/visual/README.md.
const { chromium } = require("playwright");
const { spawn } = require("child_process");
const path = require("path");
const fs = require("fs");
const readline = require("readline");

const ROOT = path.resolve(__dirname, "../..");

function startBridge(project, locale) {
  const child = spawn(path.join(ROOT, "target/debug/examples/bridge"), [project, locale], { stdio: ["pipe", "pipe", "inherit"] });
  const lines = readline.createInterface({ input: child.stdout });
  const waiting = [];
  lines.on("line", (line) => waiting.shift()?.(JSON.parse(line)));
  return {
    ask: (request) => new Promise((resolve) => { waiting.push(resolve); child.stdin.write(JSON.stringify(request) + "\n"); }),
    stop: () => child.kill(),
  };
}

/** A page of the plugin (`preview` or `mindmap`) with the IDE's side played by the bridge. */
async function openPage(browser, { view, project, editor, locale = "en", theme = "light", width, height, frame, config }) {
  const bridge = startBridge(project, locale);
  const effects = []; // what the plugin asked the IDE to do: open a file, start a run
  const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 2 });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  let text = null; // the unsaved text of the document, when the "user" typed
  await page.exposeFunction("__toPlugin", async (message) => {
    const reply = await bridge.ask({ view, editor, text, message });
    if (reply.error) effects.push({ error: reply.error });
    for (const c of reply.code ?? []) effects.push({ code: c.replace("/project/", "") });
    for (const o of reply.opened) effects.push({ open: `${o.path.replace("/project/", "")}:${o.line + 1}` });
    for (const r of reply.runs) effects.push({ run: `gauge run ${r.args.join(" ")}`, ...(r.name ? { tab: r.name } : {}) });
    return reply.messages;
  });
  // What the page handed the IDE: a file to save, the arguments of a run configuration.
  const files = {}; // name → what was saved under it
  await page.exposeFunction("__saved", (name, base64) => {
    files[name] = Buffer.from(base64, "base64");
    effects.push({ saved: name, bytes: files[name].length });
  });
  await page.exposeFunction("__patched", (patch) => effects.push({ patch }));
  await page.addInitScript(([theme, config]) => {
    document.addEventListener("DOMContentLoaded", () => (document.documentElement.dataset.theme = theme));
    const listeners = [];
    const changes = [];
    window.openidea = {
      postMessage: (m) => window.__toPlugin(m).then((replies) => replies.forEach((r) => listeners.forEach((l) => l(r)))),
      onMessage: (f) => listeners.push(f),
      document: { onChange: (f) => changes.push(f) },
      // The IDE's save dialog: the user accepts the proposed name.
      saveFile: async ({ name, data }) => {
        const blob = data instanceof Blob ? data : new Blob([data]);
        const bytes = new Uint8Array(await blob.arrayBuffer());
        let binary = "";
        for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
        await window.__saved(name, btoa(binary));
        return "/saved/" + name;
      },
    };
    if (config) {
      // The IDE's Edit Configurations dialog: it keeps the configuration the form edits.
      const watchers = [];
      window.__config = config;
      window.__errors = {};
      window.openidea.runConfig = {
        get: async () => structuredClone(window.__config),
        patch: async (patch) => {
          window.__config = { ...window.__config, ...patch };
          await window.__patched(patch);
          return structuredClone(window.__config);
        },
        setErrors: async (errors) => void (window.__errors = errors),
        setHeight: async () => {},
        onChange: (f) => watchers.push(f),
      };
      // The user chose another configuration in the list, or typed in the IDE's own fields.
      window.__setConfig = (next) => ((window.__config = next), watchers.forEach((f) => f(structuredClone(next))));
    }
    window.__documentChanged = () => changes.forEach((f) => f({}));
    window.__fromPlugin = (m) => listeners.forEach((l) => l(m));
  }, [theme, config ?? null]);
  // The preview tool window (`preview-panel`) and the preview tab are the same page.
  const url = "file://" + path.join(ROOT, "web", view === "run-config" ? "run" : view.replace("-panel", ""), "index.html");
  // On a work screen: the page inside a stand-in for the IDE window (tools/visual/frame.html).
  let inner = page;
  if (frame) {
    const query = new URLSearchParams({ ...frame, page: url, project: path.basename(project), file: path.basename(editor ?? "") });
    await page.goto("file://" + path.join(__dirname, "frame.html") + "?" + query);
    if (editor) {
      // The colours of the code are the plugin's own answer to the editor.
      const { spawnSync } = require("child_process");
      const run = spawnSync(path.join(ROOT, "target/debug/examples/bridge"), [project, locale], { input: JSON.stringify({ features: { file: editor } }) + "\n", encoding: "utf8" });
      const answer = JSON.parse(run.stdout.trim().split("\n").pop());
      await page.evaluate(([code, tokens]) => window.__code(code, tokens), [answer.text, answer.tokens]);
    }
    inner = page.frames().find((f) => f.url() === url) ?? (await page.waitForEvent("framenavigated", (f) => f.url() === url));
  } else await page.goto(url);
  const changed = () => page.evaluate(() => window.__fromPlugin('{"op":"changed"}'));
  return {
    page, inner, effects, errors, files,
    /** The user typed in the text editor beside the preview. */
    type: async (newText) => { text = newText; await page.evaluate(() => window.__documentChanged()); },
    /** The user gave another editor the focus: the plugin tells the tool window (EditorFocused). */
    focus: async (file) => { editor = file; text = null; await changed(); },
    /** The user typed in the focused editor: the plugin tells the tool window (DocumentChanged). */
    typeInCode: async (newText) => { text = newText; await changed(); },
    /** A run printed this (the IDE hands the plugin what Gauge prints): the plugin tells the pages. */
    ran: async (output) => {
      const reply = await bridge.ask({ view, editor, text, output });
      for (const m of reply.messages) await page.evaluate((m) => window.__fromPlugin(m), m);
    },
    /** The caret moved in the code beside the preview (line from 0). */
    caret: async (line) => {
      const reply = await bridge.ask({ view, editor, text, caret: { path: `/project/${editor}`, line, col: 0, settled: true } });
      for (const m of reply.messages) await page.evaluate((m) => window.__fromPlugin(m), m);
    },
    close: async () => { await context.close(); bridge.stop(); },
  };
}

module.exports = { chromium, openPage, ROOT, fs, path };
