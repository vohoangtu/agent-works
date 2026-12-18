import { useCallback, useEffect, useRef, useState } from 'react';

import {
  messageOf,
  type Progress,
  type Requirement,
  type Step,
  type StepDocument,
  type StepState,
} from '../api.ts';
import { CaseHeader, caseHref } from '../CaseHeader.tsx';
import { useApi } from '../context.ts';
import { download } from '../download.ts';
import { barKind, stillWriting, type SentChange } from './decide.ts';
import { formatTime } from '../format.ts';
import { Icon, type IconName } from '../Icon.tsx';
import { Markdown } from '../Markdown.tsx';
import { trace } from '../overview/trace.ts';
import { allSteps, isRunning } from '../progress/action.ts';
import { ReviseForm } from '../progress/ReviseForm.tsx';
import { fileOf, STATUS, STATUS_ICON, TONE_CLASS, type Badge } from '../progress/status.ts';
import { useLive } from '../useLive.ts';
import { diffLines, fold, reasonFor } from './compare.ts';

const REQUIREMENT = 'requirement';
type DocKey = Step | typeof REQUIREMENT;
type Tab = 'doc' | 'history' | 'diff' | 'trace' | 'review';

/** One version of any document of the case, the requirement brief included. */
interface Version {
  version: number;
  content: string;
  created_at: string;
  author: string;
  why: string;
  source?: StepDocument;
}

interface Library {
  steps: Partial<Record<Step, StepDocument[]>>;
  requirements: Requirement[];
}

const TABS: { id: Tab; label: string; icon: IconName }[] = [
  { id: 'doc', label: 'Đọc', icon: 'eye' },
  { id: 'history', label: 'Lịch sử phiên bản', icon: 'history' },
  { id: 'diff', label: 'So sánh', icon: 'diff' },
  { id: 'trace', label: 'Truy vết YC', icon: 'link' },
  { id: 'review', label: 'Nghiệm thu', icon: 'shield' },
];

/** The part of the address after `?`, e.g. `doc=analysis&tab=diff`. */
function useQuery(): URLSearchParams {
  return new URLSearchParams(window.location.hash.split('?')[1] ?? '');
}

