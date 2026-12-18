/** Requirement traceability (CN-39): which parts of the documents answer each `YC-n`. */

import type { Item, Step } from '../api.ts';

export interface Source {
  step: Step;
  title: string;
  content: string;
}

export interface Passage {
  step: Step;
  document: string;
  section: string;
  text: string;
}

export interface Trace {
  code: string;
  text: string;
  /** Passages that work on the requirement. */
  answers: Passage[];
  /** Passages in "Câu hỏi mở" that still ask about it. */
  questions: Passage[];
  status: 'answered' | 'open' | 'missing';
}

// The sections that only list codes or questions, so a mention there answers nothing.
const TRACE = 'truy vết yc';
const QUESTIONS = 'câu hỏi mở';

interface Block {
  section: string;
  text: string;
}

/** Splits a document into blocks: a paragraph, a list item, a table row or a heading. */
export function blocks(content: string): Block[] {
  const found: Block[] = [];
  let section = '';
  let current: string[] = [];
  const flush = () => {
    const text = current.join('\n').trim();
    if (text) found.push({ section, text });
    current = [];
  };
  for (const line of content.split('\n')) {
    const heading = /^##\s+(.*)$/.exec(line);
    if (heading) {
      flush();
      section = heading[1]!.replace(/^[\d.)\s]+/, '').trim();
      continue;
    }
    if (!line.trim()) {
      flush();
    } else if (/^\s{0,3}([-*+]|\d+[.)]|\||#{3,})\s?/.test(line)) {
      // A new item, row or subheading starts its own block; indented lines continue it.
      flush();
      current.push(line);
    } else {
      current.push(line);
    }
  }
  flush();
  return found;
}

/** Whether `text` names `code`, so that YC-1 is not found inside YC-10. */
export function mentions(text: string, code: string): boolean {
  const escaped = code.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  return new RegExp(`(^|[^\\p{L}\\p{N}])${escaped}(?![\\p{N}])`, 'iu').test(text);
}

export function trace(items: Item[], sources: Source[]): Trace[] {
  const passages = sources.flatMap((source) =>
    blocks(source.content).map((block) => ({
      step: source.step,
      document: source.title,
      section: block.section,
      text: block.text,
    })),
  );
  return items.map((item) => {
    const answers: Passage[] = [];
    const questions: Passage[] = [];
    for (const passage of passages) {
      if (!mentions(passage.text, item.code)) continue;
      const section = passage.section.toLowerCase();
      if (section.startsWith(QUESTIONS)) questions.push(passage);
      else if (!section.startsWith(TRACE)) answers.push(passage);
    }
    const status = answers.length > 0 ? 'answered' : questions.length > 0 ? 'open' : 'missing';
    return { code: item.code, text: item.text, answers, questions, status };
  });
}
