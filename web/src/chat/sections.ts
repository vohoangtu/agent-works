import type { Message, Requirement } from '../api.ts';

export interface Section {
  /** Heading text without `#` or bold marks; empty for text before the first heading. */
  title: string;
  body: string;
}

/** Splits the requirement brief at its headings so each part can be shown on its own. */
export function splitSections(content: string): Section[] {
  const sections: Section[] = [];
  let current: Section = { title: '', body: '' };
  for (const line of content.split('\n')) {
    const heading = /^#{1,3}\s+(.+?)\s*#*\s*$/.exec(line);
    if (heading) {
      if (current.title || current.body.trim()) sections.push(current);
      current = { title: (heading[1] ?? '').replaceAll('**', '').trim(), body: '' };
      continue;
    }
    current.body += `${line}\n`;
  }
  if (current.title || current.body.trim()) sections.push(current);
  return sections;
}

/** Same rule as the server: the heading starts with the section name, case aside. */
export function isSection(title: string, name: string): boolean {
  return title.toLocaleLowerCase('vi').startsWith(name.toLocaleLowerCase('vi'));
}

export type Entry =
  { kind: 'message'; at: string; message: Message } | { kind: 'event'; at: string; text: string };

/** Messages with the owner's confirmations and manual edits between them, oldest first. */
export function timeline(messages: Message[], versions: Requirement[]): Entry[] {
  const entries: Entry[] = messages.map((message) => ({
    kind: 'message',
    at: message.created_at,
    message,
  }));
  for (const version of versions) {
    if (version.author === 'owner') {
      entries.push({
        kind: 'event',
        at: version.created_at,
        text: `Bạn sửa tay bản yêu cầu thành v${version.version}`,
      });
    }
    if (version.confirmed_at) {
      entries.push({
        kind: 'event',
        at: version.confirmed_at,
        text: `Bạn đã xác nhận bản yêu cầu v${version.version}`,
      });
    }
  }
  // Stable sort keeps a message before an event stamped at the same instant.
  return entries.sort((a, b) => Date.parse(a.at) - Date.parse(b.at));
}
