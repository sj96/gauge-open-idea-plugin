// Writes this plugin's files of the community registry (l0ng-ai/openidea-plugins) for one
// released package:
//
//   node tools/registry-entry.js <registry checkout> --id sj96.gauge --version 0.6.0 \
//     --package <url of the .oiplugin> --sha256 <hex> --repository <url> \
//     [--suggest env/default/default.properties] [--publisher-name sj96 --owner <login> --key <public key>]
//
// plugins/<id>.toml gets a [[versions]] table for the version, above the earlier ones (they
// stay: an older IDE installs the newest version it can load); a version already there is
// replaced. publishers/<publisher>.toml is written only when it does not exist and a key
// is given. Prints the paths it wrote.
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
let text;
if (fs.existsSync(file)) {
  const old = fs.readFileSync(file, "utf8");
  const first = old.search(/^\[\[versions\]\]/m);
  const head = first < 0 ? old.trimEnd() + "\n" : old.slice(0, first).trimEnd() + "\n";
  const tables = first < 0 ? [] : old.slice(first).split(/^(?=\[\[versions\]\])/m).map((t) => t.trimEnd() + "\n");
  const others = tables.filter((t) => !new RegExp(`^version\\s*=\\s*${q(opt.version).replace(/[.+]/g, "\\$&")}\\s*$`, "m").test(t));
  text = [head, block, ...others].join("\n");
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
