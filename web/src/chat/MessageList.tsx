import type { ReactNode } from 'react';

import type { Message, Requirement } from '../api.ts';
import { formatTime } from '../format.ts';
import { Icon } from '../Icon.tsx';
import { Markdown, withCodes } from '../Markdown.tsx';
import { timeline } from './sections.ts';

interface Props {
  messages: Message[];
  versions: Requirement[];
  /** The intake's reply in progress, shown as its next bubble. */
  typing?: ReactNode;
}

export function MessageList({ messages, versions, typing }: Props) {
  if (messages.length === 0 && !typing) {
    return (
      <div className="empty">
        <Icon name="msg" />
        <h3>Bắt đầu bằng lời thường</h3>
        <p>
          Kể bạn đang làm gì, muốn đạt điều gì, đang vướng ở đâu. Người tiếp nhận sẽ hỏi lại chỗ
          chưa rõ.
        </p>
      </div>
    );
  }
  return (
    <ol className="msgs" aria-live="polite">
      {timeline(messages, versions).map((entry) => {
        if (entry.kind === 'event') {
          return (
            <li key={`${entry.text}-${entry.at}`} className="sys-ev">
              <Icon name="check" small />
              <span>
                {entry.text} · <time dateTime={entry.at}>{formatTime(entry.at)}</time>
              </span>
            </li>
          );
        }
        const { message } = entry;
        const mine = message.sender === 'owner';
        return (
          <li key={message.id} className={mine ? 'msg me' : 'msg'}>
            <Avatar mine={mine} />
            <div className="bubble">
              <div className="who">
                <span>{mine ? 'Bạn' : 'Người tiếp nhận'}</span>
                <time className="faint" dateTime={message.created_at}>
                  {formatTime(message.created_at)}
                </time>
              </div>
              {mine ? (
                <p className="plain">{withCodes(message.text)}</p>
              ) : (
                <Markdown text={message.text} />
              )}
              {message.attachments.map((file) => (
                <span key={file.id} className="att">
                  <Icon name="clip" small />
                  {file.name}
                </span>
              ))}
            </div>
          </li>
        );
      })}
      {typing && (
        <li className="msg">
          <Avatar mine={false} />
          <div className="bubble">{typing}</div>
        </li>
      )}
    </ol>
  );
}

export function Avatar({ mine }: { mine: boolean }) {
  return (
    <span className={mine ? 'avatar me' : 'avatar'} aria-hidden="true">
      {mine ? 'Bạn' : 'TN'}
    </span>
  );
}
