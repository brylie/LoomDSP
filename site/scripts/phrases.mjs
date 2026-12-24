// Some guides teach with a steady test signal. These listening versions keep
// the signal path and give the free pitch inputs a shared melody.
const melodies = new Set([
  "control.button", "control.macro", "control.xy-pad", "display.meter", "display.scope",
  "display.spectrum", "filter.biquad", "filter.hilbert", "io.audio-out", "level.amplifier",
  "level.clamp", "level.constant", "level.factor-offset", "level.remap", "math.constant",
  "math.convert", "math.multiply", "math.subtract", "mix.crossfade", "mix.join",
  "mix.mid-side-join", "mix.mid-side-split", "mix.mixer", "mix.split", "mix.width",
  "mod.curve", "mod.lfo", "osc.additive", "osc.pulse", "osc.saw", "osc.sine",
  "osc.triangle", "osc.wavetable", "phase.generator", "phase.ratio", "phase.reverse",
  "phase.shift", "phase.wrap", "route.distributor", "route.mute",
]);

// Where pitch already comes from the example or the source is noise, only
// shape the level. A MIDI example follows the gate of its own notes.
const contours = new Set([
  "clock.counter", "display.number", "display.xy", "filter.all-pass-stage",
  "filter.crossover", "filter.eq", "filter.formant", "filter.ladder", "filter.multimode",
  "filter.one-pole", "filter.slope", "level.slew", "math.add", "math.divide",
  "mod.envelope-follower", "mod.sample-hold", "osc.noise", "phase.trigger",
  "pitch.constant", "route.one-sample-delay", "voice.merge", "voice.split",
]);

/** Extend only the listed flat examples. Check their connection points here.
 * The CLI loads and validates the whole result before drawing its map. */
export function phrase(id, ron) {
  const name = id.slice("core.".length);
  const melody = melodies.has(name);
  if (!melody && !contours.has(name)) return ron;

  const modules = [...ron.matchAll(/PatchModule\(id: (\d+), kind: "core\.([^@]+)@/g)];
  const find = (kind) => modules.find(([, , type]) => type === kind)?.[1];
  const out = find("io.audio-out");
  const midi = find("io.midi-note");
  const end = `to: (${out}, "in")`;
  if (!out || ron.split(end).length !== 2 || ron.includes("subpatches:")) {
    throw new Error(`Expected one output cable on ${id}`);
  }
  const clock = 1 + Math.max(...modules.map(([, number]) => Number(number)));
  const notes = clock + 1;
  const envelope = clock + 2;
  const amp = clock + 3;
  const sources = modules.filter(([, number, kind]) =>
    (kind.startsWith("osc.") || kind === "phase.generator") &&
    !ron.includes(`to: (${number}, "phase")`) && !ron.includes(`to: (${number}, "pitch")`));
  if (melody && (!sources.length || midi)) throw new Error(`Check the pitch inputs on ${id}`);

  const extra = [];
  const cables = [];
  if (!midi) {
    extra.push(`PatchModule(id: ${clock}, kind: "core.gate.euclidean@1", params: {"hits": 3}),`);
  }
  if (melody) {
    extra.push(`PatchModule(id: ${notes}, kind: "core.seq.markov@1", params: {"source": "Clock", "style": "Song", "lowest": -12, "span": 17, "seed": ${clock}}),`);
    cables.push(`PatchCable(from: (${clock}, "trigger"), to: (${notes}, "clock")),`);
    for (const [, number] of sources) {
      cables.push(`PatchCable(from: (${notes}, "pitch"), to: (${number}, "pitch")),`);
    }
    if (name === "math.subtract") cables.push(`PatchCable(from: (${notes}, "gate"), to: (${find("mod.envelope")}, "gate")),`);
  }
  const gate = midi ?? clock;
  extra.push(
    `PatchModule(id: ${envelope}, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.012, "decay": 0.48}),`,
    `PatchModule(id: ${amp}, kind: "core.level.amplifier@1", params: {"gain": 0.38}),`,
  );
  cables.push(
    `PatchCable(from: (${gate}, "gate"), to: (${envelope}, "gate")),`,
    `PatchCable(from: (${envelope}, "out"), to: (${amp}, "level")),`,
    `PatchCable(from: (${amp}, "out"), ${end}),`,
  );
  const intro = melody ? "A changing melody replaces the steady test tone." : "A soft envelope shapes the sound into short phrases.";
  const note = ron.startsWith("// ") ? ron.split("\n")[0].slice(3) + " " : "";
  const result = ron.replace(/^\/\/ [^\n]*\n/, "").replace(end, `to: (${amp}, "in")`)
    .replace("modules: [", `modules: [\n        ${extra.join("\n        ")}`)
    .replace("cables: [", `cables: [\n        ${cables.join("\n        ")}`);
  return `// ${note}${intro}\n${result}`;
}
