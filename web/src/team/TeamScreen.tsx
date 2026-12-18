import { useCallback, useEffect, useState, type FormEvent } from 'react';

import { messageOf, type Agent, type CaseLessons, type EngineModels } from '../api.ts';
import { CaseHeader } from '../CaseHeader.tsx';
import { useApi } from '../context.ts';
import { formatTime } from '../format.ts';
import { Icon } from '../Icon.tsx';
import { isPending, useLive } from '../useLive.ts';
import { describeChange, modelName, samePersona } from './change.ts';
import { LessonsCard } from './LessonsCard.tsx';
import { PersonaFields } from './PersonaFields.tsx';

/** The avatar of each slot of the Advisory team, with the colours of the demo. */
const SLOT_AVATAR: Record<string, [string, string]> = {
  intake: ['TN', ''],
  analysis: ['PT', 'a2'],
  strategy: ['CL', 'a3'],
  market: ['TT', 'a2'],
  campaign: ['CD', 'a3'],
  channel: ['ND', 'a3'],
  backlog: ['PO', 'a2'],
  architecture: ['SA', 'a3'],
  design: ['TL', 'a3'],
  plan: ['PM', 'a2'],
  reviewer: ['RV', 'a4'],
};

export function AgentAvatar({ agent }: { agent: Agent }) {
  const [short, tone] = SLOT_AVATAR[agent.slot] ?? [initials(agent.persona.name), ''];
  return (
    <span className={tone ? `avatar ${tone}` : 'avatar'} aria-hidden="true">
      {short}
    </span>
  );
}

function initials(name: string) {
  return name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((word) => word.charAt(0).toUpperCase())
    .join('');
}

const learning = (data: CaseLessons) => data.agents.some((learner) => isPending(learner.run));

export function TeamScreen({ caseId }: { caseId: string }) {
  const api = useApi();
  const loadLessons = useCallback(() => api.lessons(caseId), [api, caseId]);
  const lessons = useLive(loadLessons, learning);
  const [agents, setAgents] = useState<Agent[]>();
  const [catalog, setCatalog] = useState<EngineModels[]>([]);
  const [picked, setPicked] = useState<string>();
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');

  const reload = useCallback(
    () => api.agents(caseId).then(setAgents, (reason) => setError(messageOf(reason))),
    [api, caseId],
  );
  useEffect(() => {
    void reload();
    api.models().then(setCatalog, (reason) => setError(messageOf(reason)));
  }, [api, reload]);

  // Until the owner picks, open the agent whose lessons wait for them, and stay there.
  const waitingFor = lessons.data?.lessons.find((lesson) => lesson.status === 'proposed')?.agent_id;
  useEffect(() => {
    if (waitingFor) setPicked((current) => current ?? waitingFor);
  }, [waitingFor]);
  const agent = agents?.find((item) => item.id === (picked ?? waitingFor)) ?? agents?.[0];

  async function save(action: () => Promise<Agent>) {
    setNotice('');
    setError('');
    try {
      const saved = await action();
      await reload();
      setNotice(`Đã lưu ${saved.persona.name} thành v${saved.version}. Áp dụng từ lượt chạy sau.`);
    } catch (reason) {
      setError(messageOf(reason));
    }
  }

  return (
    <div className="page">
      <CaseHeader caseId={caseId} current="team" />
      <p className="muted">
        Sửa ở đây chỉ ảnh hưởng hồ sơ này. Muốn đổi đội cho hồ sơ mới, sửa ở <a href="#/mau">Mẫu</a>
        .
      </p>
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
      {!agents && !error && <p className="muted">Đang tải đội…</p>}
      {agent && (
        <div className="team-layout">
          <div>
            {agents?.map((item) => (
              <button
                key={item.id}
                type="button"
                className="agent-btn"
                aria-current={item.id === agent.id}
                onClick={() => {
                  setPicked(item.id);
                  setNotice('');
                  setError('');
                }}
              >
                <AgentAvatar agent={item} />
                <span className="agent-btn-name">
                  <b>{item.persona.name}</b>
                  <small>
                    persona v{item.version} · {item.engine} · {modelName(item.model)}
                  </small>
                </span>
                <ProposedCount lessons={lessons.data} agent={item.id} />
              </button>
            ))}
          </div>
          <div className="grid">
            {/* Keyed by version, so that the form starts again from what was saved. */}
            <Editor
              key={`${agent.id}:${agent.version}`}
              caseId={caseId}
              agent={agent}
              catalog={catalog}
              onSave={save}
              onError={setError}
            />
            {lessons.error && (
              <div className="alert err" role="alert">
                <Icon name="alert" />
                <div className="grow">{lessons.error}</div>
              </div>
            )}
            <LessonsCard
              key={agent.id}
              caseId={caseId}
              agent={agent}
              data={lessons.data}
              reload={lessons.reload}
            />
          </div>
        </div>
      )}
    </div>
  );
}

