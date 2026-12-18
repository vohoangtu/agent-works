/** Typed access to the Studio API. The only module that knows about HTTP. */

export type RunStatus =
  | 'queued'
  | 'running'
  | 'cancel_requested'
  | 'succeeded'
  | 'failed'
  | 'timed_out'
  | 'auth_or_quota'
  | 'quota_exhausted'
  | 'needs_login'
  | 'interrupted'
  | 'cancelled';

export interface Run {
  id: string;
  status: RunStatus;
  queue_position: number | null;
  problem: string | null;
  queued_at: string;
  started_at: string | null;
  finished_at: string | null;
  agent_id: string;
  persona_version: number;
  /** The workflow task (`analysis`, `strategy`, `review`), or null for a chat turn. */
  step: string | null;
  engine: string | null;
  /** The model it ran with; null when the engine's own default was used. */
  model: string | null;
  /** A run in which the agent proposed lessons (CN-51). */
  lessons: boolean;
}

export type LessonStatus = 'proposed' | 'approved' | 'rejected' | 'revoked';

/** Something an agent learnt from accepted documents (CN-51). Only approved ones reach its runs. */
export interface Lesson {
  id: string;
  agent_id: string;
  text: string;
  /** Where the agent learnt it. */
  reason: string;
  status: LessonStatus;
  /** Copied from the team template when the case was created. */
  from_template: boolean;
  /** The owner copied it to the team template. */
  in_template: boolean;
  created_at: string;
  decided_at: string | null;
}

/** The accepted documents an agent can learn from, and its latest lesson run. */
export interface Learner {
  agent_id: string;
  documents: string[];
  run: Run | null;
}

export interface CaseLessons {
  /** Newest first. */
  lessons: Lesson[];
  agents: Learner[];
}

export type LessonAction = 'approve' | 'reject' | 'revoke' | 'template';

/** A lesson the team template gives the agent of `slot` in every new case. */
export interface TemplateLesson {
  id: string;
  team: string;
  slot: string;
  text: string;
  created_at: string;
}

/** How Studio runs `agent-ctl` (CN-53). The owner changes the path and time limit. */
export interface SystemInfo {
  agent_ctl: string;
  engines_config: string;
  sandbox: string | null;
  /** Time limit of one chat reply; a document step gets three times this. */
  timeout_seconds: number;
  min_timeout_seconds: number;
  max_timeout_seconds: number;
  /** The sandbox every run uses; it cannot be turned off. */
  run_sandbox: string;
  engines: string[];
}

export interface AuthState {
  password_set: boolean;
}

export interface Session {
  token: string;
}

/** A model the owner can pick for an agent (CN-54). */
export interface ModelChoice {
  id: string;
  label: string;
}

/** A registered engine and the models Studio knows for it; it may know none. */
export interface EngineModels {
  engine: string;
  models: ModelChoice[];
}

export interface EngineCheck {
  engine: string;
  ready: boolean;
  detail: string;
  seconds: number;
}

export interface Case {
  id: string;
  name: string;
  description: string;
  updated_at: string;
  /** Set while the case is archived: hidden from the main list, still usable. */
  archived_at: string | null;
  /** The team the case started with (CN-57): its agents and default steps. */
  team: string;
}

export type CaseStatus =
  'talking' | 'needs_you' | 'working' | 'reviewing' | 'stale' | 'done' | 'rejected';

export type WaitingKind =
  'confirm' | 'retry' | 'run' | 'resume' | 'fix' | 'review' | 'decide' | 'lessons';

/** Something the case waits for the owner to do (CN-55). */
export interface Waiting {
  kind: WaitingKind;
  step: Step | null;
  text: string;
}

export interface CaseSummary extends Case {
  status: CaseStatus;
  /** Most urgent first; empty while Studio works or once the owner has decided. */
  waiting: Waiting[];
  /** Where each document step stands, in workflow order. */
  steps: StepStatus[];
  /** The workflow has the reviewer's step. */
  reviewed: boolean;
}

