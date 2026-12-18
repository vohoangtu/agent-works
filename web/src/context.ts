import { createContext, useContext } from 'react';

import type { Api } from './api.ts';

export const ApiContext = createContext<Api | null>(null);

export function useApi(): Api {
  const api = useContext(ApiContext);
  if (!api) throw new Error('ApiContext is missing');
  return api;
}

/** Takes over a new session, after the owner changes the password (CN-52). */
export const SessionContext = createContext<(token: string) => void>(() => undefined);

export const useSessionChange = () => useContext(SessionContext);
