// Use the same engine for static readouts and live playback. Build-time reads
// run synchronously. Each open replaces the patch and its control indices.
import { readFileSync } from "node:fs";

const engine = new WebAssembly.Module(readFileSync("public/player/kudelma_web.wasm"));
const kudelma = new WebAssembly.Instance(engine).exports;

/** Open a patch and expose the same operations as the audio worklet. */
export function inspect(patch, example = false) {
  const write = (bytes) => {
    const start = kudelma.web_text(bytes.length);
    new Uint8Array(kudelma.memory.buffer, start, bytes.length).set(bytes);
    return bytes.length;
  };
  const read = (size) => Buffer.from(kudelma.memory.buffer, kudelma.web_text(0), size).toString();
  const open = example ? kudelma.web_open_example : kudelma.web_open;
  const refused = open(write(patch), 48000);
  if (refused) throw new Error(read(refused));
  return {
    control(module, param) {
      const id = kudelma.web_control(module, write(Buffer.from(param)));
      if (id === -1 && !example) throw new Error(`Missing ${param} on module ${module}`);
      return id;
    },
    position: kudelma.web_position,
    value: (id) => read(kudelma.web_value(id)),
    run() {
      const at = kudelma.web_run();
      return new Float32Array(kudelma.memory.buffer, at, 256);
    },
  };
}

/** The exact slider positions and formatted values saved in the patch. */
export function preview(path, controls, example = false) {
  const patch = inspect(readFileSync(`public/${path}`), example);
  const settings = [];
  for (const control of controls) {
    const id = patch.control(control.module, control.param);
    if (id === -1) continue;
    settings.push({ ...control, position: patch.position(id), value: patch.value(id) });
    if (example && settings.length === 4) break;
  }
  return settings;
}
