import { useState, type FormEvent } from 'react';

interface Props {
  disabled: boolean;
  onSubmit: (note: string) => void;
  onCancel: () => void;
}

/** The owner's reason for a new version; the server requires one. */
export function ReviseForm({ disabled, onSubmit, onCancel }: Props) {
  const [note, setNote] = useState('');

  function submit(event: FormEvent) {
    event.preventDefault();
    onSubmit(note.trim());
  }

  return (
    <form className="revise" onSubmit={submit}>
      <label htmlFor="revise-note">Bạn muốn sửa gì?</label>
      <textarea
        id="revise-note"
        rows={3}
        maxLength={4000}
        autoFocus
        value={note}
        onChange={(event) => setNote(event.target.value)}
      />
      <div className="row">
        <button type="submit" className="btn primary small" disabled={disabled || !note.trim()}>
          Gửi và viết lại
        </button>
        <button type="button" className="btn small" onClick={onCancel}>
          Thôi
        </button>
      </div>
    </form>
  );
}
