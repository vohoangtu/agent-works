import {
  useCallback,
  useEffect,
  useMemo,
  useState,
  useSyncExternalStore,
  type ComponentType,
  type ReactNode,
} from 'react';

import { CASE_CHANGED, createApi, type Api, type CaseSummary } from './api.ts';
import { caseHref, caseScreen, type CaseScreen } from './CaseHeader.tsx';
import { CaseList } from './CaseList.tsx';
import { ChatScreen } from './chat/ChatScreen.tsx';
import { ApiContext, SessionContext } from './context.ts';
import { Icon, type IconName } from './Icon.tsx';
import { LoginScreen } from './LoginScreen.tsx';
import { DocumentsScreen } from './documents/DocumentsScreen.tsx';
import { InputsScreen } from './inputs/InputsScreen.tsx';
import { OverviewScreen } from './overview/OverviewScreen.tsx';
import { ProgressScreen } from './progress/ProgressScreen.tsx';
import { SystemScreen } from './system/SystemScreen.tsx';
import { TeamScreen } from './team/TeamScreen.tsx';
import { TemplatesScreen } from './templates/TemplatesScreen.tsx';
import { WorkflowScreen } from './workflow/WorkflowScreen.tsx';

const SCREENS: Record<CaseScreen, ComponentType<{ caseId: string }>> = {
  overview: OverviewScreen,
  chat: ChatScreen,
  progress: ProgressScreen,
  workflow: WorkflowScreen,
  documents: DocumentsScreen,
  inputs: InputsScreen,
  team: TeamScreen,
};

const TOKEN_KEY = 'studio-token';

function subscribeToHash(notify: () => void) {
  window.addEventListener('hashchange', notify);
  return () => window.removeEventListener('hashchange', notify);
}

export function App() {
  const [token, setToken] = useState(() => localStorage.getItem(TOKEN_KEY));
  const [expired, setExpired] = useState(false);
  const hash = useSyncExternalStore(subscribeToHash, () => window.location.hash);

  const signOut = useCallback((wasRejected: boolean) => {
    localStorage.removeItem(TOKEN_KEY);
    setExpired(wasRejected);
    setToken(null);
  }, []);
  const takeSession = useCallback((value: string) => {
    localStorage.setItem(TOKEN_KEY, value);
    setExpired(false);
    setToken(value);
  }, []);
  const api = useMemo(
    () => (token ? createApi(token, () => signOut(true)) : null),
    [token, signOut],
  );

  if (!api) {
    return <LoginScreen expired={expired} onSession={takeSession} />;
  }

  return (
    <SessionContext.Provider value={takeSession}>
      <Studio
        api={api}
        hash={hash}
        onSignOut={() => {
          // The session ends on the server too; signing out here does not wait for it.
          api.logout().catch(() => undefined);
          signOut(false);
        }}
      />
    </SessionContext.Provider>
  );
}

const WAITING_POLL_MS = 15_000;
const TITLE = 'Agent Workspace';
const THEME_KEY = 'studio-theme';

/** How many cases in the main list wait for the owner (CN-55), kept fresh. */
function useWaitingCount(api: Api, hash: string): number {
  const [count, setCount] = useState(0);
  useEffect(() => {
    let alive = true;
    const load = () =>
      api.cases().then(
        (cases) => alive && setCount(cases.filter((item) => item.waiting.length > 0).length),
        () => undefined,
      );
    void load();
    const timer = setInterval(() => void load(), WAITING_POLL_MS);
    return () => {
      alive = false;
      clearInterval(timer);
    };
    // A new screen often follows an action, so count again then.
  }, [api, hash]);
  useEffect(() => {
    document.title = count > 0 ? `(${count}) ${TITLE}` : TITLE;
  }, [count]);
  return count;
}

/** The open case as the sidebar and the breadcrumbs show it. */
function useOpenCase(api: Api, caseId: string | undefined, hash: string) {
  const [found, setFound] = useState<CaseSummary>();
  useEffect(() => {
    if (!caseId) return setFound(undefined);
    let alive = true;
    // The screen itself reports a missing case or a lost server.
    api.case(caseId).then(
      (item) => alive && setFound(item),
      () => undefined,
    );
    return () => {
      alive = false;
    };
  }, [api, caseId, hash]);
  useEffect(() => {
    const changed = (event: Event) => setFound((event as CustomEvent<CaseSummary>).detail);
    window.addEventListener(CASE_CHANGED, changed);
    return () => window.removeEventListener(CASE_CHANGED, changed);
  }, []);
  return found?.id === caseId ? found : undefined;
}

function useTheme(): [boolean, (dark: boolean) => void] {
  const [dark, setDark] = useState(() => localStorage.getItem(THEME_KEY) === 'dark');
  useEffect(() => {
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
    localStorage.setItem(THEME_KEY, dark ? 'dark' : 'light');
  }, [dark]);
  return [dark, setDark];
}

const CASE_NAV: { screen: CaseScreen; label: string; icon: IconName }[] = [
  { screen: 'overview', label: 'Tổng quan', icon: 'grid' },
  { screen: 'chat', label: 'Trò chuyện', icon: 'msg' },
  { screen: 'progress', label: 'Tiến trình', icon: 'activity' },
  { screen: 'documents', label: 'Tài liệu', icon: 'file' },
  { screen: 'inputs', label: 'Tài liệu đầu vào', icon: 'upload' },
  { screen: 'workflow', label: 'Quy trình', icon: 'sliders' },
  { screen: 'team', label: 'Đội và persona', icon: 'users' },
];

