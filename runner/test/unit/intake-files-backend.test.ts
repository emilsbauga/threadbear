import { test } from 'node:test';
import assert from 'node:assert/strict';
import { call, load, memoryBackend } from '../helpers/convex-memory.ts';
const files = load('intakeFiles'), intake = load('intake'), consumer = load('intakeConsumer');
const hash = 'e'.repeat(64), owner = 'file-owner';
const message = { messageId: 'file-message', source: 'email', sourceMessageId: 'm1', text: '', sentAt: '2026-11-08T09:00:00Z' };
const attachment = { id: 'a1', name: 'original.pdf', mediaType: 'application/pdf', size: 3, sha256: 'a'.repeat(64) };
async function setup() {
  process.env.RUNNER_KEY = owner;
  delete process.env.RUNNER_KEY_NEXT;
  const b = memoryBackend();
  await call(b.ctx, intake.provision, { clientId: 'nanobot', keyHash: hash });
  await call(b.ctx, consumer.bindConsumer, { clientId: 'nanobot', runnerId: 'mac' });
  return b;
}

test('phone tokens cannot use the Machines page to read private intake transfers or receipts', async () => {
  const b = await setup();
  const viewer = load('viewer');
  const token = 'intake-viewer-test-token';
  const { sha256 } = load('lib');
  await b.ctx.db.insert('tokens', { hash: await sha256(token), name: 'phone', kind: 'phone', expiresAt: Date.now() + 60_000, createdAt: Date.now() });
  const prepared = await call(b.ctx, files.prepare, { keyHash: hash, message: { ...message, text: 'Private fixture' }, attachments: [] });
  const receipt = await call(b.ctx, files.finalize, { keyHash: hash, messageId: message.messageId });
  const overview = await call(b.ctx, viewer.overview, { token });
  assert.ok(overview.machines.some((m: { name: string }) => m.name === 'command'));
  assert.ok(!overview.machines.some((m: { name: string }) => m.name === 'intakeTransfer'));
  assert.equal(await call(b.ctx, viewer.counts, { token, machine: 'intakeTransfer' }), null);
  for (const [table, id] of [['intakeTransfers', prepared.body.transferId], ['intakeMessages', receipt.body.receiptId]]) {
    assert.equal(await call(b.ctx, viewer.rows, { token, table }), null);
    assert.equal(await call(b.ctx, viewer.row, { token, table, id }), null);
  }
});

test('file transfer lifecycle stores machine states while the wire API stays strings', async () => {
  const b = await setup();
  const args = { keyHash: hash, message: { ...message, text: 'Lifecycle fixture' }, attachments: [] };
  const prepared = await call(b.ctx, files.prepare, args);
  assert.equal(prepared.body.state, 'preparing');
  assert.deepEqual(b.rows('intakeTransfers')[0].state, { kind: 'preparing' });
  await call(b.ctx, files.cancel, { keyHash: hash, messageId: message.messageId });
  assert.deepEqual(b.rows('intakeTransfers')[0].state, { kind: 'cancelled' });
  await call(b.ctx, files.cleanDelivered, { transferId: prepared.body.transferId });
  assert.equal((await call(b.ctx, files.prepare, args)).body.state, 'preparing');
  const finalized = await call(b.ctx, files.finalize, { keyHash: hash, messageId: message.messageId });
  assert.equal(finalized.body.state, 'received');
  assert.deepEqual(b.rows('intakeTransfers')[0].state, { kind: 'finalized', receiptId: finalized.body.receiptId });
  assert.equal((await call(b.ctx, files.status, { keyHash: hash, messageId: message.messageId })).body.state, 'finalized');
  assert.equal((await call(b.ctx, files.cancel, { keyHash: hash, messageId: message.messageId })).status, 409);
  await assert.rejects(load('machines').transitionIntakeTransfer(b.ctx, prepared.body.transferId, 'RESET'), /state changed/);
  assert.deepEqual(b.rows('intakeTransfers')[0].state, { kind: 'finalized', receiptId: finalized.body.receiptId });
});

