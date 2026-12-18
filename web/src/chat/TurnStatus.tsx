import { useState } from 'react';

import { messageOf, type Run, type RunStatus } from '../api.ts';
import { useApi } from '../context.ts';
import { isPending } from '../useLive.ts';

const FAILURES: Partial<Record<RunStatus, string>> = {
  failed: 'Lượt trả lời bị lỗi.',
  timed_out: 'Quá thời gian chờ câu trả lời.',
  auth_or_quota: 'Engine từ chối: kiểm tra đăng nhập hoặc hạn mức.',
  quota_exhausted: 'Engine đã hết hạn mức.',
  needs_login: 'Engine chưa đăng nhập trên máy này.',
  interrupted: 'Lượt bị gián đoạn vì Studio khởi động lại.',
  cancelled: 'Bạn đã dừng lượt này.',
};

interface Props {
  caseId: string;
  turn: Run;
  onChanged: () => Promise<void>;
}

/** Progress of the reply, with a way out: stop while writing, retry after a failure. */
export function TurnStatus({ caseId, turn, onChanged }: Props) {
  const api = useApi();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const pending = isPending(turn);

  async function act(action: (caseId: string, run: string) => Promise<Run>) {
    setBusy(true);
    setError('');
    try {
      await action(caseId, turn.id);
    } catch (reason) {
      setError(messageOf(reason));
    }
    await onChanged();
    setBusy(false);
  }

  return (
    <div className={pending ? 'turn live' : 'turn alert error'}>
      <div role="status">
        {pending ? <Progress turn={turn} /> : <span>{FAILURES[turn.status]}</span>}
        {turn.problem && <span> {turn.problem}</span>}
        {!pending && <span> Tin nhắn của bạn vẫn được lưu.</span>}
      </div>
      {error && <p role="alert">{error}</p>}
      {pending ? (
        <button
          type="button"
          className="btn small"
          disabled={busy || turn.status === 'cancel_requested'}
          onClick={() => act(api.stopRun)}
        >
          Dừng
        </button>
      ) : (
        <button
          type="button"
          className="btn small"
          disabled={busy}
          onClick={() => act(api.retryRun)}
        >
          Thử lại
        </button>
      )}
    </div>
  );
}

function Progress({ turn }: { turn: Run }) {
  const label =
    turn.status === 'queued'
      ? `Đang chờ tới lượt${turn.queue_position ? ` (vị trí ${turn.queue_position})` : ''}…`
      : turn.status === 'cancel_requested'
        ? 'Đang dừng…'
        : 'Người tiếp nhận đang soạn…';
  return (
    <span className="typing">
      <i aria-hidden="true" />
      <i aria-hidden="true" />
      <i aria-hidden="true" />
      {label}
    </span>
  );
}
