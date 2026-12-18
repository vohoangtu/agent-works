import { useCallback, useEffect, useRef, useState } from 'react';

import { messageOf, type Run } from './api.ts';

const POLL_MS = 1500;

export function isPending(run: Run | null | undefined): boolean {
  return run?.status === 'queued' || run?.status === 'running' || run?.status === 'cancel_requested';
}

/**
 * A copy of server data that stays fresh while the server is still working on it.
 * Both functions must keep their identity between renders.
 */
export function useLive<T>(load: () => Promise<T>, isBusy: (data: T) => boolean) {
  const [data, setData] = useState<T>();
  const [error, setError] = useState('');
  const latestRequest = useRef(0);

  const reload = useCallback(async () => {
    const request = ++latestRequest.current;
    try {
      const next = await load();
      // A slow older answer must not replace a newer one.
      if (request !== latestRequest.current) return;
      setData(next);
      setError('');
    } catch (reason) {
      if (request === latestRequest.current) setError(messageOf(reason));
    }
  }, [load]);

  useEffect(() => {
    void reload();
  }, [reload]);

  const busy = data !== undefined && isBusy(data);
  useEffect(() => {
    if (!busy) return;
    const timer = setInterval(() => void reload(), POLL_MS);
    return () => clearInterval(timer);
  }, [busy, reload]);

  return { data, error, reload };
}
