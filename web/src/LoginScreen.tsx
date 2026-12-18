import { useEffect, useId, useState, type FormEvent } from 'react';

import { auth, messageOf } from './api.ts';
import { Icon } from './Icon.tsx';

interface Props {
  /** Studio turned the last session away, so the owner signs in again. */
  expired: boolean;
  onSession: (token: string) => void;
}

/** The one owner signs in with a password (CN-52). Before the first password exists, the
 *  setup code Studio wrote on this machine sets it. */
export function LoginScreen({ expired, onSession }: Props) {
  const [passwordSet, setPasswordSet] = useState<boolean>();
  const [code, setCode] = useState('');
  const [password, setPassword] = useState('');
  const [again, setAgain] = useState('');
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState(expired ? 'Phiên đăng nhập đã hết. Đăng nhập lại.' : '');

  useEffect(() => {
    auth.state().then(
      (state) => setPasswordSet(state.password_set),
      (reason) => setProblem(messageOf(reason)),
    );
  }, []);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!password) return setProblem('Nhập mật khẩu.');
    if (!passwordSet) {
      if (!code.trim()) return setProblem('Dán mã cài đặt.');
      if (password.length < 8) return setProblem('Mật khẩu cần ít nhất 8 ký tự.');
      if (password !== again) return setProblem('Hai lần nhập mật khẩu chưa giống nhau.');
    }
    setBusy(true);
    setProblem('');
    try {
      const session = passwordSet
        ? await auth.login(password)
        : await auth.setup(code.trim(), password);
      onSession(session.token);
    } catch (reason) {
      setProblem(messageOf(reason));
      setBusy(false);
    }
  }

  return (
    <main className="login-wrap" id="main">
      <form className="card login" onSubmit={(event) => void submit(event)} noValidate>
        <div className="login-brand">
          <span className="brand-mark" aria-hidden="true">
            AW
          </span>
          <div>
            <h1>AgentWorkspace</h1>
            <span className="hint">Văn phòng tư vấn AI của bạn</span>
          </div>
        </div>
        {passwordSet === undefined && !problem && <p className="muted">Đang mở Studio…</p>}
        {passwordSet === false && (
          <>
            <p className="hint">
              Lần đầu dùng: đặt mật khẩu cho Studio. Mã cài đặt nằm trong tệp{' '}
              <code>~/.local/share/agent-workspace/access-token</code> trên máy này, chỉ dùng được
              một lần.
            </p>
            <div className="field">
              <label htmlFor="setup-code">Mã cài đặt</label>
              <input
                id="setup-code"
                type="password"
                autoComplete="off"
                spellCheck={false}
                value={code}
                onChange={(event) => setCode(event.target.value)}
              />
            </div>
          </>
        )}
        {passwordSet !== undefined && (
          <>
            <PasswordField
              label={passwordSet ? 'Mật khẩu' : 'Mật khẩu mới'}
              autoComplete={passwordSet ? 'current-password' : 'new-password'}
              value={password}
              onChange={setPassword}
              describedBy={problem ? 'login-err' : undefined}
            />
            {!passwordSet && (
              <PasswordField
                label="Nhập lại mật khẩu"
                autoComplete="new-password"
                value={again}
                onChange={setAgain}
              />
            )}
          </>
        )}
        {problem && (
          <p id="login-err" className="err-msg" role="alert">
            <Icon name="alert" small />
            {problem}
          </p>
        )}
        <button type="submit" className="btn primary" disabled={busy || passwordSet === undefined}>
          {busy ? 'Đang vào…' : passwordSet === false ? 'Đặt mật khẩu và vào' : 'Vào'}
        </button>
        <p className="hint">Chỉ một người dùng. Chạy trên máy này tại 127.0.0.1.</p>
      </form>
    </main>
  );
}

/** A password input with the demo's eye button that shows what was typed. */
export function PasswordField({
  label,
  autoComplete,
  value,
  onChange,
  describedBy,
}: {
  label: string;
  autoComplete: string;
  value: string;
  onChange: (value: string) => void;
  describedBy?: string;
}) {
  const id = useId();
  const [shown, setShown] = useState(false);
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <div className="pw">
        <input
          id={id}
          type={shown ? 'text' : 'password'}
          autoComplete={autoComplete}
          maxLength={128}
          value={value}
          aria-describedby={describedBy}
          onChange={(event) => onChange(event.target.value)}
        />
        <button
          type="button"
          className="icon-btn"
          aria-label={shown ? 'Ẩn mật khẩu' : 'Hiện mật khẩu'}
          aria-pressed={shown}
          onClick={() => setShown(!shown)}
        >
          <Icon name="eye" />
        </button>
      </div>
    </div>
  );
}
