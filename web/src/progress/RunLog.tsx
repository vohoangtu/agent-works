import { useEffect, useRef, useState } from 'react';

import { messageOf, type LogPage, type Run } from '../api.ts';
import { useApi } from '../context.ts';
import { isPending } from '../useLive.ts';

const POLL_MS = 1500;

/** The log of one run; it keeps following the run while it works. */
export function RunLog({ caseId, run }: { caseId: string; run: Run }) {
  const api = useApi();
  const [lines, setLines] = useState<LogPage['logs']>([]);
  const [error, setError] = useState('');
  const box = useRef<HTMLPreElement>(null);
  const active = isPending(run);

  useEffect(() => {
    let stopped = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let seen: LogPage['logs'] = [];

    async function pull() {
      try {
        let more = true;
        while (more) {
          const page = await api.runLogs(caseId, run.id, seen.at(-1)?.seq ?? 0);
          if (stopped) return;
          seen = [...seen, ...page.logs];
          more = page.more;
        }
        setLines(seen);
        setError('');
      } catch (reason) {
        if (stopped) return;
        setError(messageOf(reason));
      }
      if (active) timer = setTimeout(pull, POLL_MS);
    }

    void pull();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [api, caseId, run.id, active]);

  useEffect(() => {
    // Follow new lines unless the owner scrolled up to read.
    const element = box.current;
    if (element && element.scrollHeight - element.scrollTop - element.clientHeight < 120) {
      element.scrollTop = element.scrollHeight;
    }
  }, [lines.length]);

  return (
    <>
      {error && (
        <p className="alert error" role="alert">
          {error}
        </p>
      )}
      <pre ref={box} className="log" tabIndex={0} aria-label="Log lượt chạy">
        {lines.length === 0
          ? 'Chưa có dòng nào.'
          : lines.map((line) => (
              <span key={line.seq} className={line.stream === 'stderr' ? 'ts' : undefined}>
                {line.text}
                {'\n'}
              </span>
            ))}
      </pre>
    </>
  );
}
