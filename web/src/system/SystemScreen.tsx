import { useEffect, useState, type FormEvent } from 'react';

import { auth, messageOf, type EngineCheck, type SystemInfo } from '../api.ts';
import { useApi, useSessionChange } from '../context.ts';
import { Dialog } from '../Dialog.tsx';
import { formatDuration } from '../format.ts';
import { Icon } from '../Icon.tsx';
import { PasswordField } from '../LoginScreen.tsx';

const ENGINE_NAMES: Record<string, string> = {
  claude: 'Claude',
  codex: 'Codex',
  antigravity: 'Antigravity',
};

/** CN-52, CN-53: how Studio runs agent-ctl, and the owner's password. As the demo's Cài đặt. */
export function SystemScreen() {
  const api = useApi();
  const [info, setInfo] = useState<SystemInfo>();
  const [path, setPath] = useState('');
  const [limit, setLimit] = useState('');
  const [passwordSet, setPasswordSet] = useState<boolean>();
  const [changing, setChanging] = useState(false);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');
  const [checks, setChecks] = useState<Record<string, EngineCheck>>({});
  const [checking, setChecking] = useState<string>();

  function show(loaded: SystemInfo) {
    setInfo(loaded);
    setPath(loaded.agent_ctl);
    setLimit(String(loaded.timeout_seconds));
  }

  useEffect(() => {
    api.system().then(show, (reason) => setError(messageOf(reason)));
    auth.state().then(
      (state) => setPasswordSet(state.password_set),
      (reason) => setError(messageOf(reason)),
    );
  }, [api]);

  async function save(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setNotice('');
    setError('');
    try {
      show(await api.editSystem(path.trim(), Number(limit)));
      setNotice('Đã lưu cấu hình. Áp dụng từ lượt chạy sau.');
    } catch (reason) {
      setError(messageOf(reason));
    }
    setBusy(false);
  }

  /** One engine at a time: Studio checks only one at once, so a double click pays once. */
  async function checkAll() {
    if (!info) return;
    setError('');
    for (const engine of info.engines) {
      setChecking(engine);
      try {
        const result = await api.checkEngine(engine);
        setChecks((current) => ({ ...current, [engine]: result }));
      } catch (reason) {
        setError(messageOf(reason));
        break;
      }
    }
    setChecking(undefined);
  }

  const seconds = Number(limit);
  const changed = !!info && (path.trim() !== info.agent_ctl || seconds !== info.timeout_seconds);

  return (
    <div className="page wide">
      <div className="page-head">
        <div>
          <h1>Cài đặt hệ thống</h1>
          <p>
            Chỉ bạn dùng, chạy trên máy bạn. Studio gọi Tuzygent qua chương trình{' '}
            <code>agent-ctl</code>.
          </p>
        </div>
      </div>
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
      {!info && !error && <p className="muted">Đang tải cấu hình…</p>}
      {info && (
        <div className="grid g2 sys-grid">
          <form className="card" onSubmit={(event) => void save(event)}>
            <div className="card-h">
              <h2>
                <Icon name="terminal" />
                agent-ctl
              </h2>
            </div>
            <div className="field">
              <label htmlFor="s-bin">Đường dẫn chương trình</label>
              <input
                id="s-bin"
                className="mono"
                spellCheck={false}
                autoComplete="off"
                value={path}
                onChange={(event) => setPath(event.target.value)}
              />
              <span className="hint">Đường dẫn đầy đủ trên máy này, bắt đầu bằng /.</span>
            </div>
            <div className="grid g2">
              <div className="field">
                <label htmlFor="s-sb">Sandbox</label>
                <select id="s-sb" value={info.run_sandbox} disabled aria-describedby="s-sb-hint">
                  <option value={info.run_sandbox}>{info.run_sandbox}</option>
                </select>
                <span id="s-sb-hint" className="hint">
                  Luôn bật để agent chỉ đọc được thư mục của hồ sơ. Không tắt được.
                </span>
              </div>
              <div className="field">
                <label htmlFor="s-to">Giới hạn mỗi lượt (giây)</label>
                <input
                  id="s-to"
                  type="number"
                  className="num"
                  min={info.min_timeout_seconds}
                  max={info.max_timeout_seconds}
                  value={limit}
                  aria-describedby="s-to-hint"
                  onChange={(event) => setLimit(event.target.value)}
                />
                <span id="s-to-hint" className="hint">
                  {seconds > 0
                    ? `Một lượt trò chuyện ${formatDuration(seconds * 1000)}, một tài liệu ${formatDuration(seconds * 3000)}.`
                    : `Từ ${info.min_timeout_seconds} đến ${info.max_timeout_seconds} giây.`}
                </span>
              </div>
            </div>
            <div className="btn-row">
              <button type="submit" className="btn primary" disabled={busy || !changed}>
                <Icon name="check" />
                {busy ? 'Đang lưu…' : 'Lưu'}
              </button>
              <button
                type="button"
                className="btn"
                disabled={checking !== undefined}
                onClick={() => void checkAll()}
              >
                <Icon name="activity" />
                {checking ? 'Đang kiểm tra…' : 'Kiểm tra engine'}
              </button>
            </div>
            <ul className="engine-list sys-engines" aria-live="polite">
              {info.engines.map((engine) => {
                const result = checks[engine];
                return (
                  <li key={engine}>
                    <b>{ENGINE_NAMES[engine] ?? engine}</b>
                    <span className="engine-result">
                      {checking === engine ? (
                        <span className="muted">
                          <Icon name="loader" small spin /> Đang kiểm tra…
                        </span>
                      ) : result ? (
                        <>
                          <span className={`badge ${result.ready ? 't-ok' : 't-err'}`}>
                            <Icon name={result.ready ? 'check' : 'x'} />
                            {result.ready ? 'Sẵn sàng' : 'Chưa sẵn sàng'}
                          </span>{' '}
                          {result.detail}
                          {result.seconds > 0 && ` (${formatDuration(result.seconds * 1000)})`}
                        </>
                      ) : (
                        <span className="muted">Chưa kiểm tra</span>
                      )}
                    </span>
                  </li>
                );
              })}
            </ul>
            {info.engines.length === 0 && (
              <p className="empty">Cấu hình Studio chưa khai báo engine nào.</p>
            )}
            <p className="hint sys-note">
              Engine lấy từ lệnh <code>agent-ctl engines</code> với tệp cấu hình{' '}
              <code>{info.engines_config}</code>. Claude và Codex được hỏi một câu thử ngắn (tốn một
              lượt gọi nhỏ); Antigravity chỉ được xem trạng thái đăng nhập.
            </p>
          </form>
          <div className="grid">
            <section className="card">
              <div className="card-h">
                <h2>
                  <Icon name="key" />
                  Đăng nhập
                </h2>
                {passwordSet === false && <span className="badge t-wait">Chưa đặt mật khẩu</span>}
              </div>
              <dl className="kv">
                <dt>Người dùng</dt>
                <dd>Một người (bạn)</dd>
                <dt>Nghe ở</dt>
                <dd>
                  <code>127.0.0.1</code>, không mở ra mạng
                </dd>
                <dt>Chặn trang web lạ</dt>
                <dd>Kiểm tra Origin và Host</dd>
                <dt>Phiên đăng nhập</dt>
                <dd>30 ngày trên mỗi trình duyệt</dd>
              </dl>
              {passwordSet === false && (
                <p className="hint sys-note">
                  Studio đang mở bằng mã truy cập. Đặt mật khẩu để từ nay đăng nhập bằng mật khẩu;
                  mã cũ sẽ không dùng được nữa.
                </p>
              )}
              <div className="btn-row sys-actions">
                <button
                  type="button"
                  className="btn sm"
                  disabled={passwordSet === undefined}
                  onClick={() => setChanging(true)}
                >
                  {passwordSet === false ? 'Đặt mật khẩu' : 'Đổi mật khẩu'}
                </button>
              </div>
            </section>
            <section className="card">
              <div className="card-h">
                <h2>
                  <Icon name="shield" />
                  Bảo vệ dữ liệu
                </h2>
              </div>
              <ul className="sys-list">
                <li>Che mật khẩu, khóa trong log và tài liệu hiển thị (luôn bật).</li>
                <li>Dữ liệu và cấu hình của Studio nằm ngoài thư mục agent đọc được.</li>
                <li>Agent không gửi, đăng, xóa hay thanh toán gì; chỉ làm ra tài liệu.</li>
              </ul>
            </section>
            <section className="card">
              <div className="card-h">
                <h2>
                  <Icon name="bell" />
                  Báo việc chờ bạn
                </h2>
              </div>
              <div className="sys-row">
                <span>Số việc chờ hiện trên tiêu đề tab</span>
                <span className="badge t-ok">Luôn bật</span>
              </div>
              <div className="sys-row">
                <span>Thông báo Telegram</span>
                <span className="tag-later">Sau</span>
              </div>
            </section>
          </div>
        </div>
      )}
      {changing && passwordSet !== undefined && (
        <PasswordDialog
          hasPassword={passwordSet}
          onClose={() => setChanging(false)}
          onDone={() => {
            setChanging(false);
            setPasswordSet(true);
            setError('');
            setNotice(
              passwordSet
                ? 'Đã đổi mật khẩu. Các trình duyệt khác cần đăng nhập lại.'
                : 'Đã đặt mật khẩu. Từ nay đăng nhập bằng mật khẩu này.',
            );
          }}
        />
      )}
    </div>
  );
}

