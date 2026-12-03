// The plugin's pages at the size and place they have on a work screen (1440×900): beside
// the code, alone in a tab, below the code. The IDE around them is a stand-in (frame.html).
//   node tools/visual/desktop.js [out-dir]
const { chromium, openPage, ROOT, path, fs } = require("./lib.js");
const SHOP = path.join(ROOT, "tools/visual/shop");
const out = path.resolve(process.argv[2] ?? path.join(ROOT, "docs/desktop"));
for (const f of fs.existsSync(out) ? fs.readdirSync(out) : []) if (f.endsWith(".png")) fs.rmSync(path.join(out, f));
fs.mkdirSync(out, { recursive: true });
const SCREEN = { width: 1440, height: 900 };
const beside = { side: "right", size: "50%", title: "Gauge Preview", where: "code + Gauge Preview tool window", button: "▣ Gauge: Preview Specification" };
const tab = { side: "tab", size: "100%", title: "checkout.spec — Gauge Preview", where: "Open With › Gauge Preview (own tab)" };
const below = { side: "bottom", size: "45%", title: "Gauge Mind Map", where: "code + Gauge Mind Map tool window" };

(async () => {
  const browser = await chromium.launch();
  const open = async (view, editor, frame) => {
    const v = await openPage(browser, { view, project: SHOP, editor, ...SCREEN, frame });
    const shot = (name) => v.page.screenshot({ path: path.join(out, name + ".png") });
    return { v, f: v.inner, shot };
  };

  let { v, f, shot } = await open("preview-panel", "specs/orders/checkout.spec", beside);
  await f.waitForSelector(".scenario");
  await shot("1-beside-code-open");
  for (let i = 0; i < 4; i++) await f.locator('.rowbar button[title^="Next row"]').click();
  await shot("2-beside-code-row5");
  await f.locator(".scroll").evaluate((el) => el.scrollTo(0, 430));
  await shot("3-beside-code-steps");
  await f.locator(".scroll").evaluate((el) => el.scrollTo(0, 0));
  await f.locator(".data .filter").fill("gold");
  await f.locator('.rowbar button[title^="Next row"]').click();
  await shot("4-beside-code-filter");
  await v.close();

  ({ v, f, shot } = await open("preview-panel", "specs/orders/discount.spec", beside));
  await f.waitForSelector(".scenario");
  await f.locator(".scenario").first().locator("table.pick tbody tr").nth(1).click();
  await shot("5-beside-code-scenario-table");
  await v.close();

  ({ v, f, shot } = await open("preview", "specs/orders/checkout.spec", tab));
  await f.waitForSelector(".scenario");
  for (let i = 0; i < 4; i++) await f.locator('.rowbar button[title^="Next row"]').click();
  await shot("6-own-tab-row5");
  await f.locator(".scroll").evaluate((el) => el.scrollTo(0, 430));
  await shot("7-own-tab-steps");
  await v.close();

  ({ v, f, shot } = await open("mindmap", "specs/orders/checkout.spec", below));
  await f.waitForSelector(".node.spec");
  await shot("8-mindmap-below-code");
  await f.locator(".tagbar .tag", { hasText: "smoke" }).click();
  await shot("9-mindmap-tag-smoke");
  await v.close();

  await browser.close();
  console.log("→ " + out);
})();
