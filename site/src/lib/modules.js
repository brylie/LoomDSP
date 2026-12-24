// Build-time catalogue. Only the repository's own help Markdown is rendered.
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { detail, index } from "./library.js";

const folder = join(process.cwd(), "..", "docs", "modules");
const patches = index().patches.map(({ stem }) => detail(stem));

/** Read the heading, summary and classification written by kudelma modules. */
function readHelp(file) {
  const id = file.slice(0, -3);
  const source = readFileSync(join(folder, file), "utf8").replaceAll("\r\n", "\n");
  const [title, , description, ...body] = source.split("\n\n");
  const family = source.match(/^\| Family \| (.+) \|$/m)?.[1];
  const category = source.match(/^\| Category \| (.+) \|$/m)?.[1];
  if (!title.startsWith("# ") || !description || (!family && !id.startsWith("core.role."))) {
    throw new Error(`Unexpected help page format in ${file}`);
  }
  const uses = patches.filter((patch) => patch.modules.some((kind) => kind.split("@")[0] === id));
  return {
    id, name: title.slice(2), description, family, category,
    body: body.join("\n\n"),
    plays: uses.filter((patch) => patch.featured && patch.self_playing),
    others: uses.filter((patch) => !(patch.featured && patch.self_playing)),
  };
}

export const pages = readdirSync(folder)
  .filter((file) => file.startsWith("core.") && file.endsWith(".md"))
  .map(readHelp)
  .sort((a, b) => a.name.localeCompare(b.name, "en"));
export const modules = pages.filter((page) => page.family);
