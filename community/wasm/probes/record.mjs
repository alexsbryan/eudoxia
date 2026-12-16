// A group's record as a carrier hands it to a page, built for the probes: each act minted by canon (`bindCanon`), each
// an entry of its writer's, by first key. Synthetic, in memory.
export function groupRecord(canon, people, { group = 'elm', app = 'group-rules' } = {}) {
  const key = (name) => name.toLowerCase() + '-key';
  const record = {
    group, app, entries: [], gaps: [],
    spans: people.map((person) => ({ person, person_key: key(person), joined: null, left: null })),
  };
  function put(ts_unix, person, kind) {
    const act = JSON.parse(canon({ call: 'act', actor: 'human:' + key(person), ts_unix, kind }));
    const seq = record.entries.filter((e) => e.person === person).length + 1;
    const { op, ...rest } = kind;
    record.entries.push({
      id: 'entry-' + record.entries.length, actor: key(person), person, person_key: key(person), seq, ts_unix,
      payload: { app, kind: 'act', act: { op, ...rest }, refs: 2 },
    });
    return act.id;
  }
  const SETTING = 'eudoxia.group-setting/1 ';
  const propose = (ts, person, value, scope) => put(ts, person, {
    op: 'assert', text: SETTING + JSON.stringify(scope ? { scope, value } : { value }),
  });
  const yes = (ts, person, about) => put(ts, person, { op: 'position', about, pull: 'toward', because: '' });
  return { record, put, propose, yes, key };
}
