import { useEffect, useRef, useState } from 'react';

import { messageOf, type Agent, type Requirement } from '../api.ts';
import { CaseHeader } from '../CaseHeader.tsx';
import { useApi } from '../context.ts';
import { Icon } from '../Icon.tsx';
import { Composer } from './Composer.tsx';
import { Avatar, MessageList } from './MessageList.tsx';
import { RequirementPanel } from './RequirementPanel.tsx';
import { TurnStatus } from './TurnStatus.tsx';
import { isPending } from '../useLive.ts';
import { useConversation } from './useConversation.ts';

type Pane = 'chat' | 'requirement';

export function ChatScreen({ caseId }: { caseId: string }) {
  const api = useApi();
  const { conversation, error, reload } = useConversation(caseId);
  const [intake, setIntake] = useState<Agent>();
  const [versions, setVersions] = useState<Requirement[]>([]);
  const [detailsError, setDetailsError] = useState('');
  const [draft, setDraft] = useState('');
  const [pane, setPane] = useState<Pane>('chat');
  const input = useRef<HTMLTextAreaElement>(null);
  const bottom = useRef<HTMLDivElement>(null);

  useEffect(() => {
    api.agents(caseId).then(
      (agents) => setIntake(agents.find((agent) => agent.slot === 'intake')),
      (reason) => setDetailsError(messageOf(reason)),
    );
  }, [api, caseId]);

  const requirement = conversation?.requirement ?? null;
  // A new version or a confirmation changes both the panel and the events in the chat.
  const versionKey = `${requirement?.version}-${conversation?.confirmed_version}`;
  useEffect(() => {
    api.requirements(caseId).then(setVersions, (reason) => setDetailsError(messageOf(reason)));
  }, [api, caseId, versionKey]);

  const messageCount = conversation?.messages.length ?? 0;
  const turnStatus = conversation?.turn?.status;
  useEffect(() => {
    bottom.current?.scrollIntoView({ block: 'nearest' });
  }, [messageCount, turnStatus, pane, versions.length]);

  function answer(question: string) {
    setDraft((current) => `${current ? `${current}\n` : ''}Về câu hỏi “${question}”: `);
    setPane('chat');
    requestAnimationFrame(() => input.current?.focus());
  }

  const turn = conversation?.turn ?? null;
  const pending = isPending(turn);
  const turnView = turn && <TurnStatus caseId={caseId} turn={turn} onChanged={reload} />;

  return (
    <div className="chat-screen">
      <CaseHeader caseId={caseId} current="chat" />
      {(error || detailsError) && (
        <p className="alert error" role="alert">
          {error || detailsError}
        </p>
      )}

      <div className="split-tabs" role="tablist" aria-label="Chọn khung">
        <button
          type="button"
          role="tab"
          aria-selected={pane === 'chat'}
          onClick={() => setPane('chat')}
        >
          <Icon name="msg" />
          Hội thoại
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={pane === 'requirement'}
          onClick={() => setPane('requirement')}
        >
          <Icon name="file" />
          Bản yêu cầu{requirement ? ` v${requirement.version}` : ''}
        </button>
      </div>

      <div className="split" data-show={pane}>
        <section className="pane chat-pane" aria-label="Hội thoại">
          <div className="pane-head">
            <div className="who-head">
              <Avatar mine={false} />
              <div>
                <b>Người tiếp nhận</b>
                {intake && (
                  <small className="hint">
                    Persona v{intake.version} · engine {intake.engine}
                    {intake.model && ` · model ${intake.model}`}
                  </small>
                )}
              </div>
            </div>
            {turn?.status === 'queued' && (
              <span className="badge t-muted">
                <Icon name="clock" small />
                Đang có lượt chạy khác, tin của bạn đang chờ tới lượt
              </span>
            )}
          </div>
          <div className="pane-body">
            {conversation ? (
              <MessageList
                messages={conversation.messages}
                versions={versions}
                typing={pending ? turnView : undefined}
              />
            ) : (
              <p className="muted">Đang tải hội thoại…</p>
            )}
            {!pending && turnView}
            <div ref={bottom} />
          </div>
          <Composer
            caseId={caseId}
            draft={draft}
            onDraftChange={setDraft}
            inputRef={input}
            locked={!conversation || pending}
            onSent={reload}
          />
        </section>

        <section className="pane requirement-pane" aria-label="Bản tóm tắt yêu cầu">
          <RequirementPanel
            caseId={caseId}
            requirement={requirement}
            versions={versions}
            confirmedVersion={conversation?.confirmed_version ?? null}
            locked={pending}
            onAnswer={answer}
            onChanged={reload}
          />
        </section>
      </div>
    </div>
  );
}
