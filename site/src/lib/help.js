import { createSatteriMarkdownProcessor } from "@astrojs/markdown-satteri";

/** Resolve relative help links at build time, including on GitHub Pages. */
function destination(path, base) {
  const module = path.match(/^(core\.[\w.-]+)\.md$/);
  if (module) return `${base}modules/${module[1]}/`;
  const patch = path.match(/^\.\.\/\.\.\/patch-library\/patches\/([\w-]+)\.ron$/);
  if (patch) return `${base}library/${patch[1]}/`;
  return new URL(path, "https://github.com/brylie/Kudelma/blob/main/docs/modules/").href;
}

const renderer = createSatteriMarkdownProcessor({ syntaxHighlight: false, smartypants: false });

/** Render trusted help, preserving literal example code and keyboard access to wide tables. */
export async function renderHelp(body, base) {
  // Markdown drops everything after the language name, including "example".
  // Preserve the marker until we have separated the playable fence.
  const marked = body.replace(/^```ron example$/gm, "```kudelma-example");
  const { code, metadata } = await (await renderer).render(marked);
  const html = code.replace(/href="([^"]+)"/g, (_, path) => `href="${destination(path, base)}"`)
    .replaceAll("<table>", '<table tabindex="0">');
  return { headings: metadata.headings, ...splitExample(html) };
}

/** Keep the original instructions with the example, but leave earlier snippets visible. */
function splitExample(html) {
  const block = /<pre><code class="language-kudelma-example">[\s\S]*?<\/code><\/pre>/.exec(html);
  if (!block) return { before: html };
  const heading = '<h2 id="example-patch">Example patch</h2>';
  const prefix = html.slice(0, block.index);
  const title = prefix.lastIndexOf(heading);
  const intro = title < 0 ? prefix.length : title + heading.length;
  const start = prefix.includes("<pre>", intro) ? prefix.length : intro;
  return {
    before: prefix.slice(0, start),
    source: prefix.slice(start) + block[0].replace("language-kudelma-example", "language-ron"),
    after: html.slice(block.index + block[0].length),
  };
}
