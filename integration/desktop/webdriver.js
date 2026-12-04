// A small W3C WebDriver client: enough to drive OpenIDEA's own window through
// `tauri-driver` (which starts the app and WebKitWebDriver) and to take its pictures.
const fs = require("fs");

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";

class Session {
  constructor(base, id) {
    this.base = base;
    this.id = id;
    /** Where the frame being worked in sits in the window: added to pointer positions. */
    this.offset = [0, 0];
  }

  static async start(base, application, args = []) {
    const body = { capabilities: { alwaysMatch: { browserName: "wry", "tauri:options": { application, args } } } };
    const reply = await call("POST", `${base}/session`, body);
    return new Session(base, reply.sessionId);
  }

  cmd(method, path, body) {
    return call(method, `${this.base}/session/${this.id}${path}`, body);
  }

  /** Runs a function body in the page; `arguments` are the values given. */
  run(script, ...args) {
    return this.cmd("POST", "/execute/sync", { script, args });
  }

  async find(css) {
    const found = await this.cmd("POST", "/elements", { using: "css selector", value: css });
    return found.map((e) => e[ELEMENT]);
  }

  /** Waits until the page has an element for the selector (and, when given, with the text). */
  async wait(css, text, ms = 15000) {
    const started = Date.now();
    for (;;) {
      const ok = await this.run(
        "const [css, text] = arguments; return [...document.querySelectorAll(css)].some((e) => !text || (e.innerText || e.textContent || '').includes(text));",
        css,
        text ?? null,
      );
      if (ok) return;
      if (Date.now() - started > ms) throw new Error(`no ${css}${text ? ` with "${text}"` : ""} after ${ms} ms`);
      await sleep(150);
    }
  }

  /** Clicks the first element for the selector whose text has `text`: a real pointer click at its centre. */
  async click(css, text, { button = 0, count = 1 } = {}) {
    await this.wait(css, text);
    const at = await this.run(
      "const [css, text] = arguments; const e = [...document.querySelectorAll(css)].find((e) => !text || (e.innerText || e.textContent || '').includes(text)); e.scrollIntoView({ block: 'nearest', inline: 'nearest' }); const r = e.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];",
      css,
      text ?? null,
    );
    await this.clickAt(at[0], at[1], { button, count });
  }

  /** Clicks the element whose own text is exactly `text` (the last one: dialogs come after the page). */
  async clickText(text, css = "button, [role=tab], [role=menuitem], [role=option], [role=treeitem], a") {
    const started = Date.now();
    for (;;) {
      const at = await this.run(
        "const [css, text] = arguments; const all = [...document.querySelectorAll(css)].filter((e) => (e.innerText || e.textContent || '').trim() === text && e.getBoundingClientRect().width > 0); const e = all[all.length - 1]; if (!e) return null; e.scrollIntoView({ block: 'nearest', inline: 'nearest' }); const r = e.getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)];",
        css,
        text,
      );
      if (at) return this.clickAt(at[0], at[1]);
      if (Date.now() - started > 15000) throw new Error(`nothing to click with the text "${text}"`);
      await sleep(150);
    }
  }

  async clickAt(x, y, { button = 0, count = 1, keys = [] } = {}) {
    const actions = [{ type: "pointerMove", duration: 0, x: Math.round(x + this.offset[0]), y: Math.round(y + this.offset[1]) }];
    for (let i = 0; i < count; i += 1) actions.push({ type: "pointerDown", button }, { type: "pointerUp", button });
    const pause = { type: "pause", duration: 60 };
    // Keys held while clicking (Ctrl+click): pressed before the pointer moves, released after.
    const held = [...keys.map((value) => ({ type: "keyDown", value })), ...actions.map(() => pause), ...keys.map((value) => ({ type: "keyUp", value }))];
    const pointer = [...keys.map(() => pause), ...actions, ...keys.map(() => pause)];
    const sources = [{ type: "pointer", id: "mouse", parameters: { pointerType: "mouse" }, actions: pointer }];
    if (keys.length) sources.unshift({ type: "key", id: "keyboard", actions: held });
    await this.cmd("POST", "/actions", { actions: sources });
  }

  async hover(x, y) {
    await this.cmd("POST", "/actions", { actions: [{ type: "pointer", id: "mouse", parameters: { pointerType: "mouse" }, actions: [{ type: "pointerMove", duration: 100, x, y }] }] });
  }

  /** Types keys; WebDriver's own codes ( Enter,  Control…) pass through. */
  async keys(text) {
    const actions = [];
    // WebKit's driver presses the key a character sits on and leaves Shift to the caller.
    const shifted = { "*": "8", "<": ",", ">": ".", '"': "'", ":": ";", "#": "3", "|": "\\", "_": "-" };
    for (const key of text) {
      const base = shifted[key] ?? (/^[A-Z]$/.test(key) ? key.toLowerCase() : null);
      if (base) actions.push({ type: "keyDown", value: "\uE008" }, { type: "keyDown", value: base }, { type: "keyUp", value: base }, { type: "keyUp", value: "\uE008" });
      else actions.push({ type: "keyDown", value: key }, { type: "keyUp", value: key });
    }
    await this.cmd("POST", "/actions", { actions: [{ type: "key", id: "keyboard", actions }] });
  }

  /** A chord: every key held, then released in reverse. */
  async chord(...keys) {
    const actions = [...keys.map((value) => ({ type: "keyDown", value })), ...keys.reverse().map((value) => ({ type: "keyUp", value }))];
    await this.cmd("POST", "/actions", { actions: [{ type: "key", id: "keyboard", actions }] });
  }

  async frame(element) {
    await this.cmd("POST", "/frame", { id: element == null ? null : { [ELEMENT]: element } });
  }

  async shot(file) {
    const png = await this.cmd("GET", "/screenshot");
    fs.writeFileSync(file, Buffer.from(png, "base64"));
  }

  async windows() {
    return this.cmd("GET", "/window/handles");
  }

  async window(handle) {
    await this.cmd("POST", "/window", { handle });
  }

  async end() {
    await this.cmd("DELETE", "").catch(() => {});
  }
}

async function call(method, url, body) {
  const reply = await fetch(url, { method, headers: { "content-type": "application/json" }, body: body === undefined ? undefined : JSON.stringify(body) });
  const json = await reply.json().catch(() => ({}));
  if (!reply.ok || json.value?.error) throw new Error(`${method} ${url.replace(/.*\/session\/[^/]*/, "")}: ${json.value?.message ?? reply.status}`);
  return json.value;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const KEY = { end: "\uE010", enter: "", escape: "", control: "", shift: "", alt: "", meta: "", tab: "", down: "", up: "", space: "", backspace: "", f: (n) => String.fromCharCode(0xe030 + n) };

module.exports = { Session, sleep, KEY };
