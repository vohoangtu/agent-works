import type { RunStatus } from '../api.ts';

/** Which bar the owner gets: a pause outranks a decision, as the reviewer has not judged it. */
export function barKind(decidable: boolean, held: boolean): 'held' | 'decide' | null {
  if (held) return 'held';
  return decidable ? 'decide' : null;
}

/** The change the owner asked for, and the newest version they had at that moment. */
export interface SentChange {
  step: string;
  version: number;
}

const WRITING: RunStatus[] = ['queued', 'running', 'cancel_requested', 'succeeded'];

/** Whether that change is still on its way: no newer version, and its run has not failed. */
export function stillWriting(
  sent: SentChange | null,
  step: string,
  latest: number,
  run: RunStatus | undefined,
): boolean {
  if (!sent || sent.step !== step || sent.version !== latest) return false;
  return run === undefined || WRITING.includes(run);
}
