import type { Kind, TemplateStep, WorkflowTemplate } from '../api.ts';
import { kindOf } from '../progress/status.ts';

/** How a saved workflow reads in a list: its steps in order, then its reviewer. */
export function describeTemplate(
  template: WorkflowTemplate,
  titleOf: (step: TemplateStep) => string,
  nameOf: (slot: string) => string,
): string {
  const steps = template.steps.map((step) => {
    const notes = [nameOf(step.slot)];
    if (step.pause) notes.push('dừng chờ bạn');
    if (step.sections.length > 0) notes.push(`thêm mục ${step.sections.join(', ')}`);
    if (step.max_fixes != null) notes.push(`tự sửa tối đa ${step.max_fixes} lần`);
    return `${titleOf(step)} (${notes.join(', ')})`;
  });
  return `${steps.join(' → ')} → Reviewer: ${nameOf(template.reviewer)}`;
}

/** Step titles of Studio's built-in templates, for screens that have no workflow loaded. */
export const STEP_TITLES: Record<Kind, string> = {
  analysis: 'Phân tích nghiệp vụ',
  strategy: 'Phương án chiến lược',
  market: 'Nghiên cứu thị trường',
  campaign: 'Kế hoạch chiến dịch',
  channel: 'Kế hoạch kênh và nội dung',
  backlog: 'Backlog sản phẩm',
  architecture: 'Kiến trúc giải pháp',
  design: 'Thiết kế kỹ thuật',
  plan: 'Kế hoạch dự án',
};

/** The owner's name of a saved step, or its template's title. */
export const templateStepTitle = (step: TemplateStep) =>
  step.title ?? STEP_TITLES[kindOf(step.step)];
