import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';

import { diagramSource, drawable, svgWidth } from './diagram.ts';

test('only a mermaid code block is a diagram', () => {
  const code = (className?: string) => createElement('code', { className }, 'flowchart TD\n');
  assert.equal(diagramSource(code('language-mermaid')), 'flowchart TD\n');
  assert.equal(diagramSource(code('language-rust')), null);
  assert.equal(diagramSource(code()), null);
  assert.equal(diagramSource('flowchart TD'), null);
});

test('the image takes the width of the viewBox', () => {
  assert.equal(svgWidth('<svg width="100%" viewBox="0 0 370.2 465">'), 371);
  assert.equal(svgWidth('<svg viewBox="-8 -8 120 40">'), 120);
  assert.equal(svgWidth('<svg>'), null);
});

test('only a small plain flowchart is drawn', () => {
  assert.ok(drawable('flowchart TD\n  A[Nhận đơn] --> B\n'));
  assert.ok(drawable('graph LR\n  A --> B\n'));
  for (const bad of [
    '',
    'sequenceDiagram\n',
    '%%{init: {"securityLevel": "loose"}}%%\nflowchart TD\n',
    '---\nconfig:\n  theme: base\n---\nflowchart TD\n',
    'flowchart TD\n  click A "https://example.com"\n',
    'flowchart TD\n  A --> B; click A callback\n',
    `flowchart TD\n${'  A --> B\n'.repeat(600)}`,
  ]) {
    assert.ok(!drawable(bad), bad);
  }
});
