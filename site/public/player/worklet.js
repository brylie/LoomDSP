// Runs a patch on the browser's audio thread (docs/design/web-player.md).
// One WebAssembly instance holds the whole engine (ADR-0003). This scope has
// no TextEncoder or TextDecoder, so text arrives and leaves as bytes.
const NONE = 0xffffffff;

class Patch extends AudioWorkletProcessor {
  constructor({ processorOptions }) {
    super();
    this.kudelma = null;
    this.port.onmessage = ({ data }) => this.turn(data);
    this.open(processorOptions).catch((error) => this.fail(String(error)));
  }

  async open({ engine, patch, controls, example }) {
    const { instance } = await WebAssembly.instantiate(engine);
    const kudelma = instance.exports;
    const open = example ? kudelma.web_open_example : kudelma.web_open;
    const refused = open(this.write(kudelma, patch), sampleRate);
    if (refused) {
      this.port.postMessage({ refused: this.read(kudelma, refused) });
      return;
    }
    this.controls = controls.map(({ module, param }) => kudelma.web_control(module, this.write(kudelma, param)) >>> 0);
    if (this.controls.includes(NONE)) throw new Error("a control is not in the patch");
    this.port.postMessage({ ready: this.controls.map((_, index) => this.state(kudelma, index)) });
    this.kudelma = kudelma;
  }

  write(kudelma, bytes) {
    const at = kudelma.web_text(bytes.length);
    new Uint8Array(kudelma.memory.buffer, at, bytes.length).set(bytes);
    return bytes.length;
  }

  read(kudelma, length) {
    return new Uint8Array(kudelma.memory.buffer, kudelma.web_text(0), length).slice();
  }

  state(kudelma, index) {
    const control = this.controls[index];
    return { index, position: kudelma.web_position(control), value: this.read(kudelma, kudelma.web_value(control)) };
  }

  turn({ index, position }) {
    if (!this.kudelma) return;
    try {
      this.kudelma.web_turn(this.controls[index], position);
      this.port.postMessage({ turned: this.state(this.kudelma, index) });
    } catch (error) {
      this.fail(String(error));
    }
  }

  fail(reason) {
    this.kudelma = null;
    this.port.postMessage({ failed: reason });
  }

  process(_, [output]) {
    if (!this.kudelma) return true;
    try {
      const at = this.kudelma.web_run();
      const samples = new Float32Array(this.kudelma.memory.buffer, at, 256);
      output[0].set(samples.subarray(0, 128));
      output[1]?.set(samples.subarray(128));
    } catch (error) {
      this.fail(String(error));
    }
    return true;
  }
}

registerProcessor("kudelma-patch", Patch);
