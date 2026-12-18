import type { ReactNode } from 'react';

import type { Agent, Progress, Run, StepState, StepStatus, Workflow } from '../api.ts';
import { caseHref } from '../CaseHeader.tsx';
import { Icon, type IconName } from '../Icon.tsx';
import { isPending } from '../useLive.ts';
import { allSteps, nextAction } from './action.ts';
import {
  decisionBadge,
  reviewBadge,
  STATUS,
  STATUS_ICON,
  TONE_CLASS,
  type Badge,
} from './status.ts';

interface Props {
  caseId: string;
  progress: Progress;
  workflow: Workflow | undefined;
  agents: Agent[];
  /** The owner may start work: nothing is running and the requirement is confirmed. */
  canStart: boolean;
  busy: boolean;
  onRun: (from: StepState['step'] | null) => void;
  onStop: (run: string) => void;
}

/** The whole path of a case as a vertical stepper, including the parts the owner does. */
export function StepList(props: Props) {
  const { caseId, progress, workflow, agents } = props;
  const confirmed = progress.confirmed_version;
  const agentOf = (id: string | null | undefined) => agents.find((agent) => agent.id === id);
  const intake = agentOf(workflow?.intake_id);
  const reviewer = agentOf(workflow?.reviewer_id);
  const decision = decisionState(progress);
  const review = reviewBadge(progress);
  const reviewRun = progress.review?.run;
  const docs = caseHref(caseId, 'documents');
  // With no writing step the case is done once the owner confirms: nothing to review or decide.
  const writes = progress.steps.length > 0;
  let number = 0;

  return (
    <ol className="run-steps">
      <FlowStep
        number={++number}
        title="Trao đổi với Người tiếp nhận"
        tone={confirmed === null ? 'run' : 'ok'}
        icon={confirmed === null ? 'msg' : 'check'}
        badge={
          confirmed === null
            ? { label: 'Đang trao đổi', tone: 'run' }
            : { label: 'Xong', tone: 'ok' }
        }
        badgeIcon={confirmed === null ? 'msg' : 'check'}
        who={intake ? agentLine(intake) : 'Người tiếp nhận'}
      />
      <FlowStep
        number={++number}
        star
        title="Bạn xác nhận yêu cầu"
        tone={confirmed === null ? 'wait' : 'ok'}
        icon={confirmed === null ? 'bell' : 'check'}
        focus={confirmed === null}
        badge={
          confirmed === null
            ? { label: 'Chờ bạn', tone: 'wait' }
            : { label: `Đã xác nhận v${confirmed}`, tone: 'ok' }
        }
        badgeIcon={confirmed === null ? 'bell' : 'check'}
        who="Bạn"
      >
        {confirmed === null && (
          <a className="btn sm primary" href={caseHref(caseId, 'chat')}>
            <Icon name="msg" />
            Tới trò chuyện
          </a>
        )}
      </FlowStep>
      {progress.steps.map((step) => {
        const setting = workflow?.steps.find((item) => item.step === step.step);
        const agent = agentOf(setting?.agent_id);
        return (
          <FlowStep
            key={step.step}
            number={++number}
            star={setting?.pause}
            title={step.title}
            tone={toneOf(step.status)}
            icon={
              STATUS_ICON[step.status] === 'circle' && setting?.pause
                ? 'star'
                : STATUS_ICON[step.status]
            }
            focus={FOCUS.has(step.status)}
            badge={STATUS[step.status]}
            badgeIcon={STATUS_ICON[step.status]}
            who={agent ? agentLine(agent) : `${step.agent} · ${step.engine}`}
            explain={EXPLAIN[step.status]}
            review={<StepReview step={step} />}
          >
            {stepActions(props, step, `${docs}?doc=${step.step}`)}
          </FlowStep>
        );
      })}
      {writes && progress.review && (
        <FlowStep
          number={++number}
          title="Reviewer chấm tài liệu"
          tone={review.tone === 'off' ? 'warn' : review.tone}
          icon={isPending(reviewRun) ? 'loader' : review.tone === 'ok' ? 'check' : 'shield'}
          focus={isPending(reviewRun)}
          badge={review}
          badgeIcon={isPending(reviewRun) ? 'loader' : review.tone === 'off' ? 'x' : 'shield'}
          who={
            reviewer ? agentLine(reviewer) : `${progress.review.agent} · ${progress.review.engine}`
          }
        >
          {isPending(reviewRun) && reviewRun ? (
            <StopButton run={reviewRun} busy={props.busy} onStop={props.onStop} />
          ) : (
            labelOf(progress) === 'Cho Reviewer chấm' && (
              <button
                type="button"
                className="btn sm primary"
                disabled={!props.canStart}
                onClick={() => props.onRun(null)}
              >
                <Icon name="shield" />
                Cho Reviewer chấm
              </button>
            )
          )}
        </FlowStep>
      )}
      {writes && (
        <FlowStep
          number={++number}
          star
          title="Bạn quyết định"
          tone={decision.tone === 'off' ? 'warn' : decision.tone}
          icon={decision.icon}
          focus={decision.tone === 'wait'}
          badge={decision}
          badgeIcon={decision.icon}
          who="Bạn"
        >
          {progress.decidable && !allSteps(progress, 'accepted') && (
            <a className="btn sm primary" href={docs}>
              <Icon name="file" />
              Quyết định
            </a>
          )}
        </FlowStep>
      )}
    </ol>
  );
}

