// The form of a Gauge run configuration (Run › Edit Configurations…) as a user meets it:
// what they want to do, what they click, what they see. The page is the real one and the
// answers are the plugin's real code (examples/bridge.rs); the IDE's dialog around it is
// played by tools/visual/lib.js (it keeps the configuration the form patches), not OpenIDEA.
// The same form inside OpenIDEA's own dialog is pictured by integration/desktop/run.js.
//
//   cargo build --example bridge && node tools/visual/options.js
const fs = require("fs");
const path = require("path");
const { chromium } = require("playwright");
const { openPage, ROOT } = require("./lib");

const OUT = path.join(ROOT, "docs", "run-options");
const PROJECT = path.join(__dirname, "shop");

(async () => {
  fs.rmSync(OUT, { recursive: true, force: true });
  fs.mkdirSync(OUT, { recursive: true });
  const browser = await chromium.launch();
  const steps = [];
  const checks = [];
  const check = (name, ok, detail = "") => {
    checks.push({ name, ok: !!ok, detail });
    console.log(`  ${ok ? "✓" : "✗"} ${name}${detail ? ` — ${detail}` : ""}`);
  };

  const BASE = ["run", "--simple-console", "--verbose", "--hide-suggestion"];
  const config = (id, args) => ({ id: `plugin:sj96.gauge:${id}`, name: id, kind: "plugin", typeId: "run-config", command: "gauge", args, cwd: null, env: {}, params: {}, detected: true, template: false });
  // The form inside the Edit Configurations dialog is about this large.
  const { page, effects, errors } = await openPage(browser, { view: "run-config", project: PROJECT, width: 980, height: 620, config: config("gauge.run", BASE) });
  const shot = async (name, does, sees) => {
    await page.waitForTimeout(450);
    await page.screenshot({ path: path.join(OUT, `${name}.png`) });
    steps.push({ name, does, sees });
  };
  const command = () => page.locator(".command .line").innerText();
  const args = () => page.evaluate(() => window.__config.args.join(" "));
  const HEAD = "gauge run --simple-console --verbose --hide-suggestion";

  await page.waitForSelector(".groups");
  check("Opens on the configuration's arguments", (await command()) === HEAD && effects.filter((e) => e.patch).length === 0, await command());
  const firstOpen = await page.evaluate(() => ({ fields: [...document.querySelectorAll(".field[data-key]")].map((el) => el.dataset.key), tall: Math.round(document.querySelector(".groups").getBoundingClientRect().bottom), asked: window.__height ?? 0 }));
  check("Short: three options and “More options”, in under 240 px", firstOpen.fields.join() === "environments,tags,parallel" && firstOpen.tall < 240 && (await page.locator(".more").innerText()).includes("More options"), JSON.stringify(firstOpen));
  await shot("1-first-open", "Opens Run › Edit Configurations… and selects “Gauge: Specifications”.", "The command the configuration executes, and the three options most runs need: environments, tags, parallel. The rest is folded under “More options”. Nothing is changed by opening it.");

  // Scenario A: writing a data-driven scenario, wants each try to be quick.
  await page.click('[data-act="more"]');
  await page.fill('[data-field="tableRows"]', "1-3");
  await page.fill('[data-field="tags"]', "!slow");
  await page.waitForTimeout(600);
  check("Typing keeps the focus and updates the command", (await command()) === `${HEAD} --tags '!slow' --table-rows 1-3`, await command());
  check("The IDE's configuration gets the arguments", (await args()) === "run --simple-console --verbose --hide-suggestion --tags !slow --table-rows 1-3", await args());
  await shot("2-rows-and-tags", "Opens “More options”, types rows 1-3, and tags !slow.", "The command line follows; the configuration the IDE keeps has the same arguments (it saves them on OK/Apply).");

  // Scenario B: the smoke suite on staging, as fast as the machine allows.
  await page.fill('[data-field="tableRows"]', "");
  await page.fill('[data-field="tags"]', "");
  await page.click('[data-env="staging"]');
  await page.click('[data-env="ci"]');
  await page.click('.field[data-key="tags"] .chip:has-text("smoke")');
  await page.click('[data-field="parallel"]');
  await page.fill('[data-field="streams"]', "4");
  await page.click('[data-field="strategy"][data-value="eager"]');
  await page.fill('[data-field="retries"]', "2");
  await page.fill('[data-field="retryOnlyTags"]', "email");
  await page.waitForTimeout(600);
  const smoke = `${HEAD} --env staging,ci --tags smoke --parallel -n 4 --strategy=eager --max-retries-count 2 --retry-only email`;
  check("Environments in click order, parallel, retries", (await command()) === smoke, await command());
  check("…and the configuration has them", `gauge ${await args()}` === smoke, await args());
  await shot("3-smoke-staging-parallel", "Clicks staging then ci, the tag chip smoke, Run in parallel, 4 streams, eager, 2 runs for scenarios tagged email.", "Environments are numbered in the order they apply; the parallel fields light up; one command line sums it up.");

  // A mistake is said before the run, and the IDE is told: it keeps OK and Run off.
  await page.fill('[data-field="tableRows"]', "1..3");
  await page.fill('[data-field="group"]', "9");
  await page.waitForTimeout(600);
  const blocked = await page.evaluate(() => Object.keys(window.__errors));
  check("Mistakes are explained and left out of the command", (await page.locator(".field.bad").count()) === 2 && !(await command()).includes("1..3"), await command());
  check("The IDE is told what is wrong", blocked.includes("tableRows") && blocked.includes("group"), blocked.join(","));
  await shot("4-mistakes-explained", "Types rows “1..3” and group 9 of 4 streams.", "Each field says what is wrong; the wrong values are not put on the command line, and the dialog cannot be confirmed with them.");
  await page.fill('[data-field="tableRows"]', "");
  await page.fill('[data-field="group"]', "");
  await page.waitForTimeout(600);
  check("Fixed: nothing blocks the dialog", (await page.evaluate(() => Object.keys(window.__errors).length)) === 0);

  await page.click('[data-field="sort"][data-value="random"]');
  await page.fill('[data-field="randomSeed"]', "42");
  await page.fill('[data-field="arguments"]', "--fail-safe=false '--my flag'");
  await page.waitForTimeout(600);
  check("Random order shows the seed field; other arguments are kept as typed", (await command()).endsWith("--sort=random --random-seed 42 --fail-safe=false '--my flag'"), await command());
  await shot("5-random-order-more-arguments", "Order random with seed 42, and something the form has no field for.", "The seed field appears only for random order; what is typed in “More arguments” goes on the command line as typed.");

  // The user picks another configuration in the list: the form shows that one.
  await page.evaluate((c) => window.__setConfig(c), config("gauge.parallel", [...BASE, "--env", "ci", "--parallel", "-n", "2", "--color"]));
  await page.waitForTimeout(700);
  const parallel = await page.evaluate(() => ({ on: document.querySelector('[data-field="parallel"]').checked, n: document.querySelector('[data-field="streams"]').value, more: document.querySelector('[data-field="arguments"]').value, env: document.querySelector('[data-env="ci"]').classList.contains("on") }));
  check("Another configuration: its arguments become the fields", parallel.on && parallel.n === "2" && parallel.env && parallel.more === "--color", JSON.stringify(parallel));
  await shot("6-another-configuration", "Selects “Gauge: Specifications in Parallel” in the list.", "The form reads that configuration: parallel on, 2 streams, environment ci; a flag it has no field for stays in “More arguments”.");

  await page.evaluate((c) => window.__setConfig(c), config("gauge.failed", ["run", "--failed", "--simple-console", "--verbose"]));
  await page.waitForTimeout(700);
  check("Rerun failed has nothing to choose, and says why", (await page.locator(".fixed").innerText()).includes("no other option") && (await page.locator(".groups").count()) === 0);
  await shot("7-failed-has-no-options", "Selects “Gauge: Failed Scenarios”.", "No fields: Gauge takes no other option with --failed, and the form says so.");

  const dark = await openPage(browser, { view: "run-config", project: PROJECT, width: 620, height: 900, theme: "dark", config: config("gauge.run", [...BASE, "--tags", "smoke"]) });
  await dark.page.waitForSelector(".groups");
  await dark.page.waitForTimeout(400);
  await dark.page.screenshot({ path: path.join(OUT, "8-narrow-dark.png") });
  steps.push({ name: "8-narrow-dark", does: "A narrow dialog (620 px), dark scheme.", sees: "One option per line still; “More options” opens by itself only when the configuration uses one of them (here it does not)." });
  check("No script errors", errors.length + dark.errors.length === 0, [...errors, ...dark.errors].join("; "));
  await dark.page.context().close();
  await page.context().close();

  await browser.close();
  const passed = checks.filter((c) => c.ok).length;
  const lines = [
    "# Run options in Edit Configurations — the user's path, step by step",
    "",
    "The form is the plugin's real page and every answer (arguments read into fields, fields made",
    "into arguments) comes from the plugin's real code through `examples/bridge.rs`. It is shown in a",
    "plain browser window of about the size it has in the dialog — **not inside OpenIDEA**; the IDE's",
    "dialog is played by the test (it keeps the configuration the form patches). The same form in",
    "OpenIDEA's own dialog: `docs/desktop-ide/`.",
    "",
    "Regenerate: `cargo build --example bridge && node tools/visual/options.js`.",
    "",
    "| # | The user… | …and sees |",
    "|---|---|---|",
    ...steps.map((s) => `| [${s.name}](${s.name}.png) | ${s.does} | ${s.sees} |`),
    "",
    `## Checks: ${passed}/${checks.length}`,
    "",
    ...checks.map((c) => `- ${c.ok ? "✓" : "✗"} ${c.name}${c.detail ? ` — \`${c.detail}\`` : ""}`),
    "",
  ];
  fs.writeFileSync(path.join(OUT, "README.md"), lines.join("\n"));
  console.log(`\n${passed}/${checks.length} checks passed → docs/run-options/README.md`);
  process.exit(passed === checks.length ? 0 : 1);
})();
