// Download metadata comes from GitHub Releases at build time (docs/design/releases.md).
import { readFileSync } from "node:fs";

export const releasesUrl = "https://github.com/brylie/Kudelma/releases";
const marker = "<!-- kudelma-downloads: written by the release workflow -->";
const stages = ["alpha", "beta", "rc"];
const labels = ["Alpha", "Beta pre-release", "Release candidate"];

/** Match the release workflow's tag grammar and its numeric ordering. */
function candidate(release) {
  const { tag_name: tag, prerelease, draft, published_at, assets, body } = release;
  if (draft !== false || !published_at || !Array.isArray(assets)) return;
  const match = /^v(\d+)\.(\d+)\.(\d+)(?:-(alpha|beta|rc)\.(\d+))?$/.exec(tag);
  if (!match || prerelease !== Boolean(match[4])) return;
  const [, major, minor, patch, stage, number] = match;
  const version = tag.slice(1);
  const base = `${releasesUrl}/download/${tag}/`;
  const asset = (name) => assets.find((file) =>
    file.name === name && file.state === "uploaded" && Number.isSafeInteger(file.size) &&
    file.size > 0 && file.browser_download_url === base + name);
  const checksums = asset("SHA256SUMS.txt");
  if (!checksums) return;

  const prefix = `Kudelma-${version}-`;
  const mac = asset(prefix + "macos-arm64.dmg") ?? asset(prefix + "macos-arm64.zip");
  const linux = asset(prefix + "linux-x86_64.tar.gz");
  const windows = asset(prefix + "windows-x86_64.zip");
  if (!mac && !linux && !windows) return;
  // Only the generated section can make a signing claim. Never print release Markdown.
  const notes = body?.split(marker)[1] ?? "";
  const signed = /^The macOS (?:app is|disk image and the app in it are) signed and notarised\./m.test(notes);
  const unsigned = /^\*\*The macOS app is not signed\.\*\*/m.test(notes);
  const stageIndex = stages.indexOf(stage);
  return {
    order: [Number(!prerelease), +major, +minor, +patch, stageIndex, Number(number ?? 0)],
    version,
    label: prerelease ? labels[stageIndex] : +major === 0 ? "Beta" : "Release",
    prerelease,
    beta: !prerelease && +major === 0,
    notes: `${releasesUrl}/tag/${tag}`,
    checksums: checksums.browser_download_url,
    signature: signed ? "Signed and notarised" : unsigned ? "Unsigned" : null,
    mac,
    linux,
    windows,
  };
}

/** A full version takes precedence over previews of a later version. */
export function selectRelease(releases) {
  if (!Array.isArray(releases)) return;
  return releases.filter(Boolean).map(candidate).filter(Boolean).sort((a, b) => {
    for (const [i, value] of a.order.entries()) {
      if (value !== b.order[i]) return b.order[i] - value;
    }
    return 0;
  })[0];
}

/**
 * Read the release to offer, and whether the project has published any.
 * Only a list that was read and is empty means "nothing yet": a missing or
 * broken list must never announce a first release that is already out.
 * Local builds can work offline. Pages supplies a snapshot outside the public directory.
 */
export function readDownloads(path = process.env.KUDELMA_RELEASES_FILE) {
  if (!path) return { unreleased: false };
  try {
    const releases = JSON.parse(readFileSync(path, "utf8"));
    return {
      release: selectRelease(releases),
      unreleased: Array.isArray(releases) && !releases.some((item) => item?.draft === false),
    };
  } catch (error) {
    console.warn("Cannot read the release list. Linking to GitHub Releases.", error.message);
    return { unreleased: false };
  }
}

/**
 * The systems the page always names, in this order. An entry without a file
 * says why in words, so the page never shows a button that does nothing.
 */
export function systems({ release, unreleased }) {
  const missing = release ? "Not in this release" : unreleased ? "Coming with 0.1" : "See the releases page";
  return [
    { system: "macOS", processor: "Apple silicon (M1 or newer)", file: release?.mac, note: release?.signature },
    { system: "Linux", processor: "64-bit Intel or AMD", file: release?.linux },
    // ADR-0102: experimental until a person has checked it on a Windows computer.
    {
      system: "Windows", processor: "64-bit Intel or AMD", file: release?.windows, experimental: true,
      note: "Unsigned",
    },
  ].map((entry) => ({ ...entry, note: entry.file ? entry.note : missing }));
}
