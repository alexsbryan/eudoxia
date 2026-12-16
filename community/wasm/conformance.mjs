// Every conformance vector (../tests/conformance/*.json) through a build of `decide`: the wasm, instantiated, or the
// JavaScript wasm2js wrote, imported. Usage: node conformance.mjs <decide.wasm | decide.js> [vectors directory]
import assert from 'node:assert/strict';
import { readFile, readdir } from 'node:fs/promises';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { bind, bindCanon, bindGroup, bindRecord } from './call.mjs';

const [build, dir = new URL('../tests/conformance/', import.meta.url).pathname] = process.argv.slice(2);
if (!build) throw new Error('usage: node conformance.mjs <decide.wasm | decide.js> [vectors directory]');
const exports = build.endsWith('.wasm')
  ? (await WebAssembly.instantiate(await readFile(build))).instance.exports
  : await import(pathToFileURL(resolve(build)).href);
const decide = bind(exports);
const record = bindRecord(exports);
const group = bindGroup(exports);
// group.json's are the lean engine's: each record folded, then its use checked against that state.
const GROUP = 'group.json';
const grouped = ({ fold, offer, use }) => group({ check: { state: group({ fold }).state, offer, use } });
// entries.json's are a house's raw record, read or decided (`record`); every other file's, `decide`'s.
const RECORDS = 'entries.json';
const recorded = (input) => {
  try {
    return { ok: record(input) };
  } catch (e) {
    return { error: e.message.replace(/^record: /, '') };
  }
};
let n = 0;
for (const file of (await readdir(dir)).filter((f) => f.endsWith('.json')).sort()) {
  for (const { name, input, answer } of JSON.parse(await readFile(`${dir}/${file}`, 'utf8'))) {
    const got = file === RECORDS ? recorded(input) : file === GROUP ? grouped(input) : decide(input);
    assert.deepEqual(got, answer, `${file}: ${name}`);
    n++;
  }
}
// canon's own calls from the same build: every vector's acts minted again as canon mints them, byte for byte.
const call = bindCanon(exports);
let m = 0;
for (const file of (await readdir(dir)).filter((f) => f.endsWith('.json') && f !== RECORDS && f !== GROUP).sort()) {
  for (const { input } of JSON.parse(await readFile(`${dir}/${file}`, 'utf8'))) {
    for (const a of [...(input.slice?.members ?? []), ...(input.slice?.acts ?? [])]) {
      const { id: _i, v: _v, ts_unix, actor, refs: _r, sig: _s, ...kind } = a;
      assert.deepEqual(JSON.parse(call({ call: 'act', kind, ts_unix, actor })), a, `${file}: ${a.id}`);
      m++;
    }
  }
}
assert.throws(() => call({ call: 'derive', acts: '{"v":99}' }), /canon: /);
assert.throws(() => record({ call: 'read' }), /record: /);
assert.throws(() => group({ check: {} }), /group: /);
console.log(`conformance: ${n} vectors answered alike, and ${m} of their acts minted alike, by ${build}`);
