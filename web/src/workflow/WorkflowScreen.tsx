import { useCallback, useEffect, useState, type FormEvent, type ReactNode } from 'react';

import { messageOf, type Agent, type Kind, type Workflow } from '../api.ts';
import { CaseHeader, caseHref } from '../CaseHeader.tsx';
import { useApi } from '../context.ts';
import { Dialog } from '../Dialog.tsx';
import { Icon } from '../Icon.tsx';
import { kindOf } from '../progress/status.ts';
import {
  move,
  newDraft,
  readsOf,
  remove,
  toDrafts,
  toggleInput,
  toSettings,
  type Draft,
} from './draft.ts';

/** The most extra sections the server takes for one step. */
const MAX_OWN_SECTIONS = 8;
const MAX_STEPS = 12;

/** The dialog that is open: add a step, rename one, or name a new workflow template. */
type Open = { kind: 'add' } | { kind: 'rename'; index: number } | { kind: 'template' };

/** The owner's own workflow for this case (CN-20, CN-26), laid out as the demo's Quy trình. */
export function WorkflowScreen({ caseId }: { caseId: string }) {
  const api = useApi();
  const [workflow, setWorkflow] = useState<Workflow>();
  const [agents, setAgents] = useState<Agent[]>([]);
  const [steps, setSteps] = useState<Draft[]>([]);
  const [reviewer, setReviewer] = useState('');
  const [scope, setScope] = useState<'case' | 'template'>('case');
  const [open, setOpen] = useState<Open>();
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');

  const show = useCallback((loaded: Workflow) => {
    setWorkflow(loaded);
    setSteps(toDrafts(loaded));
    setReviewer(loaded.reviewer_id ?? '');
  }, []);

  useEffect(() => {
    Promise.all([api.workflow(caseId), api.agents(caseId)]).then(
      ([loaded, team]) => {
        setAgents(team);
        show(loaded);
      },
      (reason) => setError(messageOf(reason)),
    );
  }, [api, caseId, show]);

  const templateOf = (kind: Kind) => workflow?.catalog.find((item) => item.kind === kind);
  const titleOf = (step: Draft) => step.title ?? templateOf(step.kind)?.title ?? step.kind;
  const writers = agents.filter((agent) => agent.id !== workflow?.intake_id);
  const nameOf = (id: string | null | undefined) =>
    agents.find((agent) => agent.id === id)?.persona.name;

  const locked = !workflow?.editable;
  const changed =
    !!workflow &&
    (reviewer !== (workflow.reviewer_id ?? '') ||
      JSON.stringify(toSettings(steps)) !== JSON.stringify(workflow.steps));

  function change(index: number, patch: Partial<Draft>) {
    setSteps((current) => current.map((step, at) => (at === index ? { ...step, ...patch } : step)));
  }

  function report(text: string) {
    setNotice(text);
    setError('');
  }

  /** Saves the case's workflow; the server names new steps. Returns what went wrong. */
  async function saveCase(): Promise<string | undefined> {
    setBusy(true);
    setNotice('');
    setError('');
    try {
      show(await api.editWorkflow(caseId, toSettings(steps), reviewer));
      return undefined;
    } catch (reason) {
      return messageOf(reason);
    } finally {
      setBusy(false);
    }
  }

  async function saveTemplate(name: string): Promise<string | undefined> {
    const problem = changed ? await saveCase() : undefined;
    if (problem) return problem;
    setBusy(true);
    try {
      const saved = await api.saveWorkflowTemplate(caseId, name);
      report(`Đã lưu quy trình và lưu thành mẫu «${saved.name}». Chọn mẫu này khi tạo hồ sơ mới.`);
      setOpen(undefined);
      return undefined;
    } catch (reason) {
      return messageOf(reason);
    } finally {
      setBusy(false);
    }
  }

  async function save() {
    if (scope === 'template') {
      setOpen({ kind: 'template' });
      return;
    }
    const problem = await saveCase();
    if (problem) setError(problem);
    else report('Đã lưu quy trình cho hồ sơ này. Áp dụng từ lượt chạy sau.');
  }

  const intake = agents.find((agent) => agent.id === workflow?.intake_id);
  // Fixed rows around the owner's steps: the conversation and its confirmation first, the
  // reviewer and the owner's decision last.
  const firstWork = 3;
  const reviewRow = firstWork + steps.length;

  return (
    <div className="page">
      <CaseHeader caseId={caseId} current="workflow" />
      {error && (
        <div className="alert err" role="alert">
          <Icon name="alert" />
          <div className="grow">{error}</div>
        </div>
      )}
      {notice && (
        <div className="alert ok" role="status">
          <Icon name="check" />
          <div className="grow">{notice}</div>
        </div>
      )}
      {workflow && locked && (
        <div className="alert warn">
          <Icon name="loader" />
          <div className="grow">
            Quy trình đang chạy nên chưa sửa được.{' '}
            <a href={caseHref(caseId, 'progress')}>Xem tiến trình</a>
          </div>
        </div>
      )}
      {!workflow ? (
        !error && <p className="muted">Đang tải quy trình…</p>
      ) : (
        <div className="wf-grid">
          <section>
            <div className="card-h">
              <h2>Các bước</h2>
              <span className="hint">Dùng nút lên, xuống để đổi thứ tự</span>
            </div>
            <FixedStep number={1} name="Trao đổi với Người tiếp nhận" agent={intake?.persona.name}>
              <p className="hint wf-note">
                Luôn ở đầu: đội hỏi bạn và ghi lại bản tóm tắt yêu cầu.
              </p>
            </FixedStep>
            <FixedStep number={2} name="Bạn xác nhận yêu cầu" gate>
              <p className="hint wf-note">Điểm dừng: quy trình chờ bạn ở đây.</p>
            </FixedStep>
            {steps.map((step, index) => (
              <WorkStep
                key={step.key}
                number={firstWork + index}
                step={step}
                index={index}
                steps={steps}
                title={titleOf(step)}
                agentName={nameOf(step.agent_id)}
                writers={writers}
                workflow={workflow}
                locked={locked}
                onChange={(patch) => change(index, patch)}
                onSteps={setSteps}
                onRename={() => setOpen({ kind: 'rename', index })}
                titleOf={titleOf}
              />
            ))}
            <FixedStep number={reviewRow} name="Reviewer chấm tài liệu" agent={nameOf(reviewer)}>
              {steps.length === 0 ? (
                <p className="hint wf-note">Không có tài liệu nào để chấm.</p>
              ) : (
                <div className="wf-fields">
                  <div className="field">
                    <label htmlFor="wf-reviewer">Agent</label>
                    <select
                      id="wf-reviewer"
                      disabled={locked}
                      value={reviewer}
                      onChange={(event) => setReviewer(event.target.value)}
                    >
                      {writers.map((agent) => (
                        <option key={agent.id} value={agent.id}>
                          {agent.persona.name}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>
              )}
            </FixedStep>
            {steps.length > 0 && (
              <FixedStep number={reviewRow + 1} name="Bạn quyết định" gate>
                <p className="hint wf-note">Điểm dừng: quy trình chờ bạn ở đây.</p>
              </FixedStep>
            )}
            <button
              type="button"
              className="btn"
              disabled={locked || steps.length >= MAX_STEPS}
              title={steps.length >= MAX_STEPS ? `Tối đa ${MAX_STEPS} bước` : undefined}
              onClick={() => setOpen({ kind: 'add' })}
            >
              <Icon name="plus" />
              Thêm bước
            </button>
          </section>
          <aside className="grid">
            <div className="card tight">
              <h2 className="wf-aside-h">Áp dụng cho</h2>
              <label className="switch-row flush">
                <span>Chỉ hồ sơ đang mở</span>
                <input
                  type="radio"
                  name="scope"
                  checked={scope === 'case'}
                  onChange={() => setScope('case')}
                />
              </label>
              <label className="switch-row flush">
                <span>Mẫu cho hồ sơ mới</span>
                <input
                  type="radio"
                  name="scope"
                  checked={scope === 'template'}
                  onChange={() => setScope('template')}
                />
              </label>
              <p className="hint">
                Sửa quy trình trong một hồ sơ không ảnh hưởng hồ sơ khác. Mẫu dùng cho hồ sơ tạo sau
                này. <a href="#/mau">Xem các mẫu</a>
              </p>
              <div className="btn-row">
                <button
                  type="button"
                  className="btn primary sm"
                  disabled={locked || busy || (scope === 'case' && !changed)}
                  onClick={() => void save()}
                >
                  <Icon name="check" />
                  {busy ? 'Đang lưu…' : 'Lưu'}
                </button>
                <button
                  type="button"
                  className="btn sm"
                  disabled={locked || busy}
                  onClick={() => setOpen({ kind: 'template' })}
                >
                  Lưu thành mẫu mới
                </button>
                {changed && (
                  <button
                    type="button"
                    className="btn sm"
                    disabled={busy}
                    onClick={() => {
                      show(workflow);
                      setNotice('');
                      setError('');
                    }}
                  >
                    Bỏ thay đổi
                  </button>
                )}
              </div>
            </div>
            <div className="alert info">
              <Icon name="help" />
              <div className="grow">
                <b>Một bước cũng được</b>
                <p>
                  Quy trình chỉ có “Trao đổi” rồi dừng vẫn chạy bằng cùng cơ chế: bỏ hết các bước
                  viết tài liệu, hồ sơ xong khi bạn xác nhận yêu cầu.
                </p>
              </div>
            </div>
          </aside>
        </div>
      )}
      {open?.kind === 'add' && workflow && (
        <StepDialog
          title="Thêm bước"
          ok="Thêm"
          name="Bước mới"
          writers={writers}
          workflow={workflow}
          onClose={() => setOpen(undefined)}
          onDone={(name, agent, kind) => {
            const template = workflow.catalog.find((item) => item.kind === kind);
            setSteps((current) => [
              ...current,
              newDraft(kind, agent, name === template?.title ? null : name),
            ]);
            setOpen(undefined);
          }}
        />
      )}
      {open?.kind === 'rename' && workflow && steps[open.index] && (
        <StepDialog
          title="Đổi tên bước"
          ok="Đổi tên"
          name={titleOf(steps[open.index]!)}
          onClose={() => setOpen(undefined)}
          onDone={(name) => {
            const kind = steps[open.index]!.kind;
            change(open.index, { title: name === templateOf(kind)?.title ? null : name });
            setOpen(undefined);
          }}
        />
      )}
      {open?.kind === 'template' && (
        <TemplateDialog
          unsaved={changed}
          busy={busy}
          onClose={() => setOpen(undefined)}
          onSave={saveTemplate}
        />
      )}
    </div>
  );
}

/** A step the owner cannot move or remove: the conversation, the reviewer and the gates. */
function FixedStep({
  number,
  name,
  agent,
  gate,
  children,
}: {
  number: number;
  name: string;
  agent?: string;
  gate?: boolean;
  children: ReactNode;
}) {
  return (
    <div className="wf-step">
      <span className="wf-num num">{number}</span>
      <div>
        <div className="wf-title">
          <b>{name}</b>
          {gate ? (
            <span className="badge t-wait">
              <Icon name="users" />
              Bạn
            </span>
          ) : (
            <span className="badge t-muted">
              <Icon name="bot" />
              {agent ?? 'Chọn agent'}
            </span>
          )}
        </div>
        {children}
      </div>
      <div className="wf-move" />
    </div>
  );
}

interface WorkStepProps {
  number: number;
  step: Draft;
  index: number;
  steps: Draft[];
  title: string;
  agentName: string | undefined;
  writers: Agent[];
  workflow: Workflow;
  locked: boolean;
  onChange: (patch: Partial<Draft>) => void;
  onSteps: (update: (current: Draft[]) => Draft[]) => void;
  onRename: () => void;
  titleOf: (step: Draft) => string;
}

/** One step that writes a document: who, which template, what it reads, how often it fixes. */
function WorkStep(props: WorkStepProps) {
  const { number, step, index, steps, title, writers, workflow, locked } = props;
  const [section, setSection] = useState('');
  const template = workflow.catalog.find((item) => item.kind === step.kind);
  const id = `wf-${step.key}`;
  const reads = readsOf(steps, index);

  function addSection(event: FormEvent) {
    event.preventDefault();
    const name = section.trim();
    if (!name || step.sections.includes(name)) return;
    props.onChange({ sections: [...step.sections, name] });
    setSection('');
  }

  return (
    <div className="wf-step">
      <span className="wf-num num">{number}</span>
      <div>
        <div className="wf-title">
          <b>
            {step.pause && (
              <span className="star" aria-hidden="true">
                ★{' '}
              </span>
            )}
            {title}
          </b>
          <button
            type="button"
            className="icon-btn tiny"
            aria-label={`Đổi tên bước ${number}`}
            disabled={locked}
            onClick={props.onRename}
          >
            <Icon name="pencil" small />
          </button>
          <span className="badge t-muted">
            <Icon name="bot" />
            {props.agentName ?? 'Chọn agent'}
          </span>
          {!step.step && <span className="badge t-info">Chưa lưu</span>}
        </div>
        <div className="wf-fields">
          <div className="field">
            <label htmlFor={`${id}-agent`}>Agent</label>
            <select
              id={`${id}-agent`}
              disabled={locked}
              value={step.agent_id}
              onChange={(event) => props.onChange({ agent_id: event.target.value })}
            >
              {writers.map((agent) => (
                <option key={agent.id} value={agent.id}>
                  {agent.persona.name}
                </option>
              ))}
            </select>
          </div>
          <div className="field">
            <label htmlFor={`${id}-kind`}>Mẫu tài liệu đầu ra</label>
            <select
              id={`${id}-kind`}
              disabled={locked}
              value={step.kind}
              onChange={(event) => {
                const kind = event.target.value as Kind;
                // The old template's sections may not exist in the new one; the owner's stay.
                props.onChange({ kind, sections: step.sections });
              }}
            >
              {workflow.catalog.map((item) => (
                <option key={item.kind} value={item.kind}>
                  {item.title}
                </option>
              ))}
            </select>
          </div>
          <div className="field">
            <label htmlFor={`${id}-fix`}>Số lần tự sửa tối đa</label>
            <input
              id={`${id}-fix`}
              type="number"
              className="num"
              min={0}
              max={5}
              disabled={locked}
              value={step.max_fixes ?? workflow.default_fixes}
              onChange={(event) => {
                const value = Math.max(0, Math.min(5, Math.round(Number(event.target.value) || 0)));
                props.onChange({ max_fixes: value });
              }}
            />
          </div>
        </div>
        {step.step && kindOf(step.step) !== step.kind && (
          <p className="hint wf-note">
            Đổi mẫu thì đây thành bước mới khi lưu. Tài liệu đã có của bước cũ vẫn được giữ.
          </p>
        )}
        <div className="sec-chips" aria-label="Mục bắt buộc">
          {template?.sections.map((name) => (
            <span key={name}>{name}</span>
          ))}
          {step.sections.map((name) => (
            <span key={name} className="own">
              {name}
              <button
                type="button"
                aria-label={`Bỏ mục ${name}`}
                disabled={locked}
                onClick={() =>
                  props.onChange({ sections: step.sections.filter((item) => item !== name) })
                }
              >
                <Icon name="x" small />
              </button>
            </span>
          ))}
          {step.sections.length < MAX_OWN_SECTIONS && !locked && (
            <form className="sec-add" onSubmit={addSection}>
              <input
                aria-label={`Thêm mục cho bước ${number}`}
                placeholder="+ Mục của bạn"
                maxLength={80}
                value={section}
                onChange={(event) => setSection(event.target.value)}
              />
            </form>
          )}
        </div>
        {index > 0 && (
          <fieldset className="wf-reads" disabled={locked}>
            <legend>Đọc tài liệu</legend>
            <label>
              <input type="checkbox" checked disabled />
              Yêu cầu đã xác nhận
            </label>
            {steps.slice(0, index).map((earlier, at) => (
              <label key={earlier.key}>
                <input
                  type="checkbox"
                  checked={reads.includes(earlier.key)}
                  onChange={(event) =>
                    props.onSteps((current) =>
                      toggleInput(current, index, earlier.key, event.target.checked),
                    )
                  }
                />
                {at + 3}. {props.titleOf(earlier)}
              </label>
            ))}
          </fieldset>
        )}
        <label className="switch-row flush wf-pause">
          <span>Dừng chờ bạn sau bước này</span>
          <input
            type="checkbox"
            className="switch"
            disabled={locked}
            checked={step.pause}
            onChange={(event) => props.onChange({ pause: event.target.checked })}
          />
        </label>
      </div>
      <div className="wf-move">
        <button
          type="button"
          className="icon-btn"
          aria-label={`Đưa bước ${number} lên`}
          disabled={locked || index === 0}
          onClick={() => props.onSteps((current) => move(current, index, -1))}
        >
          <Icon name="up" />
        </button>
        <button
          type="button"
          className="icon-btn"
          aria-label={`Đưa bước ${number} xuống`}
          disabled={locked || index === steps.length - 1}
          onClick={() => props.onSteps((current) => move(current, index, 1))}
        >
          <Icon name="down" />
        </button>
        <button
          type="button"
          className="icon-btn"
          aria-label={`Xóa bước ${number}`}
          disabled={locked}
          onClick={() => props.onSteps((current) => remove(current, index))}
        >
          <Icon name="trash" />
        </button>
      </div>
    </div>
  );
}

/** Names a step; when adding one, also picks its agent and document template. */
function StepDialog({
  title,
  ok,
  name: initial,
  writers,
  workflow,
  onClose,
  onDone,
}: {
  title: string;
  ok: string;
  name: string;
  writers?: Agent[];
  workflow?: Workflow;
  onClose: () => void;
  onDone: (name: string, agent: string, kind: Kind) => void;
}) {
  const [name, setName] = useState(initial);
  // The first writer and template of the case's own team, whatever team it is.
  const [agent, setAgent] = useState(writers?.[0]?.id ?? '');
  const [kind, setKind] = useState<Kind>(workflow?.steps[0]?.kind ?? 'analysis');
  const [problem, setProblem] = useState('');

  function submit(event: FormEvent) {
    event.preventDefault();
    const clean = name.trim();
    if (!clean) {
      setProblem('Đặt tên cho bước.');
      return;
    }
    onDone(clean, agent, kind);
  }

  return (
    <Dialog
      title={title}
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Hủy
          </button>
          <button type="submit" form="wf-step-form" className="btn primary">
            {ok}
          </button>
        </>
      }
    >
      <form id="wf-step-form" onSubmit={submit} noValidate>
        <div className="field">
          <label htmlFor="ws-name">Tên bước</label>
          <input
            id="ws-name"
            maxLength={80}
            value={name}
            aria-invalid={!!problem}
            aria-describedby={problem ? 'ws-name-err' : undefined}
            onChange={(event) => {
              setName(event.target.value);
              setProblem('');
            }}
          />
          {problem && (
            <span id="ws-name-err" className="err-msg">
              {problem}
            </span>
          )}
        </div>
        {writers && workflow && (
          <>
            <div className="field">
              <label htmlFor="ws-agent">Agent</label>
              <select
                id="ws-agent"
                value={agent}
                onChange={(event) => setAgent(event.target.value)}
              >
                {writers.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.persona.name}
                  </option>
                ))}
              </select>
            </div>
            <div className="field">
              <label htmlFor="ws-kind">Mẫu tài liệu đầu ra</label>
              <select
                id="ws-kind"
                value={kind}
                onChange={(event) => setKind(event.target.value as Kind)}
              >
                {workflow.catalog.map((item) => (
                  <option key={item.kind} value={item.kind}>
                    {item.title}
                  </option>
                ))}
              </select>
            </div>
          </>
        )}
      </form>
    </Dialog>
  );
}