export function DocumentsScreen({ caseId }: { caseId: string }) {
  const api = useApi();
  const query = useQuery();
  const loadProgress = useCallback(() => api.progress(caseId), [api, caseId]);
  const { data: progress, error, reload } = useLive(loadProgress, isRunning);
  const [library, setLibrary] = useState<Library>();
  const [loadError, setLoadError] = useState('');
  const [busy, setBusy] = useState(false);
  const [actionError, setActionError] = useState('');
  const [sentChange, setSent] = useState<SentChange | null>(null);

  // New versions come with a new status of their step.
  const changes = progress?.steps
    .map((step) => `${step.step}:${step.document?.version}:${step.status}`)
    .join(',');
  const confirmed = progress?.confirmed_version;
  useEffect(() => {
    if (!progress) return;
    const steps = progress.steps.map((step) => step.step);
    Promise.all([
      Promise.all(steps.map((step) => api.documents(caseId, step))),
      api.requirements(caseId),
    ]).then(
      ([documents, requirements]) => {
        setLibrary({
          steps: Object.fromEntries(steps.map((step, index) => [step, documents[index] ?? []])),
          requirements: [...requirements].sort((a, b) => b.version - a.version),
        });
        setLoadError('');
      },
      (reason) => setLoadError(messageOf(reason)),
    );
  }, [api, caseId, changes, confirmed]);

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

  const failure = actionError || error || loadError;
  if (!progress || !library) {
    return (
      <div className="page">
        <CaseHeader caseId={caseId} current="documents" />
        {failure ? (
          <p className="alert error" role="alert">
            {failure}
          </p>
        ) : (
          <p className="muted">Đang tải tài liệu…</p>
        )}
      </div>
    );
  }

  const written = progress.steps.filter((step) => (library.steps[step.step] ?? []).length > 0);
  if (written.length === 0 && library.requirements.length === 0) {
    return (
      <div className="page">
        <CaseHeader caseId={caseId} current="documents" />
        <div className="card empty">
          <Icon name="file" />
          <h3>Chưa có tài liệu nào</h3>
          <p>Tài liệu xuất hiện sau khi quy trình chạy xong từng bước.</p>
          <a className="btn" href={caseHref(caseId, 'progress')}>
            Tới Tiến trình
          </a>
        </div>
      </div>
    );
  }

  const keys: DocKey[] = [
    ...(library.requirements.length > 0 ? [REQUIREMENT as DocKey] : []),
    ...written.map((step) => step.step),
  ];
  const asked = query.get('doc') as DocKey | null;
  const key: DocKey = asked && keys.includes(asked) ? asked : (keys.at(-1) ?? REQUIREMENT);
  const state = progress.steps.find((step) => step.step === key);
  const versions = versionsOf(key, library);
  const picked = Number(query.get('v'));
  const current = versions.find((item) => item.version === picked) ?? versions[0]!;
  const tabs = state ? TABS : TABS.filter((tab) => tab.id !== 'review' && tab.id !== 'trace');
  const tab = tabs.find((item) => item.id === query.get('tab'))?.id ?? 'doc';
  const title = state?.title ?? 'Bản tóm tắt yêu cầu';
  const href = (change: Record<string, string | number>) => {
    const next = new URLSearchParams({ doc: key, tab, v: String(current.version) });
    for (const [name, value] of Object.entries(change)) next.set(name, String(value));
    return `${caseHref(caseId, 'documents')}?${next}`;
  };
  const latestOfEach = keys.flatMap((each) => versionsOf(each, library).slice(0, 1));
  const canRevise =
    !busy &&
    !isRunning(progress) &&
    state !== undefined &&
    state.status !== 'stale' &&
    current.version === versions[0]?.version;
  const sent =
    state !== undefined &&
    stillWriting(sentChange, state.step, versions[0]?.version ?? 0, state.run?.status);

  return (
    <div className="page">
      {failure && (
        <p className="alert error" role="alert">
          {failure}
        </p>
      )}
      <div className="doc-layout">
        <nav className="doc-list" aria-label="Danh sách tài liệu">
          {keys.map((each) => {
            const latest = versionsOf(each, library)[0];
            const step = progress.steps.find((item) => item.step === each);
            const badge = step ? docBadge(progress, step) : requirementBadge(library.requirements);
            return (
              <a
                key={each}
                className="doc-link"
                href={`${caseHref(caseId, 'documents')}?doc=${each}`}
                aria-current={each === key ? 'page' : undefined}
              >
                <b>{step?.title ?? 'Bản tóm tắt yêu cầu'}</b>
                <small>Phiên bản {latest?.version}</small>
                <span className={`badge ${TONE_CLASS[badge.tone]}`}>
                  <Icon name={badge.icon} spin={badge.icon === 'loader'} />
                  {badge.label}
                </span>
              </a>
            );
          })}
          <button
            type="button"
            className="btn sm"
            onClick={() =>
              download('tai-lieu.md', latestOfEach.map((item) => item.content).join('\n\n---\n\n'))
            }
          >
            <Icon name="download" />
            Tải cả gói (.md)
          </button>
        </nav>

        <div className="doc-main">
          {state && (
            <DecideBar
              progress={progress}
              state={state}
              version={current.version}
              busy={busy}
              canRevise={canRevise}
              sent={sent}
              onDecide={(accept) => void act(() => api.decide(caseId, accept))}
              teamHref={caseHref(caseId, 'team')}
              progressHref={caseHref(caseId, 'progress')}
              onRevise={(note) =>
                void act(async () => {
                  await api.revise(caseId, state.step, note, crypto.randomUUID());
                  setSent({ step: state.step, version: versions[0]?.version ?? 0 });
                })
              }
            />
          )}
          {sent && (
            <div className="alert info" role="status">
              <Icon name="rotate" />
              <div className="grow">
                <b>Đã gửi yêu cầu sửa</b>
                <p>Agent đang viết bản mới; bản cũ vẫn được giữ.</p>
              </div>
              <a className="btn sm" href={caseHref(caseId, 'progress')}>
                Tới Tiến trình
              </a>
            </div>
          )}
          {state?.status === 'stale' && (
            <div className="alert warn">
              <Icon name="rotate" />
              <div className="grow">
                <b>Cần làm lại</b>
                <p>Tài liệu này làm theo bản yêu cầu cũ. Kết quả duyệt cũ hết hiệu lực.</p>
              </div>
              <a className="btn sm" href={caseHref(caseId, 'progress')}>
                Tới Tiến trình
              </a>
            </div>
          )}
          <div className="doc-head">
            <div>
              <h1>
                {title} <span className="muted num doc-v">v{current.version}</span>
              </h1>
              <p className="muted">
                {current.author} · {current.why} · {formatTime(current.created_at)}
              </p>
            </div>
            <div className="btn-row">
              <label className="sr-only" htmlFor="doc-version">
                Chọn phiên bản
              </label>
              <select
                id="doc-version"
                className="version-select"
                value={current.version}
                onChange={(event) => {
                  window.location.hash = href({ v: event.target.value });
                }}
              >
                {versions.map((item) => (
                  <option key={item.version} value={item.version}>
                    Phiên bản {item.version}
                  </option>
                ))}
              </select>
              <button
                type="button"
                className="btn sm"
                onClick={() => download(`${fileName(key)}-v${current.version}.md`, current.content)}
              >
                <Icon name="download" />
                Tải .md
              </button>
            </div>
          </div>
          <div className="tabs" role="tablist" aria-label="Chế độ xem">
            {tabs.map((item) => (
              <a
                key={item.id}
                className="tab"
                role="tab"
                aria-selected={item.id === tab}
                href={href({ tab: item.id })}
              >
                <Icon name={item.icon} />
                {item.label}
              </a>
            ))}
          </div>
          {tab === 'doc' && <Reading key={`${key}-${current.version}`} content={current.content} />}
          {tab === 'history' && <History versions={versions} current={current} href={href} />}
          {tab === 'diff' && <Comparison versions={versions} query={query} href={href} />}
          {tab === 'trace' && state && (
            <Trace
              requirements={library.requirements}
              confirmed={confirmed}
              version={current}
              state={state}
            />
          )}
          {tab === 'review' && <ReviewView versions={versions} current={current} />}
        </div>
      </div>
    </div>
  );
}

