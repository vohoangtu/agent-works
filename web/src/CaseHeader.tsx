import { useEffect, useState, type ReactNode } from 'react';

import { teamName } from './api.ts';
import { useApi } from './context.ts';

export type CaseScreen =
  'overview' | 'chat' | 'progress' | 'workflow' | 'documents' | 'inputs' | 'team';

const SCREENS: {
  id: CaseScreen;
  label: string;
  path: string;
  note?: string;
}[] = [
  { id: 'overview', label: 'Tổng quan', path: '/tong-quan' },
  {
    id: 'chat',
    label: 'Trò chuyện',
    path: '',
    note: 'Kể nhu cầu, trả lời câu hỏi. Người tiếp nhận ghi lại thành bản tóm tắt yêu cầu ở khung bên phải.',
  },
  {
    id: 'progress',
    label: 'Tiến trình',
    path: '/tien-trinh',
    note: 'Các bước chạy lần lượt. ★ là điểm dừng chờ bạn. Lượt chạy thuộc về máy chủ: đóng tab không làm dừng.',
  },
  {
    id: 'workflow',
    label: 'Quy trình',
    path: '/quy-trinh',
    note: 'Các bước của riêng hồ sơ này: ai làm, theo thứ tự nào, dừng ở đâu chờ bạn.',
  },
  {
    id: 'documents',
    label: 'Tài liệu',
    path: '/tai-lieu',
    note: 'Đọc, so sánh và quyết định các tài liệu đội làm ra.',
  },
  {
    id: 'inputs',
    label: 'Tài liệu đầu vào',
    path: '/dau-vao',
    note: 'Đưa những gì đội cần đọc: file, bảng tính, thư mục dự án. Agent chỉ được đọc, không sửa được.',
  },
  {
    id: 'team',
    label: 'Đội và persona',
    path: '/doi',
    note: 'Mỗi agent một persona riêng. Sửa ở đây áp dụng từ lượt chạy sau.',
  },
];

export function caseHref(caseId: string, screen: CaseScreen): string {
  return `#/ho-so/${caseId}${SCREENS.find((item) => item.id === screen)?.path ?? ''}`;
}

/** The screen of a case that a path suffix such as `/tai-lieu` stands for. */
export function caseScreen(path: string): CaseScreen {
  return SCREENS.find((screen) => screen.path === path)?.id ?? 'chat';
}

/** The title of a case screen; the sidebar and the breadcrumbs move between screens. */
export function CaseHeader({
  caseId,
  current,
  children,
}: {
  caseId: string;
  current: CaseScreen;
  /** Buttons for the whole screen, at the right of the title. */
  children?: ReactNode;
}) {
  const api = useApi();
  const [archived, setArchived] = useState(false);
  const [team, setTeam] = useState('');

  useEffect(() => {
    // The screen below reports a missing case or a lost server.
    api.case(caseId).then(
      (found) => {
        setArchived(found.archived_at !== null);
        setTeam(found.team);
      },
      () => undefined,
    );
  }, [api, caseId]);

  const screen = SCREENS.find((item) => item.id === current);
  return (
    <div className="page-head">
      <div>
        <h1>
          {screen?.label}
          {team && <span className="badge t-info">Đội {teamName(team)}</span>}
          {archived && <span className="badge t-muted">Đã lưu trữ</span>}
        </h1>
        {screen?.note && <p>{screen.note}</p>}
      </div>
      {children && <div className="btn-row">{children}</div>}
    </div>
  );
}
