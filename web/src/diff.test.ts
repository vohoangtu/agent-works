import assert from 'node:assert/strict';
import { test } from 'node:test';

import { diffItems, isEmptyDiff } from './diff.ts';

const item = (code: string, text: string) => ({ code, text });

test('reports added, removed and changed codes', () => {
  const diff = diffItems(
    [item('YC-1', 'Đặt bàn'), item('YC-2', 'Giao hàng')],
    [item('YC-1', 'Đặt bàn online'), item('YC-3', 'Tích điểm')],
  );
  assert.deepEqual(diff.added, [item('YC-3', 'Tích điểm')]);
  assert.deepEqual(diff.removed, [item('YC-2', 'Giao hàng')]);
  assert.deepEqual(diff.changed, [{ code: 'YC-1', before: 'Đặt bàn', after: 'Đặt bàn online' }]);
});

test('treats reordering as no change', () => {
  const items = [item('YC-1', 'A'), item('YC-2', 'B')];
  assert.ok(isEmptyDiff(diffItems(items, [...items].reverse())));
});