function fileName(key: DocKey): string {
  return key === REQUIREMENT ? 'yeu-cau' : fileOf(key);
}

function versionsOf(key: DocKey, library: Library): Version[] {
  if (key === REQUIREMENT) {
    return library.requirements.map((item) => ({
      version: item.version,
      content: item.content,
      created_at: item.created_at,
      author: item.author === 'owner' ? 'Bạn' : 'Người tiếp nhận',
      why: `${item.author === 'owner' ? 'Sửa tay' : 'Ghi lại từ trò chuyện'}${item.confirmed_at ? ' · đã xác nhận' : ''}`,
    }));
  }
  const documents = library.steps[key] ?? [];
  return documents.map((item, index) => ({
    version: item.version,
    content: item.content,
    created_at: item.created_at,
    author: `${item.author} (${item.engine})`,
    why: `${reasonFor(item, documents[index + 1])} · theo yêu cầu v${item.requirement_version}`,
    source: item,
  }));
}

type IconBadge = Badge & { icon: IconName };

function requirementBadge(requirements: Requirement[]): IconBadge {
  return requirements.some((item) => item.confirmed_at)
    ? { label: 'Đã xác nhận', tone: 'ok', icon: 'check' }
    : { label: 'Chưa xác nhận', tone: 'wait', icon: 'bell' };
}

/** Where one document stands, in the words of the demo. */
function docBadge(progress: Progress, step: StepState): IconBadge {
  if (allSteps(progress, 'accepted'))
    return { label: 'Bạn đã chấp nhận', tone: 'ok', icon: 'check' };
  if (allSteps(progress, 'rejected')) return { label: 'Đã bỏ', tone: 'off', icon: 'x' };
  if (step.status === 'stale') return { label: 'Cần làm lại', tone: 'warn', icon: 'rotate' };
  if (step.status === 'running' || step.status === 'queued') {
    return { label: 'Đang làm bản mới', tone: 'run', icon: 'loader' };
  }
  if (step.status === 'unreviewed')
    return { label: 'Chưa nghiệm thu', tone: 'warn', icon: 'alert' };
  if (step.report_passed === false) return { label: 'Reviewer: Chưa đạt', tone: 'off', icon: 'x' };
  if (step.report_passed === true) return { label: 'Reviewer: Đạt', tone: 'ok', icon: 'shield' };
  return { ...STATUS[step.status], icon: STATUS_ICON[step.status] };
}

interface DecideProps {
  progress: Progress;
  state: StepState;
  version: number;
  busy: boolean;
  canRevise: boolean;
  sent: boolean;
  onDecide: (accept: boolean) => void;
  onRevise: (note: string) => void;
  progressHref: string;
  /** Where agents draw lessons from accepted documents (CN-51). */
  teamHref: string;
}

