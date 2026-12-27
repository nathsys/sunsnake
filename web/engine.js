// Loads the engine and calls it with text, in the page as well as in the worker.
export async function load(print) {
  const decoder = new TextDecoder();
  let memory;
  const page = {
    now: () => performance.now(),
    print: (at, length) => print(decoder.decode(new Uint8Array(memory.buffer, at, length))),
  };
  const { instance } = await WebAssembly.instantiateStreaming(fetch('sunsnake.wasm'), { page });
  const { input, run, position, line, neurons, outputs, inputs } = instance.exports;
  memory = instance.exports.memory;
  const call = (f) => (text) => {
    const bytes = new TextEncoder().encode(text);
    new Uint8Array(memory.buffer, input(), bytes.length).set(bytes);
    f(bytes.length);
  };
  return { run: call(run), position: call(position), line: call(line), neurons: call(neurons), outputs, inputs };
}