export interface Persona {
  name: string;
  role: string;
  tone: string;
  objective: string;
  instructions: string;
}

export interface Agent {
  id: string;
  slot: string;
  version: number;
  engine: string;
  /** Null runs the engine's own default model. */
  model: string | null;
  created_at: string;
  persona: Persona;
}

export interface Input {
  id: string;
  name: string;
  /** The folder on this machine, when the input is attached and not uploaded. */
  source: string | null;
  size: number | null;
  created_at: string;
}

export interface Attachment {
  id: string;
  name: string;
}

export interface Message {
  id: string;
  sender: 'owner' | 'intake';
  text: string;
  attachments: Attachment[];
  created_at: string;
}

export interface Item {
  code: string;
  text: string;
}

export interface Requirement {
  version: number;
  author: 'owner' | 'intake';
  content: string;
  created_at: string;
  confirmed_at: string | null;
  items: Item[];
  open_questions: string[];
}

export interface Conversation {
  messages: Message[];
  /** The run answering the last owner message, until the reply is stored. */
  turn: Run | null;
  requirement: Requirement | null;
  confirmed_version: number | null;
}

/** The document template of a step. */
export type Kind =
  | 'analysis'
  | 'strategy'
  | 'market'
  | 'campaign'
  | 'channel'
  | 'backlog'
  | 'architecture'
  | 'design'
  | 'plan';

/** A document step: its template, with `-2`, `-3`… when a case has more than one. */
export type Step = string;

export type StepStatus =
  | 'waiting'
  | 'queued'
  | 'running'
  | 'done'
  | 'in_review'
  | 'unreviewed'
  | 'passed'
  | 'changes_requested'
  | 'accepted'
  | 'rejected'
  | 'stale'
  | 'needs_user'
  | 'paused_quota'
  | 'interrupted'
  | 'cancelled';

export interface DocumentInfo {
  version: number;
  requirement_version: number;
  created_at: string;
}

export interface StepState {
  step: Step;
  kind: Kind;
  title: string;
  /** The steps whose documents this one reads. */
  inputs: Step[];
  agent: string;
  engine: string;
  status: StepStatus;
  /** The latest run and the latest document of this step. */
  run: Run | null;
  document: DocumentInfo | null;
  /** The reviewer's conclusion about an up-to-date document. */
  report_passed: boolean | null;
  /** The workflow waits here for the owner to read a fresh document. */
  held: boolean;
}

export interface Progress {
  confirmed_version: number | null;
  steps: StepState[];
  review: { agent: string; engine: string; run: Run | null } | null;
  /** Every document is up to date and nothing is running. */
  decidable: boolean;
  /** An earlier acceptance no longer covers the documents. */
  decision_expired: boolean;
}

export interface Review {
  passed: boolean;
  criteria: { title: string; passed: boolean; reason: string }[];
  missing: string[];
  fixes: string[];
  sha256: string;
  created_at: string;
}

export interface Decision {
  verdict: 'accepted' | 'rejected' | 'revise';
  note: string | null;
  created_at: string;
}

export interface StepDocument extends DocumentInfo {
  content: string;
  /** Persona name of the agent that wrote this version (CN-37), and its engine. */
  author: string;
  engine: string;
  review: Review | null;
  decision: Decision | null;
}

export interface StepSetting {
  /** Null for a step the owner just added; Studio names it when saving. */
  step: Step | null;
  kind: Kind;
  agent_id: string;
  /** The owner's name for the step; null uses the template's title. */
  title: string | null;
  /** Positions of earlier steps whose documents it reads; null reads them all. */
  inputs: number[] | null;
  /** Stop after this step until the owner presses Chạy. */
  pause: boolean;
  /** Sections the document must have besides the template's own. */
  sections: string[];
  /** Automatic fixes after the reviewer says no; null uses `default_fixes`. */
  max_fixes: number | null;
}

export interface StepTemplate {
  kind: Kind;
  title: string;
  sections: string[];
  choices: string | null;
}

