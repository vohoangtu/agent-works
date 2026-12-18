import type { ItemDiff } from '../diff.ts';

export function ItemChanges({ changes }: { changes: ItemDiff }) {
  return (
    <ul className="changes">
      {changes.added.map((item) => (
        <li key={item.code}>
          <span className="badge ok">Thêm</span> <b>{item.code}</b> {item.text}
        </li>
      ))}
      {changes.changed.map((item) => (
        <li key={item.code}>
          <span className="badge wait">Đổi</span> <b>{item.code}</b> <del>{item.before}</del>{' '}
          <ins>{item.after}</ins>
        </li>
      ))}
      {changes.removed.map((item) => (
        <li key={item.code}>
          <span className="badge off">Bỏ</span> <b>{item.code}</b> <del>{item.text}</del>
        </li>
      ))}
    </ul>
  );
}
