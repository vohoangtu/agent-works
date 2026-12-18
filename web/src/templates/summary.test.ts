import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { WorkflowTemplate } from '../api.ts';
import { describeTemplate, templateStepTitle } from './summary.ts';

const names: Record<string, string> = { analysis: 'Phân tích viên', strategy: 'Chiến lược gia' };

test('a saved workflow reads as its steps, then its reviewer', () => {
  const template: WorkflowTemplate = {
    id: 't',
    name: 'Chỉ chiến lược',
    steps: [
      { step: 'strategy', slot: 'strategy', pause: true, sections: ['Ngân sách', 'Rủi ro'] },
      { step: 'analysis', slot: 'analysis', pause: false, sections: [] },
    ],
    reviewer: 'analysis',
    team: 'tu-van',
    created_at: '2026-12-17T00:00:00Z',
  };
  assert.equal(
    describeTemplate(template, templateStepTitle, (slot) => names[slot] ?? slot),
    'Phương án chiến lược (Chiến lược gia, dừng chờ bạn, thêm mục Ngân sách, Rủi ro) → ' +
      'Phân tích nghiệp vụ (Phân tích viên) → Reviewer: Phân tích viên',
  );
});
