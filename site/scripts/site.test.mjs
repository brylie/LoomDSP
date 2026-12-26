// Run after astro build. Check the pages that GitHub Pages will serve.
import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import test from "node:test";
import { detail, index } from "../src/lib/library.js";
import { helpFiles, isHeldBack } from "../src/lib/help-files.js";
import { renderHelp } from "../src/lib/help.js";
import { inspect } from "../src/lib/preview.js";
import config from "../astro.config.mjs";

const base = config.base;
const patches = index().patches.map(({ stem }) => detail(stem));

/** Read a built page by its path below the site root. */
function page(path) {
  return readFileSync(`dist/${path}index.html`, "utf8");
}

/** Follow every local link, including the table of contents in module help. */
test("site links resolve under the configured Pages base", () => {
  for (const file of readdirSync("dist", { recursive: true })) {
    if (!file.endsWith(".html")) continue;
    const html = readFileSync(`dist/${file}`, "utf8");
    for (const [, url] of html.matchAll(/(?:href|src)="([^"]+)"/g)) {
      if (/^https?:/.test(url)) continue;
      const [path, anchor] = url.split("#");
      if (path) {
        assert.ok(path.startsWith(base), `${file} links outside the site to ${url}`);
        const target = path.slice(base.length) + (path.endsWith("/") ? "index.html" : "");
        assert.ok(existsSync(`dist/${target}`), `${file} links to missing ${target}`);
      }
      if (anchor) {
        const destination = path ? page(path.slice(base.length)) : html;
        assert.ok(destination.includes(`id="${anchor}"`), `${file} links to missing ${url}`);
      }
    }
  }
});

/** A role has help but no examples of its own. A module only plays patches that use it. */
test("the directory and every patch lead to help with the right examples", () => {
  const directory = page("modules/");
  for (const file of helpFiles("../docs/modules")) {
    const id = file.slice(0, -3);
    const link = `href="${base}modules/${id}/"`;
    const html = page(`modules/${id}/`);
    assert.ok(directory.includes(link), id);
    assert.ok(html.includes('id="inputs"') && html.includes('id="outputs"'), id);
    assert.ok(html.includes("guide/getting-started.md"), id);
    const uses = patches.filter((patch) => patch.modules.some((kind) => kind.startsWith(id + "@")));
    for (const { stem } of uses) {
      assert.ok(html.includes(`href="${base}library/${stem}/"`), `${id} to ${stem}`);
      assert.ok(page(`library/${stem}/`).includes(link), `${stem} to ${id}`);
    }
    const players = Array.from(html.matchAll(/data-stem="([^"]+)"/g), (match) => match[1]);
    const playable = uses.filter((patch) => patch.self_playing && patch.featured);
    assert.deepEqual(players.sort(), playable.map(({ stem }) => stem).sort(), id);
  }
});

/** A module held back has a help page in the app and none on the site. */
test("the site leaves out the modules held back", () => {
  const directory = page("modules/");
  for (const file of readdirSync("../docs/modules")) {
    if (!isHeldBack(readFileSync(`../docs/modules/${file}`, "utf8"))) continue;
    const id = file.slice(0, -3);
    assert.ok(!existsSync(`dist/modules/${id}`), id);
    assert.ok(!directory.includes(id), id);
  }
});

/** Every front page example uses its own live patch, map and download. */
test("the front page pairs live players and waveforms with their library maps", () => {
  const { player, gallery } = JSON.parse(readFileSync("src/lib/featured.json", "utf8"));
  const home = page("");
  const stems = [player.stem, ...gallery];
  const players = Array.from(home.matchAll(/data-stem="([^"]+)"/g), (match) => match[1]);
  assert.deepEqual(players, [player.stem, "polymeter", ...gallery]);
  assert.doesNotMatch(home, /<audio|\.flac|class="waveform"/);
  assert.equal(home.match(/<canvas /g)?.length, stems.length + 1);
  for (const stem of stems) {
    assert.ok(home.includes(`src="${base}library/pictures/${stem}.svg"`), stem);
    assert.ok(home.includes(`href="${base}library/patches/${stem}.ron"`), stem);
    assert.ok(existsSync(`dist/library/patches/${stem}.ron`), stem);
  }
});

/** Only patches that play live get a scope and a Play button on their map. */
test("the library shares the gallery cards and labels desktop patches", () => {
  const library = page("library/");
  const cards = library.split('<li data-name=').slice(1).map((part) => part.split("</li>")[0]);
  assert.equal(cards.length, patches.length);
  for (const { stem, featured, self_playing } of patches) {
    const card = cards.find((html) => html.includes(`src="${base}library/pictures/${stem}.svg"`));
    assert.ok(card?.includes('class="sleeve"'), stem);
    assert.ok(card.includes(`href="${base}library/${stem}/"`), stem);
    const live = featured && self_playing;
    assert.equal(card.includes(`data-stem="${stem}"`), live, stem);
    assert.equal(card.includes("<canvas "), live, stem);
    assert.equal(card.includes("Desktop patch"), !live, stem);
  }
});