const FOCUS: ReadonlySet<StepStatus> = new Set([
  'running',
  'needs_user',
  'paused_quota',
  'interrupted',
  'changes_requested',
]);

const EXPLAIN: Partial<Record<StepStatus, string>> = {
  paused_quota:
    'Engine báo hết hạn mức. Kết quả các bước trước giữ nguyên. Bấm Chạy tiếp khi có lại hạn mức.',
  interrupted:
    'Lượt này đang chạy thì máy chủ tắt. Đã dọn tiến trình sót; bấm Chạy tiếp để làm lại bước này.',
  stale: 'Bản yêu cầu đã đổi sau khi bước này làm xong. Kết quả cũ vẫn đọc được nhưng cần làm lại.',
  needs_user: 'Reviewer vẫn chưa đạt sau các lần tự sửa. Bạn xem tài liệu rồi quyết định.',
};

function labelOf(progress: Progress): string | undefined {
  const action = nextAction(progress);
  return action.kind === 'run' ? action.label : undefined;
}

function toneOf(status: StepStatus): Badge['tone'] {
  const tone = STATUS[status].tone;
  return tone === 'off' ? 'warn' : tone;
}

function agentLine(agent: Agent): string {
  const model = agent.model ? ` · ${agent.model}` : '';
  return `${agent.persona.name} · persona v${agent.version} · ${agent.engine}${model}`;
}

const DECISION_ICON: Record<Badge['tone'], IconName> = {
  ok: 'check',
  off: 'x',
  wait: 'bell',
  '': 'star',
  run: 'star',
  info: 'star',
  warn: 'star',
};

function decisionState(progress: Progress): Badge & { icon: IconName } {
  const badge = decisionBadge(progress);
  return { ...badge, icon: DECISION_ICON[badge.tone] };
}

interface FlowStepProps {
  number: number;
  title: string;
  star?: boolean;
  tone: Badge['tone'];
  icon: IconName;
  focus?: boolean;
  badge: Badge;
  badgeIcon: IconName;
  who: string;
  explain?: string;
  review?: ReactNode;
  children?: ReactNode;
}

function FlowStep(props: FlowStepProps) {
  const spin = props.icon === 'loader';
  return (
    <li className={`run-step s-${props.tone || 'idle'}${props.focus ? ' is-focus' : ''}`}>
      <span className="run-step-ic" aria-hidden="true">
        <Icon name={props.icon} spin={spin} />
      </span>
      <div className="run-step-body">
        <div className="run-step-top">
          <h3>
            {props.star && (
              <span className="star" aria-label="Điểm dừng chờ bạn">
                ★
              </span>
            )}
            {props.number}. {props.title}
          </h3>
          <span className={`badge ${TONE_CLASS[props.badge.tone]}`}>
            <Icon name={props.badgeIcon} spin={props.badgeIcon === 'loader'} />
            {props.badge.label}
          </span>
        </div>
        <div className="run-step-meta">
          <span>
            <Icon name={props.who === 'Bạn' ? 'users' : 'bot'} small /> {props.who}
          </span>
        </div>
        {props.explain && <p className="hint run-step-explain">{props.explain}</p>}
        {props.review}
        {hasContent(props.children) && (
          <div className="run-step-actions btn-row">{props.children}</div>
        )}
      </div>
    </li>
  );
}

