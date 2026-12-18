import { useEffect, useRef, useState, type FormEvent } from 'react';

import {
  DEFAULT_TEAM,
  messageOf,
  teamName,
  type CaseStatus,
  type CaseSummary,
  type StepStatus,
  type TeamTemplate,
  type WorkflowTemplate,
} from './api.ts';
import { useApi } from './context.ts';
import { formatTime } from './format.ts';
import { Icon, type IconName } from './Icon.tsx';
import { STEP_TITLES } from './templates/summary.ts';

type Tone = 'ok' | 'run' | 'wait' | 'warn' | 'err' | 'info' | 'muted';

/** How a case status looks: in the list and at the top of the overview. */
export const STATUSES: Record<
  CaseStatus | 'archived',
  { label: string; icon: IconName; tone: Tone }
> = {
  talking: { label: 'Đang trao đổi', icon: 'msg', tone: 'info' },
  needs_you: { label: 'Chờ bạn', icon: 'bell', tone: 'wait' },
  working: { label: 'Đang làm', icon: 'loader', tone: 'run' },
  reviewing: { label: 'Chờ duyệt', icon: 'shield', tone: 'info' },
  stale: { label: 'Cần làm lại', icon: 'rotate', tone: 'warn' },
  done: { label: 'Xong', icon: 'check', tone: 'ok' },
  rejected: { label: 'Đã bỏ', icon: 'x', tone: 'err' },
  archived: { label: 'Lưu trữ', icon: 'archive', tone: 'muted' },
};

type Filter =
  'all' | 'needs_you' | 'working' | 'talking' | 'stale' | 'done' | 'rejected' | 'archived';

const FILTERS: { id: Filter; label: string; matches: (status: CaseStatus) => boolean }[] = [
  { id: 'all', label: 'Tất cả', matches: () => true },
  { id: 'needs_you', label: 'Chờ bạn', matches: (status) => status === 'needs_you' },
  {
    id: 'working',
    label: 'Đang làm',
    matches: (status) => status === 'working' || status === 'reviewing',
  },
  { id: 'talking', label: 'Đang trao đổi', matches: (status) => status === 'talking' },
  { id: 'stale', label: 'Cần làm lại', matches: (status) => status === 'stale' },
  { id: 'done', label: 'Xong', matches: (status) => status === 'done' },
  { id: 'rejected', label: 'Đã bỏ', matches: (status) => status === 'rejected' },
  { id: 'archived', label: 'Lưu trữ', matches: () => true },
];

/** The colour of a step in the card's progress bar. */
type Dot = '' | 'ok' | 'run' | 'wait' | 'warn';

export function stepDot(status: StepStatus): Dot {
  switch (status) {
    case 'accepted':
    case 'passed':
      return 'ok';
    case 'queued':
    case 'running':
    case 'in_review':
      return 'run';
    case 'stale':
      return 'warn';
    case 'waiting':
    case 'rejected':
      return '';
    default:
      return 'wait';
  }
}

function isFilter(value: string | null): value is Filter {
  return FILTERS.some((item) => item.id === value);
}

