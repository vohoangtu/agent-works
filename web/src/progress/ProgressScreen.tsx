import { useCallback, useEffect, useState } from 'react';

import { messageOf, type Agent, type Progress, type Run, type Workflow } from '../api.ts';
import { CaseHeader, caseHref } from '../CaseHeader.tsx';
import { useApi } from '../context.ts';
import { formatDuration, formatTime } from '../format.ts';
import { Icon } from '../Icon.tsx';
import { isPending, useLive } from '../useLive.ts';
import { isRunning, nextAction } from './action.ts';
import { RunLog } from './RunLog.tsx';
import { RUN_RESULT, TONE_CLASS } from './status.ts';
import { StepList } from './StepList.tsx';

interface Live {
  progress: Progress;
  /** Every run of the case, newest first. */
  runs: Run[];
}

const busyLive = (live: Live) => isRunning(live.progress) || live.runs.some(isPending);
const HISTORY = 15;

export function ProgressScreen({ caseId }: { caseId: string }) {
  const api = useApi();
  const load = useCallback(async (): Promise<Live> => {
    const [progress, runs] = await Promise.all([api.progress(caseId), api.runs(caseId)]);
    return { progress, runs };
  }, [api, caseId]);
  const { data, error, reload } = useLive(load, busyLive);
  const [workflow, setWorkflow] = useState<Workflow>();
  const [agents, setAgents] = useState<Agent[]>([]);
  const [busy, setBusy] = useState(false);
  const [actionError, setActionError] = useState('');

  useEffect(() => {
    // Names and persona versions of the team; they change only on the Đội screen.
    Promise.all([api.workflow(caseId), api.agents(caseId)]).then(
      ([found, team]) => {
        setWorkflow(found);
        setAgents(team);
      },
      () => undefined,
    );
  }, [api, caseId]);

  async function act(action: () => Promise<unknown>) {
    setBusy(true);
    setActionError('');
    try {
      await action();
    } catch (reason) {
      setActionError(messageOf(reason));
    }
    await reload();
    setBusy(false);
  }

  const progress = data?.progress;
  const runs = data?.runs ?? [];
  const action = progress ? nextAction(progress) : undefined;
  const canStart =
    !busy && progress !== undefined && !isRunning(progress) && progress.confirmed_version !== null;
  const run = (from: Progress['steps'][number]['step'] | null) =>
    void act(() => api.runWorkflow(caseId, from, crypto.randomUUID()));

  return (
    <div className="page">
      <CaseHeader caseId={caseId} current="progress">
        {action?.kind === 'run' && (
          <button
            type="button"
            className="btn primary"
            disabled={!canStart}
            onClick={() => run(null)}
          >
            <Icon name="play" />
            {action.label === 'Chạy' ? 'Chạy quy trình' : action.label}
          </button>
        )}
        <a className="btn" href={caseHref(caseId, 'workflow')}>
          <Icon name="pencil" />
          Sửa quy trình
        </a>
      </CaseHeader>
      {(error || actionError) && (
        <p className="alert error" role="alert">
          {actionError || error}
        </p>
      )}
      {progress?.decision_expired && (
        <p className="alert warn">
          Kết quả bạn đã chấp nhận hết hiệu lực vì yêu cầu hoặc tài liệu đã đổi.
        </p>
      )}
      {!progress ? (
        !error && <p className="muted">Đang tải tiến trình…</p>
      ) : (
        <>
          <div className="grid progress-grid">
            <section aria-label="Các bước">
              <StepList
                caseId={caseId}
                progress={progress}
                workflow={workflow}
                agents={agents}
                canStart={canStart}
                busy={busy}
                onRun={run}
                onStop={(id) => void act(() => api.stopRun(caseId, id))}
              />
            </section>
            <section className="grid">
              <LogCard caseId={caseId} runs={runs} agents={agents} titles={titlesOf(progress)} />
              <QueueCard runs={runs} agents={agents} titles={titlesOf(progress)} />
            </section>
          </div>
          <HistoryCard runs={runs} agents={agents} titles={titlesOf(progress)} />
        </>
      )}
    </div>
  );
}

type Titles = Record<string, string>;

function titlesOf(progress: Progress): Titles {
  return Object.fromEntries(progress.steps.map((step) => [step.step, step.title]));
}

/** What a run was for, in the owner's words. */
function workOf(run: Run, titles: Titles): string {
  if (run.lessons) return 'Rút bài học';
  if (run.step === null) return 'Trả lời trò chuyện';
  if (run.step === 'review') return 'Chấm tài liệu';
  return titles[run.step] ?? run.step;
}

function agentName(run: Run, agents: Agent[]): string {
  return agents.find((agent) => agent.id === run.agent_id)?.persona.name ?? 'Agent';
}

interface ListProps {
  runs: Run[];
  agents: Agent[];
  titles: Titles;
}

