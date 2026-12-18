import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Progress, Run, StepState, StepStatus } from '../api.ts';
import { nextAction } from './action.ts';
import { reviewBadge } from './status.ts';

const run = (id: string, status: Run['status']): Run => ({
  id,
  status,
  queue_position: null,
  problem: null,
  queued_at: '2026-12-16T03:00:00Z',
  started_at: null,
  finished_at: null,
  agent_id: 'agent',
  persona_version: 1,
  step: null,
  engine: null,
  model: null,
  lessons: false,
});

function progress(confirmed: number | null, ...statuses: StepStatus[]): Progress {
  const steps = statuses.map((status, index): StepState => ({
    step: index === 0 ? 'analysis' : 'strategy',
    kind: index === 0 ? 'analysis' : 'strategy',
    title: '',
    inputs: [],
    agent: '',
    engine: '',
    status,
    run: status === 'running' ? run(`run-${index}`, 'running') : null,
    document: null,
    report_passed: null,
    held: false,
  }));
  return {
    confirmed_version: confirmed,
    steps,
    review: { agent: '', engine: '', run: null },
    decidable: false,
    decision_expired: false,
  };
}

test('offers to run only after confirmation', () => {
  assert.equal(nextAction(progress(null, 'waiting', 'waiting')).kind, 'blocked');
  assert.deepEqual(nextAction(progress(1, 'waiting', 'waiting')), { kind: 'run', label: 'Chạy' });
});

test('stops whatever runs, then writes before it reviews', () => {
  assert.deepEqual(nextAction(progress(1, 'done', 'running')), { kind: 'stop', run: 'run-1' });
  const reviewing = progress(1, 'in_review', 'in_review');
  reviewing.review!.run = run('review', 'running');
  assert.deepEqual(nextAction(reviewing), { kind: 'stop', run: 'review' });
  assert.deepEqual(nextAction(progress(1, 'done', 'paused_quota')), {
    kind: 'run',
    label: 'Chạy tiếp',
  });
  assert.deepEqual(nextAction(progress(1, 'passed', 'unreviewed')), {
    kind: 'run',
    label: 'Cho Reviewer chấm',
  });
  assert.equal(nextAction(progress(1, 'passed', 'accepted')).kind, 'idle');
});

test('the review is passed only when every document is', () => {
  const state = progress(1, 'passed', 'needs_user');
  const [first, second] = state.steps as [StepState, StepState];
  first.report_passed = true;
  assert.equal(reviewBadge(state).label, 'Chưa chạy');
  second.report_passed = false;
  assert.equal(reviewBadge(state).label, 'Chưa đạt');
  second.report_passed = true;
  assert.equal(reviewBadge(state).label, 'Đạt');
  second.status = 'running';
  assert.equal(reviewBadge(state).label, 'Chưa tới');
  second.status = 'stale';
  assert.equal(reviewBadge(state).label, 'Chưa tới');
});
