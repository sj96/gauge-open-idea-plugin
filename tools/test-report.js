// Runs every test suite and writes one file to read: docs/TEST-REPORT.md.
//
//   node tools/test-report.js            every suite
//   node tools/test-report.js --quick    without the integration and desktop suites (they need
//                                        OpenIDEA built: about 20 minutes each the first time)
//
// The report says what ran, what passed, what failed with the failure's own words, and
// what changed since the report before it (tests added, removed, fixed or broken).
// docs/test-report.json keeps the results for that comparison.
const fs = require("fs");
const path = require("path");
const { spawnSync } = require("child_process");

const ROOT = path.join(__dirname, "..");
const REPORT = path.join(ROOT, "docs", "TEST-REPORT.md");
const DATA = path.join(ROOT, "docs", "test-report.json");
const quick = process.argv.includes("--quick");

// No suite runs without an end: one that is not done after its minutes is stopped (the
// whole group of its processes) and reported as failed. `REPORT_LIMIT_MIN` changes the
// minutes of every suite.
const LIMIT_MIN = Number(process.env.REPORT_LIMIT_MIN ?? 0);
const sh = (command, cwd = ROOT, minutes = 10) => {
  const started = Date.now();
  const limit = LIMIT_MIN || minutes;
  const run = spawnSync("timeout", ["--kill-after=20", `${limit}m`, "bash", "-c", command], { cwd, encoding: "utf8", maxBuffer: 1 << 28 });
  const late = run.status === 124 || run.status === 137 ? `\nTIMED OUT: stopped after ${limit} minutes\n` : "";
  return { text: `${run.stdout ?? ""}\n${run.stderr ?? ""}${late}`, code: run.status, seconds: Math.round((Date.now() - started) / 1000) };
};
const git = (args) => sh(`git ${args}`).text.trim();

/** `the_gutter_button_runs_the_scenario_under_it` → "The gutter button runs the scenario under it". */
const sentence = (name) => {
  const words = name.replace(/_/g, " ").trim();
  return words.charAt(0).toUpperCase() + words.slice(1);
};

/** The tests of a `cargo test` run, grouped by test binary or module, with why each failed. */
const cargoTests = (text, groupOf) => {
  const tests = [];
  let binary = "";
  const reasons = new Map();
  const lines = text.split("\n");
  lines.forEach((line, i) => {
    const running = line.match(/Running (?:unittests )?(\S+)/);
    if (running) binary = path.basename(running[1]).replace(/\.rs$/, "");
    const test = line.match(/^test (\S+) \.\.\. (ok|FAILED|ignored)/);
    if (test) tests.push({ group: groupOf(test[1], binary), name: test[1].split("::").pop(), id: `${binary}::${test[1]}`, ok: test[2] === "ok", skipped: test[2] === "ignored" });
    const failed = line.match(/^---- (\S+) stdout ----/);
    if (failed) {
      const body = [];
      for (let j = i + 1; j < lines.length && !/^---- |^failures:|^stack backtrace/.test(lines[j]); j += 1) if (lines[j].trim()) body.push(lines[j]);
      reasons.set(failed[1], body.join("\n").slice(0, 1500));
    }
  });
  for (const t of tests) if (!t.ok && !t.skipped) t.reason = reasons.get(t.id.split("::").slice(1).join("::")) ?? "";
  return tests;
};

/** The checks of a visual harness: scenario headings, then ✓ / ✗ lines. */
const visualChecks = (text, suite) => {
  const tests = [];
  let group = suite;
  for (const line of text.split("\n")) {
    const check = line.match(/^\s+([✓✗]) (.*)$/);
    if (check) {
      const [name, detail] = check[2].split(" — ");
      tests.push({ group, name, id: `${suite}::${group}::${name}`, ok: check[1] === "✓", reason: check[1] === "✗" ? (detail ?? "") : "" });
    } else if (/^\S/.test(line) && !/checks passed|^node:|^\s*$/.test(line)) group = line.trim();
  }
  return tests;
};

