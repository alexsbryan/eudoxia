// Every lean vector (../tests/conformance/group.json) through a build of the engine: the wasm, instantiated, or the
// JavaScript wasm2js wrote, imported. Each record folded, then its use checked against that state.
// Usage: node conformance.mjs <decide.wasm | decide.js> [group.json]
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { bindGroup } from './call.mjs';

const [build, file = new URL('../tests/conformance/group.json', import.meta.url).pathname] = process.argv.slice(2);
if (!build) throw new Error('usage: node conformance.mjs <decide.wasm | decide.js> [group.json]');
const exports = build.endsWith('.wasm')
  ? (await WebAssembly.instantiate(await readFile(build))).instance.exports
  : await import(pathToFileURL(resolve(build)).href);
const group = bindGroup(exports);
const { vectors } = JSON.parse(await readFile(file, 'utf8'));
for (const { name, input, answer } of vectors) {
  const { fold, offer, use } = input;
  assert.deepEqual(group({ check: { state: group({ fold }).state, offer, use } }), answer, name);
}
assert.throws(() => group({ check: {} }), /group: /);
console.log(`conformance: ${vectors.length} vectors answered alike by ${build}`);
