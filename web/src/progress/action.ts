import type { Progress, StepState, StepStatus } from '../api.ts';
import { isPending } from '../useLive.ts';

export type Action =
  | { kind: 'blocked' }
  | { kind: 'stop'; run: string }
  | { kind: 'run'; label: 'Chạy' | 'Chạy tiếp' | 'Cho Reviewer chấm' }
  | { kind: 'idle' };

const NEEDS_WRITING: ReadonlySet<StepStatus> = new Set([
  'waiting',
  'stale',
  'needs_user',
  'changes_requested',
  'paused_quota',
  'interrupted',
  'cancelled',
]);

/** The run of the workflow that is queued or running. */
function activeRun(progress: Progress): string | undefined {
  const writer = progress.steps.find((step) => isPending(step.run));
  if (writer) return writer.run?.id;
  const review = progress.review?.run;
  return isPending(review) ? review?.id : undefined;
}

export function isRunning(progress: Progress): boolean {
  return activeRun(progress) !== undefined;
}

/** The one thing the owner can ask the workflow to do next; the server picks the same. */
export function nextAction(progress: Progress): Action {
  const run = activeRun(progress);
  if (run) return { kind: 'stop', run };
  if (progress.confirmed_version === null) return { kind: 'blocked' };
  if (progress.steps.some((step) => NEEDS_WRITING.has(step.status))) {
    const untouched = progress.steps.every((step) => step.status === 'waiting');
    return { kind: 'run', label: untouched ? 'Chạy' : 'Chạy tiếp' };
  }
  const unjudged = progress.steps.some(
    (step) => step.status === 'done' || step.status === 'unreviewed',
  );
  return unjudged ? { kind: 'run', label: 'Cho Reviewer chấm' } : { kind: 'idle' };
}

export const allSteps = (progress: Progress, status: StepState['status']) =>
  progress.steps.length > 0 && progress.steps.every((step) => step.status === status);
