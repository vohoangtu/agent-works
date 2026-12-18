import { useCallback, useState, type FormEvent } from "react";

import {
  messageOf,
  type CaseSummary,
  type Input,
  type Progress,
  type Requirement,
  type StepDocument,
  type Waiting,
} from "../api.ts";
import { caseHref, type CaseScreen } from "../CaseHeader.tsx";
import { STATUSES } from "../CaseList.tsx";
import { useApi } from "../context.ts";
import { Dialog } from "../Dialog.tsx";
import { formatTime } from "../format.ts";
import { Icon, type IconName } from "../Icon.tsx";
import { isRunning } from "../progress/action.ts";
import {
  decisionBadge,
  reviewBadge,
  STATUS,
  type Badge,
} from "../progress/status.ts";
import { useLive } from "../useLive.ts";
import { trace, type Passage, type Trace } from "./trace.ts";

interface Overview {
  summary: CaseSummary;
  progress: Progress;
  requirement: Requirement | null;
  inputs: Input[];
  /** The newest document of each step in the workflow, when there is one. */
  documents: {
    title: string;
    step: Progress["steps"][number]["step"];
    latest: StepDocument;
  }[];
}

// Each kind of waiting is done on one screen.
const WHERE: Record<Waiting["kind"], CaseScreen> = {
  confirm: "chat",
  retry: "chat",
  run: "progress",
  resume: "progress",
  fix: "progress",
  review: "progress",
  decide: "progress",
  lessons: "team",
};

const TRACE_BADGE: Record<Trace["status"], { label: string; tone: string }> = {
  answered: { label: "Đã trả lời", tone: "ok" },
  open: { label: "Còn câu hỏi mở", tone: "wait" },
  missing: { label: "Chưa được trả lời", tone: "off" },
};

export function OverviewScreen({ caseId }: { caseId: string }) {
  const api = useApi();
  const load = useCallback(async (): Promise<Overview> => {
    const [summary, progress, requirements, inputs] = await Promise.all([
      api.case(caseId),
      api.progress(caseId),
      api.requirements(caseId),
      api.inputs(caseId),
    ]);
    const requirement =
      requirements.find(
        (item) => item.version === progress.confirmed_version,
      ) ?? null;
    const documents = await Promise.all(
      progress.steps.map(async (step) => ({
        title: step.title,
        step: step.step,
        latest: (await api.documents(caseId, step.step))[0],
      })),
    );
    return {
      summary,
      progress,
      requirement,
      inputs,
      documents: documents.flatMap((item) =>
        item.latest ? [{ ...item, latest: item.latest }] : [],
      ),
    };
  }, [api, caseId]);
  const busy = useCallback((data: Overview) => isRunning(data.progress), []);
  const { data, error, reload } = useLive(load, busy);
  const [renaming, setRenaming] = useState(false);

  return (
    <div className="page wide">
      {error && (
        <p className="alert error" role="alert">
          {error}
        </p>
      )}
      {!data ? (
        !error && <p className="muted">Đang tải tổng quan…</p>
      ) : (
        <>
          <div className="page-head">
            <div>
              <h1>{data.summary.name}</h1>
              {data.summary.description && <p>{data.summary.description}</p>}
            </div>
            <div className="btn-row">
              <CaseBadge summary={data.summary} />
              <button
                type="button"
                className="btn sm"
                onClick={() => setRenaming(true)}
              >
                <Icon name="pencil" />
                Đổi tên
              </button>
            </div>
          </div>
          {renaming && (
            <RenameDialog
              summary={data.summary}
              onClose={() => setRenaming(false)}
              onSaved={reload}
            />
          )}
          <WaitingCard caseId={caseId} waiting={data.summary.waiting} />
          <div className="grid g2">
            <ProgressCard caseId={caseId} progress={data.progress} />
            <RequirementCard caseId={caseId} requirement={data.requirement} />
            <DocumentsCard
              caseId={caseId}
              documents={data.documents}
              progress={data.progress}
            />
            <InputsCard caseId={caseId} inputs={data.inputs} />
          </div>
          {data.requirement && (
            <TraceCard
              items={trace(
                data.requirement.items,
                data.documents.map((item) => ({
                  step: item.step,
                  title: item.title,
                  content: item.latest.content,
                })),
              )}
              hasDocuments={data.documents.length > 0}
            />
          )}
          <SettingsCard
            summary={data.summary}
            running={isRunning(data.progress)}
            onSaved={reload}
          />
        </>
      )}
    </div>
  );
}