/** The owner's last word on the documents (CN-45), or what they already said. */
function DecideBar({
  progress,
  state,
  version,
  busy,
  canRevise,
  sent,
  onDecide,
  onRevise,
  progressHref,
  teamHref,
}: DecideProps) {
  const [revising, setRevising] = useState(false);
  if (allSteps(progress, 'accepted') || allSteps(progress, 'rejected')) {
    const accepted = allSteps(progress, 'accepted');
    return (
      <div className={`alert ${accepted ? 'ok' : 'err'}`}>
        <Icon name={accepted ? 'check' : 'x'} />
        <div className="grow">
          <b>{accepted ? 'Bạn đã chấp nhận bộ tài liệu' : 'Bạn đã bỏ bộ tài liệu'}</b>
          <p>Nếu tài liệu hoặc yêu cầu đổi, quyết định này hết hiệu lực.</p>
          {accepted && (
            <p>
              Agent viết tài liệu giờ có thể rút bài học từ đó, bạn duyệt rồi mới dùng.{' '}
              <a href={teamHref}>Mở thẻ Đội</a>
            </p>
          )}
        </div>
      </div>
    );
  }
  // At a pause the later documents do not exist yet: the owner may only ask for a change.
  const kind = barKind(progress.decidable, state.held);
  if (!kind || sent) return null;
  const holding = kind === 'held';
  const note = holding
    ? 'Reviewer chưa chấm. Bạn xem rồi yêu cầu sửa, hoặc chạy tiếp ở màn Tiến trình.'
    : state.report_passed === false
      ? 'Reviewer chưa đạt sau các lần tự sửa. Bạn vẫn quyết định được.'
      : state.status === 'unreviewed'
        ? 'Reviewer chưa chấm xong, tài liệu Chưa nghiệm thu. Bạn có thể quyết định luôn.'
        : 'Reviewer đã chấm Đạt. Quyết định cuối là của bạn.';
  return (
    <div className="alert wait decide" role="region" aria-label="Quyết định">
      <Icon name="bell" />
      <div className="grow">
        <b>
          {holding ? 'Đang dừng chờ bạn' : 'Đến lượt bạn'}: {state.title} v{version}
        </b>
        <p>
          {note}
          {!holding && ' Chấp nhận hoặc Bỏ áp dụng cho cả bộ tài liệu.'}
        </p>
        {revising ? (
          <ReviseForm
            disabled={!canRevise}
            onCancel={() => setRevising(false)}
            onSubmit={(text) => {
              setRevising(false);
              onRevise(text);
            }}
          />
        ) : (
          <div className="btn-row">
            {!holding && (
              <button
                type="button"
                className="btn primary"
                disabled={busy}
                onClick={() => onDecide(true)}
              >
                <Icon name="check" />
                Chấp nhận
              </button>
            )}
            <button
              type="button"
              className="btn"
              disabled={!canRevise}
              title={
                canRevise ? undefined : 'Chỉ sửa được bản mới nhất khi không có lượt nào đang chạy'
              }
              onClick={() => setRevising(true)}
            >
              <Icon name="pencil" />
              Yêu cầu sửa
            </button>
            {holding ? (
              <a className="btn ghost" href={progressHref}>
                Mở Tiến trình
              </a>
            ) : (
              <>
                <span className="spacer" />
                <button
                  type="button"
                  className="btn danger"
                  disabled={busy}
                  onClick={() => onDecide(false)}
                >
                  <Icon name="x" />
                  Bỏ
                </button>
              </>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

function Reading({ content }: { content: string }) {
  const body = useRef<HTMLElement>(null);
  const headings = content
    .split('\n')
    .flatMap((line) => (line.startsWith('## ') ? [line.slice(3)] : []));
  return (
    <div className="doc-read">
      <article ref={body} className="prose">
        <Markdown text={content} diagrams />
      </article>
      <nav className="toc" aria-label="Mục lục">
        <h2>Mục lục</h2>
        {headings.map((heading, position) => (
          <button
            key={`${position}-${heading}`}
            type="button"
            onClick={() => body.current?.querySelectorAll('h2')[position]?.scrollIntoView()}
          >
            {heading}
          </button>
        ))}
      </nav>
    </div>
  );
}

interface HistoryProps {
  versions: Version[];
  current: Version;
  href: (change: Record<string, string | number>) => string;
}

function History({ versions, current, href }: HistoryProps) {
  return (
    <>
      <div className="tbl-wrap">
        <table>
          <thead>
            <tr>
              <th scope="col">Phiên bản</th>
              <th scope="col">Lúc</th>
              <th scope="col">Vì sao có bản này</th>
              <th scope="col">
                <span className="sr-only">Hành động</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {versions.map((item, index) => {
              const older = versions[index + 1];
              return (
                <tr key={item.version}>
                  <td className="num">
                    <b>v{item.version}</b>{' '}
                    {item.version === current.version && (
                      <span className="badge t-run">Đang xem</span>
                    )}
                  </td>
                  <td className="num">{formatTime(item.created_at)}</td>
                  <td>{item.why}</td>
                  <td>
                    <div className="btn-row">
                      <a className="btn sm" href={href({ tab: 'doc', v: item.version })}>
                        Đọc
                      </a>
                      {older && (
                        <a
                          className="btn sm"
                          href={href({ tab: 'diff', a: older.version, b: item.version })}
                        >
                          So với v{older.version}
                        </a>
                      )}
                    </div>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <p className="hint">Bản mới không bao giờ ghi đè bản cũ.</p>
    </>
  );
}

interface ComparisonProps {
  versions: Version[];
  query: URLSearchParams;
  href: (change: Record<string, string | number>) => string;
}

function Comparison({ versions, query, href }: ComparisonProps) {
  if (versions.length < 2) {
    return (
      <div className="card empty">
        <Icon name="diff" />
        <h3>Mới có một phiên bản</h3>
        <p>So sánh có khi tài liệu có từ hai phiên bản.</p>
      </div>
    );
  }
  const find = (name: string, fallback: Version) =>
    versions.find((item) => item.version === Number(query.get(name))) ?? fallback;
  const before = find('a', versions[1]!);
  const after = find('b', versions[0]!);
  const lines = diffLines(before.content, after.content);
  const added = lines.filter((line) => line.kind === 'added').length;
  const removed = lines.filter((line) => line.kind === 'removed').length;
  const picker = (name: 'a' | 'b', value: Version) => (
    <select
      id={`cmp-${name}`}
      className="version-select"
      value={value.version}
      onChange={(event) => {
        window.location.hash = href({ tab: 'diff', [name]: event.target.value });
      }}
    >
      {versions.map((item) => (
        <option key={item.version} value={item.version}>
          v{item.version}
        </option>
      ))}
    </select>
  );
  return (
    <>
      <div className="btn-row diff-pick">
        <label htmlFor="cmp-a">Từ</label>
        {picker('a', before)}
        <label htmlFor="cmp-b">đến</label>
        {picker('b', after)}
        <span className="badge t-ok">+{added} dòng</span>
        <span className="badge t-err">−{removed} dòng</span>
      </div>
      {added + removed === 0 ? (
        <div className="alert info">
          <Icon name="help" />
          <div className="grow">
            <b>Hai phiên bản giống nhau về nội dung</b>
          </div>
        </div>
      ) : (
        <div className="doc-diff" role="region" aria-label="Khác biệt giữa hai phiên bản">
          {fold(lines).map((line, position) =>
            line.kind === 'skipped' ? (
              <div key={position} className="gap">
                … {line.count} dòng không đổi
              </div>
            ) : (
              <div
                key={position}
                className={
                  line.kind === 'added' ? 'add' : line.kind === 'removed' ? 'del' : undefined
                }
              >
                {line.kind !== 'same' && (
                  <span className="sr-only">{line.kind === 'added' ? 'Thêm: ' : 'Bỏ: '}</span>
                )}
                {line.text}
              </div>
            ),
          )}
        </div>
      )}
    </>
  );
}

interface TraceProps {
  requirements: Requirement[];
  confirmed: number | null | undefined;
  version: Version;
  state: StepState;
}

/** Which confirmed requirements this version answers, and where (CN-39). */
function Trace({ requirements, confirmed, version, state }: TraceProps) {
  const brief = requirements.find((item) => item.version === confirmed);
  if (!brief) {
    return <p className="muted">Chưa có bản yêu cầu đã xác nhận để đối chiếu.</p>;
  }
  const rows = trace(brief.items, [
    { step: state.step, title: state.title, content: version.content },
  ]);
  const missing = rows.filter((row) => row.status === 'missing').length;
  return (
    <>
      <p className="muted">Đối chiếu với bản yêu cầu đã xác nhận v{brief.version}.</p>
      {missing ? (
        <div className="alert err">
          <Icon name="alert" />
          <div className="grow">
            <b>{missing} yêu cầu chưa được trả lời</b>
          </div>
        </div>
      ) : (
        <div className="alert ok">
          <Icon name="check" />
          <div className="grow">
            <b>Mọi yêu cầu đều có chỗ trả lời</b>
          </div>
        </div>
      )}
      <div className="tbl-wrap">
        <table>
          <thead>
            <tr>
              <th scope="col">Mã</th>
              <th scope="col">Yêu cầu</th>
              <th scope="col">Được trả lời ở mục</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => {
              const sections = [...new Set(row.answers.map((passage) => passage.section))];
              return (
                <tr key={row.code}>
                  <td>
                    <span className="yc">{row.code}</span>
                  </td>
                  <td>{row.text}</td>
                  <td>
                    {sections.length > 0 ? (
                      sections.join(' · ')
                    ) : row.status === 'open' ? (
                      <span className="badge t-warn">
                        <Icon name="help" />
                        Còn ở Câu hỏi mở
                      </span>
                    ) : (
                      <span className="badge t-err">
                        <Icon name="x" />
                        Chưa được trả lời
                      </span>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </>
  );
}

const DECIDED = {
  accepted: 'Bạn đã chấp nhận bản này',
  rejected: 'Bạn đã bỏ bản này',
  revise: 'Bạn yêu cầu sửa bản này',
} as const;

/** The reviewer's report on the version on screen, and every judgement of this document. */
function ReviewView({ versions, current }: { versions: Version[]; current: Version }) {
  const review = current.source?.review;
  const decision = current.source?.decision;
  const judged = versions.filter((item) => item.source?.review);
  return (
    <>
      {decision && (
        <div className="alert info">
          <Icon name="users" />
          <div className="grow">
            <b>
              {DECIDED[decision.verdict]} ({formatTime(decision.created_at)})
            </b>
            {decision.note && <p>{decision.note}</p>}
          </div>
        </div>
      )}
      <section className="card tight">
        <div className="card-h">
          <h2>
            <Icon name="shield" />
            Báo cáo Reviewer
          </h2>
          {review && (
            <span className={`badge ${review.passed ? 't-ok' : 't-err'}`}>
              <Icon name={review.passed ? 'check' : 'x'} />
              {review.passed ? 'Đạt' : 'Chưa đạt'}
            </span>
          )}
        </div>
        {review ? (
          <>
            <p className="hint">
              Phiên bản v{current.version} · {formatTime(review.created_at)} · mã băm{' '}
              <code>{review.sha256.slice(0, 12)}</code>
            </p>
            <div className="crit">
              {review.criteria.map((finding) => (
                <div key={finding.title} className={`crit-row ${finding.passed ? 'ok' : 'no'}`}>
                  <Icon name={finding.passed ? 'check' : 'x'} />
                  <div>
                    <b>{finding.title}</b>: {finding.passed ? 'Đạt' : 'Chưa đạt'}
                    <p>{finding.reason}</p>
                  </div>
                </div>
              ))}
            </div>
            {review.missing.length > 0 && (
              <>
                <h3 className="crit-h">YC chưa được trả lời</h3>
                <ul>
                  {review.missing.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
              </>
            )}
            {review.fixes.length > 0 && (
              <>
                <h3 className="crit-h">Chỗ cần sửa</h3>
                <ol>
                  {review.fixes.map((fix) => (
                    <li key={fix}>{fix}</li>
                  ))}
                </ol>
              </>
            )}
          </>
        ) : (
          <p className="muted">Phiên bản này chưa được Reviewer chấm.</p>
        )}
      </section>
      {judged.length > 0 && (
        <section className="card tight review-rounds">
          <h2>Các lần chấm của tài liệu này</h2>
          <div className="tbl-wrap">
            <table>
              <thead>
                <tr>
                  <th scope="col">Phiên bản</th>
                  <th scope="col">Kết luận</th>
                  <th scope="col">Lúc</th>
                </tr>
              </thead>
              <tbody>
                {judged.map((item) => {
                  const report = item.source!.review!;
                  return (
                    <tr key={item.version}>
                      <td className="num">v{item.version}</td>
                      <td>
                        <span className={`badge ${report.passed ? 't-ok' : 't-err'}`}>
                          <Icon name={report.passed ? 'check' : 'x'} />
                          {report.passed ? 'Đạt' : 'Chưa đạt'}
                        </span>
                      </td>
                      <td className="num">{formatTime(report.created_at)}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </section>
      )}
    </>
  );
}
