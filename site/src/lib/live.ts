// Opens a patch in the real engine (docs/design/web-player.md). The front
// page's player and the library's Play buttons share it.

/** What a slider shows: its place, and its value in the app's words. */
export type State = { index: number; position: number; value: Uint8Array };

/** A parameter of a module at the patch's top level, by the file's IDs. */
export type Control = { module: number; param: string };

/** A patch that is ready to sound. */
export type Live = { node: AudioWorkletNode; level: GainNode; states: State[] };

/** How loud a patch plays: a little under full level. */
export const LEVEL = 0.7;

/**
 * How much sound the browser is asked to keep ready, in seconds. A phone's
 * processor has short stalls, and each one longer than this is a click. The
 * browser's own "playback" setting was only 23 ms in Chromium, and this gives
 * 186 ms. The price is that a slider is heard that much later.
 */
const BUFFER = 0.2;

/** An audio output for a patch. Make it inside a click, or some browsers keep it silent. */
export const output = () => new AudioContext({ latencyHint: BUFFER });

/**
 * Fades `level` out so the stop does not click, then calls `after`. It waits
 * until the buffered sound has been heard, or the fade itself would be cut.
 */
export function fadeOut(context: AudioContext, level: GainNode, after: () => void) {
  level.gain.setTargetAtTime(0, context.currentTime, 0.02);
  const buffered = Math.max(context.baseLatency ?? 0, context.outputLatency ?? 0);
  setTimeout(after, 150 + buffered * 1000);
}

const base = import.meta.env.BASE_URL;

async function bytes(url: string, signal: AbortSignal) {
  const reply = await fetch(url, { signal });
  if (!reply.ok) throw new Error(`${url}: ${reply.status}`);
  return new Uint8Array(await reply.arrayBuffer());
}

/**
 * Loads the engine and a library or example patch into `context`, and resolves when the
 * patch is ready. The caller connects `level`. An aborted load throws.
 * `failed` is called when the patch stops working after that.
 */
export async function open(
  context: AudioContext,
  stem: string,
  controls: Control[],
  signal: AbortSignal,
  turned: (state: State) => void,
  failed: (reason: string) => void,
  example = false,
): Promise<Live> {
  const [engine, patch] = await Promise.all([
    bytes(`${base}player/kudelma_web.wasm`, signal),
    bytes(`${base}${example ? "examples" : "library/patches"}/${stem}.ron`, signal),
    context.audioWorklet.addModule(`${base}player/worklet.js`),
  ]);
  signal.throwIfAborted();
  const encoder = new TextEncoder();
  const node = new AudioWorkletNode(context, "kudelma-patch", {
    numberOfInputs: 0,
    outputChannelCount: [2],
    processorOptions: {
      engine,
      patch,
      example,
      controls: controls.map(({ module, param }) => ({ module, param: encoder.encode(param) })),
    },
  });
  const level = new GainNode(context, { gain: LEVEL });
  node.connect(level);
  const states = await new Promise<State[]>((resolve, reject) => {
    const fail = (reason: string) => {
      reject(new Error(reason));
      failed(reason);
    };
    signal.addEventListener("abort", () => reject(signal.reason));
    node.onprocessorerror = () => fail("the audio thread stopped");
    node.port.onmessage = ({ data }) => {
      if (data.ready) resolve(data.ready);
      if (data.turned) turned(data.turned);
      if (data.refused) reject(new Error(new TextDecoder().decode(data.refused)));
      if (data.failed) fail(data.failed);
    };
  });
  return { node, level, states };
}
