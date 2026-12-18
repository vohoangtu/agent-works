import { isValidElement, type ReactNode } from 'react';

/** The source of a ```` ```mermaid ```` block, given the children of its `pre`. */
export function diagramSource(children: ReactNode): string | null {
  if (!isValidElement<{ className?: string; children?: ReactNode }>(children)) return null;
  if (children.props.className !== 'language-mermaid') return null;
  return String(children.props.children ?? '');
}

/**
 * The same limits Studio puts on an analysis (`check_diagrams` on the server). Other documents
 * are not checked there, so the app only draws a block that passes them.
 */
export function drawable(code: string): boolean {
  const lines = code.replace(/\n$/, '').split('\n').map((line) => line.trim());
  const first = lines.find((line) => line !== '');
  if (!/^(flowchart|graph)(\s|$)/.test(first ?? '')) return false;
  if (new TextEncoder().encode(lines.join('\n') + '\n').length > 4_000) return false;
  if (lines.some((line) => line.includes('%%{'))) return false;
  return !lines.some((line) =>
    line.split(';').some((statement) => statement.trim().split(/\s+/)[0] === 'click'),
  );
}

/** An SVG shown as an image needs its own width, which Mermaid only gives in the viewBox. */
export function svgWidth(svg: string): number | null {
  const box = /viewBox="[-\d.]+ [-\d.]+ ([\d.]+) [\d.]+"/.exec(svg);
  return box ? Math.ceil(Number(box[1])) : null;
}
