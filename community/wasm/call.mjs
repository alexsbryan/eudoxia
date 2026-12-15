// `decide(request) -> answer` and canon's `call(request) -> answer`, over either build's exports: the wasm instance's,
// or the module wasm2js wrote. They move bytes and nothing else; every answer is eudoxia's `lend::house::decide_json`
// or canon-core's (src/lib.rs, src/canon.rs).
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

// canon's own calls (src/canon.rs): the answer's `ok`, or canon's refusal thrown, never defaulted.
export function bindCanon(exports) {
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  return function call(request) {
    const bytes = enc.encode(JSON.stringify(request));
    const at = exports.canon_input(bytes.length);
    new Uint8Array(exports.memory.buffer, at, bytes.length).set(bytes);
    const len = exports.canon_call();
    const answer = JSON.parse(dec.decode(new Uint8Array(exports.memory.buffer, exports.canon_output(), len)));
    if ('error' in answer) throw new Error(`canon: ${answer.error}`);
    return answer.ok;
  };
}