/** Sets or changes the owner's password. This browser stays signed in with a new session. */
function PasswordDialog({
  hasPassword,
  onClose,
  onDone,
}: {
  hasPassword: boolean;
  onClose: () => void;
  onDone: () => void;
}) {
  const api = useApi();
  const takeSession = useSessionChange();
  const [current, setCurrent] = useState('');
  const [password, setPassword] = useState('');
  const [again, setAgain] = useState('');
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState('');

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (hasPassword && !current) return setProblem('Nhập mật khẩu hiện tại.');
    if (password.length < 8) return setProblem('Mật khẩu mới cần ít nhất 8 ký tự.');
    if (password !== again) return setProblem('Hai lần nhập mật khẩu mới chưa giống nhau.');
    setBusy(true);
    setProblem('');
    try {
      const session = await api.changePassword(hasPassword ? current : null, password);
      onDone();
      takeSession(session.token);
    } catch (reason) {
      setProblem(messageOf(reason));
      setBusy(false);
    }
  }

  return (
    <Dialog
      title={hasPassword ? 'Đổi mật khẩu' : 'Đặt mật khẩu'}
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Hủy
          </button>
          <button type="submit" form="pw-form" className="btn primary" disabled={busy}>
            {busy ? 'Đang lưu…' : 'Lưu mật khẩu'}
          </button>
        </>
      }
    >
      <form id="pw-form" onSubmit={(event) => void submit(event)} noValidate>
        {hasPassword && (
          <PasswordField
            label="Mật khẩu hiện tại"
            autoComplete="current-password"
            value={current}
            onChange={setCurrent}
          />
        )}
        <PasswordField
          label="Mật khẩu mới"
          autoComplete="new-password"
          value={password}
          onChange={setPassword}
        />
        <PasswordField
          label="Nhập lại mật khẩu mới"
          autoComplete="new-password"
          value={again}
          onChange={setAgain}
        />
        <p className="hint">Từ 8 đến 128 ký tự. Các trình duyệt khác sẽ phải đăng nhập lại.</p>
        {problem && (
          <p className="err-msg" role="alert">
            <Icon name="alert" small />
            {problem}
          </p>
        )}
      </form>
    </Dialog>
  );
}
