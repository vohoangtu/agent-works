import assert from 'node:assert/strict';
import { test } from 'node:test';

import { fileOf, kindOf } from './status.ts';

test('every team template names its step and its file', () => {
  assert.equal(kindOf('strategy-2'), 'strategy');
  assert.equal(kindOf('market'), 'market');
  assert.equal(kindOf('campaign-3'), 'campaign');
  assert.equal(fileOf('analysis'), 'phan-tich');
  assert.equal(fileOf('campaign-3'), 'chien-dich-3');
  assert.equal(fileOf('channel'), 'kenh-noi-dung');
  assert.equal(fileOf('market-2'), 'thi-truong-2');
});
