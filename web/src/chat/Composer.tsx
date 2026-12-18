import { useRef, useState, type FormEvent, type KeyboardEvent, type RefObject } from 'react';

import { messageOf, type Attachment } from '../api.ts';
import { useApi } from '../context.ts';
import { Icon } from '../Icon.tsx';

interface Props {
  caseId: string;
  draft: string;
  onDraftChange: (draft: string) => void;
  inputRef: RefObject<HTMLTextAreaElement | null>;
  /** True while a reply is being written: one turn at a time. */
  locked: boolean;
  onSent: () => Promise<void>;
}

export function Composer({ caseId, draft, onDraftChange, inputRef, locked, onSent }: Props) {
  const api = useApi();
  const [files, setFiles] = useState<Attachment[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  // Sending the same content again reuses the key, so a lost answer never duplicates a message.
  const attempt = useRef({ content: '', key: '' });
  const canSend = !locked && !busy && draft.trim() !== '';

  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError('');
    try {
      await action();
    } catch (reason) {
      setError(messageOf(reason));
    }
    setBusy(false);
  }

  function send(event: FormEvent) {
    event.preventDefault();
    if (!canSend) return;
    const ids = files.map((file) => file.id);
    const content = JSON.stringify([draft, ids]);
    if (attempt.current.content !== content) {
      attempt.current = { content, key: crypto.randomUUID() };
    }
    void run(async () => {
      await api.sendMessage(caseId, draft, ids, attempt.current.key);
      attempt.current = { content: '', key: '' };
      onDraftChange('');
      setFiles([]);
      await onSent();
    });
  }

  function attach(picked: FileList | null) {
    if (!picked?.length) return;
    const list = [...picked];
    void run(async () => {
      const uploaded = await api.upload(caseId, list);
      setFiles((current) => [...current, ...uploaded]);
    });
  }

  function detach(file: Attachment) {
    void run(async () => {
      await api.removeInput(caseId, file.id);
      setFiles((current) => current.filter((other) => other.id !== file.id));
    });
  }

  // Enter sends, Shift+Enter breaks the line; an open IME composition (Telex) is left alone.
  function onKeyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      event.currentTarget.form?.requestSubmit();
    }
  }

  return (
    <form className="composer" onSubmit={send}>
      {error && (
        <p className="alert error" role="alert">
          {error}
        </p>
      )}
      {files.length > 0 && (
        <ul className="pending-att">
          {files.map((file) => (
            <li key={file.id} className="att">
              <Icon name="clip" small />
              {file.name}
              <button
                type="button"
                className="icon-btn tiny"
                aria-label={`Bỏ và xóa tệp ${file.name}`}
                disabled={busy}
                onClick={() => detach(file)}
              >
                <Icon name="x" small />
              </button>
            </li>
          ))}
        </ul>
      )}
      <div className="composer-box">
        <label className="icon-btn" title="Đính kèm tệp">
          <Icon name="clip" />
          <span className="visually-hidden">Đính kèm tệp</span>
          <input
            type="file"
            multiple
            className="visually-hidden"
            disabled={busy}
            onChange={(event) => {
              attach(event.target.files);
              event.target.value = '';
            }}
          />
        </label>
        <label className="visually-hidden" htmlFor="message">
          Tin nhắn cho Người tiếp nhận
        </label>
        <textarea
          id="message"
          ref={inputRef}
          rows={1}
          maxLength={8000}
          placeholder="Nhập tin nhắn… (Enter để gửi, Shift+Enter xuống dòng)"
          aria-describedby="message-hint"
          value={draft}
          onChange={(event) => onDraftChange(event.target.value)}
          onKeyDown={onKeyDown}
        />
        <button type="submit" className="btn primary" disabled={!canSend}>
          <Icon name={busy ? 'loader' : 'send'} spin={busy} />
          <span>{busy ? 'Đang gửi' : 'Gửi'}</span>
        </button>
      </div>
      <small id="message-hint" className="hint">
        Tệp đính kèm tự vào Tài liệu đầu vào. Nút Gửi khóa trong lúc chờ, bấm nhiều lần vẫn chỉ một
        lượt.
      </small>
    </form>
  );
}
