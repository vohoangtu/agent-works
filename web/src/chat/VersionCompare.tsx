import { useState } from 'react';

import type { Requirement } from '../api.ts';
import { diffItems, isEmptyDiff } from '../diff.ts';
import { ItemChanges } from './ItemChanges.tsx';

/** `versions` is newest first and holds at least two entries. */
export function VersionCompare({ versions }: { versions: Requirement[] }) {
  const [from, setFrom] = useState(versions[1]?.version);
  const [to, setTo] = useState(versions[0]?.version);
  const before = versions.find((version) => version.version === from);
  const after = versions.find((version) => version.version === to);
  const changes = before && after ? diffItems(before.items, after.items) : null;

  const select = (label: string, value: number | undefined, onChange: (value: number) => void) => (
    <label>
      {label}
      <select value={value} onChange={(event) => onChange(Number(event.target.value))}>
        {versions.map(({ version }) => (
          <option key={version} value={version}>
            v{version}
          </option>
        ))}
      </select>
    </label>
  );

  return (
    <div>
      <div className="row">
        {select('Từ', from, setFrom)}
        {select('Đến', to, setTo)}
      </div>
      {changes &&
        (isEmptyDiff(changes) ? (
          <p className="muted">Hai phiên bản có cùng danh sách YC.</p>
        ) : (
          <ItemChanges changes={changes} />
        ))}
    </div>
  );
}
