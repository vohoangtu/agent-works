import { useEffect, useState } from 'react';

import { svgWidth } from './diagram.ts';

let drawn = 0;

/** Follows the theme switch, so that a diagram is redrawn in the matching colours. */
function useDark(): boolean {
  const read = () => document.documentElement.dataset.theme === 'dark';
  const [dark, setDark] = useState(read);
  useEffect(() => {
    const observer = new MutationObserver(() => setDark(read()));
    observer.observe(document.documentElement, { attributeFilter: ['data-theme'] });
    return () => observer.disconnect();
  }, []);
  return dark;
}

/**
 * Draws one Mermaid block. The drawing is shown as an image: it cannot run anything, and its
 * own styles work without loosening Studio's content security policy. A block Mermaid cannot
 * read is shown as written.
 */
export function Diagram({ code }: { code: string }) {
  const dark = useDark();
  const [image, setImage] = useState<{ src: string; width: number | null } | null>(null);
  useEffect(() => {
    let current = true;
    setImage(null);
    void (async () => {
      const { default: mermaid } = await import('mermaid');
      mermaid.initialize({
        startOnLoad: false,
        securityLevel: 'strict',
        theme: dark ? 'dark' : 'default',
        fontFamily: 'sans-serif',
        suppressErrorRendering: true,
      });
      drawn += 1;
      const { svg } = await mermaid.render(`diagram-${drawn}`, code);
      if (current) {
        setImage({
          src: `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`,
          width: svgWidth(svg),
        });
      }
    })().catch(() => {
      // The source stays on screen.
    });
    return () => {
      current = false;
    };
  }, [code, dark]);

  if (!image) {
    return (
      <pre>
        <code>{code}</code>
      </pre>
    );
  }
  return (
    <img
      className="diagram"
      src={image.src}
      width={image.width ?? undefined}
      alt={`Sơ đồ quy trình:\n${code}`}
    />
  );
}
