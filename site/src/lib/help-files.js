// The help pages the site shows, for its pages and its build scripts.
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

/**
 * True for the page of a module held back: only patches that already use the
 * module have it, so the site does not offer it. `kudelma modules --markdown`
 * writes the row (docs/design/help-pages.md).
 */
export const isHeldBack = (page) => /^\| Held back \| /m.test(page);

/** Every help page in `folder` that the site shows, as file names. */
export function helpFiles(folder) {
  return readdirSync(folder).filter(
    (file) => file.startsWith("core.") && file.endsWith(".md")
      && !isHeldBack(readFileSync(join(folder, file), "utf8")),
  );
}
