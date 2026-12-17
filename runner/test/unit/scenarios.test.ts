// Each scenario plays one thread and reads it three ways (helpers/routes.ts):
// on this runner, on another runner's thread from the Mac through Convex, and
// on the iPhone and the website. What a person sees (the card, its notes and
// pick, the follow-ups, the messages and their pictures) has to be the same
// on all three, or the difference has to be in KNOWN below with why. A
// decision card's notes (8 Nov) went missing on the way to another Mac with
// every test passing, as nothing compared the routes.
//
// A new feature that changes what a thread shows gets a scenario here. The
// agent building it writes it; it runs in the quick check in a second or two.
import { test } from 'node:test';
import { ProjectTaskStore } from '../../src/project-tasks-store.ts';
import { buildThreadbearTools } from '../../src/threadbear-mcp.ts';
import { taskRouter } from '../../src/handover.ts';
import { FakeClock } from '../../src/clock.ts';
import { nullLogger } from '../../src/log.ts';
import type { LabReviewLedger } from '../../src/protocol.ts';
import assert from 'node:assert/strict';
import { threeWays, type View } from '../helpers/routes.ts';
import { SCENARIOS } from '../helpers/scenario-list.ts';
import { phoneReviewScenario } from '../helpers/phone-review-scenario.ts';
import { tmpDir } from '../helpers/tmp.ts';
import { makePng } from '../helpers/png.ts';
import fs from 'node:fs';
import path from 'node:path';

test('phone reads review previews and submits a revision-checked answer through Convex', phoneReviewScenario);

type Route = 'relay' | 'phone';
type Field = 'recap' | 'needs' | 'asks' | 'next' | 'nextPick' | 'nextSuggested' | 'looseEnds' | 'review' | 'plans' | 'messages' | 'notes' | 'pictures' | 'failed' | 'origins' | 'waitState';

// Differences that are meant, each with why. A test below fails once one
// of these stops being a difference, so the list can't outlive its reason.
const KNOWN: { route: Route; field: Field; why: string }[] = [
  { route: 'phone', field: 'pictures', why: "phone:thread carries words only; the phone gets a message's pictures from phone:images." },
];


function pick(v: View, field: Field): unknown {
  switch (field) {
    case 'messages':
      return v.messages.map(({ role, text }) => ({ role, text }));
    case 'pictures':
      return v.messages.map((m) => m.pictures);
    case 'origins':
      return v.messages.map((m) => m.origin ?? null);
    default:
      return field === 'recap' || field === 'needs' || field === 'nextPick' || field === 'nextSuggested' || field === 'review' || field === 'waitState' ? (v[field] ?? null) : v[field];
  }
}
const FIELDS: Field[] = ['recap', 'needs', 'asks', 'next', 'nextPick', 'nextSuggested', 'looseEnds', 'review', 'plans', 'messages', 'notes', 'pictures', 'failed', 'origins', 'waitState'];
const known = (route: Route, field: Field) => KNOWN.find((k) => k.route === route && k.field === field);

for (const s of SCENARIOS) {
  test(`the same on every route: ${s.name}`, async () => {
    const { views, refused } = await threeWays(s.play);
    assert.deepEqual(refused, [], 'the backend took everything the runner sent');
    for (const route of ['relay', 'phone'] as const) {
      for (const field of FIELDS) {
        if (known(route, field)) continue;
        assert.deepEqual(pick(views[route], field), pick(views.here, field), `${field} differs on ${route === 'relay' ? 'another Mac (through Convex)' : 'the phone and website'}`);
      }
    }
  });
}

test('each known difference is still a difference, and says why', async () => {
  const all = await Promise.all(SCENARIOS.map((s) => threeWays(s.play)));
  for (const k of KNOWN) {
    assert.ok(k.why.trim().endsWith('.'), 'says why, as a sentence');
    const differs = all.some(({ views }) => JSON.stringify(pick(views[k.route], k.field)) !== JSON.stringify(pick(views.here, k.field)));
    assert.ok(differs, `${k.field} on ${k.route} is the same as here now: take it out of KNOWN`);
  }
});