/** Names a new workflow template, made from this case's workflow (CN-21). */
function TemplateDialog({
  unsaved,
  busy,
  onClose,
  onSave,
}: {
  unsaved: boolean;
  busy: boolean;
  onClose: () => void;
  onSave: (name: string) => Promise<string | undefined>;
}) {
  const [name, setName] = useState('');
  const [problem, setProblem] = useState('');

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!name.trim()) {
      setProblem('Đặt tên cho mẫu.');
      return;
    }
    setProblem((await onSave(name)) ?? '');
  }

  return (
    <Dialog
      title="Lưu thành mẫu mới"
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Hủy
          </button>
          <button type="submit" form="wf-template-form" className="btn primary" disabled={busy}>
            {busy ? 'Đang lưu…' : 'Lưu mẫu'}
          </button>
        </>
      }
    >
      <form id="wf-template-form" onSubmit={(event) => void submit(event)} noValidate>
        <p className="hint">
          Mẫu giữ các bước, thứ tự, vai trò làm từng bước, điểm dừng, mục riêng, số lần tự sửa và
          Reviewer. Hồ sơ mới dùng đội của chính nó theo đúng vai trò đó.
          {unsaved && ' Quy trình đang sửa của hồ sơ này cũng được lưu.'}
        </p>
        <div className="field">
          <label htmlFor="wt-name">Tên mẫu</label>
          <input
            id="wt-name"
            maxLength={80}
            placeholder="Ví dụ: Chỉ chiến lược, có ngân sách"
            value={name}
            aria-invalid={!!problem}
            aria-describedby={problem ? 'wt-name-err' : undefined}
            onChange={(event) => {
              setName(event.target.value);
              setProblem('');
            }}
          />
          {problem && (
            <span id="wt-name-err" className="err-msg">
              {problem}
            </span>
          )}
        </div>
      </form>
    </Dialog>
  );
}
