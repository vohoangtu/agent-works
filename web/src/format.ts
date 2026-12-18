const dateTime = new Intl.DateTimeFormat('vi-VN', { dateStyle: 'short', timeStyle: 'short' });

export function formatTime(iso: string): string {
  const date = new Date(iso);
  return Number.isNaN(date.getTime()) ? iso : dateTime.format(date);
}

export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/** "3 phút 12 giây", "45 giây", "1 giờ 5 phút". */
export function formatDuration(ms: number): string {
  const seconds = Math.max(0, Math.round(ms / 1000));
  if (seconds === 0) return 'dưới 1 giây';
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const rest = seconds % 60;
  if (hours) return minutes ? `${hours} giờ ${minutes} phút` : `${hours} giờ`;
  if (minutes) return rest ? `${minutes} phút ${rest} giây` : `${minutes} phút`;
  return `${rest} giây`;
}

/** When a run started and how long it took (or has taken so far). */
export function runTiming(
  run: { queued_at: string; started_at: string | null; finished_at: string | null },
  now: number = Date.now(),
): string {
  if (!run.started_at) return `Vào hàng chờ lúc ${formatTime(run.queued_at)}`;
  const start = new Date(run.started_at).getTime();
  const started = `Bắt đầu ${formatTime(run.started_at)}`;
  if (Number.isNaN(start)) return started;
  if (!run.finished_at) return `${started} · đã chạy ${formatDuration(now - start)}`;
  const end = new Date(run.finished_at).getTime();
  return Number.isNaN(end) ? started : `${started} · mất ${formatDuration(end - start)}`;
}
