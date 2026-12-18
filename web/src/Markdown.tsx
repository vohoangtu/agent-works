import { Children, type ReactNode } from 'react';
import ReactMarkdown, { type Components } from 'react-markdown';
import remarkGfm from 'remark-gfm';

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

/** Model output is untrusted: raw HTML is never rendered and remote images are dropped. */
export function Markdown({ text }: { text: string }) {
  return (
    <div className="markdown">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        disallowedElements={['img']}
        components={COMPONENTS}
      >
        {text}
      </ReactMarkdown>
    </div>
  );
}