test('the stepping schema admits old transfer rows only until their backfill finishes', async () => {
  const { problem } = await import('../helpers/convex-validate.ts');
  const states = load('intakeTransferStates');
  const stepping = load('stepping');
  assert.notEqual(problem(states.transferStateField(), 'preparing'), null);
  stepping.STEPPING.push('intakeTransferState');
  try {
    for (const kind of ['preparing', 'finalized', 'cancelled']) {
      assert.equal(problem(states.transferStateField(), kind), null);
      assert.equal(problem(states.transferStateField(), { kind, ...(kind === 'finalized' ? { receiptId: 'intakeMessages:legacy' } : {}) }), null);
    }
    assert.notEqual(problem(states.transferStateField(), 'unknown'), null);
    const off = stepping.unlessStepping('intakeTransferState', () => ({ send() {} }));
    assert.throws(() => off.send(), /being updated/);
  } finally {
    stepping.STEPPING.length = 0;
  }
  assert.equal(problem(states.transferStateField(), { kind: 'preparing' }), null);
  assert.notEqual(problem(states.transferStateField(), 'preparing'), null);
});

test('legacy transfer rows backfill in place without losing receipts, blocks or cleanup markers', async () => {
  const b = await setup();
  for (const state of ['preparing', 'finalized', 'cancelled']) {
    const m = { ...message, messageId: `legacy-${state}` };
    const prepared = await call(b.ctx, files.prepare, { keyHash: hash, message: m, attachments: [attachment] });
    const row = b.rows('intakeTransfers').find(t => t._id === prepared.body.transferId)!;
    row.state = state; // Rows stored before machine states.
    row.cleanupPending = true;
    row.cloudDeleted = false;
    if (state === 'preparing') {
      delete row.localSaved;
      delete row.cloudDeleted;
      delete row.cleanupPending;
    }
    row.uploaded = [1];
    row.receiptId = await b.ctx.db.insert('intakeMessages', { clientId: 'nanobot', messageId: m.messageId, message: m, state: 'received', receivedAt: 123, transferId: row._id, leaseToken: 'a'.repeat(32), leaseUntil: 456 });
    await b.ctx.db.insert('intakeChunks', { transferId: row._id, attachmentId: attachment.id, index: 0, storageId: b.file(`file:${state}`), bytes: 3, sha256: 'b'.repeat(64) });
  }
  const before = structuredClone(b.rows('intakeTransfers'));
  const receipts = structuredClone(b.rows('intakeMessages'));
  const chunks = structuredClone(b.rows('intakeChunks'));
  const migrations = load('migrations');
  assert.equal((await call(b.ctx, migrations.run, { name: 'intakeTransferState' })).done, true);
  const expected = before.map(({ receiptId, ...row }) => ({ ...row, localSaved: Boolean(row.localSaved), cloudDeleted: Boolean(row.cloudDeleted), cleanupPending: Boolean(row.cleanupPending), state: { kind: row.state, receiptId } }));
  assert.deepEqual(b.rows('intakeTransfers'), expected);
  assert.deepEqual(b.rows('intakeMessages'), receipts);
  assert.deepEqual(b.rows('intakeChunks'), chunks);
  for (const row of before) {
    assert.equal((await call(b.ctx, files.status, { keyHash: hash, messageId: row.messageId })).body.state, row.state);
  }
  await call(b.ctx, migrations.run, { name: 'intakeTransferState' });
  assert.deepEqual(b.rows('intakeTransfers'), expected);
});
test('file intake remains invisible until complete, preserves receipt and deletes blobs only after local confirmation', async () => {
  const b = await setup();
  const args = { keyHash: hash, message, attachments: [attachment] };
  const prepared = await call(b.ctx, files.prepare, args);
  assert.equal(prepared.status, 201);
  assert.equal((await call(b.ctx, files.prepare, args)).status, 200);
  const reordered = Object.fromEntries(Object.entries(attachment).reverse());
  assert.equal((await call(b.ctx, files.prepare, { ...args, attachments: [reordered] })).status, 200);
  assert.equal((await call(b.ctx, files.prepare, { ...args, attachments: [{ ...attachment, name: 'changed.pdf' }] })).status, 409);
  assert.deepEqual(await call(b.ctx, consumer.pendingIntake, { key: owner, runnerId: 'mac', includeAttachments: true }), []);
  assert.equal((await call(b.ctx, files.finalize, { keyHash: hash, messageId: message.messageId })).status, 409);
  const storageId = b.file('file:chunk');
  const put = { keyHash: hash, messageId: message.messageId, attachmentId: 'a1', index: 0, storageId, bytes: 3, sha256: 'b'.repeat(64) };
  assert.equal((await call(b.ctx, files.putChunk, put)).status, 201);
  assert.equal((await call(b.ctx, files.putChunk, put)).status, 200);
  assert.equal((await call(b.ctx, files.putChunk, { ...put, sha256: 'c'.repeat(64) })).status, 409);
  const ready = await call(b.ctx, files.finalize, { keyHash: hash, messageId: message.messageId });
  assert.equal(ready.status, 201);
  assert.deepEqual(await call(b.ctx, consumer.pendingIntake, { key: owner, runnerId: 'mac' }), [], 'old runners never see file messages');
  assert.deepEqual((await call(b.ctx, files.finalize, { keyHash: hash, messageId: message.messageId })).body, ready.body);
  const [item] = await call(b.ctx, consumer.pendingIntake, { key: owner, runnerId: 'mac', includeAttachments: true });
  assert.deepEqual(item.attachments, [attachment]);
  const lease = { key: owner, runnerId: 'mac', receiptId: item.receiptId, leaseToken: 'c'.repeat(32) };
  await call(b.ctx, consumer.claimIntake, lease);
  const access = await call(b.ctx, files.intakeChunkAccess, { ...lease, attachmentId: 'a1', index: 0 });
  assert.equal(access?.storageId, storageId);
  assert.equal((await call(b.ctx, files.status, { keyHash: hash, messageId: message.messageId })).body.localSaved, false);
  assert.ok(b.hasFile(storageId));
  await call(b.ctx, consumer.finishIntake, lease);
  assert.ok(b.scheduled.some(x => String((x as { fn: unknown }).fn).endsWith('cleanDelivered')));
  await call(b.ctx, files.cleanDelivered, { transferId: prepared.body.transferId });
  assert.equal(b.hasFile(storageId), false);
  const delivered = await call(b.ctx, files.status, { keyHash: hash, messageId: message.messageId });
  assert.equal(delivered.body.localSaved, true);
  assert.equal(delivered.body.cloudDeleted, true);
  assert.deepEqual((await call(b.ctx, intake.receipt, { keyHash: hash, messageId: message.messageId })).receipt, ready.body);
});
test('ownership, cancelled uploads, exact block sizes and large manifests', async () => {
  const b = await setup();
  const large = { ...attachment, size: 33 * 1024 * 1024 };
  assert.equal((await call(b.ctx, files.prepare, { keyHash: hash, message, attachments: [large] })).status, 201);
  const other = 'f'.repeat(64);
  await call(b.ctx, intake.provision, { clientId: 'other', keyHash: other });
  assert.equal((await call(b.ctx, files.status, { keyHash: other, messageId: message.messageId })).status, 404);
  assert.equal((await call(b.ctx, files.putChunk, { keyHash: hash, messageId: message.messageId, attachmentId: 'a1', index: 0, storageId: b.file('file:short'), bytes: 3, sha256: 'b'.repeat(64) })).status, 400);
  assert.equal((await call(b.ctx, files.cancel, { keyHash: hash, messageId: message.messageId })).status, 200);
  assert.equal((await call(b.ctx, files.finalize, { keyHash: hash, messageId: message.messageId })).status, 409);
  await call(b.ctx, files.cleanDelivered, { transferId: b.rows('intakeTransfers')[0]._id });
  assert.equal((await call(b.ctx, files.prepare, { keyHash: hash, message, attachments: [large] })).status, 200);
  await assert.rejects(call(b.ctx, files.intakeChunkAccess, { key: 'tbi_not-owner', runnerId: 'mac', receiptId: 'intakeMessages:missing', attachmentId: 'a1', index: 0, leaseToken: 'a'.repeat(32) }));
});