export interface Workflow {
  intake_id: string | null;
  steps: StepSetting[];
  reviewer_id: string | null;
  catalog: StepTemplate[];
  /** The automatic fixes of a step that sets none (CN-26). */
  default_fixes: number;
  /** Nothing of the workflow is queued or running. */
  editable: boolean;
}

/** The team a case starts with when the owner picks none. */
export const DEFAULT_TEAM = 'tu-van';

/** Team names for lists and headers, without loading every team's agents. */
const TEAM_NAMES: Record<string, string> = {
  'tu-van': 'Tư vấn',
  marketing: 'Marketing',
  social: 'Social',
  'phan-mem': 'Phần mềm',
};

export const teamName = (team: string) => TEAM_NAMES[team] ?? team;

/** A team new cases can start with, and the agents it starts with (CN-50, CN-57). */
export interface TeamTemplate {
  id: string;
  name: string;
  description: string;
  /** Agent slots, in the order the team lists them. */
  slots: string[];
  /** The document steps a new case of this team starts with. */
  steps: Kind[];
  agents: TemplateAgent[];
}

/** One agent of the team new cases start with (CN-50). */
export interface TemplateAgent {
  slot: string;
  engine: string;
  model: string | null;
  persona: Persona;
  /** When the owner last changed it; null while it is Studio's built-in persona. */
  updated_at: string | null;
}

/** A document step of a saved workflow; the agent is named by its team slot. */
export interface TemplateStep {
  step: Step;
  slot: string;
  title?: string | null;
  inputs?: number[] | null;
  pause: boolean;
  sections: string[];
  max_fixes?: number | null;
}

/** A workflow saved from a case to start new cases with (CN-21). */
export interface WorkflowTemplate {
  id: string;
  name: string;
  steps: TemplateStep[];
  reviewer: string;
  /** The team of the case it was saved from; new cases of that team only. */
  team: string;
  created_at: string;
}

export interface LogPage {
  logs: { seq: number; stream: 'stdout' | 'stderr'; text: string }[];
  more: boolean;
}

export class ApiError extends Error {}

export type Api = ReturnType<typeof createApi>;

/** Sent on `window` with the saved case after a rename or (un)archive, so the
 * sidebar and the breadcrumbs show the change without another screen. */
export const CASE_CHANGED = 'studio:case-changed';

