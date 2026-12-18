import type { StepDocument } from '../api.ts';

export type Line = { kind: 'same' | 'added' | 'removed'; text: string };
export type Shown = Line | { kind: 'skipped'; count: number };

/** Line by line comparison that keeps the longest run of common lines. */
export function diffLines(before: string, after: string): Line[] {
  const old = before.split('\n');
  const next = after.split('\n');
  // common[i][j] is the length of the longest common subsequence of old[i..] and next[j..].
  const common = Array.from({ length: old.length + 1 }, () =>
    new Array<number>(next.length + 1).fill(0),
  );
  for (let i = old.length - 1; i >= 0; i--) {
    for (let j = next.length - 1; j >= 0; j--) {
      common[i]![j] =
        old[i] === next[j]
          ? common[i + 1]![j + 1]! + 1
          : Math.max(common[i + 1]![j]!, common[i]![j + 1]!);
    }
  }

  const lines: Line[] = [];
  let i = 0;
  let j = 0;
  while (i < old.length || j < next.length) {
    if (i < old.length && old[i] === next[j]) {
      lines.push({ kind: 'same', text: old[i]! });
      i++;
      j++;
    } else if (i < old.length && (j === next.length || common[i + 1]![j]! >= common[i]![j + 1]!)) {
      lines.push({ kind: 'removed', text: old[i++]! });
    } else {
      lines.push({ kind: 'added', text: next[j++]! });
    }
  }
  return lines;
}

/** Folds unchanged lines that are further than `context` lines from any change. */
export function fold(lines: Line[], context = 2): Shown[] {
  const near = lines.map((_, index) =>
    lines
      .slice(Math.max(0, index - context), index + context + 1)
      .some((line) => line.kind !== 'same'),
  );
  const shown: Shown[] = [];
  lines.forEach((line, index) => {
    const last = shown.at(-1);
    if (near[index]) shown.push(line);
    else if (last?.kind === 'skipped') last.count++;
    else shown.push({ kind: 'skipped', count: 1 });
  });
  return shown;
}

/** Why a version exists, told from what happened to the one before it. */
export function reasonFor(version: StepDocument, previous: StepDocument | undefined): string {
  if (!previous) return 'Bản đầu tiên';
  if (version.requirement_version !== previous.requirement_version) {
    return `Viết theo yêu cầu mới (v${version.requirement_version})`;
  }
  if (previous.decision?.verdict === 'revise') return 'Sửa theo yêu cầu của bạn';
  if (previous.review && !previous.review.passed) return 'Sửa theo Reviewer';
  return 'Chạy lại';
}
