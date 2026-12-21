// Every facts vector (../tests/conformance/facts.json) through a build of the engine: the wasm, instantiated, or the
// JavaScript wasm2js wrote, imported. Each use checked against the group's decided facts.
// Usage: node conformance.mjs <decide.wasm | decide.js> [facts.json]
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { bindGroup } from './call.mjs';

const [build, file = new URL('../tests/conformance/facts.json', import.meta.url).pathname] = process.argv.slice(2);
if (!build) throw new Error('usage: node conformance.mjs <decide.wasm | decide.js> [facts.json]');
const exports = build.endsWith('.wasm')
  ? (await WebAssembly.instantiate(await readFile(build))).instance.exports
  : await import(pathToFileURL(resolve(build)).href);
const group = bindGroup(exports);
const { vectors } = JSON.parse(await readFile(file, 'utf8'));
for (const { name, input, answer } of vectors) {
  assert.deepEqual(group({ check: input }), answer, name);
}
assert.throws(() => group({ check: {} }), /group: /);
console.log(`conformance: ${vectors.length} vectors answered alike by ${build}`);