function WaitingCard({
  caseId,
  waiting,
}: {
  caseId: string;
  waiting: Waiting[];
}) {
  if (waiting.length === 0) {
    return (
      <p className="alert ok" role="status">
        <Icon name="check" />
        Không có việc nào chờ bạn lúc này.
      </p>
    );
  }
  return (
    <section className="alert wait" aria-labelledby="cho-ban">
      <Icon name="bell" />
      <div>
        <b id="cho-ban">Đang chờ bạn</b>
        {waiting.map((item) => (
          <p key={`${item.kind}-${item.step ?? ""}`}>
            <a href={caseHref(caseId, WHERE[item.kind])}>{item.text}</a>
          </p>
        ))}
      </div>
    </section>
  );
}

const SHOWN_ITEMS = 4;

function CardHead({
  icon,
  title,
  id,
  href,
  link,
}: {
  icon: "activity" | "check" | "file" | "upload";
  title: string;
  id: string;
  href: string;
  link: string;
}) {
  return (
    <div className="card-h">
      <h2 id={id}>
        <Icon name={icon} />
        {title}
      </h2>
      <a className="btn small" href={href}>
        {link} <Icon name="arrow" small />
      </a>
    </div>
  );
}

function RequirementCard({
  caseId,
  requirement,
}: {
  caseId: string;
  requirement: Requirement | null;
}) {
  return (
    <section className="card" aria-labelledby="yeu-cau">
      <CardHead
        icon="check"
        title="Yêu cầu đã xác nhận"
        id="yeu-cau"
        href={caseHref(caseId, "chat")}
        link="Trò chuyện"
      />
      {!requirement ? (
        <p className="muted">Chưa xác nhận bản yêu cầu nào.</p>
      ) : (
        <>
          <p className="muted">
            Bản v{requirement.version} · {requirement.items.length} yêu cầu
          </p>
          <ul className="yc-list">
            {requirement.items.slice(0, SHOWN_ITEMS).map((item) => (
              <li key={item.code} className="yc-item">
                <span className="yc-id">{item.code}</span>
                <span>{item.text}</span>
              </li>
            ))}
          </ul>
          {requirement.items.length > SHOWN_ITEMS && (
            <p className="muted">
              và {requirement.items.length - SHOWN_ITEMS} yêu cầu nữa
            </p>
          )}
        </>
      )}
    </section>
  );
}

/** The icon in front of a step's badge, by how it stands. */
const TONE_ICON: Partial<Record<Badge["tone"], IconName>> = {
  ok: "check",
  wait: "bell",
  run: "loader",
  info: "shield",
  warn: "alert",
  off: "x",
};

