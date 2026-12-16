// `decide(request) -> answer`, a house's raw record read or decided by `record(request) -> answer`, and canon's
// `call(request) -> answer`, over either build's exports: the wasm instance's, or the module wasm2js wrote. They move
// bytes and nothing else; every answer is eudoxia's `lend::house::decide_json` or `record_json`, or canon-core's
// (src/lib.rs, src/canon.rs).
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

// A house's raw record (src/lib.rs `record_*`): `{call: 'read', record, room}` to what `decide` reads and each entry as
// read, or `{call: 'decide', record, room, at, question, caution, remembered}` to the answer, caution's and what to
// remember next. The answer's `ok`, or eudoxia's refusal thrown, never defaulted.
export function bindRecord(exports) {
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  return function record(request) {
    const bytes = enc.encode(JSON.stringify(request));
    const at = exports.record_input(bytes.length);
    new Uint8Array(exports.memory.buffer, at, bytes.length).set(bytes);
    const len = exports.record_call();
    const answer = JSON.parse(dec.decode(new Uint8Array(exports.memory.buffer, exports.record_output(), len)));
    if ('error' in answer) throw new Error(`record: ${answer.error}`);
    return answer.ok;
  };
}

// The lean engine (src/lib.rs `group_*`): `{fold: {record, at, learned, caution}}` to `{state, learned}`,
// `{layers: {state, offer}}` to the two layers, `{check: {state, offer, use}}` to the decision. The answer's `ok`, or
// eudoxia's refusal thrown, never defaulted.
export function bindGroup(exports) {
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  return function group(request) {
    const bytes = enc.encode(JSON.stringify(request));
    const at = exports.group_input(bytes.length);
    new Uint8Array(exports.memory.buffer, at, bytes.length).set(bytes);
    const len = exports.group_call();
    const answer = JSON.parse(dec.decode(new Uint8Array(exports.memory.buffer, exports.group_output(), len)));
    if ('error' in answer) throw new Error(`group: ${answer.error}`);
    return answer.ok;
  };
}