/** The walkthrough uses one playable patch and four screenshots, each available at full size. */
test("the desktop walkthrough links to real controls and full-size views", () => {
  const section = page("").split('<section id="desktop"')[1].split("</section>")[0];
  assert.equal(section.match(/data-stem="polymeter"/g)?.length, 1);
  assert.equal(section.match(/type="radio"/g)?.length, 4);
  assert.equal(section.match(/<dialog /g)?.length, 4);
  const patch = detail("polymeter");
  for (const id of ["core.seq.lanes", "core.filter.multimode", "core.mix.mixer"]) {
    assert.ok(patch.modules.some((kind) => kind.startsWith(id + "@")));
    assert.ok(section.includes(`href="${base}modules/${id}/"`));
  }
  for (const key of ["overview", "sequence", "filter", "mixer"]) {
    const file = `images/polymeter-${key}.png`;
    assert.ok(!section.includes(`href="${base}${file}"`));
    assert.ok(section.includes(`src="${base}${file}"`));
    assert.ok(existsSync(`dist/${file}`), file);
  }
});

/** Module guides enlarge their desktop panels in place. Slot roles have no panel to draw. */
test("each module has a full-size panel and slot roles have none", () => {
  for (const file of helpFiles("../docs/modules")) {
    const id = file.slice(0, -3);
    const html = page(`modules/${id}/`);
    if (id.startsWith("core.role.")) {
      assert.ok(!html.includes("images/modules/"), id);
      continue;
    }
    const panel = `${base}images/modules/${id}.png`;
    assert.ok(html.includes(`src="${panel}"`), id);
    assert.ok(!html.includes(`href="${panel}"`), id);
    assert.ok(html.includes('aria-haspopup="dialog"') && html.includes("<dialog "), id);
  }
});

/** A guide plays the patch on its map, independently of any library cards.
 * Skip the startup fade and require a changing signal, not a DC offset. */
test("every module example makes sound without devices", () => {
  for (const file of helpFiles("../docs/modules")) {
    const id = file.slice(0, -3);
    const html = page(`modules/${id}/`);
    if (id.startsWith("core.role.")) {
      assert.ok(!html.includes("data-example="), id);
      continue;
    }
    const example = `${base}examples/${id}`;
    assert.ok(html.includes('id="example-patch"'), id);
    assert.ok(html.includes(`data-example="${id}"`), id);
    assert.ok(html.includes(`src="${example}.svg"`), id);
    assert.ok(html.includes(`href="${example}.ron"`), id);
    assert.ok(html.includes('<code class="language-ron">'), id);
    const patch = inspect(readFileSync(`dist/examples/${id}.ron`), true);
    let audible = false;
    for (let block = 0; block < 3750 && !audible; block++) {
      const samples = patch.run();
      if (block < 20) continue;
      for (let channel = 0; channel < 256; channel += 128) {
        const part = samples.subarray(channel, channel + 128);
        if (Math.max(...part) - Math.min(...part) > 0.01) audible = true;
      }
    }
    assert.ok(audible, `${id} is silent for ten seconds`);
  }
});

/** Listening cues refer only to controls the visitor can see in this example. */
test("every module has a listening guide above its player with matching slider labels", () => {
  for (const file of readdirSync("dist/examples")) {
    if (!file.endsWith(".ron")) continue;
    const id = file.slice(0, -4);
    const html = page(`modules/${id}/`);
    const [intro, player] = html.split(`data-example="${id}"`);
    const cue = intro.match(/<p class="listening-guide">(.+?)<\/p>/s)?.[1];
    assert.ok(cue?.trim() && !/[\[\]]/.test(cue), id);
    const labels = [...player.matchAll(/<label for="turn-\d+">([^<]+)<\/label>/g)].map((m) => m[1]);
    const named = [...cue.matchAll(/<strong>([^<]+)<\/strong>/g)].map((m) => m[1]);
    assert.equal(named.length > 0, labels.length > 0, id);
    for (const name of named) assert.ok(labels.includes(name), `${id} has no ${name} slider`);
  }
});

/** Only the marked fence belongs to the player, even among other RON blocks. */
test("the marked example keeps surrounding snippets and the rest of the guide", async () => {
  const body = [
    "## Example patch", "", "```ron", "Earlier()", "```", "",
    "```ron example", "Playable()", "```", "",
    "```ron", "Later()", "```", "", "## See also", "", "More text.",
  ].join("\n");
  const { before, source, after } = await renderHelp(body, base);
  assert.match(before, /Earlier\(\)/);
  assert.equal(source, '<pre><code class="language-ron">Playable()\n</code></pre>');
  assert.match(after, /Later\(\).*See also.*More text\./s);
  const plain = await renderHelp(body.replace("ron example", "ron"), base);
  assert.equal(plain.source, undefined);
  assert.match(plain.before, /Earlier.*Playable.*Later.*More text\./s);
});

/** The harp is the listening version. The pulse in the guide stays in the source. */
test("Diffuser has live Time and Feedback controls below its still panel", () => {
  const html = page("modules/core.fx.diffuser/");
  const [intro, example] = html.split('<h2 id="example-patch">');
  assert.ok(!intro.includes('type="range"'));
  assert.ok(example.includes("Harp in the pines"));
  assert.ok(example.includes('>Time</label>') && example.includes('>Feedback</label>'));
  assert.ok(example.indexOf("core.osc.oscillator") > example.indexOf("<details"));
});
