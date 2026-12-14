// Every conformance vector (../tests/conformance/*.json) through a build of `decide`: the wasm, instantiated, or the
// JavaScript wasm2js wrote, imported. Usage: node conformance.mjs <decide.wasm | decide.js> [vectors directory]
import assert from 'node:assert/strict';
import { readFile, readdir } from 'node:fs/promises';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { bind } from './call.mjs';

const [build, dir = new URL('../tests/conformance/', import.meta.url).pathname] = process.argv.slice(2);
if (!build) throw new Error('usage: node conformance.mjs <decide.wasm | decide.js> [vectors directory]');
const exports = build.endsWith('.wasm')
  ? (await WebAssembly.instantiate(await readFile(build))).instance.exports
  : await import(pathToFileURL(resolve(build)).href);
const decide = bind(exports);
let n = 0;
for (const file of (await readdir(dir)).filter((f) => f.endsWith('.json')).sort()) {
  for (const { name, input, answer } of JSON.parse(await readFile(`${dir}/${file}`, 'utf8'))) {
    assert.deepEqual(decide(input), answer, `${file}: ${name}`);
    n++;
  }
}
console.log(`conformance: ${n} vectors answered alike by ${build}`);
