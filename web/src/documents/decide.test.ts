import assert from 'node:assert/strict';
import { test } from 'node:test';

import { barKind, stillWriting } from './decide.ts';

test('a held step never claims a review, even when every document is written', () => {
  assert.equal(barKind(true, true), 'held');
  assert.equal(barKind(false, true), 'held');
  assert.equal(barKind(true, false), 'decide');
  assert.equal(barKind(false, false), null);
});

test('a sent change stops counting once the new version or a failure arrives', () => {
  const sent = { step: 'backlog', version: 1 };
  assert.ok(stillWriting(sent, 'backlog', 1, 'succeeded'));
  assert.ok(stillWriting(sent, 'backlog', 1, 'running'));
  assert.ok(!stillWriting(sent, 'backlog', 2, 'succeeded'));
  assert.ok(!stillWriting(sent, 'backlog', 1, 'failed'));
  assert.ok(!stillWriting(sent, 'backlog', 1, 'cancelled'));
  assert.ok(!stillWriting(sent, 'analysis', 1, 'succeeded'));
  assert.ok(!stillWriting(null, 'backlog', 1, undefined));
});