function hasContent(node: ReactNode): boolean {
  if (Array.isArray(node)) return node.some(hasContent);
  return node !== undefined && node !== null && node !== false && node !== '';
}

function StepReview({ step }: { step: StepState }) {
  const badges: { badge: Badge; icon: IconName }[] = [];
  if (step.report_passed === true) {
    badges.push({ badge: { label: 'Reviewer: Đạt', tone: 'ok' }, icon: 'shield' });
  } else if (step.report_passed === false) {
    badges.push({ badge: { label: 'Reviewer: Chưa đạt', tone: 'off' }, icon: 'x' });
  } else if (step.status === 'unreviewed') {
    badges.push({ badge: { label: 'Chưa nghiệm thu', tone: 'warn' }, icon: 'alert' });
  }
  if (step.document) {
    badges.push({ badge: { label: `Tài liệu v${step.document.version}`, tone: '' }, icon: 'file' });
  }
  if (badges.length === 0) return null;
  return (
    <div className="run-step-review">
      {badges.map(({ badge, icon }) => (
        <span key={badge.label} className={`badge ${TONE_CLASS[badge.tone]}`}>
          <Icon name={icon} />
          {badge.label}
        </span>
      ))}
    </div>
  );
}

function StopButton({
  run,
  busy,
  onStop,
}: {
  run: Run;
  busy: boolean;
  onStop: (run: string) => void;
}) {
  if (run.status === 'cancel_requested') {
    return (
      <button type="button" className="btn sm" disabled>
        <Icon name="loader" spin />
        Đang dừng, chờ tiến trình con thoát…
      </button>
    );
  }
  return (
    <button type="button" className="btn sm danger" disabled={busy} onClick={() => onStop(run.id)}>
      <Icon name="square" />
      {run.status === 'queued' ? 'Bỏ khỏi hàng đợi' : 'Dừng'}
    </button>
  );
}

const RESUMABLE: ReadonlySet<StepStatus> = new Set(['paused_quota', 'interrupted', 'cancelled']);
const RERUNNABLE: ReadonlySet<StepStatus> = new Set([
  'passed',
  'stale',
  'done',
  'unreviewed',
  'accepted',
  'rejected',
]);

function stepActions(props: Props, step: StepState, docs: string): ReactNode[] {
  const { canStart } = props;
  if (isPending(step.run) && step.run) {
    return [<StopButton key="stop" run={step.run} busy={props.busy} onStop={props.onStop} />];
  }
  const actions: ReactNode[] = [];
  if (RESUMABLE.has(step.status)) {
    actions.push(
      <button
        key="resume"
        type="button"
        className="btn sm primary"
        disabled={!canStart}
        onClick={() => props.onRun(null)}
      >
        <Icon name="play" />
        Chạy tiếp
      </button>,
    );
  }
  if (step.status === 'needs_user' || step.status === 'changes_requested') {
    actions.push(
      <a key="decide" className="btn sm primary" href={docs}>
        <Icon name="file" />
        Xem và quyết định
      </a>,
    );
  } else if (step.document) {
    actions.push(
      <a key="read" className="btn sm" href={docs}>
        <Icon name="eye" />
        Đọc tài liệu
      </a>,
    );
  }
  if (RERUNNABLE.has(step.status) || step.status === 'needs_user') {
    actions.push(
      <button
        key="rerun"
        type="button"
        className={step.status === 'stale' ? 'btn sm primary' : 'btn sm'}
        disabled={!canStart}
        onClick={() => props.onRun(step.step)}
      >
        <Icon name="rotate" />
        Chạy lại từ bước này
      </button>,
    );
  }
  return actions;
}
