import type { Kind, Progress, RunStatus, Step, StepStatus } from '../api.ts';
import type { IconName } from '../Icon.tsx';
import { isPending } from '../useLive.ts';
import { allSteps } from './action.ts';

export interface Badge {
  label: string;
  tone: '' | 'ok' | 'run' | 'info' | 'wait' | 'warn' | 'off';
}

export const STATUS: Record<StepStatus, Badge> = {
  waiting: { label: 'Chưa chạy', tone: '' },
  queued: { label: 'Chờ tới lượt', tone: '' },
  running: { label: 'Đang làm', tone: 'run' },
  done: { label: 'Chờ chấm', tone: 'info' },
  in_review: { label: 'Đang chấm', tone: 'info' },
  unreviewed: { label: 'Chưa nghiệm thu', tone: 'warn' },
  passed: { label: 'Reviewer: đạt', tone: 'ok' },
  changes_requested: { label: 'Cần sửa', tone: 'wait' },
  accepted: { label: 'Đã chấp nhận', tone: 'ok' },
  rejected: { label: 'Đã bỏ', tone: 'off' },
  stale: { label: 'Cần làm lại', tone: 'warn' },
  needs_user: { label: 'Cần bạn xử lý', tone: 'wait' },
  paused_quota: { label: 'Hết hạn mức', tone: 'warn' },
  interrupted: { label: 'Bị gián đoạn', tone: 'warn' },
  cancelled: { label: 'Đã dừng', tone: '' },
};

/** Where the reviewer stands with the documents as they are now. */
export function reviewBadge({ steps, review }: Progress): Badge {
  if (isPending(review?.run)) return STATUS.in_review;
  // A verdict about a copy that is being replaced says nothing about the next one.
  if (steps.some((step) => ['queued', 'running', 'stale'].includes(step.status))) {
    return { label: 'Chưa tới', tone: '' };
  }
  if (steps.some((step) => step.report_passed === false)) return { label: 'Chưa đạt', tone: 'off' };
  if (steps.length > 0 && steps.every((step) => step.report_passed)) {
    return { label: 'Đạt', tone: 'ok' };
  }
  return review?.run ? STATUS.unreviewed : STATUS.waiting;
}

/** Where the owner's final decision on the documents stands. */
export function decisionBadge(progress: Progress): Badge {
  if (allSteps(progress, 'accepted')) return STATUS.accepted;
  if (allSteps(progress, 'rejected')) return STATUS.rejected;
  return progress.decidable ? { label: 'Chờ bạn', tone: 'wait' } : { label: 'Chưa tới', tone: '' };
}

/** Why the last run of a step stopped, in the owner's words. */
export const STOPPED: Partial<Record<RunStatus, string>> = {
  failed: 'Lượt chạy bị lỗi.',
  timed_out: 'Lượt chạy quá thời gian cho phép.',
  auth_or_quota: 'Engine từ chối: kiểm tra đăng nhập hoặc hạn mức.',
  quota_exhausted: 'Engine đã hết hạn mức. Đợi hạn mức mở lại rồi bấm Chạy tiếp.',
  needs_login: 'Engine chưa đăng nhập trên máy này.',
  interrupted: 'Studio khởi động lại giữa chừng.',
  cancelled: 'Bạn đã dừng bước này.',
};

const FILE_STEMS: Record<Kind, string> = {
  analysis: 'phan-tich',
  strategy: 'phuong-an',
  market: 'thi-truong',
  campaign: 'chien-dich',
  channel: 'kenh-noi-dung',
  backlog: 'backlog',
  architecture: 'kien-truc',
  design: 'thiet-ke-ky-thuat',
  plan: 'ke-hoach-du-an',
};

/** The template of a step, from its name (`analysis`, `strategy-2`…). */
export function kindOf(step: Step): Kind {
  const kind = step.split('-')[0] ?? '';
  return kind in FILE_STEMS ? (kind as Kind) : 'analysis';
}

/** The file name a step's document is saved as, without `.md`. */
export function fileOf(step: Step): string {
  const number = step.split('-')[1];
  return FILE_STEMS[kindOf(step)] + (number ? `-${number}` : '');
}

/** The demo's badge class for a tone. */
export const TONE_CLASS: Record<Badge['tone'], string> = {
  '': 't-muted',
  ok: 't-ok',
  run: 't-run',
  info: 't-info',
  wait: 't-wait',
  warn: 't-warn',
  off: 't-err',
};

/** The icon of a step in the stepper and on its badge, as in the demo. */
export const STATUS_ICON: Record<StepStatus, IconName> = {
  waiting: 'circle',
  queued: 'clock',
  running: 'loader',
  done: 'shield',
  in_review: 'shield',
  unreviewed: 'alert',
  passed: 'check',
  changes_requested: 'pencil',
  accepted: 'check',
  rejected: 'x',
  stale: 'rotate',
  needs_user: 'bell',
  paused_quota: 'pause',
  interrupted: 'alert',
  cancelled: 'square',
};

/** How a run ended, for the run history. */
export const RUN_RESULT: Record<RunStatus, Badge & { icon: IconName }> = {
  queued: { label: 'Chờ tới lượt', tone: '', icon: 'clock' },
  running: { label: 'Đang chạy', tone: 'run', icon: 'loader' },
  cancel_requested: { label: 'Đang dừng', tone: 'run', icon: 'loader' },
  succeeded: { label: 'Thành công', tone: 'ok', icon: 'check' },
  failed: { label: 'Thất bại', tone: 'off', icon: 'x' },
  timed_out: { label: 'Hết giờ', tone: 'off', icon: 'clock' },
  auth_or_quota: { label: 'Bị từ chối', tone: 'warn', icon: 'key' },
  quota_exhausted: { label: 'Hết hạn mức', tone: 'warn', icon: 'pause' },
  needs_login: { label: 'Cần đăng nhập', tone: 'warn', icon: 'key' },
  interrupted: { label: 'Gián đoạn', tone: 'warn', icon: 'alert' },
  cancelled: { label: 'Đã hủy', tone: '', icon: 'square' },
};