const suites = [];
const add = (id, title, what, run, parse) => {
  process.stdout.write(`${title}… `);
  const result = run();
  const tests = parse(result.text);
  const failed = tests.filter((t) => !t.ok && !t.skipped).length;
  // A suite that did not get as far as its tests has failed too.
  const broken = tests.length === 0 || (result.code !== 0 && failed === 0);
  suites.push({ id, title, what, tests, seconds: result.seconds, broken, tail: broken ? result.text.trim().split("\n").slice(-25).join("\n") : "" });
  console.log(broken ? "DID NOT RUN" : `${tests.length - failed}/${tests.length}`);
};

console.log("Building the plugin and the bridge…");
const build = sh("cargo build --release --target wasm32-wasip2 2>&1 && cp target/wasm32-wasip2/release/openidea_plugin_gauge.wasm dist/plugin.wasm && cargo build --example bridge 2>&1");
if (build.code !== 0) console.log(build.text.split("\n").slice(-20).join("\n"));

add("unit", "Unit tests", "The plugin's logic against the SDK's mock host (`cargo test`).", () => sh("cargo test 2>&1"), (text) =>
  cargoTests(text, (name) => name.split("::").slice(0, -2).join(" › ") || "plugin"),
);
if (!quick)
  add(
    "integration",
    "Integration tests",
    "The packaged plugin installed in OpenIDEA's real backend (`integration/`). `tests/gauge.rs` runs real Gauge and judges the test tree against Gauge's json-report and html-report; `tests/maven.rs` runs real Maven and real Gauge on a project whose steps are partly in a dependency, and judges the plugin against `gauge validate`; `tests/languages.rs` does the same with the real JavaScript, TypeScript, Python, Ruby and Go runners on projects that get steps from a package, a shared folder, a linked file or another module; in the other files `gauge` is a stand-in script.",
    () => sh("cargo test --no-fail-fast 2>&1", path.join(ROOT, "integration"), 20),
    (text) => cargoTests(text, (_, binary) => ({ package: "1 Package", editor: "2 Editor", editor_requests: "2 Editor", views: "3 Tool windows and pages", run: "4 Running", lifecycle: "5 Over time" })[binary] ?? binary).sort((a, b) => a.group.localeCompare(b.group)),
  );
if (!quick)
  add(
    "desktop",
    "Desktop: the plugin in OpenIDEA's window",
    "The real OpenIDEA application with the package installed in it, used step by step, a picture at each step (`integration/desktop/run.js`). Gauge is real: runs are checked against its json-report and html-report.",
    () => sh("node integration/desktop/run.js 2>&1", ROOT, 45),
    (text) => visualChecks(text, "desktop"),
  );
add("pages", "Pages: preview and mind map", "The real pages in a browser, answered by the plugin's code (`tools/visual/run.js`).", () => sh("node tools/visual/run.js 2>&1"), (text) => visualChecks(text, "pages"));
add("options", "Pages: run configuration form", "The form of a Gauge run configuration (Edit Configurations), step by step in a browser (`tools/visual/options.js`).", () => sh("node tools/visual/options.js 2>&1"), (text) => visualChecks(text, "options"));

// ---------------------------------------------------------------- what changed

