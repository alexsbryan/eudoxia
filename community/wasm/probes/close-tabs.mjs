// close-tabs (house-review, round 2), for the lean format: the procedure (most of us) is in force at t=1000; Ada files
// one typed ballot, "Films: up to 2 at once", under it, and Dee agrees. The door must refuse the third viewer as soon
// as Dee's yes is recorded, with no later write by anyone, and while it waits the page says what is still pending.
// Every answer is the record and the time alone, and the same from each build given: native (a line-in, line-out
// executable over `group_json`), the wasm, and the JavaScript wasm2js wrote.
//
//   node close-tabs.mjs <native executable> <decide.wasm> <decide.js>
//
// Kept from the original: the stages, the clock (5000), the counts (one in, two in) and the positive control (the
// third refused once the ballot carries). Changed with the format: there is no compound opt-in ballot, so the first
// stage (only the procedure recorded) promises no places, and its third viewer is admitted (lean plan §3.2).
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { bindCanon, bindGroup } from '../call.mjs';
import { groupRecord } from './record.mjs';

const [native, ...builds] = process.argv.slice(2);
if (!native || builds.length === 0) throw new Error('usage: node close-tabs.mjs <native> <decide.wasm | decide.js>...');
const load = async (b) => b.endsWith('.wasm')
  ? (await WebAssembly.instantiate(await readFile(b))).instance.exports
  : await import(pathToFileURL(resolve(b)).href);
const engines = await Promise.all(builds.map(load));
const canon = bindCanon(engines[0]);
const groups = engines.map(bindGroup);
const requests = [];
// Every build answers alike; the native one is asked the same requests afterwards, line by line.
const group = (asked) => {
  // Captured as asked: the record grows after.
  const request = structuredClone(asked);
  const answers = groups.map((g) => g(request));
  answers.forEach((a, i) => assert.deepEqual(a, answers[0], `${builds[i]} answers as ${builds[0]}`));
  requests.push({ request, answer: answers[0] });
  return answers[0];
};

const { record, put, propose, yes, key } = groupRecord(canon, ['Ada', 'Dee', 'Kim']);
const films = 'ada-key/films-1';
const offer = { thing: films, at_once: 5, guests: true, ops: { feature: { amount: { unit: 'days', most: 3 } } } };
const at = 5000;
// The door: a viewer is let in while fewer than each layer's number are in already.
function viewer(state, count) {
  const d = group({ check: { state, offer, use: { who: { member: key('Kim') }, thing: films } } });
  if (d.decision !== 'permit') return d;
  const n = [d.layers.owner.at_once, d.layers.group.at_once].filter((x) => x != null);
  return count >= Math.min(...n) ? { decision: 'refused', reason: 'full' } : { decision: 'permit' };
}
const out = [];
function examine(stage) {
  const { state } = group({ fold: { record, at } });
  const ballot = state.proposals.find((p) => p.setting);
  const one = viewer(state, 1);
  const two = viewer(state, 2);
  assert.deepEqual(one, { decision: 'permit' });
  console.log(JSON.stringify({ stage, entries: record.entries.length, at, ballot: ballot?.state.state ?? null,
    pending: ballot?.needs ?? null, second: one, third: two }));
  out.push({ two, ballot });
}
put(1000, 'Ada', { op: 'ratification', text: 'Most of you agree.', rule: { rule: 'majority' } });
examine('procedure recorded, nothing else');
const id = propose(1200, 'Ada', { limit: { thing: films, at_once: 2 } });
examine('one typed ballot filed by the proposer');
yes(1210, 'Dee', id);
examine("the voter's yes, nothing after");

assert.deepEqual(out[0].two, { decision: 'permit' }, 'no ballot yet: nothing promised');
assert.deepEqual(out[1].ballot.needs, { yeses: 1, from: ['dee-key', 'kim-key'] }, 'the page says what is pending');
assert.deepEqual(out[1].two, { decision: 'permit' }, 'filed, not agreed');
assert.deepEqual(out[2].two, { decision: 'refused', reason: 'full' }, 'refused from the last yes, every tab closed');

const lines = execFileSync(native, [], { input: requests.map((r) => JSON.stringify(r.request)).join('\n') + '\n',
  encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 }).trim().split('\n');
assert.equal(lines.length, requests.length);
lines.forEach((line, i) => assert.deepEqual(JSON.parse(line).ok, requests[i].answer, `native ${i}`));
console.log(`close-tabs: passed; ${requests.length} answers alike from native and ${builds.join(', ')}`);
