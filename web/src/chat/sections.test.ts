import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Message, Requirement } from '../api.ts';
import { isSection, splitSections, timeline } from './sections.ts';

test('splits the brief at its headings', () => {
  const sections = splitSections(
    '# Tóm tắt\n\n## Bối cảnh\nQuán cà phê.\n\n## **Câu hỏi mở**\n- Giờ mở cửa?\n',
  );
  assert.deepEqual(
    sections.map((section) => section.title),
    ['Tóm tắt', 'Bối cảnh', 'Câu hỏi mở'],
  );
  assert.equal(sections[1]?.body.trim(), 'Quán cà phê.');
  assert.ok(isSection('Danh sách yêu cầu (YC)', 'danh sách yêu cầu'));
  assert.ok(!isSection('Mục tiêu', 'Bối cảnh'));
});

test('keeps text before the first heading', () => {
  assert.deepEqual(splitSections('Lời mở đầu\n## Mục tiêu\nTăng khách'), [
    { title: '', body: 'Lời mở đầu\n' },
    { title: 'Mục tiêu', body: 'Tăng khách\n' },
  ]);
});

test('places confirmations and manual edits between messages', () => {
  const message = (id: string, at: string): Message => ({
    id,
    sender: 'owner',
    text: id,
    attachments: [],
    created_at: at,
  });
  const version = (n: number, author: 'owner' | 'intake', at: string, confirmed: string | null) =>
    ({
      version: n,
      author,
      created_at: at,
      confirmed_at: confirmed,
    }) as Requirement;
  const entries = timeline(
    [message('a', '2026-12-16T01:00:00Z'), message('b', '2026-12-16T03:00:00Z')],
    [
      version(1, 'intake', '2026-12-16T01:01:00Z', null),
      version(2, 'owner', '2026-12-16T02:00:00Z', '2026-12-16T02:30:00Z'),
    ],
  );
  assert.deepEqual(
    entries.map((entry) => (entry.kind === 'message' ? entry.message.id : entry.text)),
    ['a', 'Bạn sửa tay bản yêu cầu thành v2', 'Bạn đã xác nhận bản yêu cầu v2', 'b'],
  );
});