// The same real backend as the route scenarios: a second pane already has
// every row except an older reply. Reopening it must restore that reply
// without replaying all the synthetic markers it already showed.
test('another Mac reopens a thread with only the reply its pane missed', async () => {
  const { relay, relayEvents, threadId, refused } = await threeWays((p) => {
    p.say('The earlier reply.');
    p.endTurn({ needs: 'nothing' });
    p.send('Carry on.');
    p.say('The latest reply.');
    p.endTurn({ needs: 'nothing' });
  });
  assert.deepEqual(refused, []);
  const missing = relayEvents.find((e) => e.type === 'assistant.text' && e.text === 'The earlier reply.');
  assert.ok(missing);
  const seen: [number, number][] = [];
  for (const seq of relayEvents.map((e) => Number(e.seq)).filter((seq) => seq !== missing.seq).sort((a, b) => a - b)) {
    const last = seen.at(-1);
    if (last && seq <= last[1] + 1) last[1] = Math.max(seq, last[1]);
    else seen.push([seq, seq]);
  }
  const reply = await relay.call(threadId, 'threads.subscribe', { afterSeq: Math.max(...relayEvents.map((e) => Number(e.seq))), relaySeen: seen }) as { events: Record<string, unknown>[] };
  assert.deepEqual(reply.events.map((e) => e.seq), [missing.seq]);
  assert.equal(reply.events[0]?.text, 'The earlier reply.');
});

// 17 Nov 2026: a picture pasted on one Mac into the other's thread reached
// it and showed as a message with no picture on the Mac it was pasted on.
// The runner that has the thread puts it up for the phone; the other Mac's
// relay gives the app the message with its pictures (backend API 87), and
// the file itself when the app asks its runner for it (files.read with that
// runner's id).
test("another Mac gets a message's pictures, and each file from the backend", async () => {
  const dir = tmpDir('tb-scenario-');
  const png = makePng(6, 4);
  const files = ['a.png', 'b.png'].map((name) => path.join(dir, name));
  for (const f of files) fs.writeFileSync(f, png);
  const { relay, relayEvents, runnerId, refused, views } = await threeWays((p) => {
    p.say('Ready.');
    p.endTurn({ needs: 'nothing' });
    // One placed in the words, one not.
    p.send('like [Picture 2] please', files.map((f) => ({ path: f, mediaType: 'image/png' })));
    p.say('Done.');
    p.endTurn({ needs: 'nothing' });
    // One picture, and a marker that is only words (Codex's review, 18 Nov).
    p.send('[Picture 1] and the literal token [Picture 2]', [{ path: files[0]!, mediaType: 'image/png' }]);
    p.say('Seen.');
    p.endTurn({ needs: 'nothing' });
  });
  assert.deepEqual(refused, []);
  const said = relayEvents.find((e) => e.type === 'user.message' && String(e.text).includes('please'))!;
  // The words as on the Mac that has the thread: no line counting the pictures.
  assert.equal(said.text, 'like [Picture 2] please');
  assert.deepEqual(views.relay.messages, views.here.messages);
  assert.deepEqual(views.relay.messages.map((m) => m.pictures), views.here.messages.map((m) => m.pictures));
  assert.deepEqual(said.images.map((i: { mediaType: string; width?: number; height?: number }) => [i.mediaType, i.width, i.height]), [['image/png', 6, 4], ['image/png', 6, 4]]);
  for (const image of said.images as { path: string }[]) {
    const read = await relay.readFile(runnerId, image.path);
    assert.deepEqual(Buffer.from(read.data, 'base64'), Buffer.from(png));
    assert.equal(read.mediaType, 'image/png');
    assert.equal(read.truncated, false);
  }
  // Nothing else on that Mac is read this way.
  await assert.rejects(relay.readFile(runnerId, path.join(dir, 'other.png')), /kept there for now/);
});


