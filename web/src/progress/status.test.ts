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

test('the software team documents have their own files', () => {
  assert.equal(fileOf('backlog'), 'backlog');
  assert.equal(fileOf('architecture'), 'kien-truc');
  assert.equal(fileOf('design-2'), 'thiet-ke-ky-thuat-2');
  assert.equal(fileOf('plan'), 'ke-hoach-du-an');
});
