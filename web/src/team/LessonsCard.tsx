import { useState } from 'react';

import { messageOf, type Agent, type CaseLessons, type Lesson, type LessonAction } from '../api.ts';
import { useApi } from '../context.ts';
import { formatTime } from '../format.ts';
import { Icon } from '../Icon.tsx';
import { STOPPED } from '../progress/status.ts';
import { isPending } from '../useLive.ts';

interface Props {
  caseId: string;
  agent: Agent;
  data: CaseLessons | undefined;
  reload: () => Promise<void>;
}

/** What an agent learnt from accepted documents (CN-51): proposed, in use, set aside. */
export function LessonsCard({ caseId, agent, data, reload }: Props) {
  const api = useApi();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');

  const learner = data?.agents.find((item) => item.agent_id === agent.id);
  const lessons = data?.lessons.filter((lesson) => lesson.agent_id === agent.id) ?? [];
  const proposed = lessons.filter((lesson) => lesson.status === 'proposed');
  const approved = lessons.filter((lesson) => lesson.status === 'approved');
  const aside = lessons.filter(
    (lesson) => lesson.status === 'rejected' || lesson.status === 'revoked',
  );
  const run = learner?.run ?? null;
  const learning = isPending(run);
  const documents = learner?.documents ?? [];

  async function act(action: () => Promise<unknown>, done: string) {
    setBusy(true);
    setError('');
    setNotice('');
    try {
      await action();
      await reload();
      setNotice(done);
    } catch (reason) {
      setError(messageOf(reason));
    }
    setBusy(false);
  }

  const decide = (lesson: Lesson, action: LessonAction, done: string, text?: string) =>
    act(() => api.decideLesson(caseId, lesson.id, action, text), done);

  return (
    <section className="card lessons">
      <div className="card-h">
        <h2>
          <Icon name="star" />
          Bài học
        </h2>
        <span className="hint">Chỉ bài đã duyệt được nạp, và chỉ cho {agent.persona.name}</span>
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
      {!data && <p className="muted">Đang tải bài học…</p>}
      {data && (
        <>
          <p className="muted">
            {documents.length > 0
              ? `Học từ tài liệu bạn đã chấp nhận: ${documents.map((title) => `«${title}»`).join(', ')}.`
              : 'Chưa có tài liệu nào của agent này được bạn chấp nhận. Sau khi bạn chấp nhận bộ tài liệu ở thẻ Tài liệu, agent viết tài liệu đó mới rút được bài học.'}
          </p>
          <div className="btn-row">
            <button
              type="button"
              className="btn primary"
              disabled={busy || learning || documents.length === 0}
              onClick={() =>
                void act(
                  () => api.proposeLessons(caseId, agent.id, crypto.randomUUID()),
                  'Đã gửi yêu cầu. Agent đọc lại tài liệu và nhận xét rồi đề xuất bài học.',
                )
              }
            >
              <Icon name={learning ? 'loader' : 'star'} spin={learning} />
              {learning ? 'Đang rút bài học…' : 'Rút bài học'}
            </button>
            {run && !learning && (
              <span className="hint">
                {run.status === 'succeeded'
                  ? `Lần rút gần nhất: ${formatTime(run.finished_at ?? run.queued_at)}`
                  : `Lần rút gần nhất không xong. ${STOPPED[run.status] ?? ''} ${run.problem ?? ''}`}
              </span>
            )}
          </div>

          {lessons.length === 0 && <p className="empty">Chưa có bài học nào.</p>}

          {proposed.length > 0 && (
            <>
              <h3 className="lessons-h">
                Chờ bạn duyệt <span className="badge t-wait">{proposed.length}</span>
              </h3>
              <ul className="lesson-list">
                {proposed.map((lesson) => (
                  <ProposedLesson
                    key={lesson.id}
                    lesson={lesson}
                    busy={busy}
                    onApprove={(text) =>
                      void decide(lesson, 'approve', 'Đã duyệt. Áp dụng từ lượt chạy sau.', text)
                    }
                    onReject={() => void decide(lesson, 'reject', 'Đã từ chối bài học.')}
                  />
                ))}
              </ul>
            </>
          )}

          {approved.length > 0 && (
            <>
              <h3 className="lessons-h">
                Đang dùng <span className="badge t-ok">{approved.length}</span>
              </h3>
              <ul className="lesson-list">
                {approved.map((lesson) => (
                  <li key={lesson.id} className="lesson">
                    <p>{lesson.text}</p>
                    <Meta lesson={lesson} />
                    <div className="btn-row">
                      {!lesson.in_template && !lesson.from_template && (
                        <button
                          type="button"
                          className="btn small"
                          disabled={busy}
                          onClick={() =>
                            void decide(
                              lesson,
                              'template',
                              'Đã chép vào Mẫu đội. Hồ sơ mới sẽ có sẵn bài học này.',
                            )
                          }
                        >
                          <Icon name="copy" small />
                          Chép vào Mẫu đội
                        </button>
                      )}
                      <button
                        type="button"
                        className="btn small"
                        disabled={busy}
                        onClick={() =>
                          void decide(
                            lesson,
                            'revoke',
                            'Đã thu hồi. Lượt chạy sau không nạp bài này.',
                          )
                        }
                      >
                        <Icon name="rotate" small />
                        Thu hồi
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            </>
          )}

          {aside.length > 0 && (
            <details className="lessons-aside">
              <summary>Đã thu hồi hoặc từ chối ({aside.length})</summary>
              <ul className="lesson-list">
                {aside.map((lesson) => (
                  <li key={lesson.id} className="lesson">
                    <p>{lesson.text}</p>
                    <Meta lesson={lesson} />
                    <div className="btn-row">
                      <button
                        type="button"
                        className="btn small"
                        disabled={busy}
                        onClick={() =>
                          void decide(lesson, 'approve', 'Đã duyệt lại. Áp dụng từ lượt chạy sau.')
                        }
                      >
                        <Icon name="check" small />
                        Duyệt lại
                      </button>
                      <button
                        type="button"
                        className="btn small"
                        disabled={busy}
                        onClick={() => {
                          if (!window.confirm('Xóa hẳn bài học này?')) return;
                          void act(() => api.deleteLesson(caseId, lesson.id), 'Đã xóa bài học.');
                        }}
                      >
                        <Icon name="trash" small />
                        Xóa
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            </details>
          )}
        </>
      )}
    </section>
  );
}

const STATUS_LABEL: Record<Lesson['status'], string> = {
  proposed: 'Chờ duyệt',
  approved: 'Đang dùng',
  rejected: 'Đã từ chối',
  revoked: 'Đã thu hồi',
};

function Meta({ lesson }: { lesson: Lesson }) {
  return (
    <p className="hint lesson-meta">
      {lesson.status !== 'approved' && lesson.status !== 'proposed' && (
        <span className="badge t-muted">{STATUS_LABEL[lesson.status]}</span>
      )}
      {lesson.from_template && <span className="badge t-info">Từ Mẫu đội</span>}
      {lesson.in_template && <span className="badge t-info">Đã có trong Mẫu đội</span>}
      {lesson.reason && !lesson.from_template && <span>Vì sao: {lesson.reason}</span>}
      <span>{formatTime(lesson.decided_at ?? lesson.created_at)}</span>
    </p>
  );
}

interface ProposedProps {
  lesson: Lesson;
  busy: boolean;
  onApprove: (text: string | undefined) => void;
  onReject: () => void;
}

/** A proposal the owner may reword before approving. */
function ProposedLesson({ lesson, busy, onApprove, onReject }: ProposedProps) {
  const [text, setText] = useState(lesson.text);
  const edited = text.trim() !== lesson.text;
  return (
    <li className="lesson">
      <label className="visually-hidden" htmlFor={`lesson-${lesson.id}`}>
        Nội dung bài học
      </label>
      <textarea
        id={`lesson-${lesson.id}`}
        rows={2}
        maxLength={300}
        value={text}
        onChange={(event) => setText(event.target.value)}
      />
      <Meta lesson={lesson} />
      <div className="btn-row">
        <button
          type="button"
          className="btn small primary"
          disabled={busy || !text.trim()}
          onClick={() => onApprove(edited ? text : undefined)}
        >
          <Icon name="check" small />
          {edited ? 'Duyệt bản đã sửa' : 'Duyệt'}
        </button>
        <button type="button" className="btn small" disabled={busy} onClick={onReject}>
          <Icon name="x" small />
          Từ chối
        </button>
      </div>
    </li>
  );
}