export function createApi(token: string, onUnauthorized: () => void) {
  async function request<T>(
    method: string,
    path: string,
    body?: unknown,
    key?: string,
  ): Promise<T> {
    const headers: Record<string, string> = { Authorization: `Bearer ${token}` };
    if (key) headers['Idempotency-Key'] = key;
    const isForm = body instanceof FormData;
    if (body !== undefined && !isForm) headers['Content-Type'] = 'application/json';

    let response: Response;
    try {
      response = await fetch(`/api${path}`, {
        method,
        headers,
        body: isForm ? body : body === undefined ? undefined : JSON.stringify(body),
      });
    } catch {
      throw new ApiError('Không kết nối được Studio. Kiểm tra máy chủ còn chạy không.');
    }
    if (response.status === 401) onUnauthorized();
    const text = await response.text();
    if (!response.ok) throw new ApiError(errorMessage(text));
    return (text ? JSON.parse(text) : undefined) as T;
  }

  const inCase = (id: string) => `/cases/${id}`;

  return {
    cases: (archived = false) =>
      request<CaseSummary[]>('GET', `/cases${archived ? '?archived=true' : ''}`),
    case: (id: string) => request<CaseSummary>('GET', inCase(id)),
    editCase: async (
      id: string,
      change: { name?: string; description?: string; archived?: boolean },
    ) => {
      const saved = await request<CaseSummary>('PATCH', inCase(id), change);
      window.dispatchEvent(new CustomEvent(CASE_CHANGED, { detail: saved }));
      return saved;
    },
    /** `name` is the case name typed again, as the confirmation. */
    deleteCase: (id: string, name: string) => request<void>('DELETE', inCase(id), { name }),
    /** `workflowTemplate` starts the case from a saved workflow instead of Studio's own. */
    createCase: (name: string, description: string, team: string, workflowTemplate?: string) =>
      request<Case>('POST', '/cases', {
        name,
        description,
        team,
        ...(workflowTemplate ? { workflow_template: workflowTemplate } : {}),
      }),

    teamTemplates: () => request<TeamTemplate[]>('GET', '/team-template'),
    editTeamTemplate: (
      team: string,
      slot: string,
      engine: string,
      model: string | null,
      persona: Persona,
    ) =>
      request<TemplateAgent>('PUT', `/team-template/${team}/${slot}`, { engine, model, persona }),
    /** Puts Studio's built-in persona back in this slot. */
    resetTeamTemplate: (team: string, slot: string) =>
      request<TemplateAgent>('DELETE', `/team-template/${team}/${slot}`),
    workflowTemplates: () => request<WorkflowTemplate[]>('GET', '/workflow-templates'),
    /** Saves the case's workflow as it is stored, not unsaved edits on screen. */
    saveWorkflowTemplate: (id: string, name: string) =>
      request<WorkflowTemplate>('POST', `${inCase(id)}/workflow/template`, { name }),
    deleteWorkflowTemplate: (template: string) =>
      request<void>('DELETE', `/workflow-templates/${template}`),
    templateLessons: () => request<TemplateLesson[]>('GET', '/team-template/lessons'),
    deleteTemplateLesson: (lesson: string) =>
      request<void>('DELETE', `/team-template/lessons/${lesson}`),

    agents: (id: string) => request<Agent[]>('GET', `${inCase(id)}/agents`),
    agentVersions: (id: string, agent: string) =>
      request<Agent[]>('GET', `${inCase(id)}/agents/${agent}/versions`),
    editAgent: (
      id: string,
      agent: string,
      version: number,
      engine: string,
      model: string | null,
      persona: Persona,
    ) =>
      request<Agent>('PUT', `${inCase(id)}/agents/${agent}`, { version, engine, model, persona }),
    restoreAgent: (id: string, agent: string, version: number, restored: number) =>
      request<Agent>('POST', `${inCase(id)}/agents/${agent}/restore`, {
        version,
        restore_version: restored,
      }),
    engines: () => request<string[]>('GET', '/engines'),
    /** Registered engines with the models the owner can pick for each. */
    models: () => request<EngineModels[]>('GET', '/models'),
    system: () => request<SystemInfo>('GET', '/system'),
    editSystem: (agentCtl: string, timeoutSeconds: number) =>
      request<SystemInfo>('PUT', '/system', {
        agent_ctl: agentCtl,
        timeout_seconds: timeoutSeconds,
      }),
    /** Signs every other browser out and returns this browser's new session. */
    changePassword: (current: string | null, password: string) =>
      request<Session>('PUT', '/auth/password', { current, password }),
    logout: () => request<void>('POST', '/auth/logout'),
    /** Claude/Codex: one short test question. Antigravity: only its login status. */
    checkEngine: (engine: string) => request<EngineCheck>('POST', `/engines/${engine}/check`),

    conversation: (id: string) => request<Conversation>('GET', `${inCase(id)}/conversation`),
    sendMessage: (id: string, text: string, attachments: string[], key: string) =>
      request<Run>('POST', `${inCase(id)}/messages`, { text, attachments }, key),
    stopRun: (id: string, run: string) => request<Run>('POST', `${inCase(id)}/runs/${run}/cancel`),
    // One retry per failed run, so the run id is a natural idempotency key.
    retryRun: (id: string, run: string) =>
      request<Run>('POST', `${inCase(id)}/runs/${run}/resume`, undefined, `retry:${run}`),

    upload: (id: string, files: File[]) => {
      const form = new FormData();
      for (const file of files) form.append('files', file);
      return request<Attachment[]>('POST', `${inCase(id)}/inputs`, form);
    },
    inputs: (id: string) => request<Input[]>('GET', `${inCase(id)}/inputs`),
    attachFolder: (id: string, path: string) =>
      request<Input>('POST', `${inCase(id)}/inputs/folders`, { path }),
    /** `file` is required inside an attached folder and absent for an uploaded file. */
    previewInput: (id: string, input: string, file?: string) =>
      request<{ text: string }>(
        'GET',
        `${inCase(id)}/inputs/${input}/preview${file ? `?file=${encodeURIComponent(file)}` : ''}`,
      ),
    removeInput: (id: string, input: string) =>
      request<void>('DELETE', `${inCase(id)}/inputs/${input}`),

    requirements: (id: string) => request<Requirement[]>('GET', `${inCase(id)}/requirements`),
    editRequirement: (id: string, baseVersion: number, content: string) =>
      request<void>('POST', `${inCase(id)}/requirements`, { base_version: baseVersion, content }),
    confirmRequirement: (id: string, version: number) =>
      request<void>('POST', `${inCase(id)}/requirements/${version}/confirm`),

    progress: (id: string) => request<Progress>('GET', `${inCase(id)}/progress`),
    runs: (id: string) => request<Run[]>('GET', `${inCase(id)}/runs`),
    workflow: (id: string) => request<Workflow>('GET', `${inCase(id)}/workflow`),
    editWorkflow: (id: string, steps: StepSetting[], reviewerId: string) =>
      request<Workflow>('PUT', `${inCase(id)}/workflow`, { steps, reviewer_id: reviewerId }),
    /** Runs from `from`, or from the first step that is not done; later steps follow. */
    runWorkflow: (id: string, from: Step | null, key: string) =>
      request<Run>('POST', `${inCase(id)}/workflow/run`, { from }, key),
    revise: (id: string, step: Step, note: string, key: string) =>
      request<Run>('POST', `${inCase(id)}/workflow/revise`, { step, note }, key),
    decide: (id: string, accept: boolean) =>
      request<void>('POST', `${inCase(id)}/workflow/decision`, { accept }),
    documents: (id: string, step: Step) =>
      request<StepDocument[]>('GET', `${inCase(id)}/documents/${step}`),
    lessons: (id: string) => request<CaseLessons>('GET', `${inCase(id)}/lessons`),
    /** Asks the agent to draw lessons from the documents the owner accepted. */
    proposeLessons: (id: string, agent: string, key: string) =>
      request<Run>('POST', `${inCase(id)}/lessons/propose`, { agent_id: agent }, key),
    /** `text` is the owner's wording when approving. */
    decideLesson: (id: string, lesson: string, action: LessonAction, text?: string) =>
      request<Lesson>('PUT', `${inCase(id)}/lessons/${lesson}`, {
        action,
        ...(text === undefined ? {} : { text }),
      }),
    deleteLesson: (id: string, lesson: string) =>
      request<void>('DELETE', `${inCase(id)}/lessons/${lesson}`),
    runLogs: (id: string, run: string, after: number) =>
      request<LogPage>('GET', `${inCase(id)}/runs/${run}/logs?after=${after}`),
  };
}

function errorMessage(body: string): string {
  try {
    const { message } = JSON.parse(body) as { message?: string };
    if (message) return message;
  } catch {
    // The access checks answer in plain text.
  }
  return body || 'Studio không xử lý được yêu cầu.';
}

/** Sign-in calls, made before Studio has a session for this browser. */
export const auth = {
  state: () => plain<AuthState>('GET', '/auth'),
  login: (password: string) => plain<Session>('POST', '/auth/login', { password }),
  setup: (setupCode: string, password: string) =>
    plain<Session>('POST', '/auth/setup', { setup_code: setupCode, password }),
};

async function plain<T>(method: string, path: string, body?: unknown): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`/api${path}`, {
      method,
      headers: body === undefined ? {} : { 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new ApiError('Không kết nối được Studio. Kiểm tra máy chủ còn chạy không.');
  }
  const text = await response.text();
  if (!response.ok) throw new ApiError(errorMessage(text));
  return JSON.parse(text) as T;
}

export function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