const before = fs.existsSync(DATA) ? JSON.parse(fs.readFileSync(DATA, "utf8")) : null;
const now = { commit: git("rev-parse --short HEAD"), version: (fs.readFileSync(path.join(ROOT, "plugin.toml"), "utf8").match(/^version = "(.*)"/m) ?? [])[1], tests: {} };
for (const suite of suites) for (const t of suite.tests) now.tests[`${suite.id}::${t.id}`] = t.ok ? "ok" : t.skipped ? "skipped" : "failed";
const label = (key) => {
  const [suite, ...rest] = key.split("::");
  const title = suites.find((s) => s.id === suite)?.title ?? suite;
  const name = rest[rest.length - 1];
  return `${title} — ${suite === "unit" || suite === "integration" ? sentence(name) : name}`;
};
const changes = { added: [], removed: [], fixed: [], broken: [] };
if (before) {
  // Suites that were not run this time say nothing about their tests.
  const ran = new Set(suites.filter((s) => !s.broken).map((s) => s.id));
  for (const [key, status] of Object.entries(now.tests)) {
    if (!(key in before.tests)) changes.added.push(key);
    else if (before.tests[key] === "failed" && status === "ok") changes.fixed.push(key);
    else if (before.tests[key] === "ok" && status === "failed") changes.broken.push(key);
  }
  for (const key of Object.keys(before.tests)) if (!(key in now.tests) && ran.has(key.split("::")[0])) changes.removed.push(key);
  // Tests of suites that were not run are kept as they were.
  for (const [key, status] of Object.entries(before.tests)) if (!ran.has(key.split("::")[0]) && !(key in now.tests)) now.tests[key] = status;
}

// ---------------------------------------------------------------- the report

const total = suites.reduce((n, s) => n + s.tests.length, 0);
const failures = suites.flatMap((s) => s.tests.filter((t) => !t.ok && !t.skipped).map((t) => ({ suite: s, test: t })));
const brokenSuites = suites.filter((s) => s.broken);
const good = failures.length === 0 && brokenSuites.length === 0;
const dirty = git("status --short").split("\n").filter(Boolean);
const files = before ? git(`diff --stat ${before.commit} -- . ':!docs' 2>/dev/null | tail -1`) : "";
const out = [];
out.push("# Test report", "");
out.push(`**${good ? "✅ All passed" : "❌ Not all passed"}** — ${total - failures.length}/${total} checks in ${suites.length} suites${quick ? " (quick: integration and desktop suites not run)" : ""}.`, "");
out.push(`Plugin ${now.version} · commit \`${now.commit}\`${dirty.length ? ` + ${dirty.length} uncommitted file(s)` : ""} · ${new Date().toISOString().slice(0, 16).replace("T", " ")} UTC`, "");
out.push("| Suite | Passed | Failed | Time | What it is |", "|---|---|---|---|---|");
for (const s of suites) {
  const failed = s.tests.filter((t) => !t.ok && !t.skipped).length;
  out.push(`| ${s.broken ? "❌" : failed ? "❌" : "✅"} [${s.title}](#${s.title.toLowerCase().replace(/[^a-z0-9 ]/g, "").replace(/ /g, "-")}) | ${s.broken ? "did not run" : s.tests.length - failed} | ${failed} | ${s.seconds}s | ${s.what} |`);
}
out.push("");

out.push("## Since the last report", "");
if (!before) out.push("This is the first report: nothing to compare with.", "");
else {
  out.push(`Compared with commit \`${before.commit}\` (plugin ${before.version}).${files ? ` Source changed: ${files.trim()}.` : ""}`, "");
  const list = (title, keys) => {
    if (!keys.length) return;
    out.push(`**${title} (${keys.length})**`, "");
    for (const key of keys.slice(0, 60)) out.push(`- ${label(key)}`);
    if (keys.length > 60) out.push(`- … and ${keys.length - 60} more`);
    out.push("");
  };
  list("❌ Passed before, fail now", changes.broken);
  list("✅ Failed before, pass now", changes.fixed);
  list("➕ New tests", changes.added);
  list("➖ Tests removed", changes.removed);
  if (!Object.values(changes).some((c) => c.length)) out.push("No test was added, removed, fixed or broken.", "");
}

if (!good) {
  out.push("## Failures", "");
  for (const s of brokenSuites) out.push(`### ${s.title}: the suite did not run`, "", "```", s.tail, "```", "");
  for (const { suite, test } of failures) {
    const name = suite.id === "unit" || suite.id === "integration" ? sentence(test.name) : test.name;
    out.push(`### ${suite.title} › ${test.group} › ${name}`, "", "```", test.reason || "(no message)", "```", "");
  }
}

