import { useCallback, useEffect, useState, type FormEvent } from 'react';

import {
  DEFAULT_TEAM,
  messageOf,
  type EngineModels,
  type TeamTemplate,
  type TemplateAgent,
  type TemplateLesson,
  type WorkflowTemplate,
} from '../api.ts';
import { useApi } from '../context.ts';
import { formatTime } from '../format.ts';
import { modelName } from '../team/change.ts';
import { PersonaFields } from '../team/PersonaFields.tsx';
import { describeTemplate, STEP_TITLES, templateStepTitle } from './summary.ts';

/** What new cases start from: the team template (CN-50) and saved workflows (CN-21). */
export function TemplatesScreen() {
  const api = useApi();
  const [teams, setTeams] = useState<TeamTemplate[]>();
  const [teamId, setTeamId] = useState(DEFAULT_TEAM);
  const [workflows, setWorkflows] = useState<WorkflowTemplate[]>();
  const [lessons, setLessons] = useState<TemplateLesson[]>();
  const [catalog, setCatalog] = useState<EngineModels[]>([]);
  const [picked, setPicked] = useState<string>();
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');

  const fail = useCallback((reason: unknown) => setError(messageOf(reason)), []);
  useEffect(() => {
    api.teamTemplates().then(setTeams, fail);
    api.workflowTemplates().then(setWorkflows, fail);
    api.templateLessons().then(setLessons, fail);
    api.models().then(setCatalog, () => setCatalog([]));
  }, [api, fail]);

  const chosen = teams?.find((item) => item.id === teamId) ?? teams?.[0];
  const team = chosen?.agents;
  const agent = team?.find((item) => item.slot === picked) ?? team?.[0];
  const teamWorkflows = workflows?.filter((item) => item.team === chosen?.id);
  const nameOf = (slot: string) => team?.find((item) => item.slot === slot)?.persona.name ?? slot;

  async function act(action: () => Promise<string>) {
    setNotice('');
    setError('');
    try {
      setNotice(await action());
    } catch (reason) {
      fail(reason);
    }
  }

  const replace = (saved: TemplateAgent) =>
    setTeams((current) =>
      current?.map((item) =>
        item.id === chosen?.id
          ? {
              ...item,
              agents: item.agents.map((one) => (one.slot === saved.slot ? saved : one)),
            }
          : item,
      ),
    );

  return (
    <div className="page">
      <h1>Mẫu cho hồ sơ mới</h1>
      <p className="muted">
        Hồ sơ mới chép đội và quy trình từ đây. Sửa mẫu không đổi hồ sơ đã có; muốn đổi một hồ sơ,
        vào thẻ Đội hoặc Quy trình của hồ sơ đó.
      </p>
      {error && (
        <p className="alert error" role="alert">
          {error}
        </p>
      )}
      {notice && (
        <p className="alert ok" role="status">
          {notice}
        </p>
      )}

      <h2>Đội</h2>
      {!teams && !error && <p className="muted">Đang tải đội…</p>}
      {teams && (
        <div className="chips" role="group" aria-label="Chọn đội">
          {teams.map((item) => (
            <button
              key={item.id}
              type="button"
              className="chip"
              aria-pressed={item.id === chosen?.id}
              onClick={() => {
                setTeamId(item.id);
                setPicked(undefined);
                setNotice('');
                setError('');
              }}
            >
              {item.name} <span className="cnt">{item.agents.length}</span>
            </button>
          ))}
        </div>
      )}
      {chosen && (
        <p className="muted">
          {chosen.description} Quy trình mặc định:{' '}
          {chosen.steps.map((kind) => STEP_TITLES[kind]).join(' → ')} → Reviewer chấm.
        </p>
      )}
      {chosen && agent && (
        <div className="team">
          <ul className="steps">
            {team?.map((item) => (
              <li key={item.slot}>
                <button
                  type="button"
                  className="step"
                  aria-current={item.slot === agent.slot ? 'step' : undefined}
                  onClick={() => {
                    setPicked(item.slot);
                    setNotice('');
                    setError('');
                  }}
                >
                  <b>{item.persona.name}</b>
                  <small className="muted">
                    {item.engine} · {modelName(item.model)} ·{' '}
                    {item.updated_at
                      ? `bạn sửa ${formatTime(item.updated_at)}`
                      : 'bản gốc của Studio'}
                  </small>
                </button>
              </li>
            ))}
          </ul>
          <div className="grid">
            {/* Keyed by the save time, so that the form starts again from what was saved. */}
            <AgentEditor
              key={`${agent.slot}:${agent.updated_at ?? ''}`}
              agent={agent}
              catalog={catalog}
              onSave={(engine, model, persona) =>
                act(async () => {
                  const saved = await api.editTeamTemplate(
                    chosen.id,
                    agent.slot,
                    engine,
                    model,
                    persona,
                  );
                  replace(saved);
                  return `Đã lưu ${saved.persona.name}. Hồ sơ tạo từ giờ sẽ dùng bản này.`;
                })
              }
              onReset={() =>
                act(async () => {
                  const saved = await api.resetTeamTemplate(chosen.id, agent.slot);
                  replace(saved);
                  return `Đã đưa ${saved.persona.name} về bản gốc của Studio.`;
                })
              }
            />
            <section className="card">
              <div className="card-h">
                <h2>Bài học có sẵn</h2>
                <span className="hint">Hồ sơ mới nạp sẵn cho {agent.persona.name}</span>
              </div>
              {(() => {
                const own =
                  lessons?.filter(
                    (lesson) => lesson.team === chosen.id && lesson.slot === agent.slot,
                  ) ?? [];
                if (!lessons) return <p className="muted">Đang tải bài học…</p>;
                if (own.length === 0)
                  return (
                    <p className="muted">
                      Chưa có. Ở thẻ Đội của một hồ sơ, bấm “Chép vào Mẫu đội” trên bài học đang
                      dùng.
                    </p>
                  );
                return (
                  <ul className="lesson-list">
                    {own.map((lesson) => (
                      <li key={lesson.id} className="lesson">
                        <p>{lesson.text}</p>
                        <div className="flow-head">
                          <span className="hint">Chép lúc {formatTime(lesson.created_at)}</span>
                          <button
                            type="button"
                            className="btn small"
                            aria-label={`Xóa bài học ${lesson.text}`}
                            onClick={() => {
                              if (
                                !window.confirm(
                                  'Bỏ bài học này khỏi Mẫu đội? Hồ sơ đã có vẫn giữ bài của mình.',
                                )
                              )
                                return;
                              void act(async () => {
                                await api.deleteTemplateLesson(lesson.id);
                                setLessons((current) =>
                                  current?.filter((item) => item.id !== lesson.id),
                                );
                                return 'Đã bỏ bài học khỏi Mẫu đội.';
                              });
                            }}
                          >
                            Xóa
                          </button>
                        </div>
                      </li>
                    ))}
                  </ul>
                );
              })()}
            </section>
          </div>
        </div>
      )}

      <h2>Quy trình đã lưu{chosen && ` của đội ${chosen.name}`}</h2>
      <p className="muted">
        Lưu quy trình của một hồ sơ ở thẻ Quy trình của hồ sơ đó, rồi chọn mẫu khi tạo hồ sơ mới
        cùng đội.
      </p>
      {!workflows && !error && <p className="muted">Đang tải quy trình…</p>}
      {teamWorkflows?.length === 0 && <p className="muted">Chưa lưu quy trình nào.</p>}
      <ul className="template-list">
        {teamWorkflows?.map((template) => (
          <li key={template.id} className="card">
            <div className="flow-head">
              <b>{template.name}</b>
              <button
                type="button"
                className="btn small"
                aria-label={`Xóa mẫu ${template.name}`}
                onClick={() => {
                  if (!window.confirm(`Xóa mẫu «${template.name}»? Hồ sơ đã tạo từ mẫu không đổi.`))
                    return;
                  void act(async () => {
                    await api.deleteWorkflowTemplate(template.id);
                    setWorkflows((current) => current?.filter((item) => item.id !== template.id));
                    return `Đã xóa mẫu ${template.name}.`;
                  });
                }}
              >
                Xóa
              </button>
            </div>
            <span>{describeTemplate(template, templateStepTitle, nameOf)}</span>
            <small className="muted">Lưu {formatTime(template.created_at)}</small>
          </li>
        ))}
      </ul>
    </div>
  );
}