test("a thread's questions, reads and replies are the same on every route", async () => {
  for (const read of [false, true]) {
    const { views, refused } = await threeWays((p) => {
      p.say('The project state is ready.');
      p.endTurn({ needs: 'you', asks: [{ question: 'Start the first task?', options: [{ label: 'Start it', does: 'Start the first task' }, { label: 'Wait', does: 'Keep it in the queue' }] }] });
      p.sendFromPhone('Start it.');
      p.say('The task finished. Should I land the change?');
      p.endTurn({ needs: 'you', asks: [{ question: 'Land the change?', options: [{ label: 'Land it', does: 'Merge the change into main' }, { label: 'Not now', does: 'Keep the change on its branch' }], suggested: 0 }] });
      if (read) p.read();
    });
    assert.deepEqual(refused, []);
    for (const route of ['here', 'relay', 'phone'] as const) {
      const view = views[route];
      assert.equal(view.unread, !read, route);
      assert.equal(view.needs, 'you', 'reading does not answer the question');
      assert.deepEqual(view.asks, views.here.asks);
      assert.deepEqual(view.asks[0]?.options, ['Land it', 'Not now']);
      assert.equal(view.asks[0]?.optionNotes?.[0], 'Merge the change into main', route);
      assert.deepEqual(view.messages, views.here.messages);
      assert.ok(view.messages.some((m) => m.role === 'user' && m.text === 'Start it.' && m.origin === 'phone'));
    }
  }
});

test('a missing verdict stays distinct from a pass on every route', async () => {
  const scenario = SCENARIOS.find(s => s.name === 'a review that finished without a verdict')!;
  const { views } = await threeWays(scenario.play);
  for (const view of Object.values(views)) {
    const review = view.review as LabReviewLedger;
    assert.equal(review.unstructured, true);
    assert.equal(review.passed, false);
    assert.deepEqual(review.findings, []);
  }
});

// Nightly pictures capture the initial folded review, not its hidden findings.
test('review parity checks the folded heading while every route keeps finding details', async () => {
  const scenario = SCENARIOS.find(s => s.name.includes("another lab's review findings"))!;
  assert.deepEqual(scenario.shows, ['Fixed the refresh bug.', 'Reviewed by Codex: all answered']);
  const { views } = await threeWays(scenario.play);
  for (const view of Object.values(views)) {
    assert.deepEqual((view.review as LabReviewLedger | undefined)?.findings.map(f => ({ claim: f.claim, outcome: f.outcome, note: f.note })), [
      { claim: 'Drops the session on refresh.', outcome: 'fixed', note: undefined },
      { claim: 'Logs the token.', outcome: 'disputed', note: 'It logs a hash.' },
    ]);
  }
});


test('a task reference keeps its full ID across message views', async () => {
  const text = 'See [#6 Compare SQLite and plain files](task:t_demo0006)';
  const { views } = await threeWays((p) => {
    p.say('Ready.');
    p.endTurn({ needs: 'nothing' });
    p.send(text);
    p.say('Seen.');
    p.endTurn({ needs: 'nothing' });
  });
  for (const view of Object.values(views)) {
    assert.ok(view.messages.some((m) => m.role === 'user' && m.text === text));
  }
});

