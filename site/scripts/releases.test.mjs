import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { readRelease, releasesUrl, selectRelease } from "../src/lib/releases.js";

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

/** Check the static HTML that Pages serves, including the offline build. */
test("Get Kudelma offers the published files or the releases page", () => {
  const html = readFileSync("dist/index.html", "utf8");
  const section = html.split('id="get"')[1].split("</section>")[0];
  const current = readRelease();
  assert.ok(section.includes("#install-and-run") && section.includes("#build-from-source"));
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
  for (const words of ["The Windows download is experimental", "Experimental and unsigned"]) {
    assert.equal(section.includes(words), Boolean(current.windows), words);
  }
});