interface EditorProps {
  agent: TemplateAgent;
  catalog: EngineModels[];
  onSave: (
    engine: string,
    model: string | null,
    persona: TemplateAgent['persona'],
  ) => Promise<void>;
  onReset: () => Promise<void>;
}

function AgentEditor({ agent, catalog, onSave, onReset }: EditorProps) {
  const [persona, setPersona] = useState(agent.persona);
  const [engine, setEngine] = useState(agent.engine);
  const [model, setModel] = useState(agent.model ?? '');
  const [busy, setBusy] = useState(false);

  async function run(action: () => Promise<void>) {
    setBusy(true);
    await action();
    setBusy(false);
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    void run(() => onSave(engine, model || null, persona));
  }

  return (
    <form className="card stack" onSubmit={submit}>
      <PersonaFields
        persona={persona}
        onChange={setPersona}
        engine={engine}
        model={model}
        catalog={catalog}
        onEngine={(next) => {
          setEngine(next);
          setModel('');
        }}
        onModel={setModel}
      />
      <div className="row">
        <button type="submit" className="btn primary" disabled={busy}>
          Lưu vào mẫu
        </button>
        {agent.updated_at && (
          <button type="button" className="btn" disabled={busy} onClick={() => void run(onReset)}>
            Về bản gốc của Studio
          </button>
        )}
      </div>
    </form>
  );
}
