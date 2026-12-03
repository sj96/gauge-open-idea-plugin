// Screenshots of every state of the data-driven row UI, to review what the user sees.
//   node tools/visual/capture.js <out-dir>
const { chromium, openPage, ROOT, path, fs } = require("./lib.js");
const SHOP = path.join(ROOT, "tools/visual/shop");
const out = path.resolve(process.argv[2] ?? path.join(ROOT, "docs/ux/row-data/before"));
fs.mkdirSync(out, { recursive: true });

const sizes = { panel: { view: "preview-panel", width: 440, height: 760 }, tab: { view: "preview", width: 900, height: 600 } };
const tryDo = async (f) => { try { await f(); } catch (e) { console.log("  (skipped: " + String(e).split("\n")[0] + ")"); } };

(async () => {
  const browser = await chromium.launch();
  for (const [name, size] of Object.entries(sizes)) {
    let v = await openPage(browser, { ...size, project: SHOP, editor: "specs/orders/checkout.spec" });
    const p = v.page;
    const shot = (n) => p.screenshot({ path: path.join(out, `${name}-${n}.png`) });
    await p.waitForSelector(".scenario");
    await shot("1-open");
    await tryDo(async () => { await p.keyboard.press("ArrowRight"); await p.keyboard.press("ArrowRight"); await p.keyboard.press("ArrowRight"); await p.keyboard.press("ArrowRight"); });
    await shot("2-row5-empty-value");
    await tryDo(() => p.locator(".scroll").evaluate((el) => el.scrollTo(0, 420)));
    await shot("3-scrolled-steps");
    await tryDo(() => p.locator(".step .value").first().hover({ timeout: 2000 }));
    await shot("4-hover-value");
    await tryDo(() => p.locator(".scroll").evaluate((el) => el.scrollTo(0, 0)));
    await tryDo(() => p.locator(".data input").first().fill("gold", { timeout: 2000 }));
    await shot("5-filter");
    await tryDo(() => p.locator(".rowbar .btn.step").last().click({ timeout: 2000 }));
    await shot("5b-filter-next");
    await tryDo(() => p.locator(".data input").first().fill("", { timeout: 2000 }));
    await tryDo(() => p.keyboard.press("End"));
    await shot("6-last-row");
    await v.close();
    v = await openPage(browser, { ...size, project: SHOP, editor: "specs/orders/discount.spec" });
    await v.page.waitForSelector(".scenario");
    await v.page.screenshot({ path: path.join(out, `${name}-7-scenario-table.png`) });
    await v.close();
  }
  await browser.close();
  console.log("→ " + out);
})();