function ProgressCard({
  caseId,
  progress,
}: {
  caseId: string;
  progress: Progress;
}) {
  const confirmed = progress.confirmed_version !== null;
  const rows: { key: string; name: string; star: boolean; badge: Badge }[] = [
    {
      key: "talk",
      name: "Trao đổi",
      star: false,
      badge: confirmed
        ? { label: "Xong", tone: "ok" }
        : { label: "Đang trao đổi", tone: "run" },
    },
    {
      key: "confirm",
      name: "Xác nhận yêu cầu",
      star: true,
      badge: confirmed
        ? { label: `Đã xác nhận v${progress.confirmed_version}`, tone: "ok" }
        : { label: "Chờ bạn", tone: "wait" },
    },
    ...progress.steps.map((step) => ({
      key: step.step,
      name: step.title,
      star: false,
      badge: STATUS[step.status],
    })),
    // The same path as the progress screen: with nothing written there is
    // nothing to review or decide.
    ...(progress.steps.length > 0 && progress.review
      ? [
          {
            key: "review",
            name: "Reviewer chấm tài liệu",
            star: false,
            badge: reviewBadge(progress),
          },
        ]
      : []),
    ...(progress.steps.length > 0
      ? [
          {
            key: "decide",
            name: "Bạn quyết định",
            star: true,
            badge: decisionBadge(progress),
          },
        ]
      : []),
  ];
  const at = rows.findIndex((row) => row.badge.tone !== "ok");
  return (
    <section className="card" aria-labelledby="tien-trinh">
      <CardHead
        icon="activity"
        title="Tiến trình"
        id="tien-trinh"
        href={caseHref(caseId, "progress")}
        link="Mở tiến trình"
      />
      <p className="muted">
        {at === -1
          ? `Xong cả ${rows.length} bước`
          : `Bước ${at + 1} trên ${rows.length}`}
      </p>
      <ol className="mini-steps">
        {rows.map((row, index) => (
          <li key={row.key} className="mini-step">
            <span className="num faint">{index + 1}</span>
            <span className="grow">
              {row.star && (
                <span className="star" title="Điểm dừng chờ bạn">
                  ★{" "}
                </span>
              )}
              {row.name}
            </span>
            <span className={`badge ${row.badge.tone}`}>
              {TONE_ICON[row.badge.tone] && (
                <Icon name={TONE_ICON[row.badge.tone]!} small />
              )}
              {row.badge.label}
            </span>
          </li>
        ))}
      </ol>
    </section>
  );
}

