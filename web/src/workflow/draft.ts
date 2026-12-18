/** The workflow as the owner edits it, before it is saved (CN-20). */

import type { Kind, StepSetting, Workflow } from '../api.ts';

/** A document step on screen. Inputs name other steps by `key`, so moving keeps them. */
export interface Draft {
  /** Stable on screen: the step's name, or a made-up one for a step not saved yet. */
  key: string;
  step: string | null;
  kind: Kind;
  agent_id: string;
  title: string | null;
  /** Keys of the steps it reads; null reads every step before it. */
  inputs: string[] | null;
  pause: boolean;
  sections: string[];
  max_fixes: number | null;
}

let made = 0;

/** A step the owner adds, with the demo's defaults. */
export function newDraft(kind: Kind, agentId: string, title: string | null): Draft {
  made += 1;
  return {
    key: `moi-${made}`,
    step: null,
    kind,
    agent_id: agentId,
    title,
    inputs: null,
    pause: false,
    sections: [],
    max_fixes: null,
  };
}

export function toDrafts(workflow: Workflow): Draft[] {
  const keys = workflow.steps.map((setting, index) => setting.step ?? `luu-${index}`);
  return workflow.steps.map((setting, index) => ({
    ...setting,
    key: keys[index] ?? '',
    inputs: setting.inputs?.map((at) => keys[at] ?? '') ?? null,
  }));
}

/** The keys of the steps a draft reads, among the steps before it. */
export function readsOf(drafts: Draft[], index: number): string[] {
  const earlier = drafts.slice(0, index).map((draft) => draft.key);
  const inputs = drafts[index]?.inputs;
  return inputs === null || inputs === undefined
    ? earlier
    : earlier.filter((key) => inputs.includes(key));
}

/** What the server stores. An input that is no longer before its step is dropped, and a step
 *  that reads every step before it says so with null, so a step added before it is read too. */
export function toSettings(drafts: Draft[]): StepSetting[] {
  return drafts.map((draft, index) => {
    const earlier = drafts.slice(0, index).map((item) => item.key);
    const reads = readsOf(drafts, index);
    const { key: _key, ...setting } = draft;
    return {
      ...setting,
      inputs:
        draft.inputs === null || reads.length === earlier.length
          ? null
          : reads.map((key) => earlier.indexOf(key)),
    };
  });
}

export function move(drafts: Draft[], index: number, by: number): Draft[] {
  const next = [...drafts];
  const [moved] = next.splice(index, 1);
  if (!moved) return drafts;
  next.splice(index + by, 0, moved);
  return next;
}

/** Removes a step and forgets it as anyone's input. */
export function remove(drafts: Draft[], index: number): Draft[] {
  const gone = drafts[index]?.key;
  return drafts
    .filter((_, at) => at !== index)
    .map((draft) => ({
      ...draft,
      inputs: draft.inputs?.filter((key) => key !== gone) ?? null,
    }));
}

/** Turns reading one earlier step on or off. */
export function toggleInput(drafts: Draft[], index: number, key: string, on: boolean): Draft[] {
  const reads = readsOf(drafts, index);
  const inputs = on ? [...reads, key] : reads.filter((item) => item !== key);
  return drafts.map((draft, at) => (at === index ? { ...draft, inputs } : draft));
}
