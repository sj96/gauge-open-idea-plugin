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
async function openPage(browser, { view, project, editor, locale = "en", theme = "light", width, height, frame }) {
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
    for (const r of reply.runs) effects.push({ run: `gauge run ${r.args.join(" ")}` });
    return reply.messages;
  });
  await page.addInitScript((theme) => {
    document.addEventListener("DOMContentLoaded", () => (document.documentElement.dataset.theme = theme));
    const listeners = [];
    const changes = [];
    window.openidea = {
      postMessage: (m) => window.__toPlugin(m).then((replies) => replies.forEach((r) => listeners.forEach((l) => l(r)))),
      onMessage: (f) => listeners.push(f),
      document: { onChange: (f) => changes.push(f) },
    };
    window.__documentChanged = () => changes.forEach((f) => f({}));
    window.__fromPlugin = (m) => listeners.forEach((l) => l(m));
  }, theme);
  // The preview tool window (`preview-panel`) and the preview tab are the same page.
  const url = "file://" + path.join(ROOT, "web", view === "run-options" ? "run" : view.replace("-panel", ""), "index.html");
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
    page, inner, effects, errors,
    /** The user typed in the text editor beside the preview. */
    type: async (newText) => { text = newText; await page.evaluate(() => window.__documentChanged()); },
    /** The user gave another editor the focus: the plugin tells the tool window (EditorFocused). */
    focus: async (file) => { editor = file; text = null; await changed(); },
    /** The user typed in the focused editor: the plugin tells the tool window (DocumentChanged). */
    typeInCode: async (newText) => { text = newText; await changed(); },
    close: async () => { await context.close(); bridge.stop(); },
  };
}

module.exports = { chromium, openPage, ROOT, fs, path };