export function CaseList({ query = '' }: { query?: string }) {
  const api = useApi();
  const [cases, setCases] = useState<CaseSummary[]>();
  const [archived, setArchived] = useState<CaseSummary[]>([]);
  const [search, setSearch] = useState('');
  const asked = new URLSearchParams(query).get('loc');
  const [filter, setFilter] = useState<Filter>(isFilter(asked) ? asked : 'all');
  const [error, setError] = useState('');

  useEffect(() => {
    if (isFilter(asked)) setFilter(asked);
  }, [asked]);

  useEffect(() => {
    api.cases().then(setCases, (reason) => setError(messageOf(reason)));
    // The archive only adds a count and a filter, so a failure there hides nothing else.
    api.cases(true).then(setArchived, () => setArchived([]));
  }, [api]);

  const wanted = search.trim().toLowerCase();
  const pool = filter === 'archived' ? archived : (cases ?? []);
  const shown = pool.filter(
    (item) =>
      FILTERS.find((each) => each.id === filter)!.matches(item.status) &&
      (!wanted || `${item.name} ${item.description}`.toLowerCase().includes(wanted)),
  );
  const count = (id: Filter) =>
    id === 'archived'
      ? archived.length
      : (cases ?? []).filter((item) => FILTERS.find((each) => each.id === id)!.matches(item.status))
          .length;
  const empty = cases?.length === 0 && filter === 'all';

  return (
    <div className="page wide">
      <div className="page-head">
        <div>
          <h1>Hồ sơ tư vấn</h1>
          <p>
            Mỗi hồ sơ là một việc: trò chuyện, xác nhận yêu cầu, rồi đội bạn chọn làm ra tài liệu
            cho bạn duyệt.
          </p>
        </div>
        <NewCase />
      </div>
      {error && (
        <p className="alert error" role="alert">
          {error}
        </p>
      )}
      <div className="toolbar">
        <div className="search">
          <Icon name="search" />
          <label className="sr-only" htmlFor="case-search">
            Tìm hồ sơ
          </label>
          <input
            id="case-search"
            type="search"
            placeholder="Tìm theo tên hoặc mô tả"
            autoComplete="off"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        </div>
        <div className="chips" role="group" aria-label="Lọc theo trạng thái">
          {FILTERS.map((item) => (
            <button
              key={item.id}
              type="button"
              className="chip"
              aria-pressed={filter === item.id}
              onClick={() => setFilter(item.id)}
            >
              {item.label} <span className="cnt">{count(item.id)}</span>
            </button>
          ))}
        </div>
      </div>
      {!cases && !error && <p className="muted">Đang tải hồ sơ…</p>}
      {cases && shown.length === 0 && (
        <div className="card empty">
          <Icon name="folder" />
          <h3>{empty ? 'Chưa có hồ sơ nào' : 'Không có hồ sơ nào ở mục này'}</h3>
          <p>
            {empty
              ? 'Bấm “Tạo hồ sơ” để bắt đầu trò chuyện với Người tiếp nhận.'
              : 'Thử bỏ bộ lọc hoặc tạo hồ sơ mới.'}
          </p>
          {filter !== 'all' && (
            <button type="button" className="btn" onClick={() => setFilter('all')}>
              Xem tất cả
            </button>
          )}
        </div>
      )}
      {shown.length > 0 && (
        <div className="case-grid">
          {shown.map((item) => (
            <CaseCard key={item.id} item={item} />
          ))}
        </div>
      )}
    </div>
  );
}

/** The reviewer's dot, read from what each document step says about its review. */
function reviewDot({ status, steps }: CaseSummary): Dot {
  if (status === 'reviewing' || steps.includes('in_review')) return 'run';
  if (steps.some((step) => ['queued', 'running', 'stale'].includes(step))) return '';
  if (steps.some((step) => step === 'changes_requested' || step === 'needs_user')) return 'warn';
  return steps.every((step) => ['passed', 'accepted', 'rejected'].includes(step)) ? 'ok' : '';
}

/** The owner's final decision. */
function decideDot({ status, waiting }: CaseSummary): Dot {
  if (status === 'done') return 'ok';
  return waiting.some((item) => item.kind === 'decide') ? 'wait' : '';
}

function CaseCard({ item }: { item: CaseSummary }) {
  const status = STATUSES[item.archived_at ? 'archived' : item.status];
  // One bar per step, as in the overview: the talk, the requirement to
  // confirm, then one per document step.
  const confirmed = item.status !== 'talking' || item.steps.some((step) => step !== 'waiting');
  const confirm = confirmed
    ? 'ok'
    : item.waiting.some((w) => w.kind === 'confirm')
      ? 'wait'
      : 'run';
  const writes = item.steps.length > 0;
  const dots = [
    confirmed ? 'ok' : 'run',
    confirm,
    ...item.steps.map(stepDot),
    ...(writes && item.reviewed ? [reviewDot(item)] : []),
    ...(writes ? [decideDot(item)] : []),
  ];
  const done = dots.filter((dot) => dot === 'ok').length;
  return (
    <a className="case-card" href={`#/ho-so/${item.id}/tong-quan`}>
      <div className="case-card-head">
        <div>
          <h3>{item.name}</h3>
          <small className="case-team">Đội {teamName(item.team)}</small>
        </div>
        <span className={`badge t-${status.tone}`}>
          <Icon name={status.icon} spin={status.icon === 'loader'} />
          {status.label}
        </span>
      </div>
      {item.description && <p>{item.description}</p>}
      {item.waiting[0] && (
        <div className="why">
          <Icon name="bell" small />
          <span>
            {item.waiting[0].text}
            {item.waiting.length > 1 && ` (và ${item.waiting.length - 1} việc khác)`}
          </span>
        </div>
      )}
      <div className="foot">
        <span className="dots" title={`${done}/${dots.length} bước xong`}>
          <span className="sr-only">
            {done} trên {dots.length} bước xong
          </span>
          {dots.map((dot, index) => (
            <span key={index} className={`dot ${dot}`} />
          ))}
        </span>
        <span>Cập nhật {formatTime(item.updated_at)}</span>
      </div>
    </a>
  );
}