function LogCard({ caseId, runs, agents, titles }: ListProps & { caseId: string }) {
  // The run that works now, otherwise the newest one that started.
  const shown =
    runs.find((run) => run.status === 'running' || run.status === 'cancel_requested') ??
    runs.find((run) => run.started_at !== null);
  const live = shown !== undefined && isPending(shown);
  return (
    <div className="card tight">
      <div className="log-head">
        <h2>
          <Icon name="terminal" />
          Log lượt chạy
        </h2>
        {live ? (
          <span className="live-tag">Trực tiếp</span>
        ) : (
          <span className="hint">Lượt gần nhất</span>
        )}
      </div>
      {shown ? (
        <>
          <p className="hint log-what">
            #{runs.length - runs.indexOf(shown)} · {workOf(shown, titles)} ·{' '}
            {agentName(shown, agents)}
          </p>
          <RunLog key={shown.id} caseId={caseId} run={shown} />
        </>
      ) : (
        <pre className="log">Chưa có lượt chạy nào.</pre>
      )}
      <p className="hint log-note">
        Mật khẩu, khóa bị che trước khi hiện. Tải lại trang vẫn thấy phần log đã có.
      </p>
    </div>
  );
}

function QueueCard({ runs, agents, titles }: ListProps) {
  const waiting = runs
    .filter((run) => run.status === 'queued')
    .sort((a, b) => (a.queue_position ?? 0) - (b.queue_position ?? 0));
  return (
    <div className="card tight">
      <div className="card-h">
        <h2>Hàng đợi</h2>
      </div>
      {waiting.length === 0 ? (
        <p className="muted queue-empty">
          Không có lượt nào chờ. Mỗi hồ sơ chạy một lượt ghi tại một thời điểm.
        </p>
      ) : (
        <ol className="queue">
          {waiting.map((run) => (
            <li key={run.id}>
              {workOf(run, titles)} · {agentName(run, agents)}{' '}
              <span className="badge t-muted">
                <Icon name="clock" />
                Chờ
              </span>
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}

function HistoryCard({ runs, agents, titles }: ListProps) {
  const [all, setAll] = useState(false);
  const shown = all ? runs : runs.slice(0, HISTORY);
  return (
    <section className="card">
      <div className="card-h">
        <h2>
          <Icon name="history" />
          Lịch sử lượt chạy
        </h2>
        <span className="hint">Mỗi lượt ghi agent, phiên bản persona, engine và kết quả</span>
      </div>
      {runs.length === 0 ? (
        <p className="muted">Chưa có lượt chạy nào.</p>
      ) : (
        <>
          <div className="tbl-wrap">
            <table>
              <thead>
                <tr>
                  <th scope="col">Lượt</th>
                  <th scope="col">Agent</th>
                  <th scope="col">Việc</th>
                  <th scope="col">Persona</th>
                  <th scope="col">Engine</th>
                  <th scope="col">Kết quả</th>
                  <th scope="col">Thời gian</th>
                </tr>
              </thead>
              <tbody>
                {shown.map((run, index) => {
                  const result = RUN_RESULT[run.status];
                  return (
                    <tr key={run.id}>
                      <td className="mono">#{runs.length - index}</td>
                      <td>{agentName(run, agents)}</td>
                      <td>{workOf(run, titles)}</td>
                      <td className="num">v{run.persona_version}</td>
                      <td>
                        {run.engine ? <code>{run.engine}</code> : '—'}
                        {run.model && (
                          <>
                            {' · '}
                            <code>{run.model}</code>
                          </>
                        )}
                      </td>
                      <td>
                        <span
                          className={`badge ${TONE_CLASS[result.tone]}`}
                          title={run.problem ?? undefined}
                        >
                          <Icon name={result.icon} spin={result.icon === 'loader'} />
                          {result.label}
                        </span>
                      </td>
                      <td className="num">
                        {duration(run)}
                        <small className="hint block">
                          {formatTime(run.started_at ?? run.queued_at)}
                        </small>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          {runs.length > HISTORY && (
            <button type="button" className="btn sm" onClick={() => setAll(!all)}>
              {all ? 'Thu gọn' : `Xem cả ${runs.length} lượt`}
            </button>
          )}
          <p className="hint">
            Các loại kết quả: Thành công · Thất bại · Hết giờ · Đã hủy · Hết hạn mức · Gián đoạn.
          </p>
        </>
      )}
    </section>
  );
}

function duration(run: Run): string {
  if (!run.started_at) return 'Chưa chạy';
  const start = new Date(run.started_at).getTime();
  const end = run.finished_at ? new Date(run.finished_at).getTime() : Date.now();
  if (Number.isNaN(start) || Number.isNaN(end)) return '—';
  return run.finished_at ? formatDuration(end - start) : `đã chạy ${formatDuration(end - start)}`;
}
