import { useState, type FormEvent } from 'react';

import { messageOf, type Requirement } from '../api.ts';
import { useApi } from '../context.ts';

interface Props {
  caseId: string;
  start: Requirement;
  locked: boolean;
  onDone: () => Promise<void>;
  onCancel: () => void;
}

export function RequirementEditor({ caseId, start, locked, onDone, onCancel }: Props) {
  const api = useApi();
  // Keeps the version the owner started from, so a newer one is not silently overwritten.
  const [base] = useState(start);
  const [content, setContent] = useState(base.content);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  async function save(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError('');
    try {
      await api.editRequirement(caseId, base.version, content);
      await onDone();
    } catch (reason) {
      setError(messageOf(reason));
      setBusy(false);
    }
  }

  return (
    <form className="editor" onSubmit={save}>
      <label htmlFor="requirement-content">Nội dung bản yêu cầu (Markdown)</label>
      <small id="requirement-hint" className="muted">
        Giữ sáu mục “##” và mỗi yêu cầu một dòng “- YC-n: …”. Lưu sẽ tạo phiên bản mới, không ghi
        đè.
      </small>
      <textarea
        id="requirement-content"
        aria-describedby="requirement-hint"
        value={content}
        onChange={(event) => setContent(event.target.value)}
      />
      {error && (
        <p className="alert error" role="alert">
          {error}
        </p>
      )}
      <div className="row">
        <button type="submit" className="btn primary" disabled={busy || locked}>
          Lưu phiên bản mới
        </button>
        <button type="button" className="btn" disabled={busy} onClick={onCancel}>
          Hủy
        </button>
      </div>
    </form>
  );
}
