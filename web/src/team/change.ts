import type { Agent, Persona } from '../api.ts';

const FIELD_NAMES: [keyof Persona, string][] = [
  ['name', 'tên'],
  ['role', 'vai trò'],
  ['tone', 'giọng'],
  ['objective', 'mục tiêu'],
  ['instructions', 'chỉ dẫn'],
];

export function samePersona(a: Persona, b: Persona) {
  return FIELD_NAMES.every(([key]) => a[key] === b[key]);
}

function sameVersion(a: Agent, b: Agent) {
  return a.engine === b.engine && a.model === b.model && samePersona(a.persona, b.persona);
}

/** What a version changed from the one before it, worked out from the two versions. */
export function describeChange(version: Agent, all: Agent[]) {
  const previous = all.find((item) => item.version === version.version - 1);
  if (!previous) return 'Bản đầu của hồ sơ';
  const twin = all
    .filter((item) => item.version < version.version - 1)
    .sort((a, b) => b.version - a.version)
    .find((item) => sameVersion(item, version));
  if (twin) return `Khôi phục v${twin.version}`;
  const parts = FIELD_NAMES.filter(([key]) => previous.persona[key] !== version.persona[key]).map(
    ([, label]) => label,
  );
  if (previous.engine !== version.engine) {
    parts.push(`engine ${previous.engine} → ${version.engine}`);
  }
  if ((previous.model ?? null) !== (version.model ?? null)) {
    parts.push(`model ${modelName(previous.model)} → ${modelName(version.model)}`);
  }
  if (parts.length === 0) return 'Lưu lại, nội dung không đổi';
  return `Đổi ${parts.join(', ')}`;
}

/** How a model reads to the owner; null is the engine's default. */
export function modelName(model: string | null | undefined) {
  return model || 'mặc định';
}
