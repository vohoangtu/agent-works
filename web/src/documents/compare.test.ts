import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { StepDocument } from '../api.ts';
import { diffLines, fold, reasonFor } from './compare.ts';

test('marks added and removed lines and keeps the rest', () => {
  assert.deepEqual(diffLines('a\nb\nc', 'a\nc\nd'), [
    { kind: 'same', text: 'a' },
    { kind: 'removed', text: 'b' },
    { kind: 'same', text: 'c' },
    { kind: 'added', text: 'd' },
  ]);
});

test('folds what is far from every change', () => {
  const shown = fold(diffLines('1\n2\n3\n4\n5\n6', '1\n2\n3\n4\n5\nsáu'), 1);
  assert.deepEqual(shown, [
    { kind: 'skipped', count: 4 },
    { kind: 'same', text: '5' },
    { kind: 'removed', text: '6' },
    { kind: 'added', text: 'sáu' },
  ]);
});

test('says why each version was written', () => {
  const first: StepDocument = {
    version: 1,
    requirement_version: 1,
    created_at: '',
    content: '',
    author: 'Phân tích',
    engine: 'claude',
    review: null,
    decision: null,
  };
  const second = { ...first, version: 2 };
  assert.equal(reasonFor(first, undefined), 'Bản đầu tiên');
  assert.equal(reasonFor(second, first), 'Chạy lại');
  const sentBack = { ...first, decision: { verdict: 'revise', note: 'x', created_at: '' } as const };
  assert.equal(reasonFor(second, sentBack), 'Sửa theo yêu cầu của bạn');
  assert.equal(
    reasonFor({ ...second, requirement_version: 2 }, sentBack),
    'Viết theo yêu cầu mới (v2)',
  );
});
