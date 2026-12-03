// What the plugin answers the IDE's editor for the files of the sample project, drawn in a
// stand-in for the editor (tools/visual/editor.html) at a work-screen size.
//   cargo build --example bridge && node tools/visual/features.js [out-dir]
const { chromium } = require("playwright");
const { spawnSync } = require("child_process");
const path = require("path");
const fs = require("fs");
const ROOT = path.resolve(__dirname, "../..");
const SHOP = path.join(ROOT, "tools/visual/shop");
const out = path.resolve(process.argv[2] ?? path.join(ROOT, "docs/editor"));
fs.mkdirSync(out, { recursive: true });

const ask = (features) => {
  const run = spawnSync(path.join(ROOT, "target/debug/examples/bridge"), [SHOP, "en"], { input: JSON.stringify({ features }) + "\n", encoding: "utf8" });
  return JSON.parse(run.stdout.trim().split("\n").pop());
};
const shots = [
  { name: "1-spec-light", file: "specs/orders/checkout.spec", theme: "light", what: "colours, gutter, lenses, problems, structure — Light scheme" },
  { name: "2-spec-dark", file: "specs/orders/checkout.spec", theme: "dark", what: "the same — Islands Dark scheme" },
  { name: "3-completion", file: "specs/orders/checkout.spec", theme: "light", what: "completion after '* ' on a new step line", type: [6, "* "], caret: [7, 2] },
  { name: "4-completion-param", file: "specs/orders/checkout.spec", theme: "light", what: "completion inside <…> : the columns of the data table", type: [6, "* Gửi hoá đơn cho <"], caret: [7, 19] },
  { name: "5-hover-concept", file: "specs/orders/checkout.spec", theme: "light", what: "hover on a concept step", hover: [12, 20] },
  { name: "6-hover-table-file", file: "specs/orders/checkout.spec", theme: "light", what: "hover on table: customers.csv", hover: [3, 10] },
  { name: "7-concept-file", file: "specs/concepts/shop.cpt", theme: "light", what: "a concept file" },
  { name: "8-discount-dark", file: "specs/orders/discount.spec", theme: "dark", what: "a scenario with its own data table — Islands Dark" },
];
(async () => {
  const browser = await chromium.launch();
  const summary = [];
  for (const s of shots) {
    let text = fs.readFileSync(path.join(SHOP, s.file), "utf8");
    if (s.type) { const lines = text.split("\n"); lines.splice(s.type[0] + 1, 0, s.type[1]); text = lines.join("\n"); }
    const data = ask({ file: s.file, text, complete: s.caret, hover: s.hover });
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2 });
    const page = await context.newPage();
    await page.goto("file://" + path.join(__dirname, "editor.html"));
    await page.evaluate(([d, o]) => window.__show(d, o), [data, { ...s, file: path.basename(s.file) }]);
    await page.screenshot({ path: path.join(out, s.name + ".png") });
    await context.close();
    summary.push({ name: s.name, kinds: [...new Set(data.tokens.map((t) => t[2]))].sort(), completion: data.completion?.length ?? null, hover: Boolean(data.hover), problems: data.problems.length });
  }
  // Outside the text: the tool window, the test tree, quick fixes, Run Anything, formatting.
  const input = JSON.parse(fs.readFileSync(path.join(__dirname, "panels-input.json"), "utf8"));
  const run = spawnSync(path.join(ROOT, "target/debug/examples/bridge"), [SHOP, "en"], {
    input: JSON.stringify(input.req) + "\n" + JSON.stringify({ panels: { file: "specs/orders/untidy.spec", text: input.messy, fix: [0, 0] } }) + "\n",
    encoding: "utf8",
  });
  const [a, b] = run.stdout.trim().split("\n").map((l) => JSON.parse(l));
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2 });
  const page = await context.newPage();
  await page.goto("file://" + path.join(__dirname, "panels.html"));
  await page.evaluate(([a, b, input]) => window.__show(a, b, input), [a, b, input]);
  await page.screenshot({ path: path.join(out, "9-tool-windows.png") });
  await context.close();
  summary.push({ name: "9-tool-windows", tree: a.tree.items?.length, events: a.events.length, fixes: a.fixes.length, anything: a.anything.length, format: b.format });
  await browser.close();
  fs.writeFileSync(path.join(out, "summary.json"), JSON.stringify(summary, null, 1));
  console.log(JSON.stringify(summary));
})();
