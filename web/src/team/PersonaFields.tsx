import { useId, useState } from 'react';

import type { EngineModels, Persona } from '../api.ts';

/** The select value that opens a field for a model name Studio does not list. */
const OTHER = '__other__';

interface Props {
  persona: Persona;
  onChange: (persona: Persona) => void;
  engine: string;
  /** '' runs the engine's own default model. */
  model: string;
  /**
   * Registered engines and their models; the engine and model in use stay selectable even
   * when they are not listed.
   */
  catalog: EngineModels[];
  /** A new engine also goes back to its default model. */
  onEngine: (engine: string) => void;
  onModel: (model: string) => void;
}

/**
 * The fields of a persona, its engine and model, laid out as in the demo, shared by a case's
 * team and the team template.
 */
export function PersonaFields({
  persona,
  onChange,
  engine,
  model,
  catalog,
  onEngine,
  onModel,
}: Props) {
  const id = useId();
  const engines = catalog.map((item) => item.engine);
  const choices = engines.includes(engine) ? engines : [engine, ...engines];
  const models = catalog.find((item) => item.engine === engine)?.models ?? [];
  const listed = model === '' || models.some((item) => item.id === model);
  // A saved name Studio does not list keeps its field open; so does picking "Nhập tên khác".
  const [wantsOther, setTyping] = useState(false);
  const typing = wantsOther || !listed;

  function text(key: keyof Persona, label: string, max: number, required = false) {
    return (
      <div className="field">
        <label htmlFor={`${id}-${key}`}>
          {label}
          {required && <Required />}
        </label>
        <input
          id={`${id}-${key}`}
          required
          maxLength={max}
          value={persona[key]}
          onChange={(event) => onChange({ ...persona, [key]: event.target.value })}
        />
      </div>
    );
  }

  return (
    <>
      <div className="grid g3">
        {text('name', 'Tên hiển thị', 120, true)}
        <div className="field">
          <label htmlFor={`${id}-engine`}>Engine</label>
          <select
            id={`${id}-engine`}
            value={engine}
            aria-describedby={`${id}-engine-hint`}
            onChange={(event) => {
              setTyping(false);
              onEngine(event.target.value);
            }}
          >
            {choices.map((choice) => (
              <option key={choice}>{choice}</option>
            ))}
          </select>
          <span id={`${id}-engine-hint`} className="hint">
            Ví dụ: Người tiếp nhận dùng engine nhanh để trò chuyện mượt.
          </span>
        </div>
        <div className="field">
          <label htmlFor={`${id}-model`}>Model</label>
          <select
            id={`${id}-model`}
            value={typing ? OTHER : model}
            aria-describedby={`${id}-model-hint`}
            onChange={(event) => {
              const next = event.target.value;
              setTyping(next === OTHER);
              if (next !== OTHER) onModel(next);
            }}
          >
            <option value="">Mặc định của engine</option>
            {models.map((item) => (
              <option key={item.id} value={item.id}>
                {item.label}
              </option>
            ))}
            <option value={OTHER}>Nhập tên khác…</option>
          </select>
          {typing && (
            <input
              aria-label="Tên model"
              className="model-name"
              maxLength={128}
              pattern="[A-Za-z0-9._:/@\[\]][A-Za-z0-9._:/@\[\]\-]*"
              title="Chỉ chữ, số và . _ - : / @ [ ], không bắt đầu bằng dấu -"
              placeholder="Tên model đúng như engine nhận"
              value={model}
              onChange={(event) => onModel(event.target.value.trim())}
            />
          )}
          <span id={`${id}-model-hint`} className="hint">
            {models.length === 0 && !typing
              ? `Studio chưa có danh sách model của ${engine}. Để mặc định, hoặc nhập tên.`
              : 'Model mạnh viết kỹ hơn nhưng chậm và tốn hạn mức hơn.'}
          </span>
        </div>
      </div>
      {text('role', 'Vai trò', 160)}
      <div className="grid g2">
        {text('tone', 'Giọng', 300)}
        {text('objective', 'Mục tiêu', 2000)}
      </div>
      <div className="field">
        <label htmlFor={`${id}-instructions`}>
          Chỉ dẫn
          <Required />
        </label>
        <textarea
          id={`${id}-instructions`}
          required
          rows={8}
          maxLength={8000}
          aria-describedby={`${id}-instructions-hint`}
          value={persona.instructions}
          onChange={(event) => onChange({ ...persona, instructions: event.target.value })}
        />
        <span id={`${id}-instructions-hint`} className="hint">
          Quy tắc agent luôn theo. Chỉ ảnh hưởng agent này.
        </span>
      </div>
    </>
  );
}

function Required() {
  return (
    <span className="req" aria-hidden="true">
      {' *'}
    </span>
  );
}
