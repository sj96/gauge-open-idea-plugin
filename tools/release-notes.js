// The notes of one version, out of `change-notes` of plugin.toml ("0.6.0 — …. 0.5.0 — …"):
//   node tools/release-notes.js 0.6.0
// Prints them as a list, one line per change; exits 1 when the version has no notes.
const fs = require("fs");
const path = require("path");

const version = process.argv[2];
const manifest = fs.readFileSync(path.join(__dirname, "..", "plugin.toml"), "utf8");
const found = manifest.match(/^change-notes\s*=\s*("(?:[^"\\]|\\.)*")\s*$/m);
if (!version || !found) {
  console.error(version ? "plugin.toml has no change-notes" : "usage: release-notes.js <version>");
  process.exit(1);
}
const notes = JSON.parse(found[1]);
// Each version starts with "<x.y.z> — ".
const starts = [...notes.matchAll(/(?:^|\s)(\d+\.\d+\.\d+) — /g)].map((m) => ({ version: m[1], at: m.index, text: m.index + m[0].length }));
const index = starts.findIndex((s) => s.version === version);
if (index < 0) {
  console.error(`change-notes of plugin.toml say nothing about ${version}`);
  process.exit(1);
}
const end = index + 1 < starts.length ? starts[index + 1].at : notes.length;
const text = notes.slice(starts[index].text, end).trim().replace(/\.$/, "");
// Changes are separated by ";" (not inside brackets).
const changes = [];
let depth = 0;
let from = 0;
for (let i = 0; i < text.length; i++) {
  if (text[i] === "(") depth++;
  else if (text[i] === ")") depth = Math.max(0, depth - 1);
  else if (text[i] === ";" && depth === 0) {
    changes.push(text.slice(from, i));
    from = i + 1;
  }
}
changes.push(text.slice(from));
for (const change of changes.map((c) => c.trim()).filter(Boolean)) console.log(`- ${change[0].toUpperCase()}${change.slice(1)}`.replace(/</g, "\\<"));
