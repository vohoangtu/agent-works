import { useCallback } from 'react';

import type { Conversation } from '../api.ts';
import { useApi } from '../context.ts';
import { isPending, useLive } from '../useLive.ts';

const isReplying = (conversation: Conversation) => isPending(conversation.turn);

/** The server owns the conversation; this keeps a copy fresh while a reply is being written. */
export function useConversation(caseId: string) {
  const api = useApi();
  const load = useCallback(() => api.conversation(caseId), [api, caseId]);
  const { data, error, reload } = useLive(load, isReplying);
  return { conversation: data, error, reload };
}
