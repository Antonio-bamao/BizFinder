export type TaskStatus = "idle" | "running" | "paused" | "done" | "failed";
export type TaskAction = "start" | "pause" | "resume";

export type SearchFormDraft = {
  region: string;
  keyword: string;
  quota: string;
  visibleBrowser: boolean;
};

export type SearchInputPayload = {
  region: string;
  keyword: string;
  target_count: number;
  visible_browser: boolean;
};

export type JobControlState = {
  job_id: number;
  status: string;
  last_cursor: string | null;
};

export type JobProgressSnapshot = {
  job_id: number;
  status: string;
  target_count: number;
  scraped_count: number;
  last_cursor: string | null;
  error_summary: string | null;
};

export type StageLogEvent = {
  job_id: number;
  stage: string;
  place_index: number | null;
  outcome: string;
  error: string | null;
};

export type BusinessResultRow = {
  id: number;
  job_id: number;
  name: string;
  phone: string | null;
  address: string | null;
  lat: number | null;
  lng: number | null;
  website: string | null;
  source_url: string;
  scraped_at: string | null;
};

export type ResultSortField = "name" | "phone" | "address" | "scraped_at";
export type ResultSortDirection = "asc" | "desc";

export type ResultSortState = {
  sortBy: ResultSortField;
  sortDir: ResultSortDirection;
};

export type PrimaryTaskAction = {
  action: TaskAction;
  label: string;
  disabled: boolean;
};

export function getPrimaryTaskAction(status: TaskStatus): PrimaryTaskAction {
  if (status === "running") {
    return { action: "pause", label: "暂停", disabled: false };
  }

  if (status === "paused") {
    return { action: "resume", label: "继续", disabled: false };
  }

  return { action: "start", label: "开始", disabled: false };
}

export function getTaskStatusLabel(status: TaskStatus): string {
  switch (status) {
    case "idle":
      return "未开始";
    case "running":
      return "运行中";
    case "paused":
      return "已暂停";
    case "done":
      return "已完成";
    case "failed":
      return "失败";
  }
}

export function buildSearchInput(draft: SearchFormDraft): SearchInputPayload {
  const quota = Number(draft.quota);

  if (!Number.isInteger(quota) || quota < 1 || quota > 1000) {
    throw new Error("quota must be between 1 and 1000");
  }

  return {
    region: draft.region.trim(),
    keyword: draft.keyword.trim(),
    target_count: quota,
    visible_browser: draft.visibleBrowser,
  };
}

export function taskStatusFromJobControl(job: JobControlState): TaskStatus {
  switch (job.status) {
    case "running":
      return "running";
    case "paused":
      return "paused";
    case "done":
      return "done";
    case "failed":
      return "failed";
    default:
      return "idle";
  }
}

export function getProgressPercent(progress: JobProgressSnapshot): number {
  if (progress.target_count <= 0) {
    return 0;
  }

  return Math.min(
    100,
    Math.max(0, Math.round((progress.scraped_count / progress.target_count) * 100)),
  );
}

export function stageOutcomeLabel(outcome: string): string {
  switch (outcome) {
    case "started":
      return "开始";
    case "success":
      return "成功";
    case "error":
      return "错误";
    case "skipped":
      return "跳过";
    default:
      return outcome;
  }
}

export function getNextResultSort(
  current: ResultSortState,
  sortBy: ResultSortField,
): ResultSortState {
  if (current.sortBy === sortBy) {
    return {
      sortBy,
      sortDir: current.sortDir === "asc" ? "desc" : "asc",
    };
  }

  return {
    sortBy,
    sortDir: sortBy === "scraped_at" ? "desc" : "asc",
  };
}

export function getResultPhoneDisplay(row: BusinessResultRow): string {
  return row.phone?.trim() || "未采集";
}
