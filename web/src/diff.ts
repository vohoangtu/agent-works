import type { Item } from './api.ts';

export interface ItemDiff {
  added: Item[];
  removed: Item[];
  changed: { code: string; before: string; after: string }[];
}

/** Compares two requirement lists by their stable `YC-n` codes. */
export function diffItems(before: Item[], after: Item[]): ItemDiff {
  const old = new Map(before.map((item) => [item.code, item.text]));
  const kept = new Set(after.map((item) => item.code));
  return {
    added: after.filter((item) => !old.has(item.code)),
    removed: before.filter((item) => !kept.has(item.code)),
    changed: after.flatMap(({ code, text }) => {
      const previous = old.get(code);
      return previous === undefined || previous === text
        ? []
        : [{ code, before: previous, after: text }];
    }),
  };
}

export function isEmptyDiff({ added, removed, changed }: ItemDiff): boolean {
  return added.length + removed.length + changed.length === 0;
}
