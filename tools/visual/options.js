// The run options as a user meets them: what they want to do, what they click, what they
// see. The page is the real one, the answers are the plugin's real code (examples/bridge.rs);
// the frame around it is a stand-in for the IDE, not OpenIDEA.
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

  // The tool window at the bottom of a 1440×900 work screen is about this large.
  const { page, effects, errors } = await openPage(browser, { view: "run-options", project: PROJECT, width: 1440, height: 420 });
  const shot = async (name, does, sees) => {
    await page.waitForTimeout(450);
    await page.screenshot({ path: path.join(OUT, `${name}.png`) });
    steps.push({ name, does, sees });
  };
  const command = () => page.locator(".command .line").innerText();
  const lastRun = () => effects.filter((e) => e.run).pop()?.run;

  await page.waitForSelector(".groups");
  check("First open: one profile, plain command", (await command()) === "gauge run" && (await page.locator(".tab[data-profile]").count()) === 1, await command());
  await shot("1-first-open", "Opens Gauge Run Options (Tools menu or the ⚙ button of the preview).", "One profile “Default”, every option with its gauge flag, and the command it makes: plain `gauge run`.");

  // Scenario A: writing a data-driven scenario, wants each try to be quick.
  await page.click('[data-act="new"]');
  await page.keyboard.type("Local, rows 1-3");
  await page.fill('[data-field="tableRows"]', "1-3");
  await page.fill('[data-field="tags"]', "!slow");
  await page.click('[data-field="verbose"]');
  await page.waitForTimeout(500);
  check("Typing keeps the focus and updates the command", (await command()) === "gauge run --tags '!slow' --table-rows 1-3 --verbose", await command());
  await shot("2-fast-local-profile", "＋ → names it “Local, rows 1-3”, types rows 1-3, tags !slow, ticks “Report every step”.", "The command line follows each keystroke; the new profile is the one in use (green dot).");

  // Scenario B: the smoke suite on staging, as fast as the machine allows.
  await page.click('[data-act="new"]');
  await page.keyboard.type("Smoke on staging");
  await page.click('[data-env="staging"]');
  await page.click('[data-env="ci"]');
  await page.click('.field[data-key="tags"] .chip:has-text("smoke")');
  await page.click('[data-field="parallel"]');
  await page.fill('[data-field="streams"]', "4");
  await page.click('[data-field="strategy"][data-value="eager"]');
  await page.fill('[data-field="retries"]', "2");
  await page.fill('[data-field="retryOnlyTags"]', "email");
  await page.waitForTimeout(500);
  const smoke = "gauge run --env staging,ci --tags smoke --parallel -n 4 --strategy=eager --max-retries-count 2 --retry-only email";
  check("Environments in click order, parallel, retries", (await command()) === smoke, await command());
  await shot("3-smoke-staging-parallel", "＋ “Smoke on staging”: clicks staging then ci, the tag chip smoke, Run in parallel, 4 streams, eager, 2 runs for scenarios tagged email.", "Environments are numbered in the order they apply; the parallel fields light up; one command line sums it up.");

  await page.click('[data-act="run"]');
  await page.waitForTimeout(300);
  check("Run all uses the profile", lastRun() === smoke, lastRun());

  // A mistake is said before the run, not by Gauge after it.
  await page.fill('[data-field="tableRows"]', "1..3");
  await page.fill('[data-field="group"]', "9");
  await page.waitForTimeout(500);
  check("Mistakes are explained and left out of the command", (await page.locator(".field.bad").count()) === 2 && !(await command()).includes("1..3"), await command());
  await shot("4-mistakes-explained", "Types rows “1..3” and group 9 of 4 streams.", "Each field says what is wrong; the wrong values are not put on the command line.");
  await page.fill('[data-field="tableRows"]', "");
  await page.fill('[data-field="group"]', "");

  // Switching is one click; the other profile is as it was left.
  await page.click('.tab:has-text("Local, rows 1-3")');
  await page.waitForTimeout(500);
  check("Switching profile is one click", (await command()) === "gauge run --tags '!slow' --table-rows 1-3 --verbose", await command());
  await page.click('[data-field="sort"][data-value="random"]');
  await page.fill('[data-field="randomSeed"]', "42");
  await page.waitForTimeout(500);
  check("Random order shows the seed field", (await command()).endsWith("--sort=random --random-seed 42 --verbose"), await command());
  await shot("5-switch-back-random-order", "Clicks “Local, rows 1-3”, then order random with seed 42.", "The profile is as it was left; the seed field appears only for random order.");

  await page.click('[data-act="delete"]');
  await shot("6-delete-asks", "Clicks Delete.", "The button asks once more, naming the profile; Keep cancels.");
  await page.click('.profile .btn:has-text("Keep")');

  const dark = await openPage(browser, { view: "run-options", project: PROJECT, width: 760, height: 900, theme: "dark" });
  await dark.page.waitForSelector(".groups");
  await dark.page.waitForTimeout(400);
  await dark.page.screenshot({ path: path.join(OUT, "7-narrow-dark.png") });
  steps.push({ name: "7-narrow-dark", does: "Docks the tool window at the side (760 px), dark scheme.", sees: "The groups stack in two columns; nothing is cut off. (A new plugin process: profiles are per project in the IDE's storage, empty here.)" });
  check("No script errors", errors.length + dark.errors.length === 0, [...errors, ...dark.errors].join("; "));
  await dark.page.context().close();

  // The profile reaches the runs started elsewhere: the preview of a specification.
  await page.context().close();
  const preview = await openPage(browser, { view: "preview", project: PROJECT, editor: "specs/orders/checkout.spec", width: 1100, height: 520 });
  await preview.page.waitForSelector(".bar");
  check("Preview without saved profiles names Default", (await preview.page.locator('[data-act="options"]').innerText()).includes("Default"));
  await preview.page.screenshot({ path: path.join(OUT, "8-preview-names-profile.png") });
  steps.push({ name: "8-preview-names-profile", does: "Looks at the preview of a specification.", sees: "The ⚙ button names the profile its ▶ buttons use (hover shows the arguments); a click opens the run options." });
  await preview.page.context().close();

  await browser.close();
  const passed = checks.filter((c) => c.ok).length;
  const lines = [
    "# Run options — the user's path, step by step",
    "",
    "The page is the plugin's real page and every answer (profiles kept, command line, runs started)",
    "comes from the plugin's real code through `examples/bridge.rs`. It is shown in a plain browser",
    "window of the size of a bottom tool window on a 1440×900 screen — **not inside OpenIDEA**.",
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