for (const s of suites) {
  out.push(`## ${s.title}`, "", s.what, "");
  const groups = new Map();
  for (const t of s.tests) groups.set(t.group, [...(groups.get(t.group) ?? []), t]);
  // Unit tests are many and small: counted by module. The others are listed one by one.
  if (s.id === "unit") {
    out.push("| Module | Passed | Failed |", "|---|---|---|");
    for (const [group, tests] of [...groups].sort((x, y) => x[0].localeCompare(y[0]))) out.push(`| ${group} | ${tests.filter((t) => t.ok).length} | ${tests.filter((t) => !t.ok && !t.skipped).map((t) => sentence(t.name)).join("; ") || 0} |`);
    out.push("");
    continue;
  }
  // The desktop suite took a picture at each step: shown under the scene they belong to.
  const scenesFile = path.join(ROOT, "docs", "desktop-ide", "scenes.json");
  const pictures = s.id === "desktop" && fs.existsSync(scenesFile) ? JSON.parse(fs.readFileSync(scenesFile, "utf8")) : [];
  for (const [group, tests] of groups) {
    out.push(`**${group}**`, "");
    for (const t of tests) out.push(`- ${t.ok ? "✅" : "❌"} ${s.id === "integration" ? sentence(t.name) : t.name}`);
    out.push("");
    for (const picture of pictures.find((p) => p.title === group)?.pictures ?? []) out.push(`${picture.did}`, "", `![${group}](desktop-ide/${picture.file})`, "");
  }
}
out.push("---", "", "Written by `node tools/test-report.js`. Pictures of OpenIDEA's window: `docs/desktop-ide/`. Pictures of the pages in a browser: `docs/evidence/`, `docs/run-options/`, `docs/desktop/`, `docs/editor/`.", "");

fs.mkdirSync(path.dirname(REPORT), { recursive: true });
fs.writeFileSync(REPORT, out.join("\n"));
fs.writeFileSync(DATA, JSON.stringify(now, null, 1) + "\n");

// The READMEs carry the totals of the last full run, between two markers.
if (!quick) {
  const day = new Date().toISOString().slice(0, 10);
  const texts = {
    "README.md": { head: "| Suite | Checks | Result |", line: `Last full run: plugin ${now.version}, ${day} — **${total - failures.length}/${total} checks passed**.`, ok: "passed", bad: "failed", none: "did not run" },
    "README.vi.md": { head: "| Bộ test | Số kiểm tra | Kết quả |", line: `Lần chạy đầy đủ gần nhất: plugin ${now.version}, ${day} — **đạt ${total - failures.length}/${total} kiểm tra**.`, ok: "đạt", bad: "không đạt", none: "không chạy được" },
  };
  for (const [name, t] of Object.entries(texts)) {
    const file = path.join(ROOT, name);
    if (!fs.existsSync(file)) continue;
    const rows = suites.map((s) => {
      const failed = s.tests.filter((x) => !x.ok && !x.skipped).length;
      return `| ${s.title} | ${s.tests.length} | ${s.broken ? `❌ ${t.none}` : failed ? `❌ ${failed} ${t.bad}` : `✅ ${t.ok}`} |`;
    });
    const block = ["<!-- tests:start -->", t.line, "", t.head, "| --- | --- | --- |", ...rows, "<!-- tests:end -->"].join("\n");
    const text = fs.readFileSync(file, "utf8");
    if (/<!-- tests:start -->[\s\S]*<!-- tests:end -->/.test(text)) fs.writeFileSync(file, text.replace(/<!-- tests:start -->[\s\S]*<!-- tests:end -->/, () => block));
  }
}
console.log(`\n${good ? "All passed" : "NOT ALL PASSED"}: ${total - failures.length}/${total} → docs/TEST-REPORT.md`);
process.exit(good ? 0 : 1);
