// One function, `decide(request) -> answer`, over either build's exports: the wasm instance's, or the module wasm2js
// wrote. It moves bytes and nothing else; every answer is eudoxia's `lend::house::decide_json` (src/lib.rs).
export function bind(exports) {
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  return function decide(request) {
    const bytes = enc.encode(typeof request === 'string' ? request : JSON.stringify(request));
    const at = exports.decide_input(bytes.length);
    // Read `buffer` fresh each time: a grown memory is a new buffer.
    new Uint8Array(exports.memory.buffer, at, bytes.length).set(bytes);
    const len = exports.decide_call();
    return JSON.parse(dec.decode(new Uint8Array(exports.memory.buffer, exports.decide_output(), len)));
  };
}