/** How many lessons of this agent wait for the owner. */
function ProposedCount({ lessons, agent }: { lessons: CaseLessons | undefined; agent: string }) {
  const count =
    lessons?.lessons.filter((lesson) => lesson.agent_id === agent && lesson.status === 'proposed')
      .length ?? 0;
  if (count === 0) return null;
  return (
    <span className="badge t-wait" title={`${count} bài học chờ bạn duyệt`}>
      {count}
    </span>
  );
}

interface EditorProps {
  caseId: string;
  agent: Agent;
  catalog: EngineModels[];
  onSave: (action: () => Promise<Agent>) => Promise<void>;
  onError: (message: string) => void;
}

function Editor({ caseId, agent, catalog, onSave, onError }: EditorProps) {
  const api = useApi();
  const [persona, setPersona] = useState(agent.persona);
  const [engine, setEngine] = useState(agent.engine);
  const [model, setModel] = useState(agent.model ?? '');
  const [versions, setVersions] = useState<Agent[]>([]);
  const [busy, setBusy] = useState(false);
  const [filled, setFilled] = useState(false);

  useEffect(() => {
    // The screen above reports a lost server; the history is then simply absent.
    api.agentVersions(caseId, agent.id).then(setVersions, () => setVersions([]));
  }, [api, caseId, agent.id]);

  const changed =
    engine !== agent.engine ||
    model !== (agent.model ?? '') ||
    !samePersona(persona, agent.persona);

  async function run(action: () => Promise<Agent>) {
    setBusy(true);
    await onSave(action);
    setBusy(false);
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    void run(() => api.editAgent(caseId, agent.id, agent.version, engine, model || null, persona));
  }

  /** Fills the form with this slot of the team template; nothing is saved until the owner saves. */
  async function fillDefault() {
    setBusy(true);
    try {
      const [owner, teams] = await Promise.all([api.case(caseId), api.teamTemplates()]);
      const template = teams
        .find((item) => item.id === owner.team)
        ?.agents.find((item) => item.slot === agent.slot);
      if (!template) throw new Error('Mẫu đội không có agent này.');
      setPersona(template.persona);
      setEngine(template.engine);
      setModel(template.model ?? '');
      setFilled(true);
    } catch (reason) {
      onError(messageOf(reason));
    }
    setBusy(false);
  }

  const history = [...versions].sort((a, b) => b.version - a.version);

  return (
    <div className="grid">
      <form className="card" onSubmit={submit}>
        <div className="card-h">
          <h2>
            <AgentAvatar agent={agent} />
            {agent.persona.name}
          </h2>
          <span className="badge t-muted">Phiên bản {agent.version}</span>
        </div>
        <PersonaFields
          persona={persona}
          onChange={(next) => {
            setPersona(next);
            setFilled(false);
          }}
          engine={engine}
          model={model}
          catalog={catalog}
          onEngine={(next) => {
            setEngine(next);
            setModel('');
            setFilled(false);
          }}
          onModel={(next) => {
            setModel(next);
            setFilled(false);
          }}
        />
        {filled && (
          <p className="hint" role="status">
            {changed
              ? `Đã điền bản mặc định từ Mẫu đội. Bấm “Lưu thành v${agent.version + 1}” để dùng.`
              : 'Persona này đang giống bản mặc định của Mẫu đội.'}
          </p>
        )}
        <div className="btn-row">
          <button
            type="submit"
            className="btn primary"
            disabled={busy || !changed}
            title={changed ? undefined : 'Chưa có gì thay đổi'}
          >
            <Icon name="check" />
            Lưu thành v{agent.version + 1}
          </button>
          <button type="button" className="btn" disabled={busy} onClick={() => void fillDefault()}>
            <Icon name="rotate" />
            Về bản mặc định
          </button>
        </div>
      </form>

      <section className="card">
        <div className="card-h">
          <h2>
            <Icon name="history" />
            Phiên bản persona
          </h2>
          <span className="hint">Mỗi lượt chạy ghi lại phiên bản đã dùng</span>
        </div>
        <div className="tbl-wrap">
          <table>
            <thead>
              <tr>
                <th scope="col">Bản</th>
                <th scope="col">Lúc</th>
                <th scope="col">Thay đổi</th>
                <th scope="col">
                  <span className="visually-hidden">Hành động</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {history.map((old) => (
                <tr key={old.version}>
                  <td className="num">
                    <b>v{old.version}</b>
                    {old.version === agent.version && (
                      <>
                        {' '}
                        <span className="badge t-run">Đang dùng</span>
                      </>
                    )}
                  </td>
                  <td className="num">{formatTime(old.created_at)}</td>
                  <td>{describeChange(old, versions)}</td>
                  <td>
                    {old.version !== agent.version && (
                      <button
                        type="button"
                        className="btn sm"
                        disabled={busy}
                        onClick={() =>
                          void run(() =>
                            api.restoreAgent(caseId, agent.id, agent.version, old.version),
                          )
                        }
                      >
                        Khôi phục
                      </button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
}
