// Run from site/ with a built kudelma-app. The app draws the same panel it opens
// in a new patch, at twice the resolution for high-density screens.
import { execFileSync } from "node:child_process";
import { mkdirSync, readdirSync } from "node:fs";
import { join } from "node:path";

const app = process.argv[2] ?? "../target/debug/kudelma-app";
const output = "public/images/modules";
mkdirSync(output, { recursive: true });

/** Frame module 1 with room for its jacks and shadow, keeping every label at full detail. */
function render(id) {
  const args = ["--module", id];
  const ui = JSON.parse(execFileSync(app, [...args, "--dump-ui"], { encoding: "utf8" }));
  const { width, height } = ui.tiles.find((tile) => tile.id === 1).bounds;
  const margin = 24;
  const size = `${Math.ceil(width) + 2 * margin}x${Math.ceil(height) + 2 * margin}`;
  execFileSync(app, [...args, "--size", size, "--zoom", "1", "--scale", "2",
    "--screenshot", join(output, `${id}.png`)], { stdio: "inherit" });
}

for (const file of readdirSync("../docs/modules")) {
  if (!file.startsWith("core.") || !file.endsWith(".md") || file.startsWith("core.role.")) continue;
  const id = file.slice(0, -3);
  console.log(`Drawing ${id}`);
  render(id);
}
