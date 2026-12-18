import assert from 'node:assert/strict';
import { test } from 'node:test';

import { blocks, mentions, trace } from './trace.ts';

const ANALYSIS = `# Phân tích

## 1. Bối cảnh
Quán mở ở Hà Nội (YC-1).

## 2. Quy trình hiện tại
- Bán tại quầy, theo YC-10.
- Không liên quan.

## Truy vết YC
| YC | Mục |
|---|---|
| YC-2 | Bối cảnh |

## Câu hỏi mở
- Ngân sách cho YC-3 là bao nhiêu?
`;

test('a code is not found inside a longer code', () => {
  assert.equal(mentions('theo YC-10.', 'YC-1'), false);
  assert.equal(mentions('theo YC-10.', 'YC-10'), true);
  assert.equal(mentions('(YC-1)', 'YC-1'), true);
  assert.equal(mentions('XYC-1', 'YC-1'), false);
});

test('blocks keep the section and split list items', () => {
  const found = blocks(ANALYSIS);
  assert.deepEqual(
    found.filter((block) => block.section === 'Quy trình hiện tại').map((block) => block.text),
    ['- Bán tại quầy, theo YC-10.', '- Không liên quan.'],
  );
  assert.equal(found[0]?.text, '# Phân tích');
});

test('only a mention outside the trace table and the questions answers a requirement', () => {
  const items = ['YC-1', 'YC-2', 'YC-3', 'YC-10'].map((code) => ({ code, text: code }));
  const result = trace(items, [{ step: 'analysis', title: 'Phân tích', content: ANALYSIS }]);
  assert.deepEqual(
    result.map((item) => [item.code, item.status]),
    [
      ['YC-1', 'answered'],
      ['YC-2', 'missing'],
      ['YC-3', 'open'],
      ['YC-10', 'answered'],
    ],
  );
  assert.equal(result[0]?.answers[0]?.section, 'Bối cảnh');
  assert.equal(result[2]?.questions[0]?.document, 'Phân tích');
});