function NavItem(props: {
  href: string;
  icon: IconName;
  label: string;
  active: boolean;
  children?: ReactNode;
}) {
  return (
    <a
      className={props.active ? 'nav-item is-active' : 'nav-item'}
      href={props.href}
      aria-current={props.active ? 'page' : undefined}
    >
      <Icon name={props.icon} />
      <span className="lbl">{props.label}</span>
      {props.children}
    </a>
  );
}

function Studio({ api, hash, onSignOut }: { api: Api; hash: string; onSignOut: () => void }) {
  const waiting = useWaitingCount(api, hash);
  const [dark, setDark] = useTheme();
  const [, caseId, path = ''] = /^#\/ho-so\/([0-9a-f-]{36})(\/[a-z-]+)?(?:\?.*)?$/.exec(hash) ?? [];
  const openCase = useOpenCase(api, caseId, hash);
  const screen = caseScreen(path);
  const Screen = SCREENS[screen];
  const page =
    hash === '#/he-thong' ? 'system' : hash === '#/mau' ? 'templates' : caseId ? 'case' : 'list';
  const running = openCase?.steps.some((step) => step === 'running' || step === 'queued');

  useEffect(() => {
    // Each move closes the drawer on a small screen.
    document.body.classList.remove('nav-open');
  }, [hash]);

  const here =
    page === 'system'
      ? 'Cài đặt hệ thống'
      : page === 'templates'
        ? 'Mẫu đội và quy trình'
        : page === 'case'
          ? CASE_NAV.find((item) => item.screen === screen)?.label
          : 'Hồ sơ tư vấn';

  return (
    <ApiContext.Provider value={api}>
      <a className="skip" href="#noi-dung" onClick={focusMain}>
        Bỏ qua tới nội dung
      </a>
      <div className="app">
        <nav className="side" id="side" aria-label="Điều hướng chính">
          <a className="brand" href="#/">
            <span className="brand-mark" aria-hidden="true">
              AW
            </span>
            <span>
              <b>AgentWorkspace</b>
              <small>Văn phòng tư vấn AI của bạn</small>
            </span>
          </a>
          <div className="nav-group first">
            <div className="nav-label">Làm việc</div>
            <NavItem href="#/" icon="folder" label="Hồ sơ tư vấn" active={page === 'list'}>
              {waiting > 0 && (
                <span className="nav-badge" title={`${waiting} hồ sơ chờ bạn`}>
                  <span className="sr-only">{waiting} hồ sơ chờ bạn</span>
                  <span aria-hidden="true">{waiting}</span>
                </span>
              )}
            </NavItem>
          </div>
          {caseId && (
            <div className="nav-group">
              <div className="nav-case" title={openCase?.name}>
                {openCase?.name ?? '…'}
              </div>
              <div className="nav-sub">
                {CASE_NAV.map((item) => (
                  <NavItem
                    key={item.screen}
                    href={caseHref(caseId, item.screen)}
                    icon={item.icon}
                    label={item.label}
                    active={screen === item.screen}
                  >
                    {item.screen === 'progress' && running && (
                      <span className="live" aria-label="đang chạy" />
                    )}
                  </NavItem>
                ))}
              </div>
            </div>
          )}
          <div className="nav-group">
            <div className="nav-label">Thiết lập</div>
            <NavItem
              href="#/mau"
              icon="copy"
              label="Mẫu đội và quy trình"
              active={page === 'templates'}
            />
            <NavItem
              href="#/he-thong"
              icon="sliders"
              label="Cài đặt hệ thống"
              active={page === 'system'}
            />
          </div>
          <div className="side-foot">
            <label className="switch-row">
              <span>Giao diện tối</span>
              <input
                type="checkbox"
                className="switch"
                checked={dark}
                onChange={(event) => setDark(event.target.checked)}
              />
            </label>
            <button type="button" className="nav-item" onClick={onSignOut}>
              <Icon name="logout" />
              <span className="lbl">Đăng xuất</span>
            </button>
          </div>
        </nav>
        <div className="scrim" onClick={() => document.body.classList.remove('nav-open')} />
        <div className="main">
          <header className="top">
            <button
              type="button"
              className="icon-btn menu-btn"
              aria-label="Mở menu"
              aria-controls="side"
              onClick={() => document.body.classList.add('nav-open')}
            >
              <Icon name="menu" />
            </button>
            <nav className="crumbs" aria-label="Vị trí">
              {page === 'case' && (
                <>
                  <a href="#/">Hồ sơ tư vấn</a>
                  <Icon name="arrow" small />
                  <a href={caseHref(caseId!, 'overview')}>{openCase?.name ?? '…'}</a>
                  <Icon name="arrow" small />
                </>
              )}
              <span aria-current="page">{here}</span>
            </nav>
            <a className="btn ghost small" href="#/?loc=needs_you" title="Các hồ sơ đang chờ bạn">
              <Icon name="bell" />
              <span>Chờ bạn</span>
              <b className="num">{waiting}</b>
            </a>
          </header>
          <main id="noi-dung" tabIndex={-1}>
            {page === 'system' ? (
              <SystemScreen />
            ) : page === 'templates' ? (
              <TemplatesScreen />
            ) : caseId ? (
              <Screen key={caseId} caseId={caseId} />
            ) : (
              <CaseList query={hash.split('?')[1] ?? ''} />
            )}
          </main>
        </div>
      </div>
    </ApiContext.Provider>
  );
}

// The hash is the router, so the skip link moves focus without changing it.
function focusMain(event: React.MouseEvent) {
  event.preventDefault();
  document.getElementById('noi-dung')?.focus();
}
