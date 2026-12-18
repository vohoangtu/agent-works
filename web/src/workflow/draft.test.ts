import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Workflow } from '../api.ts';
import { move, newDraft, readsOf, remove, toDrafts, toggleInput, toSettings } from './draft.ts';

const workflow: Workflow = {
  intake_id: 'tn',
  steps: [
    {
      step: 'analysis',
      kind: 'analysis',
      agent_id: 'pt',
      title: null,
      inputs: null,
      pause: false,
      sections: [],
      max_fixes: null,
    },
    {
      step: 'analysis-2',
      kind: 'analysis',
      agent_id: 'pt',
      title: 'Rủi ro',
      inputs: [],
      pause: false,
      sections: [],
      max_fixes: 0,
    },
    {
      step: 'strategy',
      kind: 'strategy',
      agent_id: 'cl',
      title: null,
      inputs: [1],
      pause: true,
      sections: ['Ngân sách'],
      max_fixes: null,
    },
  ],
  reviewer_id: 'rv',
  catalog: [],
  default_fixes: 2,
  editable: true,
};

test('a loaded workflow saves back unchanged', () => {
  assert.deepEqual(toSettings(toDrafts(workflow)), workflow.steps);
});

test('inputs follow their step when steps move, and drop what is no longer before', () => {
  const drafts = toDrafts(workflow);
  // The strategy goes first: it can read nothing before it.
  const first = move(move(drafts, 2, -1), 1, -1);
  assert.deepEqual(
    toSettings(first).map((step) => step.inputs),
    [null, null, []],
  );
  // Swapping the two analyses keeps the strategy on the second one.
  const swapped = move(drafts, 1, -1);
  assert.deepEqual(toSettings(swapped)[2]?.inputs, [0]);
});

test('a removed step is nobody’s input any more', () => {
  const drafts = remove(toDrafts(workflow), 1);
  assert.deepEqual(toSettings(drafts)[1]?.inputs, []);
});

test('reading every earlier step is stored as null', () => {
  let drafts = toDrafts(workflow);
  assert.deepEqual(readsOf(drafts, 2), ['analysis-2']);
  drafts = toggleInput(drafts, 2, 'analysis', true);
  assert.equal(toSettings(drafts)[2]?.inputs, null);
  drafts = toggleInput(drafts, 2, 'analysis-2', false);
  assert.deepEqual(toSettings(drafts)[2]?.inputs, [0]);
});

test('a new step has no name until the server gives it one', () => {
  const added = newDraft('strategy', 'cl', 'Bước mới');
  const settings = toSettings([...toDrafts(workflow), added]);
  assert.equal(settings[3]?.step, null);
  assert.equal(settings[3]?.inputs, null);
  assert.notEqual(added.key, newDraft('strategy', 'cl', null).key);
});
