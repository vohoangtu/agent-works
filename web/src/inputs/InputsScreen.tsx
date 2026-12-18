import { useCallback, useEffect, useState, type FormEvent } from 'react';

import { messageOf, type Input } from '../api.ts';
import { CaseHeader } from '../CaseHeader.tsx';
import { useApi } from '../context.ts';
import { formatSize, formatTime } from '../format.ts';
import { Dialog } from '../Dialog.tsx';
import { Icon } from '../Icon.tsx';

/** What the one dialog of the screen shows. */
type Open = { kind: 'mount' } | { kind: 'view'; input: Input } | { kind: 'remove'; input: Input };

export function InputsScreen({ caseId }: { caseId: string }) {
  const api = useApi();
  const [inputs, setInputs] = useState<Input[]>();
  const [busy, setBusy] = useState(false);
  const [over, setOver] = useState(false);
  const [error, setError] = useState('');
  const [open, setOpen] = useState<Open>();

  const reload = useCallback(
    () => api.inputs(caseId).then(setInputs, (reason) => setError(messageOf(reason))),
    [api, caseId],
  );
  useEffect(() => {
    void reload();
  }, [reload]);

  /** Runs one change and reloads the list; reports a failure and returns false. */
  async function change(action: () => Promise<unknown>): Promise<boolean> {
    setBusy(true);
    setError('');
    try {
      await action();
      await reload();
      return true;
    } catch (reason) {
      setError(messageOf(reason));
      return false;
    } finally {
      setBusy(false);
    }
  }

  function upload(picked: FileList | null) {
    if (picked?.length) void change(() => api.upload(caseId, [...picked]));
  }

  return (
    <div className="page">
      <CaseHeader caseId={caseId} current="inputs">
        <button type="button" className="btn" onClick={() => setOpen({ kind: 'mount' })}>
          <Icon name="folder" />
          Gắn thư mục trên máy
        </button>
      </CaseHeader>

      {error && (
        <div className="alert err" role="alert">
          <Icon name="alert" />
          <div className="grow">{error}</div>
        </div>
      )}

      <label
        className={over ? 'drop is-over' : 'drop'}
        onDragOver={(event) => {
          event.preventDefault();
          setOver(true);
        }}
        onDragLeave={() => setOver(false)}
        onDrop={(event) => {
          event.preventDefault();
          setOver(false);
          if (!busy) upload(event.dataTransfer.files);
        }}
      >
        <Icon name={busy ? 'loader' : 'upload'} />
        <b>{busy ? 'Đang xử lý…' : 'Kéo thả file vào đây, hoặc bấm để chọn'}</b>
        <span className="hint">
          Nhiều file một lúc, tối đa 16 MB mỗi file. Giữ tên gốc. Dữ liệu ở lại trên máy bạn.
        </span>
        <input
          type="file"
          multiple
          className="visually-hidden"
          disabled={busy}
          onChange={(event) => {
            upload(event.target.files);
            event.target.value = '';
          }}
        />
      </label>

      <div className="alert info inputs-lock">
        <Icon name="lock" />
        <div className="grow">
          <b>Chỉ đọc với agent</b>
          <p>
            Agent không ghi được vào đây và vào thư mục gắn ngoài. Liên kết trỏ ra ngoài bị từ chối.
            Mật khẩu, khóa trong file được che khi hiện ở log.
          </p>
        </div>
      </div>

      {!inputs && !error && <p className="muted">Đang tải…</p>}
      {inputs?.length === 0 && (
        <div className="card empty">
          <Icon name="upload" />
          <h3>Chưa có tài liệu đầu vào</h3>
          <p>Không bắt buộc. Có tài liệu thì đội phân tích sát hơn.</p>
        </div>
      )}
      {inputs && inputs.length > 0 && (
        <div className="tbl-wrap">
          <table>
            <thead>
              <tr>
                <th scope="col">Tên</th>
                <th scope="col">Nguồn</th>
                <th scope="col">Dung lượng</th>
                <th scope="col">Thêm lúc</th>
                <th scope="col">Quyền của agent</th>
                <th scope="col">
                  <span className="visually-hidden">Hành động</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {inputs.map((input) => (
                <tr key={input.id}>
                  <td>
                    <div className="cell-name">
                      <span className="file-ic">
                        <Icon name={input.source === null ? 'file' : 'folder'} />
                      </span>
                      <b>{input.name}</b>
                    </div>
                  </td>
                  <td>{input.source === null ? 'Tải lên' : <code>{input.source}</code>}</td>
                  <td className="num">
                    {input.size === null ? 'Thư mục' : formatSize(input.size)}
                  </td>
                  <td className="num">{formatTime(input.created_at)}</td>
                  <td>
                    <span className="badge t-muted">
                      <Icon name="lock" />
                      Chỉ đọc
                    </span>
                  </td>
                  <td>
                    <div className="btn-row">
                      <button
                        type="button"
                        className="btn sm"
                        onClick={() => setOpen({ kind: 'view', input })}
                      >
                        <Icon name="eye" />
                        Xem
                      </button>
                      <button
                        type="button"
                        className="btn sm danger"
                        aria-label={`Gỡ ${input.name}`}
                        disabled={busy}
                        onClick={() => setOpen({ kind: 'remove', input })}
                      >
                        <Icon name="trash" />
                        Gỡ
                      </button>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {open?.kind === 'mount' && (
        <MountDialog
          busy={busy}
          onClose={() => setOpen(undefined)}
          onMount={(path) => change(() => api.attachFolder(caseId, path))}
        />
      )}
      {open?.kind === 'view' && (
        <ViewDialog caseId={caseId} input={open.input} onClose={() => setOpen(undefined)} />
      )}
      {open?.kind === 'remove' && (
        <Dialog
          title={`Gỡ ${open.input.name}?`}
          onClose={() => setOpen(undefined)}
          footer={
            <>
              <button type="button" className="btn" onClick={() => setOpen(undefined)}>
                Giữ lại
              </button>
              <button
                type="button"
                className="btn danger"
                disabled={busy}
                onClick={() => {
                  const id = open.input.id;
                  void change(() => api.removeInput(caseId, id)).then(() => setOpen(undefined));
                }}
              >
                <Icon name="trash" />
                Gỡ khỏi hồ sơ
              </button>
            </>
          }
        >
          <p>
            {open.input.source === null
              ? 'File này bị xóa khỏi hồ sơ. Các lượt chạy sau không đọc được nó nữa.'
              : 'Hồ sơ thôi đọc thư mục này. Thư mục trên máy của bạn vẫn còn nguyên.'}
          </p>
        </Dialog>
      )}
    </div>
  );
}

function MountDialog({
  busy,
  onClose,
  onMount,
}: {
  busy: boolean;
  onClose: () => void;
  onMount: (path: string) => Promise<boolean>;
}) {
  const [path, setPath] = useState('');

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (await onMount(path.trim())) onClose();
  }

  return (
    <Dialog
      title="Gắn thư mục trên máy"
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Hủy
          </button>
          <button type="submit" form="mount-form" className="btn primary" disabled={busy}>
            <Icon name="lock" />
            Gắn (chỉ đọc)
          </button>
        </>
      }
    >
      <form id="mount-form" className="field" onSubmit={submit}>
        <label htmlFor="mount-path">
          Đường dẫn thư mục <span className="req">*</span>
        </label>
        <input
          id="mount-path"
          className="mono"
          required
          autoFocus
          spellCheck={false}
          placeholder="/home/ten-ban/du-an"
          aria-describedby="mount-hint"
          value={path}
          onChange={(event) => setPath(event.target.value)}
        />
        <span id="mount-hint" className="hint">
          Agent đọc trực tiếp, không chép. Liên kết trỏ ra ngoài thư mục này bị từ chối. Nếu không
          gắn được, lỗi hiện ở đầu trang.
        </span>
      </form>
    </Dialog>
  );
}

function ViewDialog({
  caseId,
  input,
  onClose,
}: {
  caseId: string;
  input: Input;
  onClose: () => void;
}) {
  const api = useApi();
  const isFolder = input.source !== null;
  const [file, setFile] = useState('');
  const [text, setText] = useState<string>();
  const [error, setError] = useState('');

  const show = useCallback(
    (path?: string) => {
      setError('');
      api.previewInput(caseId, input.id, path).then(
        (found) => setText(found.text),
        (reason) => {
          setText(undefined);
          setError(messageOf(reason));
        },
      );
    },
    [api, caseId, input.id],
  );
  useEffect(() => {
    if (!isFolder) show();
  }, [isFolder, show]);

  return (
    <Dialog
      title={input.name}
      wide
      onClose={onClose}
      footer={
        <button type="button" className="btn" onClick={onClose}>
          Đóng
        </button>
      }
    >
      {isFolder && (
        <form
          className="row nowrap view-pick"
          onSubmit={(event) => {
            event.preventDefault();
            show(file.trim());
          }}
        >
          <input
            aria-label={`Tệp cần xem trong ${input.name}`}
            required
            placeholder="Tên tệp trong thư mục, ví dụ README.md"
            value={file}
            onChange={(event) => setFile(event.target.value)}
          />
          <button type="submit" className="btn">
            <Icon name="eye" />
            Xem
          </button>
        </form>
      )}
      {error && (
        <div className="alert err" role="alert">
          <Icon name="alert" />
          <div className="grow">{error}</div>
        </div>
      )}
      {text === undefined && !error && !isFolder && <p className="muted">Đang tải…</p>}
      {text !== undefined && <pre className="log view-text">{text}</pre>}
    </Dialog>
  );
}
