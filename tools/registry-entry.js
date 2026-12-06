// Writes this plugin's files of the community registry (l0ng-ai/openidea-plugins) for one
// released package:
//
//   node tools/registry-entry.js <registry checkout> --id sj96.gauge --version 0.6.0 \
//     --package <url of the .oiplugin> --sha256 <hex> --repository <url> \
//     [--suggest env/default/default.properties] [--publisher-name sj96 --owner <login> --key <public key>]
//     [--pull-request <directory> --tag v0.6.0]
//
// plugins/<id>.toml gets a [[versions]] table for the version, after the earlier ones, as the
// registry's files have them (they stay: an older IDE installs the newest version it can
// load); a version already there is replaced. publishers/<publisher>.toml is written only
// when it does not exist and a key is given. Prints the paths it wrote.
//
// With --pull-request, also writes what the pull request is called, the way the registry's
// history names them, and its text after the registry's pull request template:
//   a new publisher   "Add publisher sj96 with sj96.gauge 0.6.0"   branch add-sj96.gauge-0.6.0
//   a new plugin      "Add sj96.gauge 0.6.0"                       branch add-sj96.gauge-0.6.0
//   a new version     "Update sj96.gauge to 0.6.1"                 branch update-sj96.gauge-0.6.1
// into <directory>/title.txt, body.md and branch.txt.
const fs = require("fs");
const path = require("path");

const [dir, ...rest] = process.argv.slice(2);
const opt = {};
for (let i = 0; i < rest.length; i += 2) opt[rest[i].replace(/^--/, "")] = rest[i + 1];
for (const need of ["id", "version", "package", "sha256", "repository"])
  if (!dir || !opt[need]) {
    console.error(`missing ${dir ? "--" + need : "the registry directory"}`);
    process.exit(1);
  }
if (!/^[0-9a-f]{64}$/.test(opt.sha256)) {
  console.error("--sha256 is not a SHA-256 in hex");
  process.exit(1);
}
const q = (s) => JSON.stringify(String(s));
const block = `[[versions]]\nversion = ${q(opt.version)}\npackage = ${q(opt.package)}\nsha256 = ${q(opt.sha256)}\n`;

const file = path.join(dir, "plugins", `${opt.id}.toml`);
// What this pull request is, from the registry as it is before the files are written.
const newPlugin = !fs.existsSync(file);
const newPublisher = !fs.existsSync(path.join(dir, "publishers", `${opt.id.split(".")[0]}.toml`));
let text;
if (fs.existsSync(file)) {
  const old = fs.readFileSync(file, "utf8");
  const first = old.search(/^\[\[versions\]\]/m);
  const head = first < 0 ? old.trimEnd() + "\n" : old.slice(0, first).trimEnd() + "\n";
  const tables = first < 0 ? [] : old.slice(first).split(/^(?=\[\[versions\]\])/m).map((t) => t.trimEnd() + "\n");
  const others = tables.filter((t) => !new RegExp(`^version\\s*=\\s*${q(opt.version).replace(/[.+]/g, "\\$&")}\\s*$`, "m").test(t));
  text = [head, ...others, block].join("\n");
} else {
  const head = [`repository = ${q(opt.repository)}`];
  if (opt.suggest) head.push(`suggest = [${opt.suggest.split(",").map((s) => q(s.trim())).join(", ")}]`);
  text = `${head.join("\n")}\n\n${block}`;
}
fs.mkdirSync(path.dirname(file), { recursive: true });
fs.writeFileSync(file, text);
console.log(path.relative(dir, file));

const publisher = opt.id.split(".")[0];
const who = path.join(dir, "publishers", `${publisher}.toml`);
if (!fs.existsSync(who) && opt.key) {
  fs.mkdirSync(path.dirname(who), { recursive: true });
  fs.writeFileSync(
    who,
    `name = ${q(opt["publisher-name"] || publisher)}\nowners = [${q(opt.owner || publisher)}]\nkeys = [${q(opt.key)}]\nrevoked-keys = []\n`,
  );
  console.log(path.relative(dir, who));
}

if (opt["pull-request"]) {
  const out = opt["pull-request"];
  const root = path.join(__dirname, "..");
  const manifest = fs.readFileSync(path.join(root, "plugin.toml"), "utf8");
  const value = (key) => JSON.parse((manifest.match(new RegExp(`^${key} *= *(".*")$`, "m")) ?? [])[1] ?? '""');
  const list = (key) => JSON.parse((manifest.match(new RegExp(`^${key} *= *(\\[.*\\])$`, "m")) ?? [])[1] ?? "[]");
  // Why the plugin asks for each capability: the registry's reviewers read this for a new plugin.
  const why = {
    "project.read": "reads specifications, concepts and step implementations for completion, navigation and problems",
    "editor.read": "editor features on the open file",
    "editor.write": "Format and the quick fixes change the open file",
    events: "the step index follows file changes",
    storage: "the step index is kept between sessions",
    "process:gauge": "running, validating, formatting and refactoring call the `gauge` CLI",
    "project.write": "New Specification / New Concept create a file",
    "process:mvn": "a Maven project of the Java runner: compiles the tests and copies the dependencies, so that steps in jars are found",
    "process:gradle": "a Gradle project of the Java runner: the same as for Maven",
  };
  const title = newPublisher ? `Add publisher ${publisher} with ${opt.id} ${opt.version}` : newPlugin ? `Add ${opt.id} ${opt.version}` : `Update ${opt.id} to ${opt.version}`;
  const release = opt.tag ? `${opt.repository}/releases/tag/${opt.tag}` : opt.repository;
  const body = [`**Plugin:** \`${opt.id}\` — ${opt.repository}`, ""];
  if (newPlugin) {
    body.push(`**What changed:** ${newPublisher ? `new publisher \`${publisher}\` and ` : ""}new plugin, version ${opt.version}.`, "", value("description"), "", "Capabilities it asks for, and why:", "");
    for (const c of list("required")) body.push(`- \`${c}\`: ${why[c] ?? "see the README"}`);
    for (const c of list("optional")) body.push(`- \`${c}\` (optional): ${why[c] ?? "see the README"}`);
  } else {
    body.push(`**What changed:** version ${opt.version}. Release notes: ${release}`);
  }
  body.push("", `- Package: ${opt.package}`, `- SHA-256: \`${opt.sha256}\``, `- Release: ${release}`, "");
  body.push("- [x] The package is built from the listed repository and signed with my publisher key.", "- [x] `openidea-plugin check <package>` passes.", "");
  fs.mkdirSync(out, { recursive: true });
  fs.writeFileSync(path.join(out, "title.txt"), `${title}\n`);
  fs.writeFileSync(path.join(out, "body.md"), body.join("\n"));
  fs.writeFileSync(path.join(out, "branch.txt"), `${newPlugin ? "add" : "update"}-${opt.id}-${opt.version}\n`);
}
