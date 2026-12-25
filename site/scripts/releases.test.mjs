import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { readDownloads, releasesUrl, selectRelease, systems } from "../src/lib/releases.js";

const marker = "<!-- kudelma-downloads: written by the release workflow -->";

/** A release and its own files in the shape returned by the GitHub API. */
function release(version, mac = "zip") {
  const tag = "v" + version;
  const names = [`Kudelma-${version}-macos-arm64.${mac}`, `Kudelma-${version}-linux-x86_64.tar.gz`, "SHA256SUMS.txt"];
  return {
    tag_name: tag, published_at: "2026-12-20T13:11:34Z", draft: false, prerelease: version.includes("-"),
    assets: names.map((name) => ({
      name, state: "uploaded", size: 15_252_670, browser_download_url: `${releasesUrl}/download/${tag}/${name}`,
    })),
  };
}

/** A pre-release remains discoverable before the first full release. */
test("orders numbered candidates and promotes full versions ahead of previews", () => {
  const releases = ["0.1.0-rc.9", "0.1.0-rc.10", "0.1.0-beta.12"].map((v) => release(v));
  const rc = selectRelease(releases);
  assert.equal(rc.label, "Release candidate");
  assert.equal(rc.version, "0.1.0-rc.10");
  assert.equal(rc.mac.size, 15_252_670);
  assert.equal(rc.checksums, releases[1].assets[2].browser_download_url);
  assert.equal(rc.notes, releasesUrl + "/tag/v0.1.0-rc.10");
  assert.equal(selectRelease([release("0.1.0"), release("0.2.0-rc.1")]).label, "Beta");
  assert.equal(selectRelease([release("1.0.0"), release("0.10.0")]).label, "Release");
});

/** Pending uploads, drafts and mismatched tags never displace a usable download. */
test("only published packages with checksums qualify", () => {
  const next = release("0.2.0");
  const invalid = [
    null, { ...next, draft: true }, { ...next, published_at: null }, { ...next, prerelease: true },
    release("0.1.0-rc1"), { ...next, assets: next.assets.slice(0, 2) },
    { ...next, assets: next.assets.slice(2) }, { ...next, assets: release("0.1.0").assets },
  ];
  assert.equal(selectRelease(invalid), undefined);
  assert.equal(selectRelease([...invalid, release("0.1.0")]).version, "0.1.0");
});

/** Use uploaded assets from the project, never a download guessed from the tag. */
test("missing platforms and untrusted links stay off the page", () => {
  const item = release("0.1.0");
  item.assets[0].state = "starter";
  assert.equal(selectRelease([item]).mac, undefined);
  item.assets[1].browser_download_url = "https://example.org/other";
  assert.equal(selectRelease([item]), undefined);
  item.assets[0].state = "uploaded";
  item.assets[0].size = 0;
  assert.equal(selectRelease([item]), undefined);
});

/** Windows is offered when a release has it, and older releases still work without it. */
test("a Windows download is optional and must be the project's own file", () => {
  const item = release("0.1.0");
  assert.equal(selectRelease([item]).windows, undefined);
  const name = "Kudelma-0.1.0-windows-x86_64.zip";
  const file = { ...item.assets[0], name, browser_download_url: `${releasesUrl}/download/v0.1.0/${name}` };
  item.assets.push(file);
  assert.equal(selectRelease([item]).windows, file);
  item.assets = [item.assets[2], file];
  assert.equal(selectRelease([item]).windows, file);
  file.browser_download_url = "https://example.org/other";
  assert.equal(selectRelease([item]), undefined);
});

/** Check both archive formats and never infer signing from a macOS file alone. */
test("only workflow notes supply signing status", () => {
  for (const [format, message] of [
    ["zip", "The macOS app is signed and notarised."],
    ["dmg", "The macOS disk image and the app in it are signed and notarised."],
  ]) {
    const item = release("0.1.0", format);
    item.body = message;
    assert.equal(selectRelease([item]).signature, null);
    item.body = `${marker}\n## Downloads\n\n${message}`;
    assert.equal(selectRelease([item]).signature, "Signed and notarised");
    assert.ok(selectRelease([item]).mac.name.endsWith("." + format));
    item.body = marker + "\n**The macOS app is not signed.**";
    assert.equal(selectRelease([item]).signature, "Unsigned");
  }
});

/** The page names every system, in one order, whatever the release holds. */
test("each system has an entry, and one without a file says why", () => {
  const names = (downloads) => systems(downloads).map((entry) => entry.system);
  const notes = (downloads) => systems(downloads).map((entry) => entry.note);
  const partial = { release: selectRelease([release("0.1.0")]), unreleased: false };
  for (const downloads of [partial, { unreleased: true }, { unreleased: false }]) {
    assert.deepEqual(names(downloads), ["macOS", "Linux", "Windows"]);
    assert.deepEqual(systems(downloads).map((entry) => Boolean(entry.experimental)), [false, false, true]);
  }
  assert.equal(notes(partial)[2], "Not in this release");
  assert.deepEqual(notes({ unreleased: true }), Array(3).fill("Coming with 0.1"));
  assert.deepEqual(notes({ unreleased: false }), Array(3).fill("See the releases page"));
});

/** A list that cannot be read must not say that the first release is still to come. */
test("only an empty list means that nothing is released", () => {
  const path = join(mkdtempSync(join(tmpdir(), "releases-")), "list.json");
  const read = (text) => {
    writeFileSync(path, text);
    return readDownloads(path);
  };
  assert.equal(read("[]").unreleased, true);
  assert.equal(read(JSON.stringify([{ ...release("0.1.0"), draft: true }])).unreleased, true);
  assert.equal(read(JSON.stringify([{ ...release("0.1.0"), assets: [] }])).unreleased, false);
  assert.equal(read("null").unreleased, false);
  assert.equal(read("not json").unreleased, false);
  assert.equal(readDownloads("").unreleased, false);
});

/** Check the static HTML that Pages serves, including the offline build. */
test("the download section offers the published files or the releases page", () => {
  const html = readFileSync("dist/index.html", "utf8");
  const section = html.split('id="get"')[1].split("</section>")[0];
  const downloads = readDownloads();
  const current = downloads.release;
  assert.ok(section.includes("#install-and-run") && section.includes("#build-from-source"));
  // One entry per system, in order. An entry without a file has no button.
  const entries = section.split("<li").slice(1);
  assert.equal(entries.length, 3);
  for (const [i, { system, file, note }] of systems(downloads).entries()) {
    assert.ok(entries[i].includes(system));
    assert.equal(entries[i].includes("Download for"), Boolean(file), system);
    if (note) assert.ok(entries[i].includes(note), `${system}: ${note}`);
  }
  assert.ok(entries[2].includes("Experimental"));
  assert.ok(html.split("</nav>")[0].includes('href="/Kudelma/#get"'), "the main menu links to the downloads");
  assert.ok(html.split('id="play"')[1].split("</section>")[0].includes("macOS and Linux"));
  if (!current) {
    assert.ok(section.includes(`href="${releasesUrl}"`));
    assert.ok(!section.includes("/releases/download/"));
    return;
  }
  assert.ok(section.includes(current.version) && section.includes(current.label));
  for (const url of [current.notes, current.checksums]) assert.ok(section.includes(`href="${url}"`));
  for (const file of [current.mac, current.linux, current.windows].filter(Boolean)) {
    assert.ok(section.includes(`href="${file.browser_download_url}"`));
    assert.ok(section.includes((file.size / 1_000_000).toFixed(1) + " MB"));
  }
  assert.equal(section.includes("The Windows download is experimental"), Boolean(current.windows));
});
