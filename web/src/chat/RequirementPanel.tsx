import { useState } from 'react';

import { messageOf, type Requirement } from '../api.ts';
import { caseHref } from '../CaseHeader.tsx';
import { useApi } from '../context.ts';
import { diffItems, isEmptyDiff } from '../diff.ts';
import { formatTime } from '../format.ts';
import { Icon } from '../Icon.tsx';
import { Markdown, withCodes } from '../Markdown.tsx';
import { ItemChanges } from './ItemChanges.tsx';
import { RequirementEditor } from './RequirementEditor.tsx';
import { isSection, splitSections } from './sections.ts';
import { VersionCompare } from './VersionCompare.tsx';

type Mode = 'read' | 'edit' | 'compare';

interface Props {
  caseId: string;
  requirement: Requirement | null;
  /** Every version, oldest first; the chat screen loads them once for the panel and the chat. */
  versions: Requirement[];
  confirmedVersion: number | null;
  locked: boolean;
  onAnswer: (question: string) => void;
  onChanged: () => Promise<void>;
}

export function RequirementPanel(props: Props) {
  const { caseId, requirement, versions, confirmedVersion, locked, onAnswer, onChanged } = props;
  const api = useApi();
  const [mode, setMode] = useState<Mode>('read');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  if (!requirement) {
    return (
      <>
        <div className="pane-head">
          <b>Bản tóm tắt yêu cầu</b>
        </div>
        <div className="pane-body">
          <div className="empty">
            <Icon name="file" />
            <h3>Chưa có bản yêu cầu</h3>
            <p>
              Sau câu trả lời đầu tiên, Người tiếp nhận ghi yêu cầu của bạn ở đây, mỗi yêu cầu một
              mã <span className="yc">YC-1</span>, <span className="yc">YC-2</span>…
            </p>
          </div>
        </div>
      </>
    );
  }

  const confirmed = versions.find((version) => version.version === confirmedVersion);
  const changes =
    confirmed && confirmed.version !== requirement.version
      ? diffItems(confirmed.items, requirement.items)
      : null;
  const fresh = new Set([
    ...(changes?.added.map((item) => item.code) ?? []),
    ...(changes?.changed.map((item) => item.code) ?? []),
  ]);

  async function confirm(version: number) {
    setBusy(true);
    setError('');
    try {
      await api.confirmRequirement(caseId, version);
    } catch (reason) {
      setError(messageOf(reason));
    }
    await onChanged();
    setBusy(false);
  }

  const items = (
    <ul className="yc-list">
      {requirement.items.map((item) => (
        <li key={item.code} className={fresh.has(item.code) ? 'yc-item is-new' : 'yc-item'}>
          <span className="yc-id">{item.code}</span>
          <span>
            {withCodes(item.text)}
            {fresh.has(item.code) && <span className="badge t-wait">mới / đổi</span>}
          </span>
        </li>
      ))}
    </ul>
  );

  const questions =
    requirement.open_questions.length > 0 ? (
      requirement.open_questions.map((question) => (
        <div className="oq" key={question}>
          <span>{withCodes(question)}</span>
          <button type="button" className="btn small" onClick={() => onAnswer(question)}>
            Trả lời
          </button>
        </div>
      ))
    ) : (
      <p className="muted">Không còn câu hỏi mở.</p>
    );

  return (
    <>
      <div className="pane-head">
        <div>
          <b>Bản tóm tắt yêu cầu v{requirement.version}</b>
          <small className="hint">
            {requirement.author === 'owner' ? 'Bạn sửa' : 'Người tiếp nhận ghi'} lúc{' '}
            {formatTime(requirement.created_at)}
          </small>
        </div>
        {requirement.confirmed_at ? (
          <span className="badge t-ok">
            <Icon name="check" small />
            Đã xác nhận
          </span>
        ) : (
          <span className="badge t-wait">
            <Icon name="bell" small />
            Chưa xác nhận
          </span>
        )}
      </div>

      <div className="pane-body">
        {error && (
          <p className="alert error" role="alert">
            {error}
          </p>
        )}
        {mode === 'edit' && (
          <RequirementEditor
            caseId={caseId}
            start={requirement}
            locked={locked}
            onDone={async () => {
              await onChanged();
              setMode('read');
            }}
            onCancel={() => setMode('read')}
          />
        )}
        {mode === 'compare' && <VersionCompare versions={versions} />}
        {mode === 'read' && (
          <>
            {confirmedVersion !== null && confirmedVersion !== requirement.version && (
              <div className="alert warn">
                <b>Khác bản đã xác nhận v{confirmedVersion}.</b> Các bước sau vẫn dùng v
                {confirmedVersion} cho tới khi bạn xác nhận bản mới.
                {changes &&
                  (isEmptyDiff(changes) ? (
                    <p>Danh sách YC không đổi; phần khác của văn bản đã đổi.</p>
                  ) : (
                    <ItemChanges changes={changes} />
                  ))}
              </div>
            )}
            {splitSections(requirement.content)
              .filter((section) => section.body.trim() || isSection(section.title, 'Câu hỏi mở'))
              .map((section, index) => (
                <section className="req-sec" key={`${index}-${section.title}`}>
                  {section.title && <h3>{section.title}</h3>}
                  {isSection(section.title, 'Danh sách yêu cầu') && requirement.items.length > 0 ? (
                    items
                  ) : isSection(section.title, 'Câu hỏi mở') ? (
                    questions
                  ) : (
                    <Markdown text={section.body} />
                  )}
                </section>
              ))}
          </>
        )}
      </div>

      {mode !== 'edit' && (
        <div className="pane-foot">
          <button
            type="button"
            className="btn small"
            disabled={locked}
            onClick={() => setMode('edit')}
          >
            <Icon name="pencil" small />
            Sửa tay
          </button>
          <button
            type="button"
            className="btn small"
            disabled={versions.length < 2}
            onClick={() => setMode(mode === 'compare' ? 'read' : 'compare')}
          >
            <Icon name="diff" small />
            {mode === 'compare' ? 'Đóng so sánh' : 'So sánh phiên bản'}
          </button>
          <span className="spacer" />
          {!requirement.confirmed_at && mode === 'read' && (
            <button
              type="button"
              className="btn primary"
              disabled={locked || busy || requirement.items.length === 0}
              onClick={() => confirm(requirement.version)}
            >
              <Icon name="check" small />
              Xác nhận v{requirement.version}
            </button>
          )}
          {requirement.confirmed_at && mode === 'read' && (
            <>
              <span className="hint">
                <Icon name="lock" small />
                Đang dùng làm đầu vào
              </span>
              <a className="btn primary small" href={caseHref(caseId, 'progress')}>
                Sang bước phân tích →
              </a>
            </>
          )}
        </div>
      )}
    </>
  );
}