function DocumentsCard({
  caseId,
  documents,
  progress,
}: {
  caseId: string;
  documents: Overview["documents"];
  progress: Progress;
}) {
  return (
    <section className="card" aria-labelledby="tai-lieu">
      <CardHead
        icon="file"
        title="Tài liệu mới nhất"
        id="tai-lieu"
        href={caseHref(caseId, "documents")}
        link="Mở tài liệu"
      />
      {documents.length === 0 ? (
        <p className="muted">
          Chưa có tài liệu. Tài liệu xuất hiện khi quy trình chạy xong từng
          bước.
        </p>
      ) : (
        <ul className="plain-list spread">
          {documents.map((item) => {
            const status = progress.steps.find(
              (step) => step.step === item.step,
            )?.status;
            return (
              <li key={item.step}>
                <a href={caseHref(caseId, "documents")}>
                  {item.title} v{item.latest.version}
                </a>
                {status && (
                  <span className={`badge ${STATUS[status].tone}`}>
                    {STATUS[status].label}
                  </span>
                )}
                <small className="muted">
                  theo yêu cầu v{item.latest.requirement_version},{" "}
                  {formatTime(item.latest.created_at)}
                </small>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}

function InputsCard({ caseId, inputs }: { caseId: string; inputs: Input[] }) {
  const folders = inputs.filter((item) => item.source !== null).length;
  return (
    <section className="card" aria-labelledby="dau-vao">
      <CardHead
        icon="upload"
        title="Tài liệu đầu vào"
        id="dau-vao"
        href={caseHref(caseId, "inputs")}
        link="Quản lý"
      />
      <p className="muted">
        {inputs.length - folders} file, {folders} thư mục gắn. Agent chỉ được
        đọc.
      </p>
    </section>
  );
}

function TraceCard({
  items,
  hasDocuments,
}: {
  items: Trace[];
  hasDocuments: boolean;
}) {
  const missing = items.filter((item) => item.status !== "answered").length;
  return (
    <section className="card" aria-labelledby="truy-vet">
      <div className="card-h">
        <h2 id="truy-vet">Truy vết yêu cầu</h2>
      </div>
      {!hasDocuments ? (
        <p className="muted">Truy vết có khi đã có tài liệu.</p>
      ) : (
        <>
          <p className="muted">
            {missing === 0
              ? "Mọi yêu cầu đều có đoạn tài liệu trả lời."
              : `${missing} yêu cầu chưa có đoạn nào trả lời. Bấm vào từng mục để xem.`}
          </p>
          <details className="trace-all">
            <summary>
              Xem từng yêu cầu được trả lời ở đâu ({items.length})
            </summary>
            <ul className="trace">
              {items.map((item) => (
                <li key={item.code}>
                  <details>
                    <summary>
                      <b>{item.code}</b>
                      <span
                        className={`badge ${TRACE_BADGE[item.status].tone}`}
                      >
                        {TRACE_BADGE[item.status].label}
                      </span>
                      <span>{item.text}</span>
                    </summary>
                    <Passages passages={item.answers} />
                    {item.questions.length > 0 && (
                      <>
                        <p className="muted">Còn hỏi trong mục Câu hỏi mở:</p>
                        <Passages passages={item.questions} />
                      </>
                    )}
                    {item.status === "missing" && (
                      <p className="muted">
                        Không tài liệu nào nhắc tới yêu cầu này ngoài bảng truy
                        vết.
                      </p>
                    )}
                  </details>
                </li>
              ))}
            </ul>
          </details>
        </>
      )}
    </section>
  );
}

function Passages({ passages }: { passages: Passage[] }) {
  return passages.map((passage, index) => (
    <div key={index}>
      <small className="muted">
        {passage.document} › {passage.section || "Đầu tài liệu"}
      </small>
      <blockquote>{passage.text}</blockquote>
    </div>
  ));
}

function CaseBadge({ summary }: { summary: CaseSummary }) {
  const status = STATUSES[summary.archived_at ? "archived" : summary.status];
  return (
    <span className={`badge t-${status.tone}`}>
      <Icon name={status.icon} spin={status.icon === "loader"} />
      {status.label}
    </span>
  );
}

/** Rename the case, as the demo's "Đổi tên" dialog; the short description is edited here too. */
function RenameDialog({
  summary,
  onClose,
  onSaved,
}: {
  summary: CaseSummary;
  onClose: () => void;
  onSaved: () => Promise<void>;
}) {
  const api = useApi();
  const [name, setName] = useState(summary.name);
  const [description, setDescription] = useState(summary.description);
  const [problem, setProblem] = useState("");
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!name.trim()) {
      setProblem("Tên không được để trống.");
      return;
    }
    setBusy(true);
    try {
      await api.editCase(summary.id, { name: name.trim(), description });
      await onSaved();
      onClose();
    } catch (reason) {
      setProblem(messageOf(reason));
      setBusy(false);
    }
  }

  return (
    <Dialog
      title="Đổi tên hồ sơ"
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Hủy
          </button>
          <button
            type="submit"
            form="rename-case-form"
            className="btn primary"
            disabled={busy}
          >
            {busy ? "Đang lưu…" : "Lưu"}
          </button>
        </>
      }
    >
      <form
        id="rename-case-form"
        className="stack"
        onSubmit={submit}
        noValidate
      >
        <div className="field">
          <label htmlFor="sua-ten">Tên hồ sơ</label>
          <input
            id="sua-ten"
            maxLength={120}
            value={name}
            aria-invalid={!!problem}
            aria-describedby={problem ? "sua-ten-err" : undefined}
            onChange={(event) => {
              setName(event.target.value);
              setProblem("");
            }}
          />
          {problem && (
            <span id="sua-ten-err" className="err-msg">
              {problem}
            </span>
          )}
        </div>
        <div className="field">
          <label htmlFor="sua-mo-ta">Mô tả ngắn</label>
          <textarea
            id="sua-mo-ta"
            rows={2}
            maxLength={2000}
            value={description}
            onChange={(event) => setDescription(event.target.value)}
          />
        </div>
      </form>
    </Dialog>
  );
}

function SettingsCard({
  summary,
  running,
  onSaved,
}: {
  summary: CaseSummary;
  running: boolean;
  onSaved: () => Promise<void>;
}) {
  const api = useApi();
  const [busy, setBusy] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [error, setError] = useState("");
  const archived = summary.archived_at !== null;

  async function toggleArchive() {
    setBusy(true);
    setError("");
    try {
      await api.editCase(summary.id, { archived: !archived });
      await onSaved();
    } catch (reason) {
      setError(messageOf(reason));
    }
    setBusy(false);
  }

  return (
    <section
      className="card danger-zone overview-manage"
      aria-labelledby="quan-ly"
    >
      <div className="card-h">
        <h2 id="quan-ly">Lưu trữ hoặc xóa hồ sơ</h2>
      </div>
      {error && (
        <p className="alert error" role="alert">
          {error}
        </p>
      )}
      <p className="muted">
        {archived
          ? `Đã lưu trữ lúc ${formatTime(summary.archived_at!)}. Hồ sơ vẫn dùng được, chỉ ẩn khỏi danh sách chính.`
          : "Lưu trữ thì ẩn khỏi danh sách chính, mở lại được. Xóa thì mất hẳn hồ sơ và thư mục làm việc của nó."}
      </p>
      <div className="btn-row">
        <button
          type="button"
          className="btn"
          disabled={busy}
          onClick={() => void toggleArchive()}
        >
          <Icon name="archive" />
          {archived ? "Bỏ lưu trữ" : "Lưu trữ"}
        </button>
        <button
          type="button"
          className="btn danger"
          disabled={busy || running}
          title={running ? "Đang có lượt chạy, dừng trước khi xóa" : undefined}
          onClick={() => setDeleting(true)}
        >
          <Icon name="trash" />
          Xóa hồ sơ
        </button>
        {running && (
          <span className="hint">
            Đang có lượt chạy. Dừng ở màn Tiến trình rồi mới xóa được.
          </span>
        )}
      </div>
      {deleting && (
        <DeleteDialog summary={summary} onClose={() => setDeleting(false)} />
      )}
    </section>
  );
}

/** Deleting cannot be undone, so the case name is typed again to confirm. */
function DeleteDialog({
  summary,
  onClose,
}: {
  summary: CaseSummary;
  onClose: () => void;
}) {
  const api = useApi();
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError("");
    try {
      await api.deleteCase(summary.id, typed);
      window.location.hash = "#/";
    } catch (reason) {
      setError(messageOf(reason));
      setBusy(false);
    }
  }

  return (
    <Dialog
      title="Xóa hẳn hồ sơ?"
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Hủy
          </button>
          <button
            type="submit"
            form="delete-case-form"
            className="btn danger-solid"
            disabled={busy || typed.trim() !== summary.name}
          >
            Xóa hẳn
          </button>
        </>
      }
    >
      <form id="delete-case-form" className="stack" onSubmit={submit}>
        <p>
          Hồ sơ <b>{summary.name}</b>, hội thoại, tài liệu và thư mục làm việc
          sẽ bị xóa, không lấy lại được. Thư mục bạn gắn từ máy không bị đụng
          tới.
        </p>
        <p className="muted">Muốn ẩn đi mà vẫn giữ, hãy dùng Lưu trữ.</p>
        {error && (
          <p className="alert error" role="alert">
            {error}
          </p>
        )}
        <div className="field">
          <label htmlFor="xoa-ho-so">Gõ lại đúng tên hồ sơ để xác nhận</label>
          <input
            id="xoa-ho-so"
            autoComplete="off"
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
          />
        </div>
      </form>
    </Dialog>
  );
}