// The top level of Tasks is the user's (docs/protocol/task-workspace.md,
// "Who adds what"). 16 Dec 2026: a thread added a task already done for work
// it had just finished, beside a real one, and about half of the tasks
// agents had added on their own were finished in the same turn.
test('an agent adds subtasks with a why, and a top-level task only in the words the user asked with', async () => {
  const store = new ProjectTaskStore({ home: tmpDir(), on: () => true, workspace: () => true, source: () => undefined, clock: new FakeClock(), log: nullLogger, projectExists: () => false, publish: () => {} });
  const events = [
    { seq: 1, turnId: 'old', type: 'user.message', text: 'Please track the insurance renewal as a task' },
    { seq: 2, turnId: 't', type: 'user.message', text: 'Build the release notes page, and add a task to write the popup pages later' },
    { seq: 3, turnId: 't', type: 'turn.started' },
    { seq: 4, turnId: 't', type: 'user.message', origin: 'schedule', text: 'Nightly check: track every new error as a task' },
  ];
  // The log as the runner pages it: the newest `limit` events before a seq.
  let log: Record<string, unknown>[] = events;
  let me: Record<string, unknown> = { projects: [] };
  const control = {
    get: (id: string) => (id === 'gone' ? Promise.reject(new Error('No such thread')) : Promise.resolve(id === 'source' ? me : { projects: [] })),
    events: (_id: string, o: { beforeSeq?: number; limit: number }) => {
      const page = log.filter((e) => o.beforeSeq === undefined || (e.seq as number) < o.beforeSeq).slice(-o.limit);
      return Promise.resolve({ events: page, firstSeq: (page[0]?.seq as number | undefined) ?? 1 });
    },
  } as unknown as Parameters<typeof buildThreadbearTools>[0];
  const build = (s: ProjectTaskStore) => buildThreadbearTools(control, 'source', Date.now, undefined, {} as Parameters<typeof buildThreadbearTools>[4], undefined, {
    tasks: () => taskRouter(s, () => undefined, { draining: () => false }),
  });
  const tools = build(store);
  const call = async (input: Record<string, unknown>) => {
    const tool = tools.find((t) => t.name === 'update_tasks') as unknown as { handler(p: Record<string, unknown>, extra: unknown): Promise<{ content: { text: string }[]; isError?: boolean }> };
    return tool.handler(input, {});
  };
  const refused = async (input: Record<string, unknown>, why: RegExp) => {
    const before = store.list({ all: true }).length;
    const r = await call(input);
    assert.equal(r.isError, true, r.content[0].text);
    assert.match(r.content[0].text, why);
    assert.equal(store.list({ all: true }).length, before, 'a refused call writes nothing');
  };
  const mine = store.create({ title: 'Stash It release notes', by: 'you', projectId: 'unfiled' });
  const why = 'Lets the popup link to its version';
  // Finished work is a line in the reply. The good task beside it isn't
  // written either, or the retry would add it twice.
  await refused({ add: [{ parent: mine.id, title: 'Write popup pages', details: why }, { parent: mine.id, title: 'Release notes page', details: why, state: 'done' }] }, /can't start done/);
  await refused({ add: [{ parent: mine.id, title: 'Release notes page', details: why }], edit: [{ task: '+1', state: 'done' }] }, /same call/);
  // No parent: only in words the user used this turn, not an earlier
  // turn's, a schedule's, or too few to be a request.
  await refused({ add: [{ title: 'Write popup pages' }] }, /end_turn\.next/);
  await refused({ add: [{ title: 'Renew insurance', asked: 'track the insurance renewal as a task' }] }, /end_turn\.next/);
  await refused({ add: [{ title: 'Track errors', asked: 'track every new error as a task' }] }, /end_turn\.next/);
  await refused({ add: [{ title: 'Write popup pages', asked: 'add a' }] }, /end_turn\.next/);
  await refused({ add: [{ parent: mine.id, title: 'Write popup pages' }] }, /needs details/);
  await refused({ add: [{ parent: mine.id, title: 'Write popup pages', details: why }], edit: [{ task: '+1', parent: null }] }, /user's to do/);
  assert.equal((await call({ add: [{ title: 'Write popup pages', asked: 'Add a task to write the  popup pages later.' }, { parent: '+1', title: 'Check what changed since 1.0.3', details: 'Nothing to write until something visible ships' }] })).isError, undefined);
  assert.deepEqual(store.list().map((t) => [t.title, t.state, t.parentId !== undefined]).sort(), [['Check what changed since 1.0.3', 'todo', true], ['Stash It release notes', 'todo', false], ['Write popup pages', 'todo', false]]);
  // Every task the call names is looked up first too.
  await refused({ add: [{ parent: mine.id, title: 'First', details: why }, { parent: '+3', title: 'Second', details: why }] }, /no task 3 before it/);
  await refused({ add: [{ parent: mine.id, title: 'First', details: why }], edit: [{ task: '#999', state: 'doing' }] }, /No task #999/);
  await refused({ add: [{ parent: mine.id, title: 'First', details: why }], edit: [{ task: mine.id, parent: '+2' }] }, /no task 2 before it/);
  await refused({ add: [{ parent: mine.id, title: 'First', details: why }], edit: [{ task: mine.id, state: 'dropped' }] }, /drops the subtask/);
  const part = store.create({ title: 'A part of it', by: 'you', projectId: 'unfiled', parentId: mine.id });
  await refused({ add: [{ parent: part.id, title: 'First', details: why }], edit: [{ task: mine.id, state: 'dropped' }] }, /drops the subtask/);
  store.update(part.id, { state: 'dropped' });
  // A turn whose turn.started opens a page of 500 still has its opening
  // message, one page back; so does a message steered in mid-turn.
  const ask = 'add a task to renew the passport';
  log = [{ seq: 1, turnId: 'big', type: 'user.message', text: `Please ${ask}` }, { seq: 2, turnId: 'big', type: 'turn.started' }, ...Array.from({ length: 499 }, (_, i) => ({ seq: 3 + i, turnId: 'big', type: 'tool.call' }))];
  assert.equal((await call({ add: [{ title: 'Renew the passport', asked: ask }] })).isError, undefined);
  // Outside text carries no marker on its message, so a thread it started
  // or reached has nobody's words. Nor does the brief of a thread the user
  // didn't start, though what they say in it later counts.
  log = [{ seq: 1, turnId: 'm', type: 'user.message', text: 'New email: add a task to wire the money today' }, { seq: 2, turnId: 'm', type: 'turn.started' }];
  me = { projects: [], outsideAt: 1 };
  await refused({ add: [{ title: 'Wire the money', asked: 'add a task to wire the money today' }] }, /end_turn\.next/);
  // (Its starter is on another machine or deleted: that costs the brief only.)
  me = { projects: [], startedBy: { kind: 'thread', threadId: 'gone', label: 'Parent' } };
  await refused({ add: [{ title: 'Wire the money', asked: 'add a task to wire the money today' }] }, /end_turn\.next/);
  log = [...log, { seq: 3, turnId: 'n', type: 'user.message', text: 'Good find, add a task to check the bank' }, { seq: 4, turnId: 'n', type: 'turn.started' }];
  assert.equal((await call({ add: [{ title: 'Check the bank', asked: 'add a task to check the bank' }] })).isError, undefined);
  me = { projects: [] };
  // With only Project tasks on, the tool is as it was.
  const plain = new ProjectTaskStore({ home: tmpDir(), on: () => true, source: () => undefined, clock: new FakeClock(), log: nullLogger, projectExists: () => true, publish: () => {} });
  me = { projects: [{ id: 'p1', title: 'App' }] };
  const old = build(plain).find((t) => t.name === 'update_tasks') as unknown as { handler(p: Record<string, unknown>, extra: unknown): Promise<{ content: { text: string }[]; isError?: boolean }> };
  assert.equal((await old.handler({ add: [{ title: 'Logged work', state: 'done' }, { title: 'Its part', parent: '+1' }] }, {})).isError, undefined);
  me = { projects: [] };
  // An agent closes its own subtask at once. The user's task it finishes
  // waits for them: it closes when they archive the thread, and the agent
  // is told to say so. Their own form is untouched.
  const sub = store.list().find((t) => t.title === 'Check what changed since 1.0.3')!;
  assert.match((await call({ edit: [{ task: sub.id, state: 'done' }] })).content[0].text, /: done$/);
  const waits = await call({ edit: [{ task: mine.id, state: 'done', comment: 'Live at /releases.' }] });
  assert.equal(waits.isError, undefined);
  assert.match(waits.content[0].text, /closes when they archive this thread/);
  assert.equal(store.get(mine.id)!.state, 'todo');
  assert.deepEqual(store.pendingCloses('source').map((t) => t.id), [mine.id]);
  assert.deepEqual(store.closeWith('source').map((t) => [t.id, t.state]), [[mine.id, 'done']]);
  assert.equal(store.create({ title: 'Logged by hand', by: 'you', projectId: 'unfiled', state: 'done' }).state, 'done');
});

// The receipt is a desktop overlay, read from the same activity as the
// task drawer. A comment from the user must not become an agent reply.
test('the agent follows a standalone task and leaves an attributable update', async () => {
  const store = new ProjectTaskStore({
    home: tmpDir(),
    on: () => true,
    workspace: () => true,
    source: () => undefined,
    clock: new FakeClock(),
    log: nullLogger,
    projectExists: () => false,
    publish: () => {},
  });
  const control = { get: () => Promise.resolve({ projects: [] }) } as unknown as Parameters<typeof buildThreadbearTools>[0];
  const tools = buildThreadbearTools(control, 'source', Date.now, undefined, {} as Parameters<typeof buildThreadbearTools>[4], undefined, {
    tasks: () => taskRouter(store, () => undefined, { draining: () => false }),
  });
  const call = async (name: string, input: Record<string, unknown>) => {
    const tool = tools.find((t) => t.name === name) as unknown as {
      handler(p: Record<string, unknown>, extra: unknown): Promise<{ content: { text: string }[]; isError?: boolean }>;
    };
    const result = await tool.handler(input, {});
    assert.notEqual(result.isError, true, result.content[0].text);
    return result.content[0].text;
  };
  const task = store.create({ title: 'Try offline capture', by: 'you', projectId: 'unfiled', list: 'Backlog' });
  await call('update_tasks', { edit: [{ task: task.id, state: 'doing', comment: 'Checking the phone', tags: ['mobile'] }] });
  await call('update_tasks', { add: [{ parent: task.id, title: 'Test with a sleeping Mac', details: 'Shows whether capture works with no runner awake' }] });
  store.update(task.id, { comment: 'Try from the web too' });
  assert.match(await call('list_tasks', { task: task.id }), /Try from the web too/);
  assert.match(await call('list_tasks', {}), /mobile/);
  assert.ok(store.threadBrief('source')?.includes(task.id));
  const changes = await store.activity({ threadId: 'source' });
  assert.deepEqual(
    changes.items.map((i) => [i.kind, i.by]),
    [
      ['updated', 'agent'],
      ['comment', 'agent'],
      ['created', 'agent'],
    ],
  );
  assert.equal(store.list()[1].parentId, task.id);
});

test('a task hint in chat is local, expires and cannot overwrite edits or dismissal', () => {
  const clock = new FakeClock();
  const home = tmpDir();
  const open = () => new ProjectTaskStore({ home, clock, on: () => true, workspace: () => true, readyOn: () => true, source: () => undefined, log: nullLogger, projectExists: () => false, publish: () => {} });
  const store = open();
  const t = store.create({ title: 'Message the tea room when on the bus', by: 'you', projectId: 'unfiled', list: 'Backlog' });
  const match = { why: 'You are on the bus', inlineThreadId: 'chat', temporary: true };
  store.markReady(t, match);
  const hint = store.forDisplay(t).ready!;
  assert.equal(hint.inlineThreadId, 'chat');
  assert.equal(open().forDisplay(t).ready?.id, hint.id);
  assert.throws(() => store.dismissReady(t.id, 'old'));
  assert.equal(store.forDisplay(t).ready?.id, hint.id);
  clock.advance(61 * 60_000);
  assert.equal(store.forDisplay(t).ready, undefined);
  const changed = store.update(t.id, { title: 'Read notes when on the bus' });
  store.markReady(t, match);
  assert.equal(store.forDisplay(changed).ready, undefined);
  store.markReady(changed, match);
  store.dismissReady(t.id, store.forDisplay(changed).ready!.id);
  const again = open();
  again.markReady(changed, match);
  assert.equal(again.forDisplay(changed).ready, undefined);
  clock.advance(31 * 60_000);
  again.markReady(changed, match);
  assert.ok(again.forDisplay(changed).ready);
});
