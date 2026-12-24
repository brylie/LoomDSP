import { readFileSync } from "node:fs";

/** Find the first instance of this module in the actual listening patch. */
export function listening({ id, name, body }) {
  const ron = readFileSync(`public/examples/${id}.ron`, "utf8");
  const title = ron.match(/metadata:\s*Metadata\(\s*name:\s*"([^"]+)"/)?.[1] ?? name;
  const modules = [...ron.matchAll(/PatchModule\(\s*id:\s*(\d+),\s*kind:\s*"([^"@]+)@/g)];
  const target = modules.find(([, , kind]) => kind === id);
  if (!target) throw new Error(`Example missing ${id}`);
  const notes = [];
  if (ron.startsWith("// ")) notes.push(ron.split("\n")[0].slice(3));
  if (/core\.io\.(midi-|key-state)|core\.control\.keyboard/.test(ron)) notes.push("The demo plays the notes for you.");
  if (ron.includes("core.io.audio-in")) notes.push("A pulsing tone stands in for the microphone.");
  if (id === "core.logic.memory") notes.push("The demo presses the button for you.");
  // The generated guide names each widget's parameter. The player filters
  // out any controls hidden by the mode the example uses.
  if (id.startsWith("core.display.")) return { title, controls: [], note: notes.join(" ") };
  const panel = body.split("<!-- Hand-written")[0];
  const widgets = /^- (Knob|Fader|Number): \*\*(.+?)\*\* \(`([\w.-]+)`\)/gm;
  const controls = [...panel.matchAll(widgets)]
    .sort((a, b) => Number(a[1] === "Number") - Number(b[1] === "Number"))
    .map(([, , name, param]) => ({ name, module: Number(target[1]), param }));
  // A crossing grid lists each cell's level on a line of its own; the
  // levels become sliders, and the mutes, like toggles, do not.
  const levels = /^ {2}- Level: \*\*(.+?)\*\* \(`([\w.-]+)`\)/gm;
  controls.push(...[...panel.matchAll(levels)].map(([, name, param]) => ({ name, module: Number(target[1]), param })));
  return { title, controls, note: notes.join(" ") };
}