test('HTTP rejects malformed requests and foreign credentials; duplicate uploads discard only their own extra blob', async () => {
  const b = await setup();
  const key = 'tbi_' + '1'.repeat(64);
  const keyHash = await load('lib').sha256(key);
  await call(b.ctx, intake.provision, { clientId: 'http-client', keyHash });
  const blobs = new Map<string, Blob>(); let next = 0;
  const ctx = { ...b.ctx, storage: {
    store: async (blob: Blob) => { const id = 'blob:' + ++next; blobs.set(id, blob); return id; },
    delete: async (id: string) => { blobs.delete(id); }, get: async (id: string) => blobs.get(id) ?? null,
  }, runQuery: (ref: unknown, args: Record<string, unknown>) => {
    const [module, name] = String(ref).split('.').slice(-2); return call(b.ctx, load(module)[name], args);
  }, runMutation: (ref: unknown, args: Record<string, unknown>) => {
    const [module, name] = String(ref).split('.').slice(-2); return call(b.ctx, load(module)[name], args);
  } };
  const request = (op: string, body?: string | Buffer, auth = key) => new Request('https://example.convex.site/intake/v2/' + op, { method: body === undefined ? 'GET' : 'POST', headers: { Authorization: 'Bearer ' + auth, 'Content-Type': 'application/json' }, body });
  assert.equal((await files.jsonRequest(ctx, request('prepare', '{}', 'wrong'))).status, 401);
  assert.equal((await files.jsonRequest(ctx, request('prepare', '{'))).status, 400);
  assert.equal((await files.jsonRequest(ctx, request('prepare', 'x'.repeat(65537)))).status, 413);
  assert.equal((await files.jsonRequest(ctx, request('prepare', JSON.stringify({ message, attachments: [{ ...attachment, size: '3' }] })))).status, 400);
  const prep = await files.jsonRequest(ctx, request('prepare', JSON.stringify({ message, attachments: [attachment] })));
  assert.equal(prep.status, 201);
  assert.equal((await files.upload(ctx, request('upload?messageId=file-message&attachmentId=a1&index=0', Buffer.from('a')))).status, 400);
  const url = 'upload?messageId=file-message&attachmentId=a1&index=0';
  assert.equal((await files.upload(ctx, request(url, Buffer.from('abc')))).status, 201);
  assert.equal(blobs.size, 1);
  assert.equal((await files.upload(ctx, request(url, Buffer.from('abc')))).status, 200);
  assert.equal(blobs.size, 1);
  assert.equal((await files.upload(ctx, request(url, Buffer.from('def')))).status, 409);
  assert.equal(blobs.size, 1);
  const receipt = await files.jsonRequest(ctx, request('finalize', JSON.stringify({ messageId: message.messageId })));
  assert.equal(receipt.status, 201);
  assert.equal((await files.upload(ctx, request(url, Buffer.from('abc')))).status, 409);
  assert.equal((await files.download(ctx, request('download?runnerId=mac&receiptId=invalid&attachmentId=a1&index=0'))).status, 403);
  await call(b.ctx, intake.revoke, { clientId: 'http-client' });
  assert.equal((await files.jsonRequest(ctx, request('status?messageId=file-message'))).status, 401);
});
