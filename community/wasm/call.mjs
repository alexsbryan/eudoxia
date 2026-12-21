// The lean group engine (src/lib.rs `group_*`) over either build's exports: the wasm instance's, or the module wasm2js
// wrote. `{layers: {facts, offer}}` to the two layers, `{check: {facts, offer, use}}` to the decision,
// `{check_lend: {facts, lend, group, use}}`, `{walk: {lend, facts, sent}}`. The answer's `ok`, or eudoxia's refusal
// thrown, never defaulted. It moves bytes and nothing else; every answer is eudoxia's `group::facts_json`.
export function bindGroup(exports) {
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  return function group(request) {
    const bytes = enc.encode(JSON.stringify(request));
    const at = exports.group_input(bytes.length);
    // Read `buffer` fresh each time: a grown memory is a new buffer.
    new Uint8Array(exports.memory.buffer, at, bytes.length).set(bytes);
    const len = exports.group_call();
    const answer = JSON.parse(dec.decode(new Uint8Array(exports.memory.buffer, exports.group_output(), len)));
    if ('error' in answer) throw new Error(`group: ${answer.error}`);
    return answer.ok;
  };
}
