import { Children, type ReactNode } from 'react';
import ReactMarkdown, { type Components } from 'react-markdown';
import remarkGfm from 'remark-gfm';

import { Diagram } from './Diagram.tsx';
import { diagramSource, drawable } from './diagram.ts';

/** Marks each `YC-n` code in plain text as a small code chip, as in the approved demo. */
export function withCodes(children: ReactNode): ReactNode {
  return Children.map(children, (child) => {
    if (typeof child !== 'string') return child;
    const parts = child.split(/\b(YC-\d+)\b/);
    if (parts.length === 1) return child;
    return parts.map((part, index) =>
      index % 2 === 1 ? (
        <span key={index} className="yc">
          {part}
        </span>
      ) : (
        part
      ),
    );
  });
}

const COMPONENTS: Components = {
  a: ({ children, href }) => (
    <a href={href} target="_blank" rel="noreferrer">
      {children}
    </a>
  ),
  p: ({ children }) => <p>{withCodes(children)}</p>,
  li: ({ children }) => <li>{withCodes(children)}</li>,
  td: ({ children }) => <td>{withCodes(children)}</td>,
  strong: ({ children }) => <strong>{withCodes(children)}</strong>,
};

const WITH_DIAGRAMS: Components = {
  ...COMPONENTS,
  pre: ({ children }) => {
    const code = diagramSource(children);
    return code !== null && drawable(code) ? <Diagram code={code} /> : <pre>{children}</pre>;
  },
};

/**
 * Model output is untrusted: raw HTML is never rendered and remote images are dropped.
 * `diagrams` draws Mermaid blocks, which only documents have.
 */
export function Markdown({ text, diagrams = false }: { text: string; diagrams?: boolean }) {
  return (
    <div className="markdown">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        disallowedElements={['img']}
        components={diagrams ? WITH_DIAGRAMS : COMPONENTS}
      >
        {text}
      </ReactMarkdown>
    </div>
  );
}
