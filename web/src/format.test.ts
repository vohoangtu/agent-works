import assert from 'node:assert/strict';
import { test } from 'node:test';

import { formatDuration, runTiming } from './format.ts';

test('durations read like speech', () => {
  assert.equal(formatDuration(300), 'dưới 1 giây');
  assert.equal(formatDuration(45_000), '45 giây');
  assert.equal(formatDuration(192_000), '3 phút 12 giây');
  assert.equal(formatDuration(120_000), '2 phút');
  assert.equal(formatDuration(3_900_000), '1 giờ 5 phút');
});

test('a run shows when it started and how long it took', () => {
  const queued = { queued_at: '2026-12-16T03:00:00Z', started_at: null, finished_at: null };
  assert.match(runTiming(queued), /^Vào hàng chờ lúc /);
  const running = { ...queued, started_at: '2026-12-16T03:00:10Z' };
  const now = new Date('2026-12-16T03:02:10Z').getTime();
  assert.match(runTiming(running, now), /^Bắt đầu .* · đã chạy 2 phút$/);
  const done = { ...running, finished_at: '2026-12-16T03:04:40Z' };
  assert.match(runTiming(done, now), /^Bắt đầu .* · mất 4 phút 30 giây$/);
});