function NewCase() {
  const api = useApi();
  const dialog = useRef<HTMLDialogElement>(null);
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [teams, setTeams] = useState<TeamTemplate[]>([]);
  const [team, setTeam] = useState(DEFAULT_TEAM);
  const [templates, setTemplates] = useState<WorkflowTemplate[]>([]);
  const [template, setTemplate] = useState('');
  const [creating, setCreating] = useState(false);
  const [error, setError] = useState('');

  useEffect(() => {
    // Without the lists the case simply starts as Studio's consulting team.
    api.teamTemplates().then(setTeams, () => setTeams([]));
    api.workflowTemplates().then(setTemplates, () => setTemplates([]));
  }, [api]);

  const chosen = teams.find((item) => item.id === team);
  const ofTeam = templates.filter((item) => item.team === team);

  async function create(event: FormEvent) {
    event.preventDefault();
    setCreating(true);
    setError('');
    try {
      const created = await api.createCase(name, description, team, template || undefined);
      dialog.current?.close();
      window.location.hash = `#/ho-so/${created.id}`;
    } catch (reason) {
      setError(messageOf(reason));
      setCreating(false);
    }
  }

  return (
    <>
      <button type="button" className="btn primary" onClick={() => dialog.current?.showModal()}>
        <Icon name="plus" />
        Tạo hồ sơ
      </button>
      <dialog ref={dialog} aria-labelledby="new-case-title">
        <form className="modal" onSubmit={create}>
          <div className="modal-h">
            <h2 id="new-case-title">Tạo hồ sơ</h2>
            <button
              type="button"
              className="icon-btn"
              aria-label="Đóng"
              onClick={() => dialog.current?.close()}
            >
              <Icon name="x" />
            </button>
          </div>
          <div className="modal-b">
            {error && (
              <p className="alert error" role="alert">
                {error}
              </p>
            )}
            <div className="field">
              <label htmlFor="case-name">
                Tên hồ sơ <span className="req">*</span>
              </label>
              <input
                id="case-name"
                required
                autoFocus
                maxLength={120}
                placeholder="Ví dụ: Mở tiệm bánh mì ở Huế"
                value={name}
                onChange={(event) => setName(event.target.value)}
              />
            </div>
            <div className="field">
              <label htmlFor="case-description">Mô tả ngắn</label>
              <textarea
                id="case-description"
                rows={3}
                maxLength={2000}
                placeholder="Một hai câu về việc bạn cần tư vấn"
                value={description}
                onChange={(event) => setDescription(event.target.value)}
              />
              <span className="hint">Không bắt buộc. Người tiếp nhận sẽ hỏi thêm.</span>
            </div>
            <div className="field">
              <label htmlFor="case-team">Đội</label>
              <select
                id="case-team"
                aria-describedby="case-team-hint"
                value={team}
                onChange={(event) => {
                  setTeam(event.target.value);
                  setTemplate('');
                }}
              >
                {teams.length === 0 && <option value={DEFAULT_TEAM}>Tư vấn</option>}
                {teams.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.name} ({item.agents.length} agent)
                  </option>
                ))}
              </select>
              {chosen && (
                <span className="hint" id="case-team-hint">
                  {chosen.description}
                </span>
              )}
            </div>
            <div className="field">
              <label htmlFor="case-workflow">Quy trình</label>
              <select
                id="case-workflow"
                value={template}
                onChange={(event) => setTemplate(event.target.value)}
              >
                <option value="">Mặc định của đội</option>
                {ofTeam.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.name}
                  </option>
                ))}
              </select>
              {chosen && !template && (
                <span className="hint">
                  {chosen.steps.map((kind) => STEP_TITLES[kind]).join(' → ')} → Reviewer chấm
                </span>
              )}
            </div>
          </div>
          <div className="modal-f">
            <button type="button" className="btn" onClick={() => dialog.current?.close()}>
              Hủy
            </button>
            <button type="submit" className="btn primary" disabled={creating}>
              {creating ? 'Đang tạo…' : 'Tạo và bắt đầu trò chuyện'}
            </button>
          </div>
        </form>
      </dialog>
    </>
  );
}
