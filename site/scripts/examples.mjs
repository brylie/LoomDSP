// Run from site/. Only the guide's marked example or an explicit listening
// version can become the patch behind a Start button.
import { phrase } from "./phrases.mjs";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";

const cli = process.argv[2] ?? "../target/debug/kudelma";
const shared = {
  "core.struct.input": "ports",
  "core.struct.output": "ports",
  "core.mix.join": "stereo",
  "core.mix.split": "stereo",
};
mkdirSync("public/examples", { recursive: true });

for (const file of readdirSync("../docs/modules")) {
  if (!file.startsWith("core.") || !file.endsWith(".md") || file.startsWith("core.role.")) continue;
  const id = file.slice(0, -3);
  const md = readFileSync(`../docs/modules/${file}`, "utf8").replaceAll("\r\n", "\n");
  const source = md.match(/^```ron example\n([\s\S]+?)^```$/m)?.[1];
  if (!source) throw new Error(`No example in ${file}`);
  const version = `examples/${shared[id] ?? id}.ron`;
  const patch = existsSync(version) ? readFileSync(version, "utf8") : source;
  const path = `public/examples/${id}`;
  writeFileSync(path + ".ron", phrase(id, patch));
  execFileSync(cli, ["picture", path + ".ron", "-o", path + ".svg"], { stdio: "pipe" });
}
