import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Agent } from '../api.ts';
import { describeChange } from './change.ts';

const version = (
  n: number,
  instructions: string,
  engine = 'claude',
  model: string | null = null,
): Agent => ({
  id: 'agent',
  slot: 'intake',
  version: n,
  engine,
  model,
  created_at: '2026-12-17T00:00:00Z',
  persona: { name: 'Người tiếp nhận', role: 'r', tone: 't', objective: 'o', instructions },
});

test('the first version and the fields each later one changed', () => {
  const [v1, v2, v3] = [version(1, 'a'), version(2, 'b'), version(3, 'b', 'codex')];
  const all = [v1, v2, v3];
  assert.equal(describeChange(v1, all), 'Bản đầu của hồ sơ');
  assert.equal(describeChange(v2, all), 'Đổi chỉ dẫn');
  assert.equal(describeChange(v3, all), 'Đổi engine claude → codex');
});

test('a version equal to an older one reads as its restore', () => {
  const v3 = version(3, 'a');
  assert.equal(describeChange(v3, [version(1, 'a'), version(2, 'b'), v3]), 'Khôi phục v1');
});

test('a new model reads as its own change, and back to the default as a restore', () => {
  const [v1, v2, v3] = [version(1, 'a'), version(2, 'a', 'claude', 'opus'), version(3, 'a')];
  const all = [v1, v2, v3];
  assert.equal(describeChange(v2, all), 'Đổi model mặc định → opus');
  assert.equal(describeChange(v3, all), 'Khôi phục v1');
});
