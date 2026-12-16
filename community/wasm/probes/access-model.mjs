// house-review's access-model probe (svrn-docs, eudoxia-access-model-report/access-model-0753985.mjs) on the lean
// engine: the same 23 comparisons, each side built as the Group rules page would write it now (one typed proposal per
// setting) and judged by `fold` + `check` from a build. The expected answers are kept as written; the old reason
// names are read as the lean ones (`over_lender` is the owner's most, `over_owner`).
//
//   node access-model.mjs <native> <decide.wasm | decide.js>   (native: run.sh's executable, which mints each act)
//
// Changed with the format, never the expectation:
// - an office written without `grant` (joint) is two jobs and one `together` of them; `grant: alone` is a job alone;
// - Terms.together is a `together`;
// - a thing is named by its stable id. A decision written by name has no lean counterpart (operator decision 5: no
//   name-wide scope); those two comparisons are reported as unrepresented, never passed.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { bindGroup } from '../call.mjs';
import { groupRecord, minter } from './record.mjs';

const [native, build] = process.argv.slice(2);
if (!build) throw new Error('usage: node access-model.mjs <native> <decide.wasm | decide.js>');
const exports = build.endsWith('.wasm')
  ? (await WebAssembly.instantiate(await readFile(build))).instance.exports
  : await import(pathToFileURL(resolve(build)).href);
const mint = minter(native);
const group = bindGroup(exports);
const X = 'ana-key/films-1';
const Y = 'bo-key/catalogue-7';
const offerOf = (thing, extra = {}) => ({ thing, at_once: 5, guests: true,
  ops: { feature: { amount: { unit: 'days', most: 3 } }, ...extra } });

// The vendored base (taking_up "2 A: the edit as curator"): Kim the curator of X, who may feature.
function base() {
  const g = groupRecord(mint, ['Ana', 'Bo', 'Cy', 'Kim', 'Dee']);
  g.put(1000, 'Ana', { op: 'ratification', text: 'Most of you agree.', rule: { rule: 'majority' } });
  g.carry = (value, t) => {
    const id = g.propose(t, 'Ana', value);
    g.yes(t + 10, 'Bo', id);
    g.yes(t + 20, 'Cy', id);
    return id;
  };
  const curator = g.carry({ job: { thing: X, name: 'curator', may: ['feature'], takes: 'named' } }, 1100);
  g.carry({ seat: { job: curator, member: 'kim-key' } }, 1300);
  g.jobs = { curator };
  return g;
}
function withEditor(operation, member = 'kim-key', grant = null) {
  const g = base();
  const editor = g.carry({ job: { thing: X, name: 'editor', may: [operation], takes: 'named' } }, 1700);
  g.carry({ seat: { job: editor, member } }, 1900);
  // Written before alternatives: two offices keeping one operation grant it only together.
  if (operation === 'feature' && grant !== 'alone') {
    g.carry({ together: { thing: X, op: 'feature', jobs: ['curator', 'editor'] } }, 1950);
  }
  return g;
}
function withTogether(g) {
  g.carry({ together: { thing: X, op: 'feature', jobs: ['curator', 'editor'] } }, 2000);
  return g;
}

const reasons = { over_lender: 'over_owner', over_house: 'over_group' };
let checks = 0, failed = 0, unrepresented = 0;
function check(label, g, { jobs = ['curator'], op = { op: 'feature', amount: { unit: 'days', value: 1 } }, thing = X,
  ops = {}, who = 'kim-key' } = {}, expected) {
  const { state } = group({ fold: { record: g.record, at: 2100 } });
  const use = { who: { member: who }, thing, jobs: jobs.map((job) => ({ job })), op };
  const d = group({ check: { state, offer: offerOf(thing, ops), use } });
  const actual = d.decision === 'permit' ? 'permitted' : `${d.decision}/${d.reason}`;
  const [want, why] = expected.split('/');
  const pass = want === 'blocked' ? d.decision !== 'permit'
    : want === 'permitted' ? d.decision === 'permit'
    : d.decision === want && d.reason === (reasons[why] ?? why);
  checks++;
  if (!pass) failed++;
  console.log(pass ? 'passed' : 'FAILED', label, '| expected', expected, '| got', actual);
}
function cannot(label, expected, why) {
  checks++;
  unrepresented++;
  console.log('UNREPRESENTED', label, '| expected', expected, '|', why);
}

const roles = (...jobs) => ({ jobs });
const other = withEditor('list');
const joint = withEditor('feature');
const both = withEditor('feature', 'kim-key', 'alone');
const together = withTogether(withEditor('feature', 'kim-key', 'alone'));
check('curator alone before adding editor', base(), roles('curator'), 'permitted');
check('unrelated editor grant', other, roles('curator'), 'permitted');
check('editor only grants list', other, roles('editor'), 'blocked');
check('joint, curator only', joint, roles('curator'), 'blocked');
check('joint, editor only', joint, roles('editor'), 'blocked');
check('either role, curator active', both, roles('curator'), 'permitted');
check('either role, editor active', both, roles('editor'), 'permitted');
check('joint, both active', joint, roles('curator', 'editor'), 'permitted');
check('together, editor only', together, roles('editor'), 'blocked');
check('together, both active', together, roles('curator', 'editor'), 'permitted');
check('neither active', both, roles(), 'blocked');
check('both still subject to owner', both,
  { ...roles('curator', 'editor'), op: { op: 'feature', amount: { unit: 'days', value: 4 } } }, 'refused/over_lender');

// Identity: Kim's edit is granted for X by its id, so a rename keeps it (the name is not in the use at all) and a
// thing lent under the same name in its place does not.
check('original X', base(), { thing: X }, 'permitted');
check('unrelated Y', base(), { thing: Y }, 'blocked');
check('X renamed', base(), { thing: X }, 'permitted');
check('Y using the old name', base(), { thing: Y }, 'blocked');
cannot('by name: X', 'permitted', 'a decision by name: no name-wide scope (decision 5)');
cannot('by name: Y using the old name', 'permitted', 'a decision by name: no name-wide scope (decision 5)');

const list = { op: 'list' };
check('list with no arguments', other, { ...roles('editor'), op: list, ops: { list: 'no_amount' } }, 'permitted');
check('list under the wrong role', other, { ...roles('curator'), op: list, ops: { list: 'no_amount' } },
  'refused/not_activated');
check('feature missing required days', base(), { op: { op: 'feature' } }, 'refused/malformed');
check('both assigned, only curator grants feature', other, roles('curator', 'editor'), 'permitted');
check('editor assigned to another person', withEditor('list', 'ana-key'), roles('curator', 'editor'), 'blocked');

console.log(checks, 'comparisons,', checks - failed - unrepresented, 'passed,', failed, 'failed,', unrepresented,
  'unrepresented');
assert.equal(failed, 0);
process.exitCode = failed ? 1 : 0;
